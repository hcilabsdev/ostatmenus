use std::thread;
use std::time::Duration;

use ostat_core::format::{format_bytes, format_minutes, format_rate, format_uptime};
use ostat_core::{TelemetryCollector, TelemetrySnapshot};
use ostat_history::HistoryStore;

use crate::config::AppConfig;

pub fn print_snapshot(snap: &TelemetrySnapshot, cfg: &AppConfig) {
    println!("OpenStatMenus Telemetry Snapshot ({})", snap.timestamp.format("%Y-%m-%d %H:%M:%S UTC"));
    println!("────────────────────────────────────────────────────────────────────────");
    println!(
        "Health    : {}/100 [{}]  Bottleneck: {}",
        snap.insights.health_score, snap.insights.grade, snap.insights.bottleneck
    );
    for f in snap.insights.findings.iter().take(3) {
        println!("  Insight : [{}] {} — {}", f.category, f.title, f.detail);
    }
    println!(
        "CPU       : {:5.1}%  (user {:4.1}% | sys {:4.1}% | idle {:4.1}%)  [{}, {}P/{}E, {} logical]",
        snap.cpu.total_pct,
        snap.cpu.user_pct,
        snap.cpu.system_pct,
        snap.cpu.idle_pct,
        snap.cpu.brand,
        snap.cpu.performance_cores,
        snap.cpu.efficiency_cores,
        snap.cpu.logical_cores
    );
    let freq_str = snap
        .cpu
        .frequency_mhz
        .map(|m| format!("  Freq: {:.2} GHz", m / 1000.0))
        .unwrap_or_default();
    println!(
        "Load/Up   : {:.2} / {:.2} / {:.2}   Uptime: {}   Procs: {} ({} threads){}",
        snap.cpu.load_1m,
        snap.cpu.load_5m,
        snap.cpu.load_15m,
        format_uptime(snap.cpu.uptime_secs),
        snap.processes.total_processes,
        snap.processes.total_threads,
        freq_str
    );
    if let Some(gpu) = snap.gpu.devices.first() {
        println!(
            "GPU       : {:5.1}%  (renderer {:4.1}% | tiler {:4.1}%)  in-use {}  [{}]",
            gpu.device_utilization_pct,
            gpu.renderer_utilization_pct,
            gpu.tiler_utilization_pct,
            format_bytes(gpu.in_use_memory_bytes),
            gpu.name
        );
    }
    println!(
        "Memory    : {:5.1}%  ({} / {})  App {} | Wired {} | Comp {} | Cache {} | Swap {}",
        snap.memory.used_pct,
        format_bytes(snap.memory.used_bytes),
        format_bytes(snap.memory.total_bytes),
        format_bytes(snap.memory.app_bytes),
        format_bytes(snap.memory.wired_bytes),
        format_bytes(snap.memory.compressed_bytes),
        format_bytes(snap.memory.cached_files_bytes),
        format_bytes(snap.memory.swap_used_bytes),
    );
    println!(
        "Disk I/O  : Read {:>10} ({:.0} IOPS, {:.1}ms) | Write {:>10} ({:.0} IOPS, {:.1}ms)",
        format_rate(snap.disks.activity.read_bytes_per_sec),
        snap.disks.activity.read_iops,
        snap.disks.activity.read_latency_ms,
        format_rate(snap.disks.activity.write_bytes_per_sec),
        snap.disks.activity.write_iops,
        snap.disks.activity.write_latency_ms,
    );
    for v in snap.disks.volumes.iter().take(4) {
        println!(
            "  Volume  : {:<18} {:5.1}% used ({} free / {} total) [{}]",
            v.name,
            v.used_pct,
            format_bytes(v.free_bytes),
            format_bytes(v.total_bytes),
            v.fs_type
        );
    }
    let sk = &snap.network.sockets;
    println!(
        "Network   : ▼ {:>10} | ▲ {:>10}  (primary: {}, TCP {} est / {} listen, {} UDP)",
        format_rate(snap.network.total_rx_bytes_per_sec),
        format_rate(snap.network.total_tx_bytes_per_sec),
        snap.network.primary_interface.as_deref().unwrap_or("none"),
        sk.tcp_established,
        sk.tcp_listen,
        sk.udp_sockets
    );
    for iface in snap.network.interfaces.iter().take(3) {
        println!(
            "  Iface   : {:<8} {}  IPv4: {:<15}  ▼ {:>10}  ▲ {:>10}",
            iface.name,
            if iface.is_primary { "*" } else { " " },
            iface.ipv4.as_deref().unwrap_or("-"),
            format_rate(iface.rx_bytes_per_sec),
            format_rate(iface.tx_bytes_per_sec),
        );
    }
    if let Some(temp) = snap.sensors.cpu_temp_c {
        let power_str = snap
            .sensors
            .total_power_watts
            .map(|w| format!(" | Power: {:.1} W", w))
            .unwrap_or_default();
        println!(
            "Sensors   : CPU {} ({} thermal sensors, {} fans){}",
            cfg.format_temp(temp),
            snap.sensors.temperatures.len(),
            snap.sensors.fans.len(),
            power_str
        );
    }
    for fan in &snap.sensors.fans {
        println!(
            "  Fan     : {:<14} {:.0} RPM (min {:.0} / max {:.0})",
            fan.label, fan.actual_rpm, fan.min_rpm, fan.max_rpm
        );
    }
    if snap.battery.present {
        let time_str = snap
            .battery
            .time_remaining_mins
            .map(format_minutes)
            .unwrap_or_else(|| "calculating".to_string());
        println!(
            "Battery   : {:5.1}%  [{}]  Time: {}  Health: {:.1}%  Cycles: {}  Power: {:.1} W",
            snap.battery.percentage,
            if snap.battery.is_charging {
                "Charging"
            } else if snap.battery.external_connected {
                "AC Power"
            } else {
                "On Battery"
            },
            time_str,
            snap.battery.health_pct.unwrap_or(100.0),
            snap.battery.cycle_count.unwrap_or(0),
            snap.battery.power_watts.unwrap_or(0.0),
        );
    }
    if !snap.processes.top_cpu.is_empty() {
        println!("Top CPU   :");
        for p in snap.processes.top_cpu.iter().take(5) {
            println!(
                "  {:>6}  {:<24} {:5.1}% CPU   {:>9}",
                p.pid,
                &p.name.chars().take(24).collect::<String>(),
                p.cpu_pct,
                format_bytes(p.memory_bytes)
            );
        }
    }
}

