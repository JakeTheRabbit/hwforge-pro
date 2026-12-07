#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use egui::{Color32, CornerRadius, RichText, Visuals};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const PAYLOAD_EXE: &[u8] = include_bytes!("../../target/release/hwforge.exe");
const PAYLOAD_ICO: &[u8] = include_bytes!("../../assets/hwforge.ico");
const APP_VERSION: &str = "1.4.0";
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--uninstall") {
        let _ = run_uninstall();
        return;
    }
    if args.iter().any(|a| a == "--silent") {
        let dir = default_install_dir();
        let _ = perform_install(&dir, true, false, false, false);
        return;
    }

    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("HWForge Pro {APP_VERSION} Setup"))
            .with_inner_size([560.0, 440.0])
            .with_resizable(false),
        ..Default::default()
    };

    let _ = eframe::run_native(
        "HWForge Pro Setup",
        opts,
        Box::new(|_cc| Ok(Box::new(SetupApp::default()))),
    );
}

fn default_install_dir() -> String {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| "C:\\Program Files".to_string());
    PathBuf::from(base)
        .join("Programs")
        .join("HWForge")
        .display()
        .to_string()
}

struct SetupApp {
    install_dir: String,
    start_menu: bool,
    desktop: bool,
    startup: bool,
    launch_after: bool,
    installed: bool,
    status: String,
    error: Option<String>,
    styled: bool,
}

impl Default for SetupApp {
    fn default() -> Self {
        Self {
            install_dir: default_install_dir(),
            start_menu: true,
            desktop: true,
            startup: false,
            launch_after: true,
            installed: false,
            status: "Ready to install HWForge Pro (HWiNFO64 Pro + TMOG Pro Telemetry Suite).".to_string(),
            error: None,
            styled: false,
        }
    }
}

impl eframe::App for SetupApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.styled {
            let mut v = Visuals::dark();
            v.panel_fill = Color32::from_rgb(9, 9, 11); // shadcn zinc-950
            v.extreme_bg_color = Color32::from_rgb(24, 24, 27); // zinc-900
            v.selection.bg_fill = Color32::from_rgb(250, 250, 250);
            v.widgets.inactive.bg_fill = Color32::from_rgb(24, 24, 27);
            v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, Color32::from_rgb(39, 39, 42));
            v.widgets.inactive.corner_radius = CornerRadius::same(6);
            v.widgets.hovered.bg_fill = Color32::from_rgb(39, 39, 42);
            v.widgets.hovered.corner_radius = CornerRadius::same(6);
            v.widgets.active.corner_radius = CornerRadius::same(6);
            ctx.set_visuals(v);
            self.styled = true;
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("⚡ HWForge Pro")
                        .size(20.0)
                        .strong()
                        .color(Color32::from_rgb(250, 250, 250)),
                );
                egui::Frame::new()
                    .fill(Color32::from_rgb(24, 24, 27))
                    .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(39, 39, 42)))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.label(RichText::new(format!("v{APP_VERSION} • shadcn/ui • MIT OPEN SOURCE")).size(10.0).strong().color(Color32::from_rgb(161, 161, 170)));
                    });
            });
            ui.label(
                RichText::new("Next-generation native Rust hardware diagnostics, real-time sensor suite & Flight Recorder.")
                    .small()
                    .weak(),
            );
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(10.0);

            if !self.installed {
                ui.label(RichText::new("Installation Folder:").strong());
                ui.add_space(4.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.install_dir)
                        .desired_width(ui.available_width()),
                );
                ui.add_space(12.0);

                ui.label(RichText::new("Options:").strong());
                ui.add_space(4.0);
                ui.checkbox(&mut self.start_menu, "Create Start Menu shortcut (HWForge Pro)");
                ui.checkbox(&mut self.desktop, "Create Desktop shortcut");
                ui.checkbox(&mut self.startup, "Launch automatically when Windows starts");
                ui.checkbox(&mut self.launch_after, "Launch HWForge Pro after installation");
                ui.add_space(12.0);

                ui.label(
                    RichText::new(format!(
                        "Payload size: {:.2} MB • Per-user install (no UAC admin required) • Registers Windows Add/Remove Programs uninstaller.",
                        PAYLOAD_EXE.len() as f64 / (1024.0 * 1024.0)
                    ))
                    .small()
                    .weak(),
                );
                ui.add_space(16.0);

                if let Some(ref err) = self.error {
                    ui.label(RichText::new(err).color(Color32::from_rgb(248, 113, 113)));
                    ui.add_space(8.0);
                }

                ui.horizontal(|ui| {
                    if ui
                        .add_sized(
                            [180.0, 36.0],
                            egui::Button::new(
                                RichText::new("Install HWForge Pro")
                                    .strong()
                                    .size(13.5)
                                    .color(Color32::from_rgb(24, 24, 27)),
                            )
                            .fill(Color32::from_rgb(250, 250, 250))
                            .corner_radius(CornerRadius::same(6)),
                        )
                        .clicked()
                    {
                        match perform_install(
                            self.install_dir.trim(),
                            self.start_menu,
                            self.desktop,
                            self.startup,
                            self.launch_after,
                        ) {
                            Ok(()) => {
                                self.installed = true;
                                self.error = None;
                                self.status = format!("✅ Successfully installed to {}", self.install_dir);
                            }
                            Err(e) => {
                                self.error = Some(format!("❌ Installation failed: {e}"));
                            }
                        }
                    }

                    if ui.add_sized([100.0, 36.0], egui::Button::new("Cancel")).clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            } else {
                ui.add_space(16.0);
                ui.label(
                    RichText::new(&self.status)
                        .size(15.0)
                        .strong()
                        .color(Color32::from_rgb(34, 197, 94)),
                );
                ui.add_space(10.0);
                ui.label("Tip: To pin to the Windows 11 Taskbar, press Win, search 'HWForge Pro', right-click → Pin to taskbar.");
                ui.add_space(20.0);
                if ui.add_sized([120.0, 34.0], egui::Button::new("Finish")).clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        });
    }
}

