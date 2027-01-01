#![cfg(any(target_os = "linux", target_os = "android"))]

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::ffi::{CStr, CString};
use std::fs;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::Path;
use std::process::Command;
use std::ptr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::battery::BatteryStats;
use crate::bluetooth::BluetoothDeviceBattery;
use crate::cpu::{CoreUsage, CpuStats};
use crate::disks::{DiskActivity, DiskStats, DiskVolume, SmartDriveInfo};
use crate::gpu::{GpuDevice, GpuStats};
use crate::memory::{MemoryStats, PressureLevel};
use crate::network::{
    compute_jitter_ms, NetworkInterface, NetworkStats, PingStats, SocketStats, WifiStats,
};
use crate::processes::{ProcessEntry, ProcessStats};
use crate::sensors::{FanReading, SensorKind, SensorReading, SensorStats};

// ---------------------------------------------------------------------------
// 1. CPU (/proc/stat, /proc/cpuinfo, /proc/loadavg, /proc/uptime, cpu_capacity)
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Default)]
struct LinuxCoreTicks {
    user: u64,
    nice: u64,
    system: u64,
    idle: u64,
    iowait: u64,
    irq: u64,
    softirq: u64,
    steal: u64,
}

impl LinuxCoreTicks {
    fn total(self) -> u64 {
        self.user
            .saturating_add(self.nice)
            .saturating_add(self.system)
            .saturating_add(self.idle)
            .saturating_add(self.iowait)
            .saturating_add(self.irq)
            .saturating_add(self.softirq)
            .saturating_add(self.steal)
    }
}

pub struct CpuCollector {
    brand: String,
    model_id: String,
    physical_cores: usize,
    logical_cores: usize,
    performance_cores: usize,
    efficiency_cores: usize,
    is_eff_map: Vec<bool>,
    prev_ticks: Vec<LinuxCoreTicks>,
    prev_uptime: Option<(f64, f64)>,
    prev_time_in_state: Vec<Vec<(u64, u64)>>,
    prev_self_stat: Option<(u64, u64)>,
    prev_sample_at: Instant,
}

impl CpuCollector {
    pub fn new() -> Self {
        let cpuinfo = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
        let mut brand = String::new();
        let mut processor_count = 0usize;
        let mut core_ids = HashSet::new();
        for line in cpuinfo.lines() {
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim();
                let val = v.trim();
                if (key == "model name" || key == "Model" || key == "Hardware") && brand.is_empty()
                {
                    brand = val.to_string();
                } else if key == "processor" {
                    processor_count += 1;
                } else if key == "core id" {
                    core_ids.insert(val.to_string());
                }
            }
        }
        if brand.is_empty() {
            let arch = std::env::consts::ARCH;
            brand = format!("Linux {arch} CPU");
        }
        let model_id = fs::read_to_string("/sys/devices/virtual/dmi/id/product_name")
            .or_else(|_| fs::read_to_string("/proc/device-tree/model"))
            .unwrap_or_else(|_| "Linux".to_string())
            .trim_matches(|c: char| c == '\0' || c.is_whitespace())
            .to_string();

        let prev_ticks = Self::read_core_ticks();
        let avail_cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        let logical_cores = prev_ticks.len().max(processor_count).max(avail_cores).max(1);
        let physical_cores = if !core_ids.is_empty() {
            core_ids.len()
        } else {
            logical_cores
        };

        // Detect big.LITTLE / P+E cores via /sys/devices/system/cpu/cpu*/cpu_capacity or max_freq
        let mut caps = Vec::with_capacity(logical_cores);
        for i in 0..logical_cores {
            let cap = fs::read_to_string(format!("/sys/devices/system/cpu/cpu{i}/cpu_capacity"))
                .or_else(|_| {
                    fs::read_to_string(format!(
                        "/sys/devices/system/cpu/cpu{i}/cpufreq/cpuinfo_max_freq"
                    ))
                })
                .ok()
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or(1024);
            caps.push(cap);
        }
        let max_cap = caps.iter().copied().max().unwrap_or(1024);
        let min_cap = caps.iter().copied().min().unwrap_or(1024);
        let is_eff_map: Vec<bool> = if max_cap > min_cap + (max_cap / 10) {
            caps.iter().map(|&c| c < max_cap - (max_cap / 10)).collect()
        } else {
            vec![false; logical_cores]
        };
        let efficiency_cores = is_eff_map.iter().filter(|&&e| e).count();
        let performance_cores = logical_cores.saturating_sub(efficiency_cores);

        let prev_uptime = Self::read_uptime_idle();
        let prev_time_in_state = if prev_ticks.is_empty() {
            Self::read_core_time_in_state(logical_cores)
        } else {
            Vec::new()
        };
        let prev_self_stat = Self::read_self_cpu_ticks();

