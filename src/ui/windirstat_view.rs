use crate::model::SystemInventory;
use crate::pro::windirstat::{
    compute_squarified_treemap, empty_recycle_bin, format_bytes, move_to_recycle_bin,
    open_in_explorer, open_terminal_here, query_recycle_bin, DiskTree, WinDirStatEngine,
};
use crate::ui::help_kb::{eli5_badge, Eli5Ext};
use crate::ui::m3::{m3_card, m3_chip, M3Palette};
use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use std::collections::HashSet;
use std::sync::atomic::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskViewMode {
    WinDirStat3Pane,
    LargestFiles,
}

pub struct WinDirStatUiState {
    pub engine: WinDirStatEngine,
    pub target_path: String,
    pub view_mode: DiskViewMode,
    pub expanded_dirs: HashSet<usize>,
    pub selected_node: Option<usize>,
    pub zoom_root: usize,
    pub highlight_ext: Option<String>,
    pub confirm_recycle_node: Option<usize>,
    pub confirm_empty_bin: bool,
    pub recycle_bin_info: (u64, u64),
    pub status_msg: Option<String>,
    pub cushion_shading: bool,
}

impl Default for WinDirStatUiState {
    fn default() -> Self {
        let home = std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\".to_string());
        let mut expanded = HashSet::new();
        expanded.insert(0);
        Self {
            engine: WinDirStatEngine::default(),
            target_path: home,
            view_mode: DiskViewMode::WinDirStat3Pane,
            expanded_dirs: expanded,
            selected_node: Some(0),
            zoom_root: 0,
            highlight_ext: None,
            confirm_recycle_node: None,
            confirm_empty_bin: false,
            recycle_bin_info: query_recycle_bin(),
            status_msg: None,
            cushion_shading: true,
        }
    }
}

