#[cfg(target_os = "macos")]
mod cg;
#[cfg(target_os = "windows")]
#[path = "win_canvas.rs"]
mod cg;
mod cli;
mod config;
mod daemon;
mod mcp;
#[cfg(target_os = "macos")]
mod menubar;
#[cfg(target_os = "macos")]
mod menubar_widgets;
#[cfg(target_os = "windows")]
mod menubar_widgets {
    pub use crate::cg::display_refresh_fps;
}
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod panels;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod settings_ui;
mod theme;
mod tokens;
mod tui;
#[cfg(target_os = "windows")]
mod win_ui;

#[cfg(any(target_os = "macos", target_os = "windows"))]
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use ostat_core::TelemetryCollector;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use ostat_history::HistoryStore;

#[cfg(any(target_os = "macos", target_os = "windows"))]
use crate::cg::{CGRect, Canvas};
#[cfg(any(target_os = "macos", target_os = "windows"))]
use crate::config::AppConfig;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use crate::panels::{
    render_detail_flyout, render_panel, DetailChartKind, PanelKind, PanelUiState,
};
#[cfg(any(target_os = "macos", target_os = "windows"))]
use crate::settings_ui::{render_settings_window, SettingsUiState};
#[cfg(any(target_os = "macos", target_os = "windows"))]
use crate::theme::Rgba;
#[cfg(target_os = "macos")]
use crate::theme::ThemeId;