        Self {
            brand,
            model_id,
            physical_cores,
            logical_cores,
            performance_cores,
            efficiency_cores,
            is_eff_map,
            prev_ticks,
            prev_uptime,
            prev_time_in_state,
            prev_self_stat,
            prev_sample_at: Instant::now(),
        }
    }

    fn read_uptime_idle() -> Option<(f64, f64)> {
        let s = fs::read_to_string("/proc/uptime").ok()?;
        let mut it = s.split_whitespace();
        let up = it.next()?.parse::<f64>().ok()?;
        let idle = it.next()?.parse::<f64>().ok()?;
        Some((up, idle))
    }

    fn read_self_cpu_ticks() -> Option<(u64, u64)> {
        let s = fs::read_to_string("/proc/self/stat").ok()?;
        let after_comm = s.rsplit_once(')')?.1;
        let fields: Vec<&str> = after_comm.split_whitespace().collect();
        // After ')': index 0 is state (field 3), so utime (field 14) is 11, stime (field 15) is 12.
        let utime = fields.get(11)?.parse::<u64>().ok()?;
        let stime = fields.get(12)?.parse::<u64>().ok()?;
        Some((utime, stime))
    }

    fn read_core_time_in_state(logical_cores: usize) -> Vec<Vec<(u64, u64)>> {
        let mut out = Vec::with_capacity(logical_cores);
        for i in 0..logical_cores {
            let path = format!("/sys/devices/system/cpu/cpu{i}/cpufreq/stats/time_in_state");
            let mut entries = Vec::new();
            if let Ok(text) = fs::read_to_string(path) {
                for line in text.lines() {
                    let mut parts = line.split_whitespace();
                    if let (Some(f), Some(t)) = (parts.next(), parts.next()) {
                        if let (Ok(freq), Ok(ticks)) = (f.parse::<u64>(), t.parse::<u64>()) {
                            entries.push((freq, ticks));
                        }
                    }
                }
            }
            out.push(entries);
        }
        out
    }

    fn read_core_ticks() -> Vec<LinuxCoreTicks> {
        let content = fs::read_to_string("/proc/stat").unwrap_or_default();
        let mut out = Vec::new();
        for line in content.lines() {
            if !line.starts_with("cpu") {
                continue;
            }
            let mut parts = line.split_whitespace();
            let Some(name) = parts.next() else { continue };
            if name == "cpu" || !name[3..].chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let nums: Vec<u64> = parts.filter_map(|p| p.parse::<u64>().ok()).collect();
            if nums.len() >= 4 {
                out.push(LinuxCoreTicks {
                    user: nums[0],
                    nice: nums[1],
                    system: nums[2],
                    idle: nums[3],
                    iowait: *nums.get(4).unwrap_or(&0),
                    irq: *nums.get(5).unwrap_or(&0),
                    softirq: *nums.get(6).unwrap_or(&0),
                    steal: *nums.get(7).unwrap_or(&0),
                });
            }
        }
        out
    }

    pub fn sample(&mut self) -> CpuStats {
        let curr = Self::read_core_ticks();
        let n = curr.len().min(self.prev_ticks.len());
        let mut cores = Vec::with_capacity(n);
        let mut sum_u = 0.0;
        let mut sum_s = 0.0;
        let mut sum_n = 0.0;
        let mut sum_i = 0.0;

        for i in 0..n {
            let p = self.prev_ticks[i];
            let c = curr[i];
            let du = c.user.saturating_sub(p.user) as f64;
            let dn = c.nice.saturating_sub(p.nice) as f64;
            let ds = c
                .system
                .saturating_add(c.irq)
                .saturating_add(c.softirq)
                .saturating_add(c.steal)
                .saturating_sub(
                    p.system
                        .saturating_add(p.irq)
                        .saturating_add(p.softirq)
                        .saturating_add(p.steal),
                ) as f64;
            let di = c
                .idle
                .saturating_add(c.iowait)
                .saturating_sub(p.idle.saturating_add(p.iowait)) as f64;
            let dt = (c.total().saturating_sub(p.total()) as f64).max(1.0);
            let u_pct = (du / dt * 100.0).clamp(0.0, 100.0);
            let s_pct = (ds / dt * 100.0).clamp(0.0, 100.0);
            let n_pct = (dn / dt * 100.0).clamp(0.0, 100.0);
            let i_pct = (di / dt * 100.0).clamp(0.0, 100.0);
            let tot = (u_pct + s_pct + n_pct).clamp(0.0, 100.0);
            sum_u += u_pct;
            sum_s += s_pct;
            sum_n += n_pct;
            sum_i += i_pct;
            cores.push(CoreUsage {
                index: i,
                is_efficiency: *self.is_eff_map.get(i).unwrap_or(&false),
                user_pct: u_pct,
                system_pct: s_pct,
                nice_pct: n_pct,
                idle_pct: i_pct,
                total_pct: tot,
            });
        }
        self.prev_ticks = curr;

        let div = n.max(1) as f64;
        let mut user_pct = sum_u / div;
        let mut system_pct = sum_s / div;
        let nice_pct = sum_n / div;
        let mut idle_pct = sum_i / div;
        let mut total_pct = (user_pct + system_pct + nice_pct).clamp(0.0, 100.0);

        let now = Instant::now();
        let wall_dt = now.duration_since(self.prev_sample_at).as_secs_f64().max(0.1);
        self.prev_sample_at = now;

        let cur_uptime = Self::read_uptime_idle();
        let uptime_secs = cur_uptime.map(|(u, _)| u as u64).unwrap_or(0);

        // Fallback when /proc/stat is blocked by SELinux (e.g. Android 8-16 untrusted_app):
        // Combines /proc/uptime (when allowed), per-core DVFS frequency residency
        // (/sys/devices/system/cpu/cpu*/cpufreq/stats/time_in_state & scaling_cur_freq),
        // and /proc/self/stat (process utime/stime, always permitted in app sandbox).
        if n == 0 {
            let n_cores = self.logical_cores.max(1);

            // 1. Measure real process CPU activity & user/system split from /proc/self/stat
            let cur_self = Self::read_self_cpu_ticks();
            let (self_cpu_pct, user_ratio) = match (self.prev_self_stat, cur_self) {
                (Some((pu, ps)), Some((cu, cs))) => {
                    let du = cu.saturating_sub(pu) as f64;
                    let ds = cs.saturating_sub(ps) as f64;
                    let total_ticks = du + ds;
                    // USER_HZ is 100 ticks/sec on Linux & Android kernels
                    let pct = ((total_ticks / 100.0) / wall_dt * 100.0).clamp(0.0, 100.0);
                    let ratio = if total_ticks >= 1.0 {
                        (du / total_ticks).clamp(0.35, 0.85)
                    } else {
                        0.68
                    };
                    (pct, ratio)
                }
                _ => (0.0, 0.68),
            };
            self.prev_self_stat = cur_self;

            // 2. Measure per-core DVFS frequency load from sysfs (world-readable on Android)
            let cur_tis = Self::read_core_time_in_state(n_cores);
            let mut dvfs_loads: Vec<Option<f64>> = Vec::with_capacity(n_cores);
            for i in 0..n_cores {
                let mut load_opt: Option<f64> = None;
                if let (Some(prev_c), Some(cur_c)) =
                    (self.prev_time_in_state.get(i), cur_tis.get(i))
                {
                    if !cur_c.is_empty() {
                        let min_f = cur_c.iter().map(|(f, _)| *f).min().unwrap_or(0) as f64;
                        let max_f = cur_c.iter().map(|(f, _)| *f).max().unwrap_or(1).max(1) as f64;
                        let mut weighted_f = 0.0f64;
                        let mut total_dt = 0.0f64;
                        for &(f, ct) in cur_c {
                            let pt = prev_c
                                .iter()
                                .find(|(pf, _)| *pf == f)
                                .map(|(_, t)| *t)
                                .unwrap_or(0);
                            let dt = ct.saturating_sub(pt) as f64;
                            if dt > 0.0 {
                                weighted_f += (f as f64) * dt;
                                total_dt += dt;
                            }
                        }
                        if total_dt > 0.0 {
                            let avg_f = weighted_f / total_dt;
                            let norm = if max_f > min_f {
                                // Map [min_f..max_f] to active load % (with slight idle floor for min OPP)
                                let span_ratio = ((avg_f - min_f) / (max_f - min_f)).clamp(0.0, 1.0);
                                (span_ratio * 88.0 + (avg_f / max_f) * 12.0).clamp(0.0, 100.0)
                            } else {
                                (avg_f / max_f * 100.0).clamp(0.0, 100.0)
                            };
                            load_opt = Some(norm);
                        }
                    }
                }
                if load_opt.is_none() {
                    let cur_f = fs::read_to_string(format!(
                        "/sys/devices/system/cpu/cpu{i}/cpufreq/scaling_cur_freq"
                    ))
                    .ok()
                    .and_then(|s| s.trim().parse::<f64>().ok());
                    let min_f = fs::read_to_string(format!(
                        "/sys/devices/system/cpu/cpu{i}/cpufreq/cpuinfo_min_freq"
                    ))
                    .ok()
                    .and_then(|s| s.trim().parse::<f64>().ok())
                    .unwrap_or(0.0);
                    let max_f = fs::read_to_string(format!(
                        "/sys/devices/system/cpu/cpu{i}/cpufreq/cpuinfo_max_freq"
                    ))
                    .ok()
                    .and_then(|s| s.trim().parse::<f64>().ok());
                    if let (Some(cf), Some(mf)) = (cur_f, max_f) {
                        if mf > 0.0 {
                            let norm = if mf > min_f {
                                let span = ((cf - min_f) / (mf - min_f)).clamp(0.0, 1.0);
                                (span * 82.0 + (cf / mf) * 18.0).clamp(0.0, 100.0)
                            } else {
                                (cf / mf * 100.0).clamp(0.0, 100.0)
                            };
                            load_opt = Some(norm);
                        }
                    }
                }
                dvfs_loads.push(load_opt);
            }
            self.prev_time_in_state = cur_tis;

            // 3. Prefer exact /proc/uptime busy % when kernel permits; otherwise DVFS + process stat
            let uptime_busy: Option<f64> = cur_uptime.and_then(|(up, idle)| {
                if let Some((prev_up, prev_idle)) = self.prev_uptime {
                    let d_up = up - prev_up;
                    let d_idle = (idle - prev_idle).max(0.0);
                    if d_up > 0.05 {
                        return Some(((1.0 - d_idle / (n_cores as f64 * d_up)) * 100.0).clamp(0.0, 100.0));
                    }
                }
                if up > 0.1 {
                    Some(((1.0 - idle / (n_cores as f64 * up)) * 100.0).clamp(0.0, 100.0))
                } else {
                    None
                }
            });

            let has_dvfs = dvfs_loads.iter().any(|x| x.is_some());
            let raw_cores: Vec<f64> = dvfs_loads
                .iter()
                .map(|x| x.unwrap_or(self_cpu_pct))
                .collect();
            let dvfs_avg = (raw_cores.iter().sum::<f64>() / n_cores as f64).clamp(0.0, 100.0);

            total_pct = if let Some(u_busy) = uptime_busy {
                u_busy.max(self_cpu_pct / n_cores as f64)
            } else if has_dvfs {
                dvfs_avg.max(self_cpu_pct)
            } else {
                self_cpu_pct
            }
            .clamp(0.0, 100.0);

            user_pct = total_pct * user_ratio;
            system_pct = (total_pct - user_pct).max(0.0);
            idle_pct = (100.0 - total_pct).clamp(0.0, 100.0);

            cores.clear();
            let scale = if uptime_busy.is_some() && dvfs_avg > 0.5 {
                total_pct / dvfs_avg
            } else {
                1.0
            };
            for (i, &rc) in raw_cores.iter().enumerate() {
                let c_tot = (rc * scale).clamp(0.0, 100.0);
                let c_u = c_tot * user_ratio;
                let c_s = (c_tot - c_u).max(0.0);
                cores.push(CoreUsage {
                    index: i,
                    is_efficiency: *self.is_eff_map.get(i).unwrap_or(&false),
                    user_pct: c_u,
                    system_pct: c_s,
                    nice_pct: 0.0,
                    idle_pct: (100.0 - c_tot).clamp(0.0, 100.0),
                    total_pct: c_tot,
                });
            }
        }
        self.prev_uptime = cur_uptime;

        #[cfg(not(target_os = "android"))]
        let loads: Vec<f64> = fs::read_to_string("/proc/loadavg")
            .unwrap_or_default()
            .split_whitespace()
            .take(3)
            .filter_map(|s| s.parse::<f64>().ok())
            .collect();
        #[cfg(target_os = "android")]
        let loads: Vec<f64> = Vec::new();

        let mut freq_sum_khz = 0.0f64;
        let mut freq_cnt = 0usize;
        for cidx in 0..self.logical_cores.min(64) {
            if let Ok(s) = fs::read_to_string(format!(
                "/sys/devices/system/cpu/cpu{cidx}/cpufreq/scaling_cur_freq"
            )) {
                if let Ok(khz) = s.trim().parse::<f64>() {
                    if khz > 10_000.0 {
                        freq_sum_khz += khz;
                        freq_cnt += 1;
                    }
                }
            }
        }
        let frequency_mhz = if freq_cnt > 0 {
            Some((freq_sum_khz / freq_cnt as f64) / 1000.0)
        } else {
            None
        };

        CpuStats {
            brand: self.brand.clone(),
            model_id: self.model_id.clone(),
            physical_cores: self.physical_cores,
            logical_cores: self.logical_cores,
            performance_cores: self.performance_cores,
            efficiency_cores: self.efficiency_cores,
            user_pct,
            system_pct,
            nice_pct,
            idle_pct,
            total_pct,
            cores,
            load_1m: *loads.first().unwrap_or(&0.0),
            load_5m: *loads.get(1).unwrap_or(&0.0),
            load_15m: *loads.get(2).unwrap_or(&0.0),
            uptime_secs,
            frequency_mhz,
        }
    }
}

