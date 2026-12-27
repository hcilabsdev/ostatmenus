#[cfg(target_os = "macos")]
mod cg;
#[cfg(target_os = "windows")]
#[path = "win_canvas.rs"]
mod cg;
mod cli;
mod config;
mod daemon;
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

#[cfg(target_os = "macos")]
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use ostat_core::TelemetryCollector;
#[cfg(target_os = "macos")]
use ostat_history::HistoryStore;

#[cfg(target_os = "macos")]
use crate::cg::{CGRect, Canvas};
#[cfg(target_os = "macos")]
use crate::config::AppConfig;
#[cfg(target_os = "macos")]
use crate::panels::{
    render_detail_flyout, render_panel, DetailChartKind, PanelKind, PanelUiState,
};
#[cfg(target_os = "macos")]
use crate::settings_ui::{render_settings_window, SettingsUiState};
#[cfg(target_os = "macos")]
use crate::theme::{Rgba, ThemeId};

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
           ostatmenus watch [--interval N] [--count N]\n\
                                                   Stream live telemetry in terminal\n\
           ostatmenus history [--limit N]          Inspect recorded SQLite history\n\
           ostatmenus export-previews <dir>        Render 2x Retina PNG previews (macOS)\n\
           ostatmenus --help                       Show this help"
    );
}

#[cfg(target_os = "macos")]
fn run_export_showcase(dir: &str) {
    let out_dir = PathBuf::from(dir);
    let _ = std::fs::create_dir_all(&out_dir);
    let cfg = AppConfig::load();
    let db = HistoryStore::open(&AppConfig::history_db_path()).ok();
    let mut collector = TelemetryCollector::with_options(
        120,
        cfg.custom_weather_city.clone(),
        cfg.ping_host.clone(),
    );
    for _ in 0..8 {
        let _ = collector.sample();
        thread::sleep(Duration::from_millis(90));
    }
    let snap = collector.sample();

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
    db_ui.disk_bench_result = Some(ostat_core::disk_bench::run_disk_bench(
        ostat_core::disk_bench::DiskBenchConfig {
            target_path: String::new(),
            mode: "sequential".into(),
            size_mb: 128,
            block_kb: 1024,
            direct_io: true,
        },
    ));
    if let Some(p) = render_panel(PanelKind::Disks, &snap, &collector.history, db.as_ref(), &cfg, &db_ui) {
        let _ = p.image.save_png(&out_dir.join("panel_disks_bench_live.png"));
    }

    // 3. Live Internet Speed Test (real CacheFly Anycast 4s dual-gauge test)
    let mut sp_ui = PanelUiState::default();
    sp_ui.network_tab = 1;
    sp_ui.speed_test_mode = 0;
    sp_ui.net_info = Some(ostat_core::net_analyzer::collect_network_info());
    sp_ui.speed_test = Some(ostat_core::net_analyzer::run_speed_test_with_duration(4));
    if let Some(p) = render_panel(PanelKind::Network, &snap, &collector.history, db.as_ref(), &cfg, &sp_ui) {
        let _ = p.image.save_png(&out_dir.join("panel_network_speed_live.png"));
    }

    // 4. Live Network Info + Vector World Coastlines GeoIP Map + Expanded GeoMap Flyout (public demo IP for README privacy)
    let mut ni_ui = PanelUiState::default();
    ni_ui.network_tab = 1;
    let mut info = ostat_core::net_analyzer::collect_network_info();
    info.connection.external_ipv4 = Some("8.8.8.8".into());
    info.connection.external_ipv6 = None;
    ni_ui.public_ip_geo = Some(ostat_core::net_analyzer::lookup_ip_geo("8.8.8.8"));
    ni_ui.net_info = Some(info);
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

    // 5. Live LAN Discovery (Custom CIDR bar + real hosts & service badges)
    let mut lan_ui = PanelUiState::default();
    lan_ui.network_tab = 2;
    lan_ui.lan_mode = 0;
    lan_ui.lan_scan = Some(ostat_core::net_analyzer::scan_lan_devices(None));
    if let Some(p) = render_panel(PanelKind::Network, &snap, &collector.history, db.as_ref(), &cfg, &lan_ui) {
        let _ = p.image.save_png(&out_dir.join("panel_network_lan_live.png"));
    }

    // 6. Live First 5 Minutes Triage + Treemap + File Locks Sankey + Traffic Hosts Sankey + Ports Sankey
    let mut tr_ui = PanelUiState::default();
    tr_ui.cpu_tab = 2;
    tr_ui.triage_report = Some(ostat_core::triage::run_first_five_minutes(&snap));
    tr_ui.selected_triage_step = Some(1);
    if let Some(p) = render_panel(PanelKind::Cpu, &snap, &collector.history, db.as_ref(), &cfg, &tr_ui) {
        let _ = p.image.save_png(&out_dir.join("panel_cpu_triage_live.png"));
    }

    let mut sm_ui = PanelUiState::default();
    sm_ui.disk_tab = 1;
    sm_ui.space_map = Some(ostat_core::storage_map::scan_space_map(None));
    if let Some(p) = render_panel(PanelKind::Disks, &snap, &collector.history, db.as_ref(), &cfg, &sm_ui) {
        let _ = p.image.save_png(&out_dir.join("panel_disks_spacemap_live.png"));
    }

    let ins = ostat_core::inspector::sample_ports_and_files();
    let mut lk_ui = PanelUiState::default();
    lk_ui.disk_tab = 2;
    lk_ui.inspector = Some(ins.clone());
    if let Some(p) = render_panel(PanelKind::Disks, &snap, &collector.history, db.as_ref(), &cfg, &lk_ui) {
        let _ = p.image.save_png(&out_dir.join("panel_disks_locks_live.png"));
    }

    let mut net_ui = PanelUiState::default();
    net_ui.network_tab = 0;
    net_ui.traffic_sankey_mode = 0;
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
    pt_ui.inspector = Some(ins);
    if let Some(p) = render_panel(PanelKind::Network, &snap, &collector.history, db.as_ref(), &cfg, &pt_ui) {
        let _ = p.image.save_png(&out_dir.join("panel_network_ports_live.png"));
    }

    println!("SHOWCASE_PANELS_READY: {}", out_dir.display());
}

#[cfg(target_os = "macos")]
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
        #[cfg(target_os = "macos")]
        "export-previews" => {
            let dir = args.get(1).map(|s| s.as_str()).unwrap_or("/tmp/ostat_previews");
            run_export_previews(dir);
        }
        #[cfg(target_os = "macos")]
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