fn print_help() {
    println!(
        "OpenStatMenus — Pure-Rust System Monitor (Liquid Glass Edition · macOS, Windows & Linux)\n\
         \n\
         USAGE:\n\
           ostatmenus                              Launch native macOS menu bar app (or GNOME daemon on Linux)\n\
           ostatmenus tui | btop | top [--interval MS] [--once]\n\
                                                   Launch interactive 24-bit TrueColor Braille console (btop-style)\n\
           ostatmenus daemon [--interval N]        Stream NDJSON telemetry + accept JSON commands (GNOME backend)\n\
           ostatmenus snapshot [--json]            Print a live telemetry snapshot\n\
           ostatmenus ports | files | inspector [--json]\n\
                                                   On-demand open ports & locked files scan (0% bg overhead)\n\
           ostatmenus proc <pid> [--json]          On-demand deep process inspector (cmdline, tree, FDs, sockets, env)\n\
           ostatmenus mcp [--http 127.0.0.1:7878] [--token SECRET] [--read-only] [--redact]\n\
                                                   Start zero-dependency MCP server (stdio JSON-RPC 2.0 or HTTP)\n\
           ostatmenus mcp-config [--redact] [--read-only]\n\
                                                   Print ready-to-paste MCP configs for AI coding & SRE agents\n\
           ostatmenus skills <install|print> [--target agents|antigravity|claude|cursor|codex|all]\n\
                                                   Install or print the bundled OpenStatMenus Agent Skill (SKILL.md)\n\
           ostatmenus config <export [file]|import <file>|reset|path>\n\
                                                   Export, import, or reset OpenStatMenus JSON configuration\n\
           ostatmenus lang [auto|en|es|pt|fr|de|ja|zh-CN|ko|it|nl|pl|ru|list]\n\
                                                   Show or set UI language (12 languages + Auto OS locale)\n\
           ostatmenus update-check [--json]        On-demand GitHub Releases version check (zero background pings)\n\
           ostatmenus triage | sysbench | bench | iperf3 | spacemap | net [--json]\n\
                                                   Headless diagnostics, benchmarks & Network Analyzer\n\
           ostatmenus watch [--interval N] [--count N]\n\
                                                   Stream live telemetry in terminal\n\
           ostatmenus history [--limit N]          Inspect recorded SQLite history\n\
           ostatmenus export-previews <dir>        Render 2x Retina PNG previews (macOS)\n\
           ostatmenus --help                       Show this help"
    );
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn run_export_showcase(dir: &str) {
    let out_dir = PathBuf::from(dir);
    let _ = std::fs::create_dir_all(&out_dir);
    let cfg = AppConfig::load();
    let db = HistoryStore::open(&AppConfig::history_db_path()).ok();
    let mut collector = TelemetryCollector::with_options(
        120,
        Some(("Seattle".into(), 47.6062, -122.3321)),
        "1.1.1.1".into(),
    );
    for _ in 0..8 {
        let _ = collector.sample();
        thread::sleep(Duration::from_millis(90));
    }
    let mut snap = collector.sample();

    // Privacy-first sanitization for public showcase banners:
    // Zero personal hostnames, IPs, domains, volume names, paths, or local apps.
    let demo_vols = ["Macintosh HD", "Data NVMe", "Backup SSD"];
    for (idx, v) in snap.disks.volumes.iter_mut().enumerate() {
        let label = demo_vols.get(idx).copied().unwrap_or("External Volume");
        v.name = label.into();
        v.mount_point = if idx == 0 { "/".into() } else { format!("/Volumes/{label}") };
    }
    snap.disks.volumes.truncate(3);
    snap.network.public_ip = Some("8.8.8.8".into());
    for (idx, iface) in snap.network.interfaces.iter_mut().enumerate() {
        if iface.ipv4.is_some() {
            iface.ipv4 = Some(format!("198.51.100.{}", 42 + idx));
        }
        if iface.ipv6.is_some() {
            iface.ipv6 = Some(format!("2001:db8:42::{}", 10 + idx));
        }
    }
    let demo_apps = [
        "OpenStatMenus",
        "WindowServer",
        "Browser",
        "CodeEditor",
        "Terminal",
        "MediaStudio",
        "SyncDaemon",
        "BackupAgent",
    ];
    for (idx, p) in snap.processes.top_cpu.iter_mut().enumerate() {
        p.name = demo_apps[idx % demo_apps.len()].into();
        p.user = "demo".into();
    }
    for (idx, p) in snap.processes.top_memory.iter_mut().enumerate() {
        p.name = demo_apps[idx % demo_apps.len()].into();
        p.user = "demo".into();
    }
    for (idx, p) in snap.processes.top_disk.iter_mut().enumerate() {
        p.name = demo_apps[idx % demo_apps.len()].into();
        p.user = "demo".into();
    }
    for (idx, p) in snap.processes.top_energy.iter_mut().enumerate() {
        p.name = demo_apps[idx % demo_apps.len()].into();
        p.user = "demo".into();
    }
    for (idx, p) in snap.gpu.top_processes.iter_mut().enumerate() {
        p.name = demo_apps[idx % demo_apps.len()].into();
    }

    // Build sanitized RFC 5737 / RFC 3849 NetworkInfoSnapshot
    let mut demo_net_info = ostat_core::net_analyzer::collect_network_info();
    demo_net_info.connection.default_gateway_v4 = Some("198.51.100.1".into());
    demo_net_info.connection.dns_servers_v4 = vec!["198.51.100.1".into(), "1.1.1.1".into()];
    demo_net_info.connection.external_ipv4 = Some("8.8.8.8".into());
    demo_net_info.connection.default_gateway_v6 = Some("2001:db8:42::1".into());
    demo_net_info.connection.dns_servers_v6 = vec!["2001:db8:42::1".into()];
    demo_net_info.connection.external_ipv6 = None;
    demo_net_info.wifi.connected = true;
    demo_net_info.wifi.interface = "en0".into();
    demo_net_info.wifi.ssid = Some("Studio-5G".into());
    demo_net_info.wifi.bssid = Some("00:00:5e:00:53:01".into());
    demo_net_info.wifi.vendor = Some("IEEE Example".into());
    demo_net_info.wifi.ipv4 = Some("198.51.100.42".into());
    demo_net_info.wifi.subnet_mask = Some("255.255.255.0".into());
    demo_net_info.wifi.ipv6_addresses = vec!["2001:db8:42::42/64".into()];
    for (idx, iface) in demo_net_info.interfaces.iter_mut().enumerate() {
        if iface.ipv4.is_some() {
            iface.ipv4 = Some(format!("198.51.100.{}", 42 + idx));
        }
        iface.ipv6_addresses = vec![format!("2001:db8:42::{}/64", 42 + idx)];
        if iface.mac.is_some() {
            iface.mac = Some(format!("00:00:5e:00:53:{:02x}", 10 + idx));
        }
    }

    // 1. Live Compute Benchmark (real Metal GPU Compute on Apple Silicon + History & Comparison!)
    let mut bench_ui = PanelUiState::default();
    bench_ui.cpu_tab = 3;
    bench_ui.sys_bench_result = Some(ostat_core::sys_bench::run_sys_benchmark());
    if let Some(p) = render_panel(PanelKind::Cpu, &snap, &collector.history, db.as_ref(), &cfg, &bench_ui) {
        let _ = p.image.save_png(&out_dir.join("panel_cpu_bench_live.png"));
    }

    // 2. Live Disk Speed Test (real 128 MB NVMe test with dual speedometers + video matrix)
    let mut db_ui = PanelUiState::default();
    db_ui.disk_tab = 3;
    let mut disk_res = ostat_core::disk_bench::run_disk_bench(
        ostat_core::disk_bench::DiskBenchConfig {
            target_path: String::new(),
            mode: "sequential".into(),
            size_mb: 128,
            block_kb: 1024,
            direct_io: true,
        },
    );
    disk_res.target_path = "/".into();
    db_ui.disk_bench_result = Some(disk_res);
    if let Some(p) = render_panel(PanelKind::Disks, &snap, &collector.history, db.as_ref(), &cfg, &db_ui) {
        let _ = p.image.save_png(&out_dir.join("panel_disks_bench_live.png"));
    }

    // 3. Live Internet Speed Test (real CacheFly Anycast 4s dual-gauge test, sanitized network info)
    let mut sp_ui = PanelUiState::default();
    sp_ui.network_tab = 1;
    sp_ui.speed_test_mode = 0;
    sp_ui.net_info = Some(demo_net_info.clone());
    sp_ui.speed_test = Some(ostat_core::net_analyzer::run_speed_test_with_duration(4));
    if let Some(p) = render_panel(PanelKind::Network, &snap, &collector.history, db.as_ref(), &cfg, &sp_ui) {
        let _ = p.image.save_png(&out_dir.join("panel_network_speed_live.png"));
    }

    // 4. Network Info + Vector World Coastlines GeoIP Map (public 8.8.8.8 + RFC 5737 LAN)
    let mut ni_ui = PanelUiState::default();
    ni_ui.network_tab = 1;
    ni_ui.public_ip_geo = Some(ostat_core::net_analyzer::lookup_ip_geo("8.8.8.8"));
    ni_ui.net_info = Some(demo_net_info);
    if let Some(p) = render_panel(PanelKind::Network, &snap, &collector.history, db.as_ref(), &cfg, &ni_ui) {
        let _ = p.image.save_png(&out_dir.join("panel_network_info_live.png"));
    }
    if let Some(f) = render_detail_flyout(
        DetailChartKind::GeoMap,
        &snap,
        &collector.history,
        db.as_ref(),
        &cfg,
        &ni_ui,
        ostat_history::HistoryRange::Live,
        None,
    ) {
        let _ = f.image.save_png(&out_dir.join("flyout_geomap_live.png"));
    }

    // 5. Sanitized RFC 5737 LAN Discovery (Custom CIDR bar + demo hosts & service badges)
    let mut lan_ui = PanelUiState::default();
    lan_ui.network_tab = 2;
    lan_ui.lan_mode = 0;
    lan_ui.lan_scan = Some(ostat_core::net_analyzer::LanScanResult {
        subnet_cidr: "198.51.100.0/24".into(),
        scan_ms: 486,
        hosts: vec![
            ostat_core::net_analyzer::LanHost {
                ip: "198.51.100.1".into(),
                hostname: Some("gateway.example.local".into()),
                mac: Some("00:00:5e:00:53:01".into()),
                vendor: Some("Network Router".into()),
                latency_ms: Some(0.9),
                open_ports: vec![53, 80, 443],
                is_gateway: true,
                is_self: false,
                has_web: true,
                has_bonjour: true,
            },
            ostat_core::net_analyzer::LanHost {
                ip: "198.51.100.10".into(),
                hostname: Some("nas-vault.example.local".into()),
                mac: Some("00:00:5e:00:53:10".into()),
                vendor: Some("Storage Server".into()),
                latency_ms: Some(1.4),
                open_ports: vec![22, 80, 443, 445],
                is_gateway: false,
                is_self: false,
                has_web: true,
                has_bonjour: true,
            },
            ostat_core::net_analyzer::LanHost {
                ip: "198.51.100.24".into(),
                hostname: Some("build-node.example.local".into()),
                mac: Some("00:00:5e:00:53:24".into()),
                vendor: Some("Linux Server".into()),
                latency_ms: Some(1.8),
                open_ports: vec![22, 8080],
                is_gateway: false,
                is_self: false,
                has_web: true,
                has_bonjour: false,
            },
            ostat_core::net_analyzer::LanHost {
                ip: "198.51.100.42".into(),
                hostname: Some("workstation.example.local".into()),
                mac: Some("00:00:5e:00:53:42".into()),
                vendor: Some("Apple Silicon".into()),
                latency_ms: Some(0.2),
                open_ports: vec![22, 5000],
                is_gateway: false,
                is_self: true,
                has_web: false,
                has_bonjour: true,
            },
            ostat_core::net_analyzer::LanHost {
                ip: "198.51.100.64".into(),
                hostname: Some("media-hub.example.local".into()),
                mac: Some("00:00:5e:00:53:64".into()),
                vendor: Some("Media Appliance".into()),
                latency_ms: Some(2.3),
                open_ports: vec![80, 443, 5353],
                is_gateway: false,
                is_self: false,
                has_web: true,
                has_bonjour: true,
            },
            ostat_core::net_analyzer::LanHost {
                ip: "198.51.100.80".into(),
                hostname: Some("laser-printer.example.local".into()),
                mac: Some("00:00:5e:00:53:80".into()),
                vendor: Some("Office Printer".into()),
                latency_ms: Some(4.1),
                open_ports: vec![80, 631],
                is_gateway: false,
                is_self: false,
                has_web: true,
                has_bonjour: true,
            },
            ostat_core::net_analyzer::LanHost {
                ip: "198.51.100.92".into(),
                hostname: Some("ap-studio.example.local".into()),
                mac: Some("00:00:5e:00:53:92".into()),
                vendor: Some("Wi-Fi Access Point".into()),
                latency_ms: Some(1.6),
                open_ports: vec![22, 443],
                is_gateway: false,
                is_self: false,
                has_web: true,
                has_bonjour: false,
            },
        ],
    });
    if let Some(p) = render_panel(PanelKind::Network, &snap, &collector.history, db.as_ref(), &cfg, &lan_ui) {
        let _ = p.image.save_png(&out_dir.join("panel_network_lan_live.png"));
    }

    // 6. Live First 5 Minutes Triage + Sanitized Treemap + Sanitized File Locks & Traffic Sankeys
    let mut tr_ui = PanelUiState::default();
    tr_ui.cpu_tab = 2;
    tr_ui.triage_report = Some(ostat_core::triage::run_first_five_minutes(&snap));
    tr_ui.selected_triage_step = Some(1);
    if let Some(p) = render_panel(PanelKind::Cpu, &snap, &collector.history, db.as_ref(), &cfg, &tr_ui) {
        let _ = p.image.save_png(&out_dir.join("panel_cpu_triage_live.png"));
    }

    let gb = 1024u64 * 1024 * 1024;
    let demo_space_map = ostat_core::storage_map::SpaceMapSnapshot {
        captured_at: chrono::Utc::now(),
        root_path: "/Users/demo".into(),
        scan_ms: 214,
        total_bytes: 128 * gb,
        total_files: 42_810,
        total_dirs: 3_412,
        truncated: false,
        breakdown: ostat_core::storage_map::StorageBreakdown {
            volume_name: "Macintosh HD".into(),
            total_bytes: 512 * gb,
            used_bytes: 218 * gb,
            free_bytes: 294 * gb,
            categories: vec![
                ostat_core::storage_map::StorageCategory { id: "dev".into(), label: "Developer".into(), bytes: 52 * gb, pct: 40.6 },
                ostat_core::storage_map::StorageCategory { id: "media".into(), label: "Media".into(), bytes: 34 * gb, pct: 26.6 },
                ostat_core::storage_map::StorageCategory { id: "docs".into(), label: "Documents".into(), bytes: 24 * gb, pct: 18.8 },
                ostat_core::storage_map::StorageCategory { id: "other".into(), label: "Other".into(), bytes: 18 * gb, pct: 14.0 },
            ],
            estimated: false,
        },
        categories: vec![
            ostat_core::storage_map::StorageCategory { id: "dev".into(), label: "Developer".into(), bytes: 52 * gb, pct: 40.6 },
            ostat_core::storage_map::StorageCategory { id: "media".into(), label: "Media".into(), bytes: 34 * gb, pct: 26.6 },
            ostat_core::storage_map::StorageCategory { id: "docs".into(), label: "Documents".into(), bytes: 24 * gb, pct: 18.8 },
            ostat_core::storage_map::StorageCategory { id: "other".into(), label: "Other".into(), bytes: 18 * gb, pct: 14.0 },
        ],
        rects: vec![
            ostat_core::storage_map::TreemapRect { x: 0.0, y: 0.0, w: 0.48, h: 0.62, name: "Projects".into(), path: "/Users/demo/Projects".into(), bytes: 38 * gb, pct: 29.7, category: "dev".into(), is_dir: true },
            ostat_core::storage_map::TreemapRect { x: 0.0, y: 0.62, w: 0.48, h: 0.38, name: "MediaLibrary".into(), path: "/Users/demo/MediaLibrary".into(), bytes: 24 * gb, pct: 18.8, category: "media".into(), is_dir: true },
            ostat_core::storage_map::TreemapRect { x: 0.48, y: 0.0, w: 0.52, h: 0.40, name: "Documents".into(), path: "/Users/demo/Documents".into(), bytes: 22 * gb, pct: 17.2, category: "docs".into(), is_dir: true },
            ostat_core::storage_map::TreemapRect { x: 0.48, y: 0.40, w: 0.30, h: 0.34, name: "BuildCache".into(), path: "/Users/demo/BuildCache".into(), bytes: 14 * gb, pct: 10.9, category: "dev".into(), is_dir: true },
            ostat_core::storage_map::TreemapRect { x: 0.78, y: 0.40, w: 0.22, h: 0.34, name: "Archives".into(), path: "/Users/demo/Archives".into(), bytes: 10 * gb, pct: 7.8, category: "other".into(), is_dir: true },
            ostat_core::storage_map::TreemapRect { x: 0.48, y: 0.74, w: 0.26, h: 0.26, name: "Datasets".into(), path: "/Users/demo/Datasets".into(), bytes: 9 * gb, pct: 7.0, category: "other".into(), is_dir: true },
            ostat_core::storage_map::TreemapRect { x: 0.74, y: 0.74, w: 0.14, h: 0.26, name: "Downloads".into(), path: "/Users/demo/Downloads".into(), bytes: 6 * gb, pct: 4.7, category: "docs".into(), is_dir: true },
            ostat_core::storage_map::TreemapRect { x: 0.88, y: 0.74, w: 0.12, h: 0.26, name: "Containers".into(), path: "/Users/demo/Containers".into(), bytes: 5 * gb, pct: 3.9, category: "media".into(), is_dir: true },
        ],
        largest_items: vec![
            ostat_core::storage_map::SpaceItem { name: "Projects".into(), path: "/Users/demo/Projects".into(), bytes: 38 * gb, pct: 29.7, category: "dev".into(), is_dir: true },
            ostat_core::storage_map::SpaceItem { name: "MediaLibrary".into(), path: "/Users/demo/MediaLibrary".into(), bytes: 24 * gb, pct: 18.8, category: "media".into(), is_dir: true },
            ostat_core::storage_map::SpaceItem { name: "Documents".into(), path: "/Users/demo/Documents".into(), bytes: 22 * gb, pct: 17.2, category: "docs".into(), is_dir: true },
            ostat_core::storage_map::SpaceItem { name: "BuildCache".into(), path: "/Users/demo/BuildCache".into(), bytes: 14 * gb, pct: 10.9, category: "dev".into(), is_dir: true },
            ostat_core::storage_map::SpaceItem { name: "Archives".into(), path: "/Users/demo/Archives".into(), bytes: 10 * gb, pct: 7.8, category: "other".into(), is_dir: true },
            ostat_core::storage_map::SpaceItem { name: "dataset-v2.tar.zst".into(), path: "/Users/demo/Datasets/dataset-v2.tar.zst".into(), bytes: 9 * gb, pct: 7.0, category: "other".into(), is_dir: false },
            ostat_core::storage_map::SpaceItem { name: "demo-render-4k.mov".into(), path: "/Users/demo/MediaLibrary/demo-render-4k.mov".into(), bytes: 6 * gb, pct: 4.7, category: "media".into(), is_dir: false },
            ostat_core::storage_map::SpaceItem { name: "toolchain-sdk.dmg".into(), path: "/Users/demo/Downloads/toolchain-sdk.dmg".into(), bytes: 5 * gb, pct: 3.9, category: "docs".into(), is_dir: false },
        ],
    };
    let mut sm_ui = PanelUiState::default();
    sm_ui.disk_tab = 1;
    sm_ui.space_map = Some(demo_space_map);
    if let Some(p) = render_panel(PanelKind::Disks, &snap, &collector.history, db.as_ref(), &cfg, &sm_ui) {
        let _ = p.image.save_png(&out_dir.join("panel_disks_spacemap_live.png"));
    }

    let demo_inspector = ostat_core::inspector::InspectorSnapshot {
        captured_at: chrono::Utc::now(),
        scan_ms: 82,
        is_elevated: true,
        total_listening_ports: 12,
        total_active_ports: 38,
        total_locked_files: 6,
        total_open_write_files: 19,
        ports: vec![
            ostat_core::inspector::OpenPortEntry { pid: 1042, process: "OpenStatMenus".into(), protocol: "TCP".into(), local_addr: "198.51.100.42:8443".into(), port: 8443, remote_addr: None, state: "LISTEN".into() },
            ostat_core::inspector::OpenPortEntry { pid: 2110, process: "Browser".into(), protocol: "TCP".into(), local_addr: "198.51.100.42:52410".into(), port: 52410, remote_addr: Some("203.0.113.20:443".into()), state: "ESTABLISHED".into() },
            ostat_core::inspector::OpenPortEntry { pid: 2480, process: "CodeEditor".into(), protocol: "TCP".into(), local_addr: "198.51.100.42:52891".into(), port: 52891, remote_addr: Some("192.0.2.44:443".into()), state: "ESTABLISHED".into() },
        ],
        files: vec![
            ostat_core::inspector::LockedFileEntry { pid: 2480, process: "CodeEditor".into(), path: "/Users/demo/Projects/app/.git/index.lock".into(), short_name: "index.lock".into(), category: "Workspace".into(), access: "RW".into(), is_locked: true },
            ostat_core::inspector::LockedFileEntry { pid: 2110, process: "Browser".into(), path: "/Users/demo/Library/Caches/Browser/profile.sqlite-wal".into(), short_name: "profile.sqlite-wal".into(), category: "Database".into(), access: "RW".into(), is_locked: true },
            ostat_core::inspector::LockedFileEntry { pid: 3120, process: "DatabaseSrv".into(), path: "/Users/demo/Datasets/telemetry.db".into(), short_name: "telemetry.db".into(), category: "Database".into(), access: "RW".into(), is_locked: true },
            ostat_core::inspector::LockedFileEntry { pid: 4015, process: "MediaStudio".into(), path: "/Users/demo/MediaLibrary/timeline.cache".into(), short_name: "timeline.cache".into(), category: "Media".into(), access: "W".into(), is_locked: false },
            ostat_core::inspector::LockedFileEntry { pid: 1042, process: "OpenStatMenus".into(), path: "/Users/demo/.config/ostatmenus/history.db".into(), short_name: "history.db".into(), category: "Database".into(), access: "RW".into(), is_locked: true },
            ostat_core::inspector::LockedFileEntry { pid: 5190, process: "BackupAgent".into(), path: "/Users/demo/Archives/snapshot-daily.tar".into(), short_name: "snapshot-daily.tar".into(), category: "Archive".into(), access: "W".into(), is_locked: false },
        ],
        port_flows: vec![
            ostat_core::inspector::SankeyFlow { source: "Browser".into(), target: ":443 TCP".into(), weight: 8, tag: "ESTABLISHED".into() },
            ostat_core::inspector::SankeyFlow { source: "CodeEditor".into(), target: ":443 TCP".into(), weight: 5, tag: "ESTABLISHED".into() },
            ostat_core::inspector::SankeyFlow { source: "DatabaseSrv".into(), target: ":5432 TCP".into(), weight: 4, tag: "LISTEN".into() },
            ostat_core::inspector::SankeyFlow { source: "SyncDaemon".into(), target: ":8443 TCP".into(), weight: 3, tag: "LISTEN".into() },
        ],
        file_flows: vec![
            ostat_core::inspector::SankeyFlow { source: "CodeEditor".into(), target: "index.lock".into(), weight: 6, tag: "LOCK".into() },
            ostat_core::inspector::SankeyFlow { source: "Browser".into(), target: "profile.sqlite-wal".into(), weight: 5, tag: "LOCK".into() },
            ostat_core::inspector::SankeyFlow { source: "DatabaseSrv".into(), target: "telemetry.db".into(), weight: 5, tag: "LOCK".into() },
            ostat_core::inspector::SankeyFlow { source: "MediaStudio".into(), target: "timeline.cache".into(), weight: 4, tag: "WRITE".into() },
            ostat_core::inspector::SankeyFlow { source: "OpenStatMenus".into(), target: "history.db".into(), weight: 3, tag: "LOCK".into() },
            ostat_core::inspector::SankeyFlow { source: "BackupAgent".into(), target: "snapshot-daily.tar".into(), weight: 3, tag: "WRITE".into() },
        ],
        host_flows: vec![
            ostat_core::inspector::SankeyFlow { source: "Browser".into(), target: "cdn.example.com".into(), weight: 9, tag: "HTTPS".into() },
            ostat_core::inspector::SankeyFlow { source: "Browser".into(), target: "api.example.org".into(), weight: 5, tag: "HTTPS".into() },
            ostat_core::inspector::SankeyFlow { source: "CodeEditor".into(), target: "git.example.net".into(), weight: 6, tag: "HTTPS".into() },
            ostat_core::inspector::SankeyFlow { source: "CodeEditor".into(), target: "198.51.100.24".into(), weight: 4, tag: "SSH".into() },
            ostat_core::inspector::SankeyFlow { source: "MediaStudio".into(), target: "198.51.100.10".into(), weight: 5, tag: "LAN".into() },
            ostat_core::inspector::SankeyFlow { source: "SyncDaemon".into(), target: "203.0.113.44".into(), weight: 4, tag: "HTTPS".into() },
            ostat_core::inspector::SankeyFlow { source: "BackupAgent".into(), target: "198.51.100.10".into(), weight: 4, tag: "LAN".into() },
            ostat_core::inspector::SankeyFlow { source: "Terminal".into(), target: "192.0.2.88".into(), weight: 3, tag: "SSH".into() },
            ostat_core::inspector::SankeyFlow { source: "Resolver".into(), target: "1.1.1.1".into(), weight: 3, tag: "DNS".into() },
            ostat_core::inspector::SankeyFlow { source: "PackageMgr".into(), target: "registry.example.org".into(), weight: 3, tag: "HTTPS".into() },
        ],
    };

    let mut lk_ui = PanelUiState::default();
    lk_ui.disk_tab = 2;
    lk_ui.inspector = Some(demo_inspector.clone());
    if let Some(p) = render_panel(PanelKind::Disks, &snap, &collector.history, db.as_ref(), &cfg, &lk_ui) {
        let _ = p.image.save_png(&out_dir.join("panel_disks_locks_live.png"));
    }

    let mut net_ui = PanelUiState::default();
    net_ui.network_tab = 0;
    net_ui.traffic_sankey_mode = 0;
    net_ui.inspector = Some(demo_inspector.clone());
    if let Some(p) = render_panel(PanelKind::Network, &snap, &collector.history, db.as_ref(), &cfg, &net_ui) {
        let _ = p.image.save_png(&out_dir.join("panel_network_traffic_live.png"));
    }
    if let Some(f) = render_detail_flyout(
        DetailChartKind::TrafficSankey,
        &snap,
        &collector.history,
        db.as_ref(),
        &cfg,
        &net_ui,
        ostat_history::HistoryRange::Live,
        None,
    ) {
        let _ = f.image.save_png(&out_dir.join("flyout_sankey_live.png"));
    }

    let mut pt_ui = PanelUiState::default();
    pt_ui.network_tab = 4;
    pt_ui.inspector = Some(demo_inspector);
    if let Some(p) = render_panel(PanelKind::Network, &snap, &collector.history, db.as_ref(), &cfg, &pt_ui) {
        let _ = p.image.save_png(&out_dir.join("panel_network_ports_live.png"));
    }

    println!("SHOWCASE_PANELS_READY: {}", out_dir.display());
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn run_export_previews(dir: &str) {
    let out_dir = PathBuf::from(dir);
    let _ = std::fs::create_dir_all(&out_dir);
    let cfg = AppConfig::load();
    let mut collector = TelemetryCollector::with_options(
        60,
        cfg.custom_weather_city.clone(),
        cfg.ping_host.clone(),
    );
    // Collect a few live samples so graphs & weather/ping populate cleanly
    for _ in 0..8 {
        let _ = collector.sample();
        thread::sleep(Duration::from_millis(160));
    }
    let snap = collector.sample();
    let db = HistoryStore::open(&AppConfig::history_db_path()).ok();
    let ui = PanelUiState::default();

    let kinds = [
        ("cpu", PanelKind::Cpu),
        ("memory", PanelKind::Memory),
        ("disks", PanelKind::Disks),
        ("network", PanelKind::Network),
        ("sensors", PanelKind::Sensors),
        ("battery", PanelKind::Battery),
        ("time", PanelKind::Time),
        ("astronomy", PanelKind::Astronomy),
        ("weather", PanelKind::Weather),
        ("combined", PanelKind::Combined),
    ];
    for (name, kind) in kinds {
        if let Some(p) = render_panel(kind, &snap, &collector.history, db.as_ref(), &cfg, &ui) {
            let path = out_dir.join(format!("panel_{name}.png"));
            if let Err(e) = p.image.save_png(&path) {
                eprintln!("Failed saving {}: {e}", path.display());
            } else {
                println!("Saved {} ({:.0}x{:.0}pt @2x)", path.display(), p.width, p.height);
            }
        }
    }

    let mut act_ui = PanelUiState::default();
    act_ui.cpu_tab = 1;
    if let Some(p) = render_panel(PanelKind::Cpu, &snap, &collector.history, db.as_ref(), &cfg, &act_ui) {
        let path = out_dir.join("panel_cpu_activity.png");
        let _ = p.image.save_png(&path);
        println!("Saved {} ({:.0}x{:.0}pt @2x)", path.display(), p.width, p.height);
    }

    // Also render on-demand Network Analyzer Info, Open Ports Sankey, Disk Space Map Treemap, and Disk File Locks Sankey!
    let mut ninfo_ui = PanelUiState::default();
    ninfo_ui.network_tab = 1;
    ninfo_ui.net_info = Some(ostat_core::net_analyzer::collect_network_info());
    if let Some(p) = render_panel(PanelKind::Network, &snap, &collector.history, db.as_ref(), &cfg, &ninfo_ui) {
        let path = out_dir.join("panel_network_info.png");
        let _ = p.image.save_png(&path);
        println!("Saved {} ({:.0}x{:.0}pt @2x)", path.display(), p.width, p.height);
    }

    let mut ntools_ui = PanelUiState::default();
    ntools_ui.network_tab = 3;
    ntools_ui.net_tool_kind = 6; // IP Calculator preview
    if let Some(p) = render_panel(PanelKind::Network, &snap, &collector.history, db.as_ref(), &cfg, &ntools_ui) {
        let path = out_dir.join("panel_network_tools.png");
        let _ = p.image.save_png(&path);
        println!("Saved {} ({:.0}x{:.0}pt @2x)", path.display(), p.width, p.height);
    }

    let ins_snap = ostat_core::inspector::sample_ports_and_files();
    let mut net_ui = PanelUiState::default();
    net_ui.network_tab = 4;
    net_ui.inspector = Some(ins_snap.clone());
    if let Some(p) = render_panel(PanelKind::Network, &snap, &collector.history, db.as_ref(), &cfg, &net_ui) {
        let path = out_dir.join("panel_network_ports.png");
        let _ = p.image.save_png(&path);
        println!("Saved {} ({:.0}x{:.0}pt @2x)", path.display(), p.width, p.height);
    }

    let sm_snap = ostat_core::storage_map::scan_space_map(None);
    let mut sm_ui = PanelUiState::default();
    sm_ui.disk_tab = 1;
    sm_ui.space_map = Some(sm_snap);
    if let Some(p) = render_panel(PanelKind::Disks, &snap, &collector.history, db.as_ref(), &cfg, &sm_ui) {
        let path = out_dir.join("panel_disks_spacemap.png");
        let _ = p.image.save_png(&path);
        println!("Saved {} ({:.0}x{:.0}pt @2x)", path.display(), p.width, p.height);
    }

    let mut lk_ui = PanelUiState::default();
    lk_ui.disk_tab = 2;
    lk_ui.inspector = Some(ins_snap);
    if let Some(p) = render_panel(PanelKind::Disks, &snap, &collector.history, db.as_ref(), &cfg, &lk_ui) {
        let path = out_dir.join("panel_disks_locks.png");
        let _ = p.image.save_png(&path);
        println!("Saved {} ({:.0}x{:.0}pt @2x)", path.display(), p.width, p.height);
    }

    // 5-Min Triage preview (live report + score ring)
    let mut tr_ui = PanelUiState::default();
    tr_ui.cpu_tab = 2;
    tr_ui.triage_report = Some(ostat_core::triage::run_first_five_minutes(&snap));
    tr_ui.selected_triage_step = Some(1);
    if let Some(p) = render_panel(PanelKind::Cpu, &snap, &collector.history, db.as_ref(), &cfg, &tr_ui) {
        let path = out_dir.join("panel_cpu_triage.png");
        let _ = p.image.save_png(&path);
        println!("Saved {} ({:.0}x{:.0}pt @2x)", path.display(), p.width, p.height);
    }

    // Disk Speed Test preview (live busy progress bar + dual speedometer gauges)
    let mut db_ui = PanelUiState::default();
    db_ui.disk_tab = 3;
    db_ui.busy_disk_bench = true;
    db_ui.anim_tick = 7;
    if let Some(p) = render_panel(PanelKind::Disks, &snap, &collector.history, db.as_ref(), &cfg, &db_ui) {
        let path = out_dir.join("panel_disks_bench.png");
        let _ = p.image.save_png(&path);
        println!("Saved {} ({:.0}x{:.0}pt @2x)", path.display(), p.width, p.height);
    }

    // Unified Speed Test Studio (LAN iPerf3 mode with smooth area chart + dual gauges)
    let mut sp_ui = PanelUiState::default();
    sp_ui.network_tab = 1;
    sp_ui.speed_test_mode = 1;
    sp_ui.iperf3_host = Some("127.0.0.1".into());
    sp_ui.iperf3_server_on = true;
    sp_ui.net_info = Some(ostat_core::net_analyzer::collect_network_info());
    sp_ui.iperf3_result = Some(ostat_core::iperf3::Iperf3Result {
        host: "127.0.0.1".into(),
        port: 5201,
        direction: "both".into(),
        parallel: 2,
        duration_secs: 4.0,
        latency_ms: Some(0.4),
        mbps: 18420.0,
        download_mbps: Some(18420.0),
        upload_mbps: Some(16890.0),
        bytes_transferred: 9_240_000_000,
        download_samples_mbps: vec![12100.0, 15800.0, 17900.0, 18420.0, 18150.0, 18600.0, 18300.0, 18520.0],
        upload_samples_mbps: vec![11400.0, 14600.0, 16200.0, 16890.0, 16540.0, 17120.0, 16780.0, 16950.0],
        grade: "S+".into(),
        summary: "Loopback 18.4 Gbps ↓ / 16.9 Gbps ↑".into(),
        ..Default::default()
    });
    if let Some(p) = render_panel(PanelKind::Network, &snap, &collector.history, db.as_ref(), &cfg, &sp_ui) {
        let path = out_dir.join("panel_network_speed_lan.png");
        let _ = p.image.save_png(&path);
        println!("Saved {} ({:.0}x{:.0}pt @2x)", path.display(), p.width, p.height);
    }

    // LAN Discovery scanning progress bar preview
    let mut lan_ui = PanelUiState::default();
    lan_ui.network_tab = 2;
    lan_ui.busy_lan = true;
    lan_ui.anim_tick = 5;
    if let Some(p) = render_panel(PanelKind::Network, &snap, &collector.history, db.as_ref(), &cfg, &lan_ui) {
        let path = out_dir.join("panel_network_lan_scanning.png");
        let _ = p.image.save_png(&path);
        println!("Saved {} ({:.0}x{:.0}pt @2x)", path.display(), p.width, p.height);
    }

    for (tidx, tname, open_picker) in [
        (0, "general", false),
        (3, "studio_cpu", true),
        (4, "studio_memory", true),
        (5, "studio_disks", true),
        (6, "studio_network", true),
        (7, "studio_sensors", true),
        (11, "studio_combined", false),
    ] {
        let sui = SettingsUiState {
            active_tab: tidx,
            hover_pos: None,
            token_picker_open: open_picker,
            token_picker_scroll: 0.0,
            ..SettingsUiState::default()
        };
        if let Some(rs) = render_settings_window(&cfg, Some(&snap), &collector.history, db.as_ref(), &[], &sui) {
            let path = out_dir.join(format!("settings_{tname}.png"));
            if let Err(e) = rs.image.save_png(&path) {
                eprintln!("Failed saving {}: {e}", path.display());
            } else {
                println!("Saved {}", path.display());
            }
        }
    }

    // Also render a composite live macOS menu bar strip showing all composable tokens side-by-side!
    let pal = cfg.theme.palette();
    let text_col = Rgba(0.97, 0.98, 1.0, 0.98);
    let mods = ["sensors", "network", "disks", "cpu", "memory", "battery", "astronomy", "clock", "weather"];
    let mut strip_w = 16.0;
    for m in mods {
        let toks = cfg.tokens_for(m);
        for &t in toks {
            strip_w += tokens::token_width(t, &snap, &cfg) + 5.0;
        }
        strip_w += 14.0;
    }
    if let Some(c) = Canvas::new(strip_w, 28.0, 2.0) {
        c.fill_rect(0.0, 0.0, strip_w, 28.0, Rgba(0.05, 0.04, 0.06, 1.0));
        let mut x = 10.0;
        for m in mods {
            for &t in cfg.tokens_for(m) {
                tokens::draw_token(&c, x, 3.0, t, &snap, &collector.history, &cfg, &pal, text_col);
                x += tokens::token_width(t, &snap, &cfg) + 5.0;
            }
            x += 14.0;
        }
        if let Some(img) = c.finish() {
            let path = out_dir.join("menubar_strip.png");
            let _ = img.save_png(&path);
            println!("Saved {}", path.display());
        }
    }

    // Composite Liquid Glass translucence showcase + Expanded Hover Flyout + Detached Widget!
    let mut cpu_ui = PanelUiState::default();
    cpu_ui.detached = true;
    cpu_ui.pinned_on_top = true;
    cpu_ui.active_flyout = Some(DetailChartKind::CpuHistory);
    if let (Some(cpu_p), Some(flyout_cpu), Some(flyout_cores)) = (
        render_panel(PanelKind::Cpu, &snap, &collector.history, db.as_ref(), &cfg, &cpu_ui),
        render_detail_flyout(
            DetailChartKind::CpuHistory,
            &snap,
            &collector.history,
            db.as_ref(),
            &cfg,
            &cpu_ui,
            ostat_history::HistoryRange::OneHour,
            Some((210.0, 110.0)),
        ),
        render_detail_flyout(
            DetailChartKind::CpuCores,
            &snap,
            &collector.history,
            db.as_ref(),
            &cfg,
            &cpu_ui,
            ostat_history::HistoryRange::Live,
            Some((120.0, 110.0)),
        ),
    ) {
        let sw = 796.0;
        let sh = 690.0;
        if let Some(c) = Canvas::new(sw, sh, 2.0) {
            c.fill_rounded_gradient_v(0.0, 0.0, sw, sh, 0.0, Rgba(0.14, 0.28, 0.62, 1.0), Rgba(0.28, 0.10, 0.36, 1.0));
            c.fill_circle(170.0, 500.0, 220.0, Rgba(0.18, 0.70, 0.94, 0.45));
            c.fill_circle(630.0, 180.0, 240.0, Rgba(0.94, 0.36, 0.60, 0.45));

            // Left: Expanded CPU History Flyout (matching Screenshot #2!) + Expanded Per-Core Flyout below
            let fx = 24.0;
            let fy1 = sh - flyout_cpu.height - 30.0;
            c.fill_rounded_rect(fx - 4.0, fy1 - 4.0, flyout_cpu.width + 8.0, flyout_cpu.height + 8.0, 20.0, Rgba(0.0, 0.0, 0.0, 0.32));
            c.draw_image(&flyout_cpu.image, CGRect::new(fx, fy1, flyout_cpu.width, flyout_cpu.height));

            let fy2 = fy1 - flyout_cores.height - 20.0;
            c.fill_rounded_rect(fx - 4.0, fy2 - 4.0, flyout_cores.width + 8.0, flyout_cores.height + 8.0, 20.0, Rgba(0.0, 0.0, 0.0, 0.32));
            c.draw_image(&flyout_cores.image, CGRect::new(fx, fy2, flyout_cores.width, flyout_cores.height));

            // Right: Detached CPU Desktop Widget with glowing blue hovered CPU card + Pin & Close controls!
            let px = fx + flyout_cpu.width + 14.0;
            let py = sh - cpu_p.height - 30.0;
            c.fill_rounded_rect(px - 4.0, py - 4.0, cpu_p.width + 8.0, cpu_p.height + 8.0, 20.0, Rgba(0.0, 0.0, 0.0, 0.32));
            c.draw_image(&cpu_p.image, CGRect::new(px, py, cpu_p.width, cpu_p.height));

            if let Some(img) = c.finish() {
                let path = out_dir.join("flyout_and_detached_showcase.png");
                let _ = img.save_png(&path);
                println!("Saved {}", path.display());
            }
        }
    }

    // Process Deep-Inspector flyout previews (Overview, Files, Network, Tree & Env)
    let sample_pid = snap.processes.top_cpu.first().map(|p| p.pid).unwrap_or(std::process::id() as i32);
    if let Some(mut det) = ostat_core::process_detail::inspect_process(sample_pid) {
        if let Some(pe) = snap.processes.top_cpu.iter().find(|p| p.pid == sample_pid) {
            det.merge_live_rates(pe);
        }
        let mut pui = PanelUiState::default();
        pui.active_flyout = Some(DetailChartKind::ProcessInspector(sample_pid));
        pui.proc_detail = Some(det);
        for (tab, tname) in [(0, "overview"), (1, "files"), (2, "network"), (3, "tree")] {
            pui.proc_detail_tab = tab;
            if let Some(rf) = render_detail_flyout(
                DetailChartKind::ProcessInspector(sample_pid),
                &snap,
                &collector.history,
                db.as_ref(),
                &cfg,
                &pui,
                ostat_history::HistoryRange::Live,
                None,
            ) {
                let path = out_dir.join(format!("flyout_process_{tname}.png"));
                let _ = rf.image.save_png(&path);
                println!("Saved {}", path.display());
            }
        }
    }
}

#[cfg(target_os = "macos")]
fn run_generate_icon(iconset_dir: &str) {
    let dir = PathBuf::from(iconset_dir);
    let _ = std::fs::create_dir_all(&dir);
    let pal = ThemeId::LiquidGlassDark.palette();
    let specs: &[(&str, f64)] = &[
        ("icon_16x16.png", 16.0),
        ("icon_16x16@2x.png", 32.0),
        ("icon_32x32.png", 32.0),
        ("icon_32x32@2x.png", 64.0),
        ("icon_128x128.png", 128.0),
        ("icon_128x128@2x.png", 256.0),
        ("icon_256x256.png", 256.0),
        ("icon_256x256@2x.png", 512.0),
        ("icon_512x512.png", 512.0),
        ("icon_512x512@2x.png", 1024.0),
    ];
    for &(fname, px) in specs {
        if let Some(c) = Canvas::new(px, px, 1.0) {
            let pad = px * 0.08;
            let sz = px - pad * 2.0;
            let rad = sz * 0.22;
            // Deep obsidian-sapphire macOS squircle
            c.fill_rounded_gradient_v(
                pad,
                pad,
                sz,
                sz,
                rad,
                Rgba(0.11, 0.16, 0.26, 1.0),
                Rgba(0.05, 0.07, 0.12, 1.0),
            );
            c.stroke_rounded_rect(pad, pad, sz, sz, rad, (px * 0.015).max(1.0), Rgba(1.0, 1.0, 1.0, 0.22));
            // Luminous concentric telemetry rings
            let cx = px * 0.5;
            let cy = px * 0.5;
            c.draw_ring_gauge(cx, cy, sz * 0.33, (sz * 0.085).max(1.5), 0.74, Rgba(1.0, 1.0, 1.0, 0.10), pal.cpu_user);
            c.draw_ring_gauge(cx, cy, sz * 0.21, (sz * 0.075).max(1.2), 0.58, Rgba(1.0, 1.0, 1.0, 0.08), pal.ecore);
            c.fill_circle(cx, cy, sz * 0.075, pal.cpu_sys);
            if let Some(img) = c.finish() {
                let _ = img.save_png(&dir.join(fname));
            }
        }
    }
    println!("Generated Liquid Glass iconset in {}", dir.display());
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
    pub error: Option<String>,
}

pub fn check_latest_github_release() -> UpdateCheckResult {
    let cur = env!("CARGO_PKG_VERSION").to_string();
    let default_url = "https://github.com/hcilabsdev/ostatmenus/releases/latest".to_string();
    #[cfg(target_os = "windows")]
    let cmd_name = "curl.exe";
    #[cfg(not(target_os = "windows"))]
    let cmd_name = "/usr/bin/curl";

    let out = std::process::Command::new(cmd_name)
        .args([
            "-fsSL",
            "--max-time",
            "6",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: OpenStatMenus",
            "https://api.github.com/repos/hcilabsdev/ostatmenus/releases/latest",
        ])
        .output();

    let Ok(out) = out else {
        return UpdateCheckResult {
            current_version: cur.clone(),
            latest_version: cur,
            update_available: false,
            release_url: default_url,
            error: Some("curl unavailable".into()),
        };
    };
    if !out.status.success() {
        return UpdateCheckResult {
            current_version: cur.clone(),
            latest_version: cur,
            update_available: false,
            release_url: default_url,
            error: Some("GitHub API unreachable".into()),
        };
    }
    let val: serde_json::Value = match serde_json::from_slice(&out.stdout) {
        Ok(v) => v,
        Err(e) => {
            return UpdateCheckResult {
                current_version: cur.clone(),
                latest_version: cur,
                update_available: false,
                release_url: default_url,
                error: Some(format!("Invalid JSON: {e}")),
            };
        }
    };
    let latest_raw = val
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or(&cur);
    let latest = latest_raw.trim_start_matches('v').to_string();
    let release_url = val
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or(&default_url)
        .to_string();
    let parse_ver = |s: &str| -> (u32, u32, u32) {
        let mut it = s.split('.').filter_map(|p| p.parse::<u32>().ok());
        (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0))
    };
    let update_available = parse_ver(&latest) > parse_ver(&cur);
    UpdateCheckResult {
        current_version: cur,
        latest_version: latest,
        update_available,
        release_url,
        error: None,
    }
}

/// Downloads, SHA256-verifies, installs, and optionally relaunches the latest GitHub Release.
pub fn perform_self_update(relaunch: bool) -> Result<String, String> {
    let info = check_latest_github_release();
    if let Some(err) = info.error {
        return Err(format!("Update check failed: {err}"));
    }
    if !info.update_available {
        return Ok(format!("OpenStatMenus v{} is already up to date.", info.current_version));
    }

    let ver = &info.latest_version;
    let base_url = format!("https://github.com/hcilabsdev/ostatmenus/releases/download/v{ver}");
    let asset_name = if cfg!(target_os = "macos") {
        format!("OpenStatMenus-v{ver}-macos-arm64.zip")
    } else if cfg!(target_os = "windows") {
        if cfg!(target_arch = "aarch64") {
            format!("OpenStatMenus-v{ver}-windows-arm64.exe")
        } else {
            format!("OpenStatMenus-v{ver}-windows-x64.exe")
        }
    } else if cfg!(target_arch = "aarch64") {
        format!("OpenStatMenus-v{ver}-linux-arm64.tar.gz")
    } else {
        format!("OpenStatMenus-v{ver}-linux-x64-gnome.tar.gz")
    };

    #[cfg(target_os = "windows")]
    let curl = "curl.exe";
    #[cfg(not(target_os = "windows"))]
    let curl = "/usr/bin/curl";

    let tmp_dir = std::env::temp_dir().join(format!("ostatmenus-update-v{ver}"));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).map_err(|e| format!("Failed creating temp dir: {e}"))?;

    let sums_path = tmp_dir.join("SHA256SUMS.txt");
    let asset_path = tmp_dir.join(&asset_name);

    let dl_sums = std::process::Command::new(curl)
        .args(["-fsSL", "--max-time", "20", "-o"])
        .arg(&sums_path)
        .arg(format!("{base_url}/SHA256SUMS.txt"))
        .output()
        .map_err(|e| format!("curl failed: {e}"))?;
    if !dl_sums.status.success() {
        return Err("Failed to download SHA256SUMS.txt".into());
    }

    let dl_asset = std::process::Command::new(curl)
        .args(["-fsSL", "--max-time", "120", "-o"])
        .arg(&asset_path)
        .arg(format!("{base_url}/{asset_name}"))
        .output()
        .map_err(|e| format!("curl failed: {e}"))?;
    if !dl_asset.status.success() {
        return Err(format!("Failed to download {asset_name}"));
    }

    // Verify SHA-256 checksum strictly before touching any installed binary
    let sums_txt = std::fs::read_to_string(&sums_path)
        .map_err(|e| format!("Failed reading SHA256SUMS.txt: {e}"))?;
    let expected = sums_txt
        .lines()
        .find_map(|line| {
            let mut parts = line.split_whitespace();
            let hash = parts.next()?;
            let name = parts.next()?.trim_start_matches('*');
            if name == asset_name { Some(hash.to_ascii_lowercase()) } else { None }
        })
        .ok_or_else(|| format!("Checksum entry missing for {asset_name}"))?;

    let actual = {
        #[cfg(target_os = "macos")]
        {
            let out = std::process::Command::new("/usr/bin/shasum")
                .args(["-a", "256"])
                .arg(&asset_path)
                .output()
                .map_err(|e| format!("shasum failed: {e}"))?;
            String::from_utf8_lossy(&out.stdout)
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_ascii_lowercase()
        }
        #[cfg(target_os = "linux")]
        {
            let out = std::process::Command::new("sha256sum")
                .arg(&asset_path)
                .output()
                .map_err(|e| format!("sha256sum failed: {e}"))?;
            String::from_utf8_lossy(&out.stdout)
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_ascii_lowercase()
        }
        #[cfg(target_os = "windows")]
        {
            let cmd = format!("(Get-FileHash -Algorithm SHA256 -Path '{}').Hash.ToLower()", asset_path.display());
            let out = std::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-Command", &cmd])
                .output()
                .map_err(|e| format!("Get-FileHash failed: {e}"))?;
            String::from_utf8_lossy(&out.stdout).trim().to_ascii_lowercase()
        }
    };
    if actual != expected {
        return Err(format!("SHA256 mismatch for {asset_name} (expected {expected}, got {actual})"));
    }

    #[cfg(target_os = "macos")]
    {
        let extract_dir = tmp_dir.join("extract");
        std::fs::create_dir_all(&extract_dir).map_err(|e| format!("mkdir failed: {e}"))?;
        let unz = std::process::Command::new("/usr/bin/ditto")
            .args(["-x", "-k"])
            .arg(&asset_path)
            .arg(&extract_dir)
            .output()
            .map_err(|e| format!("ditto extract failed: {e}"))?;
        if !unz.status.success() {
            return Err("Failed extracting macOS update archive".into());
        }
        let new_app = extract_dir.join("OStatMenus.app");
        if !new_app.exists() {
            return Err("Extracted archive did not contain OStatMenus.app".into());
        }
        let target_app = std::path::PathBuf::from("/Applications/OStatMenus.app");
        let cmd = if relaunch {
            format!(
                "sleep 0.6; rm -rf '{}'; ditto '{}' '{}'; rm -rf '{}'; open -g '{}'",
                target_app.display(),
                new_app.display(),
                target_app.display(),
                tmp_dir.display(),
                target_app.display()
            )
        } else {
            format!(
                "rm -rf '{}'; ditto '{}' '{}'; rm -rf '{}'",
                target_app.display(),
                new_app.display(),
                target_app.display(),
                tmp_dir.display()
            )
        };
        if relaunch {
            let _ = std::process::Command::new("/bin/sh").args(["-c", &cmd]).spawn();
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(250));
                std::process::exit(0);
            });
        } else {
            let st = std::process::Command::new("/bin/sh")
                .args(["-c", &cmd])
                .status()
                .map_err(|e| format!("install failed: {e}"))?;
            if !st.success() {
                return Err("Failed replacing /Applications/OStatMenus.app".into());
            }
        }
        Ok(format!("Verified & updating to OpenStatMenus v{ver}"))
    }

    #[cfg(target_os = "windows")]
    {
        let cur_exe = std::env::current_exe().map_err(|e| format!("current_exe failed: {e}"))?;
        let swap_bat = tmp_dir.join("swap.cmd");
        let relaunch_line = if relaunch {
            format!("start \"\" \"{}\"", cur_exe.display())
        } else {
            String::new()
        };
        let bat = format!(
            "@echo off\r\ntimeout /t 1 /nobreak >nul\r\nmove /y \"{}\" \"{}\"\r\n{}\r\n",
            asset_path.display(),
            cur_exe.display(),
            relaunch_line
        );
        std::fs::write(&swap_bat, bat).map_err(|e| format!("write swap script failed: {e}"))?;
        let _ = std::process::Command::new("cmd.exe")
            .args(["/c", &swap_bat.to_string_lossy()])
            .spawn();
        if relaunch {
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(250));
                std::process::exit(0);
            });
        }
        Ok(format!("Verified & updating to OpenStatMenus v{ver}"))
    }

    #[cfg(target_os = "linux")]
    {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
        let dst_bin = std::path::PathBuf::from(home).join(".local/bin/ostatmenus");
        if let Some(p) = dst_bin.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let ex_dir = tmp_dir.join("extract");
        std::fs::create_dir_all(&ex_dir).map_err(|e| format!("mkdir failed: {e}"))?;
        let tar = std::process::Command::new("tar")
            .args(["-xzf"])
            .arg(&asset_path)
            .arg("-C")
            .arg(&ex_dir)
            .status()
            .map_err(|e| format!("tar failed: {e}"))?;
        if !tar.success() {
            return Err("Failed extracting Linux update archive".into());
        }
        let candidate = ex_dir.join("bin/ostatmenus");
        if candidate.exists() {
            let _ = std::fs::copy(&candidate, &dst_bin);
            let _ = std::process::Command::new("chmod").args(["+x"]).arg(&dst_bin).status();
        }
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let _ = relaunch;
        Ok(format!("Verified & updated {} to OpenStatMenus v{ver}", dst_bin.display()))
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        #[cfg(target_os = "macos")]
        {
            menubar::run_menubar_app();
            return;
        }
        #[cfg(target_os = "windows")]
        {
            win_ui::run_windows_app(false);
            return;
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            daemon::run_daemon(None);
            return;
        }
    }

    match args[0].as_str() {
        #[cfg(target_os = "macos")]
        "menubar" => menubar::run_menubar_app(),
        #[cfg(target_os = "windows")]
        "settings" => win_ui::run_windows_app(true),
        #[cfg(target_os = "windows")]
        "gui" => win_ui::run_windows_app(false),
        #[cfg(target_os = "windows")]
        "test-panels" => win_ui::test_all_panels(),
        "tui" | "btop" | "top" | "console" => {
            let mut interval_ms = 1000u64;
            let mut once = false;
            let mut fixed_size: Option<(usize, usize)> = None;
            let mut dump_ansi: Option<String> = None;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--interval" if i + 1 < args.len() => {
                        interval_ms = args[i + 1].parse().unwrap_or(1000);
                        i += 2;
                    }
                    "--once" => {
                        once = true;
                        i += 1;
                    }
                    "--size" if i + 1 < args.len() => {
                        if let Some((cw, ch)) = args[i + 1].split_once('x') {
                            if let (Ok(w), Ok(h)) = (cw.parse(), ch.parse()) {
                                fixed_size = Some((w, h));
                            }
                        }
                        i += 2;
                    }
                    "--dump-ansi" if i + 1 < args.len() => {
                        dump_ansi = Some(args[i + 1].clone());
                        i += 2;
                    }
                    _ => i += 1,
                }
            }
            tui::run_tui(interval_ms, once, fixed_size, dump_ansi.as_deref());
        }
        "daemon" => {
            let mut interval = None;
            let mut i = 1;
            while i < args.len() {
                if args[i] == "--interval" && i + 1 < args.len() {
                    interval = args[i + 1].parse().ok();
                    i += 2;
                } else {
                    i += 1;
                }
            }
            daemon::run_daemon(interval);
        }
        "snapshot" => {
            let json = args.iter().any(|a| a == "--json");
            cli::run_snapshot(json);
        }
        "ports" | "files" | "inspector" => {
            let json = args.iter().any(|a| a == "--json");
            cli::run_inspector(args[0].as_str(), json);
        }
        "triage" | "first5" | "playbook" => {
            let json = args.iter().any(|a| a == "--json");
            let mut collector = TelemetryCollector::new(8);
            let _ = collector.sample();
            thread::sleep(Duration::from_millis(180));
            let snap = collector.sample();
            let rep = ostat_core::triage::run_first_five_minutes(&snap);
            if json {
                println!("{}", serde_json::to_string_pretty(&rep).unwrap_or_else(|_| "{}".into()));
            } else {
                println!("OpenStatMenus — First 5 Minutes Triage ({} · {} ms)", rep.platform, rep.elapsed_ms);
                println!("Verdict: {} ({}/100) · Primary Bottleneck: {}", rep.overall_status, rep.health_score, rep.primary_bottleneck);
                println!("{}\n", rep.summary);
                for c in &rep.checks {
                    println!("  [{:>2}] [{:<7}] {:<18} {}", c.step, c.status, c.command, c.headline);
                }
            }
        }
        "sysbench" | "compute-bench" | "perf" => {
            let json = args.iter().any(|a| a == "--json");
            let res = ostat_core::sys_bench::run_sys_benchmark();
            if json {
                println!("{}", serde_json::to_string_pretty(&res).unwrap_or_else(|_| "{}".into()));
            } else {
                println!(
                    "OpenStatMenus — System Performance Benchmark ({} · {} · {} logical cores)",
                    res.os, res.arch, res.logical_cores
                );
                let delta_str = res.delta_pct.map(|d| format!(" ({:+.1}% vs prev)", d)).unwrap_or_default();
                let gpu_rate = if res.gpu_gflops >= 1000.0 {
                    format!("{:.2} TFLOP/s", res.gpu_gflops / 1000.0)
                } else {
                    format!("{:.1} GFLOP/s", res.gpu_gflops)
                };
                println!(
                    "Composite: {} (Grade {}){}  |  Single-Core: {}  |  Multi-Core: {} ({:.2}x)",
                    res.composite_score, res.grade, delta_str, res.single_core_score, res.multi_core_score, res.scaling_ratio
                );
                println!(
                    "Memory: {} ({:.1} GB/s · {:.1} ns)  |  GPU/Compute: {} ({} · {})",
                    res.memory_score, res.memory_bandwidth_gb_s, res.memory_latency_ns, res.gpu_score, gpu_rate, res.gpu_backend
                );
                for st in &res.subtests {
                    println!(
                        "  {:<12} {:<26} score {:>6}  ({:.1} {}, {} ms)",
                        st.category, st.name, st.score, st.metric_value, st.metric_unit, st.elapsed_ms
                    );
                }
            }
        }
        "bench" | "speedtest" | "disk-bench" => {
            let json = args.iter().any(|a| a == "--json");
            let mut cfg = ostat_core::disk_bench::DiskBenchConfig::default();
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--path" | "-p" if i + 1 < args.len() => { cfg.target_path = args[i + 1].clone(); i += 2; }
                    "--mode" | "-m" if i + 1 < args.len() => { cfg.mode = args[i + 1].clone(); i += 2; }
                    "--size" | "--size-mb" if i + 1 < args.len() => { cfg.size_mb = args[i + 1].parse().unwrap_or(256); i += 2; }
                    "--block" | "--block-kb" if i + 1 < args.len() => { cfg.block_kb = args[i + 1].parse().unwrap_or(1024); i += 2; }
                    "--cached" => { cfg.direct_io = false; i += 1; }
                    _ => { i += 1; }
                }
            }
            let res = ostat_core::disk_bench::run_disk_bench(cfg);
            if json {
                println!("{}", serde_json::to_string_pretty(&res).unwrap_or_else(|_| "{}".into()));
            } else {
                println!("OpenStatMenus — Disk Speed Test ({} · {} KB · {} MB)", res.mode.to_uppercase(), res.block_kb, res.size_mb);
                println!("Volume: {} ({}) · Cache Bypass: {}", res.target_path, res.resolved_dir, if res.cache_bypass_active { "F_NOCACHE" } else if res.direct_io { "fsync" } else { "OS Cache" });
                println!("Write: {:.1} MB/s ({:.0} IOPS) · Read: {:.1} MB/s ({:.0} IOPS) · p95: {:.2} ms · Grade: {}",
                    res.write_mb_s, res.write_iops, res.read_mb_s, res.read_iops, res.p95_latency_ms, res.grade);
                for f in &res.formats {
                    println!("  {:<24} W:{}  R:{}  ({:.0} MB/s)", f.label, if f.write_ok { "PASS" } else { "SLOW" }, if f.read_ok { "PASS" } else { "SLOW" }, f.req_mb_s);
                }
            }
        }
        "iperf3" => {
            let json = args.iter().any(|a| a == "--json");
            let server_mode = args.iter().any(|a| a == "-s" || a == "--server");
            let mut cfg = ostat_core::iperf3::Iperf3Config::default();
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "-p" | "--port" if i + 1 < args.len() => { cfg.port = args[i + 1].parse().unwrap_or(5201); i += 2; }
                    "-t" | "--time" if i + 1 < args.len() => { cfg.duration_secs = args[i + 1].parse().unwrap_or(5); i += 2; }
                    "-P" | "--parallel" if i + 1 < args.len() => { cfg.parallel = args[i + 1].parse().unwrap_or(1); i += 2; }
                    "-R" | "--reverse" => { cfg.reverse = true; i += 1; }
                    "-c" | "--client" if i + 1 < args.len() => { cfg.host = args[i + 1].clone(); i += 2; }
                    s if !s.starts_with('-') => { cfg.host = s.to_string(); i += 1; }
                    _ => { i += 1; }
                }
            }
            if server_mode {
                let st = ostat_core::iperf3::start_iperf3_server(cfg.port);
                if json {
                    println!("{}", serde_json::to_string_pretty(&st).unwrap_or_else(|_| "{}".into()));
                } else {
                    println!("OpenStatMenus iPerf3 Peer Server listening on {} (Ctrl-C to stop)...", st.bind_addr);
                }
                if st.running {
                    loop { thread::sleep(Duration::from_secs(1)); }
                }
            } else {
                let res = ostat_core::iperf3::run_iperf3_client(cfg);
                if json {
                    println!("{}", serde_json::to_string_pretty(&res).unwrap_or_else(|_| "{}".into()));
                } else {
                    println!("{}", res.summary);
                    if let Some(err) = &res.error { println!("Error: {err}"); }
                }
            }
        }
        "peers" | "mesh" => {
            let sub = args.get(2).map(|s| s.as_str()).unwrap_or("list");
            let json = args.iter().any(|a| a == "--json");
            let dir = config::AppConfig::config_dir();
            match sub {
                "list" | "ls" | "discover" => {
                    let ts = ostat_core::peer_mesh::PeerTrustStore::load(&dir);
                    let discovered = ostat_core::peer_mesh::discover_bonjour_peers_quick(900);
                    if json {
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&serde_json::json!({
                                "paired_peers": ts.peers,
                                "discovered_bonjour": discovered,
                                "service_type": ostat_core::peer_mesh::BONJOUR_SERVICE_TYPE
                            }))
                            .unwrap_or_else(|_| "{}".into())
                        );
                    } else {
                        println!("Paired OpenStatMenus Peers ({}):", ts.peers.len());
                        for p in &ts.peers {
                            println!(
                                "  • {:<20} id={}  {}:{}  [{} / {}]",
                                p.name, p.id, p.last_host, p.last_port, p.os, p.arch
                            );
                        }
                        println!("\nDiscovered via Bonjour ({}) ({}):", ostat_core::peer_mesh::BONJOUR_SERVICE_TYPE, discovered.len());
                        for d in &discovered {
                            println!(
                                "  • {:<20} {}:{}  os={}  id={}",
                                d.name,
                                d.host,
                                d.port,
                                d.os.as_deref().unwrap_or("-"),
                                d.id.as_deref().unwrap_or("-")
                            );
                        }
                    }
                }
                "pair" => {
                    let target = args.get(3).map(|s| s.as_str()).unwrap_or("");
                    let pin = args
                        .windows(2)
                        .find(|w| w[0] == "--pin")
                        .map(|w| w[1].as_str())
                        .unwrap_or("");
                    if target.is_empty() || pin.is_empty() {
                        eprintln!("Usage: ostatmenus peers pair <host[:port]> --pin <6-digit-pin>");
                        std::process::exit(2);
                    }
                    let (host, port) = if let Some((h, p)) = target.rsplit_once(':') {
                        (h, p.parse::<u16>().unwrap_or(ostat_core::peer_mesh::DEFAULT_PEER_PORT))
                    } else {
                        (target, ostat_core::peer_mesh::DEFAULT_PEER_PORT)
                    };
                    match ostat_core::peer_mesh::pair_with_host(&dir, host, port, pin) {
                        Ok(paired) => {
                            if json {
                                println!("{}", serde_json::to_string_pretty(&paired).unwrap_or_else(|_| "{}".into()));
                            } else {
                                println!(
                                    "Paired with {} (id={}, {}:{}, fp={})",
                                    paired.name, paired.id, paired.last_host, paired.last_port, paired.fingerprint
                                );
                            }
                        }
                        Err(e) => {
                            eprintln!("Pairing failed: {e}");
                            std::process::exit(1);
                        }
                    }
                }
                "watch" | "snapshot" => {
                    let query = args.get(3).map(|s| s.as_str()).unwrap_or("");
                    let once = sub == "snapshot" || args.iter().any(|a| a == "--once");
                    let ts = ostat_core::peer_mesh::PeerTrustStore::load(&dir);
                    let Some(peer) = ts.find_by_id_or_name(query).cloned() else {
                        eprintln!("Paired peer '{query}' not found. Run `ostatmenus peers list` first.");
                        std::process::exit(1);
                    };
                    let cfg = config::AppConfig::load();
                    if once {
                        match ostat_core::peer_mesh::fetch_peer_snapshot_once(&dir, &peer.id, None, None) {
                            Ok(remote) => {
                                if json {
                                    println!("{}", serde_json::to_string_pretty(&remote).unwrap_or_else(|_| "{}".into()));
                                } else if let Some(snap) = &remote.snapshot {
                                    println!("=== Remote Peer: {} ({} ms) ===", peer.name, remote.latency_ms);
                                    cli::print_snapshot(snap, &cfg);
                                }
                            }
                            Err(e) => {
                                eprintln!("Failed to fetch peer snapshot: {e}");
                                std::process::exit(1);
                            }
                        }
                    } else {
                        let sess = ostat_core::peer_mesh::RemotePeerSession::connect(
                            dir,
                            peer.id.clone(),
                            None,
                            None,
                            1000,
                        );
                        let mut last_ts = 0u64;
                        loop {
                            let st = sess.latest_state();
                            if st.last_update_unix != last_ts {
                                last_ts = st.last_update_unix;
                                if json {
                                    println!("{}", serde_json::to_string(&st).unwrap_or_else(|_| "{}".into()));
                                } else if let Some(snap) = &st.snapshot {
                                    print!("\x1B[2J\x1B[1;1H");
                                    println!("=== Remote Peer: {} ({} ms · E2EE Read-Only) ===", peer.name, st.latency_ms);
                                    cli::print_snapshot(snap, &cfg);
                                }
                            }
                            std::thread::sleep(std::time::Duration::from_millis(250));
                        }
                    }
                }
                "revoke" => {
                    let query = args.get(3).map(|s| s.as_str()).unwrap_or("");
                    let mut ts = ostat_core::peer_mesh::PeerTrustStore::load(&dir);
                    if let Some(id) = ts.find_by_id_or_name(query).map(|p| p.id.clone()) {
                        ts.revoke(&id);
                        let _ = ts.save(&dir);
                        println!("Revoked peer {id}.");
                    } else {
                        eprintln!("Peer '{query}' not found.");
                        std::process::exit(1);
                    }
                }
                _ => {
                    eprintln!("Usage: ostatmenus peers [list|pair <host[:port]> --pin <PIN>|watch <peer>|revoke <peer>]");
                    std::process::exit(2);
                }
            }
        }
        "devices" | "bus" | "tree" => {
            let json = args.iter().any(|a| a == "--json");
            let show_history = args.iter().any(|a| a == "--history");
            let bus_filter = args
                .windows(2)
                .find(|w| w[0] == "--bus")
                .and_then(|w| ostat_core::devices::DeviceBus::parse(&w[1]));
            let snap = ostat_core::devices::sample_devices();
            if json {
                println!("{}", serde_json::to_string_pretty(&snap).unwrap_or_else(|_| "{}".into()));
            } else {
                println!(
                    "OpenStatMenus Connection Tree — Grade {} ({}/100) · {} devices ({} optimal, {} warn, {} crit) [{} ms]",
                    snap.overall_grade,
                    snap.overall_score,
                    snap.total_devices,
                    snap.optimal_count,
                    snap.warn_count,
                    snap.critical_count,
                    snap.scan_ms
                );
                println!("Verdict: {}", snap.bottleneck_summary);
                println!("────────────────────────────────────────────────────────────────────────");
                for d in &snap.devices {
                    if let Some(fb) = bus_filter {
                        if d.bus != fb {
                            continue;
                        }
                    }
                    let indent = "  ".repeat(d.depth as usize);
                    let branch = if d.depth > 0 { "└─ " } else { "" };
                    let spd = d.link_speed_label.as_deref().unwrap_or("-");
                    println!(
                        "{indent}{branch}[{:4}] {:<36} {:<16} {} ({})",
                        d.bus.short(),
                        d.name.chars().take(36).collect::<String>(),
                        spd.chars().take(16).collect::<String>(),
                        d.grade,
                        d.score
                    );
                }
                if !snap.findings.is_empty() {
                    println!("\nOptimization Recommendations:");
                    for f in snap.findings.iter().take(8) {
                        println!(
                            "  [-{:>2}] {}: {} — {}",
                            f.penalty, f.device_name, f.title, f.recommendation
                        );
                    }
                }
                if show_history && !snap.history_events.is_empty() {
                    println!("\nRecent Device History:");
                    for ev in snap.history_events.iter().take(15) {
                        println!(
                            "  {}  {:<14} {:<26} {}",
                            ev.timestamp.format("%Y-%m-%d %H:%M"),
                            ev.kind.label(),
                            ev.device_name.chars().take(26).collect::<String>(),
                            ev.detail
                        );
                    }
                }
            }
        }
        "proc" | "process" => {
            let json = args.iter().any(|a| a == "--json");
            let pid: i32 = args
                .iter()
                .skip(1)
                .find(|a| !a.starts_with('-'))
                .and_then(|s| s.parse().ok())
                .unwrap_or(std::process::id() as i32);
            match ostat_core::process_detail::inspect_process(pid) {
                Some(det) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&det).unwrap_or_else(|_| "{}".into()));
                    } else {
                        print!("{}", det.format_dossier());
                    }
                }
                None => {
                    eprintln!("Process PID {pid} not found or inaccessible.");
                    std::process::exit(1);
                }
            }
        }
        "spacemap" | "treemap" => {
            let json = args.iter().any(|a| a == "--json");
            let root = args.iter().skip(1).find(|a| !a.starts_with('-')).map(|s| s.as_str());
            cli::run_spacemap(root, json);
        }
        "net" | "net-analyzer" => {
            let action = args.get(1).map(|s| s.as_str()).unwrap_or("info");
            let a1 = args.get(2).map(|s| s.as_str()).unwrap_or("");
            let a2 = args.get(3).map(|s| s.as_str()).unwrap_or("");
            let a3 = args.get(4).map(|s| s.as_str()).unwrap_or("");
            if action == "report" {
                let info = ostat_core::net_analyzer::collect_network_info();
                println!("{}", ostat_core::net_analyzer::format_network_info_report(&info));
            } else {
                println!("{}", ostat_core::net_analyzer::dispatch_net_analyzer_json(action, a1, a2, a3));
            }
        }
        "mcp" => {
            let mut opts = mcp::McpOptions::default();
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--read-only" | "--readonly" => {
                        opts.read_only = true;
                        i += 1;
                    }
                    "--redact" | "--privacy" => {
                        opts.redact = true;
                        i += 1;
                    }
                    "--http" => {
                        if i + 1 < args.len() && !args[i + 1].starts_with('-') {
                            opts.http_bind = Some(args[i + 1].clone());
                            i += 2;
                        } else {
                            opts.http_bind = Some("127.0.0.1:7878".to_string());
                            i += 1;
                        }
                    }
                    "--token" if i + 1 < args.len() => {
                        opts.auth_token = Some(args[i + 1].clone());
                        i += 2;
                    }
                    _ => i += 1,
                }
            }
            mcp::run_mcp_server(opts);
        }
        "mcp-config" => {
            let redact = args.iter().any(|a| a == "--redact" || a == "--privacy");
            let read_only = args.iter().any(|a| a == "--read-only" || a == "--readonly");
            mcp::print_mcp_config(redact, read_only);
        }
        "skills" | "skill" => {
            let sub = args.get(1).map(|s| s.as_str()).unwrap_or("print");
            match sub {
                "print" | "show" | "cat" => {
                    print!("{}", mcp::EMBEDDED_SKILL_MD);
                }
                "install" => {
                    let mut target = "agents".to_string();
                    let mut i = 2;
                    while i < args.len() {
                        if (args[i] == "--target" || args[i] == "-t") && i + 1 < args.len() {
                            target = args[i + 1].clone();
                            i += 2;
                        } else if !args[i].starts_with('-') {
                            target = args[i].clone();
                            i += 1;
                        } else {
                            i += 1;
                        }
                    }
                    match mcp::install_agent_skill(&target) {
                        Ok(paths) => {
                            for p in paths {
                                println!("Installed OpenStatMenus Agent Skill → {}", p.display());
                            }
                        }
                        Err(e) => {
                            eprintln!("Skill installation failed: {e}");
                            std::process::exit(1);
                        }
                    }
                }
                other => {
                    eprintln!("Unknown skills subcommand '{other}'. Use `ostatmenus skills install [--target agents|antigravity|claude|cursor|codex|all]` or `ostatmenus skills print`.");
                    std::process::exit(1);
                }
            }
        }
        "config" => {
            let sub = args.get(1).map(|s| s.as_str()).unwrap_or("path");
            match sub {
                "path" => println!("{}", config::AppConfig::config_path().display()),
                "export" => {
                    let cfg = config::AppConfig::load();
                    let dest = args
                        .get(2)
                        .map(std::path::PathBuf::from)
                        .unwrap_or_else(config::AppConfig::default_export_path);
                    match cfg.export_to_path(&dest) {
                        Ok(p) => println!("Exported OpenStatMenus config → {}", p.display()),
                        Err(e) => {
                            eprintln!("{e}");
                            std::process::exit(1);
                        }
                    }
                }
                "import" => {
                    let Some(src) = args.get(2) else {
                        eprintln!("Usage: ostatmenus config import <file.json>");
                        std::process::exit(1);
                    };
                    match config::AppConfig::import_from_path(std::path::Path::new(src)) {
                        Ok(_) => println!("Imported OpenStatMenus config from {src}"),
                        Err(e) => {
                            eprintln!("{e}");
                            std::process::exit(1);
                        }
                    }
                }
                "reset" => {
                    let cfg = config::AppConfig::default();
                    cfg.save();
                    println!("Reset OpenStatMenus config to defaults ({})", config::AppConfig::config_path().display());
                }
                other => {
                    eprintln!("Unknown config subcommand '{other}'. Use: export [file], import <file>, reset, or path.");
                    std::process::exit(1);
                }
            }
        }
        "lang" | "language" | "i18n" => {
            let arg = args.get(1).map(|s| s.as_str()).unwrap_or("show");
            let json = args.iter().any(|a| a == "--json");
            match arg {
                "show" | "current" => {
                    let cfg = config::AppConfig::load();
                    if json {
                        println!("{}", ostat_core::i18n::catalog_json(&cfg.language));
                    } else {
                        println!(
                            "Language: {} (active: {} · {})",
                            cfg.language,
                            ostat_core::i18n::active_language().code(),
                            ostat_core::i18n::active_language().native_name()
                        );
                    }
                }
                "list" => {
                    let cat = ostat_core::i18n::catalog_for("auto");
                    if json {
                        println!("{}", serde_json::to_string_pretty(&cat.languages).unwrap_or_else(|_| "[]".into()));
                    } else {
                        for l in &cat.languages {
                            println!("  {:<8} {}", l.code, l.name);
                        }
                    }
                }
                code => {
                    let mut cfg = config::AppConfig::load();
                    let resolved = ostat_core::i18n::set_active_language(code);
                    cfg.language = if code.eq_ignore_ascii_case("auto") {
                        "auto".into()
                    } else {
                        resolved.code().into()
                    };
                    cfg.save();
                    if json {
                        println!("{}", ostat_core::i18n::catalog_json(&cfg.language));
                    } else {
                        println!("Set OpenStatMenus language → {} ({})", cfg.language, resolved.native_name());
                    }
                }
            }
        }
        "update-check" | "check-update" => {
            let json = args.iter().any(|a| a == "--json");
            let res = check_latest_github_release();
            if json {
                println!("{}", serde_json::to_string_pretty(&res).unwrap_or_else(|_| "{}".into()));
            } else if let Some(err) = &res.error {
                eprintln!("Update check failed: {err} (current: v{})", res.current_version);
                std::process::exit(1);
            } else if res.update_available {
                println!("Update available: v{} → v{}\nDownload: {}", res.current_version, res.latest_version, res.release_url);
            } else {
                println!("OpenStatMenus v{} is up to date ({})", res.current_version, res.release_url);
            }
        }
        "self-update" | "update" => {
            let check_only = args.iter().any(|a| a == "--check");
            let no_relaunch = args.iter().any(|a| a == "--no-relaunch");
            if check_only {
                let res = check_latest_github_release();
                println!("{}", serde_json::to_string_pretty(&res).unwrap_or_else(|_| "{}".into()));
                return;
            }
            match perform_self_update(!no_relaunch) {
                Ok(msg) => println!("{msg}"),
                Err(err) => {
                    eprintln!("Self-update failed: {err}");
                    std::process::exit(1);
                }
            }
        }
        "watch" => {
            let mut interval = 2u64;
            let mut count = None;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--interval" if i + 1 < args.len() => {
                        interval = args[i + 1].parse().unwrap_or(2);
                        i += 2;
                    }
                    "--count" if i + 1 < args.len() => {
                        count = args[i + 1].parse().ok();
                        i += 2;
                    }
                    _ => i += 1,
                }
            }
            cli::run_watch(interval, count);
        }
        "history" => {
            let mut limit = 20i64;
            let mut i = 1;
            while i < args.len() {
                if args[i] == "--limit" && i + 1 < args.len() {
                    limit = args[i + 1].parse().unwrap_or(20);
                    i += 2;
                } else {
                    i += 1;
                }
            }
            cli::run_history(limit);
        }
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        "export-previews" => {
            let dir = args.get(1).map(|s| s.as_str()).unwrap_or("/tmp/ostat_previews");
            run_export_previews(dir);
        }
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        "export-showcase" => {
            let dir = args.get(1).map(|s| s.as_str()).unwrap_or("/tmp/ostat_showcase");
            run_export_showcase(dir);
        }
        #[cfg(target_os = "macos")]
        "generate-icon" => {
            let dir = args.get(1).map(|s| s.as_str()).unwrap_or("/tmp/OStatMenus.iconset");
            run_generate_icon(dir);
        }
        "-h" | "--help" | "help" => print_help(),
        other => {
            eprintln!("Unknown command: {other}\n");
            print_help();
            std::process::exit(1);
        }
    }
}