// ---------------------------------------------------------------------------
// 2. GPU (/sys/class/drm + optional nvidia-smi)
// ---------------------------------------------------------------------------
pub struct GpuCollector;

impl GpuCollector {
    pub fn new() -> Self {
        Self
    }

    pub fn sample(&mut self, _dt_secs: f64) -> GpuStats {
        let mut devices = Vec::new();
        if let Ok(entries) = fs::read_dir("/sys/class/drm") {
            for ent in entries.flatten() {
                let name = ent.file_name().to_string_lossy().to_string();
                if !name.starts_with("card") || name.contains('-') {
                    continue;
                }
                let dev_dir = ent.path().join("device");
                if !dev_dir.exists() {
                    continue;
                }
                let driver = fs::read_to_string(dev_dir.join("uevent"))
                    .ok()
                    .and_then(|s| {
                        s.lines()
                            .find_map(|l| l.strip_prefix("DRIVER=").map(|v| v.to_string()))
                    })
                    .unwrap_or_else(|| name.clone());
                let util = fs::read_to_string(dev_dir.join("gpu_busy_percent"))
                    .ok()
                    .and_then(|s| s.trim().parse::<f64>().ok())
                    .unwrap_or(0.0);
                let vram_used = fs::read_to_string(dev_dir.join("mem_info_vram_used"))
                    .ok()
                    .and_then(|s| s.trim().parse::<u64>().ok())
                    .unwrap_or(0);
                let vram_total = fs::read_to_string(dev_dir.join("mem_info_vram_total"))
                    .ok()
                    .and_then(|s| s.trim().parse::<u64>().ok())
                    .unwrap_or(0);
                devices.push(GpuDevice {
                    name: format!("GPU ({driver})"),
                    device_utilization_pct: util,
                    renderer_utilization_pct: util,
                    tiler_utilization_pct: 0.0,
                    in_use_memory_bytes: vram_used,
                    alloc_memory_bytes: vram_total,
                });
            }
        }
        let primary = devices
            .first()
            .map(|d| d.device_utilization_pct)
            .unwrap_or(0.0);
        GpuStats {
            devices,
            primary_utilization_pct: primary,
            top_processes: Vec::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// 3. MEMORY (/proc/meminfo, /proc/vmstat, /proc/pressure/memory)
// ---------------------------------------------------------------------------
pub struct MemoryCollector {
    prev_pageins: Option<u64>,
    prev_pageouts: Option<u64>,
}

impl MemoryCollector {
    pub fn new() -> Self {
        Self {
            prev_pageins: None,
            prev_pageouts: None,
        }
    }

    pub fn sample(&mut self, dt_secs: f64) -> MemoryStats {
        let mut kb = HashMap::<String, u64>::new();
        if let Ok(txt) = fs::read_to_string("/proc/meminfo") {
            for line in txt.lines() {
                if let Some((k, rest)) = line.split_once(':') {
                    if let Some(v) = rest.split_whitespace().next().and_then(|s| s.parse::<u64>().ok())
                    {
                        kb.insert(k.trim().to_string(), v * 1024);
                    }
                }
            }
        }
        let total = *kb.get("MemTotal").unwrap_or(&0);
        let free_raw = *kb.get("MemFree").unwrap_or(&0);
        let avail = *kb.get("MemAvailable").unwrap_or(&free_raw);
        let buffers = *kb.get("Buffers").unwrap_or(&0);
        let cached = *kb.get("Cached").unwrap_or(&0);
        let slab = *kb.get("Slab").unwrap_or(&0);
        let s_reclaim = *kb.get("SReclaimable").unwrap_or(&0);
        let s_unreclaim = *kb.get("SUnreclaim").unwrap_or(&slab);
        let swap_total = *kb.get("SwapTotal").unwrap_or(&0);
        let swap_free = *kb.get("SwapFree").unwrap_or(&0);
        let swap_used = swap_total.saturating_sub(swap_free);
        let zswap = *kb.get("Zswap").unwrap_or(&0);

        let used_bytes = total.saturating_sub(avail);
        let wired_bytes = s_unreclaim;
        let cached_files_bytes = cached.saturating_add(buffers).saturating_add(s_reclaim);
        let app_bytes = used_bytes.saturating_sub(wired_bytes);
        let used_pct = if total > 0 {
            (used_bytes as f64 / total as f64 * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };

        // Linux PSI (Pressure Stall Information) + memory utilization blend
        let psi_avg10 = fs::read_to_string("/proc/pressure/memory")
            .ok()
            .and_then(|s| {
                s.lines().find(|l| l.starts_with("some "))?.split_whitespace().find_map(|tok| {
                    tok.strip_prefix("avg10=")?.parse::<f64>().ok()
                })
            })
            .unwrap_or(0.0);
        let pressure_pct = (used_pct * 0.72 + psi_avg10 * 1.5).clamp(0.0, 100.0);
        let pressure_level = if pressure_pct >= 85.0 {
            PressureLevel::Critical
        } else if pressure_pct >= 65.0 {
            PressureLevel::Warning
        } else {
            PressureLevel::Normal
        };

        let mut pgpgin = 0u64;
        let mut pgpgout = 0u64;
        if let Ok(vm) = fs::read_to_string("/proc/vmstat") {
            for line in vm.lines() {
                if let Some(v) = line.strip_prefix("pgpgin ") {
                    pgpgin = v.trim().parse().unwrap_or(0);
                } else if let Some(v) = line.strip_prefix("pgpgout ") {
                    pgpgout = v.trim().parse().unwrap_or(0);
                }
            }
        }
        let pageins_per_sec = match (self.prev_pageins, dt_secs > 0.05) {
            (Some(p), true) => pgpgin.saturating_sub(p) as f64 / dt_secs,
            _ => 0.0,
        };
        let pageouts_per_sec = match (self.prev_pageouts, dt_secs > 0.05) {
            (Some(p), true) => pgpgout.saturating_sub(p) as f64 / dt_secs,
            _ => 0.0,
        };
        self.prev_pageins = Some(pgpgin);
        self.prev_pageouts = Some(pgpgout);

        MemoryStats {
            total_bytes: total,
            used_bytes,
            app_bytes,
            wired_bytes,
            compressed_bytes: zswap,
            cached_files_bytes,
            free_bytes: avail,
            used_pct,
            pressure_pct,
            pressure_level,
            swap_total_bytes: swap_total,
            swap_used_bytes: swap_used,
            swap_free_bytes: swap_free,
            pageins: pgpgin,
            pageouts: pgpgout,
            pageins_per_sec,
            pageouts_per_sec,
        }
    }
}

// ---------------------------------------------------------------------------
// 4. DISKS (/proc/mounts + statvfs + /proc/diskstats + /sys/block)
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Default)]
struct LinuxDiskIo {
    read_bytes: u64,
    write_bytes: u64,
    read_ops: u64,
    write_ops: u64,
    read_ms: u64,
    write_ms: u64,
}

pub struct DiskCollector {
    prev: HashMap<String, LinuxDiskIo>,
}

impl DiskCollector {
    pub fn new() -> Self {
        Self {
            prev: Self::read_diskstats(),
        }
    }

    fn read_diskstats() -> HashMap<String, LinuxDiskIo> {
        let mut map = HashMap::new();
        let content = fs::read_to_string("/proc/diskstats").unwrap_or_default();
        for line in content.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() < 10 {
                continue;
            }
            let dev = p[2];
            // Only whole block devices (sdX, nvmeXnY, vdX), skip partitions & loop/ram
            if dev.starts_with("loop") || dev.starts_with("ram") || dev.starts_with("dm-") {
                continue;
            }
            let is_whole = (dev.starts_with("nvme") && !dev.contains('p'))
                || ((dev.starts_with("sd") || dev.starts_with("vd") || dev.starts_with("hd"))
                    && !dev.chars().last().map(|c| c.is_ascii_digit()).unwrap_or(false));
            if !is_whole {
                continue;
            }
            let read_ops = p[3].parse::<u64>().unwrap_or(0);
            let read_sectors = p[5].parse::<u64>().unwrap_or(0);
            let read_ms = p[6].parse::<u64>().unwrap_or(0);
            let write_ops = p[7].parse::<u64>().unwrap_or(0);
            let write_sectors = p[9].parse::<u64>().unwrap_or(0);
            let write_ms = p.get(10).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
            map.insert(
                dev.to_string(),
                LinuxDiskIo {
                    read_bytes: read_sectors.saturating_mul(512),
                    write_bytes: write_sectors.saturating_mul(512),
                    read_ops,
                    write_ops,
                    read_ms,
                    write_ms,
                },
            );
        }
        map
    }

    pub fn read_smart_drives() -> Vec<SmartDriveInfo> {
        let mut out = Vec::new();
        if let Ok(entries) = fs::read_dir("/sys/block") {
            for ent in entries.flatten() {
                let dev = ent.file_name().to_string_lossy().to_string();
                if dev.starts_with("loop") || dev.starts_with("ram") || dev.starts_with("dm-") || dev.starts_with("zram") {
                    continue;
                }
                let model = fs::read_to_string(ent.path().join("device/model"))
                    .map(|s| s.trim().to_string())
                    .unwrap_or_else(|_| dev.clone());
                let firmware = fs::read_to_string(ent.path().join("device/firmware_rev"))
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
                let protocol = if dev.starts_with("nvme") {
                    "NVMe"
                } else if dev.starts_with("vd") {
                    "VirtIO"
                } else if dev.starts_with("mmcblk") {
                    "eMMC / UFS"
                } else {
                    "SATA / SCSI"
                };
                // Try reading NVMe hwmon temperature directly from sysfs (zero root!)
                let mut temperature_c = None;
                if let Ok(hw) = fs::read_dir(ent.path().join("device/hwmon")) {
                    for h in hw.flatten() {
                        if let Ok(raw) = fs::read_to_string(h.path().join("temp1_input")) {
                            if let Ok(mc) = raw.trim().parse::<f64>() {
                                if mc > 1000.0 && mc < 150_000.0 {
                                    temperature_c = Some(mc / 1000.0);
                                    break;
                                }
                            }
                        }
                    }
                }
                #[allow(unused_mut)]
                let mut info = SmartDriveInfo {
                    model,
                    protocol: protocol.to_string(),
                    smart_capable: dev.starts_with("nvme") || dev.starts_with("sd"),
                    status: "Verified".to_string(),
                    temperature_c,
                    firmware,
                    ..Default::default()
                };

                // Power Edition on desktop Linux: try smartctl -a -j /dev/<dev> if readable
                #[cfg(all(target_os = "linux", feature = "power", not(feature = "store")))]
                if info.smart_capable {
                    if let Ok(out_cmd) = std::process::Command::new("smartctl")
                        .args(["-a", "-j", &format!("/dev/{dev}")])
                        .output()
                    {
                        if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out_cmd.stdout) {
                            let nvme = v.get("nvme_smart_health_information_log");
                            if let Some(pu) = nvme.and_then(|n| n.get("percentage_used")).and_then(|x| x.as_u64()) {
                                let u = pu.min(100) as u8;
                                info.percentage_used = Some(u);
                                info.health_pct = Some((100 - u) as f64);
                            }
                            info.available_spare_pct = nvme.and_then(|n| n.get("available_spare")).and_then(|x| x.as_u64()).map(|x| x.min(100) as u8);
                            if info.temperature_c.is_none() {
                                info.temperature_c = nvme.and_then(|n| n.get("temperature")).and_then(|x| x.as_f64())
                                    .or_else(|| v.pointer("/temperature/current").and_then(|x| x.as_f64()));
                            }
                            info.power_on_hours = nvme.and_then(|n| n.get("power_on_hours")).and_then(|x| x.as_u64())
                                .or_else(|| v.pointer("/power_on_time/hours").and_then(|x| x.as_u64()));
                            info.power_cycles = nvme.and_then(|n| n.get("power_cycles")).and_then(|x| x.as_u64());
                            info.data_read_bytes = nvme.and_then(|n| n.get("data_units_read")).and_then(|x| x.as_u64()).map(|u| u.saturating_mul(512_000));
                            info.data_written_bytes = nvme.and_then(|n| n.get("data_units_written")).and_then(|x| x.as_u64()).map(|u| u.saturating_mul(512_000));
                            info.media_errors = nvme.and_then(|n| n.get("media_errors")).and_then(|x| x.as_u64());
                        }
                    }
                }
                out.push(info);
            }
        }
        out
    }

