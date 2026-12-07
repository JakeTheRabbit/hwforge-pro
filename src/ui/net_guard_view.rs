use crate::model::TelemetrySnapshot;
use crate::pro::net_guard::NetGuardEngine;
use crate::ui::help_kb::{eli5_badge, Eli5Ext};
use crate::ui::m3::{m3_card, m3_chip, M3Palette};
use crate::ui::table_kit::{
    render_resizable_table, CellVal, ResizableTableState, TableColDef, TableRowData,
};
use egui::{RichText, Ui};
use std::time::{Duration, Instant};

const NET_COLS: &[TableColDef] = &[
    TableColDef::new("Proto", 54.0, false, true),
    TableColDef::new("Process", 145.0, false, false),
    TableColDef::new("PID", 60.0, true, true),
    TableColDef::new("Scope", 96.0, false, false),
    TableColDef::new("Service", 86.0, false, true),
    TableColDef::new("Remote IP:Port", 156.0, false, true),
    TableColDef::new("Reverse DNS Host", 195.0, false, true),
    TableColDef::new("Local Port", 78.0, true, true),
    TableColDef::new("State", 96.0, false, true),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetGuardSubView {
    LiveSockets,
    AppMapAndFirewall,
    WatchdogAlerts,
}

pub struct NetGuardUiState {
    pub engine: NetGuardEngine,
    pub sub_view: NetGuardSubView,
    pub scope_filter: u8, // 0=All, 1=Public WAN, 2=Listening, 3=Private LAN
    pub table: ResizableTableState,
    pub last_refresh: Instant,
    pub initialized: bool,
}

impl Default for NetGuardUiState {
    fn default() -> Self {
        Self {
            engine: NetGuardEngine::default(),
            sub_view: NetGuardSubView::LiveSockets,
            scope_filter: 0,
            table: ResizableTableState::new(NET_COLS, 3, false),
            last_refresh: Instant::now() - Duration::from_secs(10),
            initialized: false,
        }
    }
}

pub fn render_net_guard(
    ui: &mut Ui,
    snap: &TelemetrySnapshot,
    p: M3Palette,
    st: &mut NetGuardUiState,
) {
    if !st.initialized {
        st.initialized = true;
        st.engine.refresh_firewall_rules();
        st.engine.refresh(snap);
        st.last_refresh = Instant::now();
    } else if st.last_refresh.elapsed() >= Duration::from_secs(2) {
        st.engine.refresh(snap);
        st.last_refresh = Instant::now();
    }

    let pub_cnt = st.engine.connections.iter().filter(|c| c.scope == "Public WAN").count();
    let lis_cnt = st.engine.connections.iter().filter(|c| c.scope == "Listening").count();

    m3_card(ui, p, "", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("NET GUARD — LIVE SOCKET INSPECTOR, REVERSE-DNS & 1-CLICK WINDOWS FIREWALL")
                    .size(11.0)
                    .strong()
                    .color(p.on_surface_variant),
            );
            eli5_badge(ui, "netguard_scopes");
            eli5_badge(ui, "netguard_firewall");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                m3_chip(ui, &format!("{} Sockets ({pub_cnt} WAN • {lis_cnt} Listen)", st.engine.connections.len()), p.surface_container_high, p.on_surface_variant);
                m3_chip(ui, &format!("{} Firewall Blocks", st.engine.blocked_rules.len()), p.surface_container_high, if st.engine.blocked_rules.is_empty() { p.on_surface_variant } else { p.error });
            });
        });
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            for (sv, lbl, key) in [
                (NetGuardSubView::LiveSockets, "Live Sockets & Reverse-DNS".to_string(), "netguard_scopes"),
                (NetGuardSubView::AppMapAndFirewall, "Per-App Map & Firewall Control".to_string(), "netguard_firewall"),
                (NetGuardSubView::WatchdogAlerts, format!("New External Alerts ({})", st.engine.alerts.len()), "netguard_watchdog"),
            ] {
                let active = st.sub_view == sv;
                let btn = egui::Button::new(
                    RichText::new(lbl).size(11.5).strong().color(if active { p.on_primary } else { p.on_surface_variant }),
                )
                .fill(if active { p.primary } else { p.surface_container_high });
                if ui.add(btn).eli5(key).clicked() {
                    st.sub_view = sv;
                }
            }
            if ui
                .button("Refresh Now")
                .eli5_inline(
                    "Force Refresh Sockets & Firewall Rules",
                    "Immediately re-reads all open TCP/UDP connections and your active Windows Firewall block rules.",
                    "Net Guard auto-refreshes every 2 seconds; click this right after blocking/unblocking an app to verify.",
                    "Read-only snapshot.",
                )
                .clicked()
            {
                st.engine.refresh_firewall_rules();
                st.engine.refresh(snap);
                st.last_refresh = Instant::now();
            }
        });

        if let Some(ref msg) = st.engine.action_status {
            ui.add_space(4.0);
            ui.label(RichText::new(msg).size(11.0).color(p.tertiary));
        }
    });

    ui.add_space(8.0);

    match st.sub_view {
        NetGuardSubView::LiveSockets => {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Scope:").size(11.5).color(p.on_surface_variant));
                for (id, lbl) in [(0, "All"), (1, "Public WAN"), (2, "Listening"), (3, "Private LAN")] {
                    if ui.selectable_label(st.scope_filter == id, lbl).clicked() {
                        st.scope_filter = id;
                    }
                }
            });
            ui.add_space(4.0);

            let rows: Vec<TableRowData> = st
                .engine
                .connections
                .iter()
                .enumerate()
                .filter(|(_, c)| match st.scope_filter {
                    1 => c.scope == "Public WAN",
                    2 => c.scope == "Listening",
                    3 => c.scope == "Private LAN",
                    _ => true,
                })
                .map(|(i, c)| {
                    let scope_col = match c.scope.as_str() {
                        "Public WAN" => p.tertiary,
                        "Listening" => p.warning,
                        "Private LAN" => p.success,
                        _ => p.on_surface_variant,
                    };
                    let remote_disp = if c.remote_port > 0 {
                        format!("{}:{}", c.remote_addr, c.remote_port)
                    } else {
                        c.remote_addr.clone()
                    };
                    TableRowData {
                        key: format!("sock_{i}"),
                        cells: vec![
                            CellVal::text(&c.protocol).color(p.on_surface_variant),
                            CellVal::text(&c.process_name).bold(),
                            CellVal::num(c.pid.to_string(), c.pid as f64).color(p.on_surface_variant),
                            CellVal::text(&c.scope).color(scope_col),
                            CellVal::text(&c.service_name).color(p.on_surface),
                            CellVal::text(remote_disp),
                            CellVal::text(if c.remote_host.is_empty() { "—" } else { &c.remote_host })
                                .color(p.on_surface_variant),
                            CellVal::num(c.local_port.to_string(), c.local_port as f64)
                                .color(p.on_surface_variant),
                            CellVal::text(&c.state).color(if c.state == "ESTABLISHED" { p.success } else { p.on_surface_variant }),
                        ],
                    }
                })
                .collect();

            m3_card(ui, p, "", |ui| {
                let h = (ui.available_height() - 12.0).max(220.0);
                render_resizable_table(ui, "net_guard_socks", p, NET_COLS, &rows, &mut st.table, h);
            });
        }
        NetGuardSubView::AppMapAndFirewall => {
            let mut block_req: Option<(String, String)> = None;
            let mut unblock_req: Option<String> = None;

            egui::ScrollArea::vertical().show(ui, |ui| {
                if !st.engine.blocked_rules.is_empty() {
                    m3_card(ui, p, "ACTIVE HWFORGE WINDOWS FIREWALL BLOCK RULES", |ui| {
                        for (rname, prog) in &st.engine.blocked_rules {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(rname).size(11.5).strong().color(p.error));
                                ui.label(RichText::new(prog).size(10.5).monospace().color(p.on_surface_variant));
                                if ui.small_button("Unblock").clicked() {
                                    unblock_req = Some(rname.clone());
                                }
                            });
                        }
                    });
                    ui.add_space(8.0);
                }

                m3_card(ui, p, "WHO IS TALKING TO WHOM — PER-APP NETWORK MAP", |ui| {
                    egui::Grid::new("net_app_map_grid")
                        .striped(true)
                        .spacing([12.0, 5.0])
                        .show(ui, |ui| {
                            for h in ["Application", "WAN / Total", "Listening Ports", "Top Remote Destinations", "Firewall"] {
                                ui.label(RichText::new(h).size(11.0).strong().color(p.on_surface_variant));
                            }
                            ui.end_row();
                            for app in &st.engine.app_summaries {
                                ui.label(RichText::new(&app.process_name).size(11.5).strong().color(p.on_surface));
                                ui.label(
                                    RichText::new(format!("{} WAN / {}", app.public_wan_sockets, app.total_sockets))
                                        .size(11.0)
                                        .monospace()
                                        .color(if app.public_wan_sockets > 0 { p.tertiary } else { p.on_surface_variant }),
                                );
                                let lports: String = app
                                    .listening_ports
                                    .iter()
                                    .take(5)
                                    .map(|p| p.to_string())
                                    .collect::<Vec<_>>()
                                    .join(", ");
                                ui.label(RichText::new(if lports.is_empty() { "—" } else { &lports }).size(10.5).monospace().color(p.warning));
                                let hosts = if app.remote_hosts.is_empty() {
                                    "—".to_string()
                                } else {
                                    app.remote_hosts.join(", ")
                                };
                                ui.label(RichText::new(hosts).size(10.5).color(p.on_surface_variant));

                                if app.is_blocked {
                                    if ui.small_button("Unblock").clicked() {
                                        unblock_req = Some(format!("HWForge Block: {}", app.process_name));
                                    }
                                } else if !app.exe_path.is_empty() {
                                    if ui.small_button(RichText::new("Block Outbound").color(p.error)).clicked() {
                                        block_req = Some((app.process_name.clone(), app.exe_path.clone()));
                                    }
                                } else {
                                    ui.label(RichText::new("System").size(10.5).color(p.on_surface_variant));
                                }
                                ui.end_row();
                            }
                        });
                });
            });

            if let Some((name, path)) = block_req {
                st.engine.block_app_firewall(&name, &path);
            }
            if let Some(rname) = unblock_req {
                st.engine.unblock_app_firewall(&rname);
            }
        }
        NetGuardSubView::WatchdogAlerts => {
            m3_card(ui, p, "NEW EXTERNAL WAN CONNECTION WATCHDOG LOG", |ui| {
                if st.engine.alerts.is_empty() {
                    ui.label(RichText::new("Watching for newly opened external WAN connections...").size(11.5).color(p.on_surface_variant));
                } else {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        egui::Grid::new("net_watchdog_grid")
                            .striped(true)
                            .spacing([14.0, 4.0])
                            .show(ui, |ui| {
                                for h in ["Time", "Application", "Service", "New Remote Destination"] {
                                    ui.label(RichText::new(h).size(11.0).strong().color(p.on_surface_variant));
                                }
                                ui.end_row();
                                for a in &st.engine.alerts {
                                    ui.label(RichText::new(&a.timestamp).size(11.0).monospace().color(p.on_surface_variant));
                                    ui.label(RichText::new(&a.process_name).size(11.5).strong().color(p.on_surface));
                                    ui.label(RichText::new(&a.service).size(11.0).monospace().color(p.tertiary));
                                    ui.label(RichText::new(&a.remote).size(11.0).monospace().color(p.on_surface));
                                    ui.end_row();
                                }
                            });
                    });
                }
            });
        }
    }
}
