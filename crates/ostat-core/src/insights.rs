use serde::{Deserialize, Serialize};

use crate::format::{format_bytes, format_rate};
use crate::memory::PressureLevel;
use crate::TelemetrySnapshot;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum InsightSeverity {
    Info,
    Watch,
    Warning,
    Critical,
}

impl Default for InsightSeverity {
    fn default() -> Self {
        Self::Info
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InsightItem {
    pub severity: InsightSeverity,
    pub category: String,
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SystemInsights {
    /// 0–100 composite system health score (100 = completely healthy & balanced).
    pub health_score: u8,
    /// Human-readable health grade: "Optimal", "Good", "Elevated", "Strained", "Critical".
    pub grade: String,
    /// Dominant system bottleneck ("Balanced", "CPU Compute", "Memory Pressure", "Thermal", etc.).
    pub bottleneck: String,
    /// Crisp one-line live diagnostic summary.
    pub summary: String,
    /// Prioritized actionable findings (highest severity first).
    pub findings: Vec<InsightItem>,
}

/// Evaluates a full telemetry snapshot and produces an actionable, cross-platform
/// System Health Score, bottleneck diagnosis, and prioritized findings list.
pub fn analyze_snapshot(snap: &TelemetrySnapshot) -> SystemInsights {
    let mut penalties: Vec<(i32, &'static str)> = Vec::new();
    let mut findings: Vec<InsightItem> = Vec::new();

    // 1. CPU & Scheduler Saturation
    let cores = snap.cpu.logical_cores.max(1) as f64;
    let load_ratio = snap.cpu.load_1m / cores;
    let top_cpu = snap.processes.top_cpu.first();
    if snap.cpu.total_pct >= 90.0 || load_ratio >= 1.8 {
        let pen = if snap.cpu.total_pct >= 95.0 { 28 } else { 20 };
        penalties.push((pen, "CPU Compute"));
        let culprit = top_cpu
            .filter(|p| p.cpu_pct >= 10.0)
            .map(|p| format!(" — top: {} ({:.0}%)", p.name, p.cpu_pct))
            .unwrap_or_default();
        findings.push(InsightItem {
            severity: if snap.cpu.total_pct >= 95.0 {
                InsightSeverity::Critical
            } else {
                InsightSeverity::Warning
            },
            category: "CPU".into(),
            title: format!("CPU Saturated ({:.0}%)", snap.cpu.total_pct),
            detail: format!(
                "User {:.0}% · Sys {:.0}% · Load {:.2} across {} cores{}",
                snap.cpu.user_pct, snap.cpu.system_pct, snap.cpu.load_1m, snap.cpu.logical_cores, culprit
            ),
        });
    } else if snap.cpu.total_pct >= 70.0 || load_ratio >= 1.1 {
        penalties.push((10, "CPU Compute"));
        let culprit = top_cpu
            .filter(|p| p.cpu_pct >= 10.0)
            .map(|p| format!(" · {} ({:.0}%)", p.name, p.cpu_pct))
            .unwrap_or_default();
        findings.push(InsightItem {
            severity: InsightSeverity::Watch,
            category: "CPU".into(),
            title: format!("Elevated CPU Activity ({:.0}%)", snap.cpu.total_pct),
            detail: format!("Load {:.2} / {} cores{}", snap.cpu.load_1m, snap.cpu.logical_cores, culprit),
        });
    }

    // 2. Memory Pressure & Swap Activity
    let mem = &snap.memory;
    let top_mem = snap.processes.top_memory.first();
    let swap_gb = mem.swap_used_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    if mem.pressure_level == PressureLevel::Critical || mem.pressure_pct >= 85.0 {
        penalties.push((26, "Memory Pressure"));
        let culprit = top_mem
            .filter(|p| p.memory_bytes > 0)
            .map(|p| format!(" · top: {} ({})", p.name, format_bytes(p.memory_bytes)))
            .unwrap_or_default();
        let swap_str = if swap_gb >= 0.25 {
            format!(" · {:.1} GB swap", swap_gb)
        } else {
            String::new()
        };
        findings.push(InsightItem {
            severity: InsightSeverity::Critical,
            category: "Memory".into(),
            title: format!("High Memory Pressure ({:.0}%)", mem.pressure_pct.max(mem.used_pct)),
            detail: format!(
                "{} / {} used{}{}",
                format_bytes(mem.used_bytes),
                format_bytes(mem.total_bytes),
                swap_str,
                culprit
            ),
        });
    } else if mem.pressure_level == PressureLevel::Warning || mem.pressure_pct >= 70.0 || swap_gb >= 4.0 {
        penalties.push((13, "Memory Pressure"));
        let culprit = top_mem
            .filter(|p| p.memory_bytes > 0)
            .map(|p| format!(" · top: {} ({})", p.name, format_bytes(p.memory_bytes)))
            .unwrap_or_default();
        let swap_note = if swap_gb >= 0.05 {
            format!(" · {:.1} GB swap", swap_gb)
        } else {
            String::new()
        };
        findings.push(InsightItem {
            severity: InsightSeverity::Warning,
            category: "Memory".into(),
            title: format!("Memory Pressure Rising ({:.0}%)", mem.pressure_pct.max(mem.used_pct)),
            detail: format!(
                "{} free{}{}",
                format_bytes(mem.free_bytes),
                swap_note,
                culprit
            ),
        });
    }

    // 3. Thermal Headroom & Fan Acoustics
    let max_temp = snap
        .sensors
        .cpu_temp_c
        .into_iter()
        .chain(snap.sensors.gpu_temp_c)
        .fold(None::<f64>, |acc, v| Some(acc.map_or(v, |a| a.max(v))));
    if let Some(tc) = max_temp {
        let fan_note = snap
            .sensors
            .fans
            .first()
            .map(|f| format!(" · Fan {:.0} RPM ({:.0}%)", f.actual_rpm, f.speed_pct()))
            .unwrap_or_default();
        if tc >= 95.0 {
            penalties.push((24, "Thermal Headroom"));
            findings.push(InsightItem {
                severity: InsightSeverity::Critical,
                category: "Thermal".into(),
                title: format!("Thermal Throttling Risk ({:.0}°C)", tc),
                detail: format!("Die near thermal limit{}", fan_note),
            });
        } else if tc >= 82.0 {
            penalties.push((11, "Thermal Headroom"));
            findings.push(InsightItem {
                severity: InsightSeverity::Watch,
                category: "Thermal".into(),
                title: format!("Running Warm ({:.0}°C)", tc),
                detail: format!("Sustained thermal load{}", fan_note),
            });
        }
    }

    // 4. Storage Capacity & Disk I/O Latency (skip immutable read-only OS/Android partitions)
    let is_immutable_os_vol = |v: &crate::disks::DiskVolume| -> bool {
        let fs = v.fs_type.to_ascii_lowercase();
        let mp = v.mount_point.as_str();
        matches!(fs.as_str(), "erofs" | "squashfs" | "iso9660" | "cramfs")
            || mp.starts_with("/product")
            || mp.starts_with("/vendor")
            || mp.starts_with("/system")
            || mp.starts_with("/odm")
            || mp.starts_with("/apex")
            || mp.starts_with("/snap")
            || mp.starts_with("/boot")
            || v.name.eq_ignore_ascii_case("recovery")
    };
    if let Some(fullest) = snap
        .disks
        .volumes
        .iter()
        .filter(|v| !v.is_network && !is_immutable_os_vol(v) && v.total_bytes >= 1_000_000_000)
        .max_by(|a, b| a.used_pct.total_cmp(&b.used_pct))
    {
        if fullest.used_pct >= 93.0 {
            penalties.push((18, "Disk Capacity"));
            findings.push(InsightItem {
                severity: InsightSeverity::Critical,
                category: "Disk".into(),
                title: format!("{} Nearly Full ({:.0}%)", fullest.name, fullest.used_pct),
                detail: format!("Only {} free of {}", format_bytes(fullest.free_bytes), format_bytes(fullest.total_bytes)),
            });
        } else if fullest.used_pct >= 85.0 {
            penalties.push((8, "Disk Capacity"));
            findings.push(InsightItem {
                severity: InsightSeverity::Watch,
                category: "Disk".into(),
                title: format!("{} Low Free Space ({:.0}%)", fullest.name, fullest.used_pct),
                detail: format!("{} available", format_bytes(fullest.free_bytes)),
            });
        }
    }
    let io_total = snap.disks.activity.read_bytes_per_sec + snap.disks.activity.write_bytes_per_sec;
    let max_lat = snap
        .disks
        .activity
        .read_latency_ms
        .max(snap.disks.activity.write_latency_ms);
    if max_lat >= 25.0 || io_total >= 400.0 * 1024.0 * 1024.0 {
        penalties.push((8, "Disk I/O"));
        let culprit = snap
            .processes
            .top_disk
            .first()
            .filter(|p| p.disk_read_bytes_per_sec + p.disk_write_bytes_per_sec > 1024.0 * 1024.0)
            .map(|p| {
                format!(
                    " · top: {} ({})",
                    p.name,
                    format_rate(p.disk_read_bytes_per_sec + p.disk_write_bytes_per_sec)
                )
            })
            .unwrap_or_default();
        findings.push(InsightItem {
            severity: InsightSeverity::Watch,
            category: "Disk".into(),
            title: format!("Heavy Storage I/O ({})", format_rate(io_total)),
            detail: format!(
                "IOPS R:{:.0} W:{:.0} · Lat {:.1}ms{}",
                snap.disks.activity.read_iops, snap.disks.activity.write_iops, max_lat, culprit
            ),
        });
    }

    // 5. Network Latency, Jitter & Wi-Fi Link Quality
    if let Some(ms) = snap.network.ping.latency_ms {
        let jitter = snap.network.ping.jitter_ms.unwrap_or(0.0);
        if ms >= 150.0 || jitter >= 40.0 {
            penalties.push((12, "Network Latency"));
            findings.push(InsightItem {
                severity: InsightSeverity::Warning,
                category: "Network".into(),
                title: format!("High Network Latency ({:.0} ms)", ms),
                detail: format!("Jitter {:.1} ms to {}", jitter, snap.network.ping.host),
            });
        } else if ms >= 80.0 || jitter >= 20.0 {
            penalties.push((5, "Network Latency"));
            findings.push(InsightItem {
                severity: InsightSeverity::Watch,
                category: "Network".into(),
                title: format!("Elevated Ping ({:.0} ms)", ms),
                detail: format!("Jitter {:.1} ms to {}", jitter, snap.network.ping.host),
            });
        }
    }
    if let Some(rssi) = snap.network.wifi.rssi_dbm {
        if rssi <= -78 {
            penalties.push((6, "Wi-Fi Signal"));
            findings.push(InsightItem {
                severity: InsightSeverity::Watch,
                category: "Network".into(),
                title: format!("Weak Wi-Fi Signal ({} dBm)", rssi),
                detail: format!(
                    "{} · move closer to AP for lower retries",
                    snap.network.wifi.ssid.as_deref().unwrap_or("Wi-Fi")
                ),
            });
        }
    }

    // 6. Battery Health, Charge & Power Draw
    if snap.battery.present {
        if !snap.battery.external_connected && snap.battery.percentage <= 15.0 {
            penalties.push((16, "Battery Level"));
            findings.push(InsightItem {
                severity: InsightSeverity::Warning,
                category: "Power".into(),
                title: format!("Battery Low ({:.0}%)", snap.battery.percentage),
                detail: snap
                    .battery
                    .time_remaining_mins
                    .filter(|&m| m > 0)
                    .map(|m| format!("~{}h {}m remaining", m / 60, m % 60))
                    .unwrap_or_else(|| "Connect power adapter soon".into()),
            });
        }
        if let Some(health) = snap.battery.health_pct {
            if health < 80.0 {
                penalties.push((8, "Battery Health"));
                let cyc = snap
                    .battery
                    .cycle_count
                    .map(|c| format!(" after {} cycles", c))
                    .unwrap_or_default();
                findings.push(InsightItem {
                    severity: InsightSeverity::Watch,
                    category: "Power".into(),
                    title: format!("Battery Wear ({:.0}% Health)", health),
                    detail: format!("Capacity reduced below 80%{}", cyc),
                });
            }
        }
    }

    // Compute final score, grade, and dominant bottleneck
    let total_penalty: i32 = penalties.iter().map(|(p, _)| *p).sum();
    let health_score = (100 - total_penalty).clamp(5, 100) as u8;
    let grade = match health_score {
        90..=100 => "Optimal",
        75..=89 => "Good",
        58..=74 => "Elevated",
        38..=57 => "Strained",
        _ => "Critical",
    }
    .to_string();

    let bottleneck = penalties
        .iter()
        .max_by_key(|(p, _)| *p)
        .map(|(_, name)| (*name).to_string())
        .unwrap_or_else(|| "Balanced".to_string());

    // Sort highest severity first
    findings.sort_by(|a, b| b.severity.cmp(&a.severity));

    // Always include helpful positive telemetry insights when the system is healthy
    if findings.is_empty() {
        let thermal_str = max_temp
            .map(|t| format!("{:.0}°C", t))
            .unwrap_or_else(|| "Nominal".into());
        findings.push(InsightItem {
            severity: InsightSeverity::Info,
            category: "System".into(),
            title: "All Subsystems Balanced".into(),
            detail: format!(
                "CPU {:.0}% · Mem {:.0}% · Thermal {}",
                snap.cpu.total_pct, snap.memory.used_pct, thermal_str
            ),
        });
        if let Some(p) = snap.processes.top_cpu.first().filter(|p| p.cpu_pct >= 2.0) {
            findings.push(InsightItem {
                severity: InsightSeverity::Info,
                category: "Activity".into(),
                title: format!("Most Active: {}", p.name),
                detail: format!("{:.1}% CPU · {}", p.cpu_pct, format_bytes(p.memory_bytes)),
            });
        }
        if let Some(w) = snap.sensors.total_power_watts.filter(|&w| w > 0.5) {
            findings.push(InsightItem {
                severity: InsightSeverity::Info,
                category: "Power".into(),
                title: format!("System Draw {:.1} W", w),
                detail: format!(
                    "Load {:.2} · {} processes / {} threads",
                    snap.cpu.load_1m, snap.processes.total_processes, snap.processes.total_threads
                ),
            });
        }
    }
    findings.truncate(5);

    let summary = if bottleneck == "Balanced" {
        format!(
            "{} ({}/100) · CPU {:.0}% · Mem {:.0}%",
            grade, health_score, snap.cpu.total_pct, snap.memory.used_pct
        )
    } else {
        format!(
            "{} ({}/100) · Primary constraint: {}",
            grade, health_score, bottleneck
        )
    };

    SystemInsights {
        health_score,
        grade,
        bottleneck,
        summary,
        findings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::astronomy::AstronomyInfo;
    use crate::battery::BatteryStats;
    use crate::cpu::CpuStats;
    use crate::disks::{DiskStats, DiskVolume};
    use crate::gpu::GpuStats;
    use crate::memory::MemoryStats;
    use crate::network::{NetworkStats, PingStats};
    use crate::processes::{ProcessEntry, ProcessStats};
    use crate::sensors::SensorStats;
    use crate::weather::WeatherStats;
    use chrono::Utc;

    fn base_snap() -> TelemetrySnapshot {
        TelemetrySnapshot {
            timestamp: Utc::now(),
            cpu: CpuStats {
                logical_cores: 8,
                total_pct: 18.0,
                user_pct: 12.0,
                system_pct: 6.0,
                load_1m: 1.4,
                ..Default::default()
            },
            gpu: GpuStats::default(),
            memory: MemoryStats {
                total_bytes: 32 * 1024 * 1024 * 1024,
                used_bytes: 12 * 1024 * 1024 * 1024,
                free_bytes: 20 * 1024 * 1024 * 1024,
                used_pct: 37.5,
                pressure_pct: 32.0,
                pressure_level: PressureLevel::Normal,
                ..Default::default()
            },
            disks: DiskStats {
                volumes: vec![DiskVolume {
                    name: "Macintosh HD".into(),
                    total_bytes: 1_000_000_000_000,
                    used_bytes: 400_000_000_000,
                    free_bytes: 600_000_000_000,
                    used_pct: 40.0,
                    ..Default::default()
                }],
                ..Default::default()
            },
            network: NetworkStats {
                ping: PingStats {
                    host: "1.1.1.1".into(),
                    latency_ms: Some(14.0),
                    jitter_ms: Some(1.2),
                    reachable: true,
                    history_ms: vec![14.0, 15.2],
                },
                ..Default::default()
            },
            sensors: SensorStats {
                cpu_temp_c: Some(48.0),
                total_power_watts: Some(18.5),
                ..Default::default()
            },
            battery: BatteryStats::default(),
            bluetooth: Vec::new(),
            weather: WeatherStats::default(),
            astronomy: AstronomyInfo::default(),
            processes: ProcessStats {
                total_processes: 220,
                total_threads: 1400,
                ..Default::default()
            },
            insights: SystemInsights::default(),
        }
    }

    #[test]
    fn healthy_system_scores_optimal() {
        let snap = base_snap();
        let ins = analyze_snapshot(&snap);
        assert_eq!(ins.health_score, 100);
        assert_eq!(ins.grade, "Optimal");
        assert_eq!(ins.bottleneck, "Balanced");
        assert!(!ins.findings.is_empty());
    }

    #[test]
    fn detects_cpu_and_memory_bottlenecks_with_culprits() {
        let mut snap = base_snap();
        snap.cpu.total_pct = 96.0;
        snap.memory.pressure_level = PressureLevel::Critical;
        snap.memory.pressure_pct = 91.0;
        snap.sensors.cpu_temp_c = Some(97.0);
        snap.processes.top_cpu.push(ProcessEntry {
            pid: 42,
            name: "clangd".into(),
            cpu_pct: 280.0,
            memory_bytes: 4 * 1024 * 1024 * 1024,
            ..Default::default()
        });
        snap.processes.top_memory = snap.processes.top_cpu.clone();
        let ins = analyze_snapshot(&snap);
        assert!(ins.health_score < 40);
        assert_eq!(ins.grade, "Critical");
        assert!(ins.findings.iter().any(|f| f.detail.contains("clangd")));
        assert!(ins.findings.iter().any(|f| f.category == "Thermal"));
    }
}