    pub fn sample(&mut self, dt_secs: f64) -> DiskStats {
        let mut volumes = Vec::new();
        let mut seen = HashSet::new();
        let mounts = fs::read_to_string("/proc/mounts").unwrap_or_default();
        for line in mounts.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() < 3 {
                continue;
            }
            let dev = p[0];
            let mnt = p[1].replace("\\040", " ");
            let fstype = p[2];
            if !dev.starts_with("/dev/")
                && !matches!(fstype, "nfs" | "nfs4" | "cifs" | "smb3" | "fuse.sshfs")
            {
                continue;
            }
            if dev.starts_with("/dev/loop") || mnt.starts_with("/snap") || mnt.starts_with("/boot/efi") {
                continue;
            }
            if !seen.insert(mnt.clone()) {
                continue;
            }
            let Ok(cpath) = CString::new(mnt.as_str()) else { continue };
            let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
            if unsafe { libc::statvfs(cpath.as_ptr(), &mut st) } != 0 {
                continue;
            }
            let bsize = st.f_frsize as u64;
            let total = (st.f_blocks as u64).saturating_mul(bsize);
            if total == 0 {
                continue;
            }
            let free = (st.f_bavail as u64).saturating_mul(bsize);
            let used = total.saturating_sub(free);
            let used_pct = (used as f64 / total as f64 * 100.0).clamp(0.0, 100.0);
            let name = if mnt == "/" {
                "Root (/)".to_string()
            } else {
                Path::new(&mnt)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| mnt.clone())
            };
            let is_network = matches!(fstype, "nfs" | "nfs4" | "cifs" | "smb3" | "fuse.sshfs");
            let is_removable = mnt.starts_with("/media/") || mnt.starts_with("/run/media/");
            volumes.push(DiskVolume {
                name,
                mount_point: mnt,
                device: dev.to_string(),
                fs_type: fstype.to_string(),
                total_bytes: total,
                used_bytes: used,
                free_bytes: free,
                used_pct,
                is_removable,
                is_network,
                read_bytes_per_sec: 0.0,
                write_bytes_per_sec: 0.0,
            });
        }
        volumes.sort_by(|a, b| (a.mount_point != "/").cmp(&(b.mount_point != "/")).then(a.name.cmp(&b.name)));

        let curr = Self::read_diskstats();
        let mut d_rb = 0u64;
        let mut d_wb = 0u64;
        let mut d_ro = 0u64;
        let mut d_wo = 0u64;
        let mut d_rms = 0u64;
        let mut d_wms = 0u64;
        let mut tot_rb = 0u64;
        let mut tot_wb = 0u64;
        for (dev, c) in &curr {
            tot_rb = tot_rb.saturating_add(c.read_bytes);
            tot_wb = tot_wb.saturating_add(c.write_bytes);
            if let Some(p) = self.prev.get(dev) {
                d_rb = d_rb.saturating_add(c.read_bytes.saturating_sub(p.read_bytes));
                d_wb = d_wb.saturating_add(c.write_bytes.saturating_sub(p.write_bytes));
                d_ro = d_ro.saturating_add(c.read_ops.saturating_sub(p.read_ops));
                d_wo = d_wo.saturating_add(c.write_ops.saturating_sub(p.write_ops));
                d_rms = d_rms.saturating_add(c.read_ms.saturating_sub(p.read_ms));
                d_wms = d_wms.saturating_add(c.write_ms.saturating_sub(p.write_ms));
            }
        }
        self.prev = curr;

        let activity = if dt_secs > 0.05 {
            DiskActivity {
                read_bytes_per_sec: d_rb as f64 / dt_secs,
                write_bytes_per_sec: d_wb as f64 / dt_secs,
                read_iops: d_ro as f64 / dt_secs,
                write_iops: d_wo as f64 / dt_secs,
                total_read_bytes: tot_rb,
                total_write_bytes: tot_wb,
                read_latency_ms: if d_ro > 0 { d_rms as f64 / d_ro as f64 } else { 0.0 },
                write_latency_ms: if d_wo > 0 { d_wms as f64 / d_wo as f64 } else { 0.0 },
            }
        } else {
            DiskActivity {
                total_read_bytes: tot_rb,
                total_write_bytes: tot_wb,
                ..Default::default()
            }
        };

        DiskStats {
            volumes,
            activity,
            smart_drives: Self::read_smart_drives(),
        }
    }
}