pub fn run_snapshot(json: bool) {
    let cfg = AppConfig::load();
    let mut collector = TelemetryCollector::new(16);
    // Sleep briefly so delta-based metrics (CPU, Disk I/O, Network, Processes, IOReport) are populated
    thread::sleep(Duration::from_millis(500));
    let snap = collector.sample();
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&snap).unwrap_or_else(|_| "{}".to_string())
        );
    } else {
        print_snapshot(&snap, &cfg);
    }
}

pub fn run_watch(interval_secs: u64, count: Option<usize>) {
    let cfg = AppConfig::load();
    let mut collector = TelemetryCollector::new(60);
    let mut history = HistoryStore::open(&AppConfig::history_db_path()).ok();
    let mut i = 0usize;
    loop {
        thread::sleep(Duration::from_secs(interval_secs.max(1)));
        let snap = collector.sample();
        if let Some(h) = &mut history {
            let _ = h.record_snapshot(&snap, interval_secs as i64);
        }
        print!("\x1B[2J\x1B[1;1H");
        print_snapshot(&snap, &cfg);
        i += 1;
        if let Some(max) = count {
            if i >= max {
                break;
            }
        }
    }
}

pub fn run_history(limit: i64) {
    let path = AppConfig::history_db_path();
    let Ok(store) = HistoryStore::open(&path) else {
        eprintln!("Could not open history DB at {}", path.display());
        return;
    };
    match store.recent_cpu(limit) {
        Ok(rows) if !rows.is_empty() => {
            println!("Recent CPU History ({} samples from {}):", rows.len(), path.display());
            for r in rows {
                println!("  ts={}  user={:>3}%  sys={:>3}%  total={:>3}%", r.time, r.user, r.system, r.user + r.system);
            }
        }
        Ok(_) => println!("No history rows recorded yet in {}", path.display()),
        Err(e) => eprintln!("Query error: {e}"),
    }
}

pub fn run_inspector(mode: &str, json: bool) {
    let snap = ostat_core::inspector::sample_ports_and_files();
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&snap).unwrap_or_else(|_| "{}".to_string())
        );
        return;
    }
    println!(
        "OpenStatMenus On-Demand Ports & Locked Files Inspector (scanned in {} ms)",
        snap.scan_ms
    );
    println!("────────────────────────────────────────────────────────────────────────");
    if mode != "files" {
        println!(
            "OPEN PORTS ({} listening / {} total):",
            snap.total_listening_ports, snap.total_active_ports
        );
        for p in snap.ports.iter().take(20) {
            let rem = p
                .remote_addr
                .as_deref()
                .map(|r| format!(" -> {r}"))
                .unwrap_or_default();
            println!(
                "  {:<5} {:<20} {:<11} {:<20} (PID {}){}",
                p.protocol,
                p.local_addr,
                p.state,
                p.process.chars().take(20).collect::<String>(),
                p.pid,
                rem
            );
        }
    }
    if mode != "ports" {
        println!(
            "\nLOCKED & WRITE-HELD FILES ({} locked / {} total):",
            snap.total_locked_files, snap.total_open_write_files
        );
        for f in snap.files.iter().take(20) {
            let badge = if f.is_locked { "🔒" } else { "✎ " };
            println!(
                "  {} {:<4} {:<11} {:<18} (PID {:>6})  {}",
                badge,
                f.access,
                f.category,
                f.process.chars().take(18).collect::<String>(),
                f.pid,
                f.short_name
            );
        }
    }
}

pub fn run_spacemap(root: Option<&str>, json: bool) {
    let snap = ostat_core::storage_map::scan_space_map(root);
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&snap).unwrap_or_else(|_| "{}".to_string())
        );
        return;
    }
    println!(
        "OpenStatMenus On-Demand Storage Space Map ({} · scanned {} files in {} ms)",
        snap.root_path, snap.total_files, snap.scan_ms
    );
    println!("────────────────────────────────────────────────────────────────────────");
    println!(
        "Gross Volume ({}) : {} used / {} total ({} free)",
        snap.breakdown.volume_name,
        format_bytes(snap.breakdown.used_bytes),
        format_bytes(snap.breakdown.total_bytes),
        format_bytes(snap.breakdown.free_bytes)
    );
    for c in &snap.breakdown.categories {
        println!("  {:<14} {:>10}  ({:4.1}%)", c.label, format_bytes(c.bytes), c.pct);
    }
    println!("\nLargest Folders & Files in {}:", snap.root_path);
    for it in snap.largest_items.iter().take(15) {
        let kind = if it.is_dir { "DIR " } else { "FILE" };
        println!(
            "  {} {:>10} ({:4.1}%)  [{:<9}]  {}",
            kind,
            format_bytes(it.bytes),
            it.pct,
            it.category,
            it.name
        );
    }
}