pub fn render_windirstat(
    ui: &mut Ui,
    inv: &SystemInventory,
    p: M3Palette,
    state: &mut WinDirStatUiState,
) {
    let scanning = state.engine.scanning.load(Ordering::Relaxed);

    // 1. Top Drive Selector, Recycle Bin & Scan Controls (M3 Card)
    m3_card(ui, p, "DISK USAGE VISUALIZER & CUSHION TREEMAP (WINDIRSTAT ENGINE • NATIVE RUST)", |ui| {
        // Logical Volumes Strip
        ui.horizontal_wrapped(|ui| {
            for v in &inv.volumes {
                let tot = v.total_bytes as f64 / 1073741824.0;
                let used = (v.total_bytes.saturating_sub(v.free_bytes)) as f64 / 1073741824.0;
                let pct = if tot > 0.0 { (used / tot * 100.0) as u32 } else { 0 };
                let lbl = format!("💾 {} {} ({pct}% • {:.0}/{:.0} GB)", v.mount_point, v.label, used, tot);
                if ui.button(lbl).on_hover_text("Click to scan this drive").clicked() && !scanning {
                    state.target_path = v.mount_point.clone();
                    reset_selection_and_scan(state);
                }
            }
        });

        ui.add_space(4.0);

        ui.horizontal_wrapped(|ui| {
            ui.label("Target:");
            ui.add(egui::TextEdit::singleline(&mut state.target_path).desired_width(270.0));
            if scanning {
                ui.spinner();
                let files = state.engine.files_scanned.load(Ordering::Relaxed);
                let dirs = state.engine.dirs_scanned.load(Ordering::Relaxed);
                let bytes = state.engine.bytes_scanned.load(Ordering::Relaxed);
                ui.label(
                    RichText::new(format!("Scanning: {files} files • {dirs} dirs • {}", format_bytes(bytes)))
                        .monospace()
                        .color(p.primary),
                );
                if ui.button(RichText::new("⏹ Stop").color(p.error)).clicked() {
                    state.engine.stop();
                }
            } else if ui
                .add(
                    egui::Button::new(RichText::new("🔍 Scan Folder / Drive").strong().color(p.on_primary_container))
                        .fill(p.primary_container),
                )
                .clicked()
            {
                reset_selection_and_scan(state);
            }

            ui.separator();
            eli5_badge(ui, "disk_treemap");
            ui.selectable_value(&mut state.view_mode, DiskViewMode::WinDirStat3Pane, "🗺 Tree + Extensions + Treemap")
                .eli5("disk_treemap");
            ui.selectable_value(&mut state.view_mode, DiskViewMode::LargestFiles, "🏆 Top 100 Largest Files")
                .eli5_inline(
                    "Top 100 Largest Files",
                    "Shows a flat leaderboard of the 100 biggest individual files inside the scanned drive/folder.",
                    "Instantly exposes giant forgotten ISOs, screen recordings, VM disks, or installer files.",
                    "Read-only view until you explicitly choose 'Move to Recycle Bin'.",
                );
            ui.checkbox(&mut state.cushion_shading, "3D Cushion").eli5_inline(
                "3D Cushion Treemap Shading",
                "Draws soft 3D pillow gradients on each treemap block so nested folders stand out clearly from individual files.",
                "Classic WinDirStat visual trick that makes huge directory hierarchies effortless to read at a glance.",
                "Visual rendering option only.",
            );

            ui.separator();
            // Recycle Bin status & Empty action (from WinDirStat REA SHELL32 imports!)
            let (rb_bytes, rb_items) = state.recycle_bin_info;
            ui.label(
                RichText::new(format!("🗑 Recycle Bin: {} ({rb_items} items)", format_bytes(rb_bytes)))
                    .small()
                    .color(p.on_surface_variant),
            )
            .eli5_inline(
                "Windows Recycle Bin Size",
                "Shows how much disk space is currently sitting inside your Windows Recycle Bin waiting to be freed.",
                "Deleted files still occupy real SSD space until the Recycle Bin is emptied.",
                "Clicking 'Empty Bin' asks for confirmation before permanently deleting items in the Recycle Bin.",
            );
            if rb_items > 0 {
                if state.confirm_empty_bin {
                    if ui.small_button(RichText::new("Confirm Empty!").color(p.error)).clicked() {
                        match empty_recycle_bin() {
                            Ok(()) => {
                                state.recycle_bin_info = query_recycle_bin();
                                state.status_msg = Some("✅ Recycle Bin emptied.".into());
                            }
                            Err(e) => state.status_msg = Some(format!("❌ {e}")),
                        }
                        state.confirm_empty_bin = false;
                    }
                    if ui.small_button("Cancel").clicked() {
                        state.confirm_empty_bin = false;
                    }
                } else if ui.small_button("Empty Bin").clicked() {
                    state.confirm_empty_bin = true;
                }
            }
        });
    });

    if let Some(ref msg) = state.status_msg {
        ui.label(RichText::new(msg).small());
    }

    let tree_opt: Option<DiskTree> = state.engine.tree.lock().unwrap().clone();
    let Some(tree) = tree_opt else {
        ui.add_space(12.0);
        ui.label(
            RichText::new("Select any drive or folder above and click 🔍 Scan to generate the WinDirStat Directory Tree, color-coded Extension List, and Interactive Cushion Squarified Treemap.")
                .color(p.on_surface_variant),
        );
        return;
    };

    if tree.nodes.is_empty() {
        return;
    }

    let total_root_bytes = tree.nodes[0].size.max(1);
    ui.add_space(4.0);

    // Selected Node Cleanup Bar (Open in Explorer, Terminal Here, Copy Path, Safe Move to Recycle Bin!)
    if let Some(sel_id) = state.selected_node.filter(|&id| id < tree.nodes.len()) {
        let node = &tree.nodes[sel_id];
        egui::Frame::new()
            .fill(p.surface_container_high)
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(12, 6))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    m3_chip(
                        ui,
                        &format_bytes(node.size),
                        p.primary_container,
                        p.on_primary_container,
                    );
                    ui.label(RichText::new(&node.path).monospace().small().strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if state.confirm_recycle_node == Some(sel_id) {
                            if ui.small_button("Cancel").clicked() {
                                state.confirm_recycle_node = None;
                            }
                            if ui.small_button(RichText::new("⚠ Confirm Recycle").color(p.error)).clicked() {
                                match move_to_recycle_bin(&node.path) {
                                    Ok(()) => {
                                        state.status_msg = Some(format!("🗑 Moved '{}' to Recycle Bin (rescan to refresh)", node.name));
                                        state.recycle_bin_info = query_recycle_bin();
                                    }
                                    Err(e) => state.status_msg = Some(format!("❌ {e}")),
                                }
                                state.confirm_recycle_node = None;
                            }
                        } else if sel_id != 0 && ui.small_button("🗑 Recycle").clicked() {
                            state.confirm_recycle_node = Some(sel_id);
                        }
                        if ui.small_button("📋 Path").clicked() {
                            ui.ctx().copy_text(node.path.clone());
                            state.status_msg = Some("📋 Copied path to clipboard.".into());
                        }
                        if ui.small_button("⌨ Terminal").clicked() {
                            open_terminal_here(&node.path, node.is_dir);
                        }
                        if ui.small_button("📂 Explorer").clicked() {
                            open_in_explorer(&node.path);
                        }
                        if node.is_dir && sel_id != state.zoom_root && ui.small_button("🔎 Zoom Treemap").clicked() {
                            state.zoom_root = sel_id;
                        }
                    });
                });
            });
    }

    ui.add_space(6.0);

    // View Mode B: Top 100 Largest Files
    if state.view_mode == DiskViewMode::LargestFiles {
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("wds_largest_files_grid")
                .num_columns(5)
                .striped(true)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    for h in ["#", "Size", "Ext", "File Name", "Full Path"] {
                        ui.label(RichText::new(h).small().strong().color(p.on_surface_variant));
                    }
                    ui.end_row();
                    for (idx, lf) in tree.largest_files.iter().enumerate() {
                        ui.label(RichText::new(format!("{}", idx + 1)).monospace().small().weak());
                        ui.label(RichText::new(format_bytes(lf.size)).monospace().small().strong().color(p.primary));
                        let col = tree.ext_colors.get(&lf.ext).copied().unwrap_or([160, 160, 160]);
                        ui.label(RichText::new(if lf.ext.is_empty() { "—" } else { &lf.ext }).monospace().small().color(Color32::from_rgb(col[0], col[1], col[2])));
                        let sel = state.selected_node == Some(lf.node_id);
                        if ui.selectable_label(sel, RichText::new(&lf.name).small().strong()).clicked() {
                            state.selected_node = Some(lf.node_id);
                        }
                        ui.label(RichText::new(&lf.path).monospace().small().color(p.on_surface_variant));
                        ui.end_row();
                    }
                });
        });
        return;
    }

    // View Mode A: Iconic 3-Pane WinDirStat Layout!
    // Bottom Panel = Interactive Cushion Squarified Treemap
    egui::TopBottomPanel::bottom("wds_treemap_panel")
        .resizable(true)
        .default_height(280.0)
        .min_height(180.0)
        .show_inside(ui, |ui| {
            // Breadcrumb & Zoom Bar
            let zoom_id = state.zoom_root.min(tree.nodes.len() - 1);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("SQUARIFIED CUSHION TREEMAP").size(11.0).strong().color(p.primary));
                ui.label(RichText::new(format!("({} • scanned in {:.2}s)", tree.nodes[zoom_id].path, tree.scan_secs)).small().color(p.on_surface_variant));
                if zoom_id != 0 {
                    if let Some(parent_id) = tree.nodes[zoom_id].parent {
                        if ui.small_button("⬆ Up Level").clicked() {
                            state.zoom_root = parent_id;
                        }
                    }
                    if ui.small_button("🏠 Root").clicked() {
                        state.zoom_root = 0;
                    }
                }
                if let Some(ref ext) = state.highlight_ext.clone() {
                    m3_chip(ui, &format!("Highlighting .{ext}"), p.primary_container, p.on_primary_container);
                    if ui.small_button("✕ Clear Filter").clicked() {
                        state.highlight_ext = None;
                    }
                }
            });

            let avail = ui.available_size();
            let (rect, response) = ui.allocate_exact_size(Vec2::new(avail.x.max(100.0), avail.y.max(140.0)), Sense::click());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 10.0, Color32::from_rgb(10, 12, 16));

            let tiles = compute_squarified_treemap(&tree, zoom_id, rect.left() + 2.0, rect.top() + 2.0, rect.width() - 4.0, rect.height() - 4.0, 1800);

            let hover_pos = response.hover_pos();
            let mut hovered_tile: Option<&crate::pro::windirstat::TreemapTile> = None;

            for t in &tiles {
                let r = Rect::from_min_size(Pos2::new(t.x, t.y), Vec2::new(t.w, t.h));
                let mut base = Color32::from_rgb(t.color[0], t.color[1], t.color[2]);

                // Dim non-matching tiles when an extension is highlighted in the right pane!
                let dimmed = match &state.highlight_ext {
                    Some(he) => t.ext != *he,
                    None => false,
                };
                if dimmed {
                    base = base.gamma_multiply(0.22);
                }

                // Draw Cushion-Shaded Rectangle (iconic WinDirStat look!)
                painter.rect_filled(r, 1.5, base);
                if state.cushion_shading && t.w >= 5.0 && t.h >= 5.0 {
                    // Top-left bright cushion highlight + inner sheen + bottom-right shadow
                    let hi = Color32::from_rgba_unmultiplied(255, 255, 255, if dimmed { 14 } else { 58 });
                    let lo = Color32::from_rgba_unmultiplied(0, 0, 0, if dimmed { 40 } else { 110 });
                    painter.line_segment([r.left_top(), r.right_top()], Stroke::new(1.0_f32, hi));
                    painter.line_segment([r.left_top(), r.left_bottom()], Stroke::new(1.0_f32, hi));
                    painter.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0_f32, lo));
                    painter.line_segment([r.right_top(), r.right_bottom()], Stroke::new(1.0_f32, lo));
                    if t.w >= 14.0 && t.h >= 14.0 {
                        let sheen = Rect::from_min_size(
                            Pos2::new(r.left() + 2.0, r.top() + 2.0),
                            Vec2::new((r.width() * 0.45).max(2.0), (r.height() * 0.35).max(2.0)),
                        );
                        painter.rect_filled(sheen, 2.0, Color32::from_rgba_unmultiplied(255, 255, 255, if dimmed { 6 } else { 24 }));
                    }
                }

                if state.selected_node == Some(t.node_id) {
                    painter.rect_stroke(r, 1.5, Stroke::new(2.0_f32, Color32::WHITE), egui::StrokeKind::Inside);
                }

                if let Some(hp) = hover_pos {
                    if r.contains(hp) {
                        hovered_tile = Some(t);
                    }
                }
            }

            if let Some(ht) = hovered_tile {
                let hr = Rect::from_min_size(Pos2::new(ht.x, ht.y), Vec2::new(ht.w, ht.h));
                painter.rect_stroke(hr, 1.5, Stroke::new(1.8_f32, Color32::from_rgb(253, 214, 99)), egui::StrokeKind::Inside);
                let hnode = &tree.nodes[ht.node_id];
                let pct = hnode.size as f64 / total_root_bytes as f64 * 100.0;
                response.clone().on_hover_text(format!(
                    "{}\nSize: {} ({pct:.2}%)\nPath: {}",
                    hnode.name,
                    format_bytes(hnode.size),
                    hnode.path
                ));

                if response.clicked() {
                    state.selected_node = Some(ht.node_id);
                    // Expand ancestors so it's visible in the directory tree!
                    let mut cur = tree.nodes[ht.node_id].parent;
                    while let Some(pid) = cur {
                        state.expanded_dirs.insert(pid);
                        cur = tree.nodes[pid].parent;
                    }
                }
                if response.double_clicked() {
                    if hnode.is_dir {
                        state.zoom_root = ht.node_id;
                    } else if let Some(pid) = hnode.parent {
                        state.zoom_root = pid;
                    }
                }
            }
        });

    // Top-Right Panel = Color-Coded Extension Statistics List
    egui::SidePanel::right("wds_ext_panel")
        .resizable(true)
        .default_width(300.0)
        .min_width(220.0)
        .show_inside(ui, |ui| {
            ui.label(RichText::new("FILE EXTENSIONS (CLICK TO HIGHLIGHT)").size(11.0).strong().color(p.primary));
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                egui::Grid::new("wds_ext_grid")
                    .num_columns(5)
                    .striped(true)
                    .spacing([8.0, 4.0])
                    .show(ui, |ui| {
                        for h in ["", "Ext", "Size", "%", "Files"] {
                            ui.label(RichText::new(h).small().weak());
                        }
                        ui.end_row();
                        for ext in tree.extensions.iter().take(60) {
                            let sw = Color32::from_rgb(ext.color[0], ext.color[1], ext.color[2]);
                            let (r, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
                            ui.painter().rect_filled(r, 3.0, sw);

                            let active = state.highlight_ext.as_deref() == Some(ext.ext.as_str());
                            let lbl = if ext.ext.is_empty() { "(none)".to_string() } else { format!(".{}", ext.ext) };
                            if ui
                                .selectable_label(active, RichText::new(lbl).monospace().small().strong())
                                .on_hover_text(ext.description)
                                .clicked()
                            {
                                state.highlight_ext = if active { None } else { Some(ext.ext.clone()) };
                            }

                            ui.label(RichText::new(format_bytes(ext.total_bytes)).monospace().small());
                            let pct = ext.total_bytes as f64 / total_root_bytes as f64 * 100.0;
                            ui.label(RichText::new(format!("{pct:.1}%")).monospace().small().weak());
                            ui.label(RichText::new(ext.file_count.to_string()).monospace().small().weak());
                            ui.end_row();
                        }
                    });
            });
        });

    // Top-Left Main Panel = Expandable Size-Sorted Directory Tree
    egui::CentralPanel::default().show_inside(ui, |ui| {
        ui.label(RichText::new("DIRECTORY TREE (SORTED BY SIZE)").size(11.0).strong().color(p.primary));
        ui.separator();
        egui::ScrollArea::vertical().show(ui, |ui| {
            render_tree_node(ui, &tree, 0, 0, total_root_bytes, p, state);
        });
    });
}