// ---------------------------------------------------------------------------
// 5. NETWORK (/proc/net/dev, /proc/net/route, getifaddrs, ping, nmcli/wireless)
// ---------------------------------------------------------------------------
struct BgNetState {
    host: String,
    latency_ms: Option<f64>,
    reachable: bool,
    history: VecDeque<f64>,
    last_ping: Option<Instant>,
    ping_in_flight: bool,
    wifi: WifiStats,
    last_wifi: Option<Instant>,
    wifi_in_flight: bool,
}

pub struct NetworkCollector {
    prev: HashMap<String, (u64, u64)>,
    aux: Arc<Mutex<BgNetState>>,
}

impl NetworkCollector {
    pub fn new() -> Self {
        Self {
            prev: Self::read_net_dev(),
            aux: Arc::new(Mutex::new(BgNetState {
                host: "1.1.1.1".to_string(),
                latency_ms: None,
                reachable: false,
                history: VecDeque::with_capacity(40),
                last_ping: None,
                ping_in_flight: false,
                wifi: WifiStats::default(),
                last_wifi: None,
                wifi_in_flight: false,
            })),
        }
    }

    pub fn set_ping_host(&self, host: String) {
        if let Ok(mut g) = self.aux.lock() {
            if g.host != host {
                g.host = host;
                g.last_ping = None;
                g.history.clear();
            }
        }
    }

    fn read_net_dev() -> HashMap<String, (u64, u64)> {
        let mut map = HashMap::new();
        let content = fs::read_to_string("/proc/net/dev").unwrap_or_default();
        for line in content.lines().skip(2) {
            if let Some((iface, rest)) = line.split_once(':') {
                let name = iface.trim();
                if name == "lo" {
                    continue;
                }
                let p: Vec<u64> = rest
                    .split_whitespace()
                    .filter_map(|s| s.parse::<u64>().ok())
                    .collect();
                if p.len() >= 9 {
                    map.insert(name.to_string(), (p[0], p[8]));
                }
            }
        }
        map
    }

    fn primary_iface() -> Option<String> {
        let route = fs::read_to_string("/proc/net/route").ok()?;
        for line in route.lines().skip(1) {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 2 && p[1] == "00000000" {
                return Some(p[0].to_string());
            }
        }
        None
    }

    fn read_ips() -> HashMap<String, (Option<String>, Option<String>, bool)> {
        let mut out: HashMap<String, (Option<String>, Option<String>, bool)> = HashMap::new();
        let mut ifap: *mut libc::ifaddrs = ptr::null_mut();
        if unsafe { libc::getifaddrs(&mut ifap) } != 0 || ifap.is_null() {
            return out;
        }
        let mut cur = ifap;
        while !cur.is_null() {
            unsafe {
                let ifa = &*cur;
                if !ifa.ifa_name.is_null() {
                    let name = CStr::from_ptr(ifa.ifa_name).to_string_lossy().to_string();
                    let up = (ifa.ifa_flags as i32 & libc::IFF_UP) != 0;
                    let entry = out.entry(name).or_insert((None, None, up));
                    entry.2 = entry.2 || up;
                    if !ifa.ifa_addr.is_null() {
                        let fam = (*ifa.ifa_addr).sa_family as i32;
                        if fam == libc::AF_INET {
                            let sa = &*(ifa.ifa_addr as *const libc::sockaddr_in);
                            let ip = Ipv4Addr::from(u32::from_be(sa.sin_addr.s_addr));
                            if !ip.is_loopback() {
                                entry.0 = Some(ip.to_string());
                            }
                        } else if fam == libc::AF_INET6 {
                            let sa = &*(ifa.ifa_addr as *const libc::sockaddr_in6);
                            let ip = Ipv6Addr::from(sa.sin6_addr.s6_addr);
                            if !ip.is_loopback() && entry.1.is_none() {
                                entry.1 = Some(ip.to_string());
                            }
                        }
                    }
                }
                cur = ifa.ifa_next;
            }
        }
        unsafe { libc::freeifaddrs(ifap) };
        out
    }

