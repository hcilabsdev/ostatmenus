use std::io::{self, BufRead, Write};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use ostat_core::alerts::AlertEngine;
use ostat_core::{TelemetryCollector, TelemetryHistory, TelemetrySnapshot};
use ostat_history::{HistoryRange, HistoryStore};
use serde::{Deserialize, Serialize};

use crate::config::AppConfig;
use crate::theme::ThemeId;
use crate::tokens::{default_tokens_for, MenubarToken};

#[derive(Serialize)]
struct HistoryWire<'a> {
    cpu: Vec<(f64, f64)>,
    gpu: Vec<f64>,
    memory_pressure: Vec<f64>,
    disk_io: Vec<(f64, f64)>,
    network: Vec<(f64, f64)>,
    cpu_temp_c: Vec<f64>,
    battery_pct: Vec<f64>,
    _marker: &'a str,
}

impl<'a> HistoryWire<'a> {
    fn from_history(h: &TelemetryHistory) -> Self {
        Self {
            cpu: h.cpu.iter().copied().collect(),
            gpu: h.gpu.iter().copied().collect(),
            memory_pressure: h.memory_pressure.iter().copied().collect(),
            disk_io: h.disk_io.iter().copied().collect(),
            network: h.network.iter().copied().collect(),
            cpu_temp_c: h.cpu_temp_c.iter().copied().collect(),
            battery_pct: h.battery_pct.iter().copied().collect(),
            _marker: "live",
        }
    }
}

#[derive(Serialize)]
struct SnapshotPacket<'a> {
    #[serde(rename = "type")]
    msg_type: &'static str,
    snapshot: &'a TelemetrySnapshot,
    history: HistoryWire<'a>,
    config: &'a AppConfig,
}

#[derive(Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum DaemonCmd {
    History {
        metric: String,
        range: String,
        #[serde(default = "default_buckets")]
        buckets: usize,
    },
    ToggleTempUnit,
    SetTheme {
        theme: ThemeId,
    },
    CycleTheme,
    ToggleModule {
        module: String,
    },
    AddToken {
        module: String,
        token: MenubarToken,
    },
    RemoveToken {
        module: String,
        index: usize,
    },
    MoveToken {
        module: String,
        from: usize,
        to: usize,
    },
    ResetTokens {
        module: String,
    },
    ToggleCombinedSection {
        section: String,
    },
    SetInterval {
        secs: u64,
    },
    SetProcessCount {
        count: usize,
    },
    ToggleCenteredWaveforms,
    SetLanguage {
        lang: String,
    },
    GetI18n {
        #[serde(default)]
        lang: Option<String>,
    },
    ReloadConfig,
    InspectPortsFiles,
    InspectElevated,
    TrafficHostFlows,
    RunTriage,
    RunDiskBench {
        #[serde(default)]
        target_path: String,
        #[serde(default)]
        mode: String,
        #[serde(default)]
        size_mb: Option<u32>,
        #[serde(default)]
        block_kb: Option<u32>,
        #[serde(default)]
        direct_io: Option<bool>,
    },
    DiskBenchProgress,
    CancelDiskBench,
    RunSysBench,
    SysBenchProgress,
    CancelSysBench,
    StorageBreakdown,
    ScanSpaceMap {
        #[serde(default)]
        root_path: Option<String>,
    },
    NetAnalyzer {
        action: String,
        #[serde(default)]
        arg1: String,
        #[serde(default)]
        arg2: String,
        #[serde(default)]
        arg3: String,
    },
}

fn default_buckets() -> usize {
    96
}

fn parse_range(s: &str) -> HistoryRange {
    match s {
        "1h" | "OneHour" => HistoryRange::OneHour,
        "24h" | "TwentyFourHours" => HistoryRange::TwentyFourHours,
        "7d" | "SevenDays" => HistoryRange::SevenDays,
        "30d" | "ThirtyDays" => HistoryRange::ThirtyDays,
        _ => HistoryRange::Live,
    }
}

