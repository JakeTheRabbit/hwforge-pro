use crate::ui::help_kb::Eli5Ext;
use crate::ui::m3::M3Palette;
use egui::{Color32, CornerRadius, CursorIcon, Margin, RichText, Sense, Stroke, Ui, Vec2};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct TableColDef {
    pub title: &'static str,
    pub default_width: f32,
    pub numeric: bool,
    pub monospace: bool,
}

impl TableColDef {
    pub const fn new(title: &'static str, default_width: f32, numeric: bool, monospace: bool) -> Self {
        Self {
            title,
            default_width,
            numeric,
            monospace,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CellVal {
    pub text: String,
    pub sort_num: Option<f64>,
    pub color: Option<Color32>,
    pub bold: bool,
}

impl CellVal {
    pub fn text(s: impl Into<String>) -> Self {
        Self {
            text: s.into(),
            sort_num: None,
            color: None,
            bold: false,
        }
    }

    pub fn num(s: impl Into<String>, val: f64) -> Self {
        Self {
            text: s.into(),
            sort_num: Some(val),
            color: None,
            bold: false,
        }
    }

    pub fn color(mut self, c: Color32) -> Self {
        self.color = Some(c);
        self
    }

    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
}

pub struct ResizableTableState {
    pub col_widths: Vec<f32>,
    pub col_filters: Vec<String>,
    pub global_search: String,
    pub show_col_filters: bool,
    pub sort_col: usize,
    pub sort_desc: bool,
    pub selected_key: Option<String>,
    pub copy_toast: Option<(String, Instant)>,
}

impl ResizableTableState {
    pub fn new(cols: &[TableColDef], default_sort_col: usize, default_desc: bool) -> Self {
        Self {
            col_widths: cols.iter().map(|c| c.default_width).collect(),
            col_filters: vec![String::new(); cols.len()],
            global_search: String::new(),
            show_col_filters: false,
            sort_col: default_sort_col,
            sort_desc: default_desc,
            selected_key: None,
            copy_toast: None,
        }
    }

    pub fn ensure_len(&mut self, cols: &[TableColDef]) {
        if self.col_widths.len() != cols.len() {
            self.col_widths = cols.iter().map(|c| c.default_width).collect();
        }
        if self.col_filters.len() != cols.len() {
            self.col_filters = vec![String::new(); cols.len()];
        }
    }

    pub fn active_filter_count(&self) -> usize {
        self.col_filters.iter().filter(|f| !f.trim().is_empty()).count()
            + usize::from(!self.global_search.trim().is_empty())
    }

    pub fn clear_filters(&mut self) {
        self.global_search.clear();
        for f in &mut self.col_filters {
            f.clear();
        }
    }

    pub fn reset_widths(&mut self, cols: &[TableColDef]) {
        self.col_widths = cols.iter().map(|c| c.default_width).collect();
    }

    pub fn set_copied(&mut self, ui: &Ui, text: String, label: &str) {
        ui.ctx().copy_text(text);
        self.copy_toast = Some((format!("Copied {label}"), Instant::now()));
    }
}

pub struct TableRowData {
    pub key: String,
    pub cells: Vec<CellVal>,
}

/// Evaluate rich filter expressions:
/// - `>50`, `>=50`, `< -60`, `<=10`, `=128` against numeric cell value (or parsed number)
/// - `!foo` excludes rows containing `foo`
/// - `a | b` matches either `a` or `b`
/// - plain text substring (case-insensitive)
pub fn cell_matches_filter(cell: &CellVal, raw_filter: &str) -> bool {
    let f = raw_filter.trim();
    if f.is_empty() {
        return true;
    }

    // OR expression: `a | b`
    if f.contains('|') {
        return f.split('|').any(|part| cell_matches_filter(cell, part));
    }

    // Negation: `!foo`
    if let Some(rest) = f.strip_prefix('!') {
        let r = rest.trim();
        if r.is_empty() {
            return true;
        }
        return !cell_matches_filter(cell, r);
    }

    // Numeric comparisons: >=, <=, >, <, =
    let num_val = cell.sort_num.or_else(|| extract_leading_number(&cell.text));
    if let Some(val) = num_val {
        if let Some(rest) = f.strip_prefix(">=") {
            if let Ok(t) = rest.trim().parse::<f64>() {
                return val >= t;
            }
        } else if let Some(rest) = f.strip_prefix("<=") {
            if let Ok(t) = rest.trim().parse::<f64>() {
                return val <= t;
            }
        } else if let Some(rest) = f.strip_prefix('>') {
            if let Ok(t) = rest.trim().parse::<f64>() {
                return val > t;
            }
        } else if let Some(rest) = f.strip_prefix('<') {
            if let Ok(t) = rest.trim().parse::<f64>() {
                return val < t;
            }
        } else if let Some(rest) = f.strip_prefix('=') {
            if let Ok(t) = rest.trim().parse::<f64>() {
                return (val - t).abs() < 1e-6;
            }
        }
    }

    cell.text.to_lowercase().contains(&f.to_lowercase())
}

fn extract_leading_number(s: &str) -> Option<f64> {
    let mut started = false;
    let mut buf = String::new();
    for ch in s.chars() {
        if !started {
            if ch.is_ascii_digit() || ch == '-' || ch == '.' {
                started = true;
                buf.push(ch);
            }
        } else if ch.is_ascii_digit() || ch == '.' {
            buf.push(ch);
        } else {
            break;
        }
    }
    buf.parse::<f64>().ok()
}

pub fn format_row_pretty(cols: &[TableColDef], cells: &[CellVal]) -> String {
    let mut out = String::new();
    for (c, v) in cols.iter().zip(cells.iter()) {
        out.push_str(&format!("{}: {}\n", c.title, v.text));
    }
    out.trim_end().to_string()
}

pub fn format_row_tsv(cells: &[CellVal]) -> String {
    cells
        .iter()
        .map(|c| c.text.replace(['\t', '\n', '\r'], " "))
        .collect::<Vec<_>>()
        .join("\t")
}

pub fn format_table_tsv(cols: &[TableColDef], rows: &[&TableRowData]) -> String {
    let mut out = cols.iter().map(|c| c.title).collect::<Vec<_>>().join("\t");
    out.push('\n');
    for r in rows {
        out.push_str(&format_row_tsv(&r.cells));
        out.push('\n');
    }
    out
}

pub fn format_table_markdown(cols: &[TableColDef], rows: &[&TableRowData]) -> String {
    let mut out = String::new();
    out.push('|');
    for c in cols {
        out.push_str(&format!(" {} |", c.title));
    }
    out.push('\n');
    out.push('|');
    for c in cols {
        out.push_str(if c.numeric { " ---: |" } else { " :--- |" });
    }
    out.push('\n');
    for r in rows {
        out.push('|');
        for cell in &r.cells {
            let safe = cell.text.replace('|', "\\|").replace('\n', " ");
            out.push_str(&format!(" {safe} |"));
        }
        out.push('\n');
    }
    out
}

/// Renders a complete shadcn/ui Resizable, Multi-Filterable, Sortable, Copy-Friendly DataTable.
/// Returns `Some(selected_row_key)` if the user clicked a row to select/toggle it.
pub fn render_resizable_table(
    ui: &mut Ui,
    id_salt: &str,
    p: M3Palette,
    cols: &[TableColDef],
    rows: &[TableRowData],
    st: &mut ResizableTableState,
    max_height: f32,
) -> Option<String> {
    st.ensure_len(cols);

    // Filter rows using global search + EVERY column filter simultaneously
    let gq = st.global_search.trim().to_lowercase();
    let mut filtered: Vec<&TableRowData> = rows
        .iter()
        .filter(|row| {
            let global_ok = gq.is_empty()
                || row
                    .cells
                    .iter()
                    .any(|c| c.text.to_lowercase().contains(&gq));
            if !global_ok {
                return false;
            }
            for (ci, flt) in st.col_filters.iter().enumerate() {
                if !flt.trim().is_empty() {
                    if let Some(cell) = row.cells.get(ci) {
                        if !cell_matches_filter(cell, flt) {
                            return false;
                        }
                    }
                }
            }
            true
        })
        .collect();

    // Sort filtered rows
    let scol = st.sort_col.min(cols.len().saturating_sub(1));
    let sdesc = st.sort_desc;
    filtered.sort_by(|a, b| {
        let ca = a.cells.get(scol);
        let cb = b.cells.get(scol);
        let ord = match (ca, cb) {
            (Some(x), Some(y)) => match (x.sort_num, y.sort_num) {
                (Some(nx), Some(ny)) => nx.partial_cmp(&ny).unwrap_or(std::cmp::Ordering::Equal),
                _ => x.text.to_lowercase().cmp(&y.text.to_lowercase()),
            },
            _ => std::cmp::Ordering::Equal,
        };
        if sdesc { ord.reverse() } else { ord }
    });

    // ─── Table Toolbar (Search, All-Column Filters Toggle, Copy Table, Reset Cols) ──
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut st.global_search)
                .hint_text("Search all columns...")
                .desired_width(180.0),
        )
        .eli5_inline(
            "Global Table Search",
            "Instantly hides any row that doesn't contain what you type anywhere across all columns.",
            "Lets you zero in on a specific app, port, sensor, or error message in milliseconds.",
            "Display filter only — never deletes or changes any underlying data.",
        );

        let fcnt = st.active_filter_count();
        let flt_lbl = if fcnt > 0 {
            format!("Column Filters ({fcnt})")
        } else {
            "Column Filters".to_string()
        };
        let flt_btn = egui::Button::new(
            RichText::new(flt_lbl)
                .size(11.0)
                .color(if st.show_col_filters || fcnt > 0 {
                    p.on_primary
                } else {
                    p.on_surface_variant
                }),
        )
        .fill(if st.show_col_filters || fcnt > 0 {
            p.primary
        } else {
            p.surface_container_high
        });
        if ui
            .add(flt_btn)
            .eli5_inline(
                "Per-Column Smart Filters",
                "Opens an individual filter box under every column header. Supports math operators (>50, <=70), exclusions (!chrome), and OR lists (tcp|udp).",
                "Find exact needles in huge tables — like 'only Public WAN ports > 1024 excluding chrome'.",
                "Non-destructive visual filter. Click 'Clear Filters' anytime to show everything again.",
            )
            .clicked()
        {
            st.show_col_filters = !st.show_col_filters;
        }

        if fcnt > 0
            && ui
                .small_button("Clear Filters")
                .eli5_inline(
                    "Clear All Column Filters",
                    "Resets every active column filter back to blank so all rows reappear.",
                    "Quickly undo narrow filtering without clearing boxes one by one.",
                    "Display only.",
                )
                .clicked()
        {
            st.clear_filters();
        }

        ui.separator();
        if ui
            .small_button("Copy Markdown")
            .eli5_inline(
                "Copy Filtered Table as Markdown",
                "Copies every currently visible row into a neat GitHub/Reddit/Notion-ready Markdown table.",
                "Great for sharing clean tables in bug reports, Discord help channels, or documentation.",
                "Clipboard only — respects your current sort order and active filters.",
            )
            .clicked()
        {
            let md = format_table_markdown(cols, &filtered);
            st.set_copied(ui, md, &format!("{} rows (Markdown)", filtered.len()));
        }
        if ui
            .small_button("Copy Excel/TSV")
            .eli5_inline(
                "Copy Filtered Table for Excel / Google Sheets",
                "Copies visible rows as Tab-Separated Values (TSV) that paste cleanly into spreadsheet cells.",
                "Lets you chart, pivot, or archive live data in Excel or Google Sheets in one paste.",
                "Clipboard only.",
            )
            .clicked()
        {
            let tsv = format_table_tsv(cols, &filtered);
            st.set_copied(ui, tsv, &format!("{} rows (Excel TSV)", filtered.len()));
        }
        if ui
            .small_button("Reset Cols")
            .eli5_inline(
                "Reset Column Widths",
                "Restores all dragged column widths back to their factory defaults (drag any header divider to resize).",
                "Handy if you squeezed a column too narrow while resizing.",
                "Layout reset only.",
            )
            .clicked()
        {
            st.reset_widths(cols);
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format!("{} / {} rows", filtered.len(), rows.len()))
                    .size(10.5)
                    .monospace()
                    .color(p.on_surface_variant),
            );
            if let Some((ref msg, ts)) = st.copy_toast {
                if ts.elapsed() < Duration::from_secs(3) {
                    ui.label(RichText::new(msg).size(10.5).strong().color(p.success));
                }
            }
        });
    });

    ui.add_space(4.0);

    let mut clicked_row_key: Option<String> = None;
    let total_w: f32 = st.col_widths.iter().sum::<f32>() + (cols.len() as f32 * 6.0);

    egui::ScrollArea::both()
        .id_salt(format!("{id_salt}_scroll"))
        .max_height(max_height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_min_width(total_w.max(ui.available_width()));

            // ─── Resizable Sortable Header Row ────────────────────────────────
            egui::Frame::new()
                .fill(p.surface_container_high)
                .stroke(Stroke::new(1.0_f32, p.outline_variant))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(4, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        for (ci, col) in cols.iter().enumerate() {
                            let w = st.col_widths[ci];
                            let is_sort = st.sort_col == ci;
                            let arrow = if is_sort {
                                if st.sort_desc { " (v)" } else { " (^)" }
                            } else {
                                ""
                            };
                            let (hrect, hresp) =
                                ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click());
                            if hresp.hovered() {
                                ui.painter().rect_filled(
                                    hrect,
                                    CornerRadius::same(4),
                                    p.surface_container_highest,
                                );
                            }
                            ui.painter().text(
                                egui::pos2(hrect.left() + 6.0, hrect.center().y),
                                egui::Align2::LEFT_CENTER,
                                format!("{}{arrow}", col.title),
                                egui::FontId::proportional(11.0),
                                if is_sort { p.on_surface } else { p.on_surface_variant },
                            );
                            if hresp.on_hover_text("Click to sort • Drag right divider to resize column").clicked() {
                                if st.sort_col == ci {
                                    st.sort_desc = !st.sort_desc;
                                } else {
                                    st.sort_col = ci;
                                    st.sort_desc = col.numeric;
                                }
                            }

                            // Interactive drag-resize handle between columns!
                            let (drect, dresp) =
                                ui.allocate_exact_size(Vec2::new(6.0, 22.0), Sense::click_and_drag());
                            if dresp.hovered() || dresp.dragged() {
                                ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                                ui.painter().line_segment(
                                    [
                                        egui::pos2(drect.center().x, drect.top() + 2.0),
                                        egui::pos2(drect.center().x, drect.bottom() - 2.0),
                                    ],
                                    Stroke::new(2.0_f32, p.primary),
                                );
                            } else {
                                ui.painter().line_segment(
                                    [
                                        egui::pos2(drect.center().x, drect.top() + 4.0),
                                        egui::pos2(drect.center().x, drect.bottom() - 4.0),
                                    ],
                                    Stroke::new(1.0_f32, p.outline_variant),
                                );
                            }
                            if dresp.dragged() {
                                st.col_widths[ci] =
                                    (st.col_widths[ci] + dresp.drag_delta().x).clamp(44.0, 720.0);
                            }
                            if dresp.double_clicked() {
                                st.col_widths[ci] = col.default_width;
                            }
                        }
                    });
                });

            // ─── Optional Per-Column Filter Row (Filter EVERY Column!) ────────
            if st.show_col_filters {
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.add_space(4.0);
                    for (ci, col) in cols.iter().enumerate() {
                        let w = (st.col_widths[ci] - 2.0).max(38.0);
                        let hint = if col.numeric { ">0, <50.." } else { "filter.." };
                        ui.add_sized(
                            [w, 22.0],
                            egui::TextEdit::singleline(&mut st.col_filters[ci])
                                .hint_text(hint)
                                .font(egui::TextStyle::Small),
                        );
                    }
                });
            }

            ui.add_space(2.0);

            // ─── Data Rows (With Click-to-Select + Right-Click & Double-Click Pretty Copy!) ──
            let row_h = 24.0;
            let mut copy_action: Option<(String, String)> = None;

            for (ri, row) in filtered.iter().enumerate() {
                let is_sel = st.selected_key.as_deref() == Some(row.key.as_str());
                let row_bg = if is_sel {
                    p.secondary_container
                } else if ri % 2 == 1 {
                    p.surface_container_low
                } else {
                    Color32::TRANSPARENT
                };

                egui::Frame::new()
                    .fill(row_bg)
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::symmetric(4, 1))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            for (ci, col) in cols.iter().enumerate() {
                                let w = st.col_widths[ci];
                                let cell = row.cells.get(ci);
                                let text = cell.map(|c| c.text.as_str()).unwrap_or("—");
                                let col_fg = cell
                                    .and_then(|c| c.color)
                                    .unwrap_or(if is_sel { p.on_surface } else { p.on_surface });
                                let font = if col.monospace {
                                    egui::FontId::monospace(11.0)
                                } else {
                                    egui::FontId::proportional(11.5)
                                };

                                let (crect, cresp) =
                                    ui.allocate_exact_size(Vec2::new(w + 6.0, row_h), Sense::click());
                                if cresp.hovered() {
                                    ui.painter().rect_filled(
                                        crect,
                                        CornerRadius::same(3),
                                        p.surface_container_high.gamma_multiply(0.55),
                                    );
                                }

                                // Clip cell text neatly to column width so expanding/shrinking works smoothly!
                                let clip_painter = ui.painter().with_clip_rect(crect.shrink2(Vec2::new(4.0, 0.0)));
                                clip_painter.text(
                                    egui::pos2(crect.left() + 6.0, crect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    text,
                                    font,
                                    col_fg,
                                );

                                if cresp.clicked() {
                                    clicked_row_key = Some(row.key.clone());
                                }
                                if cresp.double_clicked() {
                                    copy_action = Some((
                                        text.to_string(),
                                        format!("{}: {}", col.title, text),
                                    ));
                                }
                                cresp.context_menu(|ui| {
                                    if ui.button(format!("Copy Cell ({})", truncate_for_menu(text))).clicked() {
                                        copy_action = Some((text.to_string(), col.title.to_string()));
                                        ui.close_menu();
                                    }
                                    if ui.button("Copy Row (Key: Value)").clicked() {
                                        copy_action = Some((
                                            format_row_pretty(cols, &row.cells),
                                            "row (Key: Value)".to_string(),
                                        ));
                                        ui.close_menu();
                                    }
                                    if ui.button("Copy Row (Excel / TSV)").clicked() {
                                        copy_action = Some((
                                            format_row_tsv(&row.cells),
                                            "row (Excel TSV)".to_string(),
                                        ));
                                        ui.close_menu();
                                    }
                                    if ui.button("Copy Row (Markdown)").clicked() {
                                        let md = format_table_markdown(cols, &[*row]);
                                        copy_action = Some((md, "row (Markdown)".to_string()));
                                        ui.close_menu();
                                    }
                                });
                            }
                        });
                    });
            }

            if let Some((txt, lbl)) = copy_action {
                st.set_copied(ui, txt, &lbl);
            }
        });

    if let Some(ref k) = clicked_row_key {
        st.selected_key = if st.selected_key.as_deref() == Some(k.as_str()) {
            None
        } else {
            Some(k.clone())
        };
    }

    clicked_row_key
}