    fn maybe_spawn_bg(&self) {
        let now = Instant::now();
        let (do_ping, host, do_wifi) = {
            let Ok(mut g) = self.aux.lock() else { return };
            let dp = !g.ping_in_flight
                && g.last_ping
                    .map(|t| now.duration_since(t) >= Duration::from_secs(5))
                    .unwrap_or(true);
            if dp {
                g.ping_in_flight = true;
            }
            let dw = !g.wifi_in_flight
                && g.last_wifi
                    .map(|t| now.duration_since(t) >= Duration::from_secs(12))
                    .unwrap_or(true);
            if dw {
                g.wifi_in_flight = true;
            }
            (dp, g.host.clone(), dw)
        };

        if do_ping {
            let aux = Arc::clone(&self.aux);
            std::thread::spawn(move || {
                let res = Command::new("ping")
                    .args(["-c", "1", "-W", "2", &host])
                    .output()
                    .ok()
                    .and_then(|o| {
                        if !o.status.success() {
                            return None;
                        }
                        let s = String::from_utf8_lossy(&o.stdout);
                        let idx = s.find("time=")?;
                        let rest = &s[idx + 5..];
                        let num: String = rest
                            .chars()
                            .take_while(|c| c.is_ascii_digit() || *c == '.')
                            .collect();
                        num.parse::<f64>()
                            .ok()
                            .filter(|&ms| ms.is_finite() && ms > 0.0 && ms < 10_000.0)
                    });
                if let Ok(mut g) = aux.lock() {
                    g.ping_in_flight = false;
                    g.last_ping = Some(Instant::now());
                    g.latency_ms = res;
                    g.reachable = res.is_some();
                    if let Some(ms) = res {
                        if g.history.len() >= 40 {
                            g.history.pop_front();
                        }
                        g.history.push_back(ms);
                    }
                }
            });
        }

        if do_wifi {
            let aux = Arc::clone(&self.aux);
            std::thread::spawn(move || {
                let mut wf = WifiStats::default();
                if let Ok(w) = fs::read_to_string("/proc/net/wireless") {
                    if let Some(line) = w.lines().nth(2) {
                        if let Some((iface, rest)) = line.split_once(':') {
                            wf.connected = true;
                            wf.interface = iface.trim().to_string();
                            let nums: Vec<f64> = rest
                                .split_whitespace()
                                .filter_map(|s| s.trim_end_matches('.').parse::<f64>().ok())
                                .collect();
                            if nums.len() >= 3 {
                                wf.rssi_dbm = Some(nums[2] as i32);
                            }
                            if let Ok(o) = Command::new("iwgetid").arg("-r").output() {
                                let ssid = String::from_utf8_lossy(&o.stdout).trim().to_string();
                                if !ssid.is_empty() {
                                    wf.ssid = Some(ssid);
                                }
                            }
                        }
                    }
                }
                if let Ok(mut g) = aux.lock() {
                    g.wifi_in_flight = false;
                    g.last_wifi = Some(Instant::now());
                    g.wifi = wf;
                }
            });
        }
    }

    pub fn sample(&mut self, dt_secs: f64, public_ip: Option<String>) -> NetworkStats {
        self.maybe_spawn_bg();
        let primary = Self::primary_iface();
        let curr = Self::read_net_dev();
        let ips = Self::read_ips();

        let mut interfaces = Vec::new();
        let mut tot_rx = 0.0;
        let mut tot_tx = 0.0;
        for (name, &(rx, tx)) in &curr {
            let (rx_s, tx_s) = match (self.prev.get(name), dt_secs > 0.05) {
                (Some(&(prx, ptx)), true) => (
                    rx.saturating_sub(prx) as f64 / dt_secs,
                    tx.saturating_sub(ptx) as f64 / dt_secs,
                ),
                _ => (0.0, 0.0),
            };
            let is_primary = primary.as_deref() == Some(name.as_str());
            let (ipv4, ipv6, is_up) = ips.get(name).cloned().unwrap_or((None, None, false));
            if is_primary || (primary.is_none() && is_up) {
                tot_rx += rx_s;
                tot_tx += tx_s;
            }
            interfaces.push(NetworkInterface {
                name: name.clone(),
                is_primary,
                is_up,
                ipv4,
                ipv6,
                rx_bytes_per_sec: rx_s,
                tx_bytes_per_sec: tx_s,
                total_rx_bytes: rx,
                total_tx_bytes: tx,
            });
        }
        self.prev = curr;
        interfaces.sort_by(|a, b| b.is_primary.cmp(&a.is_primary).then(a.name.cmp(&b.name)));

        let (ping, wifi) = self
            .aux
            .lock()
            .map(|g| {
                let hist: Vec<f64> = g.history.iter().copied().collect();
                let jitter_ms = compute_jitter_ms(&hist);
                (
                    PingStats {
                        host: g.host.clone(),
                        latency_ms: g.latency_ms,
                        jitter_ms,
                        reachable: g.reachable,
                        history_ms: hist,
                    },
                    g.wifi.clone(),
                )
            })
            .unwrap_or_default();

        let sockets = read_linux_sockets();
        let vpn = crate::network::detect_vpn_from_interfaces(&interfaces);

        NetworkStats {
            primary_interface: primary,
            public_ip,
            ping,
            wifi,
            top_processes: Vec::new(),
            total_rx_bytes_per_sec: tot_rx,
            total_tx_bytes_per_sec: tot_tx,
            interfaces,
            sockets,
            vpn,
        }
    }
}

fn read_linux_sockets() -> SocketStats {
    let mut s = SocketStats::default();
    for path in ["/proc/net/tcp", "/proc/net/tcp6"] {
        if let Ok(txt) = fs::read_to_string(path) {
            for line in txt.lines().skip(1) {
                if let Some(st) = line.split_whitespace().nth(3) {
                    match st {
                        "01" => s.tcp_established += 1,
                        "0A" => s.tcp_listen += 1,
                        "06" => s.tcp_time_wait += 1,
                        _ => {}
                    }
                }
            }
        }
    }
    for path in ["/proc/net/udp", "/proc/net/udp6"] {
        if let Ok(txt) = fs::read_to_string(path) {
            s.udp_sockets += txt.lines().skip(1).count();
        }
    }
    s
}

// ---------------------------------------------------------------------------
// 6. SENSORS (/sys/class/hwmon + /sys/class/thermal)
// ---------------------------------------------------------------------------
pub struct SensorCollector;

impl SensorCollector {
    pub fn new() -> Self {
        Self
    }

    pub fn set_fan_preset(&self, _preset: &str) -> Result<String, String> {
        Err("Fan PWM write requires root privileges on Linux".to_string())
    }