fn render_tree_node(
    ui: &mut Ui,
    tree: &DiskTree,
    node_id: usize,
    depth: usize,
    root_total: u64,
    p: M3Palette,
    state: &mut WinDirStatUiState,
) {
    let node = &tree.nodes[node_id];
    let parent_total = node
        .parent
        .map(|pid| tree.nodes[pid].size.max(1))
        .unwrap_or(root_total);
    let frac = (node.size as f64 / parent_total as f64).clamp(0.0, 1.0) as f32;
    let pct_root = node.size as f64 / root_total as f64 * 100.0;
    let is_expanded = state.expanded_dirs.contains(&node_id);
    let is_selected = state.selected_node == Some(node_id);

    ui.horizontal(|ui| {
        ui.add_space((depth as f32) * 14.0);
        if node.is_dir && !node.children.is_empty() {
            if ui.small_button(if is_expanded { "-" } else { "+" }).clicked() {
                if is_expanded {
                    state.expanded_dirs.remove(&node_id);
                } else {
                    state.expanded_dirs.insert(node_id);
                }
            }
        } else {
            ui.add_space(22.0);
        }

        let icon = if node.is_dir { "📁" } else { "📄" };
        if ui
            .selectable_label(is_selected, RichText::new(format!("{icon} {}", node.name)).small().strong())
            .clicked()
        {
            state.selected_node = Some(node_id);
        }

        // Subtree % visual bar
        let (rect, _) = ui.allocate_exact_size(Vec2::new(64.0, 8.0), Sense::hover());
        ui.painter().rect_filled(rect, 3.0, p.surface_container_highest);
        let fill_col = if node.is_dir {
            p.primary
        } else {
            let c = tree.ext_colors.get(&node.ext).copied().unwrap_or([168, 199, 250]);
            Color32::from_rgb(c[0], c[1], c[2])
        };
        let fill = Rect::from_min_max(rect.min, Pos2::new(rect.left() + rect.width() * frac, rect.bottom()));
        ui.painter().rect_filled(fill, 3.0, fill_col);

        ui.label(RichText::new(format_bytes(node.size)).monospace().small());
        ui.label(RichText::new(format!("({pct_root:.1}%)")).monospace().small().color(p.on_surface_variant));
        if node.is_dir {
            ui.label(RichText::new(format!("{} files", node.file_count)).small().weak());
        }
    });

    if node.is_dir && is_expanded {
        for &cid in node.children.iter().take(60) {
            render_tree_node(ui, tree, cid, depth + 1, root_total, p, state);
        }
    }
}

fn reset_selection_and_scan(state: &mut WinDirStatUiState) {
    state.expanded_dirs.clear();
    state.expanded_dirs.insert(0);
    state.selected_node = Some(0);
    state.zoom_root = 0;
    state.highlight_ext = None;
    state.confirm_recycle_node = None;
    state.status_msg = None;
    state.recycle_bin_info = query_recycle_bin();
    state.engine.start_scan(state.target_path.trim().to_string());
}
