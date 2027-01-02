use chrono::{Datelike, Duration, FixedOffset, Local, NaiveDate, Timelike, Utc};
use ostat_core::format::{format_bytes, format_minutes, format_rate, format_uptime};
use ostat_core::memory::PressureLevel;
use ostat_core::{TelemetryHistory, TelemetrySnapshot};
use ostat_history::{HistoryRange, HistoryStore};

use crate::cg::{CGRect, Canvas, OwnedCgImage};
use crate::config::AppConfig;
use crate::menubar_widgets::display_refresh_fps;
use crate::theme::{Rgba, ThemeId, ThemePalette};

pub const PANEL_WIDTH: f64 = 368.0;
pub const FLYOUT_W: f64 = 396.0;
pub const FLYOUT_H: f64 = 224.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DetailChartKind {
    CpuHistory,
    CpuCores,
    LoadHistory,
    GpuHistory,
    MemoryPressure,
    SwapHistory,
    DiskActivity,
    NetworkBandwidth,
    SensorsTemp,
    BatteryLevel,
    TrafficSankey,
    PortsSankey,
    FileLocksSankey,
    GeoMap,
    ProcessInspector(i32),
    DeviceInspector,
    SensorMetric,
    DriveDetail,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct HoverFlyoutRegion {
    pub rect: CGRect,
    pub kind: DetailChartKind,
}

pub struct RenderedFlyout {
    pub image: OwnedCgImage,
    pub hits: Vec<HitRegion>,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PanelKind {
    Cpu,
    Memory,
    Disks,
    Network,
    Sensors,
    Battery,
    Time,
    Astronomy,
    Weather,
    Combined,
    Devices,
    Search,
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub enum UiAction {
    SelectRange(HistoryRange),
    CalendarPrevMonth,
    CalendarToday,
    CalendarNextMonth,
    ToggleCompactCalendar,
    CopyText(String),
    CopyPanelJson,
    CopyFlyoutJson,
    RevealPath(String),
    EjectVolume(String),
    LaunchApp(&'static str),
    OpenSettings,
    ToggleTempUnit,
    CycleTheme,
    SetFanPreset(&'static str),
    SelectSensorTab(usize),
    SelectNetworkTab(usize),
    SelectTrafficSankeyMode(usize),
    SelectLanMode(usize),
    SelectLanSubnet(Option<String>),
    PromptCustomLanSubnet,
    PromptCustomToolHost,
    PromptCustomIperf3Host,
    SelectLanHost(Option<String>),
    SelectBonjourService(Option<String>),
    SelectUpnpDevice(Option<String>),
    SelectNetToolKind(usize),
    SelectNetToolTarget(usize),
    SelectPingProto(usize),
    SelectPingCount(usize),
    SelectPortScanMode(usize),
    RunNetTool,
    RunHostPortScan(String, String),
    RunHostPing(String),
    RunHostRoute(String),
    CancelLanScan,
    CancelPortScan,
    CancelPing,
    LookupPublicIpGeo(String),
    RefreshNetInfo,
    FetchExternalIps,
    ScanLan,
    RunSpeedTest,
    CancelSpeedTest,
    SelectSpeedTestMode(usize),
    RunIperf3,
    CancelIperf3,
    SelectIperf3Host(Option<String>),
    SelectIperf3Mode(usize),
    SelectIperf3Streams(u8),
    ToggleIperf3Reverse,
    ToggleIperf3Server,
    SelectDiskTab(usize),
    SelectCpuTab(usize),
    SelectSensorMetric(String, String),
    SelectDrive(String),
    SelectDevicesTab(usize),
    RefreshDevices,
    SelectDevice(String),
    OpenDevicesPanel,
    ToggleQuickSearch,
    CloseQuickSearch,
    QuickSearchJumpPanel(PanelKind, Option<usize>),
    QuickSearchJumpSensor(String, String),
    QuickSearchJumpDevice(String),
    QuickSearchJumpProcess(i32),
    RunTriage,
    SelectTriageStep(Option<u8>),
    SelectDiskBenchVolume(usize),
    SelectDiskBenchMode(usize),
    SelectDiskBenchSize(usize),
    ToggleDiskBenchDirectIo,
    RunDiskBench,
    CancelDiskBench,
    RunSysBench,
    CancelSysBench,
    SelectProcSort(usize),
    InspectProcess(i32),
    SelectProcDetailTab(usize),
    RefreshProcessDetail,
    ArmSignalProcess(i32, bool),
    ConfirmSignalProcess(i32, bool),
    RefreshInspector,
    RefreshInspectorElevated,
    RefreshSpaceMap(Option<String>),
    SpaceMapGoUp,
    SelectTreemapTile(Option<String>),
    DetachCurrentPanel,
    ToggleCollapseDetached,
    ToggleExtendToBottom,
    CloseDetachedPanel,
    ToggleDetachedFloat,
    ToggleFlyout(DetailChartKind),
    CloseFlyout,
    FlyoutSelectRange(HistoryRange),
    FlyoutToggleMapGlobal,
    Quit,
    // Studio 3-Pane Settings actions
    SelectSettingsTab(usize),
    ToggleModule(&'static str),
    CycleModuleStyle(&'static str),
    ToggleTokenPicker,
    AddMenubarToken(&'static str, crate::tokens::MenubarToken),
    RemoveMenubarToken(&'static str, usize),
    ResetMenubarTokens(&'static str),
    ToggleCombinedSection(&'static str),
    CycleProcessCount,
    ToggleCenteredWaveforms,
    SetTheme(ThemeId),
    SetInterval(u64),
    SetPingHost(&'static str),
    ToggleWorldClock(usize),
    SetWeatherPreset(Option<(&'static str, f64, f64)>),
    ToggleAlertRule(usize),
    AdjustAlertThreshold(usize, f64),
    TestNotification,
    ToggleLaunchAtLogin,
    ToggleAutoUpdate,
    InstallUpdate,
    TogglePeerSharing,
    StartPeerPairing,
    RevokeAllPeers,
    ScanMeshPeers,
    PromptPairMeshPeer(String, u16),
    ConnectMeshPeer(String),
    DisconnectMeshPeer,
    RevokeMeshPeer(String),
    ToggleRecordHistory,
    ToggleNotifications,
    TogglePauseMonitoring,
    CycleLanguage,
    ExportConfig,
    ResetAllConfig,
    CheckForUpdates,
}

#[derive(Debug, Clone)]
pub struct HitRegion {
    pub rect: CGRect,
    pub action: UiAction,
}

pub struct PanelUiState {
    pub history_range: HistoryRange,
    pub calendar_month_offset: i32,
    pub sensor_tab: usize,
    pub network_tab: usize,
    pub traffic_sankey_mode: usize, // 0=Hosts (default), 1=Ifaces, 2=Live
    pub disk_tab: usize,
    pub cpu_tab: usize,
    pub proc_sort: usize,
    pub inspector: Option<ostat_core::inspector::InspectorSnapshot>,
    pub net_info: Option<ostat_core::net_analyzer::NetworkAnalyzerInfo>,
    pub public_ip_geo: Option<ostat_core::net_analyzer::IpGeoInfo>,
    pub lan_mode: usize,
    pub lan_subnet: Option<String>,
    pub lan_scan: Option<ostat_core::net_analyzer::LanScanResult>,
    pub bonjour_scan: Option<ostat_core::net_analyzer::BonjourScanResult>,
    pub upnp_scan: Option<ostat_core::net_analyzer::UpnpScanResult>,
    pub selected_lan_host: Option<String>,
    pub selected_bonjour_svc: Option<String>,
    pub selected_upnp_dev: Option<String>,
    pub speed_test_mode: usize, // 0 = Internet (Cloudflare), 1 = LAN / iPerf3
    pub speed_test: Option<ostat_core::net_analyzer::SpeedTestResult>,
    pub iperf3_result: Option<ostat_core::iperf3::Iperf3Result>,
    pub iperf3_host: Option<String>,
    pub iperf3_mode: usize,     // 0 = Both ↓↑, 1 = ↓ Down, 2 = ↑ Up
    pub iperf3_streams: u8,     // 1, 2, or 4 parallel TCP streams
    pub iperf3_reverse: bool,
    pub iperf3_server_on: bool,
    pub busy_lan: bool,
    pub busy_tool: bool,
    pub busy_tool_label: Option<String>,
    pub busy_speed: bool,
    pub busy_iperf3: bool,
    pub busy_disk_bench: bool,
    pub busy_sys_bench: bool,
    pub busy_triage: bool,
    pub busy_spacemap: bool,
    pub busy_inspector: bool,
    pub busy_ext_ip: bool,
    pub anim_tick: u32,
    pub net_tool_kind: usize,   // 0=Ping, 1=DNS, 2=Ports, 3=Route, 4=Whois, 5=MAC, 6=IPCalc
    pub net_tool_target: usize, // 0=Gateway, 1=1.1.1.1, 2=cloudflare.com, 3=Local
    pub custom_tool_host: Option<String>,
    pub ping_proto: usize,      // 0=ICMP, 1=TCP, 2=UDP
    pub ping_count: usize,      // 0=4x, 1=10x, 2=20x
    pub port_scan_mode: usize,  // 0=Common(44), 1=Top1K, 2=All65K
    pub ping_tool: Option<ostat_core::net_analyzer::PingToolResult>,
    pub dns_tool: Option<ostat_core::net_analyzer::DnsLookupResult>,
    pub port_tool: Option<ostat_core::net_analyzer::PortScanResult>,
    pub route_tool: Option<ostat_core::net_analyzer::TracerouteResult>,
    pub whois_tool: Option<ostat_core::net_analyzer::WhoisResult>,
    pub mac_tool: Option<ostat_core::net_analyzer::MacLookupResult>,
    pub ipcalc_tool: Option<ostat_core::net_analyzer::IpCalcResult>,
    pub space_map: Option<ostat_core::storage_map::SpaceMapSnapshot>,
    pub space_nav_stack: Vec<String>,
    pub selected_treemap_path: Option<String>,
    pub triage_report: Option<ostat_core::triage::FirstFiveMinutesReport>,
    pub selected_triage_step: Option<u8>,
    pub disk_bench_vol_idx: usize,
    pub disk_bench_mode: usize, // 0=Sequential, 1=Random 4K, 2=Mixed 70/30
    pub disk_bench_size_idx: usize, // 0=256MB, 1=1GB, 2=5GB
    pub disk_bench_direct_io: bool,
    pub disk_bench_result: Option<ostat_core::disk_bench::DiskBenchResult>,
    pub sys_bench_result: Option<ostat_core::sys_bench::SysBenchResult>,
    pub hover_pos: Option<(f64, f64)>,
    pub copied_toast: Option<String>,
    pub fan_status: Option<String>,
    pub detached: bool,
    pub collapsed: bool,
    pub pinned_on_top: bool,
    pub active_flyout: Option<DetailChartKind>,
    pub flyout_map_global: bool,
    pub proc_detail: Option<ostat_core::process_detail::ProcessDetail>,
    pub proc_detail_tab: usize, // 0=Overview, 1=Files, 2=Network, 3=Tree & Env
    pub busy_proc_detail: bool,
    pub armed_signal: Option<(i32, bool)>,
    pub devices_tab: usize, // 0=Tree, 1=Grades, 2=History, 3=Peers
    pub devices_snapshot: Option<ostat_core::devices::DeviceSnapshot>,
    pub selected_device_id: Option<String>,
    pub busy_devices: bool,
    pub mesh_paired_peers: Vec<ostat_core::peer_mesh::PairedPeer>,
    pub mesh_discovered_peers: Vec<ostat_core::peer_mesh::DiscoveredPeer>,
    pub mesh_active_peer_id: Option<String>,
    pub mesh_remote_state: Option<ostat_core::peer_mesh::RemotePeerState>,
    pub busy_mesh_scan: bool,
    pub selected_sensor_key: Option<String>,
    pub selected_sensor_label: Option<String>,
    pub selected_drive_mount: Option<String>,
    pub scroll_offset: f64,
    pub max_scroll: f64,
    pub panel_width_override: Option<f64>,
    pub panel_max_height: Option<f64>,
    pub quick_search_open: bool,
    pub quick_search_query: String,
    pub quick_search_sel: usize,
}

impl Default for PanelUiState {
    fn default() -> Self {
        Self {
            history_range: HistoryRange::Live,
            calendar_month_offset: 0,
            sensor_tab: 0,
            network_tab: 0,
            traffic_sankey_mode: 0,
            disk_tab: 0,
            cpu_tab: 0,
            proc_sort: 0,
            inspector: None,
            net_info: None,
            public_ip_geo: None,
            lan_mode: 0,
            lan_subnet: None,
            lan_scan: None,
            bonjour_scan: None,
            upnp_scan: None,
            selected_lan_host: None,
            selected_bonjour_svc: None,
            selected_upnp_dev: None,
            speed_test_mode: 0,
            speed_test: None,
            iperf3_result: None,
            iperf3_host: None,
            iperf3_mode: 0,
            iperf3_streams: 2,
            iperf3_reverse: false,
            iperf3_server_on: false,
            busy_lan: false,
            busy_tool: false,
            busy_tool_label: None,
            busy_speed: false,
            busy_iperf3: false,
            busy_disk_bench: false,
            busy_sys_bench: false,
            busy_triage: false,
            busy_spacemap: false,
            busy_inspector: false,
            busy_ext_ip: false,
            anim_tick: 0,
            net_tool_kind: 0,
            net_tool_target: 0,
            custom_tool_host: None,
            ping_proto: 0,
            ping_count: 0,
            port_scan_mode: 0,
            ping_tool: None,
            dns_tool: None,
            port_tool: None,
            route_tool: None,
            whois_tool: None,
            mac_tool: None,
            ipcalc_tool: None,
            space_map: None,
            space_nav_stack: Vec::new(),
            selected_treemap_path: None,
            triage_report: None,
            selected_triage_step: None,
            disk_bench_vol_idx: 0,
            disk_bench_mode: 0,
            disk_bench_size_idx: 1,
            disk_bench_direct_io: true,
            disk_bench_result: None,
            sys_bench_result: None,
            hover_pos: None,
            copied_toast: None,
            fan_status: None,
            detached: false,
            collapsed: false,
            pinned_on_top: true,
            active_flyout: None,
            flyout_map_global: false,
            proc_detail: None,
            proc_detail_tab: 0,
            busy_proc_detail: false,
            armed_signal: None,
            devices_tab: 0,
            devices_snapshot: None,
            selected_device_id: None,
            busy_devices: false,
            mesh_paired_peers: Vec::new(),
            mesh_discovered_peers: Vec::new(),
            mesh_active_peer_id: None,
            mesh_remote_state: None,
            busy_mesh_scan: false,
            selected_sensor_key: None,
            selected_sensor_label: None,
            selected_drive_mount: None,
            scroll_offset: 0.0,
            max_scroll: 0.0,
            panel_width_override: None,
            panel_max_height: None,
            quick_search_open: false,
            quick_search_query: String::new(),
            quick_search_sel: 0,
        }
    }
}

pub struct RenderedPanel {
    pub image: OwnedCgImage,
    pub hits: Vec<HitRegion>,
    pub flyouts: Vec<HoverFlyoutRegion>,
    pub width: f64,
    pub height: f64,
}

fn hovered(ui: &PanelUiState, rect: CGRect) -> bool {
    ui.hover_pos
        .map(|(x, y)| rect.contains(x, y))
        .unwrap_or(false)
}

fn draw_pill_button(
    c: &Canvas,
    hits: &mut Vec<HitRegion>,
    ui: &PanelUiState,
    pal: &ThemePalette,
    rect: CGRect,
    label: &str,
    active: bool,
    action: UiAction,
) {
    let is_hov = hovered(ui, rect);
    let bg = if active {
        pal.pill_active
    } else if is_hov {
        pal.card_hover
    } else {
        pal.pill_bg
    };
    let fg = if active {
        if pal.is_light {
            pal.text_primary
        } else {
            Rgba(1.0, 1.0, 1.0, 1.0)
        }
    } else {
        pal.text_secondary
    };
    c.fill_rounded_rect(
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
        7.0,
        bg,
    );
    if active || is_hov {
        c.stroke_rounded_rect(
            rect.origin.x,
            rect.origin.y,
            rect.size.width,
            rect.size.height,
            7.0,
            0.75,
            pal.border,
        );
    }
    c.draw_text_center(
        label,
        rect.origin.x + rect.size.width * 0.5,
        rect.origin.y + rect.size.height * 0.27,
        9.4,
        false,
        active || is_hov,
        fg,
    );
    hits.push(HitRegion { rect, action });
}

fn draw_range_selector(
    c: &Canvas,
    hits: &mut Vec<HitRegion>,
    ui: &PanelUiState,
    pal: &ThemePalette,
    right_x: f64,
    y: f64,
) {
    let ranges = [
        HistoryRange::Live,
        HistoryRange::OneHour,
        HistoryRange::TwentyFourHours,
        HistoryRange::SevenDays,
        HistoryRange::ThirtyDays,
    ];
    let pw = 29.0;
    let ph = 16.5;
    let gap = 3.0;
    let total_w = ranges.len() as f64 * pw + (ranges.len() - 1) as f64 * gap;
    let mut x = right_x - total_w;
    for r in ranges {
        draw_pill_button(
            c,
            hits,
            ui,
            pal,
            CGRect::new(x, y, pw, ph),
            r.label(),
            ui.history_range == r,
            UiAction::SelectRange(r),
        );
        x += pw + gap;
    }
}

fn draw_chart_hover_overlay(
    c: &Canvas,
    ui: &PanelUiState,
    pal: &ThemePalette,
    rect: CGRect,
    values: &[f64],
    max_val: f64,
    accent: Rgba,
    fmt_val: impl Fn(f64) -> String,
) {
    let Some((hx, hy)) = ui.hover_pos else {
        return;
    };
    if values.len() < 2 || max_val <= 0.0 || !rect.contains(hx, hy) {
        return;
    }
    let frac_x = ((hx - rect.origin.x) / rect.size.width).clamp(0.0, 1.0);
    let idx = ((frac_x * (values.len() - 1) as f64).round() as usize).min(values.len() - 1);
    let val = values[idx];
    let px = rect.origin.x + (idx as f64 / (values.len() - 1) as f64) * rect.size.width;
    let py = rect.origin.y + (val / max_val).clamp(0.0, 1.0) * (rect.size.height - 2.0) + 1.0;

    c.line(
        px,
        rect.origin.y + 1.0,
        px,
        rect.origin.y + rect.size.height - 1.0,
        0.9,
        accent.with_alpha(0.75),
    );
    c.fill_circle(px, py, 5.0, accent.with_alpha(0.28));
    c.fill_circle(px, py, 2.6, accent);

    let label = fmt_val(val);
    let tw = (label.len() as f64 * 6.2 + 12.0).max(46.0);
    let th = 16.5;
    let tx = (px - tw * 0.5).clamp(rect.origin.x + 2.0, rect.origin.x + rect.size.width - tw - 2.0);
    let ty = rect.origin.y + rect.size.height - th - 2.5;
    c.fill_rounded_rect(tx, ty, tw, th, 4.5, pal.window_tint.with_alpha(0.96));
    c.stroke_rounded_rect(tx, ty, tw, th, 4.5, 0.8, accent.with_alpha(0.8));
    c.draw_text_center(&label, tx + tw * 0.5, ty + 4.2, 8.6, true, true, pal.text_primary);
}

fn draw_panel_shell(c: &Canvas, pal: &ThemePalette, w: f64, h: f64) {
    c.draw_liquid_glass_shell(w, h, 18.0, pal.window_tint, pal.border, pal.specular, pal.is_light);
    // Subtle top-center drag handle pill indicating you can grab & detach onto desktop!
    c.fill_rounded_rect(w * 0.5 - 18.0, h - 6.8, 36.0, 2.8, 1.4, pal.specular.with_alpha(0.45));
}

/// Draws the crisp top-right collapse (`▾`) button on every expanded detached window.
fn draw_detached_collapse_button(
    c: &Canvas,
    hits: &mut Vec<HitRegion>,
    ui: &PanelUiState,
    pal: &ThemePalette,
    w: f64,
    h: f64,
) {
    if !ui.detached || ui.collapsed {
        return;
    }
    // Properly inset top-right control pill capsule: Collapse · Extend/Restore · Pin · Close
    let cap_w = 82.0;
    let cap_h = 15.0;
    let cap_x = w - cap_w - 14.0;
    let cap_y = h - cap_h - 4.0;
    c.fill_rounded_rect(cap_x, cap_y, cap_w, cap_h, 6.0, pal.well_bg.with_alpha(0.72));
    c.stroke_rounded_rect(cap_x, cap_y, cap_w, cap_h, 6.0, 0.6, pal.border);

    let extended = ui.panel_max_height.is_some();
    let specs: [(&str, UiAction, Rgba); 4] = [
        ("collapse", UiAction::ToggleCollapseDetached, pal.text_secondary),
        (
            "extend",
            UiAction::ToggleExtendToBottom,
            if extended { pal.accent } else { pal.text_secondary },
        ),
        (
            "pin",
            UiAction::ToggleDetachedFloat,
            if ui.pinned_on_top { pal.accent } else { pal.text_secondary },
        ),
        ("close", UiAction::CloseDetachedPanel, pal.crit.with_alpha(0.9)),
    ];
    let bw = cap_w / 4.0;
    for (i, (kind, act, base_col)) in specs.into_iter().enumerate() {
        let rect = CGRect::new(cap_x + i as f64 * bw, cap_y, bw, cap_h);
        let hov = hovered(ui, rect);
        if hov {
            c.fill_rounded_rect(rect.origin.x + 1.0, rect.origin.y + 1.0, bw - 2.0, cap_h - 2.0, 4.5, pal.card_hover);
        }
        let col = if hov {
            if kind == "close" { pal.crit } else { pal.text_primary }
        } else {
            base_col
        };
        let cx = rect.origin.x + bw * 0.5;
        let cy = rect.origin.y + cap_h * 0.5;
        match kind {
            "collapse" => {
                // Downward chevron ⌄
                c.line(cx - 3.2, cy + 1.2, cx, cy - 1.8, 1.25, col);
                c.line(cx, cy - 1.8, cx + 3.2, cy + 1.2, 1.25, col);
            }
            "extend" => {
                // Vertical extend-to-bottom / restore arrow ↕
                c.line(cx, cy - 3.8, cx, cy + 3.8, 1.2, col);
                c.line(cx - 2.4, cy - 1.5, cx, cy - 3.9, 1.15, col);
                c.line(cx + 2.4, cy - 1.5, cx, cy - 3.9, 1.15, col);
                if extended {
                    c.line(cx - 2.4, cy + 1.5, cx, cy + 3.9, 1.15, col);
                    c.line(cx + 2.4, cy + 1.5, cx, cy + 3.9, 1.15, col);
                } else {
                    c.line(cx - 3.0, cy + 3.9, cx + 3.0, cy + 3.9, 1.1, col);
                }
            }
            "pin" => {
                c.fill_circle(cx, cy + 1.5, 2.2, col);
                c.line(cx, cy - 0.5, cx, cy - 4.0, 1.2, col);
                c.line(cx - 2.8, cy - 0.2, cx + 2.8, cy - 0.2, 1.0, col);
            }
            "close" => {
                c.line(cx - 2.8, cy - 2.8, cx + 2.8, cy + 2.8, 1.25, col);
                c.line(cx - 2.8, cy + 2.8, cx + 2.8, cy - 2.8, 1.25, col);
            }
            _ => {}
        }
        hits.push(HitRegion { rect, action: act });
    }
}

/// Draws a sleek inline history sparkline tooltip when hovering over any measure card/row.
fn draw_measure_hover_tooltip(
    c: &Canvas,
    ui: &PanelUiState,
    pal: &ThemePalette,
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    cfg: &AppConfig,
    rect: CGRect,
    kind: DetailChartKind,
) {
    let Some((hx, hy)) = ui.hover_pos else {
        return;
    };
    if !rect.contains(hx, hy) {
        return;
    }
    let (title, series, max_override, col, fmt_now): (
        &str,
        Vec<f64>,
        Option<f64>,
        Rgba,
        Box<dyn Fn(f64) -> String>,
    ) = match kind {
        DetailChartKind::CpuHistory => (
            "CPU History",
            hist.cpu.iter().map(|&(u, s)| (u + s).min(100.0)).collect(),
            Some(100.0),
            pal.cpu_user,
            Box::new(|v| format!("{v:.1}%")),
        ),
        DetailChartKind::LoadHistory => (
            "Load Avg (1m)",
            hist.load_1m.iter().copied().collect(),
            None,
            pal.accent,
            Box::new(|v| format!("{v:.2}")),
        ),
        DetailChartKind::GpuHistory => (
            "GPU History",
            hist.gpu.iter().copied().collect(),
            Some(100.0),
            pal.gpu,
            Box::new(|v| format!("{v:.0}%")),
        ),
        DetailChartKind::MemoryPressure => (
            "Memory Pressure",
            hist.memory_pressure.iter().copied().collect(),
            Some(100.0),
            pal.mem_app,
            Box::new(|v| format!("{v:.0}%")),
        ),
        DetailChartKind::SwapHistory => (
            "Swap Used",
            hist.swap_bytes.iter().copied().collect(),
            None,
            pal.mem_wired,
            Box::new(|v| format_bytes(v.max(0.0) as u64)),
        ),
        DetailChartKind::DiskActivity => (
            "Disk I/O",
            hist.disk_io.iter().map(|&(r, w)| r + w).collect(),
            None,
            pal.disk_read,
            Box::new(|v| format_rate(v.max(0.0))),
        ),
        DetailChartKind::NetworkBandwidth => (
            "Network",
            hist.network.iter().map(|&(r, t)| r + t).collect(),
            None,
            pal.net_down,
            Box::new(|v| format_rate(v.max(0.0))),
        ),
        DetailChartKind::SensorsTemp => (
            "CPU Temp",
            hist.cpu_temp_c.iter().copied().collect(),
            Some(110.0),
            pal.warn,
            Box::new(move |v| cfg.format_temp_short(v)),
        ),
        DetailChartKind::BatteryLevel => (
            "Battery",
            hist.battery_pct.iter().copied().collect(),
            Some(100.0),
            pal.good,
            Box::new(|v| format!("{v:.0}%")),
        ),
        DetailChartKind::CpuCores => {
            let core_vals: Vec<f64> = snap.cpu.cores.iter().map(|co| co.total_pct).collect();
            (
                "Per-Core Load",
                core_vals,
                Some(100.0),
                pal.pcore,
                Box::new(|v| format!("{v:.0}%")),
            )
        }
        _ => return,
    };

    if series.len() < 2 {
        return;
    }

    let last = *series.last().unwrap_or(&0.0);
    let min_v = series.iter().copied().fold(f64::INFINITY, f64::min);
    let max_v = series.iter().copied().fold(0.0f64, f64::max);
    let avg_v = series.iter().sum::<f64>() / series.len() as f64;
    let chart_max = max_override.unwrap_or_else(|| (max_v * 1.15).max(1.0));

    let tip_w = 186.0;
    let tip_h = 56.0;
    let tx = (rect.origin.x + rect.size.width - tip_w - 6.0)
        .max(rect.origin.x + 6.0);
    let ty = if rect.size.height >= tip_h + 14.0 {
        rect.origin.y + rect.size.height - tip_h - 6.0
    } else {
        rect.origin.y + rect.size.height + 4.0
    };

    // High-contrast frosted tooltip card
    let bg = if pal.is_light {
        Rgba(0.98, 0.98, 0.99, 0.94)
    } else {
        Rgba(0.06, 0.07, 0.10, 0.92)
    };
    c.fill_rounded_rect(tx, ty, tip_w, tip_h, 8.0, bg);
    c.stroke_rounded_rect(tx, ty, tip_w, tip_h, 8.0, 0.85, col.with_alpha(0.65));

    c.draw_text(title, tx + 8.0, ty + tip_h - 14.0, 8.0, true, pal.text_muted);
    c.draw_text_right(&fmt_now(last), tx + tip_w - 8.0, ty + tip_h - 14.0, 8.4, true, true, col);

    let sp = CGRect::new(tx + 8.0, ty + 16.0, tip_w - 16.0, 22.0);
    c.fill_rounded_rect(sp.origin.x, sp.origin.y, sp.size.width, sp.size.height, 4.0, pal.well_bg);
    c.draw_smooth_area_chart(sp, &series, chart_max, col, 0.34);

    let stats = format!("Min {} · Avg {} · Max {}", fmt_now(min_v), fmt_now(avg_v), fmt_now(max_v));
    c.draw_text(&trunc_label(&stats, 34), tx + 8.0, ty + 4.5, 7.1, false, pal.text_secondary);
}

fn register_chart_card(
    c: &Canvas,
    hits: &mut Vec<HitRegion>,
    flyouts: &mut Vec<HoverFlyoutRegion>,
    ui: &PanelUiState,
    pal: &ThemePalette,
    rect: CGRect,
    kind: DetailChartKind,
) {
    let is_open = ui.active_flyout == Some(kind);
    let is_hov = hovered(ui, rect);
    if is_open {
        c.stroke_rounded_rect(
            rect.origin.x + 0.5,
            rect.origin.y + 0.5,
            rect.size.width - 1.0,
            rect.size.height - 1.0,
            10.0,
            1.6,
            pal.accent.with_alpha(0.95),
        );
    } else if is_hov {
        // Subtle clickable focus cue — NEVER pops out on hover (click only!)
        c.stroke_rounded_rect(
            rect.origin.x + 0.5,
            rect.origin.y + 0.5,
            rect.size.width - 1.0,
            rect.size.height - 1.0,
            10.0,
            1.1,
            pal.accent.with_alpha(0.45),
        );
    }
    // Insert at front so inner buttons/pills always take click priority over card click
    hits.insert(
        0,
        HitRegion {
            rect,
            action: UiAction::ToggleFlyout(kind),
        },
    );
    flyouts.push(HoverFlyoutRegion { rect, kind });
}

/// Iconic App Launcher Dock at the bottom of every dropdown (+ Detach / Pin / Close controls!)
fn draw_mesh_host_badge(
    c: &Canvas,
    _hits: &mut Vec<HitRegion>,
    ui: &PanelUiState,
    pal: &ThemePalette,
    h: f64,
) {
    if ui.collapsed {
        return;
    }
    if ui.mesh_active_peer_id.is_some() {
        let is_conn = ui.mesh_remote_state.as_ref().map(|r| r.connected).unwrap_or(false);
        let col = if is_conn { pal.good } else { pal.warn };
        // Clean non-overlapping 2pt top-edge live remote indicator (menu bar shows the active peer name)
        c.fill_rounded_rect(32.0, h - 3.5, c.width - 64.0, 2.2, 1.1, col.with_alpha(0.85));
    }
}

fn render_remote_readonly_notice_panel(
    title: &str,
    ui: &PanelUiState,
    pal: &ThemePalette,
    w: f64,
    tab_bar_h: f64,
    is_disk_tabs: bool,
) -> Option<RenderedPanel> {
    let body_h = 152.0;
    let h = 12.0 + tab_bar_h + 6.0 + body_h + 12.0 + 38.0;
    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;
    if is_disk_tabs {
        draw_disk_tab_strip(&c, &mut hits, ui, pal, w, y);
    } else {
        draw_cpu_tab_strip(&c, &mut hits, ui, pal, w, y);
    }
    y -= tab_bar_h + 6.0;

    c.draw_glass_card(10.0, y - body_h, w - 20.0, body_h, 12.0, pal.card_bg, pal.border, pal.specular);
    let peer_name = ui
        .mesh_remote_state
        .as_ref()
        .and_then(|r| r.host.as_ref().map(|h| h.name.as_str()))
        .unwrap_or("Remote Peer");
    c.fill_circle(26.0, y - 24.0, 4.0, pal.good);
    c.draw_text_semibold(&format!("Remote Read-Only · {peer_name}"), 36.0, y - 28.0, 11.2, pal.text_primary);
    c.draw_text(
        &format!("{title} runs local host diagnostics and is disabled"),
        22.0,
        y - 54.0,
        9.4,
        false,
        pal.text_secondary,
    );
    c.draw_text(
        "while viewing a remote read-only peer. Switch back to This Mac to run it.",
        22.0,
        y - 70.0,
        9.4,
        false,
        pal.text_secondary,
    );
    draw_primary_action_button(
        &c,
        &mut hits,
        ui,
        pal,
        CGRect::new(22.0, y - 128.0, w - 44.0, 26.0),
        "Return to This Mac",
        UiAction::DisconnectMeshPeer,
    );

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts: Vec::new(),
        width: w,
        height: h,
    })
}

fn draw_app_launcher_dock(
    c: &Canvas,
    hits: &mut Vec<HitRegion>,
    ui: &PanelUiState,
    pal: &ThemePalette,
    w: f64,
) {
    let y = 9.0;
    let h = 28.0;
    c.draw_glass_card(10.0, y, w - 20.0, h, 9.0, pal.card_bg, pal.border, pal.specular);
    // Automatically add top-right collapse chevron (▾) on every expanded detached window & sub-tab
    draw_detached_collapse_button(c, hits, ui, pal, c.width, c.height);
    // Top-left Remote Host / Mesh Switcher capsule (shows active remote peer or 1-click switcher when paired nodes exist)
    draw_mesh_host_badge(c, hits, ui, pal, c.height);

    let items: Vec<(&str, Rgba, UiAction)> = if ui.detached {
        vec![
            ("search", pal.accent, UiAction::ToggleQuickSearch),
            ("copy", pal.accent, UiAction::CopyPanelJson),
            ("activity", pal.good, UiAction::LaunchApp("Activity Monitor")),
            ("terminal", pal.text_primary, UiAction::LaunchApp("Terminal")),
            ("gear", pal.text_secondary, UiAction::OpenSettings),
            ("theme", pal.sun, UiAction::CycleTheme),
            ("collapse", pal.text_secondary, UiAction::ToggleCollapseDetached),
            (
                "pin",
                if ui.pinned_on_top { pal.accent } else { pal.text_secondary },
                UiAction::ToggleDetachedFloat,
            ),
            ("close", pal.crit, UiAction::CloseDetachedPanel),
        ]
    } else {
        vec![
            ("search", pal.accent, UiAction::ToggleQuickSearch),
            ("copy", pal.accent, UiAction::CopyPanelJson),
            ("activity", pal.good, UiAction::LaunchApp("Activity Monitor")),
            ("terminal", pal.text_primary, UiAction::LaunchApp("Terminal")),
            ("disks", pal.accent, UiAction::LaunchApp("Disk Utility")),
            ("detach", pal.accent, UiAction::DetachCurrentPanel),
            ("gear", pal.text_secondary, UiAction::OpenSettings),
            ("theme", pal.sun, UiAction::CycleTheme),
            ("battery", pal.crit, UiAction::Quit),
        ]
    };
    let slot_w = (w - 28.0) / items.len() as f64;
    for (i, (icon, col, act)) in items.iter().enumerate() {
        let rx = 14.0 + i as f64 * slot_w;
        let rect = CGRect::new(rx + 3.0, y + 3.0, slot_w - 6.0, h - 6.0);
        let active_pin = *icon == "pin" && ui.pinned_on_top;
        if hovered(ui, rect) || active_pin {
            c.fill_rounded_rect(
                rect.origin.x,
                rect.origin.y,
                rect.size.width,
                rect.size.height,
                6.0,
                if active_pin { pal.pill_active } else { pal.card_hover },
            );
        }
        let cx = rect.origin.x + rect.size.width * 0.5;
        let cy = rect.origin.y + rect.size.height * 0.5;
        match *icon {
            "battery" => {
                c.stroke_circle(cx, cy, 5.2, 1.4, *col);
                c.line(cx, cy + 1.5, cx, cy + 6.5, 1.6, *col);
            }
            "detach" => {
                // Crisp pop-out / detach-to-desktop glyph
                c.stroke_rounded_rect(cx - 5.5, cy - 5.0, 9.0, 8.5, 1.8, 1.25, *col);
                c.line(cx + 0.5, cy + 0.5, cx + 6.0, cy + 5.5, 1.35, *col);
                c.line(cx + 2.5, cy + 5.5, cx + 6.0, cy + 5.5, 1.35, *col);
                c.line(cx + 6.0, cy + 2.0, cx + 6.0, cy + 5.5, 1.35, *col);
            }
            "pin" => {
                // Floating always-on-top pin glyph
                c.fill_circle(cx, cy + 2.2, 3.2, *col);
                c.line(cx, cy - 1.0, cx, cy - 6.0, 1.5, *col);
                c.line(cx - 4.0, cy - 0.5, cx + 4.0, cy - 0.5, 1.3, *col);
            }
            "search" => {
                // Crisp magnifying glass glyph for Quick Search (⌘K)
                c.stroke_circle(cx - 1.2, cy + 1.2, 4.4, 1.45, *col);
                c.line(cx + 2.0, cy - 2.0, cx + 5.6, cy - 5.6, 1.6, *col);
            }
            "copy" => {
                // Crisp two-sheet Copy JSON glyph
                c.stroke_rounded_rect(cx - 5.0, cy - 4.5, 7.0, 8.0, 1.6, 1.25, *col);
                c.stroke_rounded_rect(cx - 2.0, cy - 2.0, 7.0, 8.0, 1.6, 1.25, *col);
            }
            "collapse" => {
                // Crisp collapse-to-header chevron ▴
                c.line(cx - 4.4, cy - 1.6, cx, cy + 2.6, 1.5, *col);
                c.line(cx, cy + 2.6, cx + 4.4, cy - 1.6, 1.5, *col);
            }
            "close" => {
                c.line(cx - 4.2, cy - 4.2, cx + 4.2, cy + 4.2, 1.6, *col);
                c.line(cx - 4.2, cy + 4.2, cx + 4.2, cy - 4.2, 1.6, *col);
            }
            _ => {
                c.draw_vector_icon(icon, cx, cy, 14.0, *col);
            }
        }
        hits.push(HitRegion {
            rect,
            action: act.clone(),
        });
    }
}

fn draw_app_badge(c: &Canvas, x: f64, y: f64, name: &str, col: Rgba) {
    c.fill_rounded_rect(x, y - 2.0, 14.0, 14.0, 3.5, col.with_alpha(0.24));
    c.stroke_rounded_rect(x, y - 2.0, 14.0, 14.0, 3.5, 0.7, col.with_alpha(0.55));
    let ch = name.chars().next().unwrap_or('•').to_ascii_uppercase().to_string();
    c.draw_text_center(&ch, x + 7.0, y + 1.5, 8.2, false, true, col);
}

fn draw_process_card(
    c: &Canvas,
    hits: &mut Vec<HitRegion>,
    ui: &PanelUiState,
    pal: &ThemePalette,
    x: f64,
    top_y: f64,
    w: f64,
    title: &str,
    rows: &[(i32, String, String, f64, Rgba)],
) -> f64 {
    let card_h = 26.0 + rows.len().max(1) as f64 * 20.0 + 6.0;
    let y0 = top_y - card_h;
    c.draw_glass_card(x, y0, w, card_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text(title, x + 12.0, top_y - 17.0, 9.8, true, pal.text_muted);

    if rows.is_empty() {
        c.draw_text("No active processes", x + 12.0, top_y - 35.0, 10.2, false, pal.text_secondary);
        return card_h;
    }

    for (i, (pid, name, val, frac, col)) in rows.iter().enumerate() {
        let ry = top_y - 35.0 - i as f64 * 20.0;
        let row_rect = CGRect::new(x + 8.0, ry - 4.0, w - 16.0, 18.0);
        let is_active = *pid > 0 && ui.active_flyout == Some(DetailChartKind::ProcessInspector(*pid));
        let is_hov = *pid > 0 && hovered(ui, row_rect);
        if is_active {
            c.fill_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 5.0, pal.accent.with_alpha(0.16));
            c.stroke_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 5.0, 0.7, pal.accent.with_alpha(0.45));
        } else if is_hov {
            c.fill_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 5.0, pal.card_hover);
        }
        let bar_w = ((w - 24.0) * frac.clamp(0.0, 1.0)).max(2.0);
        c.fill_rounded_rect(x + 12.0, ry - 3.0, bar_w, 15.0, 4.0, col.with_alpha(0.11));
        draw_app_badge(c, x + 12.0, ry, name, *col);
        let trunc: String = name.chars().take(20).collect();
        c.draw_text(&trunc, x + 31.0, ry, 10.6, is_active, pal.text_primary);
        let val_x = if is_hov || is_active { x + w - 21.0 } else { x + w - 12.0 };
        c.draw_text_right(val, val_x, ry, 10.0, true, true, pal.text_primary);
        if is_hov || is_active {
            c.draw_text_right("›", x + w - 11.0, ry + 0.5, 11.0, false, true, pal.accent);
        }
        if *pid > 0 {
            hits.push(HitRegion {
                rect: row_rect,
                action: UiAction::InspectProcess(*pid),
            });
        }
    }
    card_h
}

/// Draws an unmistakable solid-accent Primary Action button (visually distinct from quiet filter/tab pills).
fn draw_primary_action_button(
    c: &Canvas,
    hits: &mut Vec<HitRegion>,
    ui: &PanelUiState,
    pal: &ThemePalette,
    rect: CGRect,
    label: &str,
    action: UiAction,
) {
    let is_hov = hovered(ui, rect);
    let bg = if pal.is_light {
        if is_hov { Rgba(0.000, 0.320, 0.660, 1.0) } else { Rgba(0.000, 0.400, 0.800, 1.0) }
    } else {
        if is_hov { Rgba(0.200, 0.450, 0.960, 1.0) } else { Rgba(0.145, 0.388, 0.922, 0.98) }
    };
    c.fill_rounded_rect(
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
        rect.size.height * 0.5,
        bg,
    );
    c.draw_text_center(
        label,
        rect.origin.x + rect.size.width * 0.5,
        rect.origin.y + rect.size.height * 0.27,
        9.6,
        false,
        true,
        Rgba(1.0, 1.0, 1.0, 1.0),
    );
    hits.push(HitRegion { rect, action });
}

/// Draws a crimson/coral Stop/Cancel action pill button for active scans & benchmarks.
fn draw_danger_pill_button(
    c: &Canvas,
    hits: &mut Vec<HitRegion>,
    ui: &PanelUiState,
    pal: &ThemePalette,
    rect: CGRect,
    label: &str,
    action: UiAction,
) {
    let is_hov = hovered(ui, rect);
    let bg = pal.crit.with_alpha(if is_hov { 0.34 } else { 0.22 });
    c.fill_rounded_rect(
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
        rect.size.height * 0.5,
        bg,
    );
    c.stroke_rounded_rect(
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
        rect.size.height * 0.5,
        0.9,
        pal.crit.with_alpha(0.75),
    );
    c.draw_text_center(
        label,
        rect.origin.x + rect.size.width * 0.5,
        rect.origin.y + rect.size.height * 0.26,
        9.2,
        false,
        true,
        pal.crit,
    );
    hits.push(HitRegion { rect, action });
}

/// Draws a sleek Liquid Glass progress bar (24pt tall: status labels on top + 7pt glowing track below).
/// Pass `frac = Some(0.0..=1.0)` for determinate progress, or `None` for a smooth animated shimmer bar.
#[allow(clippy::too_many_arguments)]
fn draw_progress_bar(
    c: &Canvas,
    pal: &ThemePalette,
    x: f64,
    bottom_y: f64,
    w: f64,
    frac: Option<f64>,
    accent: Rgba,
    left_label: &str,
    right_label: &str,
    anim_tick: u32,
) {
    let spinner = ["◐", "◓", "◑", "◒"][(anim_tick as usize) % 4];
    let left_text = format!("{spinner} {left_label}");
    c.draw_text(&trunc_label(&left_text, 40), x, bottom_y + 11.5, 8.2, true, pal.text_primary);
    c.draw_text_right(right_label, x + w, bottom_y + 11.5, 8.0, true, true, accent);

    let bar_h = 6.8;
    let r = bar_h * 0.5;
    c.fill_rounded_rect(x, bottom_y, w, bar_h, r, pal.well_bg);
    c.stroke_rounded_rect(x, bottom_y, w, bar_h, r, 0.5, pal.border.with_alpha(0.65));

    if let Some(f) = frac {
        let clamped = f.clamp(0.0, 1.0);
        let fill_w = (w * clamped).max(bar_h);
        c.fill_rounded_gradient_h(
            x,
            bottom_y,
            fill_w,
            bar_h,
            r,
            accent.with_alpha(0.72),
            accent,
        );
        if fill_w > 12.0 {
            c.fill_circle(x + fill_w - r, bottom_y + r, 2.0, Rgba(1.0, 1.0, 1.0, 0.72));
        }
    } else {
        // Smooth ping-pong shimmer pill for indeterminate scans (Bonjour, UPnP, Triage, Space Map, etc.)
        let seg_w = (w * 0.32).max(28.0);
        let phase = ((anim_tick % 24) as f64) / 12.0; // 0..2
        let norm = if phase <= 1.0 { phase } else { 2.0 - phase };
        let eased = 0.5 - 0.5 * (norm * std::f64::consts::PI).cos();
        let sx = x + eased * (w - seg_w);
        c.fill_rounded_gradient_h(
            sx,
            bottom_y,
            seg_w,
            bar_h,
            r,
            accent.with_alpha(0.35),
            accent,
        );
    }
}

/// Draws a compact color-coded pill badge (e.g. `GW`, `W`, `B`, `S`, `P`) right-aligned from `right_x`
/// and returns the new `right_x` for the next badge to its left.
fn draw_service_badge_rtl(c: &Canvas, right_x: f64, y: f64, label: &str, col: Rgba) -> f64 {
    let bw = (label.len() as f64 * 5.6 + 8.0).max(15.0);
    let bx = right_x - bw;
    c.fill_rounded_rect(bx, y, bw, 12.5, 3.5, col.with_alpha(0.20));
    c.stroke_rounded_rect(bx, y, bw, 12.5, 3.5, 0.6, col.with_alpha(0.55));
    c.draw_text_center(label, bx + bw * 0.5, y + 2.6, 7.2, true, true, col);
    bx - 3.0
}

pub fn render_loading_panel(kind: PanelKind, cfg: &AppConfig) -> Option<RenderedPanel> {
    let pal = cfg.theme.palette();
    let w = PANEL_WIDTH;
    let h = 104.0;
    let c = Canvas::new(w, h, 2.0)?;
    draw_panel_shell(&c, &pal, w, h);

    let title = match kind {
        PanelKind::Cpu => "CPU & GPU",
        PanelKind::Memory => "Memory",
        PanelKind::Disks => "Disks & Storage",
        PanelKind::Network => "Network",
        PanelKind::Sensors => "Sensors & Thermal",
        PanelKind::Battery => "Battery & Power",
        PanelKind::Time => "Time & Clocks",
        PanelKind::Weather => "Weather",
        PanelKind::Astronomy => "Astronomy",
        PanelKind::Devices => "Devices & Connection Tree",
        PanelKind::Search => "Quick Search",
        PanelKind::Combined => "OpenStatMenus Overview",
    };

    c.draw_glass_card(12.0, 14.0, w - 24.0, h - 28.0, 11.0, pal.card_bg, pal.border, pal.specular);
    c.draw_ring_gauge(42.0, h * 0.5, 13.0, 2.6, 0.35, pal.well_bg, pal.accent);
    c.draw_text_semibold(title, 66.0, h * 0.5 + 3.0, 12.2, pal.text_primary);
    c.draw_text("Loading live telemetry…", 66.0, h * 0.5 - 12.0, 9.6, false, pal.text_secondary);
    c.fill_rounded_rect(66.0, h * 0.5 - 24.0, w - 94.0, 4.0, 2.0, pal.well_bg);
    c.fill_rounded_rect(66.0, h * 0.5 - 24.0, (w - 94.0) * 0.42, 4.0, 2.0, pal.accent);

    Some(RenderedPanel {
        image: c.finish()?,
        hits: Vec::new(),
        flyouts: Vec::new(),
        width: w,
        height: h,
    })
}

pub fn render_panel(
    kind: PanelKind,
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    db: Option<&HistoryStore>,
    cfg: &AppConfig,
    ui: &PanelUiState,
) -> Option<RenderedPanel> {
    let pal = cfg.theme.palette();
    if ui.detached && ui.collapsed {
        return render_collapsed_panel(kind, snap, hist, cfg, ui, &pal);
    }
    if ui.quick_search_open {
        return render_quick_search_panel(snap, cfg, ui, &pal);
    }
    let rendered = match kind {
        PanelKind::Cpu => render_cpu_panel(snap, hist, db, cfg, ui, &pal),
        PanelKind::Memory => render_memory_panel(snap, hist, db, cfg, ui, &pal),
        PanelKind::Disks => render_disks_panel(snap, hist, db, cfg, ui, &pal),
        PanelKind::Network => render_network_panel(snap, hist, db, cfg, ui, &pal),
        PanelKind::Sensors => render_sensors_panel(snap, hist, db, cfg, ui, &pal),
        PanelKind::Battery => render_battery_panel(snap, hist, db, cfg, ui, &pal),
        PanelKind::Time => render_time_panel(snap, cfg, ui, &pal),
        PanelKind::Astronomy => render_astronomy_panel(snap, cfg, ui, &pal),
        PanelKind::Weather => render_weather_panel(snap, cfg, ui, &pal),
        PanelKind::Combined => render_combined_panel(snap, hist, db, cfg, ui, &pal),
        PanelKind::Devices => render_devices_panel(cfg, ui, &pal),
        PanelKind::Search => render_quick_search_panel(snap, cfg, ui, &pal),
    };
    let _ = hist;
    rendered
}

/// Sleek collapsed header pill for ALL detached floating windows (`368 × 40pt`).
/// Shows live headline telemetry, inline hover history, expand chevron, pin, and close controls.
fn render_collapsed_panel(
    kind: PanelKind,
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = PANEL_WIDTH;
    let h = 40.0;
    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let mut flyouts = Vec::new();

    c.draw_liquid_glass_shell(w, h, 14.0, pal.window_tint, pal.border, pal.specular, pal.is_light);

    let (icon, title, metric, chart_kind): (&str, &str, String, Option<DetailChartKind>) = match kind {
        PanelKind::Cpu => (
            "cpu",
            "CPU",
            format!(
                "{:.0}% · {}",
                snap.cpu.total_pct,
                snap.sensors.cpu_temp_c.map(|t| cfg.format_temp_short(t)).unwrap_or_else(|| format!("Load {:.1}", snap.cpu.load_1m))
            ),
            Some(DetailChartKind::CpuHistory),
        ),
        PanelKind::Memory => (
            "memory",
            "Memory",
            format!("{:.0}% · {}", snap.memory.used_pct, format_bytes(snap.memory.used_bytes)),
            Some(DetailChartKind::MemoryPressure),
        ),
        PanelKind::Disks => {
            let free = snap.disks.volumes.first().map(|v| format_bytes(v.free_bytes)).unwrap_or_else(|| "—".into());
            let io = format_rate(snap.disks.activity.read_bytes_per_sec + snap.disks.activity.write_bytes_per_sec);
            ("disks", "Disks", format!("{free} free · {io}"), Some(DetailChartKind::DiskActivity))
        }
        PanelKind::Network => (
            "network",
            "Network",
            format!(
                "↓ {}  ↑ {}",
                format_rate(snap.network.total_rx_bytes_per_sec),
                format_rate(snap.network.total_tx_bytes_per_sec)
            ),
            Some(DetailChartKind::NetworkBandwidth),
        ),
        PanelKind::Sensors => (
            "sensors",
            "Sensors",
            snap.sensors.cpu_temp_c.map(|t| cfg.format_temp_short(t)).unwrap_or_else(|| "—".into()),
            Some(DetailChartKind::SensorsTemp),
        ),
        PanelKind::Battery => (
            "battery",
            "Power",
            if snap.battery.present {
                format!("{:.0}% · {}", snap.battery.percentage, snap.battery.power_source)
            } else {
                snap.battery.power_source.clone()
            },
            Some(DetailChartKind::BatteryLevel),
        ),
        PanelKind::Time => ("time", "Time", Local::now().format("%H:%M:%S").to_string(), None),
        PanelKind::Astronomy => (
            "astronomy",
            "Astronomy",
            format!("{} · {:.0}%", snap.astronomy.moon_phase_name, snap.astronomy.moon_illumination_pct),
            None,
        ),
        PanelKind::Weather => (
            "weather",
            "Weather",
            format!("{} · {}", cfg.format_temp_short(snap.weather.temp_c), snap.weather.condition),
            None,
        ),
        PanelKind::Combined => (
            "combined",
            "Overview",
            format!("CPU {:.0}% · MEM {:.0}%", snap.cpu.total_pct, snap.memory.used_pct),
            Some(DetailChartKind::CpuHistory),
        ),
        PanelKind::Devices => {
            let summary = ui
                .devices_snapshot
                .as_ref()
                .map(|d| format!("Grade {} ({}) · {} dev", d.overall_grade, d.overall_score, d.total_devices))
                .unwrap_or_else(|| "Scanning…".into());
            ("sensors", "Devices", summary, None)
        }
        PanelKind::Search => ("combined", "Search", "⌘K Quick Search".into(), None),
    };

    c.draw_vector_icon(icon, 20.0, h * 0.5, 14.0, pal.accent);
    c.draw_text_semibold(title, 34.0, h * 0.5 - 5.2, 11.2, pal.text_primary);
    c.draw_mono(&trunc_label(&metric, 24), 104.0, h * 0.5 - 4.6, 9.6, true, pal.text_secondary);

    if let Some(ck) = chart_kind {
        let m_rect = CGRect::new(10.0, 4.0, w - 94.0, h - 8.0);
        flyouts.push(HoverFlyoutRegion { rect: m_rect, kind: ck });
    }

    // Expand (▾), Pin, and Close buttons on the right
    let btn_specs = [
        ("expand", w - 78.0, UiAction::ToggleCollapseDetached, pal.accent),
        ("pin", w - 53.0, UiAction::ToggleDetachedFloat, if ui.pinned_on_top { pal.accent } else { pal.text_secondary }),
        ("close", w - 28.0, UiAction::CloseDetachedPanel, pal.crit),
    ];
    for (bicon, bx, bact, bcol) in btn_specs {
        let rect = CGRect::new(bx, 9.0, 22.0, 22.0);
        if hovered(ui, rect) {
            c.fill_rounded_rect(rect.origin.x, rect.origin.y, rect.size.width, rect.size.height, 6.0, pal.card_hover);
        }
        let cx = rect.origin.x + 11.0;
        let cy = rect.origin.y + 11.0;
        match bicon {
            "expand" => {
                c.line(cx - 4.0, cy + 1.8, cx, cy - 2.2, 1.45, bcol);
                c.line(cx, cy - 2.2, cx + 4.0, cy + 1.8, 1.45, bcol);
            }
            "pin" => {
                c.fill_circle(cx, cy + 2.0, 2.8, bcol);
                c.line(cx, cy - 0.8, cx, cy - 5.2, 1.4, bcol);
                c.line(cx - 3.4, cy - 0.4, cx + 3.4, cy - 0.4, 1.2, bcol);
            }
            _ => {
                c.line(cx - 3.8, cy - 3.8, cx + 3.8, cy + 3.8, 1.5, bcol);
                c.line(cx - 3.8, cy + 3.8, cx + 3.8, cy - 3.8, 1.5, bcol);
            }
        }
        hits.push(HitRegion { rect, action: bact });
    }

    // Mini sparkline on hover inside the collapsed bar if applicable
    if let Some(ck) = chart_kind {
        let vals: Vec<f64> = match ck {
            DetailChartKind::CpuHistory => hist.cpu.iter().map(|&(u, s)| (u + s).min(100.0)).collect(),
            DetailChartKind::GpuHistory => hist.gpu.iter().copied().collect(),
            DetailChartKind::MemoryPressure => hist.memory_pressure.iter().copied().collect(),
            DetailChartKind::DiskActivity => hist.disk_io.iter().map(|&(r, w)| r + w).collect(),
            DetailChartKind::NetworkBandwidth => hist.network.iter().map(|&(r, t)| r + t).collect(),
            DetailChartKind::SensorsTemp => hist.cpu_temp_c.iter().copied().collect(),
            DetailChartKind::BatteryLevel => hist.battery_pct.iter().copied().collect(),
            _ => Vec::new(),
        };
        if vals.len() >= 2 {
            let max_v = vals.iter().copied().fold(1.0f64, f64::max);
            let sr = CGRect::new(w - 134.0, 11.0, 48.0, 18.0);
            c.draw_smooth_area_chart(sr, &vals, max_v, pal.accent, 0.28);
        }
    }

    let _ = cfg;
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts,
        width: w,
        height: h,
    })
}

fn format_cpu_time(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    if s >= 3600 {
        format!("{}h{:02}m", s / 3600, (s % 3600) / 60)
    } else if s >= 60 {
        format!("{}m{:02}s", s / 60, s % 60)
    } else {
        format!("{:.1}s", secs.max(0.0))
    }
}

fn draw_cpu_tab_strip(
    c: &Canvas,
    hits: &mut Vec<HitRegion>,
    ui: &PanelUiState,
    pal: &ThemePalette,
    w: f64,
    y_top: f64,
) {
    c.draw_glass_card(10.0, y_top - 28.0, w - 20.0, 28.0, 9.0, pal.card_bg, pal.border, pal.specular);
    let tw = (w - 20.0 - 24.0) / 4.0;
    let py = y_top - 23.5;
    draw_pill_button(c, hits, ui, pal, CGRect::new(16.0, py, tw, 19.0), "Overview", ui.cpu_tab == 0, UiAction::SelectCpuTab(0));
    draw_pill_button(c, hits, ui, pal, CGRect::new(16.0 + tw + 4.0, py, tw, 19.0), "Activity", ui.cpu_tab == 1, UiAction::SelectCpuTab(1));
    draw_pill_button(c, hits, ui, pal, CGRect::new(16.0 + (tw + 4.0) * 2.0, py, tw, 19.0), "Triage", ui.cpu_tab == 2, UiAction::SelectCpuTab(2));
    draw_pill_button(c, hits, ui, pal, CGRect::new(16.0 + (tw + 4.0) * 3.0, py, tw, 19.0), "Bench", ui.cpu_tab == 3, UiAction::SelectCpuTab(3));
}

fn render_cpu_sys_bench_panel(
    ui: &PanelUiState,
    pal: &ThemePalette,
    w: f64,
    tab_bar_h: f64,
) -> Option<RenderedPanel> {
    let prog = ostat_core::sys_bench::get_sys_bench_progress();
    let running = ui.busy_sys_bench || prog.running;
    let res = ui.sys_bench_result.as_ref();

    let hdr_h = if running { 130.0 } else { 98.0 };
    let grid_h = if res.is_some() { 142.0 } else { 0.0 };
    let subs_n = res.map(|r| r.subtests.len()).unwrap_or(0);
    let subs_h = if subs_n > 0 { 30.0 + subs_n as f64 * 22.0 + 8.0 } else { 0.0 };
    let cmp_h = if res.is_some() { 118.0 } else { 0.0 };
    let h = 12.0 + tab_bar_h + 6.0 + hdr_h
        + if grid_h > 0.0 { 8.0 + grid_h } else { 0.0 }
        + if subs_h > 0.0 { 8.0 + subs_h } else { 0.0 }
        + if cmp_h > 0.0 { 8.0 + cmp_h } else { 0.0 }
        + 12.0 + 36.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    draw_cpu_tab_strip(&c, &mut hits, ui, pal, w, y);
    y -= tab_bar_h + 6.0;

    // 1. Target Device -> Workload Suite -> Primary Run Action
    c.draw_glass_card(10.0, y - hdr_h, w - 20.0, hdr_h, 12.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("Compute Benchmark", 22.0, y - 18.0, 10.2, true, pal.text_primary);
    c.draw_text_right("CPU · Memory · GPU", w - 22.0, y - 18.0, 8.2, false, false, pal.text_muted);
    if let Some(r) = res {
        let delta = r.delta_pct.map(|d| format!(" ({:+.1}%)", d)).unwrap_or_default();
        c.draw_mono(
            &format!(
                "Composite {} ({}){} · {}T · {:.2}s",
                r.composite_score,
                r.grade,
                delta,
                r.logical_cores,
                r.elapsed_ms as f64 / 1000.0
            ),
            22.0,
            y - 38.0,
            9.4,
            true,
            pal.text_primary,
        );
    } else {
        c.draw_text(
            "Single/Multi CPU, Memory Bandwidth & FP32 Compute",
            22.0,
            y - 38.0,
            9.2,
            false,
            pal.text_secondary,
        );
    }
    c.fill_rect(20.0, y - 54.0, w - 40.0, 0.75, pal.border);
    if running {
        draw_danger_pill_button(
            &c,
            &mut hits,
            ui,
            pal,
            CGRect::new(20.0, y - 86.0, w - 40.0, 24.0),
            "■ Stop Compute Benchmark",
            UiAction::CancelSysBench,
        );
    } else {
        draw_primary_action_button(
            &c,
            &mut hits,
            ui,
            pal,
            CGRect::new(20.0, y - 86.0, w - 40.0, 24.0),
            if res.is_some() { "▶ Re-Run Compute Benchmark" } else { "▶ Run Compute Benchmark" },
            UiAction::RunSysBench,
        );
    }
    if running {
        let lbl = if prog.subtest.is_empty() {
            prog.phase.to_uppercase()
        } else {
            prog.subtest.clone()
        };
        c.draw_text(&trunc_label(&lbl, 34), 22.0, y - 102.0, 9.0, true, pal.accent);
        c.draw_text_right(
            &format!("{:.0}%", prog.pct),
            w - 22.0,
            y - 102.0,
            9.2,
            true,
            true,
            pal.text_primary,
        );
        let bar_w = w - 44.0;
        c.fill_rounded_rect(22.0, y - 118.0, bar_w, 6.0, 3.0, pal.well_bg);
        let fill_w = (bar_w * (prog.pct / 100.0).clamp(0.03, 1.0)).max(6.0);
        c.fill_rounded_rect(22.0, y - 118.0, fill_w, 6.0, 3.0, pal.accent);
    }
    y -= hdr_h + 8.0;

    // 2. 2x2 Hero Score Cards
    if let Some(r) = res {
        c.draw_glass_card(10.0, y - grid_h, w - 20.0, grid_h, 10.0, pal.card_bg, pal.border, pal.specular);
        let cw = (w - 20.0 - 24.0 - 8.0) / 2.0;
        let ch = 56.0;
        let gpu_rate = if r.gpu_gflops >= 1000.0 {
            format!("{:.2} TFLOP/s", r.gpu_gflops / 1000.0)
        } else {
            format!("{:.1} GFLOP/s", r.gpu_gflops)
        };
        let tiles: [(&str, String, String, Rgba); 4] = [
            ("SINGLE-CORE", format!("{}", r.single_core_score), format!("1T · {}", r.arch), pal.accent),
            ("MULTI-CORE", format!("{}", r.multi_core_score), format!("{}T · {:.2}x", r.logical_cores, r.scaling_ratio), pal.cpu_sys),
            ("MEMORY", format!("{}", r.memory_score), format!("{:.1} GB/s · {:.1} ns", r.memory_bandwidth_gb_s, r.memory_latency_ns), pal.warn),
            ("GPU / COMPUTE", format!("{}", r.gpu_score), gpu_rate, pal.good),
        ];
        for (idx, (lbl, val, sub, tint)) in tiles.iter().enumerate() {
            let col = (idx % 2) as f64;
            let row = (idx / 2) as f64;
            let tx = 22.0 + col * (cw + 8.0);
            let ty = y - 12.0 - ch - row * (ch + 8.0);
            c.fill_rounded_rect(tx, ty, cw, ch, 8.0, Rgba(1.0, 1.0, 1.0, 0.05));
            c.stroke_rounded_rect(tx, ty, cw, ch, 8.0, 0.8, tint.with_alpha(0.35));
            c.draw_text(lbl, tx + 9.0, ty + ch - 13.0, 8.2, true, *tint);
            c.draw_mono(val, tx + 9.0, ty + ch - 33.0, 16.0, true, pal.text_primary);
            c.draw_mono(&trunc_label(sub, 20), tx + 9.0, ty + 8.0, 8.5, false, pal.text_secondary);
        }
        y -= grid_h + 8.0;

        // 3. Workload Breakdown Bars
        if !r.subtests.is_empty() {
            c.draw_glass_card(10.0, y - subs_h, w - 20.0, subs_h, 10.0, pal.card_bg, pal.border, pal.specular);
            c.draw_text("WORKLOAD BREAKDOWN", 22.0, y - 16.0, 9.0, true, pal.text_muted);
            c.draw_text_right(&trunc_label(&r.gpu_backend, 24), w - 22.0, y - 16.0, 8.6, false, true, pal.text_secondary);
            let max_s = r.subtests.iter().map(|s| s.score).max().unwrap_or(1).max(1) as f64;
            let mut sy = y - 34.0;
            for st in &r.subtests {
                let tint = match st.category.as_str() {
                    "CPU Single" => pal.accent,
                    "CPU Multi" => pal.cpu_sys,
                    "Memory" => pal.warn,
                    _ => pal.good,
                };
                c.draw_text(&trunc_label(&st.name, 22), 22.0, sy, 9.2, false, pal.text_primary);
                c.draw_text_right(
                    &format!("{:.1} {}  {}", st.metric_value, st.metric_unit, st.score),
                    w - 22.0,
                    sy,
                    9.0,
                    true,
                    true,
                    tint,
                );
                let bw = w - 44.0;
                c.fill_rounded_rect(22.0, sy - 6.0, bw, 3.0, 1.5, Rgba(1.0, 1.0, 1.0, 0.08));
                let fw = (bw * (st.score as f64 / max_s).clamp(0.03, 1.0)).max(4.0);
                c.fill_rounded_rect(22.0, sy - 6.0, fw, 3.0, 1.5, tint);
                sy -= 22.0;
            }
            y -= subs_h + 8.0;
        }

        // 4. Score Comparison & Run History Card
        c.draw_glass_card(10.0, y - cmp_h, w - 20.0, cmp_h, 10.0, pal.card_bg, pal.border, pal.specular);
        c.draw_text("SCORE COMPARISON & HISTORY", 22.0, y - 16.0, 9.0, true, pal.text_muted);
        let run_cnt = r.history.len().max(1);
        c.draw_text_right(&format!("{} saved run{}", run_cnt, if run_cnt == 1 { "" } else { "s" }), w - 22.0, y - 16.0, 8.6, false, true, pal.text_secondary);

        let mut refs: Vec<(String, u32, Rgba)> = vec![
            ("This Run".into(), r.composite_score, pal.accent),
        ];
        if let Some(prev) = r.previous_composite {
            refs.push(("Previous Run".into(), prev, pal.cpu_sys));
        }
        refs.push(("Workstation Tier".into(), 12000, pal.good));
        refs.push(("Pro Laptop Tier".into(), 6500, pal.warn));
        refs.push(("Ultrabook Tier".into(), 2800, pal.text_secondary));
        refs.truncate(4);

        let max_c = refs.iter().map(|x| x.1).max().unwrap_or(1).max(1) as f64;
        let mut cy = y - 35.0;
        for (lbl, val, tint) in &refs {
            c.draw_text(lbl, 22.0, cy, 9.0, lbl == "This Run", if lbl == "This Run" { pal.text_primary } else { pal.text_secondary });
            c.draw_text_right(&format!("{}", val), w - 22.0, cy, 9.0, true, true, *tint);
            let bw = w - 44.0;
            c.fill_rounded_rect(22.0, cy - 6.0, bw, 3.5, 1.75, Rgba(1.0, 1.0, 1.0, 0.08));
            let fw = (bw * (*val as f64 / max_c).clamp(0.03, 1.0)).max(5.0);
            c.fill_rounded_rect(22.0, cy - 6.0, fw, 3.5, 1.75, *tint);
            cy -= 21.0;
        }
    }

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts: Vec::new(),
        width: w,
        height: h,
    })
}

fn render_cpu_triage_panel(
    snap: &TelemetrySnapshot,
    ui: &PanelUiState,
    pal: &ThemePalette,
    w: f64,
    tab_bar_h: f64,
) -> Option<RenderedPanel> {
    let rep = ui.triage_report.as_ref();
    let expanded_step = ui.selected_triage_step;
    let expanded_extra = if let (Some(r), Some(st)) = (rep, expanded_step) {
        if let Some(chk) = r.checks.iter().find(|c| c.step == st) {
            28.0 + chk.metrics.len().min(6) as f64 * 14.5
        } else {
            0.0
        }
    } else {
        0.0
    };
    let prog_extra = if ui.busy_triage { 28.0 } else { 0.0 };
    let header_h = 98.0 + prog_extra;
    let steps_h = if rep.is_some() { 30.0 + 10.0 * 32.0 + expanded_extra + 10.0 } else { 82.0 };
    let h = 12.0 + tab_bar_h + 6.0 + header_h + 8.0 + steps_h + 12.0 + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    draw_cpu_tab_strip(&c, &mut hits, ui, pal, w, y);
    y -= tab_bar_h + 6.0;

    // 1. Playbook Verdict, Health Score Ring Gauge & Live Progress Card
    c.draw_glass_card(10.0, y - header_h, w - 20.0, header_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("FIRST 5 MINUTES · NETFLIX PLAYBOOK", 22.0, y - 18.0, 9.2, true, pal.accent);
    draw_pill_button(
        &c,
        &mut hits,
        ui,
        pal,
        CGRect::new(w - 112.0, y - 24.0, 92.0, 19.0),
        if ui.busy_triage { "Running…" } else { "▶ Run Playbook" },
        !ui.busy_triage,
        UiAction::RunTriage,
    );
    if let Some(r) = rep {
        let col = match r.overall_status.as_str() {
            "Critical" => pal.crit,
            "Elevated" => pal.warn,
            _ => pal.good,
        };
        // Health Score Ring Gauge on the right
        let rcx = w - 48.0;
        let rcy = y - 62.0;
        c.draw_ring_gauge(rcx, rcy, 23.0, 5.2, (r.health_score as f64 / 100.0).clamp(0.04, 1.0), pal.well_bg, col);
        c.draw_text_center(&format!("{}", r.health_score), rcx, rcy - 2.0, 12.5, true, true, pal.text_primary);
        c.draw_text_center("/100", rcx, rcy - 13.0, 7.0, true, false, pal.text_muted);

        c.draw_text(
            &format!("{} · {}", r.overall_status, r.platform),
            22.0,
            y - 40.0,
            12.2,
            true,
            col,
        );
        c.draw_mono(
            &format!("Bottleneck: {}", trunc_label(&r.primary_bottleneck, 34)),
            22.0,
            y - 57.0,
            9.0,
            false,
            pal.text_primary,
        );
        c.draw_text(
            &trunc_label(&r.summary, 42),
            22.0,
            y - 74.0,
            8.4,
            false,
            pal.text_secondary,
        );
    } else {
        c.draw_text(
            &format!("CPU {:.0}% · RAM {:.0}% · Ready for 10-step USE triage", snap.cpu.total_pct, snap.memory.used_pct),
            22.0,
            y - 44.0,
            10.0,
            true,
            pal.text_primary,
        );
        c.draw_text(
            "Audits uptime, dmesg, vmstat, mpstat, pidstat, iostat, free, sar & top.",
            22.0,
            y - 64.0,
            8.6,
            false,
            pal.text_muted,
        );
    }
    if ui.busy_triage {
        draw_progress_bar(
            &c,
            pal,
            22.0,
            y - header_h + 10.0,
            w - 44.0,
            None,
            pal.accent,
            "Running 10-step USE diagnostics…",
            "Live",
            ui.anim_tick,
        );
    }
    y -= header_h + 8.0;

    // 2. All 10 Play-by-Play Steps Card
    c.draw_glass_card(10.0, y - steps_h, w - 20.0, steps_h, 10.0, pal.card_bg, pal.border, pal.specular);
    if let Some(r) = rep {
        c.draw_text("10-STEP PLAY-BY-PLAY (CLICK ROW TO INSPECT)", 22.0, y - 17.0, 8.8, true, pal.text_muted);
        let mut ry = y - 30.0;
        for chk in &r.checks {
            let is_open = expanded_step == Some(chk.step);
            let row_rect = CGRect::new(16.0, ry - 27.0, w - 32.0, 27.0);
            let is_hov = hovered(ui, row_rect);
            let badge_col = match chk.status.as_str() {
                "CRIT" => pal.crit,
                "WARN" => pal.warn,
                "LIMITED" => pal.text_muted,
                _ => pal.good,
            };
            if is_open {
                c.fill_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 6.0, pal.accent.with_alpha(0.14));
                c.stroke_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 6.0, 0.7, pal.accent.with_alpha(0.42));
            } else if is_hov {
                c.fill_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 6.0, pal.card_hover);
            }
            hits.push(HitRegion {
                rect: row_rect,
                action: UiAction::SelectTriageStep(if is_open { None } else { Some(chk.step) }),
            });
            c.fill_rounded_rect(20.0, ry - 21.0, 42.0, 15.0, 4.0, badge_col.with_alpha(0.20));
            c.draw_text_center(&chk.status, 41.0, ry - 16.5, 7.4, true, true, badge_col);
            c.draw_mono(&format!("{}. {}", chk.step, chk.command), 68.0, ry - 14.5, 9.0, true, pal.text_primary);
            c.draw_text(&trunc_label(&chk.headline, 44), 68.0, ry - 25.0, 8.0, false, pal.text_secondary);
            c.draw_text_right(if is_open { "▾" } else { "▸" }, w - 22.0, ry - 17.0, 9.0, false, true, pal.text_muted);
            ry -= 32.0;

            if is_open {
                let box_h = 22.0 + chk.metrics.len().min(6) as f64 * 14.5;
                c.fill_rounded_rect(22.0, ry - box_h + 4.0, w - 44.0, box_h, 6.0, pal.well_bg);
                c.stroke_rounded_rect(22.0, ry - box_h + 4.0, w - 44.0, box_h, 6.0, 0.6, pal.border.with_alpha(0.6));
                let mut my = ry - 8.5;
                for met in chk.metrics.iter().take(6) {
                    c.draw_text(&met.key, 30.0, my, 8.2, false, pal.text_muted);
                    c.draw_text_right(&trunc_label(&met.value, 32), w - 30.0, my, 8.2, true, true, pal.text_primary);
                    my -= 14.5;
                }
                c.draw_text(&trunc_label(&chk.insight, 56), 30.0, my - 2.0, 7.9, false, pal.accent);
                ry -= box_h + 6.0;
            }
        }
    } else if ui.busy_triage {
        c.draw_text_center("Collecting kernel run-queue, VM pressure, I/O latency & TCP stats…", w * 0.5, y - 42.0, 9.0, false, false, pal.text_secondary);
    } else {
        c.draw_text("Click '▶ Run Playbook' above to inspect run-queue, swap, hot cores, I/O & TCP.", 22.0, y - 38.0, 9.0, false, pal.text_secondary);
    }

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel { image: c.finish()?, hits, flyouts: Vec::new(), width: w, height: h })
}

fn render_cpu_activity_monitor(
    snap: &TelemetrySnapshot,
    ui: &PanelUiState,
    pal: &ThemePalette,
    w: f64,
    tab_bar_h: f64,
) -> Option<RenderedPanel> {
    let mut list: Vec<&ostat_core::processes::ProcessEntry> = match ui.proc_sort {
        1 => snap.processes.top_memory.iter().collect(),
        3 => snap.processes.top_disk.iter().collect(),
        4 => snap.processes.top_energy.iter().collect(),
        _ => snap.processes.top_cpu.iter().collect(),
    };
    if ui.proc_sort == 2 {
        list.sort_by(|a, b| b.threads.cmp(&a.threads).then_with(|| b.cpu_pct.total_cmp(&a.cpu_pct)));
    }
    let row_count = list.len().clamp(1, 13);
    let summary_h = 64.0;
    let table_h = 40.0 + row_count as f64 * 30.0 + 8.0;
    let h = 12.0 + tab_bar_h + 6.0 + summary_h + 8.0 + table_h + 12.0 + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let flyouts = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    draw_cpu_tab_strip(&c, &mut hits, ui, pal, w, y);
    y -= tab_bar_h + 6.0;

    // 1. Summary & Sort Pills Card
    c.draw_glass_card(10.0, y - summary_h, w - 20.0, summary_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("ACTIVITY MONITOR", 22.0, y - 16.5, 9.2, true, pal.text_muted);
    c.draw_text_right(
        &format!(
            "{} procs · {} threads · {:.0}% CPU",
            snap.processes.total_processes,
            snap.processes.total_threads,
            snap.cpu.total_pct
        ),
        w - 22.0,
        y - 16.5,
        8.6,
        true,
        true,
        pal.text_primary,
    );
    let sorts = [(0, "CPU %"), (1, "Size"), (2, "Threads"), (3, "Disk"), (4, "Energy")];
    let pw = (w - 40.0 - 16.0) / 5.0;
    for (i, (idx, lbl)) in sorts.iter().enumerate() {
        draw_pill_button(
            &c,
            &mut hits,
            ui,
            pal,
            CGRect::new(20.0 + i as f64 * (pw + 4.0), y - 54.0, pw, 19.0),
            lbl,
            ui.proc_sort == *idx,
            UiAction::SelectProcSort(*idx),
        );
    }
    if let Some(toast) = &ui.copied_toast {
        c.draw_text(toast, 22.0, y - 31.0, 8.2, true, pal.good);
    } else {
        c.draw_mono(
            &format!("Load {:.2} {:.2} {:.2} · User {:.0}% Sys {:.0}%", snap.cpu.load_1m, snap.cpu.load_5m, snap.cpu.load_15m, snap.cpu.user_pct, snap.cpu.system_pct),
            22.0,
            y - 31.0,
            8.2,
            false,
            pal.text_secondary,
        );
    }
    y -= summary_h + 8.0;

    // 2. Multi-Column Process Table (Name/PID/User | CPU% | Size | Threads | CPU Time)
    c.draw_glass_card(10.0, y - table_h, w - 20.0, table_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("PROCESS (PID · USER)", 22.0, y - 16.0, 8.0, true, pal.text_muted);
    c.draw_text_right("CPU%", w - 122.0, y - 16.0, 8.0, true, true, pal.text_muted);
    c.draw_text_right("SIZE", w - 66.0, y - 16.0, 8.0, true, true, pal.text_muted);
    c.draw_text_right("THR/TIME", w - 20.0, y - 16.0, 8.0, true, true, pal.text_muted);
    c.fill_rect(18.0, y - 24.0, w - 36.0, 0.7, pal.grid);

    let max_cpu = list.iter().map(|p| p.cpu_pct).fold(25.0_f64, f64::max);
    for (i, p) in list.iter().take(row_count).enumerate() {
        let ry = y - 42.0 - i as f64 * 30.0;
        let row_rect = CGRect::new(15.0, ry - 9.0, w - 30.0, 27.0);
        let is_active = ui.active_flyout == Some(DetailChartKind::ProcessInspector(p.pid));
        if is_active {
            c.fill_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 5.0, pal.accent.with_alpha(0.16));
            c.stroke_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 5.0, 0.7, pal.accent.with_alpha(0.45));
        } else if hovered(ui, row_rect) {
            c.fill_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 5.0, pal.card_hover);
        }
        // Subtle proportional CPU/Size backdrop bar
        let frac = match ui.proc_sort {
            1 => (p.memory_bytes as f64 / snap.memory.total_bytes.max(1) as f64 * 4.0).clamp(0.0, 1.0),
            _ => (p.cpu_pct / max_cpu).clamp(0.0, 1.0),
        };
        if frac > 0.02 {
            c.fill_rounded_rect(16.0, ry - 8.0, (w - 32.0) * frac * 0.48, 25.0, 4.0, pal.cpu_user.with_alpha(0.11));
        }

        let st_col = if p.state == "Running" || p.cpu_pct >= 1.0 {
            pal.good
        } else if p.state == "Zombie" || p.state == "Disk Wait" {
            pal.crit
        } else {
            pal.text_muted
        };
        c.fill_circle(23.0, ry + 7.0, 2.6, st_col);
        c.draw_text(&trunc_label(&p.name, 19), 30.0, ry + 3.0, 9.4, true, pal.text_primary);
        let sub = format!(
            "PID {} · {} · {}",
            p.pid,
            if p.user.is_empty() { &p.state } else { &p.user },
            if p.arch.is_empty() { "Native" } else { &p.arch }
        );
        c.draw_mono(&trunc_label(&sub, 25), 30.0, ry - 7.0, 7.6, false, pal.text_muted);

        let cpu_col = if p.cpu_pct >= 50.0 { pal.crit } else if p.cpu_pct >= 15.0 { pal.warn } else { pal.text_primary };
        c.draw_text_right(&format!("{:.1}%", p.cpu_pct), w - 122.0, ry + 2.5, 9.0, true, true, cpu_col);
        c.draw_text_right(&format_bytes(p.memory_bytes), w - 66.0, ry + 2.5, 8.6, true, false, pal.text_primary);
        c.draw_text_right(&format!("{}t", p.threads), w - 20.0, ry + 3.0, 8.2, true, true, pal.accent);
        c.draw_text_right(&format_cpu_time(p.cpu_time_secs), w - 20.0, ry - 6.5, 7.5, true, false, pal.text_muted);

        hits.push(HitRegion {
            rect: row_rect,
            action: UiAction::InspectProcess(p.pid),
        });
    }

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts,
        width: w,
        height: h,
    })
}

// ---------------------------------------------------------------------------
// 1. CPU & GPU PANEL (Overview + Full Activity Monitor!)
// ---------------------------------------------------------------------------
fn render_cpu_panel(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    db: Option<&HistoryStore>,
    cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = PANEL_WIDTH;
    let tab_bar_h = 28.0;
    if ui.cpu_tab == 1 {
        return render_cpu_activity_monitor(snap, ui, pal, w, tab_bar_h);
    }
    if ui.cpu_tab == 2 {
        if ui.mesh_active_peer_id.is_some() {
            return render_remote_readonly_notice_panel("System Triage", ui, pal, w, tab_bar_h, false);
        }
        return render_cpu_triage_panel(snap, ui, pal, w, tab_bar_h);
    }
    if ui.cpu_tab == 3 {
        if ui.mesh_active_peer_id.is_some() {
            return render_remote_readonly_notice_panel("Compute Benchmark", ui, pal, w, tab_bar_h, false);
        }
        return render_cpu_sys_bench_panel(ui, pal, w, tab_bar_h);
    }

    let proc_n = snap.processes.top_cpu.len().min(cfg.process_count.clamp(2, 6));
    let gpu_proc_n = snap.gpu.top_processes.len().min(2);
    let cpu_card_h = 98.0;
    let cores_card_h = 84.0;
    let proc_card_h = 28.0 + proc_n.max(1) as f64 * 22.0 + 6.0;
    let gpu_card_h = 104.0 + gpu_proc_n as f64 * 20.0;
    let load_h = 34.0;
    let uptime_h = 34.0;
    let h = 12.0 + tab_bar_h + 6.0 + cpu_card_h + 8.0 + cores_card_h + 8.0 + proc_card_h + 8.0 + gpu_card_h + 8.0 + load_h + 8.0 + uptime_h + 12.0 + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let mut flyouts = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    draw_cpu_tab_strip(&c, &mut hits, ui, pal, w, y);
    y -= tab_bar_h + 6.0;

    // 1. CPU Stacked Histogram Card (Blue User + Pink System + Live Temp!)
    let cpu_card_rect = CGRect::new(10.0, y - cpu_card_h, w - 20.0, cpu_card_h);
    c.draw_glass_card(10.0, y - cpu_card_h, w - 20.0, cpu_card_h, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut hits, &mut flyouts, ui, pal, cpu_card_rect, DetailChartKind::CpuHistory);
    c.draw_text("CPU", 22.0, y - 18.0, 10.5, true, pal.text_muted);
    if let Some(t) = snap.sensors.cpu_temp_c {
        c.draw_mono(&cfg.format_temp_short(t), 52.0, y - 18.0, 10.5, true, pal.text_primary);
    }
    draw_range_selector(&c, &mut hits, ui, pal, w - 20.0, y - 22.0);

    let series: Vec<(f64, f64)> = if ui.history_range == HistoryRange::Live {
        hist.cpu.iter().copied().collect()
    } else if let Some(store) = db {
        let s = store.query_cpu_series(ui.history_range, snap.timestamp.timestamp(), 60);
        if s.is_empty() { hist.cpu.iter().copied().collect() } else { s }
    } else {
        hist.cpu.iter().copied().collect()
    };

    let chart_rect = CGRect::new(20.0, y - cpu_card_h + 24.0, w - 40.0, 44.0);
    c.fill_rounded_rect(chart_rect.origin.x, chart_rect.origin.y, chart_rect.size.width, chart_rect.size.height, 4.0, pal.well_bg);
    c.draw_stacked_histogram(chart_rect, &series, 56, pal.cpu_user, pal.cpu_sys);
    let totals: Vec<f64> = series.iter().map(|&(u, s)| (u + s).min(100.0)).collect();
    draw_chart_hover_overlay(&c, ui, pal, chart_rect, &totals, 100.0, pal.cpu_user, |v| {
        format!("{:.1}% CPU", v)
    });

    // Footer legend: ● User 22%   ● System 17%
    c.fill_circle(25.0, y - cpu_card_h + 12.0, 3.6, pal.cpu_user);
    c.draw_text("User", 34.0, y - cpu_card_h + 8.5, 10.5, false, pal.text_secondary);
    c.draw_mono(&format!("{:.0}%", snap.cpu.user_pct.round()), 134.0, y - cpu_card_h + 8.5, 10.5, true, pal.text_primary);
    c.fill_circle(176.0, y - cpu_card_h + 12.0, 3.6, pal.cpu_sys);
    c.draw_text("System", 185.0, y - cpu_card_h + 8.5, 10.5, false, pal.text_secondary);
    c.draw_text_right(
        &format!("{:.0}%", snap.cpu.system_pct.round()),
        w - 22.0,
        y - cpu_card_h + 8.5,
        10.5,
        true,
        true,
        pal.text_primary,
    );
    y -= cpu_card_h + 8.0;

    // 2. Per-Core Glowing Ring Row (Screenshot 1!)
    let cores_card_rect = CGRect::new(10.0, y - cores_card_h, w - 20.0, cores_card_h);
    c.draw_glass_card(10.0, y - cores_card_h, w - 20.0, cores_card_h, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut hits, &mut flyouts, ui, pal, cores_card_rect, DetailChartKind::CpuCores);
    let max_rings = snap.cpu.cores.len().clamp(1, 18);
    let row_w = w - 44.0;
    let slot = row_w / max_rings as f64;
    let radius = (slot * 0.36).clamp(5.0, 8.5);
    let ring_y = y - 22.0;

    let mut p_sum = 0.0;
    let mut p_cnt = 0usize;
    let mut e_sum = 0.0;
    let mut e_cnt = 0usize;

    // Display Performance cores (pink) on left, Efficiency cores (blue) on right — matching Screenshot 1!
    let mut ordered_cores: Vec<_> = snap.cpu.cores.iter().filter(|co| !co.is_efficiency).collect();
    ordered_cores.extend(snap.cpu.cores.iter().filter(|co| co.is_efficiency));

    for (i, core) in ordered_cores.iter().take(max_rings).enumerate() {
        let cx = 22.0 + (i as f64 + 0.5) * slot;
        let col = if core.is_efficiency { pal.ecore } else { pal.pcore };
        c.draw_ring_gauge(
            cx,
            ring_y,
            radius,
            2.4,
            (core.total_pct / 100.0).max(0.12),
            col.with_alpha(0.24),
            col,
        );
        if core.is_efficiency {
            e_sum += core.total_pct;
            e_cnt += 1;
        } else {
            p_sum += core.total_pct;
            p_cnt += 1;
        }
    }
    let p_avg = if p_cnt > 0 { p_sum / p_cnt as f64 } else { snap.cpu.total_pct };
    let e_avg = if e_cnt > 0 { e_sum / e_cnt as f64 } else { 0.0 };

    c.fill_circle(25.0, y - 50.0, 3.6, pal.pcore);
    c.draw_text(
        &format!("Performance Cores ({p_cnt})"),
        34.0,
        y - 53.5,
        10.5,
        false,
        pal.text_secondary,
    );
    c.draw_text_right(&format!("{:.0}%", p_avg.round()), w - 22.0, y - 53.5, 10.5, true, true, pal.text_primary);

    c.fill_circle(25.0, y - 70.0, 3.6, pal.ecore);
    c.draw_text(
        &format!("Efficiency Cores ({e_cnt})"),
        34.0,
        y - 73.5,
        10.5,
        false,
        pal.text_secondary,
    );
    c.draw_text_right(&format!("{:.0}%", e_avg.round()), w - 22.0, y - 73.5, 10.5, true, true, pal.text_primary);
    y -= cores_card_h + 8.0;

    // 3. CPU Processes Card (click any row to open full Process Deep-Inspector!)
    let max_cpu = snap.processes.top_cpu.first().map(|p| p.cpu_pct.max(50.0)).unwrap_or(50.0);
    c.draw_glass_card(10.0, y - proc_card_h, w - 20.0, proc_card_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("CPU PROCESSES", 22.0, y - 17.0, 9.2, true, pal.text_muted);
    c.draw_text_right("CPU% · SIZE · THR", w - 24.0, y - 17.0, 8.0, true, false, pal.text_muted);
    for (i, p) in snap.processes.top_cpu.iter().take(proc_n).enumerate() {
        let py = y - 37.0 - i as f64 * 22.0;
        let row_rect = CGRect::new(15.0, py - 4.5, w - 30.0, 20.0);
        let is_active = ui.active_flyout == Some(DetailChartKind::ProcessInspector(p.pid));
        let is_hov = hovered(ui, row_rect);
        if is_active {
            c.fill_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 5.0, pal.accent.with_alpha(0.16));
            c.stroke_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 5.0, 0.7, pal.accent.with_alpha(0.45));
        } else if is_hov {
            c.fill_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 5.0, pal.card_hover);
        }
        let frac = (p.cpu_pct / max_cpu).clamp(0.0, 1.0);
        if frac > 0.02 {
            c.fill_rounded_rect(18.0, py - 3.5, (w - 36.0) * frac * 0.45, 17.0, 4.0, pal.cpu_user.with_alpha(0.14));
        }
        draw_app_badge(&c, 22.0, py, &p.name, pal.cpu_user);
        c.draw_text(&trunc_label(&p.name, 15), 41.0, py + 0.5, 9.6, is_active, pal.text_primary);
        let stat_x = if is_hov || is_active { w - 32.0 } else { w - 24.0 };
        c.draw_text_right(
            &format!("{:4.1}% · {} · {}t", p.cpu_pct, format_bytes(p.memory_bytes), p.threads),
            stat_x,
            py + 1.0,
            8.0,
            true,
            true,
            pal.text_primary,
        );
        if is_hov || is_active {
            c.draw_text_right("›", w - 20.0, py + 0.5, 11.0, false, true, pal.accent);
        }
        hits.push(HitRegion {
            rect: row_rect,
            action: UiAction::InspectProcess(p.pid),
        });
    }
    y -= proc_card_h + 8.0;

    // 4. GPU 4-Ring Gauge Card (GPU | MEM | TMP | FPS) + Top GPU Processes! (Screenshot 1!)
    let gpu_card_rect = CGRect::new(10.0, y - gpu_card_h, w - 20.0, gpu_card_h);
    c.draw_glass_card(10.0, y - gpu_card_h, w - 20.0, gpu_card_h, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut hits, &mut flyouts, ui, pal, gpu_card_rect, DetailChartKind::GpuHistory);
    let gpu_name = snap.gpu.devices.first().map(|g| g.name.as_str()).unwrap_or("GPU");
    let fps = display_refresh_fps();
    c.draw_text(&format!("GPU · {gpu_name}"), 22.0, y - 18.0, 9.8, true, pal.text_muted);
    c.draw_text_right(&format!("{fps} FPS"), w - 22.0, y - 18.0, 10.0, true, true, pal.text_primary);

    let gpu_util = snap.gpu.primary_utilization_pct;
    let gpu_mem_pct = snap
        .gpu
        .devices
        .first()
        .map(|g| {
            if snap.memory.total_bytes > 0 {
                (g.in_use_memory_bytes as f64 / snap.memory.total_bytes as f64 * 100.0).clamp(0.0, 100.0)
            } else {
                0.0
            }
        })
        .unwrap_or(0.0);
    let gpu_temp = snap.sensors.gpu_temp_c.or(snap.sensors.cpu_temp_c).unwrap_or(35.0);
    let gpu_rend = snap.gpu.devices.first().map(|g| g.renderer_utilization_pct).unwrap_or(0.0);

    let rings = [
        (format!("{:.0}%", gpu_util.round()), "GPU", gpu_util / 100.0, pal.cpu_user),
        (format!("{:.0}%", gpu_mem_pct.round()), "MEM", gpu_mem_pct / 100.0, pal.cpu_user),
        (cfg.format_temp_short(gpu_temp), "TMP", (gpu_temp / 105.0).clamp(0.0, 1.0), pal.cpu_sys),
        (format!("{:.0}%", gpu_rend.round()), "REND", gpu_rend / 100.0, pal.gpu),
    ];
    let r_slot = (w - 36.0) / 4.0;
    let r_cy = y - 60.0;
    for (i, (val, lbl, frac, col)) in rings.iter().enumerate() {
        let cx = 18.0 + (i as f64 + 0.5) * r_slot;
        c.draw_ring_gauge(cx, r_cy, 25.0, 4.0, *frac, pal.well_bg, *col);
        c.draw_text_center(val, cx, r_cy + 1.5, 11.2, true, true, pal.text_primary);
        c.draw_text_center(lbl, cx, r_cy - 11.5, 7.8, false, true, pal.text_secondary);
    }

    for (i, gp) in snap.gpu.top_processes.iter().take(gpu_proc_n).enumerate() {
        let gy = y - 104.0 - i as f64 * 20.0;
        let row_rect = CGRect::new(15.0, gy - 4.0, w - 30.0, 18.0);
        let is_active = gp.pid > 0 && ui.active_flyout == Some(DetailChartKind::ProcessInspector(gp.pid));
        let is_hov = gp.pid > 0 && hovered(ui, row_rect);
        if is_active {
            c.fill_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 5.0, pal.accent.with_alpha(0.16));
        } else if is_hov {
            c.fill_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 5.0, pal.card_hover);
        }
        draw_app_badge(&c, 22.0, gy, &gp.name, pal.gpu);
        c.draw_text(&gp.name.chars().take(22).collect::<String>(), 41.0, gy, 10.5, is_active, pal.text_primary);
        let gx = if is_hov || is_active { w - 31.0 } else { w - 22.0 };
        c.draw_text_right(&format!("{:4.1}%", gp.gpu_pct), gx, gy, 10.2, true, true, pal.text_primary);
        if is_hov || is_active {
            c.draw_text_right("›", w - 20.0, gy, 11.0, false, true, pal.accent);
        }
        if gp.pid > 0 {
            hits.push(HitRegion {
                rect: row_rect,
                action: UiAction::InspectProcess(gp.pid),
            });
        }
    }
    y -= gpu_card_h + 8.0;

    // 5. LOAD & UPTIME Rows (with click/hover history!)
    let load_rect = CGRect::new(10.0, y - load_h, w - 20.0, load_h);
    c.draw_glass_card(load_rect.origin.x, load_rect.origin.y, load_rect.size.width, load_rect.size.height, 9.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut hits, &mut flyouts, ui, pal, load_rect, DetailChartKind::LoadHistory);
    c.draw_text("LOAD", 22.0, y - 21.0, 10.2, true, pal.text_muted);
    c.draw_text_right(
        &format!("{:.2}  {:.2}  {:.2}", snap.cpu.load_1m, snap.cpu.load_5m, snap.cpu.load_15m),
        w - 22.0,
        y - 21.0,
        10.8,
        true,
        true,
        pal.text_primary,
    );
    y -= load_h + 8.0;

    c.draw_glass_card(10.0, y - uptime_h, w - 20.0, uptime_h, 9.0, pal.card_bg, pal.border, pal.specular);
    let freq_tag = snap
        .cpu
        .frequency_mhz
        .map(|m| format!(" · {:.2} GHz", m / 1000.0))
        .unwrap_or_default();
    c.draw_text("UPTIME", 22.0, y - 21.0, 10.2, true, pal.text_muted);
    let up_detail = if snap.processes.total_threads > 0 {
        format!(
            "{} · {}p/{}t{}",
            format_uptime(snap.cpu.uptime_secs),
            snap.processes.total_processes,
            snap.processes.total_threads,
            freq_tag
        )
    } else {
        format!("{}{}", format_uptime(snap.cpu.uptime_secs), freq_tag)
    };
    c.draw_text_right(
        &up_detail,
        w - 22.0,
        y - 21.0,
        10.2,
        false,
        true,
        pal.text_primary,
    );

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    for f in &flyouts {
        draw_measure_hover_tooltip(&c, ui, pal, snap, hist, cfg, f.rect, f.kind);
    }
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts,
        width: w,
        height: h,
    })
}

// ---------------------------------------------------------------------------
// 2. MEMORY PANEL (Screenshot 3 Parity: Dual Rings + Multi-Segment Ring!)
// ---------------------------------------------------------------------------
fn render_memory_panel(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    db: Option<&HistoryStore>,
    cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = PANEL_WIDTH;
    let m = &snap.memory;
    let proc_n = snap.processes.top_memory.len().min(cfg.process_count.clamp(2, 6));
    let rings_h = 196.0;
    let hist_h = 84.0;
    let proc_h = 26.0 + proc_n.max(1) as f64 * 20.0 + 6.0;
    let pages_h = 48.0;
    let swap_h = 46.0;
    let h = 12.0 + rings_h + 8.0 + hist_h + 8.0 + proc_h + 8.0 + pages_h + 8.0 + swap_h + 12.0 + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let mut flyouts = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    // Dual Large Rings + Breakdown Rows Card (Screenshot 3!)
    let mem_rings_rect = CGRect::new(10.0, y - rings_h, w - 20.0, rings_h);
    c.draw_glass_card(10.0, y - rings_h, w - 20.0, rings_h, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut hits, &mut flyouts, ui, pal, mem_rings_rect, DetailChartKind::MemoryPressure);
    let p_col = match m.pressure_level {
        PressureLevel::Normal => pal.cpu_user,
        PressureLevel::Warning => pal.warn,
        PressureLevel::Critical => pal.crit,
    };
    let r_cy = y - 56.0;
    // Left Ring: PRESSURE
    c.draw_ring_gauge(w * 0.28, r_cy, 40.0, 5.5, m.pressure_pct / 100.0, pal.well_bg, p_col);
    c.draw_text_center(&format!("{:.0}%", m.pressure_pct.round()), w * 0.28, r_cy + 1.0, 17.0, true, true, pal.text_primary);
    c.draw_text_center("PRESSURE", w * 0.28, r_cy - 14.0, 8.2, false, true, pal.text_secondary);

    // Right Ring: Multi-segment MEMORY (App blue + Wired pink + Compressed gold!)
    let t = m.total_bytes.max(1) as f64;
    c.draw_multi_segment_ring(
        w * 0.72,
        r_cy,
        40.0,
        5.5,
        pal.well_bg,
        &[
            (m.app_bytes as f64 / t, pal.mem_app),
            (m.wired_bytes as f64 / t, pal.mem_wired),
            (m.compressed_bytes as f64 / t, pal.mem_comp),
        ],
    );
    c.draw_text_center(&format!("{:.0}%", m.used_pct.round()), w * 0.72, r_cy + 1.0, 17.0, true, true, pal.text_primary);
    c.draw_text_center("MEMORY", w * 0.72, r_cy - 14.0, 8.2, false, true, pal.text_secondary);

    // 4 Breakdown rows (● App, ● Wired, ● Compressed, ● Free)
    let breakdown = [
        ("App", format_bytes(m.app_bytes), pal.mem_app),
        ("Wired", format_bytes(m.wired_bytes), pal.mem_wired),
        ("Compressed", format_bytes(m.compressed_bytes), pal.mem_comp),
        ("Free", format_bytes(m.free_bytes), pal.text_muted),
    ];
    for (i, (lbl, val, col)) in breakdown.iter().enumerate() {
        let ry = y - 120.0 - i as f64 * 19.0;
        c.fill_circle(24.0, ry + 3.5, 3.4, *col);
        c.draw_text(lbl, 34.0, ry, 10.6, false, pal.text_secondary);
        c.draw_text_right(val, w - 22.0, ry, 10.5, true, true, pal.text_primary);
    }
    y -= rings_h + 8.0;

    // Pressure History Chart
    let mem_hist_rect = CGRect::new(10.0, y - hist_h, w - 20.0, hist_h);
    c.draw_glass_card(10.0, y - hist_h, w - 20.0, hist_h, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut hits, &mut flyouts, ui, pal, mem_hist_rect, DetailChartKind::MemoryPressure);
    c.draw_text("PRESSURE HISTORY", 22.0, y - 18.0, 9.5, true, pal.text_muted);
    draw_range_selector(&c, &mut hits, ui, pal, w - 20.0, y - 22.0);
    let series: Vec<f64> = if ui.history_range == HistoryRange::Live {
        hist.memory_pressure.iter().copied().collect()
    } else if let Some(store) = db {
        let s = store.query_memory_pressure_series(ui.history_range, snap.timestamp.timestamp(), 60);
        if s.is_empty() { hist.memory_pressure.iter().copied().collect() } else { s }
    } else {
        hist.memory_pressure.iter().copied().collect()
    };
    let chart_rect = CGRect::new(20.0, y - hist_h + 10.0, w - 40.0, 44.0);
    c.fill_rounded_rect(chart_rect.origin.x, chart_rect.origin.y, chart_rect.size.width, chart_rect.size.height, 4.0, pal.well_bg);
    c.draw_smooth_area_chart(chart_rect, &series, 100.0, p_col, 0.36);
    draw_chart_hover_overlay(&c, ui, pal, chart_rect, &series, 100.0, p_col, |v| {
        format!("{:.0}% Press", v)
    });
    y -= hist_h + 8.0;

    // Processes Card
    let max_m = snap.processes.top_memory.first().map(|p| p.memory_bytes.max(1) as f64).unwrap_or(1.0);
    let rows: Vec<_> = snap
        .processes
        .top_memory
        .iter()
        .take(proc_n)
        .map(|p| (p.pid, p.name.clone(), format_bytes(p.memory_bytes), p.memory_bytes as f64 / max_m, pal.mem_app))
        .collect();
    draw_process_card(&c, &mut hits, ui, pal, 10.0, y, w - 20.0, "PROCESSES", &rows);
    y -= proc_h + 8.0;

    // Page Ins / Page Outs Card (with hover history!)
    let pages_rect = CGRect::new(10.0, y - pages_h, w - 20.0, pages_h);
    c.draw_glass_card(pages_rect.origin.x, pages_rect.origin.y, pages_rect.size.width, pages_rect.size.height, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut hits, &mut flyouts, ui, pal, pages_rect, DetailChartKind::MemoryPressure);
    c.draw_text("Page Ins", 22.0, y - 19.0, 10.5, false, pal.text_secondary);
    c.draw_text_right(&format!("{} ({:.0}/s)", m.pageins, m.pageins_per_sec), w - 22.0, y - 19.0, 10.2, true, true, pal.text_primary);
    c.draw_text("Page Outs", 22.0, y - 38.0, 10.5, false, pal.text_secondary);
    c.draw_text_right(&format!("{} ({:.0}/s)", m.pageouts, m.pageouts_per_sec), w - 22.0, y - 38.0, 10.2, true, true, pal.text_primary);
    y -= pages_h + 8.0;

    // SWAP Card (with click/hover history!)
    let swap_rect = CGRect::new(10.0, y - swap_h, w - 20.0, swap_h);
    c.draw_glass_card(swap_rect.origin.x, swap_rect.origin.y, swap_rect.size.width, swap_rect.size.height, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut hits, &mut flyouts, ui, pal, swap_rect, DetailChartKind::SwapHistory);
    c.draw_text("SWAP", 22.0, y - 18.0, 10.0, true, pal.text_muted);
    c.draw_text_right(
        &format!("{} of {}", format_bytes(m.swap_used_bytes), format_bytes(m.swap_total_bytes)),
        w - 22.0,
        y - 18.0,
        10.2,
        true,
        true,
        pal.text_primary,
    );
    let sw_frac = if m.swap_total_bytes > 0 {
        m.swap_used_bytes as f64 / m.swap_total_bytes as f64
    } else {
        0.0
    };
    c.draw_segmented_bar(22.0, y - 36.0, w - 44.0, 7.0, pal.well_bg, &[(sw_frac, pal.cpu_user)]);

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    for f in &flyouts {
        draw_measure_hover_tooltip(&c, ui, pal, snap, hist, cfg, f.rect, f.kind);
    }
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts,
        width: w,
        height: h,
    })
}

// ---------------------------------------------------------------------------
// 3. DISKS PANEL (Screenshot 4 Parity: Ring Volumes + Centered Mirrored Waveform!)
// ---------------------------------------------------------------------------
fn storage_cat_color(cat: &str, pal: &ThemePalette) -> Rgba {
    let lower = cat.to_ascii_lowercase();
    if lower.contains("system") && !lower.contains("data") {
        Rgba(0.46, 0.56, 0.98, 1.0)
    } else if lower.contains("app") {
        Rgba(0.24, 0.66, 1.0, 1.0)
    } else if lower.contains("dev") || lower.contains("db") || lower.contains("history") {
        Rgba(0.72, 0.46, 0.98, 1.0)
    } else if lower.contains("doc") {
        pal.good
    } else if lower.contains("media") {
        pal.cpu_sys
    } else if lower.contains("cache") || lower.contains("temp") {
        pal.warn
    } else if lower.contains("archive") {
        Rgba(0.30, 0.82, 0.90, 1.0)
    } else {
        pal.text_muted
    }
}

fn draw_disk_tab_strip(
    c: &Canvas,
    hits: &mut Vec<HitRegion>,
    ui: &PanelUiState,
    pal: &ThemePalette,
    w: f64,
    y_top: f64,
) {
    c.draw_glass_card(10.0, y_top - 28.0, w - 20.0, 28.0, 9.0, pal.card_bg, pal.border, pal.specular);
    let show_refresh = ui.disk_tab == 1 || ui.disk_tab == 2;
    let avail = if show_refresh { w - 20.0 - 44.0 } else { w - 20.0 - 12.0 };
    let tw = (avail - 12.0) / 4.0;
    let py = y_top - 23.5;
    draw_pill_button(c, hits, ui, pal, CGRect::new(16.0, py, tw, 19.0), "Storage", ui.disk_tab == 0, UiAction::SelectDiskTab(0));
    draw_pill_button(c, hits, ui, pal, CGRect::new(16.0 + tw + 4.0, py, tw, 19.0), "Space Map", ui.disk_tab == 1, UiAction::SelectDiskTab(1));
    draw_pill_button(c, hits, ui, pal, CGRect::new(16.0 + (tw + 4.0) * 2.0, py, tw, 19.0), "Locks", ui.disk_tab == 2, UiAction::SelectDiskTab(2));
    draw_pill_button(c, hits, ui, pal, CGRect::new(16.0 + (tw + 4.0) * 3.0, py, tw, 19.0), "Speed Test", ui.disk_tab == 3, UiAction::SelectDiskTab(3));
    if show_refresh {
        let act = if ui.disk_tab == 1 {
            UiAction::RefreshSpaceMap(ui.space_map.as_ref().map(|s| s.root_path.clone()))
        } else {
            UiAction::RefreshInspector
        };
        draw_pill_button(c, hits, ui, pal, CGRect::new(w - 42.0, py, 26.0, 19.0), "↻", false, act);
    }
}

fn render_disk_bench_panel(
    snap: &TelemetrySnapshot,
    ui: &PanelUiState,
    pal: &ThemePalette,
    w: f64,
    tab_bar_h: f64,
) -> Option<RenderedPanel> {
    let dprog = ostat_core::disk_bench::disk_bench_progress();
    let running = ui.busy_disk_bench || dprog.running;
    let vols: Vec<&ostat_core::disks::DiskVolume> = snap.disks.volumes.iter().take(12).collect();
    let cols_per_row = 3usize;
    let vol_rows = vols.len().max(1).div_ceil(cols_per_row);
    let extra_vol_h = (vol_rows.saturating_sub(1) as f64) * 23.0;
    let cfg_h = 152.0 + extra_vol_h;
    let gauges_h = if running { 172.0 } else { 142.0 };
    let matrix_h = 138.0;
    let h = 12.0 + tab_bar_h + 6.0 + cfg_h + 8.0 + gauges_h + 8.0 + matrix_h + 12.0 + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    draw_disk_tab_strip(&c, &mut hits, ui, pal, w, y);
    y -= tab_bar_h + 6.0;

    // 1. Target Drive -> Workload -> Size -> Primary Run Action (clean top-to-bottom studio flow)
    c.draw_glass_card(10.0, y - cfg_h, w - 20.0, cfg_h, 12.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("Disk Speed Test", 22.0, y - 18.0, 10.2, true, pal.text_primary);
    c.draw_text_right("Target · Job · Run", w - 22.0, y - 18.0, 8.2, false, false, pal.text_muted);

    // Step 1: Target Drive (local volumes first, then network shares; wraps cleanly into rows of 3)
    if vols.is_empty() {
        draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(20.0, y - 46.0, w - 40.0, 19.0), "Root (/)", true, UiAction::SelectDiskBenchVolume(0));
    } else {
        for (row_idx, chunk) in vols.chunks(cols_per_row).enumerate() {
            let row_cols = if vol_rows > 1 { cols_per_row } else { chunk.len().max(1) };
            let vw = (w - 40.0 - (row_cols.saturating_sub(1) as f64) * 4.0) / row_cols as f64;
            let row_y = y - 46.0 - (row_idx as f64) * 23.0;
            for (col_idx, v) in chunk.iter().enumerate() {
                let idx = row_idx * cols_per_row + col_idx;
                let lbl = trunc_label(&v.name, 15);
                draw_pill_button(
                    &c,
                    &mut hits,
                    ui,
                    pal,
                    CGRect::new(20.0 + col_idx as f64 * (vw + 4.0), row_y, vw, 19.0),
                    &lbl,
                    ui.disk_bench_vol_idx == idx,
                    UiAction::SelectDiskBenchVolume(idx),
                );
            }
        }
    }

    // Step 2: Workload Mode (Sequential | Random 4K | Mixed)
    let mw = (w - 40.0 - 8.0) / 3.0;
    for (idx, lbl) in [(0, "Sequential 1M"), (1, "Random 4K"), (2, "Mixed 70/30")] {
        draw_pill_button(
            &c,
            &mut hits,
            ui,
            pal,
            CGRect::new(20.0 + idx as f64 * (mw + 4.0), y - 71.0 - extra_vol_h, mw, 19.0),
            lbl,
            ui.disk_bench_mode == idx,
            UiAction::SelectDiskBenchMode(idx),
        );
    }

    // Step 2b: Transfer Size & Direct I/O
    let sw = (w - 40.0 - 12.0) / 4.0;
    for (idx, lbl) in [(0, "256 MB"), (1, "1 GB"), (2, "5 GB")] {
        draw_pill_button(
            &c,
            &mut hits,
            ui,
            pal,
            CGRect::new(20.0 + idx as f64 * (sw + 4.0), y - 96.0 - extra_vol_h, sw, 19.0),
            lbl,
            ui.disk_bench_size_idx == idx,
            UiAction::SelectDiskBenchSize(idx),
        );
    }
    draw_pill_button(
        &c,
        &mut hits,
        ui,
        pal,
        CGRect::new(20.0 + 3.0 * (sw + 4.0), y - 96.0 - extra_vol_h, sw, 19.0),
        if ui.disk_bench_direct_io { "Direct I/O" } else { "Cached" },
        ui.disk_bench_direct_io,
        UiAction::ToggleDiskBenchDirectIo,
    );

    // Subtle hairline separator before Primary Run Action
    c.fill_rect(20.0, y - 107.0 - extra_vol_h, w - 40.0, 0.75, pal.border);

    // Step 3: Unmistakable Primary Action Button (full width, solid accent)
    if running {
        draw_danger_pill_button(
            &c,
            &mut hits,
            ui,
            pal,
            CGRect::new(20.0, y - 140.0 - extra_vol_h, w - 40.0, 24.0),
            "■ Stop Disk Speed Test",
            UiAction::CancelDiskBench,
        );
    } else {
        draw_primary_action_button(
            &c,
            &mut hits,
            ui,
            pal,
            CGRect::new(20.0, y - 140.0 - extra_vol_h, w - 40.0, 24.0),
            "▶ Run Disk Speed Test",
            UiAction::RunDiskBench,
        );
    }
    y -= cfg_h + 8.0;

    // 2. Dual Speedometer Gauges Card (LIVE during run + completed summary!)
    c.draw_glass_card(10.0, y - gauges_h, w - 20.0, gauges_h, 10.0, pal.card_bg, pal.border, pal.specular);
    let (w_mbs, r_mbs, w_iops, r_iops, p95, grade) = if running {
        (
            dprog.current_write_mb_s,
            dprog.current_read_mb_s,
            0.0,
            0.0,
            0.0,
            "LIVE",
        )
    } else if let Some(res) = &ui.disk_bench_result {
        (res.write_mb_s, res.read_mb_s, res.write_iops, res.read_iops, res.p95_latency_ms, res.grade.as_str())
    } else {
        (0.0, 0.0, 0.0, 0.0, 0.0, "—")
    };
    let max_scale = (if ui.disk_bench_mode == 1 { 450.0_f64 } else { 5500.0_f64 }).max(w_mbs.max(r_mbs) * 1.15);
    let cx_l = w * 0.25;
    let cx_r = w * 0.75;
    let cy = y - 62.0;

    // Subtle glowing radial tracks + active fill
    c.draw_ring_gauge(cx_l, cy, 42.0, 7.5, (w_mbs / max_scale).clamp(0.03, 1.0), pal.well_bg, pal.disk_write);
    c.draw_ring_gauge(cx_r, cy, 42.0, 7.5, (r_mbs / max_scale).clamp(0.03, 1.0), pal.well_bg, pal.disk_read);

    c.draw_text_center("WRITE", cx_l, cy + 14.0, 8.2, false, true, pal.disk_write);
    c.draw_text_center(&format!("{w_mbs:.0}"), cx_l, cy - 5.0, 15.0, true, true, pal.text_primary);
    c.draw_text_center("MB/s", cx_l, cy - 21.0, 7.8, false, false, pal.text_muted);

    c.draw_text_center("READ", cx_r, cy + 14.0, 8.2, false, true, pal.disk_read);
    c.draw_text_center(&format!("{r_mbs:.0}"), cx_r, cy - 5.0, 15.0, true, true, pal.text_primary);
    c.draw_text_center("MB/s", cx_r, cy - 21.0, 7.8, false, false, pal.text_muted);

    // Center Grade Pill
    let grade_col = match grade {
        "S+" | "A+" | "A" => pal.good,
        "B" => pal.accent,
        "LIVE" => pal.disk_write,
        "—" => pal.text_muted,
        _ => pal.warn,
    };
    c.fill_rounded_rect(w * 0.5 - 24.0, cy - 11.0, 48.0, 22.0, 11.0, grade_col.with_alpha(0.18));
    c.stroke_rounded_rect(w * 0.5 - 24.0, cy - 11.0, 48.0, 22.0, 11.0, 0.8, grade_col.with_alpha(0.6));
    c.draw_text_center(grade, w * 0.5, cy - 4.5, 10.0, true, true, grade_col);

    if running {
        let phase_lbl = match dprog.phase.as_str() {
            "writing" => "Writing test payload (F_NOCACHE)…",
            "reading" => "Reading test payload (F_NOCACHE)…",
            _ => "Preparing disk benchmark…",
        };
        let active_col = if dprog.phase == "reading" { pal.disk_read } else { pal.disk_write };
        let live_speed = if dprog.phase == "reading" { r_mbs } else { w_mbs };
        let frac = if dprog.pct > 0.0 { Some((dprog.pct / 100.0).clamp(0.0, 1.0)) } else { None };
        let right_lbl = if live_speed > 0.5 {
            format!("{:.0}% · {:.0} MB/s", dprog.pct, live_speed)
        } else {
            format!("{:.0}%", dprog.pct)
        };
        draw_progress_bar(
            &c,
            pal,
            22.0,
            y - gauges_h + 12.0,
            w - 44.0,
            frac,
            active_col,
            phase_lbl,
            &right_lbl,
            ui.anim_tick,
        );
    } else {
        c.fill_rounded_rect(20.0, y - gauges_h + 10.0, w - 40.0, 22.0, 6.0, pal.well_bg);
        c.draw_mono(
            &format!("IOPS W:{w_iops:.0} · R:{r_iops:.0}"),
            28.0,
            y - gauges_h + 17.0,
            8.3,
            true,
            pal.text_secondary,
        );
        c.draw_text_right(
            &format!("p95 {p95:.2} ms"),
            w - 28.0,
            y - gauges_h + 17.0,
            8.3,
            true,
            true,
            pal.accent,
        );
    }
    y -= gauges_h + 8.0;

    // 3. "Will It Work?" Video Format Readiness Matrix Card
    c.draw_glass_card(10.0, y - matrix_h, w - 20.0, matrix_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("WILL IT WORK? · PRO VIDEO READINESS", 22.0, y - 17.0, 8.8, true, pal.text_muted);
    c.draw_text_right("WRITE      READ", w - 22.0, y - 17.0, 7.8, true, true, pal.text_muted);
    if let Some(res) = &ui.disk_bench_result {
        let mut fy = y - 37.0;
        for fmt in res.formats.iter().take(6) {
            c.draw_text(&fmt.label, 22.0, fy, 8.6, false, pal.text_primary);
            let wc = if fmt.write_ok { pal.good } else { pal.crit };
            let rc = if fmt.read_ok { pal.good } else { pal.crit };
            c.fill_rounded_rect(w - 122.0, fy - 2.5, 46.0, 13.5, 4.0, wc.with_alpha(0.18));
            c.draw_text_center(if fmt.write_ok { "✓ PASS" } else { "✕ SLOW" }, w - 99.0, fy + 0.5, 7.4, true, true, wc);
            c.fill_rounded_rect(w - 68.0, fy - 2.5, 46.0, 13.5, 4.0, rc.with_alpha(0.18));
            c.draw_text_center(if fmt.read_ok { "✓ PASS" } else { "✕ SLOW" }, w - 45.0, fy + 0.5, 7.4, true, true, rc);
            fy -= 16.5;
        }
    } else if running {
        c.draw_text_center("Evaluating 1080p / 4K ProRes / 8K RAW cinema readiness…", w * 0.5, y - 68.0, 8.8, false, false, pal.text_secondary);
    } else {
        c.draw_text("Select volume & mode above, then click ▶ Start.", 22.0, y - 54.0, 9.2, false, pal.text_secondary);
        c.draw_text("Temp file uses F_NOCACHE/fsync and is cleaned up automatically.", 22.0, y - 72.0, 8.2, false, pal.text_muted);
    }

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel { image: c.finish()?, hits, flyouts: Vec::new(), width: w, height: h })
}

fn render_disks_panel(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    db: Option<&HistoryStore>,
    cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = PANEL_WIDTH;
    let tab_bar_h = 28.0;

    if ui.disk_tab == 1 {
        if ui.mesh_active_peer_id.is_some() {
            return render_remote_readonly_notice_panel("Space Map", ui, pal, w, tab_bar_h, true);
        }
        return render_space_map_panel(ui, pal, w, tab_bar_h);
    }
    if ui.disk_tab == 2 {
        if ui.mesh_active_peer_id.is_some() {
            return render_remote_readonly_notice_panel("File Locks Inspector", ui, pal, w, tab_bar_h, true);
        }
        return render_inspector_panel(ui, pal, w, tab_bar_h, false);
    }
    if ui.disk_tab == 3 {
        if ui.mesh_active_peer_id.is_some() {
            return render_remote_readonly_notice_panel("Disk Speed Test", ui, pal, w, tab_bar_h, true);
        }
        return render_disk_bench_panel(snap, ui, pal, w, tab_bar_h);
    }

    let breakdown = ostat_core::storage_map::sample_storage_breakdown_nonblocking();
    let is_net_fs = |fs: &str| {
        let f = fs.to_ascii_lowercase();
        matches!(f.as_str(), "smbfs" | "nfs" | "nfs4" | "afpfs" | "webdav" | "davfs" | "cifs" | "smb3" | "sshfs")
            || f.contains("smb")
            || f.contains("nfs")
    };
    let local_vols: Vec<_> = snap.disks.volumes.iter().filter(|v| !is_net_fs(&v.fs_type)).take(6).collect();
    let net_vols: Vec<_> = snap.disks.volumes.iter().filter(|v| is_net_fs(&v.fs_type)).take(6).collect();
    let vols: Vec<_> = local_vols.iter().chain(net_vols.iter()).copied().collect();
    let has_net_hdr = !local_vols.is_empty() && !net_vols.is_empty();
    let vols_h = 12.0 + vols.len().max(1) as f64 * 36.0 + if has_net_hdr { 18.0 } else { 0.0 };
    let cat_rows = ((breakdown.categories.len().min(6) + 1) / 2).max(1);
    let breakdown_h = 44.0 + cat_rows as f64 * 16.0 + 6.0;
    let wave_h = 136.0;
    let smart_n = snap.disks.smart_drives.len().min(2);
    let smart_row_h = |d: &ostat_core::disks::SmartDriveInfo| -> f64 {
        if d.health_pct.is_some() || d.temperature_c.is_some() || d.data_written_bytes.is_some() {
            42.0
        } else {
            24.0
        }
    };
    let smart_h = if smart_n > 0 {
        26.0 + snap.disks.smart_drives.iter().take(smart_n).map(smart_row_h).sum::<f64>() + 6.0
    } else {
        0.0
    };
    let proc_n = snap.processes.top_disk.len().min(4);
    let proc_h = 26.0 + proc_n.max(1) as f64 * 20.0 + 6.0;
    let h = 12.0
        + tab_bar_h
        + 6.0
        + vols_h
        + 8.0
        + breakdown_h
        + 8.0
        + wave_h
        + 8.0
        + if smart_h > 0.0 { smart_h + 8.0 } else { 0.0 }
        + proc_h
        + 12.0
        + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let mut flyouts = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    draw_disk_tab_strip(&c, &mut hits, ui, pal, w, y);
    y -= tab_bar_h + 6.0;

    // 1. Volumes Card with Circular % Ring Badges (Local Drives first, then Network Drives!)
    c.draw_glass_card(10.0, y - vols_h, w - 20.0, vols_h, 10.0, pal.card_bg, pal.border, pal.specular);
    let mut cur_ry = y - 24.0;
    for (i, v) in vols.iter().enumerate() {
        if has_net_hdr && i == local_vols.len() {
            c.draw_text("NETWORK DRIVES", 22.0, cur_ry + 4.0, 8.6, true, pal.text_muted);
            cur_ry -= 18.0;
        }
        let ry = cur_ry;
        cur_ry -= 36.0;
        let right_lim = if v.is_removable { w - 72.0 } else { w - 20.0 };
        let row_rect = CGRect::new(16.0, ry - 15.0, right_lim - 16.0, 32.0);
        let is_sel = ui.selected_drive_mount.as_deref() == Some(v.mount_point.as_str())
            && ui.active_flyout == Some(DetailChartKind::DriveDetail);
        if is_sel || hovered(ui, row_rect) {
            c.fill_rounded_rect(
                row_rect.origin.x,
                row_rect.origin.y,
                row_rect.size.width,
                row_rect.size.height,
                6.0,
                if is_sel { pal.pill_active.with_alpha(0.35) } else { pal.card_hover },
            );
        }
        hits.push(HitRegion {
            rect: row_rect,
            action: UiAction::SelectDrive(v.mount_point.clone()),
        });

        let ring_col = if v.used_pct >= 90.0 {
            pal.crit
        } else if v.used_pct >= 75.0 {
            pal.warn
        } else {
            pal.cpu_user
        };
        c.draw_ring_gauge(34.0, ry, 13.0, 2.4, v.used_pct / 100.0, pal.well_bg, ring_col);
        c.draw_text_center(&format!("{:.0}", v.used_pct.round()), 34.0, ry - 3.5, 8.8, true, true, pal.text_primary);

        c.draw_text(&v.name.chars().take(18).collect::<String>(), 56.0, ry + 3.0, 11.2, true, pal.text_primary);
        c.draw_text(
            &format!("{} free · {}", format_bytes(v.free_bytes), v.fs_type),
            56.0,
            ry - 11.0,
            9.2,
            false,
            pal.text_secondary,
        );

        // Live per-drive I/O activity sparkline + R/W readout
        let right_edge = if v.is_removable { w - 72.0 } else { w - 20.0 };
        let vkey = format!("disk_vol:{}", v.mount_point);
        let vhist = hist.sensor_values(&vkey);
        let total_io = v.read_bytes_per_sec + v.write_bytes_per_sec;
        let max_io = vhist.iter().copied().fold(total_io.max(1024.0 * 64.0), f64::max) * 1.15;
        let io_col = if total_io > 1024.0 * 1024.0 {
            pal.accent
        } else if total_io > 1024.0 {
            pal.good
        } else {
            pal.text_muted
        };
        let io_lbl = if total_io >= 1024.0 {
            format!("R {} · W {}", format_rate(v.read_bytes_per_sec), format_rate(v.write_bytes_per_sec))
        } else if v.is_network {
            "SMB".to_string()
        } else {
            "Idle".to_string()
        };
        draw_inline_sensor_spark(
            &c,
            pal,
            CGRect::new(right_edge - 46.0, ry + 2.0, 44.0, 10.5),
            &vhist,
            max_io,
            io_col,
        );
        c.draw_text_right(&io_lbl, right_edge - 2.0, ry - 11.0, 8.0, true, false, io_col);

        if v.is_removable {
            draw_pill_button(
                &c,
                &mut hits,
                ui,
                pal,
                CGRect::new(w - 66.0, ry - 10.0, 44.0, 20.0),
                "Eject",
                false,
                UiAction::EjectVolume(v.mount_point.clone()),
            );
        }
    }
    y -= vols_h + 8.0;

    // 1b. Gross Storage Breakdown Card (System, Apps, Developer, Docs, Media, Caches, Free)
    c.draw_glass_card(10.0, y - breakdown_h, w - 20.0, breakdown_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("STORAGE BREAKDOWN", 22.0, y - 17.0, 9.2, true, pal.text_muted);
    c.draw_text_right(
        &format!("{} used · {} free", format_bytes(breakdown.used_bytes), format_bytes(breakdown.free_bytes)),
        w - 22.0,
        y - 17.0,
        8.6,
        true,
        false,
        pal.text_secondary,
    );
    let segs: Vec<(f64, Rgba)> = breakdown
        .categories
        .iter()
        .map(|cat| (cat.pct / 100.0, storage_cat_color(&cat.label, pal)))
        .collect();
    c.draw_segmented_bar(22.0, y - 34.0, w - 44.0, 8.5, pal.well_bg, &segs);
    for (ci, cat) in breakdown.categories.iter().take(6).enumerate() {
        let col = ci % 2;
        let row = ci / 2;
        let cx = if col == 0 { 22.0 } else { w * 0.5 + 4.0 };
        let cy = y - 50.0 - row as f64 * 16.0;
        c.fill_circle(cx + 3.0, cy + 3.5, 2.8, storage_cat_color(&cat.label, pal));
        c.draw_text(&trunc_label(&cat.label, 12), cx + 10.0, cy, 8.8, false, pal.text_primary);
        c.draw_text_right(
            &format_bytes(cat.bytes),
            if col == 0 { w * 0.5 - 8.0 } else { w - 22.0 },
            cy,
            8.6,
            true,
            false,
            pal.text_secondary,
        );
    }
    y -= breakdown_h + 8.0;

    // 2. Centered Mirrored Disk Activity Waveform Card (Screenshot 4!)
    let disk_wave_rect = CGRect::new(10.0, y - wave_h, w - 20.0, wave_h);
    c.draw_glass_card(10.0, y - wave_h, w - 20.0, wave_h, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut hits, &mut flyouts, ui, pal, disk_wave_rect, DetailChartKind::DiskActivity);
    draw_range_selector(&c, &mut hits, ui, pal, w - 20.0, y - 22.0);
    c.draw_text("ACTIVITY", 22.0, y - 18.0, 9.8, true, pal.text_muted);

    // Dual large speed headers
    c.draw_text_center(
        &format_rate(snap.disks.activity.read_bytes_per_sec),
        w * 0.28,
        y - 41.0,
        14.0,
        true,
        true,
        pal.text_primary,
    );
    c.fill_circle(w * 0.28 - 22.0, y - 50.0, 3.2, pal.disk_read);
    c.draw_text("Read", w * 0.28 - 14.0, y - 53.5, 9.8, false, pal.text_secondary);

    c.draw_text_center(
        &format_rate(snap.disks.activity.write_bytes_per_sec),
        w * 0.72,
        y - 41.0,
        14.0,
        true,
        true,
        pal.text_primary,
    );
    c.fill_circle(w * 0.72 - 22.0, y - 50.0, 3.2, pal.disk_write);
    c.draw_text("Write", w * 0.72 - 14.0, y - 53.5, 9.8, false, pal.text_secondary);

    let series: Vec<(f64, f64)> = if ui.history_range == HistoryRange::Live {
        hist.disk_io.iter().copied().collect()
    } else if let Some(store) = db {
        let s = store.query_disk_series(ui.history_range, snap.timestamp.timestamp(), 60);
        if s.is_empty() { hist.disk_io.iter().copied().collect() } else { s }
    } else {
        hist.disk_io.iter().copied().collect()
    };
    let peak = series.iter().map(|&(a, b)| a.max(b)).fold(1024.0 * 64.0, f64::max);
    let wrect = CGRect::new(20.0, y - wave_h + 24.0, w - 40.0, 50.0);
    c.fill_rounded_rect(wrect.origin.x, wrect.origin.y, wrect.size.width, wrect.size.height, 4.0, pal.well_bg);
    if cfg.centered_waveforms {
        c.draw_centered_mirrored_waveform(wrect, &series, peak, 56, pal.disk_read, pal.disk_write, pal.grid);
    } else {
        let rs: Vec<f64> = series.iter().map(|&(a, _)| a).collect();
        let ws: Vec<f64> = series.iter().map(|&(_, b)| b).collect();
        c.draw_smooth_area_chart(wrect, &rs, peak, pal.disk_read, 0.35);
        c.draw_smooth_area_chart(wrect, &ws, peak, pal.disk_write, 0.30);
    }
    let rs: Vec<f64> = series.iter().map(|&(a, _)| a).collect();
    draw_chart_hover_overlay(&c, ui, pal, wrect, &rs, peak, pal.disk_read, |v| {
        format!("R {}", format_rate(v))
    });

    c.draw_mono(
        &format!("Peak {}", format_rate(peak)),
        22.0,
        y - wave_h + 8.0,
        9.0,
        false,
        pal.text_secondary,
    );
    let avg_lat = snap
        .disks
        .activity
        .read_latency_ms
        .max(snap.disks.activity.write_latency_ms);
    let iops_str = if avg_lat > 0.05 {
        format!(
            "IOPS R:{:.0} W:{:.0} · {:.1}ms",
            snap.disks.activity.read_iops, snap.disks.activity.write_iops, avg_lat
        )
    } else {
        format!(
            "IOPS R:{:.0} W:{:.0}",
            snap.disks.activity.read_iops, snap.disks.activity.write_iops
        )
    };
    c.draw_text_right(
        &iops_str,
        w - 22.0,
        y - wave_h + 8.0,
        9.0,
        true,
        false,
        pal.text_secondary,
    );
    y -= wave_h + 8.0;

    // 3. Rich NVMe / SSD SMART Health Card
    if smart_n > 0 {
        c.draw_glass_card(10.0, y - smart_h, w - 20.0, smart_h, 10.0, pal.card_bg, pal.border, pal.specular);
        c.draw_text("SSD & DRIVE HEALTH · SMART", 22.0, y - 17.0, 9.2, true, pal.text_muted);
        c.draw_text_right(ostat_core::EDITION_NAME, w - 22.0, y - 17.0, 8.4, true, true, pal.accent);
        let mut sy = y - 35.0;
        for d in snap.disks.smart_drives.iter().take(smart_n) {
            let h_col = match d.health_pct {
                Some(h) if h < 70.0 => pal.crit,
                Some(h) if h < 88.0 => pal.warn,
                _ => if d.status == "Warning" { pal.crit } else { pal.good },
            };
            let title = format!("{} ({})", trunc_label(&d.model, 22), trunc_label(&d.protocol, 10));
            c.draw_text(&title, 22.0, sy, 9.8, true, pal.text_primary);
            let badge = if let Some(hp) = d.health_pct {
                format!("{:.0}% · {}", hp, d.status)
            } else {
                d.status.clone()
            };
            c.draw_text_right(&badge, w - 22.0, sy, 9.2, true, true, h_col);
            if d.health_pct.is_some() || d.temperature_c.is_some() || d.data_written_bytes.is_some() {
                let mut m1 = Vec::new();
                if let Some(t) = d.temperature_c {
                    m1.push(cfg.format_temp_short(t));
                }
                if let Some(u) = d.percentage_used {
                    m1.push(format!("Wear {u}%"));
                }
                if let Some(sp) = d.available_spare_pct {
                    m1.push(format!("Spare {sp}%"));
                }
                if let Some(poh) = d.power_on_hours {
                    m1.push(format!("{poh}h"));
                }
                if let Some(wb) = d.data_written_bytes {
                    m1.push(format!("TBW {}", format_bytes(wb)));
                }
                if let Some(err) = d.media_errors {
                    m1.push(format!("{err} err"));
                }
                c.draw_mono(&trunc_label(&m1.join(" · "), 48), 22.0, sy - 15.0, 8.1, false, pal.text_secondary);
                sy -= 42.0;
            } else {
                sy -= 24.0;
            }
        }
        y -= smart_h + 8.0;
    }

    // 4. Processes Card
    let max_d = snap.processes.top_disk.first().map(|p| (p.disk_read_bytes_per_sec + p.disk_write_bytes_per_sec).max(1024.0)).unwrap_or(1024.0);
    let rows: Vec<_> = snap
        .processes
        .top_disk
        .iter()
        .take(proc_n)
        .map(|p| {
            let io = p.disk_read_bytes_per_sec + p.disk_write_bytes_per_sec;
            (p.pid, p.name.clone(), format_rate(io), io / max_d, pal.disk_read)
        })
        .collect();
    draw_process_card(&c, &mut hits, ui, pal, 10.0, y, w - 20.0, "PROCESSES", &rows);

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    for f in &flyouts {
        draw_measure_hover_tooltip(&c, ui, pal, snap, hist, cfg, f.rect, f.kind);
    }
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts,
        width: w,
        height: h,
    })
}

fn trunc_label(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max_chars.saturating_sub(1)).collect::<String>())
    }
}

fn sankey_tag_color(tag: &str, pal: &ThemePalette) -> Rgba {
    match tag {
        "LISTEN" => pal.good,
        "ESTABLISHED" => pal.cpu_user,
        "UDP" => pal.warn,
        "LOCK" => pal.crit,
        "Database" => pal.warn,
        "Workspace" => pal.cpu_user,
        "RW" => pal.cpu_sys,
        "HTTPS" => pal.good,
        "HTTP" => pal.accent,
        "DNS" => pal.cpu_sys,
        "SSH" => pal.warn,
        "LAN" => pal.cpu_user,
        "RX" => pal.net_down,
        "TX" => pal.net_up,
        _ => pal.accent,
    }
}

/// Renders a proportional Liquid Glass Sankey ribbon flow diagram inside `rect`
/// (`x` left-to-right, `y` bottom-to-top in CoreGraphics coordinates).
fn draw_sankey_diagram(
    c: &Canvas,
    pal: &ThemePalette,
    rect: CGRect,
    flows: &[ostat_core::inspector::SankeyFlow],
    empty_msg: &str,
) {
    let _ = draw_sankey_diagram_opts(c, pal, rect, flows, empty_msg, 7, 12, 14, None);
}

#[allow(clippy::too_many_arguments)]
fn draw_sankey_diagram_opts(
    c: &Canvas,
    pal: &ThemePalette,
    rect: CGRect,
    flows: &[ostat_core::inspector::SankeyFlow],
    empty_msg: &str,
    max_nodes: usize,
    left_chars: usize,
    right_chars: usize,
    hover_pos: Option<(f64, f64)>,
) -> Option<String> {
    c.fill_rounded_rect(
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
        6.0,
        pal.well_bg,
    );
    if flows.is_empty() {
        c.draw_text_center(
            empty_msg,
            rect.origin.x + rect.size.width * 0.5,
            rect.origin.y + rect.size.height * 0.5 - 4.0,
            9.5,
            false,
            false,
            pal.text_muted,
        );
        return None;
    }

    let mut left_totals: std::collections::BTreeMap<String, f64> = std::collections::BTreeMap::new();
    for f in flows {
        *left_totals.entry(f.source.clone()).or_default() += f.weight.max(1) as f64;
    }
    let mut left_nodes: Vec<(String, f64)> = left_totals.into_iter().collect();
    left_nodes.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    left_nodes.truncate(max_nodes);
    let left_set: std::collections::HashSet<&str> =
        left_nodes.iter().map(|(s, _)| s.as_str()).collect();

    let mut active_flows: Vec<&ostat_core::inspector::SankeyFlow> = flows
        .iter()
        .filter(|f| left_set.contains(f.source.as_str()))
        .collect();
    let mut right_filtered: std::collections::BTreeMap<String, f64> =
        std::collections::BTreeMap::new();
    for f in &active_flows {
        *right_filtered.entry(f.target.clone()).or_default() += f.weight.max(1) as f64;
    }
    let mut right_nodes: Vec<(String, f64)> = right_filtered.into_iter().collect();
    right_nodes.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    right_nodes.truncate(max_nodes);
    let right_set: std::collections::HashSet<&str> =
        right_nodes.iter().map(|(s, _)| s.as_str()).collect();
    active_flows.retain(|f| right_set.contains(f.target.as_str()));

    if active_flows.is_empty() {
        c.draw_text_center(
            empty_msg,
            rect.origin.x + rect.size.width * 0.5,
            rect.origin.y + rect.size.height * 0.5 - 4.0,
            9.5,
            false,
            false,
            pal.text_muted,
        );
        return None;
    }

    let mut l_sum: std::collections::HashMap<&str, f64> = std::collections::HashMap::new();
    let mut r_sum: std::collections::HashMap<&str, f64> = std::collections::HashMap::new();
    for f in &active_flows {
        *l_sum.entry(f.source.as_str()).or_default() += f.weight.max(1) as f64;
        *r_sum.entry(f.target.as_str()).or_default() += f.weight.max(1) as f64;
    }
    left_nodes.retain(|(s, _)| l_sum.contains_key(s.as_str()));
    for (s, w) in &mut left_nodes {
        *w = *l_sum.get(s.as_str()).unwrap_or(&1.0);
    }
    left_nodes.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let left_idx_map: std::collections::HashMap<&str, usize> = left_nodes
        .iter()
        .enumerate()
        .map(|(i, (s, _))| (s.as_str(), i))
        .collect();

    right_nodes.retain(|(s, _)| r_sum.contains_key(s.as_str()));
    for (s, w) in &mut right_nodes {
        *w = *r_sum.get(s.as_str()).unwrap_or(&1.0);
    }
    let barycenter = |rname: &str| -> f64 {
        let mut num = 0.0;
        let mut den = 0.0;
        for f in &active_flows {
            if f.target == rname {
                if let Some(&li) = left_idx_map.get(f.source.as_str()) {
                    let wt = f.weight.max(1) as f64;
                    num += li as f64 * wt;
                    den += wt;
                }
            }
        }
        if den > 0.0 { num / den } else { 0.0 }
    };
    right_nodes.sort_by(|a, b| {
        barycenter(&a.0)
            .total_cmp(&barycenter(&b.0))
            .then_with(|| b.1.total_cmp(&a.1))
    });

    let pad_y = 7.0;
    let gap = 5.0;
    let avail_h = (rect.size.height - pad_y * 2.0).max(40.0);
    let top_y = rect.origin.y + rect.size.height - pad_y;

    let layout_column = |nodes: &[(String, f64)]| -> Vec<(f64, f64)> {
        let n = nodes.len().max(1);
        let usable = (avail_h - gap * (n.saturating_sub(1) as f64)).max(12.0);
        let min_h = (usable / n as f64).min(12.0);
        let tot_w: f64 = nodes.iter().map(|(_, w)| *w).sum::<f64>().max(1.0);
        let mut heights: Vec<f64> = nodes
            .iter()
            .map(|(_, w)| ((*w / tot_w) * usable).max(min_h))
            .collect();
        let sum_h: f64 = heights.iter().sum();
        if sum_h > usable {
            let scale = usable / sum_h;
            for h in &mut heights {
                *h *= scale;
            }
        }
        let mut out = Vec::with_capacity(n);
        let mut cur = top_y;
        for h in heights {
            out.push((cur - h, cur));
            cur -= h + gap;
        }
        out
    };

    let l_pos = layout_column(&left_nodes);
    let r_pos = layout_column(&right_nodes);

    let wide = rect.size.width >= 380.0;
    let l_margin = if wide { 128.0 } else { 88.0 };
    let r_margin = if wide { 138.0 } else { 96.0 };
    let l_bar_x = rect.origin.x + l_margin;
    let bar_w = if wide { 6.5 } else { 5.5 };
    let r_bar_x = rect.origin.x + rect.size.width - r_margin;
    let ribbon_x0 = l_bar_x + bar_w + 1.0;
    let ribbon_x1 = r_bar_x - 1.0;

    // Detect hovered node (left or right) when rendered inside an interactive detail flyout
    let mut hovered_node: Option<(bool, String, f64)> = None;
    if let Some((hx, hy)) = hover_pos {
        if rect.contains(hx, hy) {
            if hx <= l_bar_x + bar_w + 12.0 {
                for (i, (name, wt)) in left_nodes.iter().enumerate() {
                    let (bot, top) = l_pos[i];
                    if hy >= bot - 2.0 && hy <= top + 2.0 {
                        hovered_node = Some((true, name.clone(), *wt));
                        break;
                    }
                }
            } else if hx >= r_bar_x - 12.0 {
                for (i, (name, wt)) in right_nodes.iter().enumerate() {
                    let (bot, top) = r_pos[i];
                    if hy >= bot - 2.0 && hy <= top + 2.0 {
                        hovered_node = Some((false, name.clone(), *wt));
                        break;
                    }
                }
            }
        }
    }

    let mut l_cur: Vec<f64> = l_pos.iter().map(|&(_, top)| top).collect();
    let mut r_cur: Vec<f64> = r_pos.iter().map(|&(_, top)| top).collect();

    let right_idx_map: std::collections::HashMap<&str, usize> = right_nodes
        .iter()
        .enumerate()
        .map(|(i, (s, _))| (s.as_str(), i))
        .collect();

    active_flows.sort_by_key(|f| {
        (
            *left_idx_map.get(f.source.as_str()).unwrap_or(&99),
            *right_idx_map.get(f.target.as_str()).unwrap_or(&99),
        )
    });

    for f in &active_flows {
        let Some(&li) = left_idx_map.get(f.source.as_str()) else { continue };
        let Some(&ri) = right_idx_map.get(f.target.as_str()) else { continue };
        let wt = f.weight.max(1) as f64;
        let l_tot = left_nodes[li].1.max(1.0);
        let r_tot = right_nodes[ri].1.max(1.0);
        let l_span = (l_pos[li].1 - l_pos[li].0) * (wt / l_tot);
        let r_span = (r_pos[ri].1 - r_pos[ri].0) * (wt / r_tot);
        let y0_top = l_cur[li];
        let y0_bot = (y0_top - l_span).max(l_pos[li].0);
        l_cur[li] = y0_bot;

        let y1_top = r_cur[ri];
        let y1_bot = (y1_top - r_span).max(r_pos[ri].0);
        r_cur[ri] = y1_bot;

        let mut col = sankey_tag_color(&f.tag, pal);
        if let Some((is_left, ref hname, _)) = hovered_node {
            let matches = if is_left { &f.source == hname } else { &f.target == hname };
            if !matches {
                col = col.with_alpha(0.18);
            }
        }
        c.draw_sankey_ribbon(ribbon_x0, y0_top, y0_bot, ribbon_x1, y1_top, y1_bot, col);
    }

    let node_palette = [
        pal.cpu_user,
        pal.good,
        pal.accent,
        pal.warn,
        pal.cpu_sys,
        pal.net_down,
        pal.net_up,
    ];
    for (i, (name, _)) in left_nodes.iter().enumerate() {
        let (bot, top) = l_pos[i];
        let nh = (top - bot).max(4.0);
        let mut col = node_palette[i % node_palette.len()];
        let dimmed = hovered_node
            .as_ref()
            .map(|(is_l, hn, _)| *is_l && hn != name)
            .unwrap_or(false);
        if dimmed {
            col = col.with_alpha(0.35);
        }
        c.fill_rounded_rect(l_bar_x, bot, bar_w, nh, 2.2, col);
        let mid_y = (bot + top) * 0.5 - 3.6;
        c.draw_text_right(
            &trunc_label(name, left_chars),
            l_bar_x - 5.0,
            mid_y,
            if wide { 8.9 } else { 8.4 },
            false,
            true,
            if dimmed { pal.text_muted } else { pal.text_primary },
        );
    }

    for (i, (name, _)) in right_nodes.iter().enumerate() {
        let (bot, top) = r_pos[i];
        let nh = (top - bot).max(4.0);
        let tag = active_flows
            .iter()
            .find(|f| f.target == *name)
            .map(|f| f.tag.as_str())
            .unwrap_or("");
        let mut col = sankey_tag_color(tag, pal);
        let dimmed = hovered_node
            .as_ref()
            .map(|(is_l, hn, _)| !*is_l && hn != name)
            .unwrap_or(false);
        if dimmed {
            col = col.with_alpha(0.35);
        }
        c.fill_rounded_rect(r_bar_x, bot, bar_w, nh, 2.2, col);
        let mid_y = (bot + top) * 0.5 - 3.6;
        c.draw_mono(
            &trunc_label(name, right_chars),
            r_bar_x + bar_w + 5.0,
            mid_y,
            if wide { 8.5 } else { 8.1 },
            true,
            if dimmed { pal.text_muted } else { pal.text_primary },
        );
    }

    hovered_node.map(|(is_left, name, wt)| {
        let peers: Vec<String> = active_flows
            .iter()
            .filter(|f| if is_left { f.source == name } else { f.target == name })
            .take(3)
            .map(|f| if is_left { format!("{} ({})", f.target, f.tag) } else { format!("{} ({})", f.source, f.tag) })
            .collect();
        let dir = if is_left { "→" } else { "←" };
        format!("{} {dir} {} · weight {:.0}", name, peers.join(", "), wt)
    })
}

fn build_traffic_sankey_flows(
    snap: &TelemetrySnapshot,
    ui: &PanelUiState,
) -> (Vec<ostat_core::inspector::SankeyFlow>, &'static str) {
    let mut traffic_flows: Vec<ostat_core::inspector::SankeyFlow> = Vec::new();
    let sankey_subtitle = match ui.traffic_sankey_mode {
        0 => {
            traffic_flows = ui
                .inspector
                .as_ref()
                .filter(|i| !i.host_flows.is_empty())
                .map(|i| i.host_flows.clone())
                .unwrap_or_else(ostat_core::inspector::sample_traffic_host_flows);
            if !traffic_flows.is_empty() {
                "APPS → REMOTE HOSTS"
            } else {
                let src = snap
                    .network
                    .primary_interface
                    .clone()
                    .unwrap_or_else(|| "Active Link".into());
                if let Some(ref pub_ip) = snap.network.public_ip {
                    traffic_flows.push(ostat_core::inspector::SankeyFlow {
                        source: src.clone(),
                        target: pub_ip.clone(),
                        weight: 4,
                        tag: "HTTPS".into(),
                    });
                }
                if !snap.network.ping.host.is_empty() {
                    traffic_flows.push(ostat_core::inspector::SankeyFlow {
                        source: src.clone(),
                        target: snap.network.ping.host.clone(),
                        weight: 3,
                        tag: "ESTABLISHED".into(),
                    });
                }
                if let Some(ref ni) = ui.net_info {
                    if let Some(ref gw) = ni.connection.default_gateway_v4 {
                        traffic_flows.push(ostat_core::inspector::SankeyFlow {
                            source: src.clone(),
                            target: format!("GW {gw}"),
                            weight: 5,
                            tag: "LAN".into(),
                        });
                    }
                    for dns in ni.connection.dns_servers_v4.iter().take(2) {
                        traffic_flows.push(ostat_core::inspector::SankeyFlow {
                            source: src.clone(),
                            target: format!("DNS {dns}"),
                            weight: 3,
                            tag: "DNS".into(),
                        });
                    }
                }
                "LINK → HOSTS"
            }
        }
        1 => {
            for iface in &snap.network.interfaces {
                let rx_mb = (iface.total_rx_bytes / (1024 * 1024)).min(u32::MAX as u64) as u32;
                let tx_mb = (iface.total_tx_bytes / (1024 * 1024)).min(u32::MAX as u64) as u32;
                let rx_w = if rx_mb > 0 { rx_mb } else if iface.total_rx_bytes > 0 { 1 } else { 0 };
                let tx_w = if tx_mb > 0 { tx_mb } else if iface.total_tx_bytes > 0 { 1 } else { 0 };
                if rx_w > 0 {
                    traffic_flows.push(ostat_core::inspector::SankeyFlow {
                        source: iface.name.clone(),
                        target: "↓ Download".into(),
                        weight: rx_w,
                        tag: "RX".into(),
                    });
                }
                if tx_w > 0 {
                    traffic_flows.push(ostat_core::inspector::SankeyFlow {
                        source: iface.name.clone(),
                        target: "↑ Upload".into(),
                        weight: tx_w,
                        tag: "TX".into(),
                    });
                }
            }
            "BOOT VOLUME"
        }
        _ => {
            for p in snap.network.top_processes.iter().take(6) {
                if p.rx_bytes_per_sec >= 64.0 {
                    traffic_flows.push(ostat_core::inspector::SankeyFlow {
                        source: p.name.clone(),
                        target: "↓ Download".into(),
                        weight: ((p.rx_bytes_per_sec / 64.0).round() as u32).max(1),
                        tag: "RX".into(),
                    });
                }
                if p.tx_bytes_per_sec >= 64.0 {
                    traffic_flows.push(ostat_core::inspector::SankeyFlow {
                        source: p.name.clone(),
                        target: "↑ Upload".into(),
                        weight: ((p.tx_bytes_per_sec / 64.0).round() as u32).max(1),
                        tag: "TX".into(),
                    });
                }
            }
            if traffic_flows.is_empty() {
                let src = snap.network.primary_interface.clone().unwrap_or_else(|| "Active Link".into());
                let rx = ((snap.network.total_rx_bytes_per_sec / 256.0).round() as u32).max(1);
                let tx = ((snap.network.total_tx_bytes_per_sec / 256.0).round() as u32).max(1);
                traffic_flows.push(ostat_core::inspector::SankeyFlow { source: src.clone(), target: "↓ Download".into(), weight: rx, tag: "RX".into() });
                traffic_flows.push(ostat_core::inspector::SankeyFlow { source: src, target: "↑ Upload".into(), weight: tx, tag: "TX".into() });
            }
            "LIVE RATE"
        }
    };
    (traffic_flows, sankey_subtitle)
}

// ---------------------------------------------------------------------------
// 4. NETWORK PANEL (Traffic + On-Demand Open Ports & Locked Files Sankey!)
// ---------------------------------------------------------------------------
fn render_network_panel(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    db: Option<&HistoryStore>,
    cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = PANEL_WIDTH;
    let tab_bar_h = 28.0;

    if ui.network_tab == 1 {
        return render_network_info_panel(ui, pal, w, tab_bar_h);
    }
    if ui.network_tab == 2 {
        return render_network_lan_panel(ui, pal, w, tab_bar_h);
    }
    if ui.network_tab == 3 {
        return render_network_tools_panel(ui, pal, w, tab_bar_h);
    }
    if ui.network_tab == 4 {
        return render_inspector_panel(ui, pal, w, tab_bar_h, true);
    }

    let vpn_h = if snap.network.vpn.active { 46.0 } else { 0.0 };
    let wave_h = 138.0;
    let sankey_h = 172.0;
    let wifi_h = if snap.network.wifi.connected { 46.0 } else { 0.0 };
    let ip_h = 74.0;
    let has_sockets = snap.network.sockets.tcp_established > 0
        || snap.network.sockets.tcp_listen > 0
        || snap.network.sockets.udp_sockets > 0;
    let ping_h = if has_sockets { 52.0 } else { 36.0 };
    let iface_n = snap.network.interfaces.len().min(3);
    let iface_h = 26.0 + iface_n.max(1) as f64 * 20.0 + 6.0;
    let proc_n = snap.network.top_processes.len().min(3);
    let proc_h = if proc_n > 0 { 26.0 + proc_n as f64 * 20.0 + 6.0 } else { 0.0 };

    let h = 12.0
        + tab_bar_h
        + 6.0
        + if vpn_h > 0.0 { vpn_h + 8.0 } else { 0.0 }
        + wave_h
        + 8.0
        + sankey_h
        + 8.0
        + if wifi_h > 0.0 { wifi_h + 8.0 } else { 0.0 }
        + ip_h
        + 8.0
        + ping_h
        + 8.0
        + iface_h
        + if proc_h > 0.0 { 8.0 + proc_h } else { 0.0 }
        + 12.0
        + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let mut flyouts = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    draw_network_tab_strip(&c, &mut hits, ui, pal, w, y);
    y -= tab_bar_h + 6.0;

    // 0. Clear VPN Active Banner Card (when VPN tunnel is active!)
    if snap.network.vpn.active {
        c.draw_glass_card(10.0, y - vpn_h, w - 20.0, vpn_h, 10.0, pal.good.with_alpha(0.16), pal.good.with_alpha(0.55), pal.specular);
        let proto = snap.network.vpn.protocol.as_deref().unwrap_or("VPN Tunnel");
        let ifn = snap.network.vpn.interface.as_deref().unwrap_or("tunnel");
        c.draw_text(&format!("🔒 VPN ACTIVE · {proto}"), 22.0, y - 17.5, 9.2, true, pal.good);
        c.draw_text_right(ifn, w - 22.0, y - 17.5, 8.8, true, true, pal.text_primary);
        let sub = match snap.network.vpn.ipv4.as_deref() {
            Some(ip) => format!("Tunnel {ip} · WAN/DNS/Route via VPN · LAN via Wi-Fi"),
            None => "WAN IP, DNS, Ping & Route traverse VPN tunnel".to_string(),
        };
        c.draw_mono(&trunc_label(&sub, 44), 22.0, y - 35.0, 8.0, false, pal.text_secondary);
        y -= vpn_h + 8.0;
    }

    // 1. Centered Mirrored Bandwidth Waveform Card (Screenshot 5!)
    let net_wave_rect = CGRect::new(10.0, y - wave_h, w - 20.0, wave_h);
    c.draw_glass_card(10.0, y - wave_h, w - 20.0, wave_h, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut hits, &mut flyouts, ui, pal, net_wave_rect, DetailChartKind::NetworkBandwidth);
    let prim_name = snap.network.primary_interface.as_deref().unwrap_or("Automatic");
    c.draw_text(&format!("NETWORK · {prim_name}"), 22.0, y - 18.0, 9.6, true, pal.text_muted);
    draw_range_selector(&c, &mut hits, ui, pal, w - 20.0, y - 22.0);

    c.draw_text_center(
        &format_rate(snap.network.total_tx_bytes_per_sec),
        w * 0.28,
        y - 42.0,
        14.0,
        true,
        true,
        pal.text_primary,
    );
    c.fill_circle(w * 0.28 - 26.0, y - 51.0, 3.2, pal.net_up);
    c.draw_text("Upload", w * 0.28 - 18.0, y - 54.5, 9.8, false, pal.text_secondary);

    c.draw_text_center(
        &format_rate(snap.network.total_rx_bytes_per_sec),
        w * 0.72,
        y - 42.0,
        14.0,
        true,
        true,
        pal.text_primary,
    );
    c.fill_circle(w * 0.72 - 32.0, y - 51.0, 3.2, pal.net_down);
    c.draw_text("Download", w * 0.72 - 24.0, y - 54.5, 9.8, false, pal.text_secondary);

    let series_dn_up: Vec<(f64, f64)> = if ui.history_range == HistoryRange::Live {
        hist.network.iter().copied().collect()
    } else if let Some(store) = db {
        let s = store.query_network_series(ui.history_range, snap.timestamp.timestamp(), 60);
        if s.is_empty() { hist.network.iter().copied().collect() } else { s }
    } else {
        hist.network.iter().copied().collect()
    };
    let series_up_dn: Vec<(f64, f64)> = series_dn_up.iter().map(|&(dn, up)| (up, dn)).collect();
    let peak = series_dn_up.iter().map(|&(a, b)| a.max(b)).fold(1024.0 * 16.0, f64::max);

    let wrect = CGRect::new(20.0, y - wave_h + 24.0, w - 40.0, 50.0);
    c.fill_rounded_rect(wrect.origin.x, wrect.origin.y, wrect.size.width, wrect.size.height, 4.0, pal.well_bg);
    if cfg.centered_waveforms {
        c.draw_centered_mirrored_waveform(wrect, &series_up_dn, peak, 56, pal.net_up, pal.net_down, pal.grid);
    } else {
        let ds: Vec<f64> = series_dn_up.iter().map(|&(a, _)| a).collect();
        let us: Vec<f64> = series_dn_up.iter().map(|&(_, b)| b).collect();
        c.draw_smooth_area_chart(wrect, &ds, peak, pal.net_down, 0.36);
        c.draw_smooth_area_chart(wrect, &us, peak, pal.net_up, 0.30);
    }
    let ds: Vec<f64> = series_dn_up.iter().map(|&(a, _)| a).collect();
    draw_chart_hover_overlay(&c, ui, pal, wrect, &ds, peak, pal.net_down, |v| {
        format!("↓ {}", format_rate(v))
    });

    let primary_totals = snap.network.interfaces.iter().find(|i| i.is_primary);
    c.draw_mono(
        &format!(
            "Up {}",
            primary_totals.map(|i| format_bytes(i.total_tx_bytes)).unwrap_or_else(|| "—".into())
        ),
        22.0,
        y - wave_h + 8.0,
        9.0,
        false,
        pal.text_secondary,
    );
    c.draw_text_right(
        &format!(
            "Down {}",
            primary_totals.map(|i| format_bytes(i.total_rx_bytes)).unwrap_or_else(|| "—".into())
        ),
        w - 22.0,
        y - wave_h + 8.0,
        9.0,
        true,
        false,
        pal.text_secondary,
    );
    y -= wave_h + 8.0;

    // 1b. Traffic Flow Sankey Card (Defaults to Hosts; switchable Hosts | Ifaces | Live)
    let sankey_card_rect = CGRect::new(10.0, y - sankey_h, w - 20.0, sankey_h);
    c.draw_glass_card(10.0, y - sankey_h, w - 20.0, sankey_h, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut hits, &mut flyouts, ui, pal, sankey_card_rect, DetailChartKind::TrafficSankey);
    let (traffic_flows, sankey_subtitle) = build_traffic_sankey_flows(snap, ui);
    c.draw_text("TRAFFIC FLOW · HOSTS", 22.0, y - 18.0, 9.4, true, pal.text_muted);
    c.draw_text_right(sankey_subtitle, w - 22.0, y - 18.0, 8.4, true, false, pal.text_secondary);
    let sm_w = (w - 40.0 - 8.0) / 3.0;
    for (i, (m, lbl)) in [(0, "Hosts"), (1, "Ifaces"), (2, "Live")].iter().enumerate() {
        draw_pill_button(
            &c, &mut hits, ui, pal,
            CGRect::new(20.0 + i as f64 * (sm_w + 4.0), y - 42.0, sm_w, 17.5),
            lbl, ui.traffic_sankey_mode == *m, UiAction::SelectTrafficSankeyMode(*m),
        );
    }
    let srect = CGRect::new(18.0, y - sankey_h + 10.0, w - 36.0, sankey_h - 58.0);
    draw_sankey_diagram(&c, pal, srect, &traffic_flows, "Waiting for active host connections…");
    y -= sankey_h + 8.0;

    // 2. Wi-Fi Card (when connected)
    if snap.network.wifi.connected {
        let wf = &snap.network.wifi;
        c.draw_glass_card(10.0, y - wifi_h, w - 20.0, wifi_h, 10.0, pal.card_bg, pal.border, pal.specular);
        let ssid = wf.ssid.as_deref().unwrap_or("Wi-Fi");
        c.draw_text("WI-FI", 22.0, y - 18.0, 9.5, true, pal.text_muted);
        c.draw_text_right(ssid, w - 52.0, y - 18.0, 10.5, false, true, pal.text_primary);
        let rssi = wf.rssi_dbm.unwrap_or(-65);
        let bars = if rssi >= -55 { 4 } else if rssi >= -67 { 3 } else if rssi >= -78 { 2 } else { 1 };
        for b in 0..4 {
            let bx = w - 42.0 + b as f64 * 5.0;
            let bh = 4.0 + b as f64 * 2.6;
            c.fill_rounded_rect(bx, y - 20.0, 3.2, bh, 1.2, if b < bars { pal.good } else { pal.well_bg });
        }
        let noise = wf.noise_dbm.unwrap_or(-90);
        let snr = rssi - noise;
        c.draw_mono(
            &format!("{} dBm · SNR {} dB · {:.0} Mbps", rssi, snr, wf.tx_rate_mbps.unwrap_or(0.0)),
            22.0,
            y - 36.0,
            9.0,
            false,
            pal.text_secondary,
        );
        y -= wifi_h + 8.0;
    }

    // 3. IP Addresses Card (Public + Private + Click Copy)
    c.draw_glass_card(10.0, y - ip_h, w - 20.0, ip_h, 10.0, pal.card_bg, pal.border, pal.specular);
    let pub_ip = snap.network.public_ip.clone().unwrap_or_else(|| "Detecting…".into());
    let priv_ip = snap.network.interfaces.iter().find(|i| i.is_primary).and_then(|i| i.ipv4.clone()).unwrap_or_else(|| "—".into());

    c.draw_text("PUBLIC IP", 22.0, y - 24.0, 9.5, true, pal.text_muted);
    c.draw_mono(&pub_ip, 108.0, y - 24.0, 10.4, true, pal.text_primary);
    if snap.network.public_ip.is_some() {
        draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 64.0, y - 29.0, 44.0, 18.0), "Copy", false, UiAction::CopyText(pub_ip));
    }

    c.draw_text("PRIVATE IP", 22.0, y - 52.0, 9.5, true, pal.text_muted);
    c.draw_mono(&priv_ip, 108.0, y - 52.0, 10.4, true, pal.text_secondary);
    draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 64.0, y - 57.0, 44.0, 18.0), "Copy", false, UiAction::CopyText(priv_ip));
    if let Some(toast) = &ui.copied_toast {
        c.draw_text(toast, 22.0, y - 68.0, 8.5, true, pal.good);
    }
    y -= ip_h + 8.0;

    // 4. PING + Jitter + Active Sockets Row
    c.draw_glass_card(10.0, y - ping_h, w - 20.0, ping_h, 9.0, pal.card_bg, pal.border, pal.specular);
    let lat_col = match snap.network.ping.latency_ms {
        Some(ms) if ms < 40.0 => pal.good,
        Some(ms) if ms < 120.0 => pal.warn,
        Some(_) => pal.crit,
        None => pal.text_muted,
    };
    c.draw_text("PING", 22.0, y - 22.0, 9.8, true, pal.text_muted);
    c.fill_circle(64.0, y - 18.5, 4.0, lat_col);
    c.draw_mono(&snap.network.ping.host, 75.0, y - 22.0, 10.4, false, pal.text_primary);
    let lat_str = match (snap.network.ping.latency_ms, snap.network.ping.jitter_ms) {
        (Some(m), Some(j)) if j >= 0.1 => format!("{:.1} ms ±{:.1}", m, j),
        (Some(m), _) => format!("{:.1} ms", m),
        _ => "—".into(),
    };
    c.draw_text_right(&lat_str, w - 22.0, y - 22.0, 10.4, true, true, lat_col);
    if has_sockets {
        let sk = &snap.network.sockets;
        c.draw_text("SOCKETS", 22.0, y - 40.0, 8.8, true, pal.text_muted);
        c.draw_text_right(
            &format!("TCP {} est · {} listen · {} UDP", sk.tcp_established, sk.tcp_listen, sk.udp_sockets),
            w - 22.0,
            y - 40.0,
            9.0,
            true,
            false,
            pal.text_secondary,
        );
    }
    y -= ping_h + 8.0;

    // 5. Interfaces Card
    c.draw_glass_card(10.0, y - iface_h, w - 20.0, iface_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("INTERFACES", 22.0, y - 17.0, 9.5, true, pal.text_muted);
    for (i, iface) in snap.network.interfaces.iter().take(iface_n).enumerate() {
        let iy = y - 35.0 - i as f64 * 20.0;
        c.fill_circle(25.0, iy + 3.5, 3.0, if iface.is_primary { pal.good } else { pal.text_muted });
        c.draw_mono(&trunc_label(&iface.name, 10), 34.0, iy, 9.8, iface.is_primary, pal.text_primary);
        c.draw_mono(iface.ipv4.as_deref().unwrap_or("—"), 106.0, iy, 9.2, false, pal.text_secondary);
        c.draw_text_right(
            &format!("↑{} ↓{}", format_rate(iface.tx_bytes_per_sec).replace("/s", ""), format_rate(iface.rx_bytes_per_sec).replace("/s", "")),
            w - 22.0,
            iy,
            9.0,
            true,
            false,
            pal.text_secondary,
        );
    }
    y -= iface_h + 8.0;

    // 6. Top Network Processes
    if proc_n > 0 {
        let max_np = snap.network.top_processes.first().map(|p| (p.rx_bytes_per_sec + p.tx_bytes_per_sec).max(1024.0)).unwrap_or(1024.0);
        let rows: Vec<_> = snap
            .network
            .top_processes
            .iter()
            .take(proc_n)
            .map(|p| {
                let tot = p.rx_bytes_per_sec + p.tx_bytes_per_sec;
                let matched_pid = snap
                    .processes
                    .top_cpu
                    .iter()
                    .chain(snap.processes.top_memory.iter())
                    .chain(snap.processes.top_disk.iter())
                    .chain(snap.processes.top_energy.iter())
                    .find(|pe| pe.name.eq_ignore_ascii_case(&p.name))
                    .map(|pe| pe.pid)
                    .unwrap_or(0);
                (matched_pid, p.name.clone(), format_rate(tot), tot / max_np, pal.net_down)
            })
            .collect();
        draw_process_card(&c, &mut hits, ui, pal, 10.0, y, w - 20.0, "PROCESSES", &rows);
    }

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    for f in &flyouts {
        draw_measure_hover_tooltip(&c, ui, pal, snap, hist, cfg, f.rect, f.kind);
    }
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts,
        width: w,
        height: h,
    })
}

fn draw_network_tab_strip(
    c: &Canvas,
    hits: &mut Vec<HitRegion>,
    ui: &PanelUiState,
    pal: &ThemePalette,
    w: f64,
    y_top: f64,
) {
    c.draw_glass_card(10.0, y_top - 28.0, w - 20.0, 28.0, 9.0, pal.card_bg, pal.border, pal.specular);
    let tabs = [(0, "Traffic"), (1, "Info"), (2, "LAN"), (3, "Tools"), (4, "Ports")];
    let gap = 3.5;
    let avail = w - 20.0 - 12.0;
    let tw = (avail - gap * (tabs.len() as f64 - 1.0)) / tabs.len() as f64;
    let py = y_top - 23.5;
    for (i, (idx, lbl)) in tabs.iter().enumerate() {
        let tx = 16.0 + i as f64 * (tw + gap);
        draw_pill_button(
            c,
            hits,
            ui,
            pal,
            CGRect::new(tx, py, tw, 19.0),
            lbl,
            ui.network_tab == *idx,
            UiAction::SelectNetworkTab(*idx),
        );
    }
}

pub fn resolve_net_tool_target(ui: &PanelUiState) -> (String, String) {
    let info_owned;
    let info = if let Some(ref ni) = ui.net_info {
        ni
    } else {
        info_owned = ostat_core::net_analyzer::collect_network_info();
        &info_owned
    };
    let gw = info.connection.default_gateway_v4.clone().unwrap_or_else(|| "192.168.1.1".into());
    let local_ip = info.wifi.ipv4.clone().unwrap_or_else(|| "192.168.1.10".into());
    let mac = info
        .wifi
        .bssid
        .clone()
        .or_else(|| info.interfaces.first().and_then(|i| i.mac.clone()))
        .unwrap_or_else(|| "00:00:5e:00:53:01".into());
    let host = if let Some(ref custom) = ui.custom_tool_host {
        if !custom.is_empty() {
            let resolved_mac = if custom.contains(':')
                || (custom.contains('-') && custom.len() >= 8 && custom.chars().filter(|c| c.is_ascii_hexdigit()).count() >= 6)
            {
                custom.clone()
            } else {
                mac
            };
            return (custom.clone(), resolved_mac);
        }
        gw
    } else {
        match ui.net_tool_target {
            0 => gw,
            1 => "1.1.1.1".to_string(),
            2 => "8.8.8.8".to_string(),
            _ => local_ip,
        }
    };
    (host, mac)
}

const WORLD_COASTLINES: &[&[(f64, f64)]] = &[
    // North & Central America (lon, lat)
    &[(-166.0,60.0),(-162.0,70.0),(-140.0,70.0),(-124.0,69.0),(-104.0,69.0),(-94.0,63.0),(-82.0,63.0),(-78.0,53.0),(-64.0,59.0),(-55.0,52.0),(-60.0,46.0),(-66.0,44.0),(-70.0,42.0),(-74.0,40.0),(-76.0,35.0),(-81.0,31.0),(-80.0,25.0),(-82.0,25.0),(-83.0,29.0),(-89.0,30.0),(-97.0,26.0),(-97.0,21.0),(-95.0,18.0),(-90.0,21.0),(-87.0,21.0),(-88.0,16.0),(-83.0,15.0),(-83.0,10.0),(-78.0,8.0),(-80.0,9.0),(-85.0,10.0),(-89.0,13.0),(-93.0,15.0),(-100.0,17.0),(-105.0,20.0),(-109.0,24.0),(-112.0,24.0),(-111.0,29.0),(-117.0,32.0),(-121.0,35.0),(-124.0,41.0),(-124.0,48.0),(-130.0,54.0),(-138.0,59.0),(-151.0,60.0),(-160.0,56.0)],
    // Greenland
    &[(-52.0,60.0),(-42.0,60.0),(-34.0,68.0),(-22.0,71.0),(-18.0,79.0),(-28.0,83.0),(-48.0,83.0),(-68.0,77.0),(-56.0,68.0)],
    // Cuba / Caribbean
    &[(-84.0,22.0),(-79.0,23.0),(-74.0,20.0),(-77.0,20.0),(-82.0,22.0)],
    // South America
    &[(-78.0,9.0),(-74.0,11.0),(-70.0,12.0),(-62.0,10.0),(-52.0,4.0),(-48.0,0.0),(-35.0,-6.0),(-38.0,-14.0),(-41.0,-22.0),(-48.0,-26.0),(-54.0,-34.0),(-58.0,-38.0),(-65.0,-43.0),(-68.0,-55.0),(-74.0,-52.0),(-75.0,-46.0),(-72.0,-35.0),(-71.0,-18.0),(-77.0,-12.0),(-81.0,-5.0),(-80.0,1.0),(-78.0,4.0)],
    // Iceland
    &[(-24.0,64.0),(-14.0,64.0),(-14.0,66.0),(-23.0,66.0)],
    // Great Britain & Ireland
    &[(-6.0,50.0),(2.0,51.0),(1.0,53.0),(-2.0,56.0),(-2.0,58.0),(-6.0,58.0),(-6.0,54.0),(-5.0,51.0)],
    &[(-10.0,52.0),(-6.0,52.0),(-6.0,55.0),(-9.0,55.0)],
    // Europe
    &[(-9.0,37.0),(-9.0,43.0),(-2.0,43.0),(-4.0,48.0),(2.0,51.0),(8.0,54.0),(10.0,58.0),(5.0,61.0),(11.0,65.0),(18.0,70.0),(30.0,70.0),(42.0,66.0),(48.0,56.0),(40.0,47.0),(31.0,46.0),(29.0,41.0),(24.0,38.0),(22.0,37.0),(20.0,40.0),(14.0,45.0),(16.0,40.0),(18.0,40.0),(15.0,38.0),(12.0,42.0),(9.0,44.0),(5.0,43.0),(0.0,39.0),(-5.0,36.0)],
    // Africa
    &[(-17.0,15.0),(-16.0,21.0),(-12.0,28.0),(-6.0,35.0),(3.0,37.0),(10.0,37.0),(11.0,33.0),(20.0,32.0),(32.0,31.0),(34.0,27.0),(43.0,12.0),(51.0,11.0),(45.0,2.0),(41.0,-2.0),(40.0,-15.0),(35.0,-24.0),(31.0,-30.0),(20.0,-35.0),(18.0,-33.0),(14.0,-22.0),(12.0,-6.0),(9.0,4.0),(2.0,6.0),(-8.0,5.0),(-15.0,11.0)],
    // Madagascar
    &[(44.0,-25.0),(47.0,-25.0),(50.0,-14.0),(48.0,-12.0),(44.0,-20.0)],
    // Asia
    &[(27.0,40.0),(36.0,41.0),(42.0,42.0),(48.0,45.0),(50.0,55.0),(60.0,64.0),(70.0,72.0),(105.0,76.0),(142.0,72.0),(175.0,66.0),(168.0,60.0),(162.0,55.0),(155.0,51.0),(141.0,53.0),(136.0,44.0),(130.0,40.0),(129.0,35.0),(126.0,37.0),(122.0,39.0),(119.0,34.0),(122.0,31.0),(120.0,23.0),(110.0,20.0),(108.0,12.0),(103.0,1.0),(100.0,8.0),(98.0,16.0),(94.0,16.0),(88.0,22.0),(80.0,10.0),(77.0,8.0),(72.0,21.0),(67.0,25.0),(56.0,26.0),(59.0,22.0),(52.0,16.0),(44.0,13.0),(36.0,28.0),(35.0,36.0)],
    // Japan
    &[(130.0,31.0),(135.0,34.0),(140.0,35.0),(141.0,41.0),(145.0,44.0),(141.0,45.0),(139.0,40.0),(136.0,36.0),(131.0,34.0)],
    // Indonesia / Borneo / New Guinea
    &[(96.0,5.0),(105.0,-6.0),(106.0,-7.0),(98.0,0.0)],
    &[(109.0,1.0),(118.0,5.0),(118.0,-3.0),(111.0,-3.0)],
    &[(132.0,-2.0),(141.0,-3.0),(148.0,-9.0),(144.0,-9.0),(136.0,-5.0)],
    // Australia
    &[(114.0,-22.0),(122.0,-17.0),(130.0,-12.0),(136.0,-12.0),(137.0,-15.0),(142.0,-11.0),(146.0,-18.0),(153.0,-27.0),(150.0,-37.0),(141.0,-38.0),(136.0,-35.0),(129.0,-32.0),(122.0,-34.0),(115.0,-34.0)],
    // New Zealand
    &[(167.0,-46.0),(171.0,-44.0),(174.0,-41.0),(178.0,-37.0),(173.0,-35.0),(172.0,-40.0),(168.0,-44.0)],
];

/// Renders a high-clarity vector GeoIP GPS World Map with real continent coastline
/// polygons, auto-zoom viewport (or global world view), lat/lon graticule, glowing
/// curved geodesic route arcs, and multi-ring GPS pins (macOS & Windows!).
fn draw_geo_world_map(
    c: &Canvas,
    pal: &ThemePalette,
    rect: CGRect,
    pins: &[(f64, f64, String)], // (lat, lon, label)
) {
    draw_geo_world_map_opts(c, pal, rect, pins, false);
}

fn draw_geo_world_map_opts(
    c: &Canvas,
    pal: &ThemePalette,
    rect: CGRect,
    pins: &[(f64, f64, String)],
    global_view: bool,
) {
    c.save();
    c.clip_rounded_rect(rect.origin.x, rect.origin.y, rect.size.width, rect.size.height, 8.0);

    // Ocean vertical gradient
    let (ocean_top, ocean_bot) = if pal.is_light {
        (Rgba(0.82, 0.89, 0.98, 0.95), Rgba(0.74, 0.83, 0.96, 0.95))
    } else {
        (Rgba(0.04, 0.07, 0.16, 0.96), Rgba(0.07, 0.11, 0.23, 0.96))
    };
    c.fill_rounded_gradient_v(
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
        8.0,
        ocean_top,
        ocean_bot,
    );

    // Smart auto-zoom bounding box (or full world when global_view)
    let (min_lon, max_lon, min_lat, max_lat) = if global_view || pins.is_empty() {
        (-180.0, 180.0, -58.0, 78.0)
    } else if pins.len() == 1 {
        let (la, lo, _) = pins[0];
        let half_lon = 42.0;
        let half_lat = 21.0;
        (
            (lo - half_lon).max(-180.0),
            (lo + half_lon).min(180.0),
            (la - half_lat).max(-58.0),
            (la + half_lat).min(78.0),
        )
    } else {
        let mut lo0 = f64::INFINITY;
        let mut lo1 = f64::NEG_INFINITY;
        let mut la0 = f64::INFINITY;
        let mut la1 = f64::NEG_INFINITY;
        for &(la, lo, _) in pins {
            lo0 = lo0.min(lo);
            lo1 = lo1.max(lo);
            la0 = la0.min(la);
            la1 = la1.max(la);
        }
        let dlo = ((lo1 - lo0) * 0.28).max(24.0);
        let dla = ((la1 - la0) * 0.32).max(14.0);
        let mut min_lo = (lo0 - dlo).max(-180.0);
        let mut max_lo = (lo1 + dlo).min(180.0);
        let min_la = (la0 - dla).max(-58.0);
        let max_la = (la1 + dla).min(78.0);
        let span_lo = max_lo - min_lo;
        let span_la = max_la - min_la;
        let aspect = (rect.size.width / rect.size.height.max(1.0)).clamp(1.6, 3.2);
        if span_lo < span_la * aspect {
            let pad = (span_la * aspect - span_lo) * 0.5;
            min_lo = (min_lo - pad).max(-180.0);
            max_lo = (max_lo + pad).min(180.0);
        }
        (min_lo, max_lo, min_la, max_la)
    };

    let lon_span = (max_lon - min_lon).max(1.0);
    let lat_span = (max_lat - min_lat).max(1.0);
    let project = |lat: f64, lon: f64| -> (f64, f64) {
        let x = rect.origin.x + ((lon - min_lon) / lon_span) * rect.size.width;
        let y = rect.origin.y + ((lat - min_lat) / lat_span) * rect.size.height;
        (x, y)
    };

    // Subtle lat/lon graticule grid
    let grid_col = if pal.is_light {
        Rgba(0.28, 0.39, 0.59, 0.15)
    } else {
        Rgba(1.0, 1.0, 1.0, 0.065)
    };
    let mut lo = -150.0;
    while lo <= 180.0 {
        if lo >= min_lon && lo <= max_lon {
            let (gx, _) = project(0.0, lo);
            c.line(gx, rect.origin.y, gx, rect.origin.y + rect.size.height, 0.6, grid_col);
        }
        lo += 30.0;
    }
    let mut la = -60.0;
    while la <= 75.0 {
        if la >= min_lat && la <= max_lat {
            let (_, gy) = project(la, 0.0);
            c.line(rect.origin.x, gy, rect.origin.x + rect.size.width, gy, 0.6, grid_col);
        }
        la += 15.0;
    }

    // Crisp vector coastline polygons
    let (land_fill, land_stroke) = if pal.is_light {
        (Rgba(0.60, 0.72, 0.89, 0.75), Rgba(0.35, 0.50, 0.72, 0.72))
    } else {
        (Rgba(0.15, 0.23, 0.40, 0.90), Rgba(0.36, 0.52, 0.82, 0.58))
    };
    let mut poly_buf: Vec<(f64, f64)> = Vec::with_capacity(48);
    for poly in WORLD_COASTLINES {
        poly_buf.clear();
        for &(plon, plat) in *poly {
            poly_buf.push(project(plat, plon));
        }
        c.fill_stroke_polygon(&poly_buf, land_fill, land_stroke, 0.95);
    }

    // Glowing curved geodesic route arcs between consecutive pins
    let pts: Vec<(f64, f64)> = pins.iter().map(|(la, lo, _)| project(*la, *lo)).collect();
    for pair in pts.windows(2) {
        let (x0, y0) = pair[0];
        let (x1, y1) = pair[1];
        let dist = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
        if dist < 2.0 {
            continue;
        }
        let mx = (x0 + x1) * 0.5;
        let lift = (dist * 0.22).min(36.0);
        let my = (y0 + y1) * 0.5 + lift;
        c.stroke_quad_curve(x0, y0, mx, my, x1, y1, 4.4, Rgba(0.22, 0.78, 0.91, 0.28));
        c.stroke_quad_curve(x0, y0, mx, my, x1, y1, 1.8, pal.good.with_alpha(0.95));
    }

    // Multi-ring glowing GPS pins + dark-glass city/IP label pills
    for (idx, ((px, py), (_, _, lbl))) in pts.iter().zip(pins.iter()).enumerate() {
        let is_key = idx == 0 || idx + 1 == pins.len();
        let col = if idx + 1 == pins.len() {
            pal.good
        } else if idx == 0 {
            Rgba(0.22, 0.78, 0.91, 1.0)
        } else {
            pal.accent
        };
        c.fill_circle(*px, *py, if is_key { 9.5 } else { 6.0 }, col.with_alpha(0.22));
        c.fill_circle(*px, *py, if is_key { 5.8 } else { 3.8 }, col.with_alpha(0.45));
        c.fill_circle(*px, *py, if is_key { 3.6 } else { 2.6 }, Rgba(1.0, 1.0, 1.0, 0.96));
        c.fill_circle(*px, *py, if is_key { 2.3 } else { 1.7 }, col);

        if is_key && !lbl.is_empty() {
            let txt = trunc_label(lbl, 18);
            let tw = (c.measure_text(&txt, 7.6, true, true) + 10.0).min(rect.size.width * 0.55);
            let th = 14.0;
            let lx = (*px + 8.0)
                .min(rect.origin.x + rect.size.width - tw - 4.0)
                .max(rect.origin.x + 4.0);
            let ly = (*py - th * 0.5)
                .clamp(rect.origin.y + 4.0, rect.origin.y + rect.size.height - th - 4.0);
            c.fill_rounded_rect(lx, ly, tw, th, 4.0, Rgba(0.05, 0.08, 0.16, 0.86));
            c.stroke_rounded_rect(lx, ly, tw, th, 4.0, 0.75, col.with_alpha(0.68));
            c.draw_mono(&txt, lx + 5.0, ly + 3.6, 7.6, true, Rgba(1.0, 1.0, 1.0, 0.96));
        }
    }

    c.restore();
    c.stroke_rounded_rect(
        rect.origin.x + 0.4,
        rect.origin.y + 0.4,
        rect.size.width - 0.8,
        rect.size.height - 0.8,
        8.0,
        0.9,
        pal.border,
    );
}

fn render_network_tools_panel(
    ui: &PanelUiState,
    pal: &ThemePalette,
    w: f64,
    tab_bar_h: f64,
) -> Option<RenderedPanel> {
    let live_ping = ostat_core::net_analyzer::get_ping_progress();
    let live_ports = ostat_core::net_analyzer::get_port_scan_progress();
    let any_cancellable = (ui.net_tool_kind == 0 && live_ping.running)
        || (ui.net_tool_kind == 2 && live_ports.running);
    let ctrl_h = 136.0;
    let res_h = 434.0;
    let h = 12.0 + tab_bar_h + 6.0 + ctrl_h + 8.0 + res_h + 12.0 + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let mut flyouts = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    draw_network_tab_strip(&c, &mut hits, ui, pal, w, y);
    y -= tab_bar_h + 6.0;

    // 1. Target Host -> Diagnostic Job -> Primary Run Action
    let (target_host, target_mac) = resolve_net_tool_target(ui);
    c.draw_glass_card(10.0, y - ctrl_h, w - 20.0, ctrl_h, 12.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("Network Diagnostics", 22.0, y - 18.0, 10.0, true, pal.text_primary);
    // Clickable target display badge (opens Custom IP / Domain / CIDR / MAC prompt)
    let tgt_badge_rect = CGRect::new(w - 176.0, y - 23.0, 156.0, 17.5);
    draw_pill_button(
        &c, &mut hits, ui, pal,
        tgt_badge_rect,
        &format!("✎ {}", trunc_label(&target_host, 18)),
        ui.custom_tool_host.is_some(),
        UiAction::PromptCustomToolHost,
    );

    // Step 1: Target selector pills: GW | 1.1.1.1 | 8.8.8.8 | Local | Custom…
    let tgts = [(0, "GW"), (1, "1.1.1.1"), (2, "8.8.8.8"), (3, "Local")];
    let pt_w = (w - 40.0 - 16.0) / 5.0;
    for (i, (ti, lbl)) in tgts.iter().enumerate() {
        draw_pill_button(
            &c, &mut hits, ui, pal,
            CGRect::new(20.0 + i as f64 * (pt_w + 4.0), y - 44.0, pt_w, 18.5),
            lbl, ui.custom_tool_host.is_none() && ui.net_tool_target == *ti, UiAction::SelectNetToolTarget(*ti),
        );
    }
    draw_pill_button(
        &c, &mut hits, ui, pal,
        CGRect::new(20.0 + 4.0 * (pt_w + 4.0), y - 44.0, pt_w, 18.5),
        "Custom…", ui.custom_tool_host.is_some(), UiAction::PromptCustomToolHost,
    );

    // Step 2: Diagnostic Job (quiet neutral selectors)
    let tgw = (w - 40.0 - 12.0) / 4.0;
    let r1 = [(0, "Ping"), (1, "DNS"), (2, "Ports"), (3, "Route")];
    for (i, (ki, lbl)) in r1.iter().enumerate() {
        draw_pill_button(
            &c, &mut hits, ui, pal,
            CGRect::new(20.0 + i as f64 * (tgw + 4.0), y - 68.0, tgw, 18.5),
            lbl, ui.net_tool_kind == *ki, UiAction::SelectNetToolKind(*ki),
        );
    }
    let tgw3 = (w - 40.0 - 8.0) / 3.0;
    let r2 = [(4, "Whois"), (5, "MAC"), (6, "IP Calc")];
    for (i, (ki, lbl)) in r2.iter().enumerate() {
        draw_pill_button(
            &c, &mut hits, ui, pal,
            CGRect::new(20.0 + i as f64 * (tgw3 + 4.0), y - 92.0, tgw3, 18.5),
            lbl, ui.net_tool_kind == *ki, UiAction::SelectNetToolKind(*ki),
        );
    }

    // Step 3: Hairline -> Unmistakable Full-Width Primary Run Action
    c.fill_rect(20.0, y - 101.0, w - 40.0, 0.75, pal.border);
    let run_lbl = match ui.net_tool_kind {
        0 => "▶ Run Ping",
        1 => "▶ Run DNS Lookup",
        2 => "▶ Scan Open Ports",
        3 => "▶ Run Traceroute",
        4 => "▶ Run Whois Lookup",
        5 => "▶ Lookup MAC Vendor",
        _ => "▶ Calculate Subnet",
    };
    if any_cancellable {
        let cancel_act = if ui.net_tool_kind == 0 { UiAction::CancelPing } else { UiAction::CancelPortScan };
        draw_danger_pill_button(
            &c, &mut hits, ui, pal,
            CGRect::new(20.0, y - 130.0, w - 40.0, 23.0),
            "■ Stop Diagnostic",
            cancel_act,
        );
    } else {
        draw_primary_action_button(
            &c, &mut hits, ui, pal,
            CGRect::new(20.0, y - 130.0, w - 40.0, 23.0),
            if ui.busy_tool { "Running…" } else { run_lbl },
            UiAction::RunNetTool,
        );
    }
    y -= ctrl_h + 8.0;

    // 2. Results Card
    c.draw_glass_card(10.0, y - res_h, w - 20.0, res_h, 10.0, pal.card_bg, pal.border, pal.specular);
    let mut ry = y - 22.0;
    let draw_kv = |k: &str, v: &str, yy: f64| {
        c.draw_text(k, 22.0, yy, 9.0, false, pal.text_secondary);
        c.draw_text_right(&trunc_label(v, 32), w - 22.0, yy, 8.8, true, true, pal.text_primary);
    };

    match ui.net_tool_kind {
        0 => {
            c.draw_text("PING PRO (ICMP / TCP / UDP)", 22.0, ry, 9.0, true, pal.text_muted);
            if live_ping.running {
                draw_danger_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 76.0, ry - 4.0, 54.0, 16.5), "■ Stop", UiAction::CancelPing);
            }
            ry -= 22.0;
            // Protocol + Count pills
            let pw = (w - 40.0 - 20.0) / 6.0;
            for (i, (pi, lbl)) in [(0, "ICMP"), (1, "TCP"), (2, "UDP")].iter().enumerate() {
                draw_pill_button(
                    &c, &mut hits, ui, pal,
                    CGRect::new(20.0 + i as f64 * (pw + 4.0), ry - 2.0, pw, 17.0),
                    lbl, ui.ping_proto == *pi, UiAction::SelectPingProto(*pi),
                );
            }
            for (i, (ci, lbl)) in [(0, "4x"), (1, "10x"), (2, "20x")].iter().enumerate() {
                draw_pill_button(
                    &c, &mut hits, ui, pal,
                    CGRect::new(20.0 + (3 + i) as f64 * (pw + 4.0), ry - 2.0, pw, 17.0),
                    lbl, ui.ping_count == *ci, UiAction::SelectPingCount(*ci),
                );
            }
            ry -= 24.0;
            if live_ping.running || ui.busy_tool {
                let target_n = match ui.ping_count { 1 => 10u32, 2 => 20u32, _ => 4u32 };
                let frac = if live_ping.running && target_n > 0 {
                    Some((live_ping.sent as f64 / target_n as f64).clamp(0.0, 1.0))
                } else {
                    None
                };
                let right = if live_ping.running {
                    format!("{}/{} pkts · {:.0}%", live_ping.sent, target_n, (live_ping.sent as f64 / target_n.max(1) as f64) * 100.0)
                } else {
                    "Live".into()
                };
                draw_progress_bar(
                    &c,
                    pal,
                    20.0,
                    ry - 16.0,
                    w - 40.0,
                    frac,
                    pal.good,
                    &format!("Pinging {}…", target_host),
                    &right,
                    ui.anim_tick,
                );
                ry -= 28.0;
            }
            let active_ping = if live_ping.running { Some(&live_ping) } else { ui.ping_tool.as_ref() };
            if let Some(p) = active_ping {
                let grade = if p.quality_grade.is_empty() { "—" } else { p.quality_grade.as_str() };
                let gcol = match grade {
                    "Excellent" | "Good" => pal.good,
                    "Fair" => pal.warn,
                    _ => pal.crit,
                };
                draw_kv("Target · IP", &format!("{} ({})", p.host, p.resolved_ip.as_deref().unwrap_or("—")), ry); ry -= 17.5;
                c.draw_text("Quality · Packets", 22.0, ry, 9.0, false, pal.text_secondary);
                c.draw_text_right(
                    &format!("{grade} · {}/{} ({:.0}% loss)", p.received, p.sent, p.loss_pct),
                    w - 22.0, ry, 8.8, true, true, gcol,
                );
                ry -= 17.5;
                if let Some(avg) = p.avg_ms {
                    draw_kv("Min / p50 / Avg / Max", &format!("{:.1}/{:.1}/{:.1}/{:.1}ms",
                        p.min_ms.unwrap_or(avg), p.median_ms.unwrap_or(avg), avg, p.max_ms.unwrap_or(avg)), ry);
                    ry -= 17.5;
                }
                draw_kv("p95 · Jitter · TTL", &format!("{} · ±{} · {}",
                    p.p95_ms.map(|v| format!("{v:.1}ms")).unwrap_or_else(|| "—".into()),
                    p.jitter_ms.map(|v| format!("{v:.1}ms")).unwrap_or_else(|| "—".into()),
                    p.last_ttl.map(|v| v.to_string()).unwrap_or_else(|| "—".into())), ry);
                ry -= 20.0;
                if !p.samples_ms.is_empty() {
                    let chart_h = 64.0;
                    let well = CGRect::new(20.0, ry - chart_h, w - 40.0, chart_h);
                    c.fill_rounded_rect(well.origin.x, well.origin.y, well.size.width, well.size.height, 6.0, pal.well_bg);
                    let mx = p.samples_ms.iter().copied().fold(1.0_f64, f64::max);
                    let show: Vec<f64> = p.samples_ms.iter().rev().take(24).copied().collect::<Vec<_>>().into_iter().rev().collect();
                    let bw = (((well.size.width - 12.0) / show.len().max(1) as f64) - 3.0).max(4.0);
                    for (idx, &ms) in show.iter().enumerate() {
                        let bx = well.origin.x + 6.0 + idx as f64 * (bw + 3.0);
                        let bh = ((ms / mx) * (chart_h - 14.0)).max(5.0);
                        let col = if ms < 40.0 { pal.good } else if ms < 120.0 { pal.accent } else { pal.warn };
                        c.fill_rounded_rect(bx, well.origin.y + 4.0, bw, bh, 2.5, col);
                    }
                    ry -= chart_h + 14.0;
                }
                for pkt in p.packets.iter().rev().take(7) {
                    let rtt = pkt.latency_ms.map(|m| format!("{m:.1} ms")).unwrap_or_else(|| pkt.status.clone());
                    let ttl_s = pkt.ttl.map(|t| format!("TTL {t}")).unwrap_or_default();
                    c.draw_mono(&format!("#{:02}  {}B  {}", pkt.seq, pkt.bytes, ttl_s), 22.0, ry, 8.0, false, pal.text_secondary);
                    c.draw_text_right(&rtt, w - 22.0, ry, 8.0, true, true, if pkt.latency_ms.is_some() { pal.good } else { pal.crit });
                    ry -= 15.5;
                }
            } else {
                c.draw_text("Select ICMP / TCP / UDP & count, then click ▶ Run.", 22.0, ry, 9.2, false, pal.text_secondary);
            }
        }
        1 => {
            c.draw_text("DNS LOOKUP (WIRE UDP)", 22.0, ry, 9.2, true, pal.text_muted);
            ry -= 22.0;
            if ui.busy_tool {
                draw_progress_bar(&c, pal, 20.0, ry - 16.0, w - 40.0, None, pal.accent, ui.busy_tool_label.as_deref().unwrap_or("Querying DNS records…"), "Live", ui.anim_tick);
                ry -= 30.0;
            }
            if let Some(ref d) = ui.dns_tool {
                draw_kv("Query · Server", &format!("{} @ {}", d.host, d.server), ry); ry -= 18.0;
                draw_kv("Latency", &format!("{} ms · {} records", d.query_ms, d.records.len()), ry); ry -= 22.0;
                for rec in d.records.iter().take(14) {
                    c.draw_mono(&format!("{:<5}", rec.rtype), 22.0, ry, 8.6, true, pal.accent);
                    c.draw_mono(&trunc_label(&rec.value, 31), 64.0, ry, 8.4, false, pal.text_primary);
                    c.draw_text_right(&format!("{}s", rec.ttl), w - 22.0, ry, 8.0, true, false, pal.text_muted);
                    ry -= 19.0;
                }
            } else if !ui.busy_tool {
                c.draw_text("Click ▶ Run to query A/AAAA/MX/NS/TXT/CAA records.", 22.0, ry, 9.4, false, pal.text_secondary);
            }
        }
        2 => {
            c.draw_text("TCP PORT SCANNER (UP TO 65,535)", 22.0, ry, 9.0, true, pal.text_muted);
            if live_ports.running {
                draw_danger_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 76.0, ry - 4.0, 54.0, 16.5), "■ Stop", UiAction::CancelPortScan);
            }
            ry -= 22.0;
            let mw = (w - 40.0 - 8.0) / 3.0;
            for (i, (mi, lbl)) in [(0, "Common (44)"), (1, "Top 1K"), (2, "All 65K")].iter().enumerate() {
                draw_pill_button(
                    &c, &mut hits, ui, pal,
                    CGRect::new(20.0 + i as f64 * (mw + 4.0), ry - 2.0, mw, 17.0),
                    lbl, ui.port_scan_mode == *mi, UiAction::SelectPortScanMode(*mi),
                );
            }
            ry -= 24.0;
            if live_ports.running || ui.busy_tool {
                let frac = if live_ports.total > 0 {
                    Some((live_ports.done as f64 / live_ports.total as f64).clamp(0.0, 1.0))
                } else {
                    None
                };
                let pct = if live_ports.total > 0 {
                    (live_ports.done as f64 / live_ports.total as f64) * 100.0
                } else {
                    0.0
                };
                let left = if live_ports.current_port > 0 {
                    format!("Scanning :{} · {} open", live_ports.current_port, live_ports.open_count)
                } else {
                    format!("Scanning {}…", target_host)
                };
                let right = format!("{pct:.0}% ({}/{})", live_ports.done, live_ports.total.max(1));
                draw_progress_bar(&c, pal, 20.0, ry - 16.0, w - 40.0, frac, pal.accent, &left, &right, ui.anim_tick);
                ry -= 30.0;
            }
            if live_ports.running {
                draw_kv("Live Target", &format!("{} ({} open so far)", live_ports.host, live_ports.open_count), ry);
                ry -= 20.0;
                if live_ports.open_ports.is_empty() {
                    c.draw_text("Listening for open TCP ports…", 22.0, ry, 9.0, false, pal.text_secondary);
                } else {
                    for sp in live_ports.open_ports.iter().take(12) {
                        c.draw_mono(&format!(":{}", sp.port), 22.0, ry, 9.0, true, pal.good);
                        c.draw_text(&sp.service, 82.0, ry, 9.0, false, pal.text_primary);
                        c.draw_text_right(&format!("{:.1} ms", sp.latency_ms), w - 22.0, ry, 8.4, true, false, pal.text_secondary);
                        ry -= 19.0;
                    }
                }
            } else if let Some(ref ps) = ui.port_tool {
                draw_kv("Target", &format!("{} ({} ports · {} ms)", ps.host, ps.scanned_count, ps.scan_ms), ry); ry -= 20.0;
                if ps.open_ports.is_empty() {
                    c.draw_text("No open TCP ports detected in range.", 22.0, ry, 9.2, false, pal.text_secondary);
                } else {
                    for sp in ps.open_ports.iter().take(14) {
                        c.draw_mono(&format!(":{}", sp.port), 22.0, ry, 9.0, true, pal.good);
                        c.draw_text(&sp.service, 82.0, ry, 9.0, false, pal.text_primary);
                        c.draw_text_right(&format!("{:.1} ms", sp.latency_ms), w - 22.0, ry, 8.4, true, false, pal.text_secondary);
                        ry -= 19.0;
                    }
                }
            } else if !ui.busy_tool {
                c.draw_text("Pick Common, Top 1K, or All 65K, then click ▶ Run.", 22.0, ry, 9.2, false, pal.text_secondary);
            }
        }
        3 => {
            c.draw_text("TRACEROUTE + GEOIP GPS MAP", 22.0, ry, 9.0, true, pal.text_muted);
            ry -= 22.0;
            if ui.busy_tool {
                draw_progress_bar(&c, pal, 20.0, ry - 16.0, w - 40.0, None, pal.accent, ui.busy_tool_label.as_deref().unwrap_or("Tracing route & resolving GeoIP…"), "Live", ui.anim_tick);
                ry -= 30.0;
            }
            if let Some(ref tr) = ui.route_tool {
                draw_kv("Target", &format!("{} ({} hops · {} ms)", tr.host, tr.hops.len(), tr.elapsed_ms), ry); ry -= 18.0;
                let geo_pins: Vec<(f64, f64, String)> = tr.hops.iter().filter_map(|h| {
                    let (lat, lon) = (h.lat?, h.lon?);
                    let lbl = h.city.clone().or_else(|| h.country_code.clone()).unwrap_or_else(|| format!("#{}", h.hop));
                    Some((lat, lon, lbl))
                }).collect();
                if !geo_pins.is_empty() {
                    let map_h = 104.0;
                    let mrect = CGRect::new(20.0, ry - map_h, w - 40.0, map_h);
                    draw_geo_world_map(&c, pal, mrect, &geo_pins);
                    register_chart_card(&c, &mut hits, &mut flyouts, ui, pal, mrect, DetailChartKind::GeoMap);
                    ry -= map_h + 14.0;
                }
                for hop in tr.hops.iter().take(10) {
                    c.draw_mono(&format!("#{:02}", hop.hop), 22.0, ry, 8.4, true, pal.accent);
                    let title = hop.hostname.as_deref().unwrap_or(&hop.ip);
                    c.draw_mono(&trunc_label(title, 26), 50.0, ry, 8.2, false, pal.text_primary);
                    let ms = hop.latency_ms.map(|v| format!("{v:.1}ms")).unwrap_or_else(|| "*".into());
                    c.draw_text_right(&ms, w - 22.0, ry, 8.0, true, false, pal.text_secondary);
                    if let Some(ref city) = hop.city {
                        let loc = format!("{}, {}", city, hop.country_code.as_deref().unwrap_or(""));
                        c.draw_text(&trunc_label(&loc, 36), 50.0, ry - 10.0, 7.2, false, pal.text_muted);
                        ry -= 22.0;
                    } else {
                        ry -= 17.0;
                    }
                }
            } else if !ui.busy_tool {
                c.draw_text("Click ▶ Run to trace hops with reverse DNS & GeoIP GPS.", 22.0, ry, 9.2, false, pal.text_secondary);
            }
        }
        4 => {
            c.draw_text("WHOIS REGISTRY LOOKUP", 22.0, ry, 9.2, true, pal.text_muted);
            ry -= 22.0;
            if ui.busy_tool {
                draw_progress_bar(&c, pal, 20.0, ry - 16.0, w - 40.0, None, pal.accent, ui.busy_tool_label.as_deref().unwrap_or("Querying WHOIS registry…"), "Live", ui.anim_tick);
                ry -= 30.0;
            }
            if let Some(ref wh) = ui.whois_tool {
                draw_kv("Server", &format!("{} ({} ms)", wh.server, wh.elapsed_ms), ry); ry -= 20.0;
                for line in wh.lines.iter().take(15) {
                    c.draw_mono(&trunc_label(line, 48), 22.0, ry, 8.0, false, pal.text_primary);
                    ry -= 17.5;
                }
            } else if !ui.busy_tool {
                c.draw_text("Click ▶ Run to query authoritative WHOIS (port 43).", 22.0, ry, 9.4, false, pal.text_secondary);
            }
        }
        5 => {
            c.draw_text("IEEE MAC / OUI ANALYZER", 22.0, ry, 9.2, true, pal.text_muted);
            ry -= 24.0;
            let owned;
            let m = if let Some(ref x) = ui.mac_tool { x } else { owned = ostat_core::net_analyzer::lookup_mac(&target_mac); &owned };
            for (k, v) in [
                ("MAC Address", m.normalized_mac.as_str()),
                ("OUI Prefix", m.oui.as_str()),
                ("Vendor", m.vendor.as_str()),
                ("Registry", m.registry.as_str()),
                ("Type", m.mac_type.as_str()),
                ("Administration", m.administration.as_str()),
                ("SLAP Quadrant", m.slap_quadrant.as_str()),
                ("Known Use", m.known_use.as_str()),
                ("Multicast Group", m.multicast_group.as_str()),
                ("IPv6 Link-Local", m.ipv6_link_local.as_str()),
                ("Base Vendor", m.base_vendor.as_str()),
            ] {
                draw_kv(k, v, ry);
                ry -= 22.0;
            }
        }
        _ => {
            c.draw_text("IPv4 / IPv6 SUBNET CALCULATOR", 22.0, ry, 9.2, true, pal.text_muted);
            ry -= 24.0;
            let owned;
            let ic = if let Some(ref x) = ui.ipcalc_tool {
                x
            } else {
                owned = ostat_core::net_analyzer::calculate_ip(&format!("{target_host}/24"), Some(25), None, None);
                &owned
            };
            if ic.valid {
                for (k, v) in [
                    ("Network CIDR", ic.network_cidr.as_str()),
                    ("Subnet Mask", ic.subnet_mask.as_str()),
                    ("Wildcard Mask", ic.wildcard_mask.as_str()),
                    ("Broadcast", ic.broadcast.as_str()),
                    ("Host Range", &format!("{} – {}", ic.first_host, ic.last_host)),
                    ("Usable / Total", &format!("{} / {}", ic.usable_hosts, ic.total_addresses)),
                    ("Type · Class", &format!("{} (Class {})", ic.address_type, ic.ip_class)),
                    ("Registry Block", ic.registry_block.as_str()),
                    ("Hex · Decimal", &format!("{} · {}", ic.hexadecimal, ic.decimal)),
                    ("Reverse DNS", ic.reverse_dns.as_str()),
                    ("IPv4-Mapped", ic.ipv4_mapped.as_str()),
                    ("6to4 · NAT64", &format!("{} · {}", ic.six_to_four, ic.nat64)),
                ] {
                    draw_kv(k, v, ry);
                    ry -= 21.0;
                }
                if let Some(sub) = ic.subnets.first() {
                    draw_kv(&format!("Subnets (/{})", ic.subnet_split_prefix), &format!("{}x · {}", ic.subnet_count, sub.cidr), ry);
                }
            }
        }
    }

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts,
        width: w,
        height: h,
    })
}

fn render_network_info_panel(
    ui: &PanelUiState,
    pal: &ThemePalette,
    w: f64,
    tab_bar_h: f64,
) -> Option<RenderedPanel> {
    let info_owned;
    let info = if let Some(ref ni) = ui.net_info {
        ni
    } else {
        info_owned = ostat_core::net_analyzer::collect_network_info();
        &info_owned
    };

    let is_lan = ui.speed_test_mode == 1;
    let iprog = ostat_core::iperf3::get_iperf3_progress();
    let sprog = ostat_core::net_analyzer::get_speed_test_progress();
    let iperf_running = ui.busy_iperf3 || iprog.running;
    let internet_running = ui.busy_speed || sprog.running;
    let speed_running = if is_lan { iperf_running } else { internet_running };

    let conn_h = if ui.busy_ext_ip { 164.0 } else { 138.0 };
    let geo_h = if ui.public_ip_geo.is_some() { 172.0 } else { 0.0 };
    let wifi_v6_extra = if !info.wifi.ipv6_addresses.is_empty() { 18.0 } else { 0.0 };
    let wifi_h = 148.0 + wifi_v6_extra;
    let speed_h = (if is_lan { 268.0 } else { 236.0 }) + if speed_running { 28.0 } else { 0.0 };
    let h = 12.0 + tab_bar_h + 6.0 + conn_h + 8.0 + if geo_h > 0.0 { geo_h + 8.0 } else { 0.0 } + wifi_h + 8.0 + speed_h + 12.0 + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let mut flyouts = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    draw_network_tab_strip(&c, &mut hits, ui, pal, w, y);
    y -= tab_bar_h + 6.0;

    // 1. Connection Information Card
    c.draw_glass_card(10.0, y - conn_h, w - 20.0, conn_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("CONNECTION", 22.0, y - 18.0, 9.5, true, pal.text_muted);
    let report = ostat_core::net_analyzer::format_network_info_report(info);
    draw_pill_button(
        &c,
        &mut hits,
        ui,
        pal,
        CGRect::new(w - 138.0, y - 22.0, 56.0, 17.0),
        "Copy",
        false,
        UiAction::CopyText(report),
    );
    draw_pill_button(
        &c,
        &mut hits,
        ui,
        pal,
        CGRect::new(w - 78.0, y - 22.0, 58.0, 17.0),
        if ui.busy_ext_ip { "Loading…" } else { "Ext IP" },
        ui.busy_ext_ip,
        UiAction::FetchExternalIps,
    );

    let dns4 = if info.connection.dns_servers_v4.is_empty() {
        "N/A".to_string()
    } else {
        info.connection.dns_servers_v4.join(", ")
    };
    let dns6 = if info.connection.dns_servers_v6.is_empty() {
        "N/A".to_string()
    } else {
        info.connection.dns_servers_v6.join(", ")
    };
    let conn_rows = [
        ("Default Gateway", info.connection.default_gateway_v4.as_deref().unwrap_or("N/A")),
        ("DNS Server IP", dns4.as_str()),
        ("External IPv4", info.connection.external_ipv4.as_deref().unwrap_or("Click Ext IP")),
        ("Gateway IPv6", info.connection.default_gateway_v6.as_deref().unwrap_or("N/A")),
        ("DNS Server IPv6", dns6.as_str()),
        ("HTTP Proxy", info.connection.http_proxy.as_deref().unwrap_or("N/A")),
    ];
    for (i, (k, v)) in conn_rows.iter().enumerate() {
        let ry = y - 38.0 - i as f64 * 16.5;
        c.draw_text(k, 22.0, ry, 9.2, false, pal.text_secondary);
        if i == 2 {
            if let Some(ref ext4) = info.connection.external_ipv4 {
                draw_pill_button(
                    &c, &mut hits, ui, pal,
                    CGRect::new(w - 144.0, ry - 4.0, 122.0, 15.5),
                    &format!("📍 {}", trunc_label(ext4, 16)),
                    true,
                    UiAction::LookupPublicIpGeo(ext4.clone()),
                );
                continue;
            }
        }
        c.draw_text_right(&trunc_label(v, 28), w - 22.0, ry, 9.0, true, true, pal.text_primary);
    }
    if ui.busy_ext_ip {
        draw_progress_bar(&c, pal, 22.0, y - conn_h + 10.0, w - 44.0, None, pal.accent, "Resolving Public IP & GeoIP…", "Live", ui.anim_tick);
    }
    y -= conn_h + 8.0;

    // 1b. Clickable Public IP GeoIP & GPS Card
    if let Some(ref geo) = ui.public_ip_geo {
        let geo_card_rect = CGRect::new(10.0, y - geo_h, w - 20.0, geo_h);
        c.draw_glass_card(10.0, y - geo_h, w - 20.0, geo_h, 10.0, pal.card_bg, pal.border, pal.specular);
        register_chart_card(&c, &mut hits, &mut flyouts, ui, pal, geo_card_rect, DetailChartKind::GeoMap);
        c.draw_text("PUBLIC IP · GPS & rDNS", 22.0, y - 17.0, 9.2, true, pal.text_muted);
        c.draw_text_right(&geo.ip, w - 22.0, y - 17.0, 8.8, true, true, pal.accent);
        let mut gy = y - 30.0;
        if let (Some(lat), Some(lon)) = (geo.lat, geo.lon) {
            let lbl = geo.city.clone().unwrap_or_else(|| geo.ip.clone());
            draw_geo_world_map(&c, pal, CGRect::new(20.0, gy - 92.0, w - 40.0, 92.0), &[(lat, lon, lbl)]);
            gy -= 104.0;
            c.draw_mono(&format!("{:.4}°, {:.4}°", lat, lon), 22.0, gy, 8.0, false, pal.text_secondary);
            c.draw_text_right(
                &trunc_label(&format!("{}, {}", geo.city.as_deref().unwrap_or(""), geo.country_code.as_deref().unwrap_or("")), 28),
                w - 22.0, gy, 8.2, true, true, pal.text_primary,
            );
            gy -= 16.0;
        }
        c.draw_mono(&trunc_label(geo.hostname.as_deref().unwrap_or("—"), 28), 22.0, gy, 8.0, false, pal.text_primary);
        c.draw_text_right(&trunc_label(geo.isp.as_deref().unwrap_or("—"), 24), w - 22.0, gy, 8.0, true, false, pal.text_secondary);
        y -= geo_h + 8.0;
    }

    // 2. Wi-Fi / Primary Interface Card
    c.draw_glass_card(10.0, y - wifi_h, w - 20.0, wifi_h, 10.0, pal.card_bg, pal.border, pal.specular);
    let wtitle = if info.wifi.interface.is_empty() {
        "WI-FI INFORMATION".to_string()
    } else {
        format!("WI-FI INFORMATION · {}", info.wifi.interface)
    };
    c.draw_text(&wtitle, 22.0, y - 18.0, 9.5, true, pal.text_muted);
    c.draw_text_right(
        if info.wifi.connected { "Connected" } else { "Offline" },
        w - 22.0,
        y - 18.0,
        9.0,
        false,
        true,
        if info.wifi.connected { pal.good } else { pal.text_muted },
    );
    let rx_s = format_bytes(info.wifi.rx_since_boot_bytes);
    let tx_s = format_bytes(info.wifi.tx_since_boot_bytes);
    let mut wrows: Vec<(&str, String)> = vec![
        ("SSID", info.wifi.ssid.clone().unwrap_or_else(|| "N/A".into())),
        ("BSSID", info.wifi.bssid.clone().unwrap_or_else(|| "N/A".into())),
        ("Vendor (OUI)", info.wifi.vendor.clone().unwrap_or_else(|| "N/A".into())),
        ("IPv4 / Mask", format!(
            "{} / {}",
            info.wifi.ipv4.as_deref().unwrap_or("N/A"),
            info.wifi.subnet_mask.as_deref().unwrap_or("—")
        )),
        ("Received Since Boot", rx_s),
        ("Sent Since Boot", tx_s),
    ];
    if let Some(v6) = info.wifi.ipv6_addresses.first() {
        wrows.push(("IPv6", v6.clone()));
    }
    for (i, (k, v)) in wrows.iter().enumerate() {
        let ry = y - 38.0 - i as f64 * 17.5;
        c.draw_text(k, 22.0, ry, 9.2, false, pal.text_secondary);
        c.draw_text_right(&trunc_label(v, 30), w - 22.0, ry, 8.8, true, true, pal.text_primary);
    }
    y -= wifi_h + 8.0;

    // 3. Unified Visual Speed Test Studio (Internet | LAN iPerf3) with Live Speedometers & Smooth Area Chart
    c.draw_glass_card(10.0, y - speed_h, w - 20.0, speed_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text(
        if is_lan { "SPEED TEST STUDIO · LAN IPERF3" } else { "SPEED TEST STUDIO · INTERNET" },
        22.0,
        y - 17.0,
        9.0,
        true,
        pal.accent,
    );
    draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 156.0, y - 23.0, 62.0, 17.5), "Internet", !is_lan, UiAction::SelectSpeedTestMode(0));
    draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 90.0, y - 23.0, 70.0, 17.5), "LAN iPerf3", is_lan, UiAction::SelectSpeedTestMode(1));

    let mut sy = y - 47.0;
    if is_lan {
        // Row 1: Quick-pick LAN peer target chips (Self-Test, Gateway, Discovered LAN Host)
        let selected_host = ui.iperf3_host.clone().unwrap_or_else(|| {
            if ui.iperf3_server_on {
                "127.0.0.1".to_string()
            } else {
                info.connection.default_gateway_v4.clone().unwrap_or_else(|| "127.0.0.1".into())
            }
        });
        let mut peer_chips: Vec<(String, String)> = vec![("Self-Test".into(), "127.0.0.1".into())];
        if let Some(ref gw) = info.connection.default_gateway_v4 {
            peer_chips.push((format!("GW {gw}"), gw.clone()));
        }
        if let Some(ref lan) = ui.lan_scan {
            if let Some(h) = lan.hosts.iter().find(|h| !h.is_self && !h.is_gateway) {
                let lbl = h.hostname.as_deref().unwrap_or(&h.ip);
                peer_chips.push((trunc_label(lbl, 11), h.ip.clone()));
            }
        }
        let chip_n = peer_chips.len().min(3);
        let is_custom_peer = !peer_chips.iter().take(chip_n).any(|(_, ip)| *ip == selected_host);
        let total_cols = chip_n + 1;
        let cw = (w - 40.0 - ((total_cols.saturating_sub(1)) as f64) * 4.0) / total_cols as f64;
        for (idx, (lbl, ip)) in peer_chips.iter().take(chip_n).enumerate() {
            draw_pill_button(
                &c, &mut hits, ui, pal,
                CGRect::new(20.0 + idx as f64 * (cw + 4.0), sy, cw, 17.5),
                lbl, selected_host == *ip, UiAction::SelectIperf3Host(Some(ip.clone())),
            );
        }
        let custom_peer_lbl = if is_custom_peer {
            trunc_label(&selected_host, 11)
        } else {
            "Custom…".to_string()
        };
        draw_pill_button(
            &c, &mut hits, ui, pal,
            CGRect::new(20.0 + chip_n as f64 * (cw + 4.0), sy, cw, 17.5),
            &custom_peer_lbl,
            is_custom_peer,
            UiAction::PromptCustomIperf3Host,
        );
        sy -= 23.0;

        // Row 2: Explicit Both | -R Rev | ↑ Send | Streams | Peer Server :5201 | Run/Stop
        draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(20.0, sy, 52.0, 18.0), "Both ↓↑", ui.iperf3_mode == 0, UiAction::SelectIperf3Mode(0));
        draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(75.0, sy, 52.0, 18.0), "-R Rev", ui.iperf3_mode == 1, UiAction::SelectIperf3Mode(1));
        draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(130.0, sy, 48.0, 18.0), "↑ Send", ui.iperf3_mode == 2, UiAction::SelectIperf3Mode(2));
        let next_streams = match ui.iperf3_streams { 1 => 2, 2 => 4, _ => 1 };
        draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(181.0, sy, 32.0, 18.0), &format!("{}P", ui.iperf3_streams.max(1)), false, UiAction::SelectIperf3Streams(next_streams));
        draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(216.0, sy, 54.0, 18.0), if ui.iperf3_server_on { "● Srv" } else { "Host" }, ui.iperf3_server_on, UiAction::ToggleIperf3Server);
        if iperf_running {
            draw_danger_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 94.0, sy, 74.0, 19.0), "■ Stop", UiAction::CancelIperf3);
        } else {
            draw_primary_action_button(&c, &mut hits, ui, pal, CGRect::new(w - 94.0, sy, 74.0, 19.0), "▶ Run", UiAction::RunIperf3);
        }
        sy -= 10.0;
    } else {
        let lat_txt = if internet_running {
            sprog.latency_ms.map(|l| format!("Cloudflare 4x TCP · {l:.1} ms")).unwrap_or_else(|| "Cloudflare 4x TCP · 8s/phase".into())
        } else {
            ui.speed_test.as_ref().and_then(|s| s.latency_ms).map(|l| format!("Cloudflare 4x TCP · {l:.1} ms RTT")).unwrap_or_else(|| "Cloudflare 4x TCP · 8s/phase".into())
        };
        c.draw_mono(&lat_txt, 22.0, sy + 4.0, 8.3, false, pal.text_secondary);
        if internet_running {
            draw_danger_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 106.0, sy, 86.0, 19.5), "■ Stop", UiAction::CancelSpeedTest);
        } else {
            draw_primary_action_button(&c, &mut hits, ui, pal, CGRect::new(w - 106.0, sy, 86.0, 19.5), "▶ Run Test", UiAction::RunSpeedTest);
        }
        sy -= 10.0;
    }

    // Live or completed telemetry for active mode
    let (dl_mbps, ul_mbps, dl_samples, ul_samples, grade_str, latency_ms, bytes_tx, err_msg): (
        f64, f64, Vec<f64>, Vec<f64>, String, Option<f64>, u64, Option<String>
    ) = if is_lan {
        if iperf_running {
            let d = iprog.download_mbps.unwrap_or_else(|| if iprog.phase == "download" { iprog.current_mbps } else { 0.0 });
            let u = iprog.upload_mbps.unwrap_or_else(|| if iprog.phase == "upload" { iprog.current_mbps } else { 0.0 });
            (d, u, iprog.download_samples_mbps.clone(), iprog.upload_samples_mbps.clone(), "LIVE".into(), iprog.latency_ms, iprog.bytes_transferred, None)
        } else if let Some(ref ipr) = ui.iperf3_result {
            (
                ipr.download_mbps.unwrap_or(0.0),
                ipr.upload_mbps.unwrap_or(0.0),
                ipr.download_samples_mbps.clone(),
                ipr.upload_samples_mbps.clone(),
                ipr.grade.clone(),
                ipr.latency_ms,
                ipr.bytes_transferred,
                ipr.error.clone(),
            )
        } else {
            (0.0, 0.0, Vec::new(), Vec::new(), "—".into(), None, 0, None)
        }
    } else if internet_running {
        (
            sprog.current_down_mbps,
            sprog.current_up_mbps,
            sprog.download_samples_mbps.clone(),
            sprog.upload_samples_mbps.clone(),
            "LIVE".into(),
            sprog.latency_ms,
            sprog.bytes_transferred,
            None,
        )
    } else if let Some(ref st) = ui.speed_test {
        let d = st.download_mbps.unwrap_or(0.0);
        let gr = if d >= 500.0 { "S+" } else if d >= 200.0 { "A+" } else if d >= 80.0 { "A" } else if d >= 25.0 { "B" } else if d > 0.0 { "C" } else { "—" };
        (d, st.upload_mbps.unwrap_or(0.0), st.download_samples_mbps.clone(), st.upload_samples_mbps.clone(), gr.into(), st.latency_ms, 0, st.error.clone())
    } else {
        (0.0, 0.0, Vec::new(), Vec::new(), "—".into(), None, 0, None)
    };

    // Dual Speedometer Ring Gauges (perfectly centered readouts + Grade badge)
    let scale = (if is_lan { 1000.0_f64 } else { 500.0_f64 }).max(dl_mbps.max(ul_mbps) * 1.15);
    let cy = sy - 38.0;
    let cx_l = w * 0.25;
    let cx_r = w * 0.75;
    c.draw_ring_gauge(cx_l, cy, 35.0, 6.5, (dl_mbps / scale).clamp(0.03, 1.0), pal.well_bg, pal.good);
    c.draw_ring_gauge(cx_r, cy, 35.0, 6.5, (ul_mbps / scale).clamp(0.03, 1.0), pal.well_bg, pal.cpu_sys);

    let fmt_speed = |mbps: f64| -> (String, &'static str) {
        if mbps >= 1000.0 {
            (format!("{:.1}", mbps / 1000.0), "Gbps")
        } else {
            (format!("{mbps:.0}"), "Mbps")
        }
    };
    let (dl_num, dl_unit) = fmt_speed(dl_mbps);
    let (ul_num, ul_unit) = fmt_speed(ul_mbps);

    c.draw_text_center("↓ DOWN", cx_l, cy + 12.0, 7.6, false, true, pal.good);
    c.draw_text_center(&dl_num, cx_l, cy - 4.0, 14.0, true, true, pal.text_primary);
    c.draw_text_center(dl_unit, cx_l, cy - 17.5, 7.4, false, false, pal.text_muted);

    c.draw_text_center("↑ UP", cx_r, cy + 12.0, 7.6, false, true, pal.cpu_sys);
    c.draw_text_center(&ul_num, cx_r, cy - 4.0, 14.0, true, true, pal.text_primary);
    c.draw_text_center(ul_unit, cx_r, cy - 17.5, 7.4, false, false, pal.text_muted);

    let gcol = match grade_str.as_str() {
        "S+" | "A+" | "A" => pal.good,
        "LIVE" => pal.accent,
        "B" => pal.accent,
        "—" => pal.text_muted,
        _ => pal.warn,
    };
    c.fill_rounded_rect(w * 0.5 - 24.0, cy - 10.5, 48.0, 21.0, 10.5, gcol.with_alpha(0.18));
    c.stroke_rounded_rect(w * 0.5 - 24.0, cy - 10.5, 48.0, 21.0, 10.5, 0.8, gcol.with_alpha(0.6));
    c.draw_text_center(&grade_str, w * 0.5, cy - 4.0, 9.5, true, true, gcol);

    // Optional Live Progress Bar directly under the gauges
    if speed_running {
        let prog_top = cy - 44.0;
        if is_lan {
            let phase_lbl = match iprog.phase.as_str() {
                "connecting" => format!("Connecting to {}:5201…", iprog.host),
                "download" => format!("Downloading from {}…", iprog.host),
                "upload" => format!("Uploading to {}…", iprog.host),
                _ => "Starting iPerf3 streams…".into(),
            };
            let pcol = if iprog.phase == "upload" { pal.cpu_sys } else { pal.good };
            let frac = if iprog.pct > 0.0 { Some((iprog.pct / 100.0).clamp(0.0, 1.0)) } else { None };
            let right = if iprog.current_mbps > 0.5 {
                format!("{:.0}% · {:.0} Mbps", iprog.pct, iprog.current_mbps)
            } else {
                format!("{:.0}%", iprog.pct)
            };
            draw_progress_bar(&c, pal, 20.0, prog_top - 18.0, w - 40.0, frac, pcol, &phase_lbl, &right, ui.anim_tick);
        } else {
            let phase_lbl = match sprog.phase.as_str() {
                "ping" => "Measuring latency to Cloudflare…",
                "download" => "Downloading (4x TCP · 8s)…",
                "upload" => "Uploading (4x TCP · 8s)…",
                _ => "Running Cloudflare speed test…",
            };
            let pcol = if sprog.phase == "upload" { pal.cpu_sys } else { pal.good };
            let frac = if sprog.pct > 0.0 { Some((sprog.pct / 100.0).clamp(0.0, 1.0)) } else { None };
            let cur = if sprog.phase == "upload" { sprog.current_up_mbps } else { sprog.current_down_mbps };
            let right = if cur > 0.5 {
                format!("{:.0}% · {:.0} Mbps", sprog.pct, cur)
            } else {
                format!("{:.0}%", sprog.pct)
            };
            draw_progress_bar(&c, pal, 20.0, prog_top - 18.0, w - 40.0, frac, pcol, phase_lbl, &right, ui.anim_tick);
        }
    }

    // Smooth Dual-Series Gradient Area Chart (Download emerald + Upload coral-pink)
    let gx = 20.0;
    let gw = w - 40.0;
    let gh = 56.0;
    let gy = y - speed_h + 34.0;
    let chart_rect = CGRect::new(gx, gy, gw, gh);
    c.fill_rounded_rect(gx, gy, gw, gh, 7.0, pal.well_bg);
    c.stroke_rounded_rect(gx, gy, gw, gh, 7.0, 0.5, pal.border.with_alpha(0.5));
    let has_dl = !dl_samples.is_empty();
    let has_ul = !ul_samples.is_empty();
    if has_dl || has_ul {
        let pmax = dl_samples
            .iter()
            .chain(ul_samples.iter())
            .copied()
            .fold(10.0_f64, f64::max)
            * 1.15;
        if has_dl {
            c.draw_smooth_area_chart(chart_rect, &dl_samples, pmax, pal.good, 0.34);
        }
        if has_ul {
            c.draw_smooth_area_chart(chart_rect, &ul_samples, pmax, pal.cpu_sys, 0.28);
        }
        let peak_lbl = if pmax >= 1000.0 {
            format!("Peak {:.1} Gbps", pmax / 1000.0)
        } else {
            format!("Peak {pmax:.0} Mbps")
        };
        let badge_w = (peak_lbl.len() as f64 * 5.0 + 12.0).max(66.0);
        c.fill_rounded_rect(gx + gw - badge_w - 4.0, gy + 4.0, badge_w, 13.5, 4.0, pal.window_tint.with_alpha(0.78));
        c.draw_text_center(&peak_lbl, gx + gw - badge_w * 0.5 - 4.0, gy + 7.2, 7.4, true, true, pal.text_primary);
    } else if let Some(ref err) = err_msg {
        c.draw_text_center(&trunc_label(err, 48), gx + gw * 0.5, gy + 24.0, 8.2, false, false, pal.crit);
    } else {
        c.draw_text_center(
            if is_lan { "Pick Self-Test or a LAN peer above, then click ⚡ Run iPerf3" } else { "Click ▶ Run Test to stream live Download & Upload throughput" },
            gx + gw * 0.5, gy + 24.0, 8.2, false, false, pal.text_muted,
        );
    }

    // Bottom Metric Strip (Latency · Transferred · Streams/Mode)
    let foot_y = y - speed_h + 12.0;
    let lat_s = latency_ms.map(|l| format!("RTT {l:.1}ms")).unwrap_or_else(|| "RTT —".into());
    let xfer_s = if bytes_tx > 0 { format!("Xfer {}", format_bytes(bytes_tx)) } else if is_lan { format!("{}P TCP", ui.iperf3_streams.max(1)) } else { "Cloudflare".into() };
    c.fill_circle(26.0, foot_y + 4.0, 2.6, pal.good);
    c.draw_text("Down", 32.0, foot_y + 1.0, 7.8, false, pal.text_secondary);
    c.fill_circle(64.0, foot_y + 4.0, 2.6, pal.cpu_sys);
    c.draw_text("Up", 70.0, foot_y + 1.0, 7.8, false, pal.text_secondary);
    c.draw_text_right(&format!("{lat_s}  ·  {xfer_s}"), w - 22.0, foot_y + 1.0, 8.0, true, true, pal.text_secondary);

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts,
        width: w,
        height: h,
    })
}

fn render_network_lan_panel(
    ui: &PanelUiState,
    pal: &ThemePalette,
    w: f64,
    tab_bar_h: f64,
) -> Option<RenderedPanel> {
    let lprog = ostat_core::net_analyzer::get_lan_scan_progress();
    let scanning = ui.busy_lan || lprog.running;
    let range_bar_h = if ui.lan_mode == 0 { 24.0 } else { 0.0 };
    let hdr_h = (if scanning { 88.0 } else { 58.0 }) + range_bar_h;
    let list_h = 428.0;
    let h = 12.0 + tab_bar_h + 6.0 + hdr_h + 8.0 + list_h + 12.0 + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let flyouts = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    draw_network_tab_strip(&c, &mut hits, ui, pal, w, y);
    y -= tab_bar_h + 6.0;

    // 1. Mode Switcher + On-Demand Scan / Stop Button + Live Progress Bar
    c.draw_glass_card(10.0, y - hdr_h, w - 20.0, hdr_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("LAN DISCOVERY · ON-DEMAND", 22.0, y - 17.0, 9.2, true, pal.text_muted);
    let scan_meta = if lprog.running {
        format!("{}/{} · {} found", lprog.done, lprog.total.max(1), lprog.found)
    } else if ui.busy_lan {
        "Scanning…".into()
    } else {
        match ui.lan_mode {
            0 => ui.lan_scan.as_ref().map(|r| format!("{} hosts · {} ms", r.hosts.len(), r.scan_ms)),
            1 => ui.bonjour_scan.as_ref().map(|r| format!("{} types · {} ms", r.services.len(), r.scan_ms)),
            _ => ui.upnp_scan.as_ref().map(|r| format!("{} devs · {} ms", r.devices.len(), r.scan_ms)),
        }
        .unwrap_or_else(|| "0% idle".into())
    };
    c.draw_text_right(&scan_meta, w - 22.0, y - 17.0, 8.6, true, false, pal.text_secondary);

    let mode_y = y - 47.0;
    let modes = [(0, "Hosts"), (1, "Bonjour"), (2, "UPnP")];
    let mw = 78.0;
    for (i, (m, lbl)) in modes.iter().enumerate() {
        draw_pill_button(
            &c,
            &mut hits,
            ui,
            pal,
            CGRect::new(20.0 + i as f64 * (mw + 4.0), mode_y, mw, 19.0),
            lbl,
            ui.lan_mode == *m,
            UiAction::SelectLanMode(*m),
        );
    }
    if lprog.running {
        draw_danger_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 82.0, mode_y, 62.0, 19.0), "■ Stop", UiAction::CancelLanScan);
    } else {
        draw_pill_button(
            &c,
            &mut hits,
            ui,
            pal,
            CGRect::new(w - 82.0, mode_y, 62.0, 19.0),
            if ui.busy_lan { "Scanning" } else { "↻ Scan" },
            !ui.busy_lan,
            UiAction::ScanLan,
        );
    }
    if ui.lan_mode == 0 {
        let range_y = mode_y - 23.0;
        let cur_sub = ui.lan_subnet.as_deref().unwrap_or("");
        let presets: &[(&str, Option<&str>, f64)] = &[
            ("Auto", None, 40.0),
            ("192.168.1/24", Some("192.168.1.0/24"), 76.0),
            ("10.0.0/24", Some("10.0.0.0/24"), 64.0),
            ("172.16/24", Some("172.16.0.0/24"), 64.0),
        ];
        let mut rx = 20.0;
        let mut matched_preset = cur_sub.is_empty();
        for &(lbl, val, pw) in presets {
            let act = match val {
                None => cur_sub.is_empty(),
                Some(v) => cur_sub == v,
            };
            if act {
                matched_preset = true;
            }
            draw_pill_button(
                &c, &mut hits, ui, pal,
                CGRect::new(rx, range_y, pw, 17.5),
                lbl,
                act,
                UiAction::SelectLanSubnet(val.map(|s| s.to_string())),
            );
            rx += pw + 4.0;
        }
        let custom_lbl = if !matched_preset && !cur_sub.is_empty() {
            trunc_label(cur_sub, 11)
        } else {
            "Custom…".into()
        };
        draw_pill_button(
            &c, &mut hits, ui, pal,
            CGRect::new(rx, range_y, (w - 20.0 - rx).max(58.0), 17.5),
            &custom_lbl,
            !matched_preset && !cur_sub.is_empty(),
            UiAction::PromptCustomLanSubnet,
        );
    }
    if scanning {
        if lprog.running && lprog.total > 0 {
            let frac = (lprog.done as f64 / lprog.total as f64).clamp(0.0, 1.0);
            let left = if !lprog.current_ip.is_empty() {
                format!("Probing {} ({} found)", lprog.current_ip, lprog.found)
            } else if !lprog.stage.is_empty() {
                lprog.stage.clone()
            } else {
                "Sweeping local /24 subnet…".into()
            };
            let right = format!("{:.0}% · {}/{}", frac * 100.0, lprog.done, lprog.total);
            draw_progress_bar(&c, pal, 20.0, y - hdr_h + 10.0, w - 40.0, Some(frac), pal.accent, &left, &right, ui.anim_tick);
        } else {
            let lbl = match ui.lan_mode {
                1 => "Listening for Bonjour / mDNS services…",
                2 => "Discovering UPnP / SSDP smart devices…",
                _ => "Sweeping local subnet & resolving MAC/OUI…",
            };
            draw_progress_bar(&c, pal, 20.0, y - hdr_h + 10.0, w - 40.0, None, pal.accent, lbl, "Live", ui.anim_tick);
        }
    }
    y -= hdr_h + 8.0;

    // 2. Results Card (with Interactive Drill-Downs & Color Service Badges!)
    c.draw_glass_card(10.0, y - list_h, w - 20.0, list_h, 10.0, pal.card_bg, pal.border, pal.specular);
    let mut ry = y - 22.0;

    if ui.lan_mode == 0 {
        if let Some(ref lan) = ui.lan_scan {
            if let Some(ref sel_ip) = ui.selected_lan_host {
                if let Some(host) = lan.hosts.iter().find(|h| &h.ip == sel_ip) {
                    draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(20.0, ry - 4.0, 56.0, 17.5), "← Back", false, UiAction::SelectLanHost(None));
                    c.draw_text_right(&host.ip, w - 22.0, ry, 9.2, true, true, pal.accent);
                    ry -= 26.0;
                    for (k, v) in [
                        ("Hostname", host.hostname.as_deref().unwrap_or("—")),
                        ("MAC Address", host.mac.as_deref().unwrap_or("—")),
                        ("Vendor (OUI)", host.vendor.as_deref().unwrap_or("—")),
                        ("Latency", &host.latency_ms.map(|m| format!("{m:.1} ms")).unwrap_or_else(|| "—".into())),
                    ] {
                        c.draw_text(k, 22.0, ry, 9.0, false, pal.text_secondary);
                        c.draw_text_right(&trunc_label(v, 28), w - 22.0, ry, 8.8, true, true, pal.text_primary);
                        ry -= 19.0;
                    }
                    let bw = (w - 40.0 - 12.0) / 4.0;
                    for (i, (lbl, act)) in [
                        ("Ping", UiAction::RunHostPing(host.ip.clone())),
                        ("44 Ports", UiAction::RunHostPortScan(host.ip.clone(), "common".into())),
                        ("65K Ports", UiAction::RunHostPortScan(host.ip.clone(), "all".into())),
                        ("Route", UiAction::RunHostRoute(host.ip.clone())),
                    ].into_iter().enumerate() {
                        draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(20.0 + i as f64 * (bw + 4.0), ry - 6.0, bw, 18.5), lbl, i == 2, act);
                    }
                    ry -= 28.0;
                    if !host.open_ports.is_empty() {
                        c.draw_text("DETECTED SERVICES", 22.0, ry, 8.6, true, pal.text_muted);
                        ry -= 18.0;
                        let ports_str = host.open_ports.iter().map(|p| format!(":{p}")).collect::<Vec<_>>().join("  ");
                        c.draw_mono(&trunc_label(&ports_str, 46), 22.0, ry, 8.6, true, pal.good);
                    }
                    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
                    return Some(RenderedPanel { image: c.finish()?, hits, flyouts, width: w, height: h });
                }
            }
            c.draw_text(&format!("SUBNET {} (CLICK HOST FOR DRILL-DOWN)", lan.subnet_cidr), 22.0, ry, 8.4, true, pal.text_muted);
            ry -= 24.0;
            for host in lan.hosts.iter().take(12) {
                let row_rect = CGRect::new(16.0, ry - 10.0, w - 32.0, 28.0);
                if ui.hover_pos.map_or(false, |(hx, hy)| row_rect.contains(hx, hy)) {
                    c.fill_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 6.0, pal.card_hover);
                }
                hits.push(HitRegion {
                    rect: row_rect,
                    action: UiAction::SelectLanHost(Some(host.ip.clone())),
                });
                let title = host.hostname.as_deref().unwrap_or(&host.ip);
                c.draw_text(&trunc_label(title, 24), 22.0, ry + 3.0, 9.6, true, pal.text_primary);
                let sub = format!(
                    "{}{}",
                    host.ip,
                    host.vendor.as_deref().map(|v| format!(" · {}", trunc_label(v, 18))).unwrap_or_default()
                );
                c.draw_mono(&sub, 22.0, ry - 8.0, 7.9, false, pal.text_muted);

                if let Some(ref mac) = host.mac {
                    c.draw_text_right(mac, w - 22.0, ry + 3.0, 8.0, true, false, pal.text_secondary);
                } else if let Some(ms) = host.latency_ms {
                    c.draw_text_right(&format!("{ms:.1} ms"), w - 22.0, ry + 3.0, 8.2, true, false, pal.good);
                }
                // Color-coded service pill badges (matching iOS & Android!)
                let mut rx = w - 22.0;
                if !host.open_ports.is_empty() { rx = draw_service_badge_rtl(&c, rx, ry - 10.0, "P", pal.warn); }
                if host.has_bonjour || host.open_ports.contains(&5353) { rx = draw_service_badge_rtl(&c, rx, ry - 10.0, "B", pal.cpu_sys); }
                if host.open_ports.contains(&445) || host.open_ports.contains(&548) { rx = draw_service_badge_rtl(&c, rx, ry - 10.0, "S", pal.good); }
                if host.has_web || host.open_ports.contains(&80) || host.open_ports.contains(&443) { rx = draw_service_badge_rtl(&c, rx, ry - 10.0, "W", pal.accent); }
                if host.is_self { rx = draw_service_badge_rtl(&c, rx, ry - 10.0, "ME", pal.net_up); }
                if host.is_gateway { let _ = draw_service_badge_rtl(&c, rx, ry - 10.0, "GW", pal.disk_write); }
                ry -= 30.0;
            }
        } else if scanning {
            c.draw_text("Scanning local /24 subnet in the background…", 22.0, ry - 12.0, 9.5, false, pal.text_primary);
            c.draw_mono("Resolving active IPs, hostnames, MACs, OUI vendors & services.", 22.0, ry - 30.0, 8.2, false, pal.text_muted);
        } else {
            c.draw_text("Click ↻ Scan to sweep your local /24 subnet", 22.0, ry - 12.0, 9.5, false, pal.text_secondary);
            c.draw_mono("Discovers IPs, hostnames, MACs, OUI vendors & open ports.", 22.0, ry - 30.0, 8.2, false, pal.text_muted);
        }
    } else if ui.lan_mode == 1 {
        if let Some(ref bj) = ui.bonjour_scan {
            if let Some(ref sel_svc) = ui.selected_bonjour_svc {
                if let Some(svc) = bj.services.iter().find(|s| &s.service_type == sel_svc) {
                    draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(20.0, ry - 4.0, 56.0, 17.5), "← Back", false, UiAction::SelectBonjourService(None));
                    c.draw_text_right(&trunc_label(&svc.service_type, 26), w - 22.0, ry, 8.8, true, true, pal.accent);
                    ry -= 24.0;
                    c.draw_text(&trunc_label(&svc.description, 48), 22.0, ry, 8.4, false, pal.text_secondary);
                    ry -= 22.0;
                    for hd in svc.hosts.iter().take(9) {
                        let name = hd.hostname.as_deref().unwrap_or(&hd.ip);
                        c.draw_text(&trunc_label(name, 24), 22.0, ry, 9.0, true, pal.text_primary);
                        draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 116.0, ry - 3.0, 44.0, 16.5), "Ping", false, UiAction::RunHostPing(hd.ip.clone()));
                        draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 68.0, ry - 3.0, 46.0, 16.5), "Ports", true, UiAction::RunHostPortScan(hd.ip.clone(), "common".into()));
                        let meta = format!("{} {} {}", hd.ip, hd.mac.as_deref().unwrap_or(""), hd.vendor.as_deref().unwrap_or(""));
                        c.draw_mono(&trunc_label(&meta, 44), 22.0, ry - 11.0, 7.6, false, pal.text_muted);
                        ry -= 30.0;
                    }
                    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
                    return Some(RenderedPanel { image: c.finish()?, hits, flyouts, width: w, height: h });
                }
            }
            c.draw_text("BONJOUR / mDNS (CLICK FOR HOST DETAILS)", 22.0, ry, 8.6, true, pal.text_muted);
            ry -= 24.0;
            for svc in bj.services.iter().take(12) {
                let row_rect = CGRect::new(16.0, ry - 10.0, w - 32.0, 28.0);
                if hovered(ui, row_rect) {
                    c.fill_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 6.0, pal.card_hover);
                }
                hits.push(HitRegion { rect: row_rect, action: UiAction::SelectBonjourService(Some(svc.service_type.clone())) });
                c.draw_mono(&trunc_label(&svc.service_type, 30), 22.0, ry + 3.0, 9.2, true, pal.text_primary);
                c.draw_text_right(&format!("{} ›", svc.hosts.len().max(svc.instances.len()).max(svc.host_ips.len())), w - 22.0, ry + 3.0, 8.8, true, true, pal.accent);
                c.draw_text(&trunc_label(&svc.description, 48), 22.0, ry - 8.0, 8.0, false, pal.text_muted);
                ry -= 30.0;
            }
        } else {
            c.draw_text("Click ↻ Scan to discover local Bonjour / mDNS services", 22.0, ry - 12.0, 9.5, false, pal.text_secondary);
        }
    } else if let Some(ref up) = ui.upnp_scan {
        if let Some(ref sel_ip) = ui.selected_upnp_dev {
            if let Some(dev) = up.devices.iter().find(|d| &d.ip == sel_ip) {
                draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(20.0, ry - 4.0, 56.0, 17.5), "← Back", false, UiAction::SelectUpnpDevice(None));
                c.draw_text_right(&dev.ip, w - 22.0, ry, 9.0, true, true, pal.accent);
                ry -= 26.0;
                for (k, v) in [
                    ("Device", dev.friendly_name.as_str()),
                    ("Manufacturer", dev.manufacturer.as_deref().unwrap_or("—")),
                    ("Model", dev.model_name.as_deref().unwrap_or("—")),
                    ("Location", dev.location_url.as_str()),
                ] {
                    c.draw_text(k, 22.0, ry, 8.8, false, pal.text_secondary);
                    c.draw_text_right(&trunc_label(v, 30), w - 22.0, ry, 8.4, true, true, pal.text_primary);
                    ry -= 20.0;
                }
                let bw = (w - 40.0 - 8.0) / 3.0;
                draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(20.0, ry - 6.0, bw, 18.5), "Ping", false, UiAction::RunHostPing(dev.ip.clone()));
                draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(20.0 + bw + 4.0, ry - 6.0, bw, 18.5), "44 Ports", false, UiAction::RunHostPortScan(dev.ip.clone(), "common".into()));
                draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(20.0 + 2.0 * (bw + 4.0), ry - 6.0, bw, 18.5), "65K Ports", true, UiAction::RunHostPortScan(dev.ip.clone(), "all".into()));
                draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
                return Some(RenderedPanel { image: c.finish()?, hits, flyouts, width: w, height: h });
            }
        }
        c.draw_text("UPnP / SSDP DEVICES (CLICK FOR DETAILS)", 22.0, ry, 8.6, true, pal.text_muted);
        ry -= 24.0;
        for dev in up.devices.iter().take(10) {
            let row_rect = CGRect::new(16.0, ry - 10.0, w - 32.0, 30.0);
            if hovered(ui, row_rect) {
                c.fill_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 6.0, pal.card_hover);
            }
            hits.push(HitRegion { rect: row_rect, action: UiAction::SelectUpnpDevice(Some(dev.ip.clone())) });
            c.draw_text(&trunc_label(&dev.friendly_name, 26), 22.0, ry + 3.0, 9.6, true, pal.text_primary);
            c.draw_text_right(&format!("{} ›", dev.ip), w - 22.0, ry + 3.0, 8.4, true, false, pal.accent);
            let sub = format!(
                "{} · {}",
                dev.manufacturer.as_deref().unwrap_or("UPnP"),
                dev.model_name.as_deref().unwrap_or("Device")
            );
            c.draw_mono(&trunc_label(&sub, 48), 22.0, ry - 8.0, 8.0, false, pal.text_muted);
            ry -= 32.0;
        }
    } else {
        c.draw_text("Click ↻ Scan to discover UPnP / SSDP TVs & routers", 22.0, ry - 12.0, 9.5, false, pal.text_secondary);
    }

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts,
        width: w,
        height: h,
    })
}

fn render_space_map_panel(
    ui: &PanelUiState,
    pal: &ThemePalette,
    w: f64,
    tab_bar_h: f64,
) -> Option<RenderedPanel> {
    let reveal_lbl = if cfg!(target_os = "windows") { "Explorer" } else { "Finder" };
    let selected_tile: Option<(String, String, u64, f64, String, bool)> =
        ui.selected_treemap_path.as_deref().and_then(|sp| {
            ui.space_map.as_ref().and_then(|sm| {
                sm.rects
                    .iter()
                    .find(|r| r.path == sp)
                    .map(|r| (r.name.clone(), r.path.clone(), r.bytes, r.pct, r.category.clone(), r.is_dir))
                    .or_else(|| {
                        let tot = sm.total_bytes.max(1) as f64;
                        sm.largest_items.iter().find(|r| r.path == sp).map(|r| {
                            (
                                r.name.clone(),
                                r.path.clone(),
                                r.bytes,
                                (r.bytes as f64 / tot) * 100.0,
                                r.category.clone(),
                                r.is_dir,
                            )
                        })
                    })
            })
        });
    let summary_h = if ui.busy_spacemap { 96.0 } else if ui.space_map.is_some() { 70.0 } else { 50.0 };
    let sel_bar_h = if selected_tile.is_some() { 54.0 } else { 0.0 };
    let treemap_h = 224.0 + sel_bar_h;
    let row_count = ui
        .space_map
        .as_ref()
        .map(|s| s.largest_items.len().clamp(1, 8))
        .unwrap_or(2);
    let list_h = 30.0 + row_count as f64 * 23.0 + 10.0;
    let h = 12.0 + tab_bar_h + 6.0 + summary_h + 8.0 + treemap_h + 8.0 + list_h + 12.0 + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let flyouts = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    draw_disk_tab_strip(&c, &mut hits, ui, pal, w, y);
    y -= tab_bar_h + 6.0;

    // 1. Summary + Path + Up / Copy / Finder / Rescan Buttons + Live Progress Bar
    c.draw_glass_card(10.0, y - summary_h, w - 20.0, summary_h, 10.0, pal.card_bg, pal.border, pal.specular);
    if let Some(sm) = &ui.space_map {
        c.draw_text("SPACE MAP · ON-DEMAND", 22.0, y - 16.5, 9.0, true, pal.text_muted);
        c.draw_text_right(
            &format!("{} · {} files · {} ms", format_bytes(sm.total_bytes), sm.total_files, sm.scan_ms),
            w - 22.0,
            y - 16.5,
            8.4,
            true,
            false,
            pal.good,
        );
        // Path row
        c.draw_mono(&trunc_label(&sm.root_path, 42), 22.0, y - 35.0, 8.2, false, pal.text_secondary);
        // Action pills row: ↑ Up | Copy Path | Finder/Explorer | ↻ Scan
        let py = y - 61.0;
        let mut bx = 20.0;
        if !ui.space_nav_stack.is_empty() {
            draw_pill_button(
                &c, &mut hits, ui, pal,
                CGRect::new(bx, py, 44.0, 18.0),
                "↑ Up",
                false,
                UiAction::SpaceMapGoUp,
            );
            bx += 49.0;
        }
        draw_pill_button(
            &c, &mut hits, ui, pal,
            CGRect::new(bx, py, 74.0, 18.0),
            "Copy Path",
            false,
            UiAction::CopyText(sm.root_path.clone()),
        );
        bx += 79.0;
        draw_pill_button(
            &c, &mut hits, ui, pal,
            CGRect::new(bx, py, 66.0, 18.0),
            reveal_lbl,
            false,
            UiAction::RevealPath(sm.root_path.clone()),
        );
        draw_pill_button(
            &c, &mut hits, ui, pal,
            CGRect::new(w - 82.0, py, 62.0, 18.0),
            if ui.busy_spacemap { "Scanning" } else { "↻ Scan" },
            !ui.busy_spacemap,
            UiAction::RefreshSpaceMap(Some(sm.root_path.clone())),
        );
    } else {
        c.draw_text("ON-DEMAND STORAGE TREEMAP", 22.0, y - 17.0, 9.2, true, pal.text_muted);
        draw_pill_button(
            &c,
            &mut hits,
            ui,
            pal,
            CGRect::new(w - 110.0, y - 38.0, 88.0, 22.0),
            if ui.busy_spacemap { "Scanning…" } else { "↻ Scan Now" },
            !ui.busy_spacemap,
            UiAction::RefreshSpaceMap(None),
        );
        c.draw_text("0% background I/O", 22.0, y - 36.0, 9.2, false, pal.text_secondary);
    }
    if ui.busy_spacemap {
        draw_progress_bar(
            &c,
            pal,
            20.0,
            y - summary_h + 9.0,
            w - 40.0,
            None,
            pal.accent,
            "Scanning directory tree & treemap…",
            "Live",
            ui.anim_tick,
        );
    }
    y -= summary_h + 8.0;

    // 2. Squarified Treemap Card (+ Selected Tile Copy / Finder / Drill-In Bar!)
    c.draw_glass_card(10.0, y - treemap_h, w - 20.0, treemap_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("STORAGE TREEMAP (CLICK TILE TO INSPECT)", 22.0, y - 17.0, 8.5, true, pal.text_muted);

    let trect = CGRect::new(
        18.0,
        y - treemap_h + 26.0 + sel_bar_h,
        w - 36.0,
        treemap_h - 48.0 - sel_bar_h,
    );
    c.fill_rounded_rect(trect.origin.x, trect.origin.y, trect.size.width, trect.size.height, 6.0, pal.well_bg);

    let mut hovered_tile: Option<&ostat_core::storage_map::TreemapRect> = None;
    if let Some(sm) = &ui.space_map {
        for r in &sm.rects {
            let rx = trect.origin.x + r.x * trect.size.width + 1.0;
            // CoreGraphics Y is bottom-up, treemap Y is top-down
            let rw = (r.w * trect.size.width - 2.0).max(1.5);
            let rh = (r.h * trect.size.height - 2.0).max(1.5);
            let ry = trect.origin.y + trect.size.height - (r.y + r.h) * trect.size.height + 1.0;
            let tile = CGRect::new(rx, ry, rw, rh);
            let is_hov = ui.hover_pos.map(|(hx, hy)| tile.contains(hx, hy)).unwrap_or(false);
            let is_sel = ui.selected_treemap_path.as_deref() == Some(r.path.as_str());
            if is_hov {
                hovered_tile = Some(r);
            }
            let base = storage_cat_color(&r.category, pal);
            c.fill_rounded_rect(
                rx,
                ry,
                rw,
                rh,
                3.0,
                base.with_alpha(if is_sel { 0.96 } else if is_hov { 0.88 } else { 0.68 }),
            );
            c.stroke_rounded_rect(
                rx,
                ry,
                rw,
                rh,
                3.0,
                if is_sel { 1.8 } else if is_hov { 1.3 } else { 0.6 },
                if is_sel { Rgba(1.0, 1.0, 1.0, 0.98) } else if is_hov { pal.text_primary } else { Rgba(1.0, 1.0, 1.0, 0.22) },
            );
            if rw >= 44.0 && rh >= 22.0 {
                let max_ch = ((rw - 8.0) / 5.5).max(4.0) as usize;
                c.draw_text(&trunc_label(&r.name, max_ch), rx + 4.0, ry + rh - 13.0, 8.2, true, Rgba(1.0, 1.0, 1.0, 0.96));
                if rh >= 32.0 {
                    c.draw_mono(&format_bytes(r.bytes), rx + 4.0, ry + rh - 24.0, 7.6, false, Rgba(1.0, 1.0, 1.0, 0.82));
                }
            }
            // First click selects tile (revealing Copy Path & Finder/Explorer + Drill In);
            // clicking an already-selected folder drills directly into it!
            let action = if is_sel && r.is_dir {
                UiAction::RefreshSpaceMap(Some(r.path.clone()))
            } else {
                UiAction::SelectTreemapTile(Some(r.path.clone()))
            };
            hits.push(HitRegion { rect: tile, action });
        }
    } else {
        c.draw_text_center(
            "Click ↻ Scan Now to map disk space",
            trect.origin.x + trect.size.width * 0.5,
            trect.origin.y + trect.size.height * 0.5 - 4.0,
            9.5,
            false,
            false,
            pal.text_muted,
        );
    }

    // Selected Tile Inspector Bar (Copy Path + Open in Finder/Explorer + Drill In!)
    if let Some((sel_name, sel_path, sel_bytes, sel_pct, sel_cat, sel_is_dir)) = selected_tile {
        let sby = y - treemap_h + 24.0;
        let sb_rect = CGRect::new(18.0, sby, w - 36.0, sel_bar_h - 4.0);
        c.fill_rounded_rect(sb_rect.origin.x, sb_rect.origin.y, sb_rect.size.width, sb_rect.size.height, 7.0, pal.well_bg);
        c.stroke_rounded_rect(sb_rect.origin.x, sb_rect.origin.y, sb_rect.size.width, sb_rect.size.height, 7.0, 0.9, pal.accent.with_alpha(0.65));
        let col = storage_cat_color(&sel_cat, pal);
        c.fill_rounded_rect(sb_rect.origin.x + 5.0, sb_rect.origin.y + 6.0, 3.5, sb_rect.size.height - 12.0, 1.8, col);
        c.draw_text(
            &trunc_label(&format!("{} · {} ({:.1}%)", sel_name, format_bytes(sel_bytes), sel_pct), 38),
            sb_rect.origin.x + 13.0,
            sb_rect.origin.y + sb_rect.size.height - 14.5,
            8.4,
            true,
            pal.text_primary,
        );
        // Dismiss × pill
        draw_pill_button(
            &c, &mut hits, ui, pal,
            CGRect::new(sb_rect.origin.x + sb_rect.size.width - 24.0, sb_rect.origin.y + sb_rect.size.height - 19.0, 18.0, 15.0),
            "×",
            false,
            UiAction::SelectTreemapTile(None),
        );
        c.draw_mono(
            &trunc_label(&sel_path, 44),
            sb_rect.origin.x + 13.0,
            sb_rect.origin.y + sb_rect.size.height - 26.5,
            7.4,
            false,
            pal.text_secondary,
        );
        let btn_y = sb_rect.origin.y + 4.5;
        let mut bx = sb_rect.origin.x + 13.0;
        if sel_is_dir {
            draw_pill_button(
                &c, &mut hits, ui, pal,
                CGRect::new(bx, btn_y, 68.0, 16.5),
                "▸ Drill In",
                true,
                UiAction::RefreshSpaceMap(Some(sel_path.clone())),
            );
            bx += 73.0;
        }
        draw_pill_button(
            &c, &mut hits, ui, pal,
            CGRect::new(bx, btn_y, 74.0, 16.5),
            "Copy Path",
            false,
            UiAction::CopyText(sel_path.clone()),
        );
        bx += 79.0;
        draw_pill_button(
            &c, &mut hits, ui, pal,
            CGRect::new(bx, btn_y, 82.0, 16.5),
            &format!("Open {reveal_lbl}"),
            false,
            UiAction::RevealPath(sel_path),
        );
    }

    // Bottom hover/status line inside Treemap card
    if let Some(ht) = hovered_tile {
        c.draw_mono(
            &trunc_label(&format!("{} · {} ({:.1}%) [{}]", ht.name, format_bytes(ht.bytes), ht.pct, ht.category), 46),
            20.0,
            y - treemap_h + 7.5,
            8.1,
            true,
            pal.text_primary,
        );
    } else if let Some(sm) = &ui.space_map {
        let leg: Vec<String> = sm
            .categories
            .iter()
            .take(4)
            .map(|c| format!("{} {}", c.label, format_bytes(c.bytes)))
            .collect();
        c.draw_mono(&trunc_label(&leg.join(" · "), 46), 20.0, y - treemap_h + 7.5, 7.9, false, pal.text_secondary);
    }
    y -= treemap_h + 8.0;

    // 3. Largest Files & Folders list (with 1-click Copy & Finder/Explorer micro-pills!)
    c.draw_glass_card(10.0, y - list_h, w - 20.0, list_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("LARGEST FOLDERS & FILES", 22.0, y - 17.0, 9.0, true, pal.text_muted);
    if let Some(toast) = &ui.copied_toast {
        c.draw_text_right(toast, w - 22.0, y - 17.0, 8.4, false, true, pal.good);
    }
    if let Some(sm) = &ui.space_map {
        for (i, it) in sm.largest_items.iter().take(row_count).enumerate() {
            let ry = y - 39.0 - i as f64 * 23.0;
            let row_rect = CGRect::new(16.0, ry - 4.0, w - 134.0, 20.0);
            let is_sel = ui.selected_treemap_path.as_deref() == Some(it.path.as_str());
            if is_sel || hovered(ui, row_rect) {
                c.fill_rounded_rect(16.0, ry - 4.0, w - 32.0, 20.0, 4.0, pal.card_hover);
            }
            let col = storage_cat_color(&it.category, pal);
            c.fill_circle(24.0, ry + 5.5, 2.8, col);
            let prefix = if it.is_dir { "▸ " } else { "" };
            c.draw_text(&trunc_label(&format!("{prefix}{}", it.name), 18), 32.0, ry + 1.5, 9.0, it.is_dir, pal.text_primary);
            c.draw_text_right(&format_bytes(it.bytes), w - 118.0, ry + 1.8, 8.4, true, true, col);
            hits.push(HitRegion {
                rect: row_rect,
                action: if it.is_dir {
                    UiAction::RefreshSpaceMap(Some(it.path.clone()))
                } else {
                    UiAction::SelectTreemapTile(Some(it.path.clone()))
                },
            });
            draw_pill_button(
                &c, &mut hits, ui, pal,
                CGRect::new(w - 112.0, ry - 2.5, 42.0, 16.5),
                "Copy",
                false,
                UiAction::CopyText(it.path.clone()),
            );
            draw_pill_button(
                &c, &mut hits, ui, pal,
                CGRect::new(w - 67.0, ry - 2.5, 48.0, 16.5),
                reveal_lbl,
                false,
                UiAction::RevealPath(it.path.clone()),
            );
        }
    }

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts,
        width: w,
        height: h,
    })
}

fn render_inspector_panel(
    ui: &PanelUiState,
    pal: &ThemePalette,
    w: f64,
    tab_bar_h: f64,
    is_ports: bool,
) -> Option<RenderedPanel> {
    let summary_h = if ui.busy_inspector { 76.0 } else { 48.0 };
    let sankey_h = 216.0;
    let row_count = match &ui.inspector {
        Some(ins) => {
            if is_ports {
                ins.ports.len().clamp(1, 9)
            } else {
                ins.files.len().clamp(1, 9)
            }
        }
        None => 2,
    };
    let list_h = 30.0 + row_count as f64 * 22.0 + 10.0;
    let h = 12.0 + tab_bar_h + 6.0 + summary_h + 8.0 + sankey_h + 8.0 + list_h + 12.0 + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let mut flyouts = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    if is_ports {
        draw_network_tab_strip(&c, &mut hits, ui, pal, w, y);
    } else {
        draw_disk_tab_strip(&c, &mut hits, ui, pal, w, y);
    }
    y -= tab_bar_h + 6.0;

    c.draw_glass_card(10.0, y - summary_h, w - 20.0, summary_h, 10.0, pal.card_bg, pal.border, pal.specular);
    if let Some(ins) = &ui.inspector {
        let title_hdr = if ins.is_elevated {
            if is_ports { "OPEN PORTS · 🔓 ADMIN" } else { "FILE LOCKS · 🔓 ADMIN" }
        } else if is_ports {
            "OPEN PORTS · ON-DEMAND"
        } else {
            "FILE LOCKS · ON-DEMAND"
        };
        c.draw_text(title_hdr, 22.0, y - 16.5, 9.0, true, if ins.is_elevated { pal.good } else { pal.text_muted });
        c.draw_text_right(
            &format!("{} ms · 0% idle", ins.scan_ms),
            w - 22.0,
            y - 16.5,
            8.4,
            true,
            false,
            pal.good,
        );
        if is_ports {
            c.fill_circle(25.0, y - 32.5, 3.0, pal.good);
            c.draw_mono(&format!("{} LSN", ins.total_listening_ports), 33.0, y - 36.0, 9.4, true, pal.text_primary);
            c.fill_circle(102.0, y - 32.5, 3.0, pal.cpu_user);
            c.draw_mono(&format!("{} ACT", ins.total_active_ports), 110.0, y - 36.0, 9.4, true, pal.text_secondary);
        } else {
            c.fill_circle(25.0, y - 32.5, 3.0, pal.crit);
            c.draw_mono(&format!("{} LOCK", ins.total_locked_files), 33.0, y - 36.0, 9.4, true, pal.text_primary);
            c.fill_circle(108.0, y - 32.5, 3.0, pal.warn);
            c.draw_mono(&format!("{} FDS", ins.total_open_write_files), 116.0, y - 36.0, 9.4, true, pal.text_secondary);
        }
        draw_pill_button(
            &c,
            &mut hits,
            ui,
            pal,
            CGRect::new(w - 152.0, y - 41.0, 52.0, 17.5),
            "↻ Scan",
            false,
            UiAction::RefreshInspector,
        );
        if ostat_core::IS_POWER_EDITION {
            draw_pill_button(
                &c,
                &mut hits,
                ui,
                pal,
                CGRect::new(w - 96.0, y - 41.0, 76.0, 17.5),
                if ins.is_elevated { "🔓 Root" } else { "Admin Scan" },
                ins.is_elevated,
                UiAction::RefreshInspectorElevated,
            );
        } else {
            c.draw_text_right("Store Ed.", w - 22.0, y - 36.0, 8.6, true, false, pal.text_muted);
        }
    } else {
        c.draw_text("ON-DEMAND INSPECTOR", 22.0, y - 17.0, 9.2, true, pal.text_muted);
        draw_pill_button(
            &c,
            &mut hits,
            ui,
            pal,
            CGRect::new(w - 110.0, y - 37.0, 88.0, 22.0),
            if ui.busy_inspector { "Scanning…" } else { "↻ Scan Now" },
            !ui.busy_inspector,
            UiAction::RefreshInspector,
        );
        c.draw_text("Zero background cost", 22.0, y - 35.0, 9.5, false, pal.text_secondary);
    }
    if ui.busy_inspector {
        draw_progress_bar(
            &c,
            pal,
            20.0,
            y - summary_h + 9.0,
            w - 40.0,
            None,
            pal.accent,
            if is_ports { "Inspecting open TCP/UDP sockets…" } else { "Inspecting process file locks & FDs…" },
            "Live",
            ui.anim_tick,
        );
    }
    y -= summary_h + 8.0;

    let sankey_card_rect = CGRect::new(10.0, y - sankey_h, w - 20.0, sankey_h);
    c.draw_glass_card(10.0, y - sankey_h, w - 20.0, sankey_h, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(
        &c,
        &mut hits,
        &mut flyouts,
        ui,
        pal,
        sankey_card_rect,
        if is_ports {
            DetailChartKind::PortsSankey
        } else {
            DetailChartKind::FileLocksSankey
        },
    );
    c.draw_text(
        if is_ports {
            "PROCESS ⇄ PORT SANKEY"
        } else {
            "PROCESS ⇄ FILE LOCK SANKEY"
        },
        22.0,
        y - 17.0,
        9.2,
        true,
        pal.text_muted,
    );
    if is_ports {
        c.fill_circle(w - 118.0, y - 14.0, 2.8, pal.good);
        c.draw_text("LSN", w - 112.0, y - 17.0, 8.0, false, pal.text_secondary);
        c.fill_circle(w - 86.0, y - 14.0, 2.8, pal.cpu_user);
        c.draw_text("EST", w - 80.0, y - 17.0, 8.0, false, pal.text_secondary);
        c.fill_circle(w - 52.0, y - 14.0, 2.8, pal.warn);
        c.draw_text("UDP", w - 46.0, y - 17.0, 8.0, false, pal.text_secondary);
    } else {
        c.fill_circle(w - 114.0, y - 14.0, 2.8, pal.crit);
        c.draw_text("LOCK", w - 108.0, y - 17.0, 8.0, false, pal.text_secondary);
        c.fill_circle(w - 76.0, y - 14.0, 2.8, pal.warn);
        c.draw_text("DB", w - 70.0, y - 17.0, 8.0, false, pal.text_secondary);
        c.fill_circle(w - 48.0, y - 14.0, 2.8, pal.accent);
        c.draw_text("WR", w - 42.0, y - 17.0, 8.0, false, pal.text_secondary);
    }

    let srect = CGRect::new(18.0, y - sankey_h + 10.0, w - 36.0, sankey_h - 34.0);
    let empty_flows = Vec::new();
    let flows = match &ui.inspector {
        Some(ins) if is_ports => &ins.port_flows,
        Some(ins) => &ins.file_flows,
        None => &empty_flows,
    };
    draw_sankey_diagram(
        &c,
        pal,
        srect,
        flows,
        if is_ports {
            "Click ↻ Scan to map listening ports"
        } else {
            "Click ↻ Scan to map locked & open files"
        },
    );
    y -= sankey_h + 8.0;

    c.draw_glass_card(10.0, y - list_h, w - 20.0, list_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text(
        if is_ports {
            "PORT OWNERSHIP (CLICK TO COPY)"
        } else {
            "LOCKED / WRITE-HELD FILES (CLICK PATH)"
        },
        22.0,
        y - 17.0,
        9.0,
        true,
        pal.text_muted,
    );
    if let Some(toast) = &ui.copied_toast {
        c.draw_text_right(toast, w - 22.0, y - 17.0, 8.4, false, true, pal.good);
    }

    if let Some(ins) = &ui.inspector {
        if is_ports {
            if ins.ports.is_empty() {
                c.draw_text("No open listening or active sockets detected.", 22.0, y - 40.0, 9.8, false, pal.text_secondary);
            } else {
                for (i, p) in ins.ports.iter().take(row_count).enumerate() {
                    let ry = y - 38.0 - i as f64 * 22.0;
                    let row_rect = CGRect::new(16.0, ry - 4.0, w - 32.0, 19.0);
                    let hovered = ui.hover_pos.map(|(hx, hy)| row_rect.contains(hx, hy)).unwrap_or(false);
                    if hovered {
                        c.fill_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 4.0, pal.card_hover);
                    }
                    let col = sankey_tag_color(&p.state, pal);
                    c.fill_circle(24.0, ry + 5.0, 2.8, col);
                    c.draw_mono(&format!(":{}", p.port), 32.0, ry + 1.0, 9.6, true, pal.text_primary);
                    c.draw_mono(&p.protocol, 76.0, ry + 1.5, 8.2, false, pal.text_muted);
                    c.draw_text(
                        &trunc_label(&format!("{} ({})", p.process, p.pid), 21),
                        108.0,
                        ry + 1.0,
                        9.4,
                        false,
                        pal.text_primary,
                    );
                    let badge = match p.state.as_str() {
                        "LISTEN" => "LSN",
                        "ESTABLISHED" => "EST",
                        other => other,
                    };
                    c.draw_text_right(badge, w - 22.0, ry + 1.5, 8.4, true, true, col);
                    hits.push(HitRegion {
                        rect: row_rect,
                        action: UiAction::CopyText(format!(
                            "{} (PID {}) {} {}:{} [{}]",
                            p.process, p.pid, p.protocol, p.local_addr, p.port, p.state
                        )),
                    });
                }
            }
        } else if ins.files.is_empty() {
            c.draw_text("No locked or write-held files detected.", 22.0, y - 40.0, 9.8, false, pal.text_secondary);
        } else {
            for (i, f) in ins.files.iter().take(row_count).enumerate() {
                let ry = y - 38.0 - i as f64 * 22.0;
                let row_rect = CGRect::new(16.0, ry - 4.0, w - 32.0, 19.0);
                let hovered = ui.hover_pos.map(|(hx, hy)| row_rect.contains(hx, hy)).unwrap_or(false);
                if hovered {
                    c.fill_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 4.0, pal.card_hover);
                }
                let tag = if f.is_locked { "LOCK" } else { f.category.as_str() };
                let col = sankey_tag_color(tag, pal);
                c.fill_circle(24.0, ry + 5.0, 2.8, col);
                c.draw_text(&trunc_label(&f.process, 12), 32.0, ry + 1.0, 9.4, true, pal.text_primary);
                c.draw_mono(&trunc_label(&f.short_name, 19), 114.0, ry + 1.2, 8.6, false, pal.text_secondary);
                let badge = if f.is_locked { "LOCK" } else { f.access.as_str() };
                c.draw_text_right(badge, w - 22.0, ry + 1.5, 8.2, true, true, col);
                hits.push(HitRegion {
                    rect: row_rect,
                    action: UiAction::CopyText(f.path.clone()),
                });
            }
        }
    } else {
        c.draw_text("Click ↻ Scan Now to inspect live ownership.", 22.0, y - 40.0, 9.6, false, pal.text_secondary);
    }

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts,
        width: w,
        height: h,
    })
}

// ---------------------------------------------------------------------------
// 5. SENSORS PANEL (Screenshot 6 Parity: 3 Large Rings CPU | GPU | FANS + Presets!)
// ---------------------------------------------------------------------------
fn render_sensors_panel(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    db: Option<&HistoryStore>,
    cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = PANEL_WIDTH;
    let rings_h = 98.0;
    let fans_h = if !snap.sensors.fans.is_empty() {
        26.0 + snap.sensors.fans.len() as f64 * 26.0 + 30.0
    } else {
        0.0
    };
    let pwr_n = snap.sensors.power_watts.len().min(4);
    let pwr_h = if pwr_n > 0 { 26.0 + pwr_n as f64 * 19.0 + 6.0 } else { 0.0 };
    let temp_n = match ui.sensor_tab {
        0 => snap.sensors.temperatures.len().clamp(1, 12),
        1 => snap.sensors.raw_temperatures.len().clamp(1, 10),
        _ => (snap.sensors.voltages.len() + snap.sensors.currents.len()).clamp(1, 8),
    };
    let temp_h = 30.0 + temp_n as f64 * 19.0 + 8.0;
    let hist_h = 74.0;
    let h = 12.0
        + rings_h
        + 8.0
        + hist_h
        + 8.0
        + if fans_h > 0.0 { fans_h + 8.0 } else { 0.0 }
        + if pwr_h > 0.0 { pwr_h + 8.0 } else { 0.0 }
        + temp_h
        + 12.0
        + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let mut flyouts = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    // 1. 3-Ring Hero Card: CPU ° | GPU ° | FANS % (Screenshot 6!)
    let sens_rings_rect = CGRect::new(10.0, y - rings_h, w - 20.0, rings_h);
    c.draw_glass_card(10.0, y - rings_h, w - 20.0, rings_h, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut hits, &mut flyouts, ui, pal, sens_rings_rect, DetailChartKind::SensorsTemp);
    let cpu_t = snap.sensors.cpu_temp_c.unwrap_or(35.0);
    let gpu_t = snap.sensors.gpu_temp_c.unwrap_or(cpu_t);
    let fan_pct = snap
        .sensors
        .fans
        .first()
        .map(|f| f.speed_pct())
        .unwrap_or(0.0);

    let r_cy = y - rings_h * 0.5;
    let trio = [
        ("CPU", cfg.format_temp_short(cpu_t), (cpu_t / 105.0).clamp(0.0, 1.0), pal.cpu_user),
        ("GPU", cfg.format_temp_short(gpu_t), (gpu_t / 105.0).clamp(0.0, 1.0), pal.cpu_sys),
        ("FANS", format!("{:.0}%", fan_pct.round()), fan_pct / 100.0, pal.accent),
    ];
    let slot = (w - 36.0) / 3.0;
    for (i, (lbl, val, frac, col)) in trio.iter().enumerate() {
        let cx = 18.0 + (i as f64 + 0.5) * slot;
        c.draw_ring_gauge(cx, r_cy, 34.0, 4.4, *frac, pal.well_bg, *col);
        c.draw_text_center(lbl, cx, r_cy + 9.0, 8.6, false, true, pal.text_secondary);
        c.draw_text_center(val, cx, r_cy - 10.0, 15.0, true, true, pal.text_primary);
    }
    draw_pill_button(
        &c,
        &mut hits,
        ui,
        pal,
        CGRect::new(w - 48.0, y - 22.0, 30.0, 16.0),
        if cfg.fahrenheit { "°F" } else { "°C" },
        true,
        UiAction::ToggleTempUnit,
    );
    y -= rings_h + 8.0;

    // 2. Temperature History Sparkline
    let sens_hist_rect = CGRect::new(10.0, y - hist_h, w - 20.0, hist_h);
    c.draw_glass_card(10.0, y - hist_h, w - 20.0, hist_h, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut hits, &mut flyouts, ui, pal, sens_hist_rect, DetailChartKind::SensorsTemp);
    c.draw_text("THERMAL", 22.0, y - 17.0, 9.5, true, pal.text_muted);
    draw_range_selector(&c, &mut hits, ui, pal, w - 20.0, y - 21.0);
    let series: Vec<f64> = if ui.history_range == HistoryRange::Live {
        hist.cpu_temp_c.iter().copied().collect()
    } else if let Some(store) = db {
        let s = store.query_temp_series(ui.history_range, snap.timestamp.timestamp(), 60);
        if s.is_empty() { hist.cpu_temp_c.iter().copied().collect() } else { s }
    } else {
        hist.cpu_temp_c.iter().copied().collect()
    };
    let hrect = CGRect::new(20.0, y - hist_h + 9.0, w - 40.0, 38.0);
    c.fill_rounded_rect(hrect.origin.x, hrect.origin.y, hrect.size.width, hrect.size.height, 4.0, pal.well_bg);
    c.draw_smooth_area_chart(hrect, &series, 105.0, pal.cpu_user, 0.35);
    draw_chart_hover_overlay(&c, ui, pal, hrect, &series, 105.0, pal.cpu_user, |v| cfg.format_temp(v));
    y -= hist_h + 8.0;

    // 3. Fans Card (+ Auto / Med / High / Max Presets!)
    if fans_h > 0.0 {
        c.draw_glass_card(10.0, y - fans_h, w - 20.0, fans_h, 10.0, pal.card_bg, pal.border, pal.specular);
        c.draw_text("FANS", 22.0, y - 17.0, 9.5, true, pal.text_muted);
        if let Some(st) = &ui.fan_status {
            c.draw_text_right(st, w - 22.0, y - 17.0, 8.6, false, true, pal.warn);
        }
        for (i, fan) in snap.sensors.fans.iter().enumerate() {
            let fy = y - 36.0 - i as f64 * 26.0;
            let f_pct = fan.speed_pct();
            let skey = format!("fan:{}", fan.label);
            let svals = hist.sensor_values(&skey);
            let row_rect = CGRect::new(16.0, fy - 10.0, w - 32.0, 24.0);
            let is_sel = ui.selected_sensor_key.as_deref() == Some(skey.as_str())
                && ui.active_flyout == Some(DetailChartKind::SensorMetric);
            if is_sel || hovered(ui, row_rect) {
                c.fill_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 5.0, if is_sel { pal.pill_active.with_alpha(0.32) } else { pal.card_hover });
            }
            hits.push(HitRegion {
                rect: row_rect,
                action: UiAction::SelectSensorMetric(skey, fan.label.clone()),
            });
            c.draw_text(&fan.label, 22.0, fy + 2.0, 10.5, false, pal.text_primary);
            draw_inline_sensor_spark(&c, pal, CGRect::new(w - 150.0, fy + 1.0, 44.0, 11.0), &svals, fan.max_rpm.max(1000.0), pal.accent);
            c.draw_text_right(&format!("{:.0} rpm", fan.actual_rpm), w - 42.0, fy + 2.0, 10.2, true, true, pal.text_primary);
            c.draw_ring_gauge(w - 28.0, fy + 5.5, 5.8, 1.8, f_pct / 100.0, pal.well_bg, pal.accent);
            c.draw_segmented_bar(22.0, fy - 8.0, w - 44.0, 5.5, pal.well_bg, &[(f_pct / 100.0, pal.accent)]);
        }
        let py = y - fans_h + 8.0;
        let presets = [("Auto", "auto"), ("Med", "med"), ("High", "high"), ("Max", "max")];
        let pw = (w - 44.0 - 15.0) / 4.0;
        for (pi, (lbl, key)) in presets.iter().enumerate() {
            draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(22.0 + pi as f64 * (pw + 5.0), py, pw, 18.0), lbl, false, UiAction::SetFanPreset(key));
        }
        y -= fans_h + 8.0;
    }

    // 4. Power Consumption Card
    if pwr_h > 0.0 {
        c.draw_glass_card(10.0, y - pwr_h, w - 20.0, pwr_h, 10.0, pal.card_bg, pal.border, pal.specular);
        c.draw_text("POWER", 22.0, y - 17.0, 9.5, true, pal.text_muted);
        for (i, p) in snap.sensors.power_watts.iter().take(pwr_n).enumerate() {
            let py = y - 34.0 - i as f64 * 19.0;
            let skey = format!("pwr:{}", p.label);
            let svals = hist.sensor_values(&skey);
            let max_w = svals.iter().copied().fold(p.value.max(10.0), f64::max) * 1.15;
            let row_rect = CGRect::new(16.0, py - 3.0, w - 32.0, 17.5);
            let is_sel = ui.selected_sensor_key.as_deref() == Some(skey.as_str())
                && ui.active_flyout == Some(DetailChartKind::SensorMetric);
            if is_sel || hovered(ui, row_rect) {
                c.fill_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 5.0, if is_sel { pal.pill_active.with_alpha(0.32) } else { pal.card_hover });
            }
            hits.push(HitRegion {
                rect: row_rect,
                action: UiAction::SelectSensorMetric(skey, p.label.clone()),
            });
            c.draw_text(&p.label, 22.0, py, 10.4, false, pal.text_secondary);
            draw_inline_sensor_spark(&c, pal, CGRect::new(w - 134.0, py + 0.5, 52.0, 11.0), &svals, max_w, pal.warn);
            c.draw_text_right(&format!("{:.1} W", p.value), w - 22.0, py, 10.2, true, true, pal.text_primary);
        }
        y -= pwr_h + 8.0;
    }

    // 5. Temperatures (Curated Clean Names + Mini Thermal Rings!) / Raw / Voltage-Current Tabs
    c.draw_glass_card(10.0, y - temp_h, w - 20.0, temp_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text(
        match ui.sensor_tab {
            0 => "TEMPERATURE",
            1 => "ALL SENSORS",
            _ => "VOLTAGE & CURRENT",
        },
        22.0,
        y - 17.0,
        9.5,
        true,
        pal.text_muted,
    );
    draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 196.0, y - 22.0, 42.0, 16.5), "Temps", ui.sensor_tab == 0, UiAction::SelectSensorTab(0));
    draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 150.0, y - 22.0, 34.0, 16.5), "All", ui.sensor_tab == 1, UiAction::SelectSensorTab(1));
    draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 112.0, y - 22.0, 38.0, 16.5), "V / A", ui.sensor_tab == 2, UiAction::SelectSensorTab(2));
    draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 70.0, y - 22.0, 50.0, 16.5), "Devices", false, UiAction::OpenDevicesPanel);

    if ui.sensor_tab == 2 {
        let mut vi: Vec<(String, String, String, f64)> = snap
            .sensors
            .voltages
            .iter()
            .map(|v| (format!("volt:{}", v.label), v.label.clone(), format!("{:.2} V", v.value), v.value))
            .collect();
        vi.extend(
            snap.sensors
                .currents
                .iter()
                .map(|cu| (format!("curr:{}", cu.label), cu.label.clone(), format!("{:.2} A", cu.value), cu.value)),
        );
        if vi.is_empty() {
            c.draw_text("No voltage/current rails exposed on this Mac.", 22.0, y - 38.0, 10.0, false, pal.text_secondary);
        } else {
            for (i, (skey, lbl, val, raw_v)) in vi.iter().take(temp_n).enumerate() {
                let ty = y - 40.0 - i as f64 * 19.0;
                let svals = hist.sensor_values(skey);
                let max_v = svals.iter().copied().fold(raw_v.abs().max(1.0), f64::max) * 1.15;
                let row_rect = CGRect::new(16.0, ty - 3.0, w - 32.0, 17.5);
                let is_sel = ui.selected_sensor_key.as_deref() == Some(skey.as_str())
                    && ui.active_flyout == Some(DetailChartKind::SensorMetric);
                if is_sel || hovered(ui, row_rect) {
                    c.fill_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 5.0, if is_sel { pal.pill_active.with_alpha(0.32) } else { pal.card_hover });
                }
                hits.push(HitRegion {
                    rect: row_rect,
                    action: UiAction::SelectSensorMetric(skey.clone(), lbl.clone()),
                });
                c.draw_text(&lbl.chars().take(21).collect::<String>(), 22.0, ty, 10.2, false, pal.text_secondary);
                draw_inline_sensor_spark(&c, pal, CGRect::new(w - 134.0, ty + 0.5, 52.0, 11.0), &svals, max_v, pal.accent);
                c.draw_text_right(val, w - 22.0, ty, 10.0, true, true, pal.text_primary);
            }
        }
    } else {
        let is_raw = ui.sensor_tab == 1 && !snap.sensors.raw_temperatures.is_empty();
        let list = if is_raw {
            &snap.sensors.raw_temperatures
        } else {
            &snap.sensors.temperatures
        };
        let prefix = if is_raw { "raw" } else { "temp" };
        for (i, t) in list.iter().take(temp_n).enumerate() {
            let ty = y - 40.0 - i as f64 * 19.0;
            let skey = format!("{prefix}:{}", t.label);
            let svals = hist.sensor_values(&skey);
            let row_rect = CGRect::new(16.0, ty - 3.0, w - 32.0, 17.5);
            let is_sel = ui.selected_sensor_key.as_deref() == Some(skey.as_str())
                && ui.active_flyout == Some(DetailChartKind::SensorMetric);
            if is_sel || hovered(ui, row_rect) {
                c.fill_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 5.0, if is_sel { pal.pill_active.with_alpha(0.32) } else { pal.card_hover });
            }
            hits.push(HitRegion {
                rect: row_rect,
                action: UiAction::SelectSensorMetric(skey, t.label.clone()),
            });
            let disp = if t.label.chars().count() > 21 {
                format!("{}…", t.label.chars().take(20).collect::<String>())
            } else {
                t.label.clone()
            };
            let frac = ((t.value - 20.0) / 80.0).clamp(0.08, 1.0);
            let ring_col = if t.value >= 85.0 {
                pal.crit
            } else if t.value >= 65.0 {
                pal.warn
            } else {
                pal.cpu_user
            };
            c.draw_text(&disp, 22.0, ty, 10.4, false, pal.text_primary);
            draw_inline_sensor_spark(&c, pal, CGRect::new(w - 134.0, ty + 0.5, 48.0, 11.0), &svals, 105.0, ring_col);
            c.draw_text_right(&cfg.format_temp_short(t.value), w - 42.0, ty, 10.2, true, true, pal.text_primary);
            c.draw_ring_gauge(w - 28.0, ty + 3.5, 5.8, 1.8, frac, pal.well_bg, ring_col);
        }
    }

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts,
        width: w,
        height: h,
    })
}

// ---------------------------------------------------------------------------
// 6. POWER / BATTERY PANEL (Screenshot 7 Parity: Dual Rings + Bluetooth Bars + Energy Procs!)
// ---------------------------------------------------------------------------
fn render_battery_panel(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    db: Option<&HistoryStore>,
    cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = PANEL_WIDTH;
    let b = &snap.battery;
    let rings_h = 114.0;
    let diag_h = if b.present { 78.0 } else { 0.0 };
    let bt_n = snap.bluetooth.len().min(4);
    let bt_h = if bt_n > 0 { 10.0 + bt_n as f64 * 32.0 + 4.0 } else { 0.0 };
    let hist_h = 78.0;
    let proc_n = snap.processes.top_energy.len().min(cfg.process_count.clamp(2, 5));
    let proc_h = 26.0 + proc_n.max(1) as f64 * 20.0 + 6.0;
    let h = 12.0
        + rings_h
        + 8.0
        + if diag_h > 0.0 { diag_h + 8.0 } else { 0.0 }
        + if bt_h > 0.0 { bt_h + 8.0 } else { 0.0 }
        + hist_h
        + 8.0
        + proc_h
        + 12.0
        + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let mut flyouts = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    // 1. Dual Large Rings: BATTERY % (blue) | HEALTH % (pink) — or AC / WATTS on desktop! (Screenshot 7!)
    c.draw_glass_card(10.0, y - rings_h, w - 20.0, rings_h, 10.0, pal.card_bg, pal.border, pal.specular);
    let r_cy = y - 56.0;
    let (l_val, l_lbl, l_frac) = if b.present {
        (format!("{:.0}%", b.percentage.round()), "BATTERY", b.percentage / 100.0)
    } else {
        ("AC".into(), "POWER", 1.0)
    };
    let (r_val, r_lbl, r_frac) = if b.present {
        let hp = b.health_pct.unwrap_or(100.0);
        (format!("{:.0}%", hp.round()), "HEALTH", hp / 100.0)
    } else {
        let pw = snap.sensors.total_power_watts.unwrap_or(0.0);
        (format!("{:.0}W", pw.round()), "DRAW", (pw / 140.0).clamp(0.05, 1.0))
    };

    c.draw_ring_gauge(w * 0.28, r_cy, 38.0, 5.2, l_frac, pal.well_bg, pal.cpu_user);
    c.draw_text_center(&l_val, w * 0.28, r_cy + 1.0, 16.5, true, true, pal.text_primary);
    c.draw_text_center(l_lbl, w * 0.28, r_cy - 13.5, 8.2, false, true, pal.text_secondary);

    c.draw_ring_gauge(w * 0.72, r_cy, 38.0, 5.2, r_frac, pal.well_bg, pal.cpu_sys);
    c.draw_text_center(&r_val, w * 0.72, r_cy + 1.0, 16.5, true, true, pal.text_primary);
    c.draw_text_center(r_lbl, w * 0.72, r_cy - 13.5, 8.2, false, true, pal.text_secondary);

    // Bottom info line inside hero
    let mode_txt = if b.low_power_mode { "Low Power Mode" } else { "Standard Power" };
    let sub = if b.present {
        format!(
            "{} · {} cycles · {}",
            b.time_remaining_mins.map(format_minutes).unwrap_or_else(|| b.power_source.clone()),
            b.cycle_count.unwrap_or(0),
            mode_txt
        )
    } else {
        format!(
            "Desktop AC · DC In {} · {mode_txt}",
            snap.sensors.power_watts.iter().find(|p| p.key == "PDTR").map(|p| format!("{:.1}W", p.value)).unwrap_or_else(|| "—".into())
        )
    };
    c.draw_text_center(&sub, w * 0.5, y - rings_h + 7.0, 9.0, false, false, pal.text_secondary);
    y -= rings_h + 8.0;

    // 1b. Battery Health & Cell Diagnostics Card
    if diag_h > 0.0 {
        c.draw_glass_card(10.0, y - diag_h, w - 20.0, diag_h, 10.0, pal.card_bg, pal.border, pal.specular);
        c.draw_text("BATTERY HEALTH & CELLS", 22.0, y - 16.5, 9.2, true, pal.text_muted);
        c.draw_text_right(ostat_core::EDITION_NAME, w - 22.0, y - 16.5, 8.4, true, true, pal.accent);
        let cap_str = match (b.max_capacity_mah, b.design_capacity_mah) {
            (Some(mx), Some(ds)) => format!("{mx} / {ds} mAh"),
            (Some(mx), None) => format!("{mx} mAh"),
            _ => "—".into(),
        };
        c.draw_text("Capacity (Max / Design)", 22.0, y - 34.0, 9.4, false, pal.text_secondary);
        c.draw_text_right(&cap_str, w - 22.0, y - 34.0, 9.4, true, true, pal.text_primary);
        let cyc_str = format!(
            "{} cycles · {}",
            b.cycle_count.map(|c| c.to_string()).unwrap_or_else(|| "—".into()),
            b.temperature_c.map(|t| cfg.format_temp_short(t)).unwrap_or_else(|| "—".into())
        );
        c.draw_text("Cycles & Cell Temp", 22.0, y - 51.0, 9.4, false, pal.text_secondary);
        c.draw_text_right(&cyc_str, w - 22.0, y - 51.0, 9.4, true, false, pal.text_primary);
        let elec = format!(
            "{} · {} · {}",
            b.voltage_v.map(|v| format!("{v:.2}V")).unwrap_or_else(|| "—".into()),
            b.power_watts.map(|w| format!("{w:+.1}W")).unwrap_or_else(|| "—".into()),
            b.adapter_watts.map(|aw| format!("{aw}W AC")).unwrap_or_else(|| b.power_source.clone())
        );
        c.draw_text("Electrical", 22.0, y - 68.0, 9.4, false, pal.text_secondary);
        c.draw_text_right(&elec, w - 22.0, y - 68.0, 9.0, true, false, pal.text_secondary);
        y -= diag_h + 8.0;
    }

    // 2. Full-Width Bluetooth Peripheral Bars (Screenshot 7: KEYBOARD 100%, TRACKPAD 63%!)
    if bt_h > 0.0 {
        c.draw_glass_card(10.0, y - bt_h, w - 20.0, bt_h, 10.0, pal.card_bg, pal.border, pal.specular);
        for (i, dev) in snap.bluetooth.iter().take(bt_n).enumerate() {
            let dy = y - 18.0 - i as f64 * 32.0;
            c.draw_text(&dev.name.to_uppercase().chars().take(26).collect::<String>(), 22.0, dy, 9.4, true, pal.text_muted);
            c.draw_text_right(&format!("{}%", dev.battery_pct), w - 22.0, dy, 10.2, true, true, pal.text_primary);
            let col = if dev.battery_pct <= 20 { pal.crit } else { pal.cpu_user };
            c.draw_segmented_bar(22.0, dy - 12.0, w - 44.0, 6.5, pal.well_bg, &[(dev.battery_pct as f64 / 100.0, col)]);
        }
        y -= bt_h + 8.0;
    }

    // 3. History Chart
    let bat_hist_rect = CGRect::new(10.0, y - hist_h, w - 20.0, hist_h);
    c.draw_glass_card(10.0, y - hist_h, w - 20.0, hist_h, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut hits, &mut flyouts, ui, pal, bat_hist_rect, DetailChartKind::BatteryLevel);
    c.draw_text(if b.present { "BATTERY" } else { "POWER" }, 22.0, y - 17.0, 9.5, true, pal.text_muted);
    draw_range_selector(&c, &mut hits, ui, pal, w - 20.0, y - 21.0);
    let series: Vec<f64> = if b.present {
        if ui.history_range == HistoryRange::Live {
            hist.battery_pct.iter().copied().collect()
        } else if let Some(store) = db {
            store.query_battery_series(ui.history_range, snap.timestamp.timestamp(), 60)
        } else {
            hist.battery_pct.iter().copied().collect()
        }
    } else {
        hist.cpu.iter().map(|&(u, s)| u + s).collect()
    };
    let hrect = CGRect::new(20.0, y - hist_h + 9.0, w - 40.0, 40.0);
    c.fill_rounded_rect(hrect.origin.x, hrect.origin.y, hrect.size.width, hrect.size.height, 4.0, pal.well_bg);
    c.draw_smooth_area_chart(hrect, &series, 100.0, pal.cpu_user, 0.35);
    y -= hist_h + 8.0;

    // 4. Using Significant Energy / Processes
    let max_e = snap.processes.top_energy.first().map(|p| p.cpu_pct.max(10.0)).unwrap_or(10.0);
    let rows: Vec<_> = snap
        .processes
        .top_energy
        .iter()
        .take(proc_n)
        .map(|p| (p.pid, p.name.clone(), format!("{:4.1}% · {:.0}w/s", p.cpu_pct, p.idle_wakeups_per_sec), p.cpu_pct / max_e, pal.good))
        .collect();
    draw_process_card(&c, &mut hits, ui, pal, 10.0, y, w - 20.0, "USING SIGNIFICANT ENERGY", &rows);

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    for f in &flyouts {
        draw_measure_hover_tooltip(&c, ui, pal, snap, hist, cfg, f.rect, f.kind);
    }
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts,
        width: w,
        height: h,
    })
}

// ---------------------------------------------------------------------------
// 7. TIME PANEL (Screenshot 8 Parity: Compact/Monthly Calendar + Events + Large World Clocks!)
// ---------------------------------------------------------------------------
fn render_time_panel(
    _snap: &TelemetrySnapshot,
    cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = PANEL_WIDTH;
    let now = Local::now();
    let cal_h = if cfg.compact_calendar { 82.0 } else { 184.0 };
    let events_h = 34.0;
    let cities: Vec<_> = cfg.world_clocks.iter().filter(|c| c.enabled).take(5).collect();
    let cities_h = 12.0 + cities.len().max(1) as f64 * 42.0;
    let h = 12.0 + cal_h + 8.0 + events_h + 8.0 + cities_h + 12.0 + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    // 1. Calendar Card (Screenshot 8!)
    c.draw_glass_card(10.0, y - cal_h, w - 20.0, cal_h, 10.0, pal.card_bg, pal.border, pal.specular);
    let base_year = now.year();
    let base_month = now.month() as i32 - 1 + ui.calendar_month_offset;
    let disp_year = base_year + base_month.div_euclid(12);
    let disp_month = (base_month.rem_euclid(12) + 1) as u32;
    let first_day = NaiveDate::from_ymd_opt(disp_year, disp_month, 1).unwrap_or_else(|| now.date_naive());
    let today = now.date_naive();

    draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(20.0, y - 24.0, 32.0, 17.0), if cfg.compact_calendar { "Mo" } else { "Wk" }, false, UiAction::ToggleCompactCalendar);
    c.draw_text_center(&first_day.format("%B %Y").to_string().to_uppercase(), w * 0.5, y - 20.0, 10.5, false, true, pal.text_primary);
    draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 72.0, y - 24.0, 22.0, 17.0), "‹", false, UiAction::CalendarPrevMonth);
    draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 46.0, y - 24.0, 22.0, 17.0), "›", false, UiAction::CalendarNextMonth);

    let cell_w = (w - 40.0) / 7.0;
    if cfg.compact_calendar {
        // 7-day rolling strip starting from today (exact Screenshot 8 style!)
        for col in 0..7 {
            let d = today + Duration::days(col as i64);
            let cx = 20.0 + (col as f64 + 0.5) * cell_w;
            c.draw_text_center(&d.format("%a").to_string().to_uppercase(), cx, y - 42.0, 8.8, false, true, pal.text_secondary);
            if col == 0 {
                c.fill_rounded_rect(cx - 16.0, y - 72.0, 32.0, 24.0, 6.0, pal.pill_active);
                c.stroke_rounded_rect(cx - 16.0, y - 72.0, 32.0, 24.0, 6.0, 1.0, pal.accent);
            }
            c.draw_text_center(&d.day().to_string(), cx, y - 64.0, 11.5, true, col == 0, pal.text_primary);
        }
    } else {
        let weekdays = ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"];
        for (i, wd) in weekdays.iter().enumerate() {
            let cx = 20.0 + (i as f64 + 0.5) * cell_w;
            c.draw_text_center(wd, cx, y - 41.0, 8.4, false, true, pal.text_secondary);
        }
        let start_col = first_day.weekday().num_days_from_monday() as i32;
        let grid_start = first_day - Duration::days(start_col as i64);
        for row in 0..6 {
            for col in 0..7 {
                let d = grid_start + Duration::days((row * 7 + col) as i64);
                let cx = 20.0 + (col as f64 + 0.5) * cell_w;
                let cy = y - 61.0 - row as f64 * 20.5;
                let in_month = d.month() == disp_month;
                let is_today = d == today;
                if is_today {
                    c.fill_rounded_rect(cx - 13.0, cy - 4.5, 26.0, 18.0, 5.0, pal.pill_active);
                    c.stroke_rounded_rect(cx - 13.0, cy - 4.5, 26.0, 18.0, 5.0, 1.0, pal.accent);
                }
                let col_txt = if is_today {
                    pal.text_primary
                } else if !in_month {
                    pal.text_muted.with_alpha(0.36)
                } else {
                    pal.text_primary
                };
                c.draw_text_center(&d.day().to_string(), cx, cy, 10.2, true, is_today, col_txt);
            }
        }
    }
    y -= cal_h + 8.0;

    // 2. Events Status Card
    c.draw_glass_card(10.0, y - events_h, w - 20.0, events_h, 9.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("No upcoming events today", 22.0, y - 21.0, 10.5, false, pal.text_secondary);
    c.draw_text_right(&format!("Week {}", now.iso_week().week()), w - 22.0, y - 21.0, 9.5, true, false, pal.text_muted);
    y -= events_h + 8.0;

    // 3. Large Crisp World Clocks (Screenshot 8!)
    c.draw_glass_card(10.0, y - cities_h, w - 20.0, cities_h, 10.0, pal.card_bg, pal.border, pal.specular);
    let utc_now = Utc::now();
    let local_off_mins = now.offset().local_minus_utc() / 60;
    for (i, city) in cities.iter().enumerate() {
        let cy = y - 24.0 - i as f64 * 42.0;
        let offset = FixedOffset::east_opt(city.utc_offset_mins * 60).unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());
        let ct = utc_now.with_timezone(&offset);
        let diff_hrs = (city.utc_offset_mins - local_off_mins) as f64 / 60.0;
        let rel = if diff_hrs.abs() < 0.01 {
            "Same time".to_string()
        } else {
            format!("{:+.0} hours", diff_hrs)
        };
        c.draw_text(&city.name, 22.0, cy + 3.0, 11.5, true, pal.text_primary);
        c.draw_text(&rel, 22.0, cy - 12.0, 9.5, false, pal.text_secondary);
        c.draw_text_right(
            &ct.format("%l:%M %p").to_string().trim(),
            w - 22.0,
            cy - 4.0,
            17.5,
            false,
            false,
            pal.text_primary,
        );
    }

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts: Vec::new(),
        width: w,
        height: h,
    })
}

// ---------------------------------------------------------------------------
// 8. DEDICATED ASTRONOMY PANEL (Screenshot 9 Parity!)
// ---------------------------------------------------------------------------
fn render_astronomy_panel(
    snap: &TelemetrySnapshot,
    _cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = PANEL_WIDTH;
    let ast = &snap.astronomy;
    let tonight_h = 66.0;
    let night_h = 48.0;
    let map_h = 114.0;
    let hourly_h = 56.0;
    let banner_h = 64.0;
    let h = 12.0 + tonight_h + 8.0 + night_h + 8.0 + map_h + 8.0 + hourly_h + 8.0 + banner_h + 12.0 + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    // 1. Tonight Card (Seeing + Transparency + Shaded Moon Disc — Screenshot 9!)
    c.draw_glass_card(10.0, y - tonight_h, w - 20.0, tonight_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.fill_circle(26.0, y - 18.0, 4.5, pal.good);
    c.draw_text_semibold("Tonight", 36.0, y - 22.0, 12.0, pal.text_primary);
    c.draw_text(&format!("Seeing {} / 100", ast.seeing_score), 22.0, y - 40.0, 10.5, false, pal.text_secondary);
    c.draw_text(
        &format!("Transparency {}", ast.transparency_label),
        22.0,
        y - 56.0,
        10.5,
        false,
        pal.text_secondary,
    );
    c.draw_moon_phase(w - 46.0, y - tonight_h * 0.5, 22.0, ast.moon_phase, pal.moon, pal.well_bg);
    y -= tonight_h + 8.0;

    // 2. Night / Darkness Window Card (Screenshot 9!)
    c.draw_glass_card(10.0, y - night_h, w - 20.0, night_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text(
        &format!(
            "Night  {} – {}",
            ast.astro_dusk.as_deref().unwrap_or("—"),
            ast.astro_dawn.as_deref().unwrap_or("—")
        ),
        22.0,
        y - 19.0,
        10.8,
        true,
        pal.text_primary,
    );
    c.draw_text(
        &format!("Darkness  {} · Sunrise {} / Sunset {}", ast.darkness_str, ast.sunrise.as_deref().unwrap_or("—"), ast.sunset.as_deref().unwrap_or("—")),
        22.0,
        y - 37.0,
        9.4,
        false,
        pal.text_secondary,
    );
    y -= night_h + 8.0;

    // 3. Vibrant Blue/Night Sky Altitude Map (Screenshot 9!)
    let mx = 10.0;
    let my = y - map_h;
    let mw = w - 20.0;
    // Daylight sapphire blue backdrop + dark central night band
    c.fill_rounded_rect(mx, my, mw, map_h, 10.0, Rgba(0.32, 0.45, 0.90, 0.92));
    c.fill_rect(mx + mw * 0.34, my + 22.0, mw * 0.28, map_h - 22.0, Rgba(0.08, 0.08, 0.16, 0.88));
    // Bottom info bar tint
    c.fill_rounded_rect(mx, my, mw, 22.0, 6.0, Rgba(0.10, 0.13, 0.24, 0.72));

    // White horizon line & vertical current-time hairline
    let horizon_y = my + 22.0 + (map_h - 22.0) * 0.48;
    c.line(mx, horizon_y, mx + mw, horizon_y, 0.85, Rgba(1.0, 1.0, 1.0, 0.65));
    let now = Local::now();
    let frac_day = (now.hour() as f64 * 60.0 + now.minute() as f64) / 1440.0;
    let cur_x = mx + frac_day * mw;
    c.line(cur_x, my + 22.0, cur_x, my + map_h, 0.85, Rgba(1.0, 1.0, 1.0, 0.65));

    // Sinusoidal lunar altitude curve
    let curve_rect = CGRect::new(mx + 2.0, my + 24.0, mw - 4.0, map_h - 28.0);
    let shifted: Vec<f64> = ast.moon_curve_24h.iter().map(|&d| (d + 55.0).clamp(0.0, 130.0)).collect();
    c.draw_smooth_area_chart(curve_rect, &shifted, 130.0, Rgba(0.92, 0.95, 1.0, 0.88), 0.10);
    // Glowing moon orb on curve
    let orb_y = curve_rect.origin.y + ((ast.moon_altitude_deg + 55.0).clamp(0.0, 130.0) / 130.0) * curve_rect.size.height;
    c.draw_moon_phase(cur_x, orb_y, 6.5, ast.moon_phase, pal.moon, Rgba(0.12, 0.14, 0.22, 0.95));

    c.draw_text(&now.format("%l:%M %p").to_string().trim(), mx + 10.0, my + 6.5, 9.8, true, Rgba(1.0, 1.0, 1.0, 0.95));
    c.draw_text_right(
        &format!("Alt {:.0}°   Az {:.0}°", ast.moon_altitude_deg, ast.moon_azimuth_deg),
        mx + mw - 10.0,
        my + 6.5,
        9.8,
        true,
        true,
        Rgba(1.0, 1.0, 1.0, 0.95),
    );
    c.stroke_rounded_rect(mx, my, mw, map_h, 10.0, 0.8, pal.border);
    y -= map_h + 8.0;

    // 4. Hourly Stargazing Conditions Strip (7PM .. 1AM — Screenshot 9!)
    c.draw_glass_card(10.0, y - hourly_h, w - 20.0, hourly_h, 10.0, pal.card_bg, pal.border, pal.specular);
    let hrs = ["7PM", "8PM", "9PM", "10PM", "11PM", "12AM", "1AM"];
    let hw = (w - 32.0) / hrs.len() as f64;
    for (i, hlbl) in hrs.iter().enumerate() {
        let cx = 16.0 + (i as f64 + 0.5) * hw;
        c.draw_text_center(hlbl, cx, y - 16.0, 8.8, false, true, pal.text_primary);
        let precip = snap.weather.hourly.get(i).map(|x| x.precip_prob).unwrap_or(0);
        let bar_col = if precip >= 50 {
            pal.crit
        } else if precip >= 20 {
            pal.warn
        } else {
            pal.good
        };
        c.fill_rounded_rect(cx - 11.0, y - 27.0, 22.0, 4.0, 2.0, bar_col);
        let code = snap.weather.hourly.get(i).map(|x| x.wmo_code).unwrap_or(0);
        if code <= 1 {
            c.draw_moon_phase(cx, y - 42.0, 5.5, ast.moon_phase, pal.moon, pal.well_bg);
        } else {
            c.draw_weather_icon(cx, y - 42.0, 11.0, code, false, pal.sun, pal.text_primary, pal.accent);
        }
    }
    y -= hourly_h + 8.0;

    // 5. Procedural Deep-Space Nebula Banner (Screenshot 9!)
    c.draw_nebula_banner(
        CGRect::new(10.0, y - banner_h, w - 20.0, banner_h),
        &format!("{} · {:.0}% Illuminated", ast.moon_phase_name, ast.moon_illumination_pct),
    );

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts: Vec::new(),
        width: w,
        height: h,
    })
}

// ---------------------------------------------------------------------------
// 9. WEATHER PANEL
// ---------------------------------------------------------------------------
fn render_weather_panel(
    snap: &TelemetrySnapshot,
    cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = PANEL_WIDTH;
    let wx = &snap.weather;
    let daily_n = wx.daily.len().min(7);
    let daily_h = if daily_n > 0 { 26.0 + daily_n as f64 * 22.0 + 8.0 } else { 44.0 };
    let h = 12.0 + 88.0 + 8.0 + 48.0 + 8.0 + 84.0 + 8.0 + daily_h + 12.0 + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    let hero_h = 88.0;
    c.draw_glass_card(10.0, y - hero_h, w - 20.0, hero_h, 10.0, pal.card_bg, pal.border, pal.specular);
    if wx.available {
        c.draw_weather_icon(46.0, y - 44.0, 34.0, wx.wmo_code, wx.is_day, pal.sun, pal.text_primary, pal.accent);
        c.draw_mono(&cfg.format_temp(wx.temp_c), 80.0, y - 38.0, 23.0, true, pal.text_primary);
        c.draw_text(&wx.condition, 80.0, y - 56.0, 11.2, true, pal.text_secondary);
        c.draw_text(&format!("{} · Feels {}", wx.location_name, cfg.format_temp(wx.feels_like_c)), 80.0, y - 73.0, 9.6, false, pal.text_muted);
        c.draw_text_right(&format!("H {}  L {}", cfg.format_temp_short(wx.high_c), cfg.format_temp_short(wx.low_c)), w - 22.0, y - 24.0, 10.2, true, true, pal.text_secondary);
    } else {
        c.draw_text_semibold("Fetching Live Weather…", 22.0, y - 34.0, 13.0, pal.text_primary);
        c.draw_text("Open-Meteo live forecast updates automatically.", 22.0, y - 54.0, 10.0, false, pal.text_muted);
    }
    draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 54.0, y - 74.0, 34.0, 18.0), if cfg.fahrenheit { "°F" } else { "°C" }, true, UiAction::ToggleTempUnit);
    y -= hero_h + 8.0;

    let m_h = 48.0;
    c.draw_glass_card(10.0, y - m_h, w - 20.0, m_h, 10.0, pal.card_bg, pal.border, pal.specular);
    let cols = [
        ("HUMIDITY", format!("{}%", wx.humidity_pct)),
        ("WIND", format!("{:.0} km/h", wx.wind_kmh)),
        ("UV INDEX", format!("{:.1}", wx.uv_index)),
        ("PRESSURE", format!("{:.0} hPa", wx.pressure_hpa)),
    ];
    let cw = (w - 28.0) / 4.0;
    for (i, (lbl, val)) in cols.iter().enumerate() {
        let cx = 14.0 + (i as f64 + 0.5) * cw;
        c.draw_text_center(lbl, cx, y - 17.0, 8.0, false, true, pal.text_muted);
        c.draw_text_center(val, cx, y - 35.0, 10.0, true, true, pal.text_primary);
    }
    y -= m_h + 8.0;

    let hr_h = 84.0;
    c.draw_glass_card(10.0, y - hr_h, w - 20.0, hr_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("HOURLY FORECAST", 22.0, y - 17.0, 9.5, true, pal.text_muted);
    let hrs: Vec<_> = wx.hourly.iter().take(6).collect();
    if !hrs.is_empty() {
        let hw = (w - 32.0) / hrs.len() as f64;
        for (i, hitem) in hrs.iter().enumerate() {
            let cx = 16.0 + (i as f64 + 0.5) * hw;
            c.draw_text_center(&hitem.hour_label, cx, y - 33.0, 8.6, true, false, pal.text_secondary);
            c.draw_weather_icon(cx, y - 48.0, 13.5, hitem.wmo_code, true, pal.sun, pal.text_primary, pal.accent);
            c.draw_text_center(&cfg.format_temp_short(hitem.temp_c), cx, y - 67.0, 10.0, true, true, pal.text_primary);
            if hitem.precip_prob > 0 {
                c.draw_text_center(&format!("{}%", hitem.precip_prob), cx, y - 78.0, 8.0, true, false, pal.accent);
            }
        }
    }
    y -= hr_h + 8.0;

    c.draw_glass_card(10.0, y - daily_h, w - 20.0, daily_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("7-DAY FORECAST", 22.0, y - 17.0, 9.5, true, pal.text_muted);
    let week_min = wx.daily.iter().map(|d| d.temp_min_c).fold(f64::INFINITY, f64::min);
    let week_max = wx.daily.iter().map(|d| d.temp_max_c).fold(f64::NEG_INFINITY, f64::max);
    let span = (week_max - week_min).max(1.0);
    for (i, d) in wx.daily.iter().take(7).enumerate() {
        let dy = y - 37.0 - i as f64 * 22.0;
        c.draw_text(&d.day_label, 22.0, dy, 10.5, i == 0, pal.text_primary);
        c.draw_weather_icon(90.0, dy + 4.0, 12.0, d.wmo_code, true, pal.sun, pal.text_primary, pal.accent);
        if d.precip_prob > 5 {
            c.draw_mono(&format!("{:>2}%", d.precip_prob), 106.0, dy, 8.5, false, pal.accent);
        }
        c.draw_mono(&cfg.format_temp_short(d.temp_min_c), 142.0, dy, 9.5, false, pal.text_secondary);
        let bx = 174.0;
        let bw = 102.0;
        c.fill_rounded_rect(bx, dy + 2.0, bw, 5.5, 3.0, pal.well_bg);
        let lo_f = ((d.temp_min_c - week_min) / span).clamp(0.0, 1.0);
        let hi_f = ((d.temp_max_c - week_min) / span).clamp(lo_f + 0.08, 1.0);
        c.fill_rounded_gradient_h(bx + lo_f * bw, dy + 2.0, ((hi_f - lo_f) * bw).max(6.0), 5.5, 3.0, pal.accent, pal.sun);
        c.draw_text_right(&cfg.format_temp_short(d.temp_max_c), w - 22.0, dy, 9.8, true, true, pal.text_primary);
    }

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts: Vec::new(),
        width: w,
        height: h,
    })
}

// ---------------------------------------------------------------------------
// 10. COMBINED UNIFIED DASHBOARD PANEL (Screenshot 10 Parity!)
// ---------------------------------------------------------------------------
fn render_combined_panel(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    _db: Option<&HistoryStore>,
    cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = PANEL_WIDTH;
    let has = |k: &str| cfg.combined_sections.iter().any(|s| s == k);
    let ins = &snap.insights;
    let ins_rows = ins.findings.len().min(2);
    let ins_h = 48.0 + ins_rows as f64 * 17.0;
    let mut total_h = 12.0 + ins_h + 8.0;
    if has("cpu") { total_h += 90.0 + 8.0; }
    if has("memory") { total_h += 102.0 + 8.0; }
    if has("disks") { total_h += 44.0 + 8.0; }
    if has("network") { total_h += 104.0 + 8.0; }
    if has("sensors") { total_h += 88.0 + 8.0; }
    if has("battery") { total_h += 36.0 + 8.0; }
    total_h += 42.0;

    let c = Canvas::new(w, total_h, 2.0)?;
    let mut hits = Vec::new();
    let mut flyouts = Vec::new();
    draw_panel_shell(&c, pal, w, total_h);
    let mut y = total_h - 12.0;

    // 0. SYSTEM HEALTH & INSIGHTS Card
    c.draw_glass_card(10.0, y - ins_h, w - 20.0, ins_h, 10.0, pal.card_bg, pal.border, pal.specular);
    let hcol = if ins.health_score >= 80 {
        pal.good
    } else if ins.health_score >= 58 {
        pal.warn
    } else {
        pal.crit
    };
    let r_cy = y - 24.0;
    c.draw_ring_gauge(34.0, r_cy, 15.0, 3.0, ins.health_score as f64 / 100.0, pal.well_bg, hcol);
    c.draw_text_center(&format!("{}", ins.health_score), 34.0, r_cy - 3.5, 9.6, true, true, pal.text_primary);
    c.draw_text("SYSTEM INSIGHTS", 58.0, y - 18.0, 9.6, true, pal.text_muted);
    c.draw_text_right(&ins.grade, w - 22.0, y - 18.0, 10.2, false, true, hcol);
    c.draw_text(
        &format!("Constraint: {}", ins.bottleneck),
        58.0,
        y - 33.0,
        9.6,
        false,
        pal.text_secondary,
    );
    for (idx, f) in ins.findings.iter().take(2).enumerate() {
        let fy = y - 50.0 - idx as f64 * 17.0;
        let fcol = match f.severity {
            ostat_core::insights::InsightSeverity::Critical => pal.crit,
            ostat_core::insights::InsightSeverity::Warning => pal.warn,
            ostat_core::insights::InsightSeverity::Watch => pal.cpu_user,
            ostat_core::insights::InsightSeverity::Info => pal.good,
        };
        c.fill_circle(24.0, fy + 3.5, 3.0, fcol);
        let line = format!("{} — {}", f.title, f.detail);
        c.draw_text(
            &trunc_label(&line, 48),
            33.0,
            fy,
            8.7,
            false,
            pal.text_primary,
        );
    }
    y -= ins_h + 8.0;

    if has("cpu") {
        let ch = 90.0;
        let r = CGRect::new(10.0, y - ch, w - 20.0, ch);
        c.draw_glass_card(10.0, y - ch, w - 20.0, ch, 10.0, pal.card_bg, pal.border, pal.specular);
        register_chart_card(&c, &mut hits, &mut flyouts, ui, pal, r, DetailChartKind::CpuHistory);
        c.draw_text("CPU", 22.0, y - 17.0, 10.0, true, pal.text_muted);
        if let Some(t) = snap.sensors.cpu_temp_c {
            c.draw_text_right(&cfg.format_temp_short(t), w - 22.0, y - 17.0, 10.5, true, true, pal.text_primary);
        }
        let s: Vec<(f64, f64)> = hist.cpu.iter().copied().collect();
        let rect = CGRect::new(20.0, y - ch + 22.0, w - 40.0, 40.0);
        c.fill_rounded_rect(rect.origin.x, rect.origin.y, rect.size.width, rect.size.height, 4.0, pal.well_bg);
        c.draw_stacked_histogram(rect, &s, 56, pal.cpu_user, pal.cpu_sys);
        c.fill_circle(25.0, y - ch + 11.0, 3.2, pal.cpu_user);
        c.draw_text("User", 33.0, y - ch + 7.5, 9.8, false, pal.text_secondary);
        c.draw_mono(&format!("{:.0}%", snap.cpu.user_pct.round()), 130.0, y - ch + 7.5, 9.8, true, pal.text_primary);
        c.fill_circle(176.0, y - ch + 11.0, 3.2, pal.cpu_sys);
        c.draw_text("System", 184.0, y - ch + 7.5, 9.8, false, pal.text_secondary);
        c.draw_text_right(&format!("{:.0}%", snap.cpu.system_pct.round()), w - 22.0, y - ch + 7.5, 9.8, true, true, pal.text_primary);
        y -= ch + 8.0;
    }

    if has("memory") {
        let mh = 102.0;
        let m = &snap.memory;
        let r = CGRect::new(10.0, y - mh, w - 20.0, mh);
        c.draw_glass_card(10.0, y - mh, w - 20.0, mh, 10.0, pal.card_bg, pal.border, pal.specular);
        register_chart_card(&c, &mut hits, &mut flyouts, ui, pal, r, DetailChartKind::MemoryPressure);
        let cy = y - mh * 0.5;
        c.draw_ring_gauge(w * 0.28, cy, 36.0, 4.8, m.pressure_pct / 100.0, pal.well_bg, pal.cpu_user);
        c.draw_text_center(&format!("{:.0}%", m.pressure_pct.round()), w * 0.28, cy + 1.0, 15.0, true, true, pal.text_primary);
        c.draw_text_center("PRESSURE", w * 0.28, cy - 12.5, 7.8, false, true, pal.text_secondary);

        let t = m.total_bytes.max(1) as f64;
        c.draw_multi_segment_ring(
            w * 0.72,
            cy,
            36.0,
            4.8,
            pal.well_bg,
            &[
                (m.app_bytes as f64 / t, pal.mem_app),
                (m.wired_bytes as f64 / t, pal.mem_wired),
                (m.compressed_bytes as f64 / t, pal.mem_comp),
            ],
        );
        c.draw_text_center(&format!("{:.0}%", m.used_pct.round()), w * 0.72, cy + 1.0, 15.0, true, true, pal.text_primary);
        c.draw_text_center("MEMORY", w * 0.72, cy - 12.5, 7.8, false, true, pal.text_secondary);
        y -= mh + 8.0;
    }

    if has("disks") {
        let dh = 44.0;
        c.draw_glass_card(10.0, y - dh, w - 20.0, dh, 10.0, pal.card_bg, pal.border, pal.specular);
        if let Some(v) = snap.disks.volumes.first() {
            let cy = y - dh * 0.5;
            c.draw_ring_gauge(34.0, cy, 12.5, 2.2, v.used_pct / 100.0, pal.well_bg, pal.cpu_user);
            c.draw_text_center(&format!("{:.0}", v.used_pct.round()), 34.0, cy - 3.5, 8.6, true, true, pal.text_primary);
            c.draw_text(&v.name, 54.0, cy + 2.5, 11.0, true, pal.text_primary);
            c.draw_text(&format!("{} available", format_bytes(v.free_bytes)), 54.0, cy - 11.0, 9.4, false, pal.text_secondary);
            c.fill_circle(w - 26.0, cy + 5.0, 3.2, pal.disk_read);
            c.fill_circle(w - 26.0, cy - 5.0, 3.2, pal.disk_write);
        }
        y -= dh + 8.0;
    }

    if has("network") {
        let nh = 104.0;
        let r = CGRect::new(10.0, y - nh, w - 20.0, nh);
        c.draw_glass_card(10.0, y - nh, w - 20.0, nh, 10.0, pal.card_bg, pal.border, pal.specular);
        register_chart_card(&c, &mut hits, &mut flyouts, ui, pal, r, DetailChartKind::NetworkBandwidth);
        c.draw_text_center(&format_rate(snap.network.total_tx_bytes_per_sec), w * 0.28, y - 22.0, 12.5, true, true, pal.text_primary);
        c.draw_text_center("● Upload", w * 0.28, y - 34.0, 9.0, false, false, pal.net_up);
        c.draw_text_center(&format_rate(snap.network.total_rx_bytes_per_sec), w * 0.72, y - 22.0, 12.5, true, true, pal.text_primary);
        c.draw_text_center("● Download", w * 0.72, y - 34.0, 9.0, false, false, pal.net_down);
        let s: Vec<(f64, f64)> = hist.network.iter().map(|&(d, u)| (u, d)).collect();
        let peak = s.iter().map(|&(a, b)| a.max(b)).fold(1024.0 * 16.0, f64::max);
        let rect = CGRect::new(20.0, y - nh + 10.0, w - 40.0, 48.0);
        c.fill_rounded_rect(rect.origin.x, rect.origin.y, rect.size.width, rect.size.height, 4.0, pal.well_bg);
        c.draw_centered_mirrored_waveform(rect, &s, peak, 56, pal.net_up, pal.net_down, pal.grid);
        y -= nh + 8.0;
    }

    if has("sensors") {
        let sh = 88.0;
        let r = CGRect::new(10.0, y - sh, w - 20.0, sh);
        c.draw_glass_card(10.0, y - sh, w - 20.0, sh, 10.0, pal.card_bg, pal.border, pal.specular);
        register_chart_card(&c, &mut hits, &mut flyouts, ui, pal, r, DetailChartKind::SensorsTemp);
        let cpu_t = snap.sensors.cpu_temp_c.unwrap_or(35.0);
        let gpu_t = snap.sensors.gpu_temp_c.unwrap_or(cpu_t);
        let fan_pct = snap.sensors.fans.first().map(|f| f.speed_pct()).unwrap_or(0.0);
        let cy = y - sh * 0.5;
        let slot = (w - 36.0) / 3.0;
        for (i, (lbl, val, frac, col)) in [
            ("CPU", cfg.format_temp_short(cpu_t), cpu_t / 105.0, pal.cpu_user),
            ("GPU", cfg.format_temp_short(gpu_t), gpu_t / 105.0, pal.cpu_sys),
            ("FANS", format!("{:.0}%", fan_pct.round()), fan_pct / 100.0, pal.accent),
        ]
        .iter()
        .enumerate()
        {
            let cx = 18.0 + (i as f64 + 0.5) * slot;
            c.draw_ring_gauge(cx, cy, 30.0, 4.0, *frac, pal.well_bg, *col);
            c.draw_text_center(lbl, cx, cy + 8.0, 8.0, false, true, pal.text_secondary);
            c.draw_text_center(val, cx, cy - 9.0, 13.5, true, true, pal.text_primary);
        }
        y -= sh + 8.0;
    }

    if has("battery") {
        let bh = 36.0;
        c.draw_glass_card(10.0, y - bh, w - 20.0, bh, 9.0, pal.card_bg, pal.border, pal.specular);
        c.draw_text("POWER", 22.0, y - 22.0, 9.8, true, pal.text_muted);
        let p_txt = if snap.battery.present {
            format!("{:.0}% · {}", snap.battery.percentage, snap.battery.time_remaining_mins.map(format_minutes).unwrap_or_else(|| snap.battery.power_source.clone()))
        } else {
            format!("AC · {:.1} W", snap.sensors.total_power_watts.unwrap_or(0.0))
        };
        c.draw_text_right(&p_txt, w - 22.0, y - 22.0, 10.2, true, true, pal.text_primary);
    }

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    for f in &flyouts {
        draw_measure_hover_tooltip(&c, ui, pal, snap, hist, cfg, f.rect, f.kind);
    }
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts,
        width: w,
        height: total_h,
    })
}

// ---------------------------------------------------------------------------
// EXPANDED HOVER DETAIL CHART FLYOUT (Screenshot #2 Parity + Enhanced Telemetry!)
// ---------------------------------------------------------------------------
fn relative_time_label(range: HistoryRange, idx: usize, len: usize) -> String {
    if len <= 1 || idx + 1 >= len {
        return "Now".to_string();
    }
    let back_frac = 1.0 - (idx as f64 / (len - 1) as f64);
    let total_secs = match range {
        HistoryRange::Live => 120.0,
        HistoryRange::OneHour => 3600.0,
        HistoryRange::TwentyFourHours => 86_400.0,
        HistoryRange::SevenDays => 7.0 * 86_400.0,
        HistoryRange::ThirtyDays => 30.0 * 86_400.0,
    };
    let s = (back_frac * total_secs).round() as u64;
    if s < 60 {
        format!("-{}s", s)
    } else if s < 3600 {
        format!("-{}m", s / 60)
    } else if s < 86_400 {
        format!("-{:.1}h", s as f64 / 3600.0)
    } else {
        format!("-{:.1}d", s as f64 / 86_400.0)
    }
}

fn draw_flyout_grid(c: &Canvas, pal: &ThemePalette, rect: CGRect, labels: [&str; 3]) {
    for (i, &lbl) in labels.iter().enumerate() {
        let frac = (i as f64 + 1.0) / 3.0;
        let gy = rect.origin.y + frac * rect.size.height;
        c.line(rect.origin.x + 2.0, gy, rect.origin.x + rect.size.width - 2.0, gy, 0.55, pal.grid);
        c.draw_text_right(lbl, rect.origin.x + rect.size.width - 4.0, gy - 10.0, 7.6, true, false, pal.text_muted.with_alpha(0.75));
    }
}

pub fn render_detail_flyout(
    kind: DetailChartKind,
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    db: Option<&HistoryStore>,
    cfg: &AppConfig,
    ui: &PanelUiState,
    range: HistoryRange,
    hover_pos: Option<(f64, f64)>,
) -> Option<RenderedFlyout> {
    if let DetailChartKind::ProcessInspector(pid) = kind {
        return render_process_inspector_flyout(pid, snap, cfg, ui, hover_pos);
    }
    if kind == DetailChartKind::DeviceInspector {
        return render_device_inspector_flyout(snap, hist, cfg, ui, hover_pos);
    }
    if kind == DetailChartKind::SensorMetric {
        return render_sensor_metric_flyout(hist, cfg, ui, hover_pos);
    }
    if kind == DetailChartKind::DriveDetail {
        return render_drive_detail_flyout(snap, hist, cfg, ui, hover_pos);
    }
    let pal = cfg.theme.palette();
    let is_expanded = matches!(
        kind,
        DetailChartKind::TrafficSankey
            | DetailChartKind::PortsSankey
            | DetailChartKind::FileLocksSankey
            | DetailChartKind::GeoMap
    );
    let w = if is_expanded { 468.0 } else { FLYOUT_W };
    let h = if is_expanded { 316.0 } else { FLYOUT_H };
    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();

    c.draw_liquid_glass_shell(w, h, 18.0, pal.window_tint, pal.border, pal.specular, pal.is_light);
    c.draw_glass_card(10.0, 10.0, w - 20.0, h - 20.0, 12.0, pal.card_bg, pal.border, pal.specular);

    let (title, subtitle) = match kind {
        DetailChartKind::CpuHistory => ("CPU", format!("{} · {}", cfg.format_temp_short(snap.sensors.cpu_temp_c.unwrap_or(35.0)), snap.cpu.brand.chars().take(18).collect::<String>())),
        DetailChartKind::CpuCores => ("CPU CORES", format!("{}P + {}E Cores", snap.cpu.performance_cores, snap.cpu.efficiency_cores)),
        DetailChartKind::LoadHistory => ("SYSTEM LOAD", format!("1m {:.2} · 5m {:.2} · 15m {:.2}", snap.cpu.load_1m, snap.cpu.load_5m, snap.cpu.load_15m)),
        DetailChartKind::GpuHistory => ("GPU", snap.gpu.devices.first().map(|g| g.name.clone()).unwrap_or_else(|| "Apple GPU".into())),
        DetailChartKind::MemoryPressure => ("MEMORY PRESSURE", format!("{} / {}", format_bytes(snap.memory.used_bytes), format_bytes(snap.memory.total_bytes))),
        DetailChartKind::SwapHistory => ("SWAP MEMORY", format!("{} of {}", format_bytes(snap.memory.swap_used_bytes), format_bytes(snap.memory.swap_total_bytes))),
        DetailChartKind::DiskActivity => ("DISK ACTIVITY", format!("IOPS R:{:.0} W:{:.0}", snap.disks.activity.read_iops, snap.disks.activity.write_iops)),
        DetailChartKind::NetworkBandwidth => ("NETWORK", snap.network.primary_interface.clone().unwrap_or_else(|| "Primary".into())),
        DetailChartKind::SensorsTemp => ("TEMPERATURE", format!("{} Sensors · {} Fans", snap.sensors.temperatures.len(), snap.sensors.fans.len())),
        DetailChartKind::BatteryLevel => (if snap.battery.present { "BATTERY" } else { "SYSTEM POWER" }, snap.battery.power_source.clone()),
        DetailChartKind::TrafficSankey => (
            "TRAFFIC FLOW SANKEY",
            match ui.traffic_sankey_mode {
                0 => "Active Hosts (Apps → Endpoints)".into(),
                1 => "Interface Boot Volume".into(),
                _ => "Live Bandwidth Rate".into(),
            },
        ),
        DetailChartKind::PortsSankey => (
            "PROCESS ⇄ OPEN PORTS SANKEY",
            ui.inspector
                .as_ref()
                .map(|ins| format!("{} Listening · {} Active · {} ms", ins.total_listening_ports, ins.total_active_ports, ins.scan_ms))
                .unwrap_or_else(|| "On-Demand Socket Ownership".into()),
        ),
        DetailChartKind::FileLocksSankey => (
            "PROCESS ⇄ FILE LOCKS SANKEY",
            ui.inspector
                .as_ref()
                .map(|ins| format!("{} Locked · {} Write FDs · {} ms", ins.total_locked_files, ins.total_open_write_files, ins.scan_ms))
                .unwrap_or_else(|| "On-Demand File Lock Ownership".into()),
        ),
        DetailChartKind::GeoMap => (
            "GPS & GEOIP ROUTE MAP",
            if ui.network_tab == 3 {
                ui.route_tool
                    .as_ref()
                    .map(|tr| format!("{} · {} hops", tr.host, tr.hops.len()))
                    .unwrap_or_else(|| "Traceroute GeoIP".into())
            } else {
                ui.public_ip_geo
                    .as_ref()
                    .map(|g| format!("{} · {}", g.ip, g.city.as_deref().unwrap_or("GeoIP")))
                    .unwrap_or_else(|| "Public IP GeoIP".into())
            },
        ),
        DetailChartKind::ProcessInspector(_)
        | DetailChartKind::DeviceInspector
        | DetailChartKind::SensorMetric
        | DetailChartKind::DriveDetail => unreachable!(),
    };

    c.draw_text(title, 22.0, h - 28.0, 11.2, true, pal.text_muted);
    c.draw_text(&subtitle, 22.0, h - 41.0, 9.2, false, pal.text_secondary);

    let dummy_ui = PanelUiState {
        hover_pos,
        ..PanelUiState::default()
    };
    // Crisp × Close pill button in top-right of every click-opened detail flyout
    let close_w = 20.0;
    let close_x = w - 20.0 - close_w;
    let header_pill_y = h - 35.0;
    draw_pill_button(
        &c,
        &mut hits,
        &dummy_ui,
        &pal,
        CGRect::new(close_x, header_pill_y, close_w, 17.5),
        "×",
        false,
        UiAction::CloseFlyout,
    );
    draw_pill_button(
        &c,
        &mut hits,
        &dummy_ui,
        &pal,
        CGRect::new(w - 60.0, header_pill_y - 19.0, 40.0, 15.0),
        "JSON",
        false,
        UiAction::CopyFlyoutJson,
    );

    // Header mode/timeframe selector pills right next to the × Close button!
    if matches!(
        kind,
        DetailChartKind::CpuHistory
            | DetailChartKind::LoadHistory
            | DetailChartKind::GpuHistory
            | DetailChartKind::MemoryPressure
            | DetailChartKind::SwapHistory
            | DetailChartKind::DiskActivity
            | DetailChartKind::NetworkBandwidth
            | DetailChartKind::SensorsTemp
            | DetailChartKind::BatteryLevel
    ) {
        let ranges = [
            HistoryRange::Live,
            HistoryRange::OneHour,
            HistoryRange::TwentyFourHours,
            HistoryRange::SevenDays,
            HistoryRange::ThirtyDays,
        ];
        let pw = 29.0;
        let ph = 17.5;
        let gap = 3.0;
        let total_w = ranges.len() as f64 * pw + (ranges.len() - 1) as f64 * gap;
        let mut rx = close_x - 6.0 - total_w;
        for r in ranges {
            draw_pill_button(
                &c,
                &mut hits,
                &dummy_ui,
                &pal,
                CGRect::new(rx, header_pill_y, pw, ph),
                r.label(),
                range == r,
                UiAction::FlyoutSelectRange(r),
            );
            rx += pw + gap;
        }
    } else if kind == DetailChartKind::TrafficSankey {
        let modes = [(0, "Hosts"), (1, "Ifaces"), (2, "Live")];
        let pw = 44.0;
        let gap = 4.0;
        let total_w = modes.len() as f64 * pw + (modes.len() - 1) as f64 * gap;
        let mut rx = close_x - 8.0 - total_w;
        for (m, lbl) in modes {
            draw_pill_button(
                &c,
                &mut hits,
                &dummy_ui,
                &pal,
                CGRect::new(rx, header_pill_y, pw, 17.5),
                lbl,
                ui.traffic_sankey_mode == m,
                UiAction::SelectTrafficSankeyMode(m),
            );
            rx += pw + gap;
        }
    } else if kind == DetailChartKind::GeoMap {
        draw_pill_button(
            &c,
            &mut hits,
            &dummy_ui,
            &pal,
            CGRect::new(close_x - 68.0, header_pill_y, 60.0, 17.5),
            if ui.flyout_map_global { "Region" } else { "Global" },
            ui.flyout_map_global,
            UiAction::FlyoutToggleMapGlobal,
        );
    }

    let chart_rect = CGRect::new(20.0, 44.0, w - 40.0, h - 96.0);
    c.fill_rounded_rect(chart_rect.origin.x, chart_rect.origin.y, chart_rect.size.width, chart_rect.size.height, 6.0, pal.well_bg);

    let (stat1, stat2, stat3) = match kind {
        DetailChartKind::CpuHistory => {
            let series: Vec<(f64, f64)> = if range == HistoryRange::Live {
                hist.cpu.iter().copied().collect()
            } else if let Some(store) = db {
                let s = store.query_cpu_series(range, snap.timestamp.timestamp(), 96);
                if s.is_empty() { hist.cpu.iter().copied().collect() } else { s }
            } else {
                hist.cpu.iter().copied().collect()
            };
            draw_flyout_grid(&c, &pal, chart_rect, ["33%", "66%", "100%"]);
            c.draw_stacked_histogram(chart_rect, &series, 96, pal.cpu_user, pal.cpu_sys);

            let totals: Vec<f64> = series.iter().map(|&(u, s)| (u + s).min(100.0)).collect();
            let avg = if totals.is_empty() { 0.0 } else { totals.iter().sum::<f64>() / totals.len() as f64 };
            let pk = totals.iter().copied().fold(0.0f64, f64::max);

            if let Some((hx, hy)) = hover_pos {
                if chart_rect.contains(hx, hy) && !series.is_empty() {
                    let frac = ((hx - chart_rect.origin.x) / chart_rect.size.width).clamp(0.0, 1.0);
                    let idx = ((frac * (series.len() - 1) as f64).round() as usize).min(series.len() - 1);
                    let (u, s) = series[idx];
                    let px = chart_rect.origin.x + (idx as f64 / (series.len().max(2) - 1) as f64) * chart_rect.size.width;
                    c.line(px, chart_rect.origin.y + 2.0, px, chart_rect.origin.y + chart_rect.size.height - 2.0, 1.0, pal.accent);
                    let tip = format!("{} · {:.1}% (U {:.1}% / S {:.1}%)", relative_time_label(range, idx, series.len()), (u + s).min(100.0), u, s);
                    let tw = (tip.len() as f64 * 5.7 + 16.0).min(chart_rect.size.width - 8.0);
                    let tx = (px - tw * 0.5).clamp(chart_rect.origin.x + 4.0, chart_rect.origin.x + chart_rect.size.width - tw - 4.0);
                    let ty = chart_rect.origin.y + chart_rect.size.height - 22.0;
                    c.fill_rounded_rect(tx, ty, tw, 18.0, 5.0, Rgba(0.06, 0.08, 0.14, 0.92));
                    c.stroke_rounded_rect(tx, ty, tw, 18.0, 5.0, 0.8, pal.accent);
                    c.draw_text_center(&tip, tx + tw * 0.5, ty + 4.8, 8.8, true, true, pal.text_primary);
                }
            }
            (
                format!("Now {:.1}% (U {:.0}·S {:.0})", snap.cpu.total_pct, snap.cpu.user_pct, snap.cpu.system_pct),
                format!("Avg {:.1}%", avg),
                format!("Peak {:.1}%", pk),
            )
        }
        DetailChartKind::CpuCores => {
            draw_flyout_grid(&c, &pal, chart_rect, ["33%", "66%", "100%"]);
            let mut ordered: Vec<_> = snap.cpu.cores.iter().filter(|co| !co.is_efficiency).collect();
            ordered.extend(snap.cpu.cores.iter().filter(|co| co.is_efficiency));
            let n = ordered.len().max(1);
            let slot_w = (chart_rect.size.width - 12.0) / n as f64;
            let mut hov_core: Option<(usize, f64, f64, bool)> = None;

            for (i, core) in ordered.iter().enumerate() {
                let bx = chart_rect.origin.x + 6.0 + i as f64 * slot_w;
                let bw = (slot_w - 3.5).max(4.0);
                let col = if core.is_efficiency { pal.ecore } else { pal.pcore };
                let u_h = (core.user_pct / 100.0).clamp(0.0, 1.0) * (chart_rect.size.height - 18.0);
                let s_h = (core.system_pct / 100.0).clamp(0.0, 1.0) * (chart_rect.size.height - 18.0);
                let by = chart_rect.origin.y + 14.0;
                c.fill_rounded_rect(bx, by, bw, u_h.max(2.0), 2.5, col);
                if s_h > 0.5 {
                    c.fill_rounded_rect(bx, by + u_h, bw, s_h, 2.0, col.with_alpha(0.55));
                }
                let lbl = if core.is_efficiency {
                    format!("E{}", i.saturating_sub(snap.cpu.performance_cores) + 1)
                } else {
                    format!("P{}", i + 1)
                };
                c.draw_text_center(&lbl, bx + bw * 0.5, chart_rect.origin.y + 3.0, 7.2, true, false, pal.text_secondary);

                if let Some((hx, hy)) = hover_pos {
                    if hy >= chart_rect.origin.y && hy <= chart_rect.origin.y + chart_rect.size.height && hx >= bx && hx <= bx + slot_w {
                        c.stroke_rounded_rect(bx - 1.0, by, bw + 2.0, chart_rect.size.height - 16.0, 3.0, 1.0, pal.specular);
                        hov_core = Some((i, core.user_pct, core.system_pct, core.is_efficiency));
                    }
                }
            }
            if let Some((i, u, s, is_e)) = hov_core {
                let kind_lbl = if is_e { format!("Efficiency Core E{}", i.saturating_sub(snap.cpu.performance_cores) + 1) } else { format!("Performance Core P{}", i + 1) };
                let tip = format!("{kind_lbl}: {:.1}% (U {:.1}% · S {:.1}%)", (u + s).min(100.0), u, s);
                let tw = (tip.len() as f64 * 5.7 + 16.0).min(chart_rect.size.width - 8.0);
                let tx = chart_rect.origin.x + (chart_rect.size.width - tw) * 0.5;
                let ty = chart_rect.origin.y + chart_rect.size.height - 22.0;
                c.fill_rounded_rect(tx, ty, tw, 18.0, 5.0, Rgba(0.06, 0.08, 0.14, 0.92));
                c.stroke_rounded_rect(tx, ty, tw, 18.0, 5.0, 0.8, pal.accent);
                c.draw_text_center(&tip, tx + tw * 0.5, ty + 4.8, 8.8, true, true, pal.text_primary);
            }
            let p_avg = ordered.iter().filter(|co| !co.is_efficiency).map(|co| co.total_pct).sum::<f64>() / snap.cpu.performance_cores.max(1) as f64;
            let e_avg = ordered.iter().filter(|co| co.is_efficiency).map(|co| co.total_pct).sum::<f64>() / snap.cpu.efficiency_cores.max(1) as f64;
            (
                format!("P-Cores {:.0}%", p_avg),
                format!("E-Cores {:.0}%", e_avg),
                format!("Load {:.2}", snap.cpu.load_1m),
            )
        }
        DetailChartKind::LoadHistory => {
            let series: Vec<f64> = hist.load_1m.iter().copied().collect();
            let max_l = series.iter().copied().fold(snap.cpu.logical_cores.max(4) as f64, f64::max).max(1.0);
            draw_flyout_grid(&c, &pal, chart_rect, [
                &format!("{:.1}", max_l * 0.33),
                &format!("{:.1}", max_l * 0.66),
                &format!("{:.1}", max_l),
            ]);
            c.draw_smooth_area_chart(chart_rect, &series, max_l, pal.accent, 0.36);
            let dummy = PanelUiState { hover_pos, ..PanelUiState::default() };
            draw_chart_hover_overlay(&c, &dummy, &pal, chart_rect, &series, max_l, pal.accent, |v| format!("Load {v:.2}"));
            let avg = if series.is_empty() { 0.0 } else { series.iter().sum::<f64>() / series.len() as f64 };
            let pk = series.iter().copied().fold(0.0f64, f64::max);
            (
                format!("Now {:.2} · 5m {:.2} · 15m {:.2}", snap.cpu.load_1m, snap.cpu.load_5m, snap.cpu.load_15m),
                format!("Avg {:.2}", avg),
                format!("Peak {:.2}", pk),
            )
        }
        DetailChartKind::SwapHistory => {
            let series: Vec<f64> = hist.swap_bytes.iter().copied().collect();
            let max_s = (snap.memory.swap_total_bytes as f64)
                .max(series.iter().copied().fold(0.0f64, f64::max))
                .max(1024.0 * 1024.0);
            draw_flyout_grid(&c, &pal, chart_rect, [
                &format_bytes((max_s * 0.33) as u64),
                &format_bytes((max_s * 0.66) as u64),
                &format_bytes(max_s as u64),
            ]);
            c.draw_smooth_area_chart(chart_rect, &series, max_s, pal.mem_wired, 0.36);
            let dummy = PanelUiState { hover_pos, ..PanelUiState::default() };
            draw_chart_hover_overlay(&c, &dummy, &pal, chart_rect, &series, max_s, pal.mem_wired, |v| format_bytes(v as u64));
            let avg = if series.is_empty() { 0.0 } else { series.iter().sum::<f64>() / series.len() as f64 };
            let pk = series.iter().copied().fold(0.0f64, f64::max);
            (
                format!("Used {} / {}", format_bytes(snap.memory.swap_used_bytes), format_bytes(snap.memory.swap_total_bytes)),
                format!("Avg {}", format_bytes(avg as u64)),
                format!("Peak {}", format_bytes(pk as u64)),
            )
        }
        DetailChartKind::GpuHistory => {
            let series: Vec<f64> = hist.gpu.iter().copied().collect();
            draw_flyout_grid(&c, &pal, chart_rect, ["33%", "66%", "100%"]);
            c.draw_smooth_area_chart(chart_rect, &series, 100.0, pal.gpu, 0.36);
            let dummy = PanelUiState { hover_pos, ..PanelUiState::default() };
            draw_chart_hover_overlay(&c, &dummy, &pal, chart_rect, &series, 100.0, pal.gpu, |v| format!("{:.1}% GPU", v));
            let avg = if series.is_empty() { 0.0 } else { series.iter().sum::<f64>() / series.len() as f64 };
            let pk = series.iter().copied().fold(0.0f64, f64::max);
            (
                format!("GPU {:.0}% · {} FPS", snap.gpu.primary_utilization_pct, display_refresh_fps()),
                format!("Avg {:.1}%", avg),
                format!("Peak {:.1}%", pk),
            )
        }
        DetailChartKind::MemoryPressure => {
            let series: Vec<f64> = if range == HistoryRange::Live {
                hist.memory_pressure.iter().copied().collect()
            } else if let Some(store) = db {
                let s = store.query_memory_pressure_series(range, snap.timestamp.timestamp(), 96);
                if s.is_empty() { hist.memory_pressure.iter().copied().collect() } else { s }
            } else {
                hist.memory_pressure.iter().copied().collect()
            };
            draw_flyout_grid(&c, &pal, chart_rect, ["33%", "66%", "100%"]);
            c.draw_smooth_area_chart(chart_rect, &series, 100.0, pal.mem_app, 0.36);
            let dummy = PanelUiState { hover_pos, ..PanelUiState::default() };
            draw_chart_hover_overlay(&c, &dummy, &pal, chart_rect, &series, 100.0, pal.mem_app, |v| format!("{:.0}% Pressure", v));
            let avg = if series.is_empty() { 0.0 } else { series.iter().sum::<f64>() / series.len() as f64 };
            let pk = series.iter().copied().fold(0.0f64, f64::max);
            (
                format!("App {} · Wired {}", format_bytes(snap.memory.app_bytes), format_bytes(snap.memory.wired_bytes)),
                format!("Avg {:.0}%", avg),
                format!("Peak {:.0}%", pk),
            )
        }
        DetailChartKind::DiskActivity => {
            let series: Vec<(f64, f64)> = if range == HistoryRange::Live {
                hist.disk_io.iter().copied().collect()
            } else if let Some(store) = db {
                let s = store.query_disk_series(range, snap.timestamp.timestamp(), 96);
                if s.is_empty() { hist.disk_io.iter().copied().collect() } else { s }
            } else {
                hist.disk_io.iter().copied().collect()
            };
            let pk = series.iter().map(|&(a, b)| a.max(b)).fold(1024.0 * 64.0, f64::max);
            c.draw_centered_mirrored_waveform(chart_rect, &series, pk, 96, pal.disk_read, pal.disk_write, pal.grid);
            if let Some((hx, hy)) = hover_pos {
                if chart_rect.contains(hx, hy) && !series.is_empty() {
                    let frac = ((hx - chart_rect.origin.x) / chart_rect.size.width).clamp(0.0, 1.0);
                    let idx = ((frac * (series.len() - 1) as f64).round() as usize).min(series.len() - 1);
                    let (r, wv) = series[idx];
                    let px = chart_rect.origin.x + (idx as f64 / (series.len().max(2) - 1) as f64) * chart_rect.size.width;
                    c.line(px, chart_rect.origin.y + 2.0, px, chart_rect.origin.y + chart_rect.size.height - 2.0, 1.0, pal.disk_read);
                    let tip = format!("{} · R {} / W {}", relative_time_label(range, idx, series.len()), format_rate(r), format_rate(wv));
                    let tw = (tip.len() as f64 * 5.7 + 16.0).min(chart_rect.size.width - 8.0);
                    let tx = (px - tw * 0.5).clamp(chart_rect.origin.x + 4.0, chart_rect.origin.x + chart_rect.size.width - tw - 4.0);
                    let ty = chart_rect.origin.y + chart_rect.size.height - 22.0;
                    c.fill_rounded_rect(tx, ty, tw, 18.0, 5.0, Rgba(0.06, 0.08, 0.14, 0.92));
                    c.stroke_rounded_rect(tx, ty, tw, 18.0, 5.0, 0.8, pal.disk_read);
                    c.draw_text_center(&tip, tx + tw * 0.5, ty + 4.8, 8.8, true, true, pal.text_primary);
                }
            }
            (
                format!("Read {}", format_rate(snap.disks.activity.read_bytes_per_sec)),
                format!("Write {}", format_rate(snap.disks.activity.write_bytes_per_sec)),
                format!("Peak {}", format_rate(pk)),
            )
        }
        DetailChartKind::NetworkBandwidth => {
            let series_dn_up: Vec<(f64, f64)> = if range == HistoryRange::Live {
                hist.network.iter().copied().collect()
            } else if let Some(store) = db {
                let s = store.query_network_series(range, snap.timestamp.timestamp(), 96);
                if s.is_empty() { hist.network.iter().copied().collect() } else { s }
            } else {
                hist.network.iter().copied().collect()
            };
            let series_up_dn: Vec<(f64, f64)> = series_dn_up.iter().map(|&(d, u)| (u, d)).collect();
            let pk = series_up_dn.iter().map(|&(a, b)| a.max(b)).fold(1024.0 * 16.0, f64::max);
            c.draw_centered_mirrored_waveform(chart_rect, &series_up_dn, pk, 96, pal.net_up, pal.net_down, pal.grid);
            if let Some((hx, hy)) = hover_pos {
                if chart_rect.contains(hx, hy) && !series_up_dn.is_empty() {
                    let frac = ((hx - chart_rect.origin.x) / chart_rect.size.width).clamp(0.0, 1.0);
                    let idx = ((frac * (series_up_dn.len() - 1) as f64).round() as usize).min(series_up_dn.len() - 1);
                    let (up, dn) = series_up_dn[idx];
                    let px = chart_rect.origin.x + (idx as f64 / (series_up_dn.len().max(2) - 1) as f64) * chart_rect.size.width;
                    c.line(px, chart_rect.origin.y + 2.0, px, chart_rect.origin.y + chart_rect.size.height - 2.0, 1.0, pal.net_down);
                    let tip = format!("{} · ↑ {}  ↓ {}", relative_time_label(range, idx, series_up_dn.len()), format_rate(up), format_rate(dn));
                    let tw = (tip.len() as f64 * 5.7 + 16.0).min(chart_rect.size.width - 8.0);
                    let tx = (px - tw * 0.5).clamp(chart_rect.origin.x + 4.0, chart_rect.origin.x + chart_rect.size.width - tw - 4.0);
                    let ty = chart_rect.origin.y + chart_rect.size.height - 22.0;
                    c.fill_rounded_rect(tx, ty, tw, 18.0, 5.0, Rgba(0.06, 0.08, 0.14, 0.92));
                    c.stroke_rounded_rect(tx, ty, tw, 18.0, 5.0, 0.8, pal.net_down);
                    c.draw_text_center(&tip, tx + tw * 0.5, ty + 4.8, 8.8, true, true, pal.text_primary);
                }
            }
            (
                format!("↑ {}", format_rate(snap.network.total_tx_bytes_per_sec)),
                format!("↓ {}", format_rate(snap.network.total_rx_bytes_per_sec)),
                format!("Peak {}", format_rate(pk)),
            )
        }
        DetailChartKind::SensorsTemp => {
            let series: Vec<f64> = if range == HistoryRange::Live {
                hist.cpu_temp_c.iter().copied().collect()
            } else if let Some(store) = db {
                let s = store.query_temp_series(range, snap.timestamp.timestamp(), 96);
                if s.is_empty() { hist.cpu_temp_c.iter().copied().collect() } else { s }
            } else {
                hist.cpu_temp_c.iter().copied().collect()
            };
            draw_flyout_grid(&c, &pal, chart_rect, ["35°C", "70°C", "105°C"]);
            c.draw_smooth_area_chart(chart_rect, &series, 105.0, pal.cpu_sys, 0.36);
            let dummy = PanelUiState { hover_pos, ..PanelUiState::default() };
            draw_chart_hover_overlay(&c, &dummy, &pal, chart_rect, &series, 105.0, pal.cpu_sys, |v| cfg.format_temp(v));
            let min_t = series.iter().copied().fold(f64::INFINITY, f64::min);
            let max_t = series.iter().copied().fold(0.0f64, f64::max);
            (
                format!("CPU {}", cfg.format_temp(snap.sensors.cpu_temp_c.unwrap_or(35.0))),
                format!("Min {}", if min_t.is_finite() { cfg.format_temp(min_t) } else { "—".into() }),
                format!("Max {}", cfg.format_temp(max_t)),
            )
        }
        DetailChartKind::BatteryLevel => {
            let series: Vec<f64> = if snap.battery.present {
                if range == HistoryRange::Live {
                    hist.battery_pct.iter().copied().collect()
                } else if let Some(store) = db {
                    let s = store.query_battery_series(range, snap.timestamp.timestamp(), 96);
                    if s.is_empty() { hist.battery_pct.iter().copied().collect() } else { s }
                } else {
                    hist.battery_pct.iter().copied().collect()
                }
            } else {
                hist.cpu.iter().map(|&(u, s)| u + s).collect()
            };
            draw_flyout_grid(&c, &pal, chart_rect, ["33%", "66%", "100%"]);
            c.draw_smooth_area_chart(chart_rect, &series, 100.0, pal.good, 0.36);
            let dummy = PanelUiState { hover_pos, ..PanelUiState::default() };
            draw_chart_hover_overlay(&c, &dummy, &pal, chart_rect, &series, 100.0, pal.good, |v| format!("{:.0}%", v));
            let pw = snap.sensors.total_power_watts.map(|w| format!("{:.1} W", w)).unwrap_or_else(|| "AC".into());
            (
                if snap.battery.present { format!("Charge {:.0}%", snap.battery.percentage) } else { format!("Power {pw}") },
                format!("Health {:.0}%", snap.battery.health_pct.unwrap_or(100.0)),
                snap.battery.power_source.clone(),
            )
        }
        DetailChartKind::TrafficSankey => {
            let (flows, mode_lbl) = build_traffic_sankey_flows(snap, ui);
            let hov_tip = draw_sankey_diagram_opts(
                &c,
                &pal,
                chart_rect,
                &flows,
                "Waiting for active network flows…",
                10,
                19,
                21,
                hover_pos,
            );
            let srcs: std::collections::HashSet<&str> = flows.iter().map(|f| f.source.as_str()).collect();
            let tgts: std::collections::HashSet<&str> = flows.iter().map(|f| f.target.as_str()).collect();
            if let Some(tip) = hov_tip {
                (trunc_label(&tip, 44), String::new(), format!("{} flows", flows.len()))
            } else {
                (
                    format!("{} sources → {} targets", srcs.len(), tgts.len()),
                    "Hover to trace".into(),
                    format!("{} · {} flows", mode_lbl, flows.len()),
                )
            }
        }
        DetailChartKind::PortsSankey => {
            let empty = Vec::new();
            let flows = ui.inspector.as_ref().map(|i| &i.port_flows).unwrap_or(&empty);
            let hov_tip = draw_sankey_diagram_opts(
                &c,
                &pal,
                chart_rect,
                flows,
                "Click ↻ Scan in Open Ports tab first",
                10,
                19,
                21,
                hover_pos,
            );
            if let Some(tip) = hov_tip {
                (trunc_label(&tip, 44), String::new(), format!("{} flows", flows.len()))
            } else if let Some(ins) = &ui.inspector {
                (
                    format!("{} listening · {} active", ins.total_listening_ports, ins.total_active_ports),
                    "Hover node to inspect".into(),
                    format!("{} flows", flows.len()),
                )
            } else {
                ("No port scan yet".into(), String::new(), "On-Demand".into())
            }
        }
        DetailChartKind::FileLocksSankey => {
            let empty = Vec::new();
            let flows = ui.inspector.as_ref().map(|i| &i.file_flows).unwrap_or(&empty);
            let hov_tip = draw_sankey_diagram_opts(
                &c,
                &pal,
                chart_rect,
                flows,
                "Click ↻ Scan in File Locks tab first",
                10,
                19,
                21,
                hover_pos,
            );
            if let Some(tip) = hov_tip {
                (trunc_label(&tip, 44), String::new(), format!("{} flows", flows.len()))
            } else if let Some(ins) = &ui.inspector {
                (
                    format!("{} locked · {} write FDs", ins.total_locked_files, ins.total_open_write_files),
                    "Hover node to inspect".into(),
                    format!("{} flows", flows.len()),
                )
            } else {
                ("No file lock scan yet".into(), String::new(), "On-Demand".into())
            }
        }
        DetailChartKind::GeoMap => {
            let mut pins: Vec<(f64, f64, String)> = Vec::new();
            let mut s1 = String::from("No GPS fix");
            let mut s2 = String::new();
            let mut s3 = String::new();
            if ui.network_tab == 3 {
                if let Some(ref tr) = ui.route_tool {
                    pins = tr
                        .hops
                        .iter()
                        .filter_map(|h| {
                            let (lat, lon) = (h.lat?, h.lon?);
                            let lbl = h
                                .city
                                .clone()
                                .or_else(|| h.country_code.clone())
                                .unwrap_or_else(|| format!("#{}", h.hop));
                            Some((lat, lon, lbl))
                        })
                        .collect();
                    s1 = format!("{} geo hops / {} total", pins.len(), tr.hops.len());
                    s2 = format!("{} ms", tr.elapsed_ms);
                    s3 = tr.resolved_ip.clone().unwrap_or_else(|| tr.host.clone());
                }
            }
            if pins.is_empty() {
                if let Some(ref geo) = ui.public_ip_geo {
                    if let (Some(lat), Some(lon)) = (geo.lat, geo.lon) {
                        let lbl = geo.city.clone().unwrap_or_else(|| geo.ip.clone());
                        pins.push((lat, lon, lbl));
                        s1 = format!("{:.4}°, {:.4}°", lat, lon);
                        s2 = trunc_label(geo.hostname.as_deref().unwrap_or("—"), 22);
                        s3 = trunc_label(geo.isp.as_deref().unwrap_or("—"), 20);
                    }
                }
            }
            draw_geo_world_map_opts(&c, &pal, chart_rect, &pins, ui.flyout_map_global);
            (s1, s2, s3)
        }
        DetailChartKind::ProcessInspector(_)
        | DetailChartKind::DeviceInspector
        | DetailChartKind::SensorMetric
        | DetailChartKind::DriveDetail => unreachable!(),
    };

    // Bottom live summary strip inside the flyout
    c.draw_mono(&stat1, 22.0, 21.0, 9.2, true, pal.text_primary);
    c.draw_text_center(&stat2, w * 0.57, 21.0, 9.0, false, false, pal.text_secondary);
    c.draw_text_right(&stat3, w - 22.0, 21.0, 9.2, true, true, pal.accent);

    Some(RenderedFlyout {
        image: c.finish()?,
        hits,
        width: w,
        height: h,
    })
}

fn middle_trunc(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars || max_chars < 6 {
        return s.to_string();
    }
    let head = (max_chars - 1) / 3;
    let tail = max_chars - 1 - head;
    let left: String = chars[..head].iter().collect();
    let right: String = chars[chars.len() - tail..].iter().collect();
    format!("{left}…{right}")
}

fn wrap_lines(s: &str, max_chars: usize, max_lines: usize) -> Vec<String> {
    if s.is_empty() || max_chars == 0 || max_lines == 0 {
        return Vec::new();
    }
    let chars: Vec<char> = s.chars().collect();
    let mut lines = Vec::new();
    let mut idx = 0;
    while idx < chars.len() && lines.len() < max_lines {
        let end = (idx + max_chars).min(chars.len());
        let mut line: String = chars[idx..end].iter().collect();
        if lines.len() == max_lines - 1 && end < chars.len() {
            line.pop();
            line.push('…');
        }
        lines.push(line);
        idx = end;
    }
    lines
}

fn fmt_count_compact(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.1}B", n as f64 / 1e9)
    } else if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1e6)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1e3)
    } else {
        format!("{n}")
    }
}

fn render_process_inspector_flyout(
    pid: i32,
    snap: &TelemetrySnapshot,
    cfg: &AppConfig,
    ui: &PanelUiState,
    hover_pos: Option<(f64, f64)>,
) -> Option<RenderedFlyout> {
    let pal = cfg.theme.palette();
    let w = 476.0;
    let h = 556.0;
    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let f_ui = PanelUiState {
        hover_pos,
        proc_detail_tab: ui.proc_detail_tab,
        armed_signal: ui.armed_signal,
        ..PanelUiState::default()
    };

    c.draw_liquid_glass_shell(w, h, 18.0, pal.window_tint, pal.border, pal.specular, pal.is_light);
    c.draw_glass_card(10.0, 10.0, w - 20.0, h - 20.0, 12.0, pal.card_bg, pal.border, pal.specular);

    // Find live snapshot ProcessEntry for instant live CPU/disk rates even while deep probe loads
    let live_entry = snap
        .processes
        .top_cpu
        .iter()
        .chain(snap.processes.top_memory.iter())
        .chain(snap.processes.top_disk.iter())
        .chain(snap.processes.top_energy.iter())
        .find(|p| p.pid == pid);

    let det_opt = ui.proc_detail.as_ref().filter(|d| d.pid == pid);

    let proc_name = det_opt
        .map(|d| d.name.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| live_entry.map(|e| e.name.as_str()))
        .unwrap_or("Process");
    let user = det_opt
        .map(|d| d.user.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| live_entry.map(|e| e.user.as_str()))
        .unwrap_or("—");
    let arch = det_opt
        .map(|d| d.arch.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| live_entry.map(|e| e.arch.as_str()))
        .unwrap_or("Native");
    let state = det_opt
        .map(|d| d.state.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| live_entry.map(|e| e.state.as_str()))
        .unwrap_or("Running");
    let uptime_str = det_opt
        .filter(|d| d.uptime_secs > 0)
        .map(|d| format!(" · Up {}", format_uptime(d.uptime_secs)))
        .unwrap_or_default();

    // 1. Header: App badge + Full Name + Identity subtitle + Refresh / Close pills
    draw_app_badge(&c, 22.0, h - 36.0, proc_name, pal.accent);
    c.draw_text(&trunc_label(proc_name, 30), 43.0, h - 33.5, 13.0, true, pal.text_primary);
    let sub = format!("PID {pid} · {user} · {arch} · {state}{uptime_str}");
    c.draw_text(&trunc_label(&sub, 72), 43.0, h - 48.0, 8.6, false, pal.text_secondary);

    let close_x = w - 42.0;
    let refresh_x = w - 68.0;
    let json_x = w - 114.0;
    draw_pill_button(
        &c,
        &mut hits,
        &f_ui,
        &pal,
        CGRect::new(json_x, h - 38.0, 40.0, 19.0),
        "JSON",
        false,
        UiAction::CopyFlyoutJson,
    );
    draw_pill_button(
        &c,
        &mut hits,
        &f_ui,
        &pal,
        CGRect::new(refresh_x, h - 38.0, 22.0, 19.0),
        "↻",
        false,
        UiAction::RefreshProcessDetail,
    );
    draw_pill_button(
        &c,
        &mut hits,
        &f_ui,
        &pal,
        CGRect::new(close_x, h - 38.0, 22.0, 19.0),
        "×",
        false,
        UiAction::CloseFlyout,
    );

    // 2. Quiet Segmented Tab Bar (Overview | Files (N) | Network (N) | Tree & Env)
    let tab_y = h - 84.0;
    let tab_bar = CGRect::new(20.0, tab_y, w - 40.0, 24.0);
    c.fill_rounded_rect(tab_bar.origin.x, tab_bar.origin.y, tab_bar.size.width, tab_bar.size.height, 8.0, pal.well_bg);
    c.stroke_rounded_rect(tab_bar.origin.x, tab_bar.origin.y, tab_bar.size.width, tab_bar.size.height, 8.0, 0.7, pal.border);

    let fds_cnt = det_opt.map(|d| d.total_fds).unwrap_or(0);
    let sock_cnt = det_opt.map(|d| d.total_sockets).unwrap_or(0);
    let tab_labels = [
        "Overview".to_string(),
        if fds_cnt > 0 { format!("Files ({fds_cnt})") } else { "Files".into() },
        if sock_cnt > 0 { format!("Network ({sock_cnt})") } else { "Network".into() },
        "Tree & Env".to_string(),
    ];
    let tw = (tab_bar.size.width - 6.0) / 4.0;
    for (idx, lbl) in tab_labels.iter().enumerate() {
        let r = CGRect::new(tab_bar.origin.x + 3.0 + idx as f64 * tw, tab_y + 2.5, tw - 2.0, 19.0);
        let active = ui.proc_detail_tab == idx;
        let hov = hovered(&f_ui, r);
        if active {
            c.fill_rounded_rect(r.origin.x, r.origin.y, r.size.width, r.size.height, 6.0, pal.card_hover);
            c.stroke_rounded_rect(r.origin.x, r.origin.y, r.size.width, r.size.height, 6.0, 0.7, pal.border);
        } else if hov {
            c.fill_rounded_rect(r.origin.x, r.origin.y, r.size.width, r.size.height, 6.0, pal.pill_bg);
        }
        c.draw_text_center(
            lbl,
            r.origin.x + r.size.width * 0.5,
            r.origin.y + 5.2,
            8.8,
            false,
            active,
            if active { pal.text_primary } else { pal.text_secondary },
        );
        hits.push(HitRegion {
            rect: r,
            action: UiAction::SelectProcDetailTab(idx),
        });
    }

    // Content canvas runs from y = 58.0 up to y = h - 92.0 (464.0)
    let top_content = h - 92.0;

    if det_opt.is_none() && ui.busy_proc_detail {
        c.fill_rounded_rect(20.0, top_content - 70.0, w - 40.0, 66.0, 10.0, pal.well_bg);
        c.draw_text_center(
            &format!("Inspecting PID {pid} — reading command line, FDs, sockets & signature…"),
            w * 0.5,
            top_content - 42.0,
            9.5,
            false,
            false,
            pal.text_secondary,
        );
    } else if let Some(det) = det_opt {
        let live_cpu = live_entry.map(|e| e.cpu_pct).unwrap_or(det.cpu_pct);
        let live_dr = live_entry.map(|e| e.disk_read_bytes_per_sec).unwrap_or(det.disk_read_rate);
        let live_dw = live_entry.map(|e| e.disk_write_bytes_per_sec).unwrap_or(det.disk_write_rate);

        match ui.proc_detail_tab {
            // ---------------- TAB 0: OVERVIEW ----------------
            0 => {
                // Row 1: 4 Calm KPI Tiles (CPU | MEMORY | THREADS | DISK I/O)
                let kpi_h = 56.0;
                let kpi_y = top_content - kpi_h;
                let gap = 6.0;
                let kw = (w - 40.0 - gap * 3.0) / 4.0;
                let kpis = [
                    (
                        "CPU",
                        format!("{:.1}%", live_cpu),
                        format!("U {} · S {}", format_cpu_time(det.user_time_secs), format_cpu_time(det.system_time_secs)),
                        if live_cpu >= 80.0 { pal.warn } else { pal.accent },
                    ),
                    (
                        "MEMORY",
                        format_bytes(det.phys_footprint_bytes),
                        format!("Peak {}", format_bytes(det.peak_phys_footprint_bytes)),
                        pal.text_primary,
                    ),
                    (
                        "THREADS",
                        format!("{}t", det.threads),
                        format!("{} FDs · {} sock", det.total_fds, det.total_sockets),
                        pal.text_primary,
                    ),
                    (
                        "DISK I/O",
                        format!("R {}", format_bytes(det.disk_read_bytes_total)),
                        format!("W {} · {}", format_bytes(det.disk_write_bytes_total), format_rate(live_dr + live_dw)),
                        pal.text_primary,
                    ),
                ];
                for (i, (lbl, big, small, val_col)) in kpis.iter().enumerate() {
                    let kx = 20.0 + i as f64 * (kw + gap);
                    c.fill_rounded_rect(kx, kpi_y, kw, kpi_h, 8.0, pal.well_bg);
                    c.stroke_rounded_rect(kx, kpi_y, kw, kpi_h, 8.0, 0.6, pal.border);
                    c.draw_text(lbl, kx + 9.0, kpi_y + kpi_h - 14.5, 7.6, true, pal.text_muted);
                    c.draw_mono(&trunc_label(big, 11), kx + 9.0, kpi_y + 22.0, 11.4, true, *val_col);
                    c.draw_text(&trunc_label(small, 17), kx + 9.0, kpi_y + 8.0, 7.4, false, pal.text_secondary);
                }

                // Row 2: Full Command Line card
                let cmd_h = 68.0;
                let cmd_y = kpi_y - 8.0 - cmd_h;
                c.fill_rounded_rect(20.0, cmd_y, w - 40.0, cmd_h, 8.0, pal.well_bg);
                c.stroke_rounded_rect(20.0, cmd_y, w - 40.0, cmd_h, 8.0, 0.6, pal.border);
                c.draw_text("COMMAND LINE", 30.0, cmd_y + cmd_h - 15.0, 7.8, true, pal.text_muted);
                if !det.cmdline.is_empty() {
                    draw_pill_button(
                        &c,
                        &mut hits,
                        &f_ui,
                        &pal,
                        CGRect::new(w - 68.0, cmd_y + cmd_h - 20.0, 40.0, 16.0),
                        "Copy",
                        false,
                        UiAction::CopyText(det.cmdline.clone()),
                    );
                }
                let cmd_lines = wrap_lines(
                    if det.cmdline.is_empty() { "Unavailable (restricted system process)" } else { &det.cmdline },
                    62,
                    3,
                );
                for (li, line) in cmd_lines.iter().enumerate() {
                    c.draw_mono(line, 30.0, cmd_y + cmd_h - 31.0 - li as f64 * 13.0, 8.1, false, pal.text_primary);
                }

                // Row 3: Paths, Parent & Signature card
                let path_h = 114.0;
                let path_y = cmd_y - 8.0 - path_h;
                c.fill_rounded_rect(20.0, path_y, w - 40.0, path_h, 8.0, pal.well_bg);
                c.stroke_rounded_rect(20.0, path_y, w - 40.0, path_h, 8.0, 0.6, pal.border);

                let exe_y = path_y + path_h - 20.0;
                c.draw_text("Binary", 30.0, exe_y, 8.4, true, pal.text_muted);
                let exe_disp = if det.exe_path.is_empty() { "—".into() } else { middle_trunc(&det.exe_path, 42) };
                c.draw_mono(&exe_disp, 92.0, exe_y, 8.0, false, pal.text_primary);
                if !det.exe_path.is_empty() {
                    draw_pill_button(
                        &c,
                        &mut hits,
                        &f_ui,
                        &pal,
                        CGRect::new(w - 76.0, exe_y - 3.5, 48.0, 16.0),
                        "Reveal",
                        false,
                        UiAction::RevealPath(det.exe_path.clone()),
                    );
                }

                let cwd_y = exe_y - 25.0;
                c.draw_text("Work Dir", 30.0, cwd_y, 8.4, true, pal.text_muted);
                let cwd_disp = if det.cwd.is_empty() { "—".into() } else { middle_trunc(&det.cwd, 42) };
                c.draw_mono(&cwd_disp, 92.0, cwd_y, 8.0, false, pal.text_primary);
                if !det.cwd.is_empty() {
                    draw_pill_button(
                        &c,
                        &mut hits,
                        &f_ui,
                        &pal,
                        CGRect::new(w - 76.0, cwd_y - 3.5, 48.0, 16.0),
                        "Reveal",
                        false,
                        UiAction::RevealPath(det.cwd.clone()),
                    );
                }

                let par_y = cwd_y - 25.0;
                c.draw_text("Parent", 30.0, par_y, 8.4, true, pal.text_muted);
                let par_lbl = if det.parent_name.is_empty() {
                    format!("PID {}", det.ppid)
                } else {
                    format!("{} (PID {})", trunc_label(&det.parent_name, 22), det.ppid)
                };
                if det.ppid > 0 {
                    draw_pill_button(
                        &c,
                        &mut hits,
                        &f_ui,
                        &pal,
                        CGRect::new(92.0, par_y - 3.5, 190.0, 17.0),
                        &par_lbl,
                        false,
                        UiAction::InspectProcess(det.ppid),
                    );
                } else {
                    c.draw_mono(&par_lbl, 92.0, par_y, 8.2, false, pal.text_secondary);
                }
                c.draw_text_right(
                    &format!("{} children", det.children.len()),
                    w - 30.0,
                    par_y,
                    8.2,
                    false,
                    false,
                    pal.text_secondary,
                );

                let sig_y = par_y - 25.0;
                c.draw_text("Identity", 30.0, sig_y, 8.4, true, pal.text_muted);
                let sig_txt = match (&det.signing_authority, &det.bundle_id) {
                    (Some(a), Some(b)) => format!("{} · {}", trunc_label(b, 22), trunc_label(a, 24)),
                    (Some(a), None) => trunc_label(a, 46),
                    (None, Some(b)) => trunc_label(b, 46),
                    (None, None) => "No code signature metadata".into(),
                };
                c.draw_text(&sig_txt, 92.0, sig_y, 8.2, false, pal.text_secondary);
                if det.is_hardened == Some(true) {
                    c.draw_text_right("Hardened", w - 30.0, sig_y, 7.8, false, true, pal.good);
                }

                // Row 4: Kernel & Memory Deep Counters (2-column grid)
                let cnt_h = (path_y - 8.0 - 60.0).max(96.0);
                let cnt_y = 60.0;
                c.fill_rounded_rect(20.0, cnt_y, w - 40.0, cnt_h, 8.0, pal.well_bg);
                c.stroke_rounded_rect(20.0, cnt_y, w - 40.0, cnt_h, 8.0, 0.6, pal.border);
                c.draw_text("KERNEL & MEMORY COUNTERS", 30.0, cnt_y + cnt_h - 15.0, 7.8, true, pal.text_muted);
                c.draw_text_right(
                    &format!("Scanned in {} ms", det.scan_ms),
                    w - 30.0,
                    cnt_y + cnt_h - 15.0,
                    7.6,
                    false,
                    false,
                    pal.text_muted,
                );

                let started_str = if det.start_time_unix > 0 {
                    chrono::DateTime::from_timestamp(det.start_time_unix, 0)
                        .map(|dt| dt.with_timezone(&Local).format("%b %d %H:%M:%S").to_string())
                        .unwrap_or_else(|| "—".into())
                } else {
                    "—".into()
                };

                let left_rows = [
                    ("Phys Footprint", format_bytes(det.phys_footprint_bytes)),
                    ("Peak Memory", format_bytes(det.peak_phys_footprint_bytes)),
                    ("Resident (RSS)", format_bytes(det.rss_bytes)),
                    ("Virtual Size", format_bytes(det.virtual_bytes)),
                    ("Started", started_str),
                ];
                let right_rows = [
                    ("Total CPU Time", format_cpu_time(det.total_cpu_secs)),
                    ("Ctx Switches", fmt_count_compact(det.context_switches)),
                    ("Page Faults", format!("{} ({} COW)", fmt_count_compact(det.page_faults), fmt_count_compact(det.cow_faults))),
                    ("Idle Wakeups", format!("{} ({} irq)", fmt_count_compact(det.idle_wakeups), fmt_count_compact(det.interrupt_wakeups))),
                    ("Nice / Priority", format!("nice {} · pri {}", det.nice, det.priority)),
                ];
                let mid_x = w * 0.5;
                let row_step = ((cnt_h - 26.0) / 5.0).clamp(15.0, 21.0);
                for (i, (k, v)) in left_rows.iter().enumerate() {
                    let ry = cnt_y + cnt_h - 32.0 - i as f64 * row_step;
                    c.draw_text(k, 30.0, ry, 8.2, false, pal.text_secondary);
                    c.draw_text_right(v, mid_x - 10.0, ry, 8.2, true, true, pal.text_primary);
                }
                c.fill_rect(mid_x, cnt_y + 10.0, 0.7, cnt_h - 30.0, pal.grid);
                for (i, (k, v)) in right_rows.iter().enumerate() {
                    let ry = cnt_y + cnt_h - 32.0 - i as f64 * row_step;
                    c.draw_text(k, mid_x + 12.0, ry, 8.2, false, pal.text_secondary);
                    c.draw_text_right(v, w - 30.0, ry, 8.2, true, true, pal.text_primary);
                }
            }

            // ---------------- TAB 1: OPEN FILES & FDs ----------------
            1 => {
                c.draw_text(
                    &format!(
                        "{} open file descriptors · showing {} files (locks & writes first) · click to Reveal",
                        det.total_fds,
                        det.open_files.len()
                    ),
                    24.0,
                    top_content - 14.0,
                    8.0,
                    false,
                    pal.text_secondary,
                );
                let box_h = top_content - 24.0 - 60.0;
                c.fill_rounded_rect(20.0, 60.0, w - 40.0, box_h, 8.0, pal.well_bg);
                c.stroke_rounded_rect(20.0, 60.0, w - 40.0, box_h, 8.0, 0.6, pal.border);

                if det.open_files.is_empty() {
                    c.draw_text_center(
                        "No user-accessible open files reported for this PID.",
                        w * 0.5,
                        60.0 + box_h * 0.5,
                        9.2,
                        false,
                        false,
                        pal.text_muted,
                    );
                } else {
                    let max_rows = ((box_h - 14.0) / 27.0).floor().max(1.0) as usize;
                    for (i, f) in det.open_files.iter().take(max_rows).enumerate() {
                        let ry = 60.0 + box_h - 28.0 - i as f64 * 27.0;
                        let r = CGRect::new(26.0, ry - 4.0, w - 52.0, 23.0);
                        if hovered(&f_ui, r) {
                            c.fill_rounded_rect(r.origin.x, r.origin.y, r.size.width, r.size.height, 5.0, pal.card_hover);
                        }
                        c.draw_mono(&format!("fd:{}", trunc_label(&f.fd, 5)), 32.0, ry + 3.0, 7.8, false, pal.text_muted);
                        let acc_col = if f.is_locked {
                            pal.warn
                        } else if f.access.starts_with('W') || f.access.starts_with("RW") {
                            pal.accent
                        } else {
                            pal.text_secondary
                        };
                        c.draw_mono(&f.access, 76.0, ry + 3.0, 7.8, true, acc_col);
                        c.draw_mono(&middle_trunc(&f.path, 46), 124.0, ry + 3.0, 8.0, false, pal.text_primary);
                        hits.push(HitRegion {
                            rect: r,
                            action: UiAction::RevealPath(f.path.clone()),
                        });
                    }
                }
            }

            // ---------------- TAB 2: NETWORK SOCKETS ----------------
            2 => {
                c.draw_text(
                    &format!(
                        "{} active network sockets & listening ports · click any endpoint to copy",
                        det.total_sockets
                    ),
                    24.0,
                    top_content - 14.0,
                    8.0,
                    false,
                    pal.text_secondary,
                );
                let box_h = top_content - 24.0 - 60.0;
                c.fill_rounded_rect(20.0, 60.0, w - 40.0, box_h, 8.0, pal.well_bg);
                c.stroke_rounded_rect(20.0, 60.0, w - 40.0, box_h, 8.0, 0.6, pal.border);

                if det.sockets.is_empty() {
                    c.draw_text_center(
                        "This process has no open TCP/UDP sockets.",
                        w * 0.5,
                        60.0 + box_h * 0.5,
                        9.2,
                        false,
                        false,
                        pal.text_muted,
                    );
                } else {
                    let max_rows = ((box_h - 14.0) / 27.0).floor().max(1.0) as usize;
                    for (i, s) in det.sockets.iter().take(max_rows).enumerate() {
                        let ry = 60.0 + box_h - 28.0 - i as f64 * 27.0;
                        let r = CGRect::new(26.0, ry - 4.0, w - 52.0, 23.0);
                        if hovered(&f_ui, r) {
                            c.fill_rounded_rect(r.origin.x, r.origin.y, r.size.width, r.size.height, 5.0, pal.card_hover);
                        }
                        c.draw_mono(&s.protocol, 32.0, ry + 3.0, 8.0, true, pal.text_muted);
                        let st_col = match s.state.as_str() {
                            "LISTEN" => pal.accent,
                            "ESTABLISHED" => pal.good,
                            _ => pal.text_secondary,
                        };
                        c.draw_mono(&trunc_label(&s.state, 11), 66.0, ry + 3.0, 7.6, true, st_col);
                        let endpoint = if s.remote.is_empty() {
                            s.local.clone()
                        } else {
                            format!("{} → {}", s.local, s.remote)
                        };
                        c.draw_mono(&middle_trunc(&endpoint, 42), 144.0, ry + 3.0, 8.0, false, pal.text_primary);
                        hits.push(HitRegion {
                            rect: r,
                            action: UiAction::CopyText(endpoint),
                        });
                    }
                }
            }

            // ---------------- TAB 3: TREE & ENVIRONMENT ----------------
            _ => {
                // Top card: Ancestor Chain + Direct Children (all clickable!)
                let tree_h = 136.0;
                let tree_y = top_content - tree_h;
                c.fill_rounded_rect(20.0, tree_y, w - 40.0, tree_h, 8.0, pal.well_bg);
                c.stroke_rounded_rect(20.0, tree_y, w - 40.0, tree_h, 8.0, 0.6, pal.border);
                c.draw_text("PROCESS LINEAGE (CLICK ANY PID TO INSPECT)", 30.0, tree_y + tree_h - 15.0, 7.8, true, pal.text_muted);

                let mut ax = 30.0;
                let ay = tree_y + tree_h - 42.0;
                for anc in det.ancestors.iter().rev().take(4).collect::<Vec<_>>().into_iter().rev() {
                    let lbl = format!("{} ({})", trunc_label(&anc.name, 11), anc.pid);
                    let bw = ((lbl.chars().count() as f64 * 5.6) + 14.0).clamp(58.0, 112.0);
                    if ax + bw < w - 30.0 {
                        draw_pill_button(
                            &c,
                            &mut hits,
                            &f_ui,
                            &pal,
                            CGRect::new(ax, ay, bw, 18.0),
                            &lbl,
                            false,
                            UiAction::InspectProcess(anc.pid),
                        );
                        ax += bw + 4.0;
                        if ax + 10.0 < w - 30.0 {
                            c.draw_text("›", ax, ay + 3.5, 10.0, true, pal.text_muted);
                            ax += 10.0;
                        }
                    }
                }
                if ax + 60.0 < w - 26.0 {
                    c.draw_text(&format!("{} ({})", trunc_label(&det.name, 14), det.pid), ax, ay + 4.0, 8.5, true, pal.accent);
                }

                c.draw_text(
                    &format!("DIRECT CHILDREN ({})", det.children.len()),
                    30.0,
                    tree_y + 72.0,
                    7.8,
                    true,
                    pal.text_muted,
                );
                if det.children.is_empty() {
                    c.draw_text("No child processes", 30.0, tree_y + 52.0, 8.4, false, pal.text_secondary);
                } else {
                    let mut cx = 30.0;
                    let mut cy = tree_y + 48.0;
                    for ch in det.children.iter().take(8) {
                        let lbl = format!("{} ({})", trunc_label(&ch.name, 12), ch.pid);
                        let bw = ((lbl.chars().count() as f64 * 5.6) + 14.0).clamp(64.0, 134.0);
                        if cx + bw > w - 30.0 {
                            cx = 30.0;
                            cy -= 24.0;
                        }
                        if cy < tree_y + 8.0 {
                            break;
                        }
                        draw_pill_button(
                            &c,
                            &mut hits,
                            &f_ui,
                            &pal,
                            CGRect::new(cx, cy, bw, 18.0),
                            &lbl,
                            false,
                            UiAction::InspectProcess(ch.pid),
                        );
                        cx += bw + 6.0;
                    }
                }

                // Bottom card: Environment Variables (secrets auto-redacted)
                let env_h = (tree_y - 8.0 - 60.0).max(120.0);
                let env_y = 60.0;
                c.fill_rounded_rect(20.0, env_y, w - 40.0, env_h, 8.0, pal.well_bg);
                c.stroke_rounded_rect(20.0, env_y, w - 40.0, env_h, 8.0, 0.6, pal.border);
                c.draw_text(
                    &format!("ENVIRONMENT ({} VARS · SECRETS AUTO-REDACTED)", det.total_env_vars),
                    30.0,
                    env_y + env_h - 15.0,
                    7.8,
                    true,
                    pal.text_muted,
                );
                if det.env_preview.is_empty() {
                    c.draw_text_center(
                        "Environment variables restricted or unavailable for this PID.",
                        w * 0.5,
                        env_y + env_h * 0.45,
                        8.8,
                        false,
                        false,
                        pal.text_muted,
                    );
                } else {
                    let max_rows = ((env_h - 26.0) / 18.5).floor().max(1.0) as usize;
                    for (i, (k, v)) in det.env_preview.iter().take(max_rows).enumerate() {
                        let ry = env_y + env_h - 33.0 - i as f64 * 18.5;
                        let r = CGRect::new(26.0, ry - 3.0, w - 52.0, 16.5);
                        if hovered(&f_ui, r) {
                            c.fill_rounded_rect(r.origin.x, r.origin.y, r.size.width, r.size.height, 4.0, pal.card_hover);
                        }
                        c.draw_mono(&trunc_label(k, 20), 32.0, ry, 7.8, true, pal.accent);
                        let is_redacted = v.contains("(redacted)");
                        c.draw_mono(
                            &trunc_label(v, 44),
                            150.0,
                            ry,
                            7.8,
                            false,
                            if is_redacted { pal.text_muted } else { pal.text_primary },
                        );
                        if !is_redacted {
                            hits.push(HitRegion {
                                rect: r,
                                action: UiAction::CopyText(format!("{k}={v}")),
                            });
                        }
                    }
                }
            }
        }
    } else {
        c.fill_rounded_rect(20.0, top_content - 70.0, w - 40.0, 66.0, 10.0, pal.well_bg);
        c.draw_text_center(
            &format!("PID {pid} has exited or could not be inspected."),
            w * 0.5,
            top_content - 42.0,
            9.5,
            false,
            false,
            pal.text_muted,
        );
    }

    // 3. Footer Action Strip (Copy Dossier | Reveal Binary | Quit | Force Quit with 2-click safety)
    c.fill_rect(20.0, 53.0, w - 40.0, 0.7, pal.grid);
    if let Some(toast) = &ui.copied_toast {
        c.draw_text(&trunc_label(toast, 34), 22.0, 30.0, 8.6, true, pal.good);
    } else if let Some(det) = det_opt {
        draw_pill_button(
            &c,
            &mut hits,
            &f_ui,
            &pal,
            CGRect::new(20.0, 22.0, 96.0, 23.0),
            "Copy Dossier",
            false,
            UiAction::CopyText(det.format_dossier()),
        );
        if !det.exe_path.is_empty() {
            draw_pill_button(
                &c,
                &mut hits,
                &f_ui,
                &pal,
                CGRect::new(122.0, 22.0, 96.0, 23.0),
                "Reveal Binary",
                false,
                UiAction::RevealPath(det.exe_path.clone()),
            );
        }
    }

    let self_pid = std::process::id() as i32;
    if pid > 1 && pid != self_pid {
        // Quit (SIGTERM) — 2-click armed confirmation
        let quit_rect = CGRect::new(w - 196.0, 22.0, 82.0, 23.0);
        if ui.armed_signal == Some((pid, false)) {
            c.fill_rounded_rect(quit_rect.origin.x, quit_rect.origin.y, quit_rect.size.width, quit_rect.size.height, 7.0, pal.warn.with_alpha(0.24));
            c.stroke_rounded_rect(quit_rect.origin.x, quit_rect.origin.y, quit_rect.size.width, quit_rect.size.height, 7.0, 0.9, pal.warn);
            c.draw_text_center("Confirm Quit", quit_rect.origin.x + quit_rect.size.width * 0.5, quit_rect.origin.y + 7.2, 8.6, false, true, pal.warn);
            hits.push(HitRegion { rect: quit_rect, action: UiAction::ConfirmSignalProcess(pid, false) });
        } else {
            draw_pill_button(&c, &mut hits, &f_ui, &pal, quit_rect, "Quit", false, UiAction::ArmSignalProcess(pid, false));
        }

        // Force Quit (SIGKILL) — 2-click armed confirmation
        let kill_rect = CGRect::new(w - 108.0, 22.0, 88.0, 23.0);
        if ui.armed_signal == Some((pid, true)) {
            c.fill_rounded_rect(kill_rect.origin.x, kill_rect.origin.y, kill_rect.size.width, kill_rect.size.height, 7.0, pal.crit);
            c.draw_text_center("Confirm Kill", kill_rect.origin.x + kill_rect.size.width * 0.5, kill_rect.origin.y + 7.2, 8.6, false, true, Rgba(1.0, 1.0, 1.0, 1.0));
            hits.push(HitRegion { rect: kill_rect, action: UiAction::ConfirmSignalProcess(pid, true) });
        } else {
            let hov = hovered(&f_ui, kill_rect);
            c.fill_rounded_rect(
                kill_rect.origin.x,
                kill_rect.origin.y,
                kill_rect.size.width,
                kill_rect.size.height,
                7.0,
                pal.crit.with_alpha(if hov { 0.24 } else { 0.12 }),
            );
            c.stroke_rounded_rect(kill_rect.origin.x, kill_rect.origin.y, kill_rect.size.width, kill_rect.size.height, 7.0, 0.8, pal.crit.with_alpha(0.55));
            c.draw_text_center("Force Quit", kill_rect.origin.x + kill_rect.size.width * 0.5, kill_rect.origin.y + 7.2, 8.6, false, true, pal.crit);
            hits.push(HitRegion { rect: kill_rect, action: UiAction::ArmSignalProcess(pid, true) });
        }
    }

    Some(RenderedFlyout {
        image: c.finish()?,
        hits,
        width: w,
        height: h,
    })
}

fn grade_color(pal: &ThemePalette, score: u8) -> Rgba {
    match score {
        90..=100 => pal.good,
        80..=89 => pal.accent,
        70..=79 => pal.warn,
        _ => pal.crit,
    }
}

fn draw_resize_grip(c: &Canvas, pal: &ThemePalette, w: f64, ui: &PanelUiState) {
    if !ui.detached {
        return;
    }
    let col = pal.text_muted.with_alpha(0.55);
    c.line(w - 14.0, 5.0, w - 5.0, 14.0, 1.1, col);
    c.line(w - 9.5, 5.0, w - 5.0, 9.5, 1.1, col);
}

fn draw_scrollbar_thumb(
    c: &Canvas,
    pal: &ThemePalette,
    x: f64,
    top_y: f64,
    track_h: f64,
    scroll: f64,
    max_scroll: f64,
) {
    if max_scroll <= 1.0 || track_h < 24.0 {
        return;
    }
    let visible_frac = (track_h / (track_h + max_scroll)).clamp(0.14, 0.9);
    let thumb_h = (track_h * visible_frac).max(20.0);
    let scroll_frac = (scroll / max_scroll).clamp(0.0, 1.0);
    let thumb_y = (top_y - thumb_h) - scroll_frac * (track_h - thumb_h);
    c.fill_rounded_rect(x, top_y - track_h, 3.0, track_h, 1.5, pal.well_bg.with_alpha(0.45));
    c.fill_rounded_rect(x, thumb_y, 3.0, thumb_h, 1.5, pal.text_muted.with_alpha(0.65));
}

pub fn devices_max_scroll(ui: &PanelUiState) -> f64 {
    let tab = ui.devices_tab.min(3);
    if tab == 3 {
        return 0.0;
    }
    let Some(s) = ui.devices_snapshot.as_ref() else {
        return 0.0;
    };
    let row_h = if tab == 1 { 34.0 } else { 26.0 };
    let total_content_h = match tab {
        0 => 22.0 + s.devices.len().max(1) as f64 * row_h + 10.0,
        1 => {
            let bus_h = s.buses.len() as f64 * row_h;
            let find_h = 22.0 + s.findings.len().max(1) as f64 * row_h;
            22.0 + bus_h + find_h + 12.0
        }
        _ => 22.0 + s.history_events.len().max(1) as f64 * row_h + 10.0,
    };
    let fixed_chrome_h = 12.0 + 84.0 + 8.0 + 26.0 + 8.0 + 12.0 + 38.0;
    let max_total_h = ui.panel_max_height.unwrap_or(560.0).clamp(280.0, 960.0);
    let body_h = total_content_h.min((max_total_h - fixed_chrome_h).max(120.0));
    (total_content_h - body_h).max(0.0)
}

fn render_devices_panel(
    cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = ui.panel_width_override.unwrap_or(PANEL_WIDTH).clamp(320.0, 680.0);
    let extra_chars = ((w - PANEL_WIDTH) / 5.4).max(0.0) as usize;
    let snap = ui.devices_snapshot.as_ref();
    let tab = ui.devices_tab.min(3);

    let row_h = if tab == 1 { 34.0 } else { 26.0 };
    let total_content_h = match (snap, tab) {
        (_, 3) => {
            let live_h = if ui.mesh_active_peer_id.is_some() { 124.0 } else { 0.0 };
            let paired_h = 24.0 + ui.mesh_paired_peers.len().max(1) as f64 * 28.0;
            let disc_h = 26.0 + ui.mesh_discovered_peers.len().max(1) as f64 * 28.0;
            (28.0 + live_h + paired_h + disc_h + 12.0).max(200.0)
        }
        (None, _) => 64.0,
        (Some(s), 0) => 22.0 + s.devices.len().max(1) as f64 * row_h + 10.0,
        (Some(s), 1) => {
            let bus_h = s.buses.len() as f64 * row_h;
            let find_h = 22.0 + s.findings.len().max(1) as f64 * row_h;
            22.0 + bus_h + find_h + 12.0
        }
        (Some(s), _) => 22.0 + s.history_events.len().max(1) as f64 * row_h + 10.0,
    };

    let hero_h = 84.0;
    let tab_h = 26.0;
    let fixed_chrome_h = 12.0 + hero_h + 8.0 + tab_h + 8.0 + 12.0 + 38.0;
    let max_total_h = ui.panel_max_height.unwrap_or(560.0).clamp(280.0, 960.0);
    let body_h = total_content_h.min((max_total_h - fixed_chrome_h).max(120.0));
    let max_scroll = (total_content_h - body_h).max(0.0);
    let scroll = ui.scroll_offset.clamp(0.0, max_scroll);
    let h = fixed_chrome_h + body_h;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let mut flyouts = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    // 1. Hero Connection Tree Grade Card
    c.draw_glass_card(10.0, y - hero_h, w - 20.0, hero_h, 10.0, pal.card_bg, pal.border, pal.specular);
    let (score, grade_lbl, subtitle, total, opt_n, warn_n, crit_n) = if let Some(s) = snap {
        (
            s.overall_score,
            s.overall_grade.as_str(),
            s.bottleneck_summary.as_str(),
            s.total_devices,
            s.optimal_count,
            s.warn_count,
            s.critical_count,
        )
    } else {
        (100, "…", "Scanning system buses…", 0, 0, 0, 0)
    };
    let gcol = grade_color(pal, score);
    let ring_cx = 48.0;
    let ring_cy = y - hero_h * 0.5;
    c.draw_ring_gauge(ring_cx, ring_cy, 25.0, 4.8, (score as f64 / 100.0).clamp(0.05, 1.0), pal.well_bg, gcol);
    c.draw_text_center(grade_lbl, ring_cx, ring_cy + 1.0, 18.0, false, true, pal.text_primary);
    c.draw_text_center(&format!("{score}"), ring_cx, ring_cy - 11.5, 8.8, true, true, gcol);

    c.draw_text_semibold("Connection Tree", 86.0, y - 24.0, 12.8, pal.text_primary);
    let ref_lbl = if ui.busy_devices { "Scanning…" } else { "Refresh" };
    draw_pill_button(
        &c,
        &mut hits,
        ui,
        pal,
        CGRect::new(w - 82.0, y - 27.0, 62.0, 18.0),
        ref_lbl,
        ui.busy_devices,
        UiAction::RefreshDevices,
    );
    c.draw_text(&trunc_label(subtitle, 39 + extra_chars), 86.0, y - 41.0, 9.6, false, pal.text_secondary);

    let pills = [
        (format!("{total} dev"), pal.text_secondary),
        (format!("{opt_n} A"), pal.good),
        (format!("{warn_n} warn"), pal.warn),
        (format!("{crit_n} crit"), pal.crit),
    ];
    let mut px = 86.0;
    for (lbl, pcol) in pills {
        let pw = (lbl.len() as f64 * 5.6 + 14.0).max(40.0);
        c.fill_rounded_rect(px, y - 70.0, pw, 16.5, 5.0, pal.well_bg);
        c.draw_text_center(&lbl, px + pw * 0.5, y - 65.5, 8.2, true, true, pcol);
        px += pw + 5.0;
    }
    y -= hero_h + 8.0;

    // 2. Sub-tabs: Tree · Grades · History · Peers
    let tab_w = (w - 32.0) / 4.0;
    for (ti, tlabel) in ["Tree", "Grades", "History", "Peers"].iter().enumerate() {
        let tx = 10.0 + ti as f64 * (tab_w + 4.0);
        draw_pill_button(
            &c,
            &mut hits,
            ui,
            pal,
            CGRect::new(tx, y - tab_h, tab_w, tab_h - 4.0),
            tlabel,
            tab == ti,
            UiAction::SelectDevicesTab(ti),
        );
    }
    y -= tab_h + 8.0;

    // 3. Scrollable Content Card
    let card_bottom = y - body_h;
    c.draw_glass_card(10.0, card_bottom, w - 20.0, body_h, 10.0, pal.card_bg, pal.border, pal.specular);
    let inner_top = y - 16.0;
    let clip_bottom = card_bottom + 8.0;
    let sb_pad = if max_scroll > 1.0 { 7.0 } else { 0.0 };
    let right_x = w - 22.0 - sb_pad;

    match (snap, tab) {
        (_, 3) => {
            // Mesh Peers (Bonjour + Tailscale / Manual IP · Live Encrypted Telemetry)
            c.draw_text("MESH PEERS (_ostatmenus._tcp)", 22.0, inner_top, 9.0, true, pal.text_muted);
            draw_pill_button(
                &c,
                &mut hits,
                ui,
                pal,
                CGRect::new(right_x - 118.0, inner_top - 4.0, 56.0, 18.0),
                if ui.busy_mesh_scan { "…" } else { "Scan" },
                ui.busy_mesh_scan,
                UiAction::ScanMeshPeers,
            );
            draw_pill_button(
                &c,
                &mut hits,
                ui,
                pal,
                CGRect::new(right_x - 58.0, inner_top - 4.0, 58.0, 18.0),
                "+ Pair",
                true,
                UiAction::PromptPairMeshPeer(String::new(), ostat_core::peer_mesh::DEFAULT_PEER_PORT),
            );
            let mut py = inner_top - 22.0;

            if let Some(active_id) = &ui.mesh_active_peer_id {
                let card_h = 112.0;
                if py - card_h >= clip_bottom {
                    c.fill_rounded_rect(18.0, py - card_h, w - 36.0 - sb_pad, card_h, 8.0, pal.well_bg);
                    let rs = ui.mesh_remote_state.as_ref();
                    let host_name = rs
                        .and_then(|r| r.host.as_ref().map(|h| h.name.as_str()))
                        .or_else(|| ui.mesh_paired_peers.iter().find(|p| &p.id == active_id).map(|p| p.name.as_str()))
                        .unwrap_or("Remote Peer");
                    let is_conn = rs.map(|r| r.connected).unwrap_or(false);
                    let lat = rs.map(|r| r.latency_ms).unwrap_or(0);
                    c.fill_circle(28.0, py - 14.0, 3.8, if is_conn { pal.good } else { pal.warn });
                    c.draw_text_semibold(&trunc_label(host_name, 26), 37.0, py - 18.0, 10.6, pal.text_primary);
                    let status_lbl = if is_conn { format!("LIVE · {lat}ms") } else { "Connecting…".to_string() };
                    c.draw_text_right(&status_lbl, right_x - 52.0, py - 18.0, 8.2, true, true, if is_conn { pal.good } else { pal.warn });
                    draw_pill_button(
                        &c,
                        &mut hits,
                        ui,
                        pal,
                        CGRect::new(right_x - 46.0, py - 22.0, 40.0, 16.0),
                        "Stop",
                        false,
                        UiAction::DisconnectMeshPeer,
                    );

                    if let Some(s) = rs.and_then(|r| r.snapshot.as_ref()) {
                        let gpu_pct = s.gpu.devices.first().map(|g| g.device_utilization_pct).unwrap_or(0.0);
                        let batt_lbl = if s.battery.present {
                            format!("{:.0}%", s.battery.percentage)
                        } else {
                            "AC".to_string()
                        };
                        let temp_lbl = s
                            .sensors
                            .cpu_temp_c
                            .map(|t| cfg.format_temp(t))
                            .unwrap_or_else(|| "—".to_string());
                        c.draw_mono(
                            &format!("CPU {:4.1}%  ·  GPU {:4.1}%  ·  RAM {:4.1}%", s.cpu.total_pct, gpu_pct, s.memory.used_pct),
                            26.0,
                            py - 38.0,
                            8.8,
                            true,
                            pal.text_primary,
                        );
                        c.draw_mono(
                            &format!(
                                "NET ▼ {}  ▲ {}  ·  BATT {}  ·  {}",
                                format_rate(s.network.total_rx_bytes_per_sec),
                                format_rate(s.network.total_tx_bytes_per_sec),
                                batt_lbl,
                                temp_lbl
                            ),
                            26.0,
                            py - 54.0,
                            8.2,
                            false,
                            pal.text_secondary,
                        );
                        c.draw_mono(
                            &format!(
                                "DISK R {}  W {}  ·  Health {}/100 ({})",
                                format_rate(s.disks.activity.read_bytes_per_sec),
                                format_rate(s.disks.activity.write_bytes_per_sec),
                                s.insights.health_score,
                                s.insights.grade
                            ),
                            26.0,
                            py - 69.0,
                            8.2,
                            false,
                            pal.text_secondary,
                        );
                        if let Some(hist_cpu) = rs.map(|r| r.history.cpu.iter().map(|(u, sy)| u + sy).collect::<Vec<f64>>()) {
                            if hist_cpu.len() >= 2 {
                                let sp_rect = CGRect::new(26.0, py - 104.0, w - 52.0 - sb_pad, 28.0);
                                c.draw_smooth_area_chart(sp_rect, &hist_cpu, 100.0, pal.cpu_user, 0.28);
                            }
                        }
                    } else if let Some(err) = rs.and_then(|r| r.error.as_deref()) {
                        c.draw_text(&trunc_label(err, 52), 26.0, py - 44.0, 8.6, false, pal.warn);
                    } else {
                        c.draw_text("Establishing X25519 + ChaCha20-Poly1305 session…", 26.0, py - 44.0, 8.8, false, pal.text_secondary);
                    }
                    py -= card_h + 10.0;
                }
            }

            c.draw_text(&format!("PAIRED NODES ({})", ui.mesh_paired_peers.len()), 22.0, py, 8.6, true, pal.text_muted);
            py -= 14.0;
            if ui.mesh_paired_peers.is_empty() {
                c.draw_text("No paired nodes yet. Click Scan or + Pair to add an iPhone, iPad, TV or Mac.", 22.0, py - 6.0, 8.8, false, pal.text_secondary);
                py -= 26.0;
            } else {
                for p in &ui.mesh_paired_peers {
                    if py - 24.0 < clip_bottom {
                        break;
                    }
                    let is_act = ui.mesh_active_peer_id.as_deref() == Some(p.id.as_str());
                    let r = CGRect::new(18.0, py - 22.0, w - 36.0 - sb_pad, 24.0);
                    c.fill_rounded_rect(r.origin.x, r.origin.y, r.size.width, r.size.height, 6.0, if is_act { pal.pill_active.with_alpha(0.32) } else { pal.well_bg });
                    c.draw_text(&trunc_label(&p.name, 20), 26.0, py - 13.0, 9.4, true, pal.text_primary);
                    c.draw_mono(&format!("{}:{}", p.last_host, p.last_port), 152.0, py - 13.0, 8.0, false, pal.text_muted);
                    draw_pill_button(
                        &c,
                        &mut hits,
                        ui,
                        pal,
                        CGRect::new(right_x - 74.0, py - 19.0, 46.0, 17.0),
                        if is_act { "Live" } else { "View" },
                        is_act,
                        if is_act { UiAction::DisconnectMeshPeer } else { UiAction::ConnectMeshPeer(p.id.clone()) },
                    );
                    draw_pill_button(
                        &c,
                        &mut hits,
                        ui,
                        pal,
                        CGRect::new(right_x - 24.0, py - 19.0, 20.0, 17.0),
                        "×",
                        false,
                        UiAction::RevokeMeshPeer(p.id.clone()),
                    );
                    py -= 28.0;
                }
            }

            py -= 4.0;
            if py - 24.0 >= clip_bottom {
                c.draw_text(&format!("DISCOVERED VIA BONJOUR ({})", ui.mesh_discovered_peers.len()), 22.0, py, 8.6, true, pal.text_muted);
                py -= 14.0;
                if ui.mesh_discovered_peers.is_empty() {
                    c.draw_text(
                        if ui.busy_mesh_scan { "Scanning _ostatmenus._tcp on local network…" } else { "Click Scan to discover nearby OpenStatMenus devices." },
                        22.0,
                        py - 6.0,
                        8.8,
                        false,
                        pal.text_secondary,
                    );
                } else {
                    for d in &ui.mesh_discovered_peers {
                        if py - 24.0 < clip_bottom {
                            break;
                        }
                        let r = CGRect::new(18.0, py - 22.0, w - 36.0 - sb_pad, 24.0);
                        c.fill_rounded_rect(r.origin.x, r.origin.y, r.size.width, r.size.height, 6.0, pal.well_bg);
                        c.draw_text(&trunc_label(&d.name, 20), 26.0, py - 13.0, 9.4, false, pal.text_primary);
                        c.draw_mono(&format!("{}:{}", d.host, d.port), 152.0, py - 13.0, 8.0, false, pal.text_muted);
                        draw_pill_button(
                            &c,
                            &mut hits,
                            ui,
                            pal,
                            CGRect::new(right_x - 52.0, py - 19.0, 48.0, 17.0),
                            "Pair",
                            true,
                            UiAction::PromptPairMeshPeer(d.host.clone(), d.port),
                        );
                        py -= 28.0;
                    }
                }
            }
        }
        (None, _) => {
            c.draw_text("Enumerating Thunderbolt, USB, NVMe, PCIe, Display, Audio & BT…", 22.0, inner_top - 18.0, 9.5, false, pal.text_secondary);
            c.draw_text("Click Refresh to trigger an immediate scan.", 22.0, inner_top - 38.0, 9.2, false, pal.text_muted);
        }
        (Some(s), 0) => {
            c.draw_text(&format!("DEVICE TREE ({})", s.devices.len()), 22.0, inner_top, 9.0, true, pal.text_muted);
            c.draw_text_right("LINK · GRADE", right_x, inner_top, 9.0, true, false, pal.text_muted);
            for (i, d) in s.devices.iter().enumerate() {
                let ry = inner_top - 12.0 - (i + 1) as f64 * row_h + 10.0 + scroll;
                if ry + row_h - 4.0 > inner_top - 6.0 || ry < clip_bottom {
                    continue;
                }
                let row_rect = CGRect::new(16.0, ry - 4.0, w - 32.0 - sb_pad, row_h - 2.0);
                let is_sel = ui.selected_device_id.as_deref() == Some(d.id.as_str())
                    && ui.active_flyout == Some(DetailChartKind::DeviceInspector);
                if is_sel || hovered(ui, row_rect) {
                    c.fill_rounded_rect(
                        row_rect.origin.x,
                        row_rect.origin.y,
                        row_rect.size.width,
                        row_rect.size.height,
                        6.0,
                        if is_sel { pal.pill_active.with_alpha(0.35) } else { pal.card_hover },
                    );
                }
                hits.push(HitRegion {
                    rect: row_rect,
                    action: UiAction::SelectDevice(d.id.clone()),
                });

                let indent = (d.depth as f64 * 12.0).min(48.0);
                if d.depth > 0 {
                    c.line(22.0 + indent - 8.0, ry + 13.0, 22.0 + indent - 8.0, ry + 5.0, 0.9, pal.border);
                    c.line(22.0 + indent - 8.0, ry + 5.0, 22.0 + indent - 2.0, ry + 5.0, 0.9, pal.border);
                }
                let bx = 22.0 + indent;
                c.fill_rounded_rect(bx, ry + 0.5, 30.0, 14.0, 4.0, pal.well_bg);
                c.draw_text_center(d.bus.short(), bx + 15.0, ry + 3.2, 7.6, true, true, pal.accent);

                let max_chars = (28usize + extra_chars).saturating_sub(d.depth as usize * 2);
                c.draw_text(&trunc_label(&d.name, max_chars), bx + 36.0, ry + 3.5, 10.0, false, pal.text_primary);

                if let Some(spd) = &d.link_speed_label {
                    c.draw_text_right(&trunc_label(spd, 16 + extra_chars / 2), right_x - 26.0, ry + 3.5, 8.8, true, false, pal.text_secondary);
                }
                let dcol = grade_color(pal, d.score);
                c.fill_rounded_rect(right_x - 20.0, ry + 0.5, 22.0, 14.5, 4.5, dcol.with_alpha(0.22));
                c.draw_text_center(&d.grade, right_x - 9.0, ry + 3.2, 8.2, true, true, dcol);
            }
        }
        (Some(s), 1) => {
            c.draw_text("BUS HEALTH", 22.0, inner_top, 9.0, true, pal.text_muted);
            c.draw_text_right("SCORE", right_x, inner_top, 9.0, true, false, pal.text_muted);
            let mut cy = inner_top - 10.0 + scroll;
            let bar_x = 185.0 + (w - PANEL_WIDTH) * 0.25;
            let bar_w = (right_x - bar_x).max(80.0);
            for b in &s.buses {
                cy -= row_h;
                if cy + row_h - 4.0 <= inner_top - 6.0 && cy >= clip_bottom {
                    let bc = grade_color(pal, b.avg_score);
                    c.draw_text_semibold(&b.label, 22.0, cy + 14.0, 10.0, pal.text_primary);
                    c.draw_text(&format!("{} dev · {} degraded", b.count, b.degraded_count), 22.0, cy + 3.0, 8.4, false, pal.text_muted);
                    c.draw_text_right(&format!("{} ({})", b.grade, b.avg_score), right_x, cy + 14.0, 9.4, true, true, bc);
                    let frac = (b.avg_score as f64 / 100.0).clamp(0.05, 1.0);
                    c.fill_rounded_rect(bar_x, cy + 4.0, bar_w, 5.0, 2.5, pal.well_bg);
                    c.fill_rounded_rect(bar_x, cy + 4.0, bar_w * frac, 5.0, 2.5, bc);
                }
            }
            cy -= 18.0;
            if cy + 16.0 <= inner_top - 4.0 && cy >= clip_bottom {
                c.draw_text(&format!("OPTIMIZATION ADVICE ({})", s.findings.len()), 22.0, cy + 6.0, 9.0, true, pal.text_muted);
            }
            if s.findings.is_empty() {
                cy -= row_h;
                if cy + row_h - 4.0 <= inner_top - 6.0 && cy >= clip_bottom {
                    c.draw_text("No bottlenecks detected — tree is running optimally.", 22.0, cy + 10.0, 9.4, false, pal.good);
                }
            } else {
                for f in &s.findings {
                    cy -= row_h;
                    if cy + row_h - 4.0 > inner_top - 6.0 || cy < clip_bottom {
                        continue;
                    }
                    let fc = match f.severity {
                        ostat_core::devices::FindingSeverity::Critical => pal.crit,
                        ostat_core::devices::FindingSeverity::Warn => pal.warn,
                        ostat_core::devices::FindingSeverity::Info => pal.accent,
                        ostat_core::devices::FindingSeverity::Optimal => pal.good,
                    };
                    c.fill_rounded_rect(22.0, cy + 6.0, 6.0, 18.0, 3.0, fc);
                    c.draw_text_semibold(&trunc_label(&format!("{}: {}", f.device_name, f.title), 42 + extra_chars), 34.0, cy + 14.0, 9.4, pal.text_primary);
                    c.draw_text(&trunc_label(&f.recommendation, 52 + extra_chars), 34.0, cy + 3.0, 8.2, false, pal.text_secondary);
                }
            }
        }
        (Some(s), _) => {
            c.draw_text(&format!("DEVICE HISTORICS ({})", s.history_events.len()), 22.0, inner_top, 9.0, true, pal.text_muted);
            c.draw_text_right("EVENT", right_x, inner_top, 9.0, true, false, pal.text_muted);
            if s.history_events.is_empty() {
                c.draw_text("No plug/link/grade changes recorded yet.", 22.0, inner_top - 28.0, 9.5, false, pal.text_secondary);
                c.draw_text("Future connects, disconnects & downgrades log here.", 22.0, inner_top - 46.0, 8.6, false, pal.text_muted);
            } else {
                for (i, ev) in s.history_events.iter().enumerate() {
                    let ry = inner_top - 12.0 - (i + 1) as f64 * row_h + 10.0 + scroll;
                    if ry + row_h - 4.0 > inner_top - 6.0 || ry < clip_bottom {
                        continue;
                    }
                    let ts = ev.timestamp.with_timezone(&Local).format("%H:%M").to_string();
                    let ec = match ev.kind {
                        ostat_core::devices::DeviceEventKind::Connected | ostat_core::devices::DeviceEventKind::LinkUpgrade => pal.good,
                        ostat_core::devices::DeviceEventKind::Disconnected | ostat_core::devices::DeviceEventKind::LinkDowngrade => pal.crit,
                        ostat_core::devices::DeviceEventKind::GradeChange => pal.warn,
                    };
                    c.draw_mono(&ts, 22.0, ry + 4.0, 8.4, false, pal.text_muted);
                    c.draw_text(&trunc_label(&ev.device_name, 22 + extra_chars / 2), 58.0, ry + 4.0, 9.4, false, pal.text_primary);
                    c.draw_text_right(&trunc_label(&format!("{} · {}", ev.kind.label(), ev.detail), 22 + extra_chars / 2), right_x, ry + 4.0, 8.2, true, false, ec);
                }
            }
        }
    }

    draw_scrollbar_thumb(&c, pal, w - 16.0, inner_top - 10.0, (inner_top - 10.0) - clip_bottom, scroll, max_scroll);
    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    draw_resize_grip(&c, pal, w, ui);
    let _ = &mut flyouts;

    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts,
        width: w,
        height: h,
    })
}

fn render_device_inspector_flyout(
    _snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    cfg: &AppConfig,
    ui: &PanelUiState,
    hover_pos: Option<(f64, f64)>,
) -> Option<RenderedFlyout> {
    let pal = cfg.theme.palette();
    let w = 456.0;
    let h = 500.0;
    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let f_ui = PanelUiState {
        hover_pos,
        ..PanelUiState::default()
    };

    c.draw_liquid_glass_shell(w, h, 18.0, pal.window_tint, pal.border, pal.specular, pal.is_light);
    c.draw_glass_card(10.0, 10.0, w - 20.0, h - 20.0, 12.0, pal.card_bg, pal.border, pal.specular);

    let snap = ui.devices_snapshot.as_ref();
    let dev = snap.and_then(|s| {
        ui.selected_device_id
            .as_deref()
            .and_then(|id| s.devices.iter().find(|d| d.id == id))
            .or_else(|| s.devices.first())
    });

    // Copy JSON + Close buttons
    draw_pill_button(
        &c,
        &mut hits,
        &f_ui,
        &pal,
        CGRect::new(w - 86.0, h - 39.0, 40.0, 20.0),
        "JSON",
        false,
        UiAction::CopyFlyoutJson,
    );
    let close_rect = CGRect::new(w - 40.0, h - 40.0, 22.0, 22.0);
    if hovered(&f_ui, close_rect) {
        c.fill_rounded_rect(close_rect.origin.x, close_rect.origin.y, 22.0, 22.0, 6.0, pal.card_hover);
    }
    c.draw_text_center("×", close_rect.origin.x + 11.0, close_rect.origin.y + 5.5, 13.0, false, true, pal.text_secondary);
    hits.push(HitRegion {
        rect: close_rect,
        action: UiAction::CloseFlyout,
    });

    let Some(d) = dev else {
        c.draw_text_semibold("Device Inspector", 22.0, h - 32.0, 13.0, pal.text_primary);
        c.draw_text("Select any enumerated device to inspect link data & usage.", 22.0, h - 62.0, 9.8, false, pal.text_secondary);
        return Some(RenderedFlyout {
            image: c.finish()?,
            hits,
            width: w,
            height: h,
        });
    };

    let dcol = grade_color(&pal, d.score);
    c.fill_rounded_rect(22.0, h - 42.0, 38.0, 20.0, 5.0, dcol.with_alpha(0.22));
    c.draw_text_center(&d.grade, 41.0, h - 36.0, 11.0, true, true, dcol);
    c.draw_text_semibold(&trunc_label(&d.name, 34), 68.0, h - 34.0, 12.8, pal.text_primary);
    c.draw_text(
        &format!(
            "{} · Depth {} · Score {}/100{}",
            d.bus.label(),
            d.depth,
            d.score,
            if d.bandwidth_share_count >= 2 { format!(" · {} peers", d.bandwidth_share_count - 1) } else { String::new() }
        ),
        68.0,
        h - 49.0,
        8.8,
        false,
        pal.text_secondary,
    );

    // Link speed vs capability bar
    let mut y = h - 72.0;
    c.fill_rounded_rect(20.0, y - 36.0, w - 40.0, 36.0, 8.0, pal.well_bg);
    let neg_lbl = d
        .link_speed_label
        .clone()
        .or_else(|| d.negotiated_mbps.map(ostat_core::devices::format_mbps))
        .unwrap_or_else(|| "Enumerated".to_string());
    let cap_lbl = d
        .capable_mbps
        .map(ostat_core::devices::format_mbps)
        .unwrap_or_else(|| "Native".to_string());
    c.draw_text(&format!("Link: {neg_lbl}"), 30.0, y - 16.0, 9.5, true, pal.text_primary);
    c.draw_text_right(&format!("Capable: {cap_lbl}"), w - 30.0, y - 16.0, 9.0, false, true, pal.text_secondary);
    let frac = match (d.negotiated_mbps, d.capable_mbps) {
        (Some(n), Some(cap)) if cap > 0.0 => (n / cap).clamp(0.04, 1.0),
        _ => (d.score as f64 / 100.0).clamp(0.05, 1.0),
    };
    c.fill_rounded_rect(30.0, y - 29.0, w - 60.0, 6.0, 3.0, pal.card_bg);
    c.fill_rounded_rect(30.0, y - 29.0, (w - 60.0) * frac, 6.0, 3.0, dcol);
    y -= 48.0;

    // Live Usage Over Time chart tailored to this device's bus & subsystem
    let nl = d.name.to_ascii_lowercase();
    let is_net_dev = d.bus == ostat_core::devices::DeviceBus::Network
        || nl.contains("lan")
        || nl.contains("ethernet")
        || nl.contains("wi-fi")
        || nl.contains("wifi");
    let is_storage_dev = matches!(
        d.bus,
        ostat_core::devices::DeviceBus::Nvme | ostat_core::devices::DeviceBus::Share
    ) || nl.contains("ssd")
        || nl.contains("nvme")
        || nl.contains("disk");
    let is_display_dev = d.bus == ostat_core::devices::DeviceBus::Display;
    let pts = snap
        .and_then(|s| s.device_history.get(&d.id))
        .map(|v| v.as_slice())
        .unwrap_or(&[]);
    let power_series: Vec<f64> = pts.iter().filter_map(|p| p.power_ma.map(|m| m as f64)).collect();

    let (usage_title, usage_vals, usage_max, usage_col, fmt_val): (
        &str,
        Vec<f64>,
        f64,
        Rgba,
        fn(f64) -> String,
    ) = if is_net_dev {
        let v: Vec<f64> = hist.network.iter().map(|&(rx, tx)| rx + tx).collect();
        let mx = v.iter().copied().fold(1024.0, f64::max) * 1.15;
        ("USAGE OVER TIME · NETWORK I/O", v, mx, pal.accent, |x| format_rate(x))
    } else if is_storage_dev {
        let v: Vec<f64> = hist.disk_io.iter().map(|&(r, wr)| r + wr).collect();
        let mx = v.iter().copied().fold(1024.0, f64::max) * 1.15;
        ("USAGE OVER TIME · STORAGE I/O", v, mx, pal.good, |x| format_rate(x))
    } else if is_display_dev {
        let v: Vec<f64> = hist.gpu.iter().copied().collect();
        ("USAGE OVER TIME · GPU ACTIVITY", v, 100.0, pal.gpu, |x| format!("{x:.0}%"))
    } else if power_series.len() >= 2 {
        let mx = power_series.iter().copied().fold(500.0, f64::max) * 1.15;
        ("USAGE OVER TIME · BUS POWER", power_series, mx, pal.warn, |x| format!("{x:.0} mA"))
    } else {
        // Real host subsystem activity (CPU + Bus I/O) for USB/TB/Audio/Camera/BT devices
        let v: Vec<f64> = hist.cpu.iter().map(|&(u, s)| (u + s).min(100.0)).collect();
        ("USAGE OVER TIME · BUS & HOST ACTIVITY", v, 100.0, dcol, |x| format!("{x:.1}%"))
    };

    c.draw_text(usage_title, 22.0, y - 2.0, 8.8, true, pal.text_muted);
    let now_u = usage_vals.last().copied().unwrap_or(0.0);
    let avg_u = if usage_vals.is_empty() { 0.0 } else { usage_vals.iter().sum::<f64>() / usage_vals.len() as f64 };
    let pk_u = usage_vals.iter().copied().fold(0.0f64, f64::max);
    c.draw_text_right(
        &format!("Now {} · Avg {} · Peak {}", fmt_val(now_u), fmt_val(avg_u), fmt_val(pk_u)),
        w - 22.0,
        y - 2.0,
        8.2,
        true,
        false,
        usage_col,
    );

    let chart_rect = CGRect::new(20.0, y - 78.0, w - 40.0, 68.0);
    c.fill_rounded_rect(chart_rect.origin.x, chart_rect.origin.y, chart_rect.size.width, chart_rect.size.height, 8.0, pal.well_bg);
    if usage_vals.len() >= 2 {
        c.draw_smooth_area_chart(chart_rect, &usage_vals, usage_max.max(1.0), usage_col, 0.30);
        if let Some((hx, hy)) = hover_pos {
            let mut h_ui = f_ui;
            h_ui.hover_pos = Some((hx, hy));
            draw_chart_hover_overlay(&c, &h_ui, &pal, chart_rect, &usage_vals, usage_max.max(1.0), usage_col, |v| fmt_val(v));
        }
    } else {
        c.draw_text_center(
            &format!("Collecting live usage · Grade {} ({}/100)", d.grade, d.score),
            chart_rect.origin.x + chart_rect.size.width * 0.5,
            chart_rect.origin.y + 30.0,
            9.0,
            false,
            false,
            pal.text_secondary,
        );
    }
    y -= 94.0;

    // Device Findings
    c.draw_text("CONNECTION ANALYSIS", 22.0, y - 2.0, 8.8, true, pal.text_muted);
    y -= 10.0;
    if d.findings.is_empty() {
        c.fill_rounded_rect(20.0, y - 28.0, w - 40.0, 26.0, 6.0, pal.good.with_alpha(0.14));
        c.draw_text("Optimal connection — no speed, depth, or contention penalties.", 30.0, y - 19.0, 9.0, false, pal.good);
        y -= 40.0;
    } else {
        for f in d.findings.iter().take(3) {
            c.fill_rounded_rect(20.0, y - 34.0, w - 40.0, 32.0, 6.0, pal.warn.with_alpha(0.14));
            c.draw_text_semibold(&trunc_label(&format!("{} (−{} pts)", f.title, f.penalty), 48), 30.0, y - 14.0, 9.0, pal.warn);
            c.draw_text(&trunc_label(&f.recommendation, 58), 30.0, y - 27.0, 8.2, false, pal.text_secondary);
            y -= 44.0;
        }
    }

    // Metadata key-value pairs
    c.draw_text("ENUMERATED DATA", 22.0, y - 2.0, 8.8, true, pal.text_muted);
    y -= 16.0;
    for (k, v) in d.kv_details.iter().take(8) {
        if y < 26.0 {
            break;
        }
        c.draw_text(k, 24.0, y - 10.0, 8.8, false, pal.text_secondary);
        c.draw_text_right(&trunc_label(v, 36), w - 24.0, y - 10.0, 8.8, true, false, pal.text_primary);
        y -= 17.0;
    }

    Some(RenderedFlyout {
        image: c.finish()?,
        hits,
        width: w,
        height: h,
    })
}

fn draw_inline_sensor_spark(
    c: &Canvas,
    pal: &ThemePalette,
    rect: CGRect,
    values: &[f64],
    max_val: f64,
    col: Rgba,
) {
    c.fill_rounded_rect(rect.origin.x, rect.origin.y, rect.size.width, rect.size.height, 2.5, pal.well_bg.with_alpha(0.75));
    if values.len() >= 2 {
        c.draw_smooth_area_chart(rect, values, max_val.max(1.0), col, 0.28);
    } else if let Some(&v) = values.last() {
        let frac = (v / max_val.max(1.0)).clamp(0.06, 1.0);
        let y = rect.origin.y + rect.size.height * frac;
        c.line(rect.origin.x + 1.0, y, rect.origin.x + rect.size.width - 1.0, y, 1.0, col.with_alpha(0.7));
    }
}

fn render_sensor_metric_flyout(
    hist: &TelemetryHistory,
    cfg: &AppConfig,
    ui: &PanelUiState,
    hover_pos: Option<(f64, f64)>,
) -> Option<RenderedFlyout> {
    let pal = cfg.theme.palette();
    let w = FLYOUT_W;
    let h = FLYOUT_H;
    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let f_ui = PanelUiState {
        hover_pos,
        ..PanelUiState::default()
    };

    c.draw_liquid_glass_shell(w, h, 18.0, pal.window_tint, pal.border, pal.specular, pal.is_light);
    c.draw_glass_card(10.0, 10.0, w - 20.0, h - 20.0, 12.0, pal.card_bg, pal.border, pal.specular);

    let key = ui.selected_sensor_key.as_deref().unwrap_or("");
    let label = ui.selected_sensor_label.as_deref().unwrap_or("Sensor History");
    let vals = hist.sensor_values(key);
    let (kind_lbl, col, fmt): (&str, Rgba, fn(&AppConfig, f64) -> String) = if key.starts_with("fan:") {
        ("FAN SPEED", pal.accent, |_c, v| format!("{v:.0} rpm"))
    } else if key.starts_with("pwr:") {
        ("POWER RAIL", pal.warn, |_c, v| format!("{v:.1} W"))
    } else if key.starts_with("volt:") {
        ("VOLTAGE RAIL", pal.accent, |_c, v| format!("{v:.2} V"))
    } else if key.starts_with("curr:") {
        ("CURRENT RAIL", pal.accent, |_c, v| format!("{v:.2} A"))
    } else {
        ("TEMPERATURE", pal.cpu_user, |c, v| c.format_temp(v))
    };

    c.draw_text(kind_lbl, 22.0, h - 28.0, 10.4, true, pal.text_muted);
    c.draw_text_semibold(&trunc_label(label, 34), 22.0, h - 42.0, 11.4, pal.text_primary);

    draw_pill_button(
        &c,
        &mut hits,
        &f_ui,
        &pal,
        CGRect::new(w - 86.0, h - 39.0, 40.0, 20.0),
        "JSON",
        false,
        UiAction::CopyFlyoutJson,
    );
    let close_rect = CGRect::new(w - 40.0, h - 40.0, 22.0, 22.0);
    if hovered(&f_ui, close_rect) {
        c.fill_rounded_rect(close_rect.origin.x, close_rect.origin.y, 22.0, 22.0, 6.0, pal.card_hover);
    }
    c.draw_text_center("×", close_rect.origin.x + 11.0, close_rect.origin.y + 5.5, 13.0, false, true, pal.text_secondary);
    hits.push(HitRegion {
        rect: close_rect,
        action: UiAction::CloseFlyout,
    });

    let chart_rect = CGRect::new(20.0, 44.0, w - 40.0, h - 96.0);
    c.fill_rounded_rect(chart_rect.origin.x, chart_rect.origin.y, chart_rect.size.width, chart_rect.size.height, 6.0, pal.well_bg);

    let max_val = if key.starts_with("temp:") || key.starts_with("raw:") {
        vals.iter().copied().fold(100.0, f64::max).max(100.0)
    } else {
        vals.iter().copied().fold(1.0, f64::max) * 1.15
    };
    draw_flyout_grid(&c, &pal, chart_rect, ["33%", "66%", "MAX"]);
    if vals.len() >= 2 {
        c.draw_smooth_area_chart(chart_rect, &vals, max_val, col, 0.34);
    }
    if let Some((hx, hy)) = hover_pos {
        let mut h_ui = f_ui;
        h_ui.hover_pos = Some((hx, hy));
        draw_chart_hover_overlay(&c, &h_ui, &pal, chart_rect, &vals, max_val, col, |v| fmt(cfg, v));
    }

    let now_v = vals.last().copied().unwrap_or(0.0);
    let min_v = vals.iter().copied().fold(f64::INFINITY, f64::min);
    let max_v = vals.iter().copied().fold(0.0f64, f64::max);
    let avg_v = if vals.is_empty() { 0.0 } else { vals.iter().sum::<f64>() / vals.len() as f64 };
    let min_s = if min_v.is_finite() { fmt(cfg, min_v) } else { "—".into() };
    c.draw_mono(&format!("Now {}", fmt(cfg, now_v)), 22.0, 21.0, 9.2, true, pal.text_primary);
    c.draw_text_center(&format!("Min {min_s} · Avg {}", fmt(cfg, avg_v)), w * 0.56, 21.0, 8.8, false, false, pal.text_secondary);
    c.draw_text_right(&format!("Peak {}", fmt(cfg, max_v)), w - 22.0, 21.0, 9.2, true, true, col);

    Some(RenderedFlyout {
        image: c.finish()?,
        hits,
        width: w,
        height: h,
    })
}

pub struct QuickSearchItem {
    pub category: &'static str,
    pub title: String,
    pub subtitle: String,
    pub action: UiAction,
}

pub fn build_quick_search_results(
    snap: &TelemetrySnapshot,
    ui: &PanelUiState,
    query: &str,
) -> Vec<QuickSearchItem> {
    let q = query.trim().to_ascii_lowercase();
    let matches = |a: &str, b: &str| {
        if q.is_empty() {
            return true;
        }
        let al = a.to_ascii_lowercase();
        let bl = b.to_ascii_lowercase();
        q.split_whitespace().all(|tok| al.contains(tok) || bl.contains(tok))
    };

    let mut items = Vec::new();
    let builtins: &[(&str, &str, &str, UiAction)] = &[
        ("PANEL", "CPU & GPU", "Overview, per-core activity, triage, benchmark", UiAction::QuickSearchJumpPanel(PanelKind::Cpu, Some(0))),
        ("PANEL", "Memory", "RAM pressure, swap, wired, compressed, top processes", UiAction::QuickSearchJumpPanel(PanelKind::Memory, None)),
        ("PANEL", "Disks & Storage", "Volumes, Space Map, file locks, speed test", UiAction::QuickSearchJumpPanel(PanelKind::Disks, Some(0))),
        ("PANEL", "Network", "Traffic, LAN scanner, ports, speed test, iPerf3", UiAction::QuickSearchJumpPanel(PanelKind::Network, Some(0))),
        ("PANEL", "Sensors & Thermal", "Fans, power rails, temperatures, V/A & sparklines", UiAction::QuickSearchJumpPanel(PanelKind::Sensors, Some(0))),
        ("PANEL", "Battery & Power", "Charge, health, cycles, wattage, Bluetooth", UiAction::QuickSearchJumpPanel(PanelKind::Battery, None)),
        ("PANEL", "Devices & Connection Tree", "TB/USB4, USB, NVMe, PCIe, Displays, Audio, BT, Shares", UiAction::QuickSearchJumpPanel(PanelKind::Devices, Some(0))),
        ("PANEL", "Time & World Clocks", "Calendar, world clocks, timezones", UiAction::QuickSearchJumpPanel(PanelKind::Time, None)),
        ("PANEL", "Weather", "Current conditions, forecast, location", UiAction::QuickSearchJumpPanel(PanelKind::Weather, None)),
        ("PANEL", "Astronomy", "Sun & moon phases, rise/set times", UiAction::QuickSearchJumpPanel(PanelKind::Astronomy, None)),
        ("PANEL", "Overview (Combined)", "All key telemetry in one dashboard", UiAction::QuickSearchJumpPanel(PanelKind::Combined, None)),
        ("TOOL", "Connection Tree Grades", "Score A–F & optimization advice for buses", UiAction::QuickSearchJumpPanel(PanelKind::Devices, Some(1))),
        ("TOOL", "Device History", "Connect, disconnect, link & grade events", UiAction::QuickSearchJumpPanel(PanelKind::Devices, Some(2))),
        ("TOOL", "Refresh Devices", "Re-enumerate all buses & shared drives", UiAction::RefreshDevices),
        ("TOOL", "LAN Scanner", "Discover hosts, Bonjour & UPnP devices", UiAction::QuickSearchJumpPanel(PanelKind::Network, Some(2))),
        ("TOOL", "Network Speed Test", "Internet bandwidth & latency test", UiAction::QuickSearchJumpPanel(PanelKind::Network, Some(4))),
        ("TOOL", "Disk Speed Test", "Sequential & random 4K storage benchmark", UiAction::QuickSearchJumpPanel(PanelKind::Disks, Some(3))),
        ("TOOL", "Storage Treemap", "Visual disk space usage analyzer", UiAction::QuickSearchJumpPanel(PanelKind::Disks, Some(1))),
        ("TOOL", "Ports & File Locks", "Open listening sockets & locked files", UiAction::QuickSearchJumpPanel(PanelKind::Network, Some(3))),
        ("TOOL", "System Triage", "10-step bottleneck diagnostics", UiAction::QuickSearchJumpPanel(PanelKind::Cpu, Some(2))),
        ("TOOL", "Compute Benchmark", "CPU & memory throughput test", UiAction::QuickSearchJumpPanel(PanelKind::Cpu, Some(3))),
        ("TOOL", "Settings Studio", "Themes, login items, auto-update, alerts", UiAction::OpenSettings),
        ("TOOL", "Cycle Theme", "Switch Liquid Glass color theme", UiAction::CycleTheme),
        ("TOOL", "Toggle °C / °F", "Switch temperature display scale", UiAction::ToggleTempUnit),
        ("TOOL", "Fan Auto", "Reset fan curve to automatic", UiAction::SetFanPreset("auto")),
        ("TOOL", "Fan Med", "Set fans to medium speed", UiAction::SetFanPreset("med")),
        ("TOOL", "Fan High", "Set fans to high speed", UiAction::SetFanPreset("high")),
        ("TOOL", "Fan Max", "Set fans to maximum cooling", UiAction::SetFanPreset("max")),
        ("TOOL", "Theme: Dark Glass", "Apply Liquid Glass Dark theme", UiAction::SetTheme(ThemeId::LiquidGlassDark)),
        ("TOOL", "Theme: Light Glass", "Apply Liquid Glass Light theme", UiAction::SetTheme(ThemeId::LiquidGlassLight)),
        ("TOOL", "Theme: Midnight OLED", "Apply Midnight OLED theme", UiAction::SetTheme(ThemeId::MidnightOled)),
        ("TOOL", "Theme: Nord Frost", "Apply Nord Frost theme", UiAction::SetTheme(ThemeId::NordFrost)),
        ("TOOL", "Theme: Sunset Glass", "Apply Sunset Glass theme", UiAction::SetTheme(ThemeId::SunsetGlass)),
        ("TOOL", "Launch at Login", "Toggle auto-start at OS login", UiAction::ToggleLaunchAtLogin),
        ("TOOL", "Auto-Update", "Toggle background SHA256 update checks", UiAction::ToggleAutoUpdate),
        ("TOOL", "Peer Sharing (Bonjour)", "Share read-only telemetry with paired devices on LAN/Tailscale", UiAction::TogglePeerSharing),
        ("TOOL", "Pair Remote Device", "Generate 6-digit PIN to pair iPhone, iPad, TV or Mac", UiAction::StartPeerPairing),
        ("TOOL", "Mesh Peers (View Remote Nodes)", "Discover via Bonjour and view live stats from paired iPhone/iPad/Macs", UiAction::QuickSearchJumpPanel(PanelKind::Devices, Some(3))),
        ("TOOL", "Install Update", "Download, verify SHA256 & update now", UiAction::InstallUpdate),
        ("TOOL", "Record SQLite History", "Toggle 30-day history database", UiAction::ToggleRecordHistory),
        ("TOOL", "Pause Live Monitoring", "Suspend background telemetry polling", UiAction::TogglePauseMonitoring),
        ("TOOL", "Enable Notifications", "Toggle threshold alert notifications", UiAction::ToggleNotifications),
        ("TOOL", "Test Alert Notification", "Send a test alert right now", UiAction::TestNotification),
        ("TOOL", "Cycle Language", "Switch UI language (12 locales)", UiAction::CycleLanguage),
        ("TOOL", "Export Config JSON", "Backup settings to JSON file", UiAction::ExportConfig),
        ("TOOL", "Reset All Settings", "Restore factory defaults", UiAction::ResetAllConfig),
        ("TOOL", "Compact Calendar", "Toggle compact calendar view", UiAction::ToggleCompactCalendar),
        ("TOOL", "Centered Waveforms", "Toggle centered audio-style waveforms", UiAction::ToggleCenteredWaveforms),
        ("TOOL", "Activity Monitor", "Launch macOS Activity Monitor", UiAction::LaunchApp("Activity Monitor")),
        ("TOOL", "Terminal", "Launch macOS Terminal", UiAction::LaunchApp("Terminal")),
        ("TOOL", "Disk Utility", "Launch macOS Disk Utility", UiAction::LaunchApp("Disk Utility")),
        ("TOOL", "Network Tools (Ping/DNS/Route)", "Ping, DNS, Port Scan, Traceroute, Whois, MAC, IPCalc", UiAction::QuickSearchJumpPanel(PanelKind::Network, Some(1))),
        ("TOOL", "iPerf3 LAN Benchmark", "Run bidirectional LAN throughput test", UiAction::QuickSearchJumpPanel(PanelKind::Network, Some(4))),
    ];
    for &(cat, title, sub, ref act) in builtins {
        if matches(title, sub) {
            items.push(QuickSearchItem {
                category: cat,
                title: title.to_string(),
                subtitle: sub.to_string(),
                action: act.clone(),
            });
        }
    }

    // Deep live index: sensors (curated + raw + V/A), disks, network interfaces, processes, devices & ALL device IDs/metadata
    if !q.is_empty() {
        for fan in &snap.sensors.fans {
            if matches(&fan.label, "fan rpm") {
                items.push(QuickSearchItem {
                    category: "SENS",
                    title: fan.label.clone(),
                    subtitle: format!("{:.0} rpm · Live historic graph", fan.actual_rpm),
                    action: UiAction::QuickSearchJumpSensor(format!("fan:{}", fan.label), fan.label.clone()),
                });
            }
        }
        for p in &snap.sensors.power_watts {
            if matches(&p.label, "power watts") {
                items.push(QuickSearchItem {
                    category: "SENS",
                    title: p.label.clone(),
                    subtitle: format!("{:.1} W · Live historic graph", p.value),
                    action: UiAction::QuickSearchJumpSensor(format!("pwr:{}", p.label), p.label.clone()),
                });
            }
        }
        for t in &snap.sensors.temperatures {
            if matches(&t.label, "temperature thermal") {
                items.push(QuickSearchItem {
                    category: "SENS",
                    title: t.label.clone(),
                    subtitle: format!("{:.1}°C · Live historic graph", t.value),
                    action: UiAction::QuickSearchJumpSensor(format!("temp:{}", t.label), t.label.clone()),
                });
            }
        }
        for t in &snap.sensors.raw_temperatures {
            if matches(&t.label, "raw smc sensor temperature") {
                items.push(QuickSearchItem {
                    category: "SENS",
                    title: t.label.clone(),
                    subtitle: format!("Raw {:.1}°C · Live historic graph", t.value),
                    action: UiAction::QuickSearchJumpSensor(format!("raw:{}", t.label), t.label.clone()),
                });
            }
        }
        for v in &snap.sensors.voltages {
            if matches(&v.label, "voltage volt rail") {
                items.push(QuickSearchItem {
                    category: "SENS",
                    title: v.label.clone(),
                    subtitle: format!("{:.2} V · Live historic graph", v.value),
                    action: UiAction::QuickSearchJumpSensor(format!("volt:{}", v.label), v.label.clone()),
                });
            }
        }
        for cu in &snap.sensors.currents {
            if matches(&cu.label, "current amp rail") {
                items.push(QuickSearchItem {
                    category: "SENS",
                    title: cu.label.clone(),
                    subtitle: format!("{:.2} A · Live historic graph", cu.value),
                    action: UiAction::QuickSearchJumpSensor(format!("curr:{}", cu.label), cu.label.clone()),
                });
            }
        }
        for vol in &snap.disks.volumes {
            let meta = format!("{} {} {}", vol.mount_point, vol.fs_type, format_bytes(vol.free_bytes));
            if matches(&vol.name, &meta) {
                items.push(QuickSearchItem {
                    category: "DISK",
                    title: vol.name.clone(),
                    subtitle: format!("{} · {} free · {}", vol.mount_point, format_bytes(vol.free_bytes), vol.fs_type),
                    action: UiAction::QuickSearchJumpPanel(PanelKind::Disks, Some(0)),
                });
            }
        }
        for iface in &snap.network.interfaces {
            let meta = format!(
                "{} {}",
                iface.ipv4.as_deref().unwrap_or(""),
                iface.ipv6.as_deref().unwrap_or(""),
            );
            if matches(&iface.name, &meta) {
                items.push(QuickSearchItem {
                    category: "NET",
                    title: iface.name.clone(),
                    subtitle: format!("IPv4 {} · IPv6 {}", iface.ipv4.as_deref().unwrap_or("—"), iface.ipv6.as_deref().unwrap_or("—")),
                    action: UiAction::QuickSearchJumpPanel(PanelKind::Network, Some(0)),
                });
            }
        }
        // Live processes (name, PID, user, arch)
        let mut seen_pids = std::collections::HashSet::new();
        for p in snap
            .processes
            .top_cpu
            .iter()
            .chain(snap.processes.top_memory.iter())
            .chain(snap.processes.top_disk.iter())
            .chain(snap.processes.top_energy.iter())
        {
            if seen_pids.insert(p.pid) && matches(&p.name, &format!("pid {} {} {} {}", p.pid, p.user, p.arch, p.state)) {
                items.push(QuickSearchItem {
                    category: "PROC",
                    title: p.name.clone(),
                    subtitle: format!("PID {} · {} · {:.1}% CPU · {}", p.pid, p.arch, p.cpu_pct, format_bytes(p.memory_bytes)),
                    action: UiAction::QuickSearchJumpProcess(p.pid),
                });
            }
        }
        // Enumerated devices & shared drives — indexed across ALL IDs, serials, drivers, locations & kv_details!
        if let Some(ds) = &ui.devices_snapshot {
            for d in &ds.devices {
                let mut blob = format!(
                    "{} {} {} {} {} {} {} {} {}",
                    d.id,
                    d.bus.label(),
                    d.vendor.as_deref().unwrap_or(""),
                    d.vendor_id.as_deref().unwrap_or(""),
                    d.product_id.as_deref().unwrap_or(""),
                    d.serial.as_deref().unwrap_or(""),
                    d.location.as_deref().unwrap_or(""),
                    d.driver.as_deref().unwrap_or(""),
                    d.protocol.as_deref().unwrap_or(""),
                );
                let mut matched_kv: Option<String> = None;
                for (k, v) in &d.kv_details {
                    blob.push(' ');
                    blob.push_str(k);
                    blob.push(' ');
                    blob.push_str(v);
                    if matched_kv.is_none() && (v.to_ascii_lowercase().contains(&q) || k.to_ascii_lowercase().contains(&q)) {
                        matched_kv = Some(format!("{k}: {v}"));
                    }
                }
                if matches(&d.name, &blob) {
                    let sub = if let Some(mkv) = matched_kv {
                        format!("{} · {} · {} ({})", d.bus.short(), mkv, d.grade, d.score)
                    } else {
                        format!("{} · {} · Grade {} ({})", d.bus.label(), d.id, d.grade, d.score)
                    };
                    items.push(QuickSearchItem {
                        category: "DEV",
                        title: d.name.clone(),
                        subtitle: sub,
                        action: UiAction::QuickSearchJumpDevice(d.id.clone()),
                    });
                }
            }
        }
    }

    items.truncate(9);
    items
}

fn render_quick_search_panel(
    snap: &TelemetrySnapshot,
    _cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = ui.panel_width_override.unwrap_or(PANEL_WIDTH).clamp(320.0, 680.0);
    let results = build_quick_search_results(snap, ui, &ui.quick_search_query);
    let row_h = 34.0;
    let body_h = (results.len().max(1) as f64) * row_h + 12.0;
    let h = 12.0 + 42.0 + 8.0 + body_h + 24.0 + 12.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    // 1. Search Input Bar
    c.draw_glass_card(10.0, y - 42.0, w - 20.0, 42.0, 10.0, pal.card_bg, pal.accent.with_alpha(0.65), pal.specular);
    c.stroke_circle(28.0, y - 20.0, 4.8, 1.5, pal.accent);
    c.line(31.5, y - 23.5, 35.0, y - 27.0, 1.6, pal.accent);
    if ui.quick_search_query.is_empty() {
        c.draw_text("Search panels, tools, devices, sensors, processes…", 44.0, y - 25.0, 10.6, false, pal.text_muted);
    } else {
        c.draw_text_semibold(&format!("{}▏", ui.quick_search_query), 44.0, y - 25.0, 11.4, pal.text_primary);
    }
    draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 58.0, y - 30.0, 38.0, 19.0), "Esc", false, UiAction::CloseQuickSearch);
    y -= 50.0;

    // 2. Results Card
    c.draw_glass_card(10.0, y - body_h, w - 20.0, body_h, 10.0, pal.card_bg, pal.border, pal.specular);
    if results.is_empty() {
        c.draw_text("No matching panel, tool, sensor, process, or device.", 22.0, y - 26.0, 9.8, false, pal.text_secondary);
    } else {
        let sel = ui.quick_search_sel.min(results.len() - 1);
        for (i, item) in results.iter().enumerate() {
            let ry = y - 6.0 - (i + 1) as f64 * row_h;
            let row_rect = CGRect::new(16.0, ry + 2.0, w - 32.0, row_h - 4.0);
            let is_sel = i == sel || hovered(ui, row_rect);
            if is_sel {
                c.fill_rounded_rect(
                    row_rect.origin.x,
                    row_rect.origin.y,
                    row_rect.size.width,
                    row_rect.size.height,
                    7.0,
                    if i == sel { pal.pill_active.with_alpha(0.45) } else { pal.card_hover },
                );
            }
            let bcol = match item.category {
                "PANEL" => pal.accent,
                "TOOL" => pal.good,
                "SENS" => pal.warn,
                "PROC" => pal.cpu_sys,
                "DEV" => pal.accent,
                _ => pal.text_secondary,
            };
            c.fill_rounded_rect(22.0, ry + 9.0, 42.0, 15.0, 4.0, bcol.with_alpha(0.20));
            c.draw_text_center(item.category, 43.0, ry + 12.2, 7.2, true, true, bcol);
            let max_c = 34usize + ((w - PANEL_WIDTH) / 5.4).max(0.0) as usize;
            c.draw_text_semibold(&trunc_label(&item.title, max_c), 72.0, ry + 16.5, 10.2, pal.text_primary);
            c.draw_text(&trunc_label(&item.subtitle, max_c + 10), 72.0, ry + 5.5, 8.2, false, pal.text_secondary);
            hits.push(HitRegion {
                rect: row_rect,
                action: item.action.clone(),
            });
        }
    }

    // 3. Footer Hint
    c.draw_text_center("⌘K Quick Search  ·  ↑↓ Navigate  ·  Enter Open  ·  Esc Close", w * 0.5, 16.0, 8.2, false, false, pal.text_muted);

    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts: Vec::new(),
        width: w,
        height: h,
    })
}

pub fn build_panel_json(
    kind: PanelKind,
    snap: &TelemetrySnapshot,
    ui: &PanelUiState,
) -> String {
    let val = match kind {
        PanelKind::Cpu => serde_json::json!({
            "panel": "cpu",
            "timestamp": snap.timestamp,
            "cpu": snap.cpu,
            "gpu": snap.gpu,
            "processes": snap.processes,
            "insights": snap.insights,
            "triage": ui.triage_report,
            "sys_bench": ui.sys_bench_result,
        }),
        PanelKind::Memory => serde_json::json!({
            "panel": "memory",
            "timestamp": snap.timestamp,
            "memory": snap.memory,
            "top_memory_processes": snap.processes.top_memory,
        }),
        PanelKind::Disks => serde_json::json!({
            "panel": "disks",
            "timestamp": snap.timestamp,
            "disks": snap.disks,
            "space_map": ui.space_map,
            "disk_bench": ui.disk_bench_result,
        }),
        PanelKind::Network => serde_json::json!({
            "panel": "network",
            "timestamp": snap.timestamp,
            "network": snap.network,
            "net_info": ui.net_info,
            "lan_scan": ui.lan_scan,
            "speed_test": ui.speed_test,
            "iperf3": ui.iperf3_result,
        }),
        PanelKind::Sensors => serde_json::json!({
            "panel": "sensors",
            "timestamp": snap.timestamp,
            "sensors": snap.sensors,
        }),
        PanelKind::Battery => serde_json::json!({
            "panel": "battery",
            "timestamp": snap.timestamp,
            "battery": snap.battery,
            "bluetooth": snap.bluetooth,
        }),
        PanelKind::Time => serde_json::json!({
            "panel": "time",
            "timestamp": snap.timestamp,
            "local_time": Local::now().to_rfc3339(),
        }),
        PanelKind::Weather => serde_json::json!({
            "panel": "weather",
            "timestamp": snap.timestamp,
            "weather": snap.weather,
        }),
        PanelKind::Astronomy => serde_json::json!({
            "panel": "astronomy",
            "timestamp": snap.timestamp,
            "astronomy": snap.astronomy,
        }),
        PanelKind::Devices => serde_json::json!({
            "panel": "devices",
            "timestamp": snap.timestamp,
            "devices": ui.devices_snapshot,
        }),
        PanelKind::Search => serde_json::json!({
            "panel": "search",
            "query": ui.quick_search_query,
            "results_count": build_quick_search_results(snap, ui, &ui.quick_search_query).len(),
        }),
        PanelKind::Combined => serde_json::json!({
            "panel": "overview",
            "snapshot": snap,
        }),
    };
    serde_json::to_string_pretty(&val).unwrap_or_else(|_| "{}".to_string())
}

pub fn build_flyout_json(
    kind: DetailChartKind,
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    ui: &PanelUiState,
) -> String {
    let val = match kind {
        DetailChartKind::ProcessInspector(pid) => serde_json::json!({
            "flyout": "process_inspector",
            "pid": pid,
            "detail": ui.proc_detail,
        }),
        DetailChartKind::DeviceInspector => {
            let dev = ui.devices_snapshot.as_ref().and_then(|s| {
                ui.selected_device_id
                    .as_deref()
                    .and_then(|id| s.devices.iter().find(|d| d.id == id))
                    .or_else(|| s.devices.first())
            });
            let dev_hist = dev.and_then(|d| {
                ui.devices_snapshot
                    .as_ref()
                    .and_then(|s| s.device_history.get(&d.id))
            });
            serde_json::json!({
                "flyout": "device_inspector",
                "device": dev,
                "history": dev_hist,
            })
        }
        DetailChartKind::SensorMetric => {
            let key = ui.selected_sensor_key.as_deref().unwrap_or("");
            let series = hist.sensor_values(key);
            serde_json::json!({
                "flyout": "sensor_metric",
                "key": key,
                "label": ui.selected_sensor_label,
                "samples": series,
            })
        }
        DetailChartKind::DriveDetail => {
            let vol = ui
                .selected_drive_mount
                .as_deref()
                .and_then(|mp| snap.disks.volumes.iter().find(|v| v.mount_point == mp))
                .or_else(|| snap.disks.volumes.first());
            let series = vol
                .map(|v| hist.sensor_values(&format!("disk_vol:{}", v.mount_point)))
                .unwrap_or_default();
            serde_json::json!({
                "flyout": "drive_detail",
                "volume": vol,
                "io_series_bytes_per_sec": series,
            })
        }
        DetailChartKind::CpuHistory => serde_json::json!({ "flyout": "cpu_history", "cpu": snap.cpu, "series": hist.cpu }),
        DetailChartKind::CpuCores => serde_json::json!({ "flyout": "cpu_cores", "cpu": snap.cpu }),
        DetailChartKind::LoadHistory => serde_json::json!({ "flyout": "load_history", "load_1m": snap.cpu.load_1m, "series": hist.load_1m }),
        DetailChartKind::GpuHistory => serde_json::json!({ "flyout": "gpu_history", "gpu": snap.gpu, "series": hist.gpu }),
        DetailChartKind::MemoryPressure => serde_json::json!({ "flyout": "memory_pressure", "memory": snap.memory, "series": hist.memory_pressure }),
        DetailChartKind::SwapHistory => serde_json::json!({ "flyout": "swap_history", "swap_used_bytes": snap.memory.swap_used_bytes, "series": hist.swap_bytes }),
        DetailChartKind::DiskActivity => serde_json::json!({ "flyout": "disk_activity", "disks": snap.disks, "series": hist.disk_io }),
        DetailChartKind::NetworkBandwidth => serde_json::json!({ "flyout": "network_bandwidth", "network": snap.network, "series": hist.network }),
        DetailChartKind::SensorsTemp => serde_json::json!({ "flyout": "sensors_temp", "sensors": snap.sensors, "cpu_temp_series": hist.cpu_temp_c }),
        DetailChartKind::BatteryLevel => serde_json::json!({ "flyout": "battery_level", "battery": snap.battery, "series": hist.battery_pct }),
        DetailChartKind::TrafficSankey | DetailChartKind::PortsSankey | DetailChartKind::FileLocksSankey => {
            serde_json::json!({ "flyout": format!("{kind:?}"), "inspector": ui.inspector, "network": snap.network })
        }
        DetailChartKind::GeoMap => serde_json::json!({ "flyout": "geo_map", "public_ip_geo": ui.public_ip_geo }),
    };
    serde_json::to_string_pretty(&val).unwrap_or_else(|_| "{}".to_string())
}

fn render_drive_detail_flyout(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    cfg: &AppConfig,
    ui: &PanelUiState,
    hover_pos: Option<(f64, f64)>,
) -> Option<RenderedFlyout> {
    let pal = cfg.theme.palette();
    let w = 448.0;
    let h = 440.0;
    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let f_ui = PanelUiState {
        hover_pos,
        ..PanelUiState::default()
    };

    c.draw_liquid_glass_shell(w, h, 18.0, pal.window_tint, pal.border, pal.specular, pal.is_light);
    c.draw_glass_card(10.0, 10.0, w - 20.0, h - 20.0, 12.0, pal.card_bg, pal.border, pal.specular);

    let vol = ui
        .selected_drive_mount
        .as_deref()
        .and_then(|mp| snap.disks.volumes.iter().find(|v| v.mount_point == mp))
        .or_else(|| snap.disks.volumes.first());

    // Header action pills: Reveal · JSON · ×
    if let Some(v) = vol {
        draw_pill_button(
            &c,
            &mut hits,
            &f_ui,
            &pal,
            CGRect::new(w - 140.0, h - 39.0, 48.0, 20.0),
            "Finder",
            false,
            UiAction::RevealPath(v.mount_point.clone()),
        );
    }
    draw_pill_button(
        &c,
        &mut hits,
        &f_ui,
        &pal,
        CGRect::new(w - 86.0, h - 39.0, 40.0, 20.0),
        "JSON",
        false,
        UiAction::CopyFlyoutJson,
    );
    let close_rect = CGRect::new(w - 40.0, h - 40.0, 22.0, 22.0);
    if hovered(&f_ui, close_rect) {
        c.fill_rounded_rect(close_rect.origin.x, close_rect.origin.y, 22.0, 22.0, 6.0, pal.card_hover);
    }
    c.draw_text_center("×", close_rect.origin.x + 11.0, close_rect.origin.y + 5.5, 13.0, false, true, pal.text_secondary);
    hits.push(HitRegion {
        rect: close_rect,
        action: UiAction::CloseFlyout,
    });

    let Some(v) = vol else {
        c.draw_text_semibold("Drive Detail", 22.0, h - 32.0, 13.0, pal.text_primary);
        c.draw_text("Select any volume to inspect activity & capacity.", 22.0, h - 62.0, 9.8, false, pal.text_secondary);
        return Some(RenderedFlyout {
            image: c.finish()?,
            hits,
            width: w,
            height: h,
        });
    };

    let ring_col = if v.used_pct >= 90.0 {
        pal.crit
    } else if v.used_pct >= 75.0 {
        pal.warn
    } else {
        pal.cpu_user
    };
    c.draw_ring_gauge(38.0, h - 36.0, 15.0, 2.8, v.used_pct / 100.0, pal.well_bg, ring_col);
    c.draw_text_center(&format!("{:.0}%", v.used_pct.round()), 38.0, h - 39.5, 8.2, true, true, pal.text_primary);
    c.draw_text_semibold(&trunc_label(&v.name, 26), 62.0, h - 33.0, 13.0, pal.text_primary);
    let kind_tag = if v.is_network { "Network Share" } else if v.is_removable { "External Drive" } else { "Internal Volume" };
    c.draw_text(
        &format!("{} · {} · {}", kind_tag, v.fs_type, trunc_label(&v.device, 24)),
        62.0,
        h - 48.0,
        8.6,
        false,
        pal.text_secondary,
    );

    // Capacity breakdown bar
    let mut y = h - 72.0;
    c.fill_rounded_rect(20.0, y - 38.0, w - 40.0, 38.0, 8.0, pal.well_bg);
    c.draw_text(
        &format!("Used {} of {}", format_bytes(v.used_bytes), format_bytes(v.total_bytes)),
        30.0,
        y - 16.0,
        9.4,
        true,
        pal.text_primary,
    );
    c.draw_text_right(
        &format!("{} free", format_bytes(v.free_bytes)),
        w - 30.0,
        y - 16.0,
        9.2,
        true,
        true,
        pal.good,
    );
    c.fill_rounded_rect(30.0, y - 30.0, w - 60.0, 6.0, 3.0, pal.card_bg);
    c.fill_rounded_rect(30.0, y - 30.0, (w - 60.0) * (v.used_pct / 100.0).clamp(0.02, 1.0), 6.0, 3.0, ring_col);
    y -= 50.0;

    // Live per-drive activity over time (uses network I/O series for SMB/NFS shares)
    let (chart_title, series, chart_col) = if v.is_network {
        let s: Vec<f64> = hist.network.iter().map(|&(rx, tx)| rx + tx).collect();
        ("NETWORK SHARE THROUGHPUT", s, pal.accent)
    } else {
        let s = hist.sensor_values(&format!("disk_vol:{}", v.mount_point));
        ("DRIVE READ + WRITE ACTIVITY", s, pal.good)
    };
    let max_io = series.iter().copied().fold(64.0 * 1024.0, f64::max) * 1.15;
    let now_io = series.last().copied().unwrap_or(v.read_bytes_per_sec + v.write_bytes_per_sec);
    let pk_io = series.iter().copied().fold(0.0f64, f64::max);
    c.draw_text(chart_title, 22.0, y - 2.0, 8.8, true, pal.text_muted);
    c.draw_text_right(
        &format!("Now {} · Peak {}", format_rate(now_io), format_rate(pk_io)),
        w - 22.0,
        y - 2.0,
        8.4,
        true,
        false,
        chart_col,
    );
    let chart_rect = CGRect::new(20.0, y - 82.0, w - 40.0, 72.0);
    c.fill_rounded_rect(chart_rect.origin.x, chart_rect.origin.y, chart_rect.size.width, chart_rect.size.height, 8.0, pal.well_bg);
    if series.len() >= 2 {
        c.draw_smooth_area_chart(chart_rect, &series, max_io.max(1.0), chart_col, 0.30);
        if hover_pos.is_some() {
            draw_chart_hover_overlay(&c, &f_ui, &pal, chart_rect, &series, max_io.max(1.0), chart_col, |val| format_rate(val));
        }
    }
    y -= 98.0;

    // Metadata rows
    c.draw_text("DRIVE DETAILS", 22.0, y - 2.0, 8.8, true, pal.text_muted);
    y -= 16.0;
    let rows: Vec<(&str, String)> = vec![
        ("Mount Point", v.mount_point.clone()),
        ("Device / Export", v.device.clone()),
        ("Filesystem", v.fs_type.clone()),
        ("Read Rate", format_rate(v.read_bytes_per_sec)),
        ("Write Rate", format_rate(v.write_bytes_per_sec)),
    ];
    for (k, val) in rows {
        c.draw_text(k, 24.0, y - 10.0, 8.8, false, pal.text_secondary);
        c.draw_text_right(&trunc_label(&val, 38), w - 24.0, y - 10.0, 8.8, true, false, pal.text_primary);
        y -= 18.0;
    }

    if v.is_removable {
        draw_pill_button(
            &c,
            &mut hits,
            &f_ui,
            &pal,
            CGRect::new(w - 94.0, 22.0, 72.0, 22.0),
            "Eject Drive",
            false,
            UiAction::EjectVolume(v.mount_point.clone()),
        );
    }

    Some(RenderedFlyout {
        image: c.finish()?,
        hits,
        width: w,
        height: h,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "macos")]
    use crate::menubar_widgets::*;
    use crate::settings_ui::{render_settings_window, SettingsUiState};
    use ostat_core::TelemetryCollector;

    #[test]
    fn renders_all_10_panels_themes_widgets_and_studio_settings() {
        let mut collector = TelemetryCollector::new(16);
        let snap = collector.sample();
        let ui = PanelUiState::default();
        for &theme in ThemeId::ALL {
            let mut cfg = AppConfig::default();
            cfg.theme = theme;
            #[cfg(target_os = "macos")]
            {
                let pal = theme.palette();
                assert!(render_cpu_widget(&snap, &collector.history, &cfg, &pal, pal.text_primary).is_some());
                assert!(render_mem_widget(&snap, &collector.history, &cfg, &pal, pal.text_primary).is_some());
                assert!(render_disk_widget(&snap, &collector.history, &cfg, &pal, pal.text_primary).is_some());
                assert!(render_net_widget(&snap, &collector.history, &cfg, &pal, pal.text_primary).is_some());
                assert!(render_sensor_widget(&snap, &collector.history, &cfg, &pal, pal.text_primary).is_some());
                assert!(render_battery_widget(&snap, &collector.history, &cfg, &pal, pal.text_primary).is_some());
                assert!(render_weather_widget(&snap, &collector.history, &cfg, &pal, pal.text_primary).is_some());
                assert!(render_astronomy_widget(&snap, &collector.history, &cfg, &pal, pal.text_primary).is_some());
                assert!(render_clock_widget(&snap, &collector.history, &cfg, &pal, pal.text_primary).is_some());
                assert!(render_combined_widget(&snap, &collector.history, &cfg, &pal, pal.text_primary).is_some());
            }

            for kind in [
                PanelKind::Cpu,
                PanelKind::Memory,
                PanelKind::Disks,
                PanelKind::Network,
                PanelKind::Sensors,
                PanelKind::Battery,
                PanelKind::Time,
                PanelKind::Astronomy,
                PanelKind::Weather,
                PanelKind::Combined,
            ] {
                let p = render_panel(kind, &snap, &collector.history, None, &cfg, &ui)
                    .expect("panel render");
                assert!(!p.hits.is_empty());
            }

            for tab in 0..12 {
                let sui = SettingsUiState {
                    active_tab: tab,
                    hover_pos: None,
                    token_picker_open: tab >= 2,
                    token_picker_scroll: 0.0,
                    ..SettingsUiState::default()
                };
                assert!(render_settings_window(&cfg, Some(&snap), &collector.history, None, &[], &sui).is_some());
            }

            for fk in [
                DetailChartKind::CpuHistory,
                DetailChartKind::CpuCores,
                DetailChartKind::GpuHistory,
                DetailChartKind::MemoryPressure,
                DetailChartKind::DiskActivity,
                DetailChartKind::NetworkBandwidth,
                DetailChartKind::SensorsTemp,
                DetailChartKind::BatteryLevel,
                DetailChartKind::TrafficSankey,
                DetailChartKind::PortsSankey,
                DetailChartKind::FileLocksSankey,
                DetailChartKind::GeoMap,
            ] {
                assert!(render_detail_flyout(
                    fk,
                    &snap,
                    &collector.history,
                    None,
                    &cfg,
                    &ui,
                    HistoryRange::Live,
                    Some((160.0, 100.0)),
                )
                .is_some());
            }
        }
    }

    #[test]
    fn renders_all_network_subtabs_drilldowns_and_geo_maps() {
        let mut collector = TelemetryCollector::new(16);
        let snap = collector.sample();
        let cfg = AppConfig::default();

        // Traffic tab defaults to Hosts Sankey (mode 0), plus Ifaces (1) and Live (2)
        for sm in 0..=2 {
            let mut ui = PanelUiState::default();
            assert_eq!(ui.traffic_sankey_mode, 0);
            ui.network_tab = 0;
            ui.traffic_sankey_mode = sm;
            let p = render_panel(PanelKind::Network, &snap, &collector.history, None, &cfg, &ui).expect("net traffic");
            assert!(!p.hits.is_empty());
        }

        // Info tab + clickable Public IP GeoIP GPS map
        let mut ui_info = PanelUiState::default();
        ui_info.network_tab = 1;
        ui_info.net_info = Some(ostat_core::net_analyzer::collect_network_info());
        ui_info.public_ip_geo = Some(ostat_core::net_analyzer::IpGeoInfo {
            ip: "1.1.1.1".into(),
            hostname: Some("one.one.one.one".into()),
            city: Some("Sydney".into()),
            country_code: Some("AU".into()),
            isp: Some("Cloudflare".into()),
            lat: Some(-33.8688),
            lon: Some(151.2093),
            ..Default::default()
        });
        assert!(render_panel(PanelKind::Network, &snap, &collector.history, None, &cfg, &ui_info).is_some());

        // LAN tab: Hosts, Host Drill-Down, Bonjour, Bonjour Drill-Down, UPnP, UPnP Drill-Down
        let mut ui_lan = PanelUiState::default();
        ui_lan.network_tab = 2;
        ui_lan.lan_scan = Some(ostat_core::net_analyzer::LanScanResult {
            subnet_cidr: "198.51.100.0/24".into(),
            scan_ms: 420,
            hosts: vec![ostat_core::net_analyzer::LanHost {
                ip: "198.51.100.1".into(),
                hostname: Some("gateway.local".into()),
                mac: Some("00:00:5e:00:53:01".into()),
                vendor: Some("IANA".into()),
                latency_ms: Some(1.4),
                open_ports: vec![53, 80, 443],
                is_gateway: true,
                is_self: false,
                has_web: true,
                has_bonjour: true,
            }],
        });
        ui_lan.bonjour_scan = Some(ostat_core::net_analyzer::BonjourScanResult {
            scan_ms: 350,
            services: vec![ostat_core::net_analyzer::BonjourService {
                service_type: "_airplay._tcp".into(),
                description: "AirPlay".into(),
                instances: vec!["LivingRoom".into()],
                host_ips: vec!["192.168.2.21".into()],
                hosts: vec![ostat_core::net_analyzer::BonjourHostDetail {
                    ip: "192.168.2.21".into(),
                    hostname: Some("ipadpro".into()),
                    mac: Some("44:9e:8b:de:28:58".into()),
                    vendor: Some("Apple, Inc.".into()),
                    port: Some(7000),
                }],
            }],
        });
        ui_lan.upnp_scan = Some(ostat_core::net_analyzer::UpnpScanResult {
            scan_ms: 300,
            devices: vec![ostat_core::net_analyzer::UpnpDevice {
                ip: "192.168.2.1".into(),
                friendly_name: "UniFi Gateway".into(),
                manufacturer: Some("Ubiquiti".into()),
                model_name: Some("UXG".into()),
                location_url: "http://192.168.2.1:49152/desc.xml".into(),
                ..Default::default()
            }],
        });
        for lm in 0..=2 {
            ui_lan.lan_mode = lm;
            assert!(render_panel(PanelKind::Network, &snap, &collector.history, None, &cfg, &ui_lan).is_some());
        }
        ui_lan.lan_mode = 0; ui_lan.selected_lan_host = Some("192.168.2.1".into());
        assert!(render_panel(PanelKind::Network, &snap, &collector.history, None, &cfg, &ui_lan).is_some());
        ui_lan.lan_mode = 1; ui_lan.selected_bonjour_svc = Some("_airplay._tcp".into());
        assert!(render_panel(PanelKind::Network, &snap, &collector.history, None, &cfg, &ui_lan).is_some());
        ui_lan.lan_mode = 2; ui_lan.selected_upnp_dev = Some("192.168.2.1".into());
        assert!(render_panel(PanelKind::Network, &snap, &collector.history, None, &cfg, &ui_lan).is_some());

        // Tools tab: Ping Pro, DNS, 65K Ports, GeoIP Traceroute, Whois, MAC, IPCalc
        let mut ui_tools = PanelUiState::default();
        ui_tools.network_tab = 3;
        ui_tools.ping_tool = Some(ostat_core::net_analyzer::PingToolResult {
            host: "1.1.1.1".into(),
            resolved_ip: Some("1.1.1.1".into()),
            sent: 4, received: 4, loss_pct: 0.0,
            min_ms: Some(7.1), avg_ms: Some(8.4), max_ms: Some(9.9),
            median_ms: Some(8.2), p95_ms: Some(9.7), jitter_ms: Some(0.9),
            last_ttl: Some(56), protocol: "ICMP".into(), quality_grade: "Excellent".into(),
            samples_ms: vec![7.1, 8.2, 8.4, 9.9],
            packets: vec![ostat_core::net_analyzer::PingSample { seq: 1, latency_ms: Some(7.1), ttl: Some(56), bytes: 56, status: "ok".into() }],
            ..Default::default()
        });
        ui_tools.route_tool = Some(ostat_core::net_analyzer::TracerouteResult {
            host: "1.1.1.1".into(),
            resolved_ip: Some("1.1.1.1".into()),
            elapsed_ms: 920,
            hops: vec![
                ostat_core::net_analyzer::TraceHop { hop: 1, ip: "192.168.2.1".into(), latency_ms: Some(1.2), is_private: true, ..Default::default() },
                ostat_core::net_analyzer::TraceHop { hop: 2, ip: "1.1.1.1".into(), hostname: Some("one.one.one.one".into()), latency_ms: Some(8.5), city: Some("Ashburn".into()), country_code: Some("US".into()), lat: Some(39.04), lon: Some(-77.49), ..Default::default() },
            ],
            note: None,
        });
        for tk in 0..=6 {
            ui_tools.net_tool_kind = tk;
            assert!(render_panel(PanelKind::Network, &snap, &collector.history, None, &cfg, &ui_tools).is_some());
        }

        // Open Ports Sankey (tab 4), Disk SpaceMap + File Locks, CPU Activity Monitor
        let mut ui_ins = PanelUiState::default();
        ui_ins.inspector = Some(ostat_core::inspector::sample_ports_and_files());
        ui_ins.network_tab = 4;
        assert!(render_panel(PanelKind::Network, &snap, &collector.history, None, &cfg, &ui_ins).is_some());
        ui_ins.disk_tab = 2;
        assert!(render_panel(PanelKind::Disks, &snap, &collector.history, None, &cfg, &ui_ins).is_some());
        ui_ins.cpu_tab = 1;
        assert!(render_panel(PanelKind::Cpu, &snap, &collector.history, None, &cfg, &ui_ins).is_some());
        ui_ins.triage_report = Some(ostat_core::triage::run_first_five_minutes(&snap));
        ui_ins.selected_triage_step = Some(1);
        ui_ins.cpu_tab = 2;
        assert!(render_panel(PanelKind::Cpu, &snap, &collector.history, None, &cfg, &ui_ins).is_some());
        ui_ins.disk_tab = 3;
        assert!(render_panel(PanelKind::Disks, &snap, &collector.history, None, &cfg, &ui_ins).is_some());
    }
}
