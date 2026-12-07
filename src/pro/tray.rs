use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    EnumWindows, GetCursorPos, GetMessageW, GetWindowThreadProcessId, IsWindow, LoadIconW,
    LoadImageW, PostMessageW, PostQuitMessage, RegisterClassW, SetForegroundWindow, ShowWindow,
    TrackPopupMenu, TranslateMessage, CW_USEDEFAULT, HICON, IDI_APPLICATION, IMAGE_ICON,
    LR_DEFAULTSIZE, LR_LOADFROMFILE, MF_SEPARATOR, MF_STRING, MSG, SW_HIDE, SW_RESTORE, SW_SHOW,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON, WM_APP, WM_COMMAND, WM_DESTROY,
    WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSW, WS_OVERLAPPEDWINDOW,
};

const WM_TRAYICON: u32 = WM_APP + 42;
const CMD_SHOW: usize = 1001;
const CMD_TOGGLE_OSD: usize = 1002;
const CMD_TOGGLE_PAUSE: usize = 1003;
const CMD_QUIT: usize = 1004;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    Show,
    ToggleOsd,
    TogglePause,
    Quit,
}

struct TrayShared {
    commands: Mutex<VecDeque<TrayCommand>>,
    main_hwnd: Mutex<isize>,
    tray_hwnd: Mutex<isize>,
}

static TRAY_SHARED: OnceLock<Arc<TrayShared>> = OnceLock::new();

fn shared() -> &'static Arc<TrayShared> {
    TRAY_SHARED.get_or_init(|| {
        Arc::new(TrayShared {
            commands: Mutex::new(VecDeque::new()),
            main_hwnd: Mutex::new(0),
            tray_hwnd: Mutex::new(0),
        })
    })
}

pub struct SystemTrayHandle {
    _started: bool,
}

impl SystemTrayHandle {
    pub fn start() -> Self {
        let _ = shared();
        std::thread::spawn(|| {
            run_tray_message_loop();
        });
        Self { _started: true }
    }

    pub fn poll_commands(&self) -> Vec<TrayCommand> {
        let mut q = shared().commands.lock().unwrap();
        q.drain(..).collect()
    }

    /// Capture our main eframe window HWND so the tray thread can hide/restore it instantaneously.
    pub fn capture_main_window(&self) {
        if *shared().main_hwnd.lock().unwrap() != 0 {
            return;
        }
        if let Some(hwnd) = find_main_app_hwnd() {
            *shared().main_hwnd.lock().unwrap() = hwnd.0 as isize;
        }
    }

    pub fn hide_main_window(&self) {
        self.capture_main_window();
        let raw = *shared().main_hwnd.lock().unwrap();
        if raw != 0 {
            unsafe {
                let _ = ShowWindow(HWND(raw as *mut _), SW_HIDE);
            }
        }
    }

    pub fn restore_main_window(&self) {
        restore_main_window_now();
    }

    pub fn shutdown(&self) {
        let raw = *shared().tray_hwnd.lock().unwrap();
        if raw != 0 {
            unsafe {
                let _ = PostMessageW(HWND(raw as *mut _), WM_DESTROY, WPARAM(0), LPARAM(0));
            }
        }
    }
}

fn restore_main_window_now() {
    let raw = *shared().main_hwnd.lock().unwrap();
    let hwnd = if raw != 0 {
        HWND(raw as *mut _)
    } else if let Some(h) = find_main_app_hwnd() {
        *shared().main_hwnd.lock().unwrap() = h.0 as isize;
        h
    } else {
        return;
    };
    unsafe {
        if IsWindow(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

fn find_main_app_hwnd() -> Option<HWND> {
    struct SearchCtx {
        pid: u32,
        tray_hwnd: isize,
        found: isize,
    }
    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(lparam.0 as *mut SearchCtx) };
        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
        }
        if pid == ctx.pid && (hwnd.0 as isize) != ctx.tray_hwnd {
            // Check window title starts with "HWForge"
            let mut buf = [0u16; 128];
            let len = unsafe {
                windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(hwnd, &mut buf)
            };
            if len > 0 {
                let title = String::from_utf16_lossy(&buf[..len as usize]);
                if title.starts_with("HWForge") {
                    ctx.found = hwnd.0 as isize;
                    return BOOL(0);
                }
            }
        }
        BOOL(1)
    }

    let mut ctx = SearchCtx {
        pid: unsafe { GetCurrentProcessId() },
        tray_hwnd: *shared().tray_hwnd.lock().unwrap(),
        found: 0,
    };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut ctx as *mut _ as isize));
    }
    if ctx.found != 0 {
        Some(HWND(ctx.found as *mut _))
    } else {
        None
    }
}