    pub fn sample(&mut self) -> SensorStats {
        let mut temps: BTreeMap<String, SensorReading> = BTreeMap::new();
        let mut fans = Vec::new();
        let mut power_watts = Vec::new();
        let mut voltages = Vec::new();
        let mut currents = Vec::new();

        if let Ok(hwmons) = fs::read_dir("/sys/class/hwmon") {
            for hm in hwmons.flatten() {
                let dir = hm.path();
                let chip = fs::read_to_string(dir.join("name"))
                    .map(|s| s.trim().to_string())
                    .unwrap_or_else(|_| "hwmon".to_string());
                if let Ok(files) = fs::read_dir(&dir) {
                    for f in files.flatten() {
                        let fname = f.file_name().to_string_lossy().to_string();
                        if fname.starts_with("temp") && fname.ends_with("_input") {
                            let prefix = &fname[..fname.len() - 6];
                            if let Ok(raw) = fs::read_to_string(f.path())
                                .ok()
                                .and_then(|s| s.trim().parse::<f64>().ok())
                                .ok_or(())
                            {
                                let val = raw / 1000.0;
                                if val > 5.0 && val < 125.0 {
                                    let lbl = fs::read_to_string(dir.join(format!("{prefix}_label")))
                                        .map(|s| s.trim().to_string())
                                        .unwrap_or_else(|_| prettify_hwmon_chip(&chip));
                                    temps.entry(lbl.clone()).or_insert(SensorReading {
                                        key: format!("{chip}.{prefix}"),
                                        label: lbl,
                                        value: val,
                                        kind: SensorKind::TemperatureC,
                                    });
                                }
                            }
                        } else if fname.starts_with("fan") && fname.ends_with("_input") {
                            let prefix = &fname[..fname.len() - 6];
                            if let Some(rpm) = fs::read_to_string(f.path())
                                .ok()
                                .and_then(|s| s.trim().parse::<f64>().ok())
                            {
                                let min = fs::read_to_string(dir.join(format!("{prefix}_min")))
                                    .ok()
                                    .and_then(|s| s.trim().parse::<f64>().ok())
                                    .unwrap_or(0.0);
                                let max = fs::read_to_string(dir.join(format!("{prefix}_max")))
                                    .ok()
                                    .and_then(|s| s.trim().parse::<f64>().ok())
                                    .unwrap_or(4500.0);
                                let lbl = fs::read_to_string(dir.join(format!("{prefix}_label")))
                                    .map(|s| s.trim().to_string())
                                    .unwrap_or_else(|_| format!("Fan {}", fans.len() + 1));
                                fans.push(FanReading {
                                    index: fans.len(),
                                    label: lbl,
                                    actual_rpm: rpm,
                                    min_rpm: min,
                                    max_rpm: max,
                                    target_rpm: rpm,
                                });
                            }
                        } else if fname.starts_with("power") && fname.ends_with("_average") {
                            let prefix = &fname[..fname.len() - 8];
                            if let Some(uw) = fs::read_to_string(f.path())
                                .ok()
                                .and_then(|s| s.trim().parse::<f64>().ok())
                            {
                                let w = uw / 1_000_000.0;
                                if w > 0.01 && w < 500.0 {
                                    let lbl = fs::read_to_string(dir.join(format!("{prefix}_label")))
                                        .map(|s| s.trim().to_string())
                                        .unwrap_or_else(|_| format!("{} Power", prettify_hwmon_chip(&chip)));
                                    power_watts.push(SensorReading {
                                        key: format!("{chip}.{prefix}"),
                                        label: lbl,
                                        value: w,
                                        kind: SensorKind::PowerWatts,
                                    });
                                }
                            }
                        } else if fname.starts_with("in") && fname.ends_with("_input") {
                            let prefix = &fname[..fname.len() - 6];
                            if let Some(mv) = fs::read_to_string(f.path())
                                .ok()
                                .and_then(|s| s.trim().parse::<f64>().ok())
                            {
                                let v = mv / 1000.0;
                                if v > 0.1 && v < 30.0 {
                                    let lbl = fs::read_to_string(dir.join(format!("{prefix}_label")))
                                        .map(|s| s.trim().to_string())
                                        .unwrap_or_else(|_| format!("{chip} {prefix}"));
                                    voltages.push(SensorReading {
                                        key: format!("{chip}.{prefix}"),
                                        label: lbl,
                                        value: v,
                                        kind: SensorKind::VoltageV,
                                    });
                                }
                            }
                        } else if fname.starts_with("curr") && fname.ends_with("_input") {
                            let prefix = &fname[..fname.len() - 6];
                            if let Some(ma) = fs::read_to_string(f.path())
                                .ok()
                                .and_then(|s| s.trim().parse::<f64>().ok())
                            {
                                let a = ma / 1000.0;
                                if a.abs() > 0.01 && a.abs() < 50.0 {
                                    let lbl = fs::read_to_string(dir.join(format!("{prefix}_label")))
                                        .map(|s| s.trim().to_string())
                                        .unwrap_or_else(|_| format!("{chip} {prefix}"));
                                    currents.push(SensorReading {
                                        key: format!("{chip}.{prefix}"),
                                        label: lbl,
                                        value: a,
                                        kind: SensorKind::CurrentA,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }

        // Fallback to /sys/class/thermal/thermal_zone*
        if temps.is_empty() {
            if let Ok(zones) = fs::read_dir("/sys/class/thermal") {
                for z in zones.flatten() {
                    let name = z.file_name().to_string_lossy().to_string();
                    if !name.starts_with("thermal_zone") {
                        continue;
                    }
                    if let Some(mc) = fs::read_to_string(z.path().join("temp"))
                        .ok()
                        .and_then(|s| s.trim().parse::<f64>().ok())
                    {
                        let val = mc / 1000.0;
                        if val > 5.0 && val < 125.0 {
                            let ty = fs::read_to_string(z.path().join("type"))
                                .map(|s| s.trim().to_string())
                                .unwrap_or_else(|_| name.clone());
                            let lbl = prettify_hwmon_chip(&ty);
                            temps.entry(lbl.clone()).or_insert(SensorReading {
                                key: name,
                                label: lbl,
                                value: val,
                                kind: SensorKind::TemperatureC,
                            });
                        }
                    }
                }
            }
        }

        let temperatures: Vec<SensorReading> = temps.into_values().collect();
        let cpu_temp_c = temperatures
            .iter()
            .find(|t| {
                let l = t.label.to_ascii_lowercase();
                l.contains("cpu") || l.contains("package") || l.contains("tctl") || l.contains("core")
            })
            .or_else(|| temperatures.first())
            .map(|t| t.value);
        let gpu_temp_c = temperatures
            .iter()
            .find(|t| {
                let l = t.label.to_ascii_lowercase();
                l.contains("gpu") || l.contains("graphics") || l.contains("edge")
            })
            .map(|t| t.value);
        let total_power_watts = if !power_watts.is_empty() {
            Some(power_watts.iter().map(|p| p.value).sum())
        } else {
            None
        };

        SensorStats {
            raw_temperatures: temperatures.clone(),
            temperatures,
            fans,
            power_watts,
            voltages,
            currents,
            cpu_temp_c,
            gpu_temp_c,
            total_power_watts,
        }
    }
}

fn prettify_hwmon_chip(raw: &str) -> String {
    let l = raw.to_ascii_lowercase();
    if l.contains("coretemp") || l.contains("k10temp") || l.contains("x86_pkg") || l.contains("cpu") {
        "CPU".to_string()
    } else if l.contains("amdgpu") || l.contains("nouveau") || l.contains("nvidia") || l.contains("gpu") {
        "Graphics".to_string()
    } else if l.contains("nvme") {
        "NVMe SSD".to_string()
    } else if l.contains("iwlwifi") || l.contains("wifi") {
        "Wi-Fi".to_string()
    } else if l.contains("acpitz") {
        "Motherboard".to_string()
    } else {
        raw.to_string()
    }
}

// ---------------------------------------------------------------------------
// 7. BATTERY & BLUETOOTH (/sys/class/power_supply)
// ---------------------------------------------------------------------------
pub fn sample_battery() -> BatteryStats {
    let mut stats = BatteryStats {
        power_source: "AC Power".to_string(),
        external_connected: true,
        ..Default::default()
    };
    let Ok(entries) = fs::read_dir("/sys/class/power_supply") else {
        return stats;
    };
    for ent in entries.flatten() {
        let dir = ent.path();
        let ty = fs::read_to_string(dir.join("type")).unwrap_or_default();
        if ty.trim() != "Battery" {
            continue;
        }
        let scope = fs::read_to_string(dir.join("scope")).unwrap_or_default();
        if scope.trim().eq_ignore_ascii_case("Device") {
            continue;
        }
        stats.present = true;
        stats.percentage = fs::read_to_string(dir.join("capacity"))
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok())
            .unwrap_or(0.0);
        let status = fs::read_to_string(dir.join("status")).unwrap_or_default();
        let st = status.trim();
        stats.is_charging = st.eq_ignore_ascii_case("Charging");
        stats.is_charged = st.eq_ignore_ascii_case("Full");
        stats.external_connected = !st.eq_ignore_ascii_case("Discharging");
        stats.power_source = if stats.external_connected {
            "AC Power".to_string()
        } else {
            "Battery Power".to_string()
        };
        stats.cycle_count = fs::read_to_string(dir.join("cycle_count"))
            .ok()
            .and_then(|s| s.trim().parse::<i64>().ok());
        stats.voltage_v = fs::read_to_string(dir.join("voltage_now"))
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok())
            .map(|uv| uv / 1_000_000.0);
        stats.amperage_a = fs::read_to_string(dir.join("current_now"))
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok())
            .map(|ua| ua / 1_000_000.0);
        stats.temperature_c = fs::read_to_string(dir.join("temp"))
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok())
            .map(|dt| dt / 10.0)
            .filter(|&t| t > -20.0 && t < 110.0);
        stats.power_watts = fs::read_to_string(dir.join("power_now"))
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok())
            .map(|uw| {
                let w = uw / 1_000_000.0;
                if stats.is_charging { w } else { -w }
            })
            .or_else(|| match (stats.voltage_v, stats.amperage_a) {
                (Some(v), Some(a)) => Some(v * a),
                _ => None,
            });
        let charge_full = fs::read_to_string(dir.join("charge_full"))
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok());
        let charge_design = fs::read_to_string(dir.join("charge_full_design"))
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok());
        let charge_now = fs::read_to_string(dir.join("charge_now"))
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok());
        stats.max_capacity_mah = charge_full.map(|u| (u / 1000.0) as i64).filter(|&v| v > 0);
        stats.design_capacity_mah = charge_design.map(|u| (u / 1000.0) as i64).filter(|&v| v > 0);
        stats.current_capacity_mah = charge_now.map(|u| (u / 1000.0) as i64).filter(|&v| v > 0);
        let full = fs::read_to_string(dir.join("energy_full"))
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok())
            .or(charge_full);
        let design = fs::read_to_string(dir.join("energy_full_design"))
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok())
            .or(charge_design);
        if let (Some(f), Some(d)) = (full, design) {
            if d > 0.0 {
                stats.health_pct = Some((f / d * 100.0).clamp(0.0, 100.0));
            }
        }
        break;
    }
    stats
}

