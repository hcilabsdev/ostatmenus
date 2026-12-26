//! Multi-Platform "First 5 Minutes" / 60-Second Performance Triage Playbook
//! inspired by Brendan Gregg's Netflix Tech Blog methodology (USE Method:
//! Utilization, Saturation, and Errors).
//!
//! Runs strictly ON-DEMAND (0% background overhead) across macOS, Linux,
//! Windows, iOS/iPadOS/tvOS/visionOS/watchOS, and Android, adapting cleanly
//! to each operating system's native telemetry and sandbox boundaries.

#[cfg(any(target_os = "linux", target_os = "android"))]
use std::time::Duration;
use std::time::Instant;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::format::{format_bytes, format_rate};
use crate::TelemetrySnapshot;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TriageMetric {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TriageCheck {
    pub step: u8,
    pub command: String,
    pub title: String,
    /// "OK" | "WARN" | "CRIT" | "LIMITED"
    pub status: String,
    pub headline: String,
    pub metrics: Vec<TriageMetric>,
    pub insight: String,
    #[serde(default)]
    pub scope_note: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FirstFiveMinutesReport {
    pub captured_at: DateTime<Utc>,
    pub elapsed_ms: u64,
    pub platform: String,
    /// "Healthy" | "Elevated" | "Critical"
    pub overall_status: String,
    pub health_score: u8,
    pub primary_bottleneck: String,
    pub summary: String,
    pub checks: Vec<TriageCheck>,
    pub next_actions: Vec<String>,
}

fn m(k: impl Into<String>, v: impl Into<String>) -> TriageMetric {
    TriageMetric {
        key: k.into(),
        value: v.into(),
    }
}

fn fmt_uptime(secs: u64) -> String {
    let d = secs / 86_400;
    let h = (secs % 86_400) / 3600;
    let mins = (secs % 3600) / 60;
    if d > 0 {
        format!("{d}d {h}h {mins}m")
    } else if h > 0 {
        format!("{h}h {mins}m")
    } else {
        format!("{mins}m {}s", secs % 60)
    }
}

fn platform_label() -> &'static str {
    #[cfg(target_os = "macos")]
    { "macOS" }
    #[cfg(target_os = "linux")]
    { "Linux" }
    #[cfg(target_os = "android")]
    { "Android" }
    #[cfg(target_os = "windows")]
    { "Windows" }
    #[cfg(target_os = "ios")]
    { "iOS / iPadOS" }
    #[cfg(target_os = "tvos")]
    { "tvOS" }
    #[cfg(target_os = "visionos")]
    { "visionOS" }
    #[cfg(target_os = "watchos")]
    { "watchOS" }
    #[cfg(not(any(
        target_os = "macos",
        target_os = "linux",
        target_os = "android",
        target_os = "windows",
        target_os = "ios",
        target_os = "tvos",
        target_os = "visionos",
        target_os = "watchos"
    )))]
    { "POSIX" }
}

/// Runs the full 10-step Netflix "First 5 Minutes" (60s) triage playbook on demand.
pub fn run_first_five_minutes(snap: &TelemetrySnapshot) -> FirstFiveMinutesReport {
    let t0 = Instant::now();

    // Steps 1..9 gather real OS metrics (with bounded ~220ms delta where helpful)
    let c1 = check_1_uptime(snap);
    let c2 = check_2_dmesg(snap);
    let c3 = check_3_vmstat(snap);
    let c4 = check_4_mpstat(snap);
    let c5 = check_5_pidstat(snap);
    let c6 = check_6_iostat(snap);
    let c7 = check_7_free(snap);
    let c8 = check_8_sar_dev(snap);
    let c9 = check_9_sar_tcp(snap);

    let prelim = vec![c1, c2, c3, c4, c5, c6, c7, c8, c9];

    // Step 10: Executive synthesis & root-cause verdict ("top")
    let (overall_status, health_score, primary_bottleneck, summary, next_actions, c10) =
        synthesize_step_10(snap, &prelim);

    let mut checks = prelim;
    checks.push(c10);

    FirstFiveMinutesReport {
        captured_at: Utc::now(),
        elapsed_ms: t0.elapsed().as_millis() as u64,
        platform: platform_label().to_string(),
        overall_status,
        health_score,
        primary_bottleneck,
        summary,
        checks,
        next_actions,
    }
}

// ---------------------------------------------------------------------------
// Step 1: uptime — Load Averages & Run-Queue Saturation
// ---------------------------------------------------------------------------
fn check_1_uptime(snap: &TelemetrySnapshot) -> TriageCheck {
    let cores = snap.cpu.logical_cores.max(1) as f64;
    let (l1, l5, l15) = (snap.cpu.load_1m, snap.cpu.load_5m, snap.cpu.load_15m);
    let has_load = l1 > 0.0 || l5 > 0.0 || l15 > 0.0;
    let up = fmt_uptime(snap.cpu.uptime_secs);

    if !has_load {
        let ratio = snap.cpu.total_pct / 100.0;
        let status = if snap.cpu.total_pct >= 90.0 {
            "CRIT"
        } else if snap.cpu.total_pct >= 72.0 {
            "WARN"
        } else {
            "OK"
        };
        return TriageCheck {
            step: 1,
            command: "uptime".into(),
            title: "Load & Queue Saturation".into(),
            status: status.into(),
            headline: format!("Up {up} · CPU {:.0}% across {} cores", snap.cpu.total_pct, snap.cpu.logical_cores),
            metrics: vec![
                m("Uptime", up),
                m("Logical Cores", format!("{}", snap.cpu.logical_cores)),
                m("CPU Utilization", format!("{:.1}%", snap.cpu.total_pct)),
                m("Est. Queue Ratio", format!("{ratio:.2}x/core")),
            ],
            insight: if status == "OK" {
                "System load is comfortably below core capacity with no CPU queue buildup.".into()
            } else {
                "High CPU demand relative to logical core count — inspect Steps 3–5 for run-queue culprits.".into()
            },
            scope_note: Some("OS does not expose POSIX 1/5/15m load averages; derived from live CPU utilization.".into()),
        };
    }

    let per_core = l1 / cores;
    let trend = if l1 > l5 + 0.25 {
        "Rising ↑"
    } else if l1 + 0.25 < l5 {
        "Falling ↓"
    } else {
        "Steady →"
    };
    let status = if per_core >= 2.0 {
        "CRIT"
    } else if per_core >= 1.0 {
        "WARN"
    } else {
        "OK"
    };
    let insight = match status {
        "CRIT" => format!(
            "Severe run-queue saturation ({per_core:.2} tasks/core, {trend}): more runnable/uninterruptible threads than CPU cores can service."
        ),
        "WARN" => format!(
            "Load average meets or exceeds logical core count ({per_core:.2}/core, {trend}). Check vmstat (Step 3) and iostat (Step 6) to separate CPU vs. disk wait."
        ),
        _ => format!(
            "Healthy load headroom ({per_core:.2}/core, {trend}) across {} logical cores.",
            snap.cpu.logical_cores
        ),
    };

    TriageCheck {
        step: 1,
        command: "uptime".into(),
        title: "Load & Queue Saturation".into(),
        status: status.into(),
        headline: format!("Load {l1:.2} / {l5:.2} / {l15:.2} · {trend} · Up {up}"),
        metrics: vec![
            m("Load Avg (1/5/15m)", format!("{l1:.2} · {l5:.2} · {l15:.2}")),
            m("Load / Core", format!("{per_core:.2}x ({} cores)", snap.cpu.logical_cores)),
            m("Trend (1m vs 5m)", trend),
            m("System Uptime", up),
        ],
        insight,
        scope_note: None,
    }
}