fn emit_json<T: Serialize>(out: &mut io::StdoutLock<'_>, payload: &T) -> bool {
    if let Ok(line) = serde_json::to_string(payload) {
        if writeln!(out, "{line}").is_err() {
            return false;
        }
        let _ = out.flush();
    }
    true
}

/// Runs the cross-platform NDJSON telemetry & control daemon used by the GNOME Shell extension
/// (and any Linux/headless frontend). Reads live JSON commands from stdin and streams
/// `TelemetrySnapshot + TelemetryHistory + AppConfig` frames to stdout.
pub fn run_daemon(override_interval: Option<u64>) {
    let mut cfg = AppConfig::load();
    if let Some(iv) = override_interval {
        cfg.update_interval_secs = iv.max(1);
    }

    let mut collector = TelemetryCollector::with_options(
        60,
        cfg.custom_weather_city.clone(),
        cfg.ping_host.clone(),
    );
    let mut history = if cfg.record_history {
        HistoryStore::open(&AppConfig::history_db_path()).ok()
    } else {
        None
    };
    // Seed live rolling history from SQLite so GNOME top-bar & Studio graphs render immediately
    if let Some(ref db) = history {
        let now_ts = chrono::Utc::now().timestamp();
        for (u, s) in db.query_cpu_series(HistoryRange::OneHour, now_ts, 48) {
            collector.history.cpu.push_back((u, s));
        }
        for p in db.query_memory_pressure_series(HistoryRange::OneHour, now_ts, 48) {
            collector.history.memory_pressure.push_back(p);
        }
        for (r, w) in db.query_disk_series(HistoryRange::OneHour, now_ts, 48) {
            collector.history.disk_io.push_back((r, w));
        }
        for (rx, tx) in db.query_network_series(HistoryRange::OneHour, now_ts, 48) {
            collector.history.network.push_back((rx, tx));
        }
    }
    let mut alerts = AlertEngine::new();

    // Non-blocking stdin command reader thread
    let (tx, rx) = mpsc::channel::<DaemonCmd>();
    thread::spawn(move || {
        let stdin = io::stdin();
        for line in stdin.lock().lines().flatten() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(cmd) = serde_json::from_str::<DaemonCmd>(trimmed) {
                if tx.send(cmd).is_err() {
                    break;
                }
            }
        }
    });

    // Prime delta-based counters briefly before first frame
    thread::sleep(Duration::from_millis(250));
    let mut tick_count: u64 = 0;
    let mut last_snap: Option<TelemetrySnapshot> = None;
    let mut last_emit = Instant::now() - Duration::from_secs(60);
    let mut last_cfg_mtime = std::fs::metadata(AppConfig::config_path())
        .and_then(|m| m.modified())
        .ok();

    let stdout_mu = std::sync::Arc::new(std::sync::Mutex::new(()));
    let stdout = io::stdout();
    loop {
        let interval = Duration::from_secs(cfg.update_interval_secs.max(1));
        let now = Instant::now();
        let mut force_emit = false;

        // Auto-reload ~/.config/ostatmenus/config.json whenever GNOME prefs.js saves changes
        if let Ok(mtime) = std::fs::metadata(AppConfig::config_path()).and_then(|m| m.modified()) {
            if last_cfg_mtime != Some(mtime) {
                last_cfg_mtime = Some(mtime);
                cfg = AppConfig::load();
                collector.set_ping_host(cfg.ping_host.clone());
                collector.set_weather_location(cfg.custom_weather_city.clone());
                force_emit = true;
            }
        }

        // Drain any pending commands from the GNOME Shell frontend
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                DaemonCmd::History {
                    metric,
                    range,
                    buckets,
                } => {
                    let hr = parse_range(&range);
                    let now_ts = chrono::Utc::now().timestamp();
                    let b = buckets.clamp(16, 240) as i64;
                    let val: serde_json::Value = if let Some(ref db) = history {
                        match metric.as_str() {
                            "cpu" => serde_json::json!(db.query_cpu_series(hr, now_ts, b)),
                            "memory" => serde_json::json!(db.query_memory_pressure_series(hr, now_ts, b)),
                            "disk" => serde_json::json!(db.query_disk_series(hr, now_ts, b)),
                            "network" => serde_json::json!(db.query_network_series(hr, now_ts, b)),
                            "temp" => serde_json::json!(db.query_temp_series(hr, now_ts, b)),
                            "battery" => serde_json::json!(db.query_battery_series(hr, now_ts, b)),
                            _ => serde_json::json!([]),
                        }
                    } else {
                        serde_json::json!([])
                    };
                    let resp = serde_json::json!({
                        "type": "history",
                        "metric": metric,
                        "range": range,
                        "series": val,
                    });
                    let _g = stdout_mu.lock();
                    let mut lock = stdout.lock();
                    if !emit_json(&mut lock, &resp) {
                        return;
                    }
                }
                DaemonCmd::ToggleTempUnit => {
                    cfg.fahrenheit = !cfg.fahrenheit;
                    cfg.save();
                    force_emit = true;
                }
                DaemonCmd::SetTheme { theme } => {
                    cfg.theme = theme;
                    cfg.save();
                    force_emit = true;
                }
                DaemonCmd::CycleTheme => {
                    let idx = ThemeId::ALL
                        .iter()
                        .position(|&t| t == cfg.theme)
                        .unwrap_or(0);
                    cfg.theme = ThemeId::ALL[(idx + 1) % ThemeId::ALL.len()];
                    cfg.save();
                    force_emit = true;
                }
                DaemonCmd::ToggleModule { module } => {
                    match module.as_str() {
                        "cpu" => cfg.show_cpu = !cfg.show_cpu,
                        "memory" => cfg.show_memory = !cfg.show_memory,
                        "disks" => cfg.show_disks = !cfg.show_disks,
                        "network" => cfg.show_network = !cfg.show_network,
                        "sensors" => cfg.show_sensors = !cfg.show_sensors,
                        "battery" => cfg.show_battery = !cfg.show_battery,
                        "clock" => cfg.show_clock = !cfg.show_clock,
                        "weather" => cfg.show_weather = !cfg.show_weather,
                        "astronomy" => cfg.show_astronomy = !cfg.show_astronomy,
                        "combined" => cfg.combined_mode = !cfg.combined_mode,
                        _ => {}
                    }
                    cfg.save();
                    force_emit = true;
                }
                DaemonCmd::AddToken { module, token } => {
                    let list = cfg.tokens_for_mut(&module);
                    if list.len() < 12 {
                        list.push(token);
                    }
                    cfg.save();
                    force_emit = true;
                }
                DaemonCmd::RemoveToken { module, index } => {
                    let list = cfg.tokens_for_mut(&module);
                    if index < list.len() && list.len() > 1 {
                        list.remove(index);
                    }
                    cfg.save();
                    force_emit = true;
                }
                DaemonCmd::MoveToken { module, from, to } => {
                    let list = cfg.tokens_for_mut(&module);
                    if from < list.len() && to < list.len() && from != to {
                        let item = list.remove(from);
                        list.insert(to, item);
                    }
                    cfg.save();
                    force_emit = true;
                }
                DaemonCmd::ResetTokens { module } => {
                    *cfg.tokens_for_mut(&module) = default_tokens_for(&module);
                    cfg.save();
                    force_emit = true;
                }
                DaemonCmd::ToggleCombinedSection { section } => {
                    if let Some(pos) = cfg.combined_sections.iter().position(|s| s == &section) {
                        if cfg.combined_sections.len() > 1 {
                            cfg.combined_sections.remove(pos);
                        }
                    } else {
                        cfg.combined_sections.push(section);
                    }
                    cfg.save();
                    force_emit = true;
                }
                DaemonCmd::SetInterval { secs } => {
                    cfg.update_interval_secs = secs.clamp(1, 10);
                    cfg.save();
                    force_emit = true;
                }
                DaemonCmd::SetProcessCount { count } => {
                    cfg.process_count = count.clamp(2, 10);
                    cfg.save();
                    force_emit = true;
                }
                DaemonCmd::ToggleCenteredWaveforms => {
                    cfg.centered_waveforms = !cfg.centered_waveforms;
                    cfg.save();
                    force_emit = true;
                }
                DaemonCmd::SetLanguage { lang } => {
                    cfg.language = lang;
                    ostat_core::i18n::set_active_language(&cfg.language);
                    cfg.save();
                    let cat = ostat_core::i18n::catalog_for(&cfg.language);
                    let resp = serde_json::json!({ "type": "i18n", "catalog": cat });
                    let _g = stdout_mu.lock();
                    let mut lock = stdout.lock();
                    if !emit_json(&mut lock, &resp) {
                        return;
                    }
                    force_emit = true;
                }
                DaemonCmd::GetI18n { lang } => {
                    let code = lang.as_deref().unwrap_or(&cfg.language);
                    let cat = ostat_core::i18n::catalog_for(code);
                    let resp = serde_json::json!({ "type": "i18n", "catalog": cat });
                    let _g = stdout_mu.lock();
                    let mut lock = stdout.lock();
                    if !emit_json(&mut lock, &resp) {
                        return;
                    }
                }
                DaemonCmd::ReloadConfig => {
                    cfg = AppConfig::load();
                    collector.set_ping_host(cfg.ping_host.clone());
                    collector.set_weather_location(cfg.custom_weather_city.clone());
                    force_emit = true;
                }
                DaemonCmd::InspectPortsFiles => {
                    let mu = stdout_mu.clone();
                    thread::spawn(move || {
                        let data = ostat_core::inspector::sample_ports_and_files();
                        let resp = serde_json::json!({
                            "type": "inspector",
                            "data": data,
                        });
                        if let Ok(_g) = mu.lock() {
                            let out = io::stdout();
                            let mut lock = out.lock();
                            let _ = emit_json(&mut lock, &resp);
                        }
                    });
                }
                DaemonCmd::InspectElevated => {
                    let mu = stdout_mu.clone();
                    thread::spawn(move || {
                        let resp = match ostat_core::inspector::sample_ports_and_files_elevated() {
                            Ok(data) => serde_json::json!({ "type": "inspector", "data": data }),
                            Err(err) => serde_json::json!({ "type": "inspector_error", "error": err }),
                        };
                        if let Ok(_g) = mu.lock() {
                            let out = io::stdout();
                            let mut lock = out.lock();
                            let _ = emit_json(&mut lock, &resp);
                        }
                    });
                }
                DaemonCmd::TrafficHostFlows => {
                    let mu = stdout_mu.clone();
                    thread::spawn(move || {
                        let flows = ostat_core::inspector::sample_traffic_host_flows();
                        let resp = serde_json::json!({
                            "type": "traffic_host_flows",
                            "flows": flows,
                        });
                        if let Ok(_g) = mu.lock() {
                            let out = io::stdout();
                            let mut lock = out.lock();
                            let _ = emit_json(&mut lock, &resp);
                        }
                    });
                }
                DaemonCmd::RunTriage => {
                    let snap_opt = last_snap.clone().or_else(|| Some(collector.sample()));
                    let mu = stdout_mu.clone();
                    thread::spawn(move || {
                        if let Some(sp) = snap_opt {
                            let rep = ostat_core::triage::run_first_five_minutes(&sp);
                            let resp = serde_json::json!({
                                "type": "triage",
                                "data": rep,
                            });
                            if let Ok(_g) = mu.lock() {
                                let out = io::stdout();
                                let mut lock = out.lock();
                                let _ = emit_json(&mut lock, &resp);
                            }
                        }
                    });
                }
                DaemonCmd::StorageBreakdown => {
                    let mu = stdout_mu.clone();
                    thread::spawn(move || {
                        let data = ostat_core::storage_map::sample_storage_breakdown();
                        let resp = serde_json::json!({
                            "type": "storage_breakdown",
                            "data": data,
                        });
                        if let Ok(_g) = mu.lock() {
                            let out = io::stdout();
                            let mut lock = out.lock();
                            let _ = emit_json(&mut lock, &resp);
                        }
                    });
                }
                DaemonCmd::ScanSpaceMap { root_path } => {
                    let mu = stdout_mu.clone();
                    thread::spawn(move || {
                        let data = ostat_core::storage_map::scan_space_map(root_path.as_deref());
                        let resp = serde_json::json!({
                            "type": "space_map",
                            "data": data,
                        });
                        if let Ok(_g) = mu.lock() {
                            let out = io::stdout();
                            let mut lock = out.lock();
                            let _ = emit_json(&mut lock, &resp);
                        }
                    });
                }
                DaemonCmd::NetAnalyzer { action, arg1, arg2, arg3 } => {
                    let is_fast = matches!(
                        action.as_str(),
                        "lan_progress" | "lan_cancel" | "port_progress" | "port_cancel" | "ping_progress" | "ping_cancel" | "speed_progress" | "speed_cancel" | "iperf3_progress" | "iperf3_cancel" | "iperf3_server_start" | "iperf3_server_stop" | "iperf3_server_status" | "mac" | "ipcalc" | "info" | "report"
                    );
                    if is_fast {
                        let raw = ostat_core::net_analyzer::dispatch_net_analyzer_json(&action, &arg1, &arg2, &arg3);
                        let data: serde_json::Value = serde_json::from_str(&raw).unwrap_or(serde_json::json!({}));
                        let resp = serde_json::json!({
                            "type": "net_analyzer",
                            "action": action,
                            "data": data,
                        });
                        let _g = stdout_mu.lock();
                        let mut lock = stdout.lock();
                        if !emit_json(&mut lock, &resp) {
                            return;
                        }
                    } else {
                        let mu = stdout_mu.clone();
                        thread::spawn(move || {
                            let raw = ostat_core::net_analyzer::dispatch_net_analyzer_json(&action, &arg1, &arg2, &arg3);
                            let data: serde_json::Value = serde_json::from_str(&raw).unwrap_or(serde_json::json!({}));
                            let resp = serde_json::json!({
                                "type": "net_analyzer",
                                "action": action,
                                "data": data,
                            });
                            if let Ok(_g) = mu.lock() {
                                let out = io::stdout();
                                let mut lock = out.lock();
                                let _ = emit_json(&mut lock, &resp);
                            }
                        });
                    }
                }
                DaemonCmd::RunDiskBench { target_path, mode, size_mb, block_kb, direct_io } => {
                    let mu = stdout_mu.clone();
                    thread::spawn(move || {
                        let cfg = ostat_core::disk_bench::DiskBenchConfig {
                            target_path,
                            mode: if mode.is_empty() { "sequential".into() } else { mode },
                            size_mb: size_mb.unwrap_or(256),
                            block_kb: block_kb.unwrap_or(1024),
                            direct_io: direct_io.unwrap_or(true),
                        };
                        let res = ostat_core::disk_bench::run_disk_bench(cfg);
                        let resp = serde_json::json!({
                            "type": "disk_bench",
                            "data": res,
                        });
                        if let Ok(_g) = mu.lock() {
                            let out = io::stdout();
                            let mut lock = out.lock();
                            let _ = emit_json(&mut lock, &resp);
                        }
                    });
                }
                DaemonCmd::DiskBenchProgress => {
                    let prog = ostat_core::disk_bench::disk_bench_progress();
                    let resp = serde_json::json!({
                        "type": "disk_bench_progress",
                        "data": prog,
                    });
                    let _g = stdout_mu.lock();
                    let mut lock = stdout.lock();
                    if !emit_json(&mut lock, &resp) {
                        return;
                    }
                }
                DaemonCmd::CancelDiskBench => {
                    ostat_core::disk_bench::cancel_disk_bench();
                    let resp = serde_json::json!({
                        "type": "disk_bench_progress",
                        "data": ostat_core::disk_bench::disk_bench_progress(),
                    });
                    let _g = stdout_mu.lock();
                    let mut lock = stdout.lock();
                    if !emit_json(&mut lock, &resp) {
                        return;
                    }
                }
                DaemonCmd::RunSysBench => {
                    let mu = stdout_mu.clone();
                    thread::spawn(move || {
                        let res = ostat_core::sys_bench::run_sys_benchmark();
                        let resp = serde_json::json!({
                            "type": "sys_bench",
                            "data": res,
                        });
                        if let Ok(_g) = mu.lock() {
                            let out = io::stdout();
                            let mut lock = out.lock();
                            let _ = emit_json(&mut lock, &resp);
                        }
                    });
                }
                DaemonCmd::SysBenchProgress => {
                    let prog = ostat_core::sys_bench::get_sys_bench_progress();
                    let resp = serde_json::json!({
                        "type": "sys_bench_progress",
                        "data": prog,
                    });
                    let _g = stdout_mu.lock();
                    let mut lock = stdout.lock();
                    if !emit_json(&mut lock, &resp) {
                        return;
                    }
                }
                DaemonCmd::CancelSysBench => {
                    ostat_core::sys_bench::cancel_sys_benchmark();
                    let resp = serde_json::json!({
                        "type": "sys_bench_progress",
                        "data": ostat_core::sys_bench::get_sys_bench_progress(),
                    });
                    let _g = stdout_mu.lock();
                    let mut lock = stdout.lock();
                    if !emit_json(&mut lock, &resp) {
                        return;
                    }
                }
            }
        }

        if now.duration_since(last_emit) >= interval || last_snap.is_none() {
            let snap = collector.sample();
            tick_count += 1;
            if cfg.record_history {
                if let Some(ref mut h) = history {
                    let _ = h.record_snapshot(&snap, cfg.update_interval_secs as i64);
                    if tick_count % 300 == 0 {
                        let cutoff = snap.timestamp.timestamp() - 30 * 86_400;
                        let _ = h.prune_older_than(cutoff);
                    }
                }
            }
            let _ = alerts.evaluate(&snap, &cfg.alert_rules, cfg.notifications_enabled);
            last_snap = Some(snap);
            last_emit = Instant::now();
            force_emit = true;
        }

        if force_emit {
            if let Some(ref snap) = last_snap {
                let pkt = SnapshotPacket {
                    msg_type: "snapshot",
                    snapshot: snap,
                    history: HistoryWire::from_history(&collector.history),
                    config: &cfg,
                };
                if let Ok(json_str) = serde_json::to_string(&pkt) {
                    if let Ok(rt) = std::env::var("XDG_RUNTIME_DIR") {
                        let tmp = std::path::PathBuf::from(&rt).join("ostatmenus-live.json.tmp");
                        let dst = std::path::PathBuf::from(&rt).join("ostatmenus-live.json");
                        if std::fs::write(&tmp, &json_str).is_ok() {
                            let _ = std::fs::rename(&tmp, &dst);
                        }
                    }
                }
                let _g = stdout_mu.lock();
                let mut lock = stdout.lock();
                if !emit_json(&mut lock, &pkt) {
                    return;
                }
            }
        }

        thread::sleep(Duration::from_millis(80));
    }
}