fn truncate_for_menu(s: &str) -> String {
    if s.len() > 26 {
        format!("{}..", &s[..24])
    } else {
        s.to_string()
    }
}

/// Click-or-right-click copyable Key/Value row for cards & detail views (pastes cleanly as `Key: Value`).
pub fn copyable_kv_row(ui: &mut Ui, p: M3Palette, k: &str, v: &str) {
    let resp = ui
        .horizontal(|ui| {
            ui.label(RichText::new(format!("{k}:")).size(11.5).color(p.on_surface_variant));
            let val_resp = ui
                .add(
                    egui::Label::new(RichText::new(v).size(11.5).strong().color(p.on_surface))
                        .sense(Sense::click()),
                )
                .on_hover_text("Click to copy value • Right-click for 'Key: Value'");
            if val_resp.clicked() {
                ui.ctx().copy_text(v.to_string());
            }
            val_resp.context_menu(|ui| {
                if ui.button("Copy Value").clicked() {
                    ui.ctx().copy_text(v.to_string());
                    ui.close_menu();
                }
                if ui.button("Copy 'Key: Value'").clicked() {
                    ui.ctx().copy_text(format!("{k}: {v}"));
                    ui.close_menu();
                }
            });
        })
        .response;
    let _ = resp;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rich_column_filters_and_copy_format() {
        let c = CellVal::num("-46 dBm", -46.0);
        assert!(cell_matches_filter(&c, ">-55"));
        assert!(!cell_matches_filter(&c, "<-60"));
        assert!(cell_matches_filter(&c, "dBm"));
        assert!(!cell_matches_filter(&c, "!dBm"));
        assert!(cell_matches_filter(&c, "foo | -46"));

        let cols = [
            TableColDef::new("SSID", 120.0, false, false),
            TableColDef::new("RSSI", 80.0, true, true),
        ];
        let row = TableRowData {
            key: "k1".into(),
            cells: vec![CellVal::text("OfficeWiFi"), c],
        };
        let pretty = format_row_pretty(&cols, &row.cells);
        assert!(pretty.contains("SSID: OfficeWiFi"));
        assert!(pretty.contains("RSSI: -46 dBm"));
        let md = format_table_markdown(&cols, &[&row]);
        assert!(md.contains("| OfficeWiFi | -46 dBm |"));
    }
}