fn perform_install(
    install_dir: &str,
    start_menu: bool,
    desktop: bool,
    startup: bool,
    launch_after: bool,
) -> Result<(), String> {
    let dir = Path::new(install_dir);
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not create folder: {e}"))?;

    let exe_path = dir.join("hwforge.exe");
    let old_path = dir.join("hwforge.old.exe");
    let _ = std::fs::remove_file(&old_path);
    if exe_path.exists() {
        let _ = std::fs::rename(&exe_path, &old_path);
    }
    std::fs::write(&exe_path, PAYLOAD_EXE).map_err(|e| format!("Failed writing hwforge.exe: {e}"))?;

    let ico_path = dir.join("hwforge.ico");
    std::fs::write(&ico_path, PAYLOAD_ICO).map_err(|e| format!("Failed writing hwforge.ico: {e}"))?;

    // Copy self as uninstaller
    let uninst_path = dir.join("uninstall.exe");
    if let Ok(self_exe) = std::env::current_exe() {
        if self_exe != uninst_path {
            let _ = std::fs::copy(&self_exe, &uninst_path);
        }
    }

    // Create shortcuts, optional startup key, and Windows Add/Remove Programs entry via PowerShell WScript.Shell
    let ps_script = format!(
        r#"
$ErrorActionPreference = 'SilentlyContinue'
$wsh = New-Object -ComObject WScript.Shell
$exe = '{exe}'
$ico = '{ico}'
$dir = '{dir}'
$uninst = '{uninst}'
if ({sm}) {{
  $p = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\HWForge Pro.lnk'
  $s = $wsh.CreateShortcut($p); $s.TargetPath = $exe; $s.WorkingDirectory = $dir; $s.IconLocation = "$ico,0"; $s.Description = 'HWForge Pro'; $s.Save()
}}
if ({desk}) {{
  $p = Join-Path ([Environment]::GetFolderPath('Desktop')) 'HWForge Pro.lnk'
  $s = $wsh.CreateShortcut($p); $s.TargetPath = $exe; $s.WorkingDirectory = $dir; $s.IconLocation = "$ico,0"; $s.Description = 'HWForge Pro'; $s.Save()
}}
if ({run}) {{
  Set-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'HWForgePro' -Value "`"$exe`""
}}
$uk = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\HWForgePro'
New-Item -Path $uk -Force | Out-Null
Set-ItemProperty -Path $uk -Name 'DisplayName' -Value 'HWForge Pro'
Set-ItemProperty -Path $uk -Name 'DisplayVersion' -Value '{ver}'
Set-ItemProperty -Path $uk -Name 'Publisher' -Value 'HWForge Open Source'
Set-ItemProperty -Path $uk -Name 'DisplayIcon' -Value $ico
Set-ItemProperty -Path $uk -Name 'InstallLocation' -Value $dir
Set-ItemProperty -Path $uk -Name 'UninstallString' -Value "`"$uninst`" --uninstall"
Set-ItemProperty -Path $uk -Name 'EstimatedSize' -Value {kb} -Type DWord
"#,
        exe = exe_path.display().to_string().replace('\'', "''"),
        ico = ico_path.display().to_string().replace('\'', "''"),
        dir = dir.display().to_string().replace('\'', "''"),
        uninst = uninst_path.display().to_string().replace('\'', "''"),
        sm = if start_menu { "$true" } else { "$false" },
        desk = if desktop { "$true" } else { "$false" },
        run = if startup { "$true" } else { "$false" },
        ver = APP_VERSION,
        kb = PAYLOAD_EXE.len() / 1024,
    );

    let _ = Command::new("powershell")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-NoProfile", "-NonInteractive", "-Command", &ps_script])
        .output();

    if launch_after {
        let _ = Command::new(&exe_path).current_dir(dir).spawn();
    }
    Ok(())
}

fn run_uninstall() -> Result<(), String> {
    let dir = default_install_dir();
    let ps_script = format!(
        r#"
$ErrorActionPreference = 'SilentlyContinue'
Stop-Process -Name 'hwforge' -Force
Remove-Item -Force (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\HWForge Pro.lnk')
Remove-Item -Force (Join-Path ([Environment]::GetFolderPath('Desktop')) 'HWForge Pro.lnk')
Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'HWForgePro'
Remove-Item -Recurse -Force 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\HWForgePro'
Remove-Item -Force '{dir}\hwforge.exe'
Remove-Item -Force '{dir}\hwforge.old.exe'
Remove-Item -Force '{dir}\hwforge.ico'
"#,
        dir = dir.replace('\'', "''")
    );
    let _ = Command::new("powershell")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-NoProfile", "-NonInteractive", "-Command", &ps_script])
        .output();
    Ok(())
}
