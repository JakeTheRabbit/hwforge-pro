use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use windows::Win32::UI::Shell::{
    SHEmptyRecycleBinW, SHFileOperationW, SHQueryRecycleBinW, FOF_ALLOWUNDO,
    FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE, SHERB_NOCONFIRMATION,
    SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHFILEOPSTRUCTW, SHQUERYRBINFO,
};
use windows::core::PCWSTR;

#[derive(Debug, Clone)]
pub struct DiskNode {
    pub id: usize,
    pub parent: Option<usize>,
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub ext: String, // lowercase without dot, e.g. "mp4", "" for dirs/no-ext
    pub size: u64,
    pub file_count: u64,
    pub dir_count: u64,
    pub children: Vec<usize>,
}

#[derive(Debug, Clone)]
pub struct ExtStat {
    pub ext: String,
    pub description: &'static str,
    pub color: [u8; 3],
    pub total_bytes: u64,
    pub file_count: u64,
}

#[derive(Debug, Clone)]
pub struct LargestFile {
    pub node_id: usize,
    pub name: String,
    pub path: String,
    pub ext: String,
    pub size: u64,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct DiskTree {
    pub root_path: String,
    pub nodes: Vec<DiskNode>,
    pub extensions: Vec<ExtStat>,
    pub ext_colors: HashMap<String, [u8; 3]>,
    pub largest_files: Vec<LargestFile>,
    pub scan_secs: f64,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct TreemapTile {
    pub node_id: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub color: [u8; 3],
    pub ext: String,
    pub size: u64,
}

pub struct WinDirStatEngine {
    pub scanning: Arc<AtomicBool>,
    pub cancel: Arc<AtomicBool>,
    pub files_scanned: Arc<AtomicU64>,
    pub dirs_scanned: Arc<AtomicU64>,
    pub bytes_scanned: Arc<AtomicU64>,
    pub tree: Arc<Mutex<Option<DiskTree>>>,
}

impl Default for WinDirStatEngine {
    fn default() -> Self {
        Self {
            scanning: Arc::new(AtomicBool::new(false)),
            cancel: Arc::new(AtomicBool::new(false)),
            files_scanned: Arc::new(AtomicU64::new(0)),
            dirs_scanned: Arc::new(AtomicU64::new(0)),
            bytes_scanned: Arc::new(AtomicU64::new(0)),
            tree: Arc::new(Mutex::new(None)),
        }
    }
}

impl WinDirStatEngine {
    pub fn start_scan(&self, root_path: String) {
        if self.scanning.swap(true, Ordering::SeqCst) {
            return;
        }
        self.cancel.store(false, Ordering::SeqCst);
        self.files_scanned.store(0, Ordering::SeqCst);
        self.dirs_scanned.store(0, Ordering::SeqCst);
        self.bytes_scanned.store(0, Ordering::SeqCst);

        let scanning = Arc::clone(&self.scanning);
        let cancel = Arc::clone(&self.cancel);
        let files_c = Arc::clone(&self.files_scanned);
        let dirs_c = Arc::clone(&self.dirs_scanned);
        let bytes_c = Arc::clone(&self.bytes_scanned);
        let tree_m = Arc::clone(&self.tree);

        std::thread::spawn(move || {
            let t0 = Instant::now();
            let result = build_disk_tree(&root_path, &cancel, &files_c, &dirs_c, &bytes_c, t0);
            *tree_m.lock().unwrap() = Some(result);
            scanning.store(false, Ordering::SeqCst);
        });
    }

    pub fn stop(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
}

fn build_disk_tree(
    root_path: &str,
    cancel: &AtomicBool,
    files_c: &AtomicU64,
    dirs_c: &AtomicU64,
    bytes_c: &AtomicU64,
    t0: Instant,
) -> DiskTree {
    let mut nodes: Vec<DiskNode> = Vec::with_capacity(4096);
    let root_name = Path::new(root_path)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| root_path.to_string());

    nodes.push(DiskNode {
        id: 0,
        parent: None,
        name: root_name,
        path: root_path.to_string(),
        is_dir: true,
        ext: String::new(),
        size: 0,
        file_count: 0,
        dir_count: 0,
        children: Vec::new(),
    });

    // Bounded iterative/recursive scan (max 140k nodes for ultra-snappy UI even on full C:\)
    const MAX_NODES: usize = 140_000;
    scan_dir_recursive(
        0,
        Path::new(root_path),
        0,
        &mut nodes,
        MAX_NODES,
        cancel,
        files_c,
        dirs_c,
        bytes_c,
    );

    // Sort children descending by size at every directory node
    let n_len = nodes.len();
    let sizes: Vec<u64> = nodes.iter().map(|n| n.size).collect();
    for i in 0..n_len {
        nodes[i].children.sort_by(|&a, &b| sizes[b].cmp(&sizes[a]));
    }

    // Aggregate extension statistics & Top 100 largest individual files
    let mut ext_map: HashMap<String, (u64, u64)> = HashMap::new();
    let mut all_files: Vec<LargestFile> = Vec::new();
    for n in &nodes {
        if !n.is_dir {
            let e = ext_map.entry(n.ext.clone()).or_insert((0, 0));
            e.0 += n.size;
            e.1 += 1;
            if n.size >= 1024 * 1024 {
                all_files.push(LargestFile {
                    node_id: n.id,
                    name: n.name.clone(),
                    path: n.path.clone(),
                    ext: n.ext.clone(),
                    size: n.size,
                });
            }
        }
    }

    all_files.sort_by(|a, b| b.size.cmp(&a.size));
    all_files.truncate(100);

    let mut ext_vec: Vec<(String, u64, u64)> = ext_map
        .into_iter()
        .map(|(k, (b, c))| (k, b, c))
        .collect();
    ext_vec.sort_by(|a, b| b.1.cmp(&a.1));

    // Assign iconic vibrant WinDirStat cushion colors to top extensions!
    let palette: [[u8; 3]; 18] = [
        [84, 155, 255],  // Blue
        [244, 91, 105],  // Coral Red
        [72, 202, 130],  // Emerald
        [255, 190, 74],  // Amber Gold
        [182, 128, 255], // Violet
        [56, 208, 214],  // Cyan
        [255, 132, 76],  // Orange
        [232, 114, 198], // Magenta
        [152, 216, 78],  // Lime
        [114, 134, 245], // Indigo
        [245, 158, 158], // Rose
        [92, 196, 178],  // Teal
        [222, 174, 92],  // Ochre
        [154, 168, 210], // Periwinkle
        [194, 126, 154], // Mauve
        [118, 192, 120], // Sage
        [218, 128, 92],  // Terracotta
        [136, 162, 180], // Slate
    ];

    let mut ext_colors = HashMap::new();
    let mut extensions = Vec::with_capacity(ext_vec.len());
    for (idx, (ext, total_bytes, file_count)) in ext_vec.into_iter().enumerate() {
        let color = palette[idx % palette.len()];
        ext_colors.insert(ext.clone(), color);
        extensions.push(ExtStat {
            description: describe_ext(&ext),
            ext,
            color,
            total_bytes,
            file_count,
        });
    }

    DiskTree {
        root_path: root_path.to_string(),
        nodes,
        extensions,
        ext_colors,
        largest_files: all_files,
        scan_secs: t0.elapsed().as_secs_f64(),
    }
}

#[allow(clippy::too_many_arguments)]
fn scan_dir_recursive(
    dir_id: usize,
    path: &Path,
    depth: usize,
    nodes: &mut Vec<DiskNode>,
    max_nodes: usize,
    cancel: &AtomicBool,
    files_c: &AtomicU64,
    dirs_c: &AtomicU64,
    bytes_c: &AtomicU64,
) -> (u64, u64, u64) {
    if depth > 14 || cancel.load(Ordering::Relaxed) {
        return (0, 0, 0);
    }
    let Ok(rd) = std::fs::read_dir(path) else {
        return (0, 0, 0);
    };

    let mut total_size = 0u64;
    let mut total_files = 0u64;
    let mut total_dirs = 0u64;
    let mut children_ids = Vec::new();

    for ent in rd.flatten() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let Ok(ft) = ent.file_type() else { continue };
        // Skip symlinks / junction points to prevent NTFS infinite loops!
        if ft.is_symlink() {
            continue;
        }
        let child_path = ent.path();
        let name = ent.file_name().to_string_lossy().to_string();

        if ft.is_file() {
            let sz = ent.metadata().map(|m| m.len()).unwrap_or(0);
            total_size += sz;
            total_files += 1;
            files_c.fetch_add(1, Ordering::Relaxed);
            bytes_c.fetch_add(sz, Ordering::Relaxed);

            if nodes.len() < max_nodes {
                let ext = child_path
                    .extension()
                    .map(|e| e.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                let cid = nodes.len();
                nodes.push(DiskNode {
                    id: cid,
                    parent: Some(dir_id),
                    name,
                    path: child_path.display().to_string(),
                    is_dir: false,
                    ext,
                    size: sz,
                    file_count: 1,
                    dir_count: 0,
                    children: Vec::new(),
                });
                children_ids.push(cid);
            }
        } else if ft.is_dir() {
            total_dirs += 1;
            dirs_c.fetch_add(1, Ordering::Relaxed);

            if nodes.len() < max_nodes {
                let cid = nodes.len();
                nodes.push(DiskNode {
                    id: cid,
                    parent: Some(dir_id),
                    name,
                    path: child_path.display().to_string(),
                    is_dir: true,
                    ext: String::new(),
                    size: 0,
                    file_count: 0,
                    dir_count: 0,
                    children: Vec::new(),
                });
                children_ids.push(cid);
                let (s, f, d) = scan_dir_recursive(
                    cid,
                    &child_path,
                    depth + 1,
                    nodes,
                    max_nodes,
                    cancel,
                    files_c,
                    dirs_c,
                    bytes_c,
                );
                total_size += s;
                total_files += f;
                total_dirs += d;
            }
        }
    }

    nodes[dir_id].size = total_size;
    nodes[dir_id].file_count = total_files;
    nodes[dir_id].dir_count = total_dirs;
    nodes[dir_id].children = children_ids;
    (total_size, total_files, total_dirs)
}

/// True Bruls-Huizing-van Wijk **Squarified Treemap** Layout (WinDirStat algorithm!).
/// Recursively subdivides directories and emits cushion-shaded leaf file/folder rectangles.
pub fn compute_squarified_treemap(
    tree: &DiskTree,
    root_id: usize,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    max_tiles: usize,
) -> Vec<TreemapTile> {
    let mut out = Vec::with_capacity(max_tiles.min(2048));
    if root_id >= tree.nodes.len() || w < 4.0 || h < 4.0 {
        return out;
    }
    squarify_node(tree, root_id, x, y, w, h, 0, max_tiles, &mut out);
    out
}

#[allow(clippy::too_many_arguments)]
fn squarify_node(
    tree: &DiskTree,
    node_id: usize,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    depth: usize,
    max_tiles: usize,
    out: &mut Vec<TreemapTile>,
) {
    if out.len() >= max_tiles || w < 3.0 || h < 3.0 {
        return;
    }
    let node = &tree.nodes[node_id];
    if !node.is_dir || node.children.is_empty() || depth >= 5 || (w < 14.0 && h < 14.0) {
        let col = if node.is_dir {
            [108, 128, 160]
        } else {
            tree.ext_colors.get(&node.ext).copied().unwrap_or([128, 148, 178])
        };
        out.push(TreemapTile {
            node_id,
            x,
            y,
            w,
            h,
            color: col,
            ext: node.ext.clone(),
            size: node.size,
        });
        return;
    }

    let items: Vec<(usize, f64)> = node
        .children
        .iter()
        .filter_map(|&cid| {
            let sz = tree.nodes[cid].size;
            if sz > 0 { Some((cid, sz as f64)) } else { None }
        })
        .collect();
    if items.is_empty() {
        return;
    }

    let rects = layout_squarified(&items, x, y, w, h);
    for (cid, rx, ry, rw, rh) in rects {
        if out.len() >= max_tiles {
            break;
        }
        if rw < 2.5 || rh < 2.5 {
            continue;
        }
        let child = &tree.nodes[cid];
        if child.is_dir && rw >= 16.0 && rh >= 16.0 && depth < 4 {
            // Subtle 1px inset for nested directory framing
            squarify_node(tree, cid, rx + 1.0, ry + 1.0, rw - 2.0, rh - 2.0, depth + 1, max_tiles, out);
        } else {
            let col = if child.is_dir {
                dominant_dir_color(tree, cid)
            } else {
                tree.ext_colors.get(&child.ext).copied().unwrap_or([128, 148, 178])
            };
            out.push(TreemapTile {
                node_id: cid,
                x: rx,
                y: ry,
                w: rw,
                h: rh,
                color: col,
                ext: child.ext.clone(),
                size: child.size,
            });
        }
    }
}

fn dominant_dir_color(tree: &DiskTree, dir_id: usize) -> [u8; 3] {
    let mut cur = dir_id;
    for _ in 0..4 {
        let Some(&first) = tree.nodes[cur].children.first() else { break };
        if !tree.nodes[first].is_dir {
            return tree
                .ext_colors
                .get(&tree.nodes[first].ext)
                .copied()
                .unwrap_or([108, 134, 170]);
        }
        cur = first;
    }
    [108, 134, 170]
}

fn layout_squarified(items: &[(usize, f64)], mut x: f32, mut y: f32, mut w: f32, mut h: f32) -> Vec<(usize, f32, f32, f32, f32)> {
    let total: f64 = items.iter().map(|(_, s)| *s).sum();
    if total <= 0.0 || w <= 0.0 || h <= 0.0 {
        return Vec::new();
    }
    let scale = (w as f64 * h as f64) / total;
    let areas: Vec<(usize, f64)> = items.iter().map(|&(id, s)| (id, s * scale)).collect();

    let mut out = Vec::with_capacity(areas.len());
    let mut idx = 0usize;

    while idx < areas.len() && w > 1.0 && h > 1.0 {
        let horizontal = w >= h;
        let side = if horizontal { h as f64 } else { w as f64 };
        let mut row: Vec<(usize, f64)> = Vec::new();
        let mut row_sum = 0.0;
        let mut best_worst = f64::INFINITY;

        while idx < areas.len() {
            let cand = areas[idx];
            let new_sum = row_sum + cand.1;
            let mut max_a = cand.1;
            let mut min_a = cand.1;
            for &(_, a) in &row {
                if a > max_a { max_a = a; }
                if a < min_a { min_a = a; }
            }
            let s2 = side * side;
            let ns2 = new_sum * new_sum;
            let worst = ((s2 * max_a) / ns2.max(1e-9)).max(ns2 / (s2 * min_a).max(1e-9));

            if !row.is_empty() && worst > best_worst {
                break;
            }
            best_worst = worst;
            row.push(cand);
            row_sum = new_sum;
            idx += 1;
        }

        if row_sum <= 0.0 {
            break;
        }

        if horizontal {
            let strip_w = ((row_sum / h as f64) as f32).min(w);
            let mut cy = y;
            for (id, a) in row {
                let rh = ((a / strip_w.max(1e-4) as f64) as f32).min((y + h) - cy);
                if rh > 0.0 {
                    out.push((id, x, cy, strip_w, rh));
                    cy += rh;
                }
            }
            x += strip_w;
            w -= strip_w;
        } else {
            let strip_h = ((row_sum / w as f64) as f32).min(h);
            let mut cx = x;
            for (id, a) in row {
                let rw = ((a / strip_h.max(1e-4) as f64) as f32).min((x + w) - cx);
                if rw > 0.0 {
                    out.push((id, cx, y, rw, strip_h));
                    cx += rw;
                }
            }
            y += strip_h;
            h -= strip_h;
        }
    }
    out
}

/// Native Win32 Move to Recycle Bin (`SHFileOperationW` with `FO_DELETE | FOF_ALLOWUNDO`).
pub fn move_to_recycle_bin(path: &str) -> Result<(), String> {
    // SHFileOperationW requires double-null terminated UTF-16 string!
    let mut wide: Vec<u16> = OsStr::new(path).encode_wide().collect();
    wide.push(0);
    wide.push(0);

    let mut op = SHFILEOPSTRUCTW {
        hwnd: Default::default(),
        wFunc: FO_DELETE,
        pFrom: PCWSTR(wide.as_ptr()),
        pTo: PCWSTR::null(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT).0 as u16,
        fAnyOperationsAborted: Default::default(),
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: PCWSTR::null(),
    };
    let ret = unsafe { SHFileOperationW(&mut op) };
    if ret == 0 {
        Ok(())
    } else {
        Err(format!("SHFileOperationW failed with code 0x{ret:X}"))
    }
}

/// Native Win32 Recycle Bin size & item count (`SHQueryRecycleBinW` — just like WinDirStat!).
pub fn query_recycle_bin() -> (u64, u64) {
    unsafe {
        let mut info = SHQUERYRBINFO {
            cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
            ..Default::default()
        };
        if SHQueryRecycleBinW(PCWSTR::null(), &mut info).is_ok() {
            (info.i64Size.max(0) as u64, info.i64NumItems.max(0) as u64)
        } else {
            (0, 0)
        }
    }
}

/// Native Win32 Empty Recycle Bin (`SHEmptyRecycleBinW`).
pub fn empty_recycle_bin() -> Result<(), String> {
    unsafe {
        SHEmptyRecycleBinW(
            None,
            PCWSTR::null(),
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
        )
        .map_err(|e| format!("SHEmptyRecycleBinW failed: {e}"))
    }
}

pub fn open_in_explorer(path: &str) {
    let _ = std::process::Command::new("explorer.exe")
        .arg(format!("/select,{path}"))
        .spawn();
}

pub fn open_terminal_here(path: &str, is_dir: bool) {
    let dir = if is_dir {
        path.to_string()
    } else {
        Path::new(path)
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "C:\\".to_string())
    };
    let _ = std::process::Command::new("cmd.exe")
        .args(["/C", "start", "cmd.exe", "/K", &format!("cd /D \"{dir}\"")])
        .spawn();
}

pub fn format_bytes(b: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    const TB: f64 = 1024.0 * 1024.0 * 1024.0 * 1024.0;
    let v = b as f64;
    if v >= TB {
        format!("{:.2} TB", v / TB)
    } else if v >= GB {
        format!("{:.2} GB", v / GB)
    } else if v >= MB {
        format!("{:.1} MB", v / MB)
    } else if v >= KB {
        format!("{:.1} KB", v / KB)
    } else {
        format!("{b} B")
    }
}

fn describe_ext(ext: &str) -> &'static str {
    match ext {
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" => "Video File",
        "mp3" | "wav" | "flac" | "ogg" | "aac" | "m4a" => "Audio File",
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "psd" | "svg" => "Image / Graphics",
        "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "zst" => "Compressed Archive",
        "exe" | "msi" | "appx" => "Executable / Installer",
        "dll" | "sys" | "so" | "dylib" => "System Library / Driver",
        "iso" | "img" | "vhdx" | "vhd" | "vmdk" => "Disk / VM Image",
        "pdb" | "rlib" | "lib" | "obj" | "o" | "d" => "Build / Debug Artifact",
        "pak" | "uasset" | "unity3d" | "vpk" | "bin" | "dat" => "Game / Binary Data",
        "pdf" | "docx" | "xlsx" | "pptx" | "txt" | "md" => "Document",
        "json" | "xml" | "yaml" | "toml" | "ini" | "cfg" => "Config / Structured Data",
        "log" | "etl" | "dmp" => "Log / Crash Dump",
        "rs" | "py" | "ts" | "js" | "cpp" | "c" | "h" | "cs" | "go" | "java" => "Source Code",
        "gguf" | "safetensors" | "onnx" | "pt" | "ckpt" => "AI / ML Model Weights",
        "" => "(No Extension)",
        _ => "File",
    }
}