fn load_tray_icon() -> HICON {
    // Try loading hwforge.ico next to the running exe first
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for candidate in [
                dir.join("hwforge.ico"),
                dir.join("assets").join("hwforge.ico"),
                dir.join("..").join("..").join("assets").join("hwforge.ico"),
            ] {
                if candidate.exists() {
                    let wide: Vec<u16> = candidate
                        .to_string_lossy()
                        .encode_utf16()
                        .chain(std::iter::once(0))
                        .collect();
                    if let Ok(handle) = unsafe {
                        LoadImageW(
                            None,
                            PCWSTR(wide.as_ptr()),
                            IMAGE_ICON,
                            32,
                            32,
                            LR_LOADFROMFILE | LR_DEFAULTSIZE,
                        )
                    } {
                        if !handle.is_invalid() {
                            return HICON(handle.0);
                        }
                    }
                }
            }
        }
    }
    unsafe { LoadIconW(None, IDI_APPLICATION).unwrap_or_default() }
}

fn run_tray_message_loop() {
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let class_name = w!("HWForgeProTrayWindowClass");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(tray_wnd_proc),
            hInstance: hinst.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let hwnd = match CreateWindowExW(
            Default::default(),
            class_name,
            w!("HWForge Pro Tray Host"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            None,
            None,
            hinst,
            None,
        ) {
            Ok(h) => h,
            Err(_) => return,
        };

        *shared().tray_hwnd.lock().unwrap() = hwnd.0 as isize;

        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_TRAYICON,
            hIcon: load_tray_icon(),
            ..Default::default()
        };
        let tip = "HWForge Pro — Click to open • Right-click for menu";
        for (i, u) in tip.encode_utf16().take(nid.szTip.len() - 1).enumerate() {
            nid.szTip[i] = u;
        }
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        *shared().tray_hwnd.lock().unwrap() = 0;
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAYICON => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            match ev {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                    restore_main_window_now();
                    shared().commands.lock().unwrap().push_back(TrayCommand::Show);
                }
                WM_RBUTTONUP => unsafe {
                    if let Ok(menu) = CreatePopupMenu() {
                        let _ = AppendMenuW(menu, MF_STRING, CMD_SHOW, w!("Show HWForge Pro"));
                        let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE_OSD, w!("Toggle Floating OSD HUD"));
                        let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE_PAUSE, w!("Pause / Resume Telemetry"));
                        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                        let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT, w!("Quit HWForge Pro"));

                        let mut pt = POINT::default();
                        let _ = GetCursorPos(&mut pt);
                        let _ = SetForegroundWindow(hwnd);
                        let _ = TrackPopupMenu(
                            menu,
                            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
                            pt.x,
                            pt.y,
                            0,
                            hwnd,
                            None,
                        );
                        let _ = DestroyMenu(menu);
                    }
                },
                _ => {}
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let cmd = wparam.0 & 0xFFFF;
            match cmd {
                CMD_SHOW => {
                    restore_main_window_now();
                    shared().commands.lock().unwrap().push_back(TrayCommand::Show);
                }
                CMD_TOGGLE_OSD => {
                    shared().commands.lock().unwrap().push_back(TrayCommand::ToggleOsd);
                }
                CMD_TOGGLE_PAUSE => {
                    shared().commands.lock().unwrap().push_back(TrayCommand::TogglePause);
                }
                CMD_QUIT => {
                    restore_main_window_now();
                    shared().commands.lock().unwrap().push_back(TrayCommand::Quit);
                    unsafe {
                        PostQuitMessage(0);
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe {
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