// ---------------------------------------------------------------------------
// Step 2: dmesg | tail — Kernel Errors, OOM & Thermal Events
// ---------------------------------------------------------------------------
fn check_2_dmesg(snap: &TelemetrySnapshot) -> TriageCheck {
    #[cfg(target_os = "linux")]
    {
        use std::process::Command;
        if let Ok(out) = Command::new("dmesg")
            .args(["--level=err,crit,alert,emerg,warn", "-T"])
            .output()
        {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                let lines: Vec<String> = text
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .map(|l| l.trim().to_string())
                    .collect();
                let tail: Vec<String> = lines.iter().rev().take(6).cloned().collect();
                let oom = lines.iter().filter(|l| l.to_ascii_lowercase().contains("out of memory") || l.contains("oom-killer")).count();
                let io_err = lines.iter().filter(|l| {
                    let lo = l.to_ascii_lowercase();
                    lo.contains("i/o error") || lo.contains("nvme") && lo.contains("error") || lo.contains("blk_update_request")
                }).count();
                let status = if oom > 0 || io_err > 0 {
                    "CRIT"
                } else if lines.len() > 25 {
                    "WARN"
                } else {
                    "OK"
                };
                let mut metrics = vec![
                    m("Kernel Warn/Err", format!("{}", lines.len())),
                    m("OOM Events", format!("{oom}")),
                    m("Storage I/O Errors", format!("{io_err}")),
                ];
                if let Some(latest) = tail.first() {
                    metrics.push(m("Latest Event", latest.chars().take(48).collect::<String>()));
                }
                return TriageCheck {
                    step: 2,
                    command: "dmesg | tail".into(),
                    title: "Kernel & Hardware Log".into(),
                    status: status.into(),
                    headline: if oom > 0 {
                        format!("{oom} OOM-killer event(s) in kernel ring buffer")
                    } else if io_err > 0 {
                        format!("{io_err} storage I/O error(s) detected in dmesg")
                    } else {
                        format!("{} kernel warn/err entries · 0 OOM · 0 disk errors", lines.len())
                    },
                    metrics,
                    insight: if status == "OK" {
                        "No OOM killer invocations or storage/hardware faults in the kernel ring buffer.".into()
                    } else {
                        "Kernel warnings/errors detected — inspect recent dmesg lines for OOM kills, driver resets, or failing media.".into()
                    },
                    scope_note: None,
                };
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        use std::process::Command;
        let thermal_c = snap.sensors.cpu_temp_c;
        let log_res = Command::new("/usr/bin/log")
            .args([
                "show",
                "--last",
                "2m",
                "--style",
                "compact",
                "--predicate",
                "process == \"kernel\" AND (messageType == 16 OR messageType == 17)",
            ])
            .output();
        let (fault_cnt, latest) = match log_res {
            Ok(o) if o.status.success() => {
                let s = String::from_utf8_lossy(&o.stdout);
                let evs: Vec<&str> = s
                    .lines()
                    .filter(|l| !l.starts_with("Timestamp") && !l.trim().is_empty())
                    .collect();
                (evs.len(), evs.last().map(|x| x.trim().chars().take(52).collect::<String>()))
            }
            _ => (0, None),
        };
        let hot = thermal_c.map(|c| c >= 92.0).unwrap_or(false);
        let status = if hot || fault_cnt >= 20 {
            "CRIT"
        } else if fault_cnt >= 5 || thermal_c.map(|c| c >= 82.0).unwrap_or(false) {
            "WARN"
        } else {
            "OK"
        };
        let mut metrics = vec![
            m("Kernel Faults (2m)", format!("{fault_cnt}")),
            m(
                "CPU Thermal",
                thermal_c.map(|c| format!("{c:.1}°C")).unwrap_or_else(|| "Nominal".into()),
            ),
            m("Memory Pressure", format!("{:?}", snap.memory.pressure_level)),
        ];
        if let Some(l) = latest {
            metrics.push(m("Latest Fault", l));
        }
        return TriageCheck {
            step: 2,
            command: "dmesg | tail".into(),
            title: "Kernel & Thermal Log".into(),
            status: status.into(),
            headline: format!(
                "{fault_cnt} kernel fault(s) in last 2m · Thermal {}",
                thermal_c.map(|c| format!("{c:.0}°C")).unwrap_or_else(|| "Nominal".into())
            ),
            metrics,
            insight: if status == "OK" {
                "Unified kernel log shows low fault activity and thermal headroom is healthy.".into()
            } else {
                "Elevated kernel faults or high die temperature detected — check thermal throttling and driver logs.".into()
            },
            scope_note: Some("macOS uses Unified Logging (`log show`) for non-root kernel fault visibility.".into()),
        };
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        // Fallback for iOS, Android (sandboxed), Windows, etc.
        let thermal_c = snap.sensors.cpu_temp_c;
        let mem_crit = snap.memory.used_pct >= 90.0;
        let hot = thermal_c.map(|c| c >= 85.0).unwrap_or(false);
        let status = if hot || mem_crit { "WARN" } else { "LIMITED" };
        return TriageCheck {
            step: 2,
            command: "dmesg | tail".into(),
            title: "Kernel & System Health".into(),
            status: status.into(),
            headline: format!(
                "Thermal {} · Memory Pressure {:?}",
                thermal_c.map(|c| format!("{c:.1}°C")).unwrap_or_else(|| "Nominal".into()),
                snap.memory.pressure_level
            ),
            metrics: vec![
                m("Thermal State", thermal_c.map(|c| format!("{c:.1}°C")).unwrap_or_else(|| "Nominal".into())),
                m("Memory Pressure", format!("{:?} ({:.0}%)", snap.memory.pressure_level, snap.memory.used_pct)),
                m("Kernel Ring Buffer", "Sandbox Restricted"),
            ],
            insight: if status == "WARN" {
                "Direct kernel dmesg is restricted by OS sandbox, but thermal or memory pressure signals warrant investigation.".into()
            } else {
                "No thermal or critical memory-pressure alerts detected (kernel ring buffer requires elevated privileges on this OS).".into()
            },
            scope_note: Some("Enable Shizuku/Root (Android Power Edition) or run on Linux/macOS for direct kernel dmesg ring-buffer access.".into()),
        };
    }

    #[cfg(target_os = "linux")]
    {
        // Fallback when `dmesg` is restricted by kernel.dmesg_restrict=1
        let thermal_c = snap.sensors.cpu_temp_c;
        TriageCheck {
            step: 2,
            command: "dmesg | tail".into(),
            title: "Kernel & System Health".into(),
            status: "LIMITED".into(),
            headline: format!(
                "dmesg restricted (non-root) · Thermal {}",
                thermal_c.map(|c| format!("{c:.1}°C")).unwrap_or_else(|| "Nominal".into())
            ),
            metrics: vec![
                m("Thermal State", thermal_c.map(|c| format!("{c:.1}°C")).unwrap_or_else(|| "Nominal".into())),
                m("Memory Pressure", format!("{:?} ({:.0}%)", snap.memory.pressure_level, snap.memory.used_pct)),
                m("Kernel Ring Buffer", "Restricted (dmesg_restrict=1)"),
            ],
            insight: "Kernel ring buffer requires elevated privileges (dmesg_restrict=1); run with sudo or check journalctl -k.".into(),
            scope_note: Some("Set kernel.dmesg_restrict=0 or run as root for full dmesg access.".into()),
        }
    }
}

// ---------------------------------------------------------------------------
// Step 3: vmstat 1 — Run Queue (r/b), Swapping (si/so) & Context Switches
// ---------------------------------------------------------------------------
fn check_3_vmstat(snap: &TelemetrySnapshot) -> TriageCheck {
    let cores = snap.cpu.logical_cores.max(1);

    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        use std::fs;
        fn read_stat_vm() -> (u64, u64, u64, u64, u64, u64, u64) {
            let mut r = 0u64;
            let mut b = 0u64;
            let mut ctxt = 0u64;
            let mut intr = 0u64;
            if let Ok(s) = fs::read_to_string("/proc/stat") {
                for line in s.lines() {
                    if let Some(v) = line.strip_prefix("procs_running ") {
                        r = v.trim().parse().unwrap_or(0);
                    } else if let Some(v) = line.strip_prefix("procs_blocked ") {
                        b = v.trim().parse().unwrap_or(0);
                    } else if let Some(v) = line.strip_prefix("ctxt ") {
                        ctxt = v.trim().parse().unwrap_or(0);
                    } else if let Some(v) = line.strip_prefix("intr ") {
                        intr = v.split_whitespace().next().and_then(|x| x.parse().ok()).unwrap_or(0);
                    }
                }
            }
            let mut si = 0u64;
            let mut so = 0u64;
            let mut majflt = 0u64;
            if let Ok(v) = fs::read_to_string("/proc/vmstat") {
                for line in v.lines() {
                    let mut it = line.split_whitespace();
                    match (it.next(), it.next().and_then(|x| x.parse::<u64>().ok())) {
                        (Some("pswpin"), Some(n)) => si = n,
                        (Some("pswpout"), Some(n)) => so = n,
                        (Some("pgmajfault"), Some(n)) => majflt = n,
                        _ => {}
                    }
                }
            }
            (r, b, ctxt, intr, si, so, majflt)
        }

        let s0 = read_stat_vm();
        std::thread::sleep(Duration::from_millis(220));
        let s1 = read_stat_vm();
        let dt = 0.22;
        let r = s1.0;
        let b = s1.1;
        let cs_s = (s1.2.saturating_sub(s0.2) as f64 / dt).round() as u64;
        let in_s = (s1.3.saturating_sub(s0.3) as f64 / dt).round() as u64;
        let si_s = (s1.4.saturating_sub(s0.4) as f64 / dt).round() as u64;
        let so_s = (s1.5.saturating_sub(s0.5) as f64 / dt).round() as u64;
        let maj_s = (s1.6.saturating_sub(s0.6) as f64 / dt).round() as u64;

        let status = if so_s > 40 || b >= 4 || r > (cores as u64) * 2 {
            "CRIT"
        } else if r > cores as u64 || b >= 2 || si_s + so_s > 0 || snap.cpu.system_pct >= 30.0 {
            "WARN"
        } else {
            "OK"
        };
        let insight = if so_s > 0 || si_s > 0 {
            format!("Active swap paging detected (si {si_s}/s, so {so_s}/s) — memory exhaustion is causing disk/zram thrashing.")
        } else if b >= 2 {
            format!("{b} processes stuck in uninterruptible I/O sleep (b-queue) — check iostat (Step 6).")
        } else if r > cores as u64 {
            format!("Run queue ({r}) exceeds logical cores ({cores}) — CPU saturation under way.")
        } else {
            format!("Run queue healthy (r={r}, b={b}), zero swap thrashing, {cs_s} ctx switches/s.")
        };
        return TriageCheck {
            step: 3,
            command: "vmstat 1".into(),
            title: "Run Queue, Swap & Ctx Switches".into(),
            status: status.into(),
            headline: format!("r={r} b={b} · si/so {si_s}/{so_s} · cs {cs_s}/s · us {:.0}% sy {:.0}%", snap.cpu.user_pct, snap.cpu.system_pct),
            metrics: vec![
                m("Run Queue (r)", format!("{r} (cores: {cores})")),
                m("Blocked I/O (b)", format!("{b}")),
                m("Swap In / Out", format!("{si_s}/s · {so_s}/s")),
                m("Ctx Switches / Intr", format!("{cs_s}/s · {in_s}/s")),
                m("Major Faults", format!("{maj_s}/s")),
                m("CPU us / sy / id", format!("{:.0}% / {:.0}% / {:.0}%", snap.cpu.user_pct, snap.cpu.system_pct, snap.cpu.idle_pct)),
            ],
            insight,
            scope_note: None,
        };
    }

    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    {
        let est_r = snap.cpu.load_1m.round() as u64;
        let swap_mb = snap.memory.swap_used_bytes as f64 / (1024.0 * 1024.0);
        let swap_vs_ram = if snap.memory.total_bytes > 0 {
            snap.memory.swap_used_bytes as f64 / snap.memory.total_bytes as f64
        } else {
            0.0
        };
        let pressure_crit = matches!(snap.memory.pressure_level, crate::memory::PressureLevel::Critical);
        let pressure_warn = matches!(snap.memory.pressure_level, crate::memory::PressureLevel::Warning);
        let status = if pressure_crit || swap_vs_ram >= 0.50 || snap.cpu.system_pct >= 35.0 {
            "CRIT"
        } else if est_r > cores as u64 || pressure_warn || swap_vs_ram >= 0.25 || snap.cpu.system_pct >= 22.0 {
            "WARN"
        } else {
            "OK"
        };
        let insight = if pressure_crit || swap_vs_ram >= 0.50 {
            format!("Heavy swap pressure ({swap_mb:.0} MB, {:.0}% of RAM) with {} pageins / {} pageouts — check Memory (Step 7).", swap_vs_ram * 100.0, snap.memory.pageins, snap.memory.pageouts)
        } else if snap.cpu.system_pct >= 22.0 {
            format!("Elevated kernel/system CPU ({:.1}%) — indicates heavy syscalls, I/O, or lock contention.", snap.cpu.system_pct)
        } else if pressure_warn || swap_vs_ram >= 0.25 {
            format!("Moderate swap/paging activity ({swap_mb:.0} MB, pressure {:?}) — watch for memory growth.", snap.memory.pressure_level)
        } else {
            format!("Healthy VM state: {:.0}% user / {:.0}% sys / {:.0}% idle, {} compressed, pressure {:?}.", snap.cpu.user_pct, snap.cpu.system_pct, snap.cpu.idle_pct, format_bytes(snap.memory.compressed_bytes), snap.memory.pressure_level)
        };
        TriageCheck {
            step: 3,
            command: "vmstat 1".into(),
            title: "Run Queue, Paging & CPU Split".into(),
            status: status.into(),
            headline: format!("Est r≈{est_r} · Swap {:.0} MB · us {:.0}% sy {:.0}% id {:.0}%", swap_mb, snap.cpu.user_pct, snap.cpu.system_pct, snap.cpu.idle_pct),
            metrics: vec![
                m("Est. Run Queue (r)", format!("{est_r} (cores: {cores})")),
                m("Swap Used", format!("{} ({:.0}% of RAM)", format_bytes(snap.memory.swap_used_bytes), swap_vs_ram * 100.0)),
                m("Page Ins / Outs", format!("{} / {}", snap.memory.pageins, snap.memory.pageouts)),
                m("Compressed RAM", format_bytes(snap.memory.compressed_bytes)),
                m("CPU us / sy / id", format!("{:.0}% / {:.0}% / {:.0}%", snap.cpu.user_pct, snap.cpu.system_pct, snap.cpu.idle_pct)),
            ],
            insight,
            scope_note: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Step 4: mpstat -P ALL 1 — Per-Core CPU Balance & Hot-Core Detection
// ---------------------------------------------------------------------------
fn check_4_mpstat(snap: &TelemetrySnapshot) -> TriageCheck {
    if snap.cpu.cores.is_empty() {
        return TriageCheck {
            step: 4,
            command: "mpstat -P ALL 1".into(),
            title: "Per-CPU Balance & Hot Cores".into(),
            status: "LIMITED".into(),
            headline: format!("Aggregate CPU {:.1}% (per-core metrics unavailable)", snap.cpu.total_pct),
            metrics: vec![m("Total CPU", format!("{:.1}%", snap.cpu.total_pct))],
            insight: "Per-core breakdown unavailable on this target; monitor aggregate CPU.".into(),
            scope_note: None,
        };
    }

    let mut max_c = &snap.cpu.cores[0];
    let mut min_pct = snap.cpu.cores[0].total_pct;
    let mut sum = 0.0;
    let mut pegged = 0usize;
    for c in &snap.cpu.cores {
        sum += c.total_pct;
        if c.total_pct > max_c.total_pct {
            max_c = c;
        }
        if c.total_pct < min_pct {
            min_pct = c.total_pct;
        }
        if c.total_pct >= 90.0 {
            pegged += 1;
        }
    }
    let avg = sum / snap.cpu.cores.len() as f64;
    let skew = (max_c.total_pct - avg).max(0.0);
    let single_thread_bottleneck = max_c.total_pct >= 88.0 && avg < 48.0;

    let status = if pegged >= snap.cpu.cores.len().div_ceil(2) || (max_c.total_pct >= 96.0 && skew >= 45.0) {
        "CRIT"
    } else if single_thread_bottleneck || max_c.total_pct >= 85.0 {
        "WARN"
    } else {
        "OK"
    };
    let insight = if single_thread_bottleneck {
        format!(
            "Single-threaded bottleneck detected! Core {} is pegged at {:.0}% while average CPU is only {:.0}% (skew {:.0}%).",
            max_c.index, max_c.total_pct, avg, skew
        )
    } else if pegged > 0 {
        format!("{pegged} of {} cores are >= 90% busy (hottest: Core {} at {:.0}%).", snap.cpu.cores.len(), max_c.index, max_c.total_pct)
    } else {
        format!("Work is evenly balanced across {} cores (avg {:.0}%, peak Core {} at {:.0}%).", snap.cpu.cores.len(), avg, max_c.index, max_c.total_pct)
    };

    TriageCheck {
        step: 4,
        command: "mpstat -P ALL 1".into(),
        title: "Per-CPU Balance & Hot Cores".into(),
        status: status.into(),
        headline: format!("Avg {:.0}% · Hot Core {} ({:.0}%) · Skew {:.0}%", avg, max_c.index, max_c.total_pct, skew),
        metrics: vec![
            m("Cores Monitored", format!("{}", snap.cpu.cores.len())),
            m("Hottest Core", format!("Core {} ({:.1}%)", max_c.index, max_c.total_pct)),
            m("Avg / Min Core", format!("{avg:.1}% / {min_pct:.1}%")),
            m("Hot-Core Skew", format!("{skew:.1}% ({pegged} >= 90%)")),
        ],
        insight,
        scope_note: None,
    }
}

// ---------------------------------------------------------------------------
// Step 5: pidstat 1 — Top CPU, Thread & Memory Culprits
// ---------------------------------------------------------------------------
fn check_5_pidstat(snap: &TelemetrySnapshot) -> TriageCheck {
    let top_cpu = snap.processes.top_cpu.first();
    let top_mem = snap.processes.top_memory.first();
    let total_mem = snap.memory.total_bytes.max(1) as f64;

    let mut metrics = vec![
        m("Processes / Threads", format!("{} / {}", snap.processes.total_processes, snap.processes.total_threads)),
    ];
    let mut status = "OK";
    let mut headline = format!("{} procs · {} threads", snap.processes.total_processes, snap.processes.total_threads);

    if let Some(p) = top_cpu {
        metrics.push(m("Top CPU", format!("{} (PID {}) · {:.1}%", p.name, p.pid, p.cpu_pct)));
        metrics.push(m("Top CPU Threads/RSS", format!("{}t · {}", p.threads, format_bytes(p.memory_bytes))));
        headline = format!("Top CPU: {} ({:.1}%) · {} procs", p.name, p.cpu_pct, snap.processes.total_processes);
        if p.cpu_pct >= 150.0 {
            status = "CRIT";
        } else if p.cpu_pct >= 80.0 {
            status = "WARN";
        }
    }
    if let Some(pm) = top_mem {
        let pct = (pm.memory_bytes as f64 / total_mem) * 100.0;
        metrics.push(m("Top RAM", format!("{} · {} ({:.1}%)", pm.name, format_bytes(pm.memory_bytes), pct)));
        if pct >= 35.0 && status == "OK" {
            status = "WARN";
        }
    }

    let sandbox_limited = snap.processes.total_processes <= 1;
    if sandbox_limited {
        status = "LIMITED";
    }

    let insight = if sandbox_limited {
        "OS sandbox restricts visibility to this app's process; grant Shizuku/Root on Android Power Edition or inspect on desktop for full system pidstat.".into()
    } else if status != "OK" {
        if let Some(p) = top_cpu {
            format!("{} (PID {}) is dominating compute at {:.1}% CPU across {} threads.", p.name, p.pid, p.cpu_pct, p.threads)
        } else {
            "Elevated process resource concentration detected.".into()
        }
    } else {
        "No runaway process is monopolizing CPU or memory.".into()
    };

    TriageCheck {
        step: 5,
        command: "pidstat 1".into(),
        title: "Top Process Culprits".into(),
        status: status.into(),
        headline,
        metrics,
        insight,
        scope_note: if sandbox_limited {
            Some("App sandbox hides other processes' PIDs on this OS.".into())
        } else {
            None
        },
    }
}

// ---------------------------------------------------------------------------
// Step 6: iostat -xz 1 — Disk I/O Queue Depth, Saturation & SMART Health
// ---------------------------------------------------------------------------
fn check_6_iostat(snap: &TelemetrySnapshot) -> TriageCheck {
    let r_bps = snap.disks.activity.read_bytes_per_sec;
    let w_bps = snap.disks.activity.write_bytes_per_sec;
    let prim_vol = snap.disks.volumes.first();
    let max_used = snap.disks.volumes.iter().map(|v| v.used_pct).fold(0.0_f64, f64::max);
    let smart = snap.disks.smart_drives.first();

    #[cfg(target_os = "linux")]
    let (queue_depth, iops_r, iops_w, util_pct) = {
        use std::fs;
        fn read_diskstats() -> (u64, u64, u64, u64) {
            let mut r = 0u64;
            let mut w = 0u64;
            let mut inflight = 0u64;
            let mut io_ms = 0u64;
            if let Ok(txt) = fs::read_to_string("/proc/diskstats") {
                for line in txt.lines() {
                    let cols: Vec<&str> = line.split_whitespace().collect();
                    if cols.len() < 13 {
                        continue;
                    }
                    let name = cols[2];
                    if name.starts_with("loop") || name.starts_with("ram") || name.starts_with("dm-") {
                        continue;
                    }
                    // Whole disks only (e.g. nvme0n1, sda, vda — skip partitions like sda1 or nvme0n1p1)
                    if (name.starts_with("sd") || name.starts_with("vd")) && name.chars().last().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                        continue;
                    }
                    if name.starts_with("nvme") && name.contains('p') {
                        continue;
                    }
                    r += cols[3].parse::<u64>().unwrap_or(0);
                    w += cols[7].parse::<u64>().unwrap_or(0);
                    inflight += cols[11].parse::<u64>().unwrap_or(0);
                    io_ms += cols[12].parse::<u64>().unwrap_or(0);
                }
            }
            (r, w, inflight, io_ms)
        }
        let d0 = read_diskstats();
        std::thread::sleep(Duration::from_millis(200));
        let d1 = read_diskstats();
        let dt = 0.20;
        let ri = ((d1.0.saturating_sub(d0.0)) as f64 / dt).round() as u64;
        let wi = ((d1.1.saturating_sub(d0.1)) as f64 / dt).round() as u64;
        let util = ((d1.3.saturating_sub(d0.3)) as f64 / (dt * 1000.0) * 100.0).clamp(0.0, 100.0);
        (Some(d1.2), Some(ri), Some(wi), Some(util))
    };

    #[cfg(not(target_os = "linux"))]
    let (queue_depth, iops_r, iops_w, util_pct): (Option<u64>, Option<u64>, Option<u64>, Option<f64>) =
        (None, None, None, None);

    let mut metrics = vec![
        m("Read / Write", format!("{} / {}", format_rate(r_bps), format_rate(w_bps))),
    ];
    if let (Some(q), Some(u)) = (queue_depth, util_pct) {
        metrics.push(m("Queue Depth / %util", format!("{q} in-flight · {u:.0}%")));
    }
    if let (Some(ri), Some(wi)) = (iops_r, iops_w) {
        metrics.push(m("IOPS (r/s · w/s)", format!("{ri} · {wi}")));
    }
    if let Some(v) = prim_vol {
        metrics.push(m("Volume Used", format!("{:.1}% ({} free)", v.used_pct, format_bytes(v.free_bytes))));
    }
    if let Some(sm) = smart {
        metrics.push(m(
            "SMART Health",
            format!(
                "{:.0}% · {}",
                sm.health_pct.unwrap_or(100.0),
                sm.temperature_c.map(|t| format!("{t:.0}°C")).unwrap_or_else(|| sm.status.clone())
            ),
        ));
    }

    let smart_bad = smart.and_then(|s| s.health_pct).map(|h| h < 60.0).unwrap_or(false);
    let status = if queue_depth.unwrap_or(0) >= 16 || util_pct.unwrap_or(0.0) >= 92.0 || max_used >= 95.0 || smart_bad {
        "CRIT"
    } else if queue_depth.unwrap_or(0) >= 4 || util_pct.unwrap_or(0.0) >= 70.0 || max_used >= 88.0 || (r_bps + w_bps) > 400.0 * 1024.0 * 1024.0 {
        "WARN"
    } else {
        "OK"
    };

    let headline = if let (Some(q), Some(u)) = (queue_depth, util_pct) {
        format!("Q={q} · {u:.0}% util · R {} W {}", format_rate(r_bps), format_rate(w_bps))
    } else {
        format!("R {} · W {} · Disk {:.0}% full", format_rate(r_bps), format_rate(w_bps), max_used)
    };
    let insight = if max_used >= 95.0 {
        format!("Primary storage is critically full ({max_used:.1}%) — SSD write amplification and allocator stalls likely.")
    } else if queue_depth.unwrap_or(0) >= 4 || util_pct.unwrap_or(0.0) >= 70.0 {
        "High disk I/O queue saturation — check Disk File Locks & Space Map to identify heavy writers.".into()
    } else {
        "Disk throughput, free capacity, and SMART health show no I/O bottleneck.".into()
    };

    TriageCheck {
        step: 6,
        command: "iostat -xz 1".into(),
        title: "Disk I/O Queue & SMART".into(),
        status: status.into(),
        headline,
        metrics,
        insight,
        scope_note: None,
    }
}

// ---------------------------------------------------------------------------
// Step 7: free -m — Memory Utilization, Page Cache & Swap Pressure
// ---------------------------------------------------------------------------
fn check_7_free(snap: &TelemetrySnapshot) -> TriageCheck {
    let mem = &snap.memory;
    let total = mem.total_bytes.max(1) as f64;
    let cached_pct = (mem.cached_files_bytes as f64 / total) * 100.0;
    // On macOS/Darwin, swap_total_bytes grows dynamically (often only ~1 GB above swap_used),
    // so judge swap stress relative to total physical RAM + kernel pressure_level.
    let swap_vs_ram_pct = (mem.swap_used_bytes as f64 / total) * 100.0;
    let pressure_crit = matches!(mem.pressure_level, crate::memory::PressureLevel::Critical);
    let pressure_warn = matches!(mem.pressure_level, crate::memory::PressureLevel::Warning);

    let status = if pressure_crit || mem.used_pct >= 94.0 || swap_vs_ram_pct >= 50.0 {
        "CRIT"
    } else if pressure_warn || mem.used_pct >= 84.0 || swap_vs_ram_pct >= 25.0 {
        "WARN"
    } else {
        "OK"
    };
    let insight = if status == "CRIT" {
        format!("Critical memory pressure ({:.0}% used, swap {}) — risk of OOM kills and heavy paging.", mem.used_pct, format_bytes(mem.swap_used_bytes))
    } else if status == "WARN" {
        format!("Elevated RAM usage ({:.0}% used, {:.0}% reclaimable page cache) — monitor swap growth.", mem.used_pct, cached_pct)
    } else {
        format!("Healthy memory headroom ({} free + {} reclaimable page cache).", format_bytes(mem.free_bytes), format_bytes(mem.cached_files_bytes))
    };

    TriageCheck {
        step: 7,
        command: "free -m".into(),
        title: "Memory, Cache & Swap".into(),
        status: status.into(),
        headline: format!("{:.0}% used ({} / {}) · Swap {}", mem.used_pct, format_bytes(mem.used_bytes), format_bytes(mem.total_bytes), format_bytes(mem.swap_used_bytes)),
        metrics: vec![
            m("Used / Total", format!("{} / {} ({:.1}%)", format_bytes(mem.used_bytes), format_bytes(mem.total_bytes), mem.used_pct)),
            m("App / Wired", format!("{} / {}", format_bytes(mem.app_bytes), format_bytes(mem.wired_bytes))),
            m("Page Cache / Comp", format!("{} / {}", format_bytes(mem.cached_files_bytes), format_bytes(mem.compressed_bytes))),
            m("Swap Used / Total", format!("{} / {}", format_bytes(mem.swap_used_bytes), format_bytes(mem.swap_total_bytes))),
        ],
        insight,
        scope_note: None,
    }
}

// ---------------------------------------------------------------------------
// Step 8: sar -n DEV 1 — Interface Throughput, Packet Errors/Drops & VPN
// ---------------------------------------------------------------------------
fn check_8_sar_dev(snap: &TelemetrySnapshot) -> TriageCheck {
    let rx = snap.network.total_rx_bytes_per_sec;
    let tx = snap.network.total_tx_bytes_per_sec;
    let prim = snap.network.primary_interface.as_deref().unwrap_or("Auto");

    #[cfg(any(target_os = "linux", target_os = "android"))]
    let (errs, drops) = {
        let mut e = 0u64;
        let mut d = 0u64;
        if let Ok(txt) = std::fs::read_to_string("/proc/net/dev") {
            for line in txt.lines().skip(2) {
                if let Some((ifn, rest)) = line.split_once(':') {
                    if ifn.trim() == "lo" { continue; }
                    let cols: Vec<u64> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                    if cols.len() >= 12 {
                        e += cols[2] + cols[10];
                        d += cols[3] + cols[11];
                    }
                }
            }
        }
        (e, d)
    };

    #[cfg(any(target_os = "macos", target_os = "ios", target_os = "tvos", target_os = "visionos", target_os = "watchos"))]
    let (errs, drops) = {
        #[repr(C)]
        struct IfDataDarwin {
            ifi_type: u8,
            ifi_typelen: u8,
            ifi_physical: u8,
            ifi_addrlen: u8,
            ifi_hdrlen: u8,
            ifi_recvquota: u8,
            ifi_xmitquota: u8,
            ifi_unused1: u8,
            ifi_mtu: u32,
            ifi_metric: u32,
            ifi_baudrate: u32,
            ifi_ipackets: u32,
            ifi_ierrors: u32,
            ifi_opackets: u32,
            ifi_oerrors: u32,
            ifi_collisions: u32,
            ifi_ibytes: u32,
            ifi_obytes: u32,
            ifi_imcasts: u32,
            ifi_omcasts: u32,
            ifi_iqdrops: u32,
        }
        let mut e = 0u64;
        let mut d = 0u64;
        unsafe {
            let mut addrs: *mut libc::ifaddrs = std::ptr::null_mut();
            if libc::getifaddrs(&mut addrs) == 0 && !addrs.is_null() {
                let mut cur = addrs;
                while !cur.is_null() {
                    let ifa = &*cur;
                    if !ifa.ifa_name.is_null() && !ifa.ifa_addr.is_null() && !ifa.ifa_data.is_null() {
                        let name = std::ffi::CStr::from_ptr(ifa.ifa_name).to_string_lossy();
                        let is_real_nic = name.starts_with("en") || name.starts_with("pdp_ip");
                        let is_up = (ifa.ifa_flags as i32 & libc::IFF_UP) != 0;
                        if is_real_nic && is_up && (*ifa.ifa_addr).sa_family as i32 == libc::AF_LINK {
                            let data = &*(ifa.ifa_data as *const IfDataDarwin);
                            e += data.ifi_ierrors as u64 + data.ifi_oerrors as u64;
                            d += data.ifi_iqdrops as u64;
                        }
                    }
                    cur = ifa.ifa_next;
                }
                libc::freeifaddrs(addrs);
            }
        }
        (e, d)
    };

    #[cfg(not(any(target_os = "linux", target_os = "android", target_os = "macos", target_os = "ios", target_os = "tvos", target_os = "visionos", target_os = "watchos")))]
    let (errs, drops) = (0u64, 0u64);

    let vpn_str = if snap.network.vpn.active {
        format!(
            "ACTIVE ({} · {})",
            snap.network.vpn.protocol.as_deref().unwrap_or("VPN"),
            snap.network.vpn.interface.as_deref().unwrap_or("tun")
        )
    } else {
        "Off (Direct)".into()
    };

    let status = if errs > 500 || drops > 2000 {
        "CRIT"
    } else if errs > 0 || drops > 50 {
        "WARN"
    } else {
        "OK"
    };

    TriageCheck {
        step: 8,
        command: "sar -n DEV 1".into(),
        title: "Network NIC Throughput & Drops".into(),
        status: status.into(),
        headline: format!("{prim} · ↓{} ↑{} · {} err / {} drop", format_rate(rx), format_rate(tx), errs, drops),
        metrics: vec![
            m("Primary NIC", prim),
            m("Live RX / TX", format!("↓{} / ↑{}", format_rate(rx), format_rate(tx))),
            m("NIC Errors / Drops", format!("{errs} errors · {drops} drops")),
            m("VPN Tunnel", vpn_str),
        ],
        insight: if errs > 0 || drops > 50 {
            format!("Interface recorded {errs} errors and {drops} packet drops since boot — check Wi-Fi SNR, duplex, or ring buffer sizing.")
        } else {
            "Network interfaces are clean with low error/drop counts and healthy throughput headroom.".into()
        },
        scope_note: None,
    }
}

// ---------------------------------------------------------------------------
// Step 9: sar -n TCP,ETCP 1 — TCP Retransmits & Socket Health
// ---------------------------------------------------------------------------
#[allow(unused_mut)]
fn check_9_sar_tcp(snap: &TelemetrySnapshot) -> TriageCheck {
    let mut est = snap.network.sockets.tcp_established;
    let mut listen = snap.network.sockets.tcp_listen;
    let mut tw = snap.network.sockets.tcp_time_wait;
    let mut udp = snap.network.sockets.udp_sockets;
    let mut retrans_pct: Option<f64> = None;
    let mut retrans_total: Option<u64> = None;

    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        if let Ok(txt) = std::fs::read_to_string("/proc/net/snmp") {
            let lines: Vec<&str> = txt.lines().filter(|l| l.starts_with("Tcp:")).collect();
            if lines.len() >= 2 {
                let hdrs: Vec<&str> = lines[0].split_whitespace().collect();
                let vals: Vec<&str> = lines[1].split_whitespace().collect();
                let mut out_segs = 0u64;
                let mut ret_segs = 0u64;
                for (h, v) in hdrs.iter().zip(vals.iter()) {
                    if *h == "OutSegs" { out_segs = v.parse().unwrap_or(0); }
                    if *h == "RetransSegs" { ret_segs = v.parse().unwrap_or(0); }
                }
                retrans_total = Some(ret_segs);
                if out_segs > 0 {
                    retrans_pct = Some((ret_segs as f64 / out_segs as f64) * 100.0);
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        if est == 0 && listen == 0 {
            if let Ok(out) = std::process::Command::new("/usr/sbin/netstat")
                .args(["-an", "-p", "tcp"])
                .output()
            {
                let txt = String::from_utf8_lossy(&out.stdout);
                for line in txt.lines() {
                    if line.contains("ESTABLISHED") { est += 1; }
                    else if line.contains("LISTEN") { listen += 1; }
                    else if line.contains("TIME_WAIT") { tw += 1; }
                }
            }
            if let Ok(out) = std::process::Command::new("/usr/sbin/netstat")
                .args(["-an", "-p", "udp"])
                .output()
            {
                udp = String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .filter(|l| l.starts_with("udp"))
                    .count();
            }
        }
        if let Ok(out) = std::process::Command::new("/usr/sbin/netstat")
            .args(["-s", "-p", "tcp"])
            .output()
        {
            let txt = String::from_utf8_lossy(&out.stdout);
            let mut sent = 0u64;
            let mut ret = 0u64;
            for line in txt.lines() {
                let tr = line.trim();
                if tr.ends_with("packets sent") || tr.ends_with("packet sent") {
                    sent = tr.split_whitespace().next().and_then(|x| x.parse().ok()).unwrap_or(sent);
                } else if tr.contains("retransmitted") && tr.contains("data packet") {
                    ret = tr.split_whitespace().next().and_then(|x| x.parse().ok()).unwrap_or(ret);
                }
            }
            if sent > 0 {
                retrans_total = Some(ret);
                retrans_pct = Some((ret as f64 / sent as f64) * 100.0);
            }
        }
    }

    let status = if retrans_pct.map(|p| p >= 3.0).unwrap_or(false) || tw >= 1000 {
        "CRIT"
    } else if retrans_pct.map(|p| p >= 1.0).unwrap_or(false) || tw >= 300 {
        "WARN"
    } else if retrans_pct.is_none() && est == 0 && listen == 0 {
        "LIMITED"
    } else {
        "OK"
    };

    let mut metrics = vec![
        m("TCP Established / Listen", format!("{est} est · {listen} listen")),
        m("TIME_WAIT / UDP", format!("{tw} tw · {udp} udp")),
    ];
    if let (Some(rt), Some(rp)) = (retrans_total, retrans_pct) {
        metrics.push(m("TCP Retransmits", format!("{rt} ({rp:.2}%)")));
    } else {
        metrics.push(m("TCP Retransmits", "OS Restricted"));
    }
    if let Some(lat) = snap.network.ping.latency_ms {
        metrics.push(m("Ping Latency", format!("{lat:.1} ms")));
    }

    let headline = match retrans_pct {
        Some(rp) => format!("Retrans {rp:.2}% · {est} est · {listen} listen · {tw} tw"),
        None => format!("{est} est · {listen} listen · {tw} tw · {udp} udp"),
    };
    let insight = if retrans_pct.map(|p| p >= 1.0).unwrap_or(false) {
        format!("Elevated TCP retransmit rate ({:.2}%) indicates packet loss, Wi-Fi interference, or upstream congestion.", retrans_pct.unwrap_or(0.0))
    } else if status == "LIMITED" {
        "Kernel TCP SNMP counters are restricted in app sandbox; use Network → Tools → Ping Pro to measure live packet loss & jitter.".into()
    } else {
        "TCP connection table and retransmit ratio are clean — no socket exhaustion or heavy packet loss.".into()
    };

    TriageCheck {
        step: 9,
        command: "sar -n TCP,ETCP 1".into(),
        title: "TCP Retransmits & Sockets".into(),
        status: status.into(),
        headline,
        metrics,
        insight,
        scope_note: if status == "LIMITED" {
            Some("Kernel SNMP retransmit counters require non-sandboxed OS access.".into())
        } else {
            None
        },
    }
}

// ---------------------------------------------------------------------------
// Step 10: top — Synthesis, Primary Bottleneck & Actionable Next Steps
// ---------------------------------------------------------------------------
fn synthesize_step_10(
    snap: &TelemetrySnapshot,
    checks: &[TriageCheck],
) -> (String, u8, String, String, Vec<String>, TriageCheck) {
    let mut score: i32 = 100;
    let mut crits: Vec<&TriageCheck> = Vec::new();
    let mut warns: Vec<&TriageCheck> = Vec::new();
    let mut limited_cnt = 0usize;

    for c in checks {
        match c.status.as_str() {
            "CRIT" => {
                score -= 22;
                crits.push(c);
            }
            "WARN" => {
                score -= 10;
                warns.push(c);
            }
            "LIMITED" => {
                limited_cnt += 1;
            }
            _ => {}
        }
    }
    let health_score = score.clamp(5, 100) as u8;
    let overall_status = if !crits.is_empty() || health_score < 60 {
        "Critical".to_string()
    } else if !warns.is_empty() || health_score < 85 {
        "Elevated".to_string()
    } else {
        "Healthy".to_string()
    };

    let primary_bottleneck = if let Some(first) = crits.first().or_else(|| warns.first()) {
        format!("{} ({})", first.title, first.command)
    } else {
        "None — Balanced".to_string()
    };

    let mut next_actions: Vec<String> = Vec::new();
    for c in crits.iter().chain(warns.iter()).take(3) {
        next_actions.push(format!("Step {} ({}): {}", c.step, c.command, c.insight));
    }
    if next_actions.is_empty() {
        next_actions.push("All USE checks (Utilization, Saturation, Errors) are nominal — no immediate intervention required.".into());
        next_actions.push("Use Network → Traffic (Hosts Sankey) or Disk → File Locks for deep on-demand inspection.".into());
    }

    let summary = if crits.is_empty() && warns.is_empty() {
        format!(
            "First-5-Minutes triage clear ({health_score}/100): CPU {:.0}%, RAM {:.0}%, {} checks OK ({limited_cnt} sandbox-scoped).",
            snap.cpu.total_pct,
            snap.memory.used_pct,
            checks.len().saturating_sub(limited_cnt)
        )
    } else {
        format!(
            "{} critical and {} warning finding(s) ({health_score}/100) — primary bottleneck: {primary_bottleneck}.",
            crits.len(),
            warns.len()
        )
    };

    let step10_status = if !crits.is_empty() {
        "CRIT"
    } else if !warns.is_empty() {
        "WARN"
    } else {
        "OK"
    };
    let c10 = TriageCheck {
        step: 10,
        command: "top".into(),
        title: "Overview & Root-Cause Verdict".into(),
        status: step10_status.into(),
        headline: format!("{overall_status} ({health_score}/100) · {primary_bottleneck}"),
        metrics: vec![
            m("Triage Score", format!("{health_score} / 100 ({overall_status})")),
            m("Findings", format!("{} CRIT · {} WARN · {} OK", crits.len(), warns.len(), checks.len().saturating_sub(crits.len() + warns.len() + limited_cnt))),
            m("Primary Bottleneck", primary_bottleneck.clone()),
            m("CPU / RAM", format!("{:.0}% CPU · {:.0}% RAM", snap.cpu.total_pct, snap.memory.used_pct)),
        ],
        insight: summary.clone(),
        scope_note: None,
    };

    (overall_status, health_score, primary_bottleneck, summary, next_actions, c10)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TelemetryCollector;

    #[test]
    fn runs_all_10_netflix_first_five_minutes_checks() {
        let mut c = TelemetryCollector::new(8);
        let snap = c.sample();
        let rep = run_first_five_minutes(&snap);
        assert_eq!(rep.checks.len(), 10);
        for (idx, chk) in rep.checks.iter().enumerate() {
            assert_eq!(chk.step as usize, idx + 1);
            assert!(!chk.command.is_empty());
            assert!(!chk.headline.is_empty());
            assert!(matches!(chk.status.as_str(), "OK" | "WARN" | "CRIT" | "LIMITED"));
        }
        assert_eq!(rep.checks[0].command, "uptime");
        assert_eq!(rep.checks[1].command, "dmesg | tail");
        assert_eq!(rep.checks[2].command, "vmstat 1");
        assert_eq!(rep.checks[3].command, "mpstat -P ALL 1");
        assert_eq!(rep.checks[4].command, "pidstat 1");
        assert_eq!(rep.checks[5].command, "iostat -xz 1");
        assert_eq!(rep.checks[6].command, "free -m");
        assert_eq!(rep.checks[7].command, "sar -n DEV 1");
        assert_eq!(rep.checks[8].command, "sar -n TCP,ETCP 1");
        assert_eq!(rep.checks[9].command, "top");
        assert!((5..=100).contains(&rep.health_score));
        assert!(!rep.next_actions.is_empty());
    }
}