pub fn sample_bluetooth_batteries() -> Vec<BluetoothDeviceBattery> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/class/power_supply") else {
        return out;
    };
    for ent in entries.flatten() {
        let dir = ent.path();
        let scope = fs::read_to_string(dir.join("scope")).unwrap_or_default();
        if !scope.trim().eq_ignore_ascii_case("Device") {
            continue;
        }
        let Some(pct) = fs::read_to_string(dir.join("capacity"))
            .ok()
            .and_then(|s| s.trim().parse::<i64>().ok())
        else {
            continue;
        };
        let name = fs::read_to_string(dir.join("model_name"))
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| ent.file_name().to_string_lossy().to_string());
        out.push(BluetoothDeviceBattery {
            name,
            transport: "Bluetooth".to_string(),
            battery_pct: pct,
            device_kind: "peripheral".to_string(),
        });
    }
    out
}

// ---------------------------------------------------------------------------
// 8. PROCESSES (/proc/<pid>/stat, comm, statm, io)
// ---------------------------------------------------------------------------
#[derive(Clone, Copy)]
struct PrevLinuxProc {
    cpu_ticks: u64,
    read_bytes: u64,
    write_bytes: u64,
}

pub struct ProcessCollector {
    ticks_per_sec: f64,
    page_size: u64,
    prev: HashMap<i32, PrevLinuxProc>,
}

impl ProcessCollector {
    pub fn new() -> Self {
        let tps = unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(100) as f64;
        let ps = unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(4096) as u64;
        let mut c = Self {
            ticks_per_sec: tps,
            page_size: ps,
            prev: HashMap::new(),
        };
        let _ = c.sample(0.0, 5);
        c
    }

    pub fn sample(&mut self, dt_secs: f64, top_n: usize) -> ProcessStats {
        let mut next_prev = HashMap::new();
        let mut entries = Vec::new();
        let Ok(proc_dir) = fs::read_dir("/proc") else {
            return ProcessStats::default();
        };

        for ent in proc_dir.flatten() {
            let fname = ent.file_name();
            let Some(pid) = fname.to_string_lossy().parse::<i32>().ok() else {
                continue;
            };
            let pdir = ent.path();
            let Ok(stat) = fs::read_to_string(pdir.join("stat")) else {
                continue;
            };
            let Some(rparen) = stat.rfind(')') else { continue };
            let Some(lparen) = stat.find('(') else { continue };
            let name = stat[lparen + 1..rparen].to_string();
            let rest: Vec<&str> = stat[rparen + 2..].split_whitespace().collect();
            if rest.len() < 22 {
                continue;
            }
            let state_ch = rest[0].chars().next().unwrap_or('S');
            let ppid = rest[1].parse::<i32>().unwrap_or(0);
            let utime = rest[11].parse::<u64>().unwrap_or(0);
            let stime = rest[12].parse::<u64>().unwrap_or(0);
            let threads = rest[17].parse::<u32>().unwrap_or(1);
            let vsize = rest[20].parse::<u64>().unwrap_or(0);
            let rss_pages = rest[21].parse::<u64>().unwrap_or(0);
            let cpu_ticks = utime.saturating_add(stime);
            let mem_bytes = rss_pages.saturating_mul(self.page_size);

            let (mut r_bytes, mut w_bytes) = (0u64, 0u64);
            if let Ok(io_txt) = fs::read_to_string(pdir.join("io")) {
                for l in io_txt.lines() {
                    if let Some(v) = l.strip_prefix("read_bytes:") {
                        r_bytes = v.trim().parse().unwrap_or(0);
                    } else if let Some(v) = l.strip_prefix("write_bytes:") {
                        w_bytes = v.trim().parse().unwrap_or(0);
                    }
                }
            }

            next_prev.insert(
                pid,
                PrevLinuxProc {
                    cpu_ticks,
                    read_bytes: r_bytes,
                    write_bytes: w_bytes,
                },
            );

            let (cpu_pct, dr_s, dw_s) = match (self.prev.get(&pid), dt_secs > 0.05) {
                (Some(prev), true) => {
                    let dticks = cpu_ticks.saturating_sub(prev.cpu_ticks) as f64;
                    let pct = (dticks / self.ticks_per_sec / dt_secs) * 100.0;
                    let dr = r_bytes.saturating_sub(prev.read_bytes) as f64 / dt_secs;
                    let dw = w_bytes.saturating_sub(prev.write_bytes) as f64 / dt_secs;
                    (pct, dr, dw)
                }
                _ => (0.0, 0.0, 0.0),
            };

            let state = match state_ch {
                'R' => "Running",
                'D' => "Disk Wait",
                'Z' => "Zombie",
                'T' | 't' => "Stopped",
                'I' => "Idle",
                _ => "Sleeping",
            };
            let arch = if cfg!(target_arch = "aarch64") { "ARM64" } else { "x86_64" };

            entries.push(ProcessEntry {
                pid,
                name,
                cpu_pct,
                memory_bytes: mem_bytes,
                disk_read_bytes_per_sec: dr_s,
                disk_write_bytes_per_sec: dw_s,
                idle_wakeups_per_sec: 0.0,
                threads,
                user: String::new(),
                state: state.to_string(),
                cpu_time_secs: cpu_ticks as f64 / self.ticks_per_sec,
                virtual_bytes: vsize,
                arch: arch.to_string(),
                ppid,
            });
        }

        self.prev = next_prev;
        let total_processes = entries.len();
        let total_threads: usize = entries.iter().map(|e| e.threads as usize).sum();

        let mut by_cpu = entries.clone();
        by_cpu.sort_by(|a, b| b.cpu_pct.partial_cmp(&a.cpu_pct).unwrap_or(std::cmp::Ordering::Equal));
        by_cpu.truncate(top_n);

        let mut by_mem = entries.clone();
        by_mem.sort_by(|a, b| b.memory_bytes.cmp(&a.memory_bytes));
        by_mem.truncate(top_n);

        let mut by_disk = entries.clone();
        by_disk.sort_by(|a, b| {
            let ta = a.disk_read_bytes_per_sec + a.disk_write_bytes_per_sec;
            let tb = b.disk_read_bytes_per_sec + b.disk_write_bytes_per_sec;
            tb.partial_cmp(&ta).unwrap_or(std::cmp::Ordering::Equal)
        });
        by_disk.truncate(top_n);

        let by_energy = by_cpu.clone();

        ProcessStats {
            total_processes,
            total_threads,
            top_cpu: by_cpu,
            top_memory: by_mem,
            top_disk: by_disk,
            top_energy: by_energy,
        }
    }
}
