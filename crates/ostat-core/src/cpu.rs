use serde::{Deserialize, Serialize};
#[cfg(target_os = "macos")]
use std::mem;
#[cfg(target_os = "macos")]
use std::ptr;

#[cfg(target_os = "macos")]
use crate::sys::mach::{
    getloadavg, host_processor_info, mach_host_self, mach_task_self, sysctl_string, sysctl_struct,
    sysctl_u64, vm_deallocate, CPU_STATE_IDLE, CPU_STATE_MAX, CPU_STATE_NICE, CPU_STATE_SYSTEM,
    CPU_STATE_USER, KERN_SUCCESS, PROCESSOR_CPU_LOAD_INFO,
};

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct CoreUsage {
    pub index: usize,
    pub is_efficiency: bool,
    pub user_pct: f64,
    pub system_pct: f64,
    pub nice_pct: f64,
    pub idle_pct: f64,
    pub total_pct: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CpuStats {
    pub brand: String,
    pub model_id: String,
    pub physical_cores: usize,
    pub logical_cores: usize,
    pub performance_cores: usize,
    pub efficiency_cores: usize,
    pub user_pct: f64,
    pub system_pct: f64,
    pub nice_pct: f64,
    pub idle_pct: f64,
    pub total_pct: f64,
    pub cores: Vec<CoreUsage>,
    pub load_1m: f64,
    pub load_5m: f64,
    pub load_15m: f64,
    pub uptime_secs: u64,
    #[serde(default)]
    pub frequency_mhz: Option<f64>,
}

#[cfg(any(target_os = "linux", target_os = "android"))]
pub use crate::linux::CpuCollector;
#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos", target_os = "watchos"))]
pub use crate::apple_mobile::CpuCollector;
#[cfg(target_os = "windows")]
pub use crate::windows::CpuCollector;

#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Default)]
struct CoreTicks {
    user: u32,
    system: u32,
    idle: u32,
    nice: u32,
}

#[cfg(target_os = "macos")]
pub struct CpuCollector {
    brand: String,
    model_id: String,
    physical_cores: usize,
    logical_cores: usize,
    performance_cores: usize,
    efficiency_cores: usize,
    prev_ticks: Vec<CoreTicks>,
}

#[cfg(target_os = "macos")]
impl CpuCollector {
    pub fn new() -> Self {
        let brand = sysctl_string("machdep.cpu.brand_string")
            .unwrap_or_else(|| "Apple Silicon".to_string());
        let model_id = sysctl_string("hw.model").unwrap_or_else(|| "Mac".to_string());
        let physical_cores = sysctl_u64("hw.physicalcpu").unwrap_or(1) as usize;
        let logical_cores = sysctl_u64("hw.logicalcpu").unwrap_or(1) as usize;
        // On Apple Silicon, perflevel0 is Performance cores and perflevel1 is Efficiency cores.
        let perf0 = sysctl_u64("hw.perflevel0.logicalcpu").unwrap_or(0) as usize;
        let perf1 = sysctl_u64("hw.perflevel1.logicalcpu").unwrap_or(0) as usize;
        let (performance_cores, efficiency_cores) = if perf0 > 0 && perf1 > 0 {
            (perf0, perf1)
        } else {
            (logical_cores, 0)
        };

        let mut collector = Self {
            brand,
            model_id,
            physical_cores,
            logical_cores,
            performance_cores,
            efficiency_cores,
            prev_ticks: Vec::new(),
        };
        collector.prev_ticks = Self::read_core_ticks();
        collector
    }

    fn read_core_ticks() -> Vec<CoreTicks> {
        let mut num_cpus: u32 = 0;
        let mut cpu_info: *mut i32 = ptr::null_mut();
        let mut num_cpu_info: u32 = 0;

        let kr = unsafe {
            host_processor_info(
                mach_host_self(),
                PROCESSOR_CPU_LOAD_INFO,
                &mut num_cpus,
                &mut cpu_info,
                &mut num_cpu_info,
            )
        };
        if kr != KERN_SUCCESS || cpu_info.is_null() {
            return Vec::new();
        }

        let mut out = Vec::with_capacity(num_cpus as usize);
        unsafe {
            let slice = std::slice::from_raw_parts(cpu_info, num_cpu_info as usize);
            for i in 0..(num_cpus as usize) {
                let base = i * CPU_STATE_MAX;
                if base + CPU_STATE_NICE < slice.len() {
                    out.push(CoreTicks {
                        user: slice[base + CPU_STATE_USER] as u32,
                        system: slice[base + CPU_STATE_SYSTEM] as u32,
                        idle: slice[base + CPU_STATE_IDLE] as u32,
                        nice: slice[base + CPU_STATE_NICE] as u32,
                    });
                }
            }
            let alloc_bytes = (num_cpu_info as usize) * mem::size_of::<i32>();
            vm_deallocate(mach_task_self(), cpu_info as usize, alloc_bytes);
        }
        out
    }

    fn read_loadavg() -> (f64, f64, f64) {
        let mut loads = [0.0f64; 3];
        let n = unsafe { getloadavg(loads.as_mut_ptr(), 3) };
        if n == 3 {
            (loads[0], loads[1], loads[2])
        } else {
            (0.0, 0.0, 0.0)
        }
    }

    fn read_uptime_secs() -> u64 {
        #[repr(C)]
        #[derive(Default)]
        struct Timeval {
            tv_sec: libc::time_t,
            tv_usec: libc::suseconds_t,
        }
        let Some(boot): Option<Timeval> = sysctl_struct("kern.boottime") else {
            return 0;
        };
        let now = unsafe { libc::time(ptr::null_mut()) };
        if now > boot.tv_sec {
            (now - boot.tv_sec) as u64
        } else {
            0
        }
    }

    pub fn sample(&mut self) -> CpuStats {
        let curr = Self::read_core_ticks();
        let mut cores = Vec::with_capacity(curr.len());

        let mut sum_user: u64 = 0;
        let mut sum_sys: u64 = 0;
        let mut sum_idle: u64 = 0;
        let mut sum_nice: u64 = 0;

        for (i, cur) in curr.iter().enumerate() {
            let prev = self.prev_ticks.get(i).copied().unwrap_or(*cur);
            let du = cur.user.wrapping_sub(prev.user) as u64;
            let ds = cur.system.wrapping_sub(prev.system) as u64;
            let di = cur.idle.wrapping_sub(prev.idle) as u64;
            let dn = cur.nice.wrapping_sub(prev.nice) as u64;
            let total = du + ds + di + dn;

            sum_user += du;
            sum_sys += ds;
            sum_idle += di;
            sum_nice += dn;

            let (user_pct, system_pct, nice_pct, idle_pct) = if total > 0 {
                let t = total as f64;
                (
                    (du as f64 / t) * 100.0,
                    (ds as f64 / t) * 100.0,
                    (dn as f64 / t) * 100.0,
                    (di as f64 / t) * 100.0,
                )
            } else {
                (0.0, 0.0, 0.0, 100.0)
            };

            // On Apple Silicon macOS enumerates E-cores first (0..efficiency_cores)
            let is_efficiency = self.efficiency_cores > 0 && i < self.efficiency_cores;

            cores.push(CoreUsage {
                index: i,
                is_efficiency,
                user_pct,
                system_pct,
                nice_pct,
                idle_pct,
                total_pct: (user_pct + system_pct + nice_pct).clamp(0.0, 100.0),
            });
        }

        self.prev_ticks = curr;

        let grand = sum_user + sum_sys + sum_idle + sum_nice;
        let (user_pct, system_pct, nice_pct, idle_pct) = if grand > 0 {
            let t = grand as f64;
            (
                (sum_user as f64 / t) * 100.0,
                (sum_sys as f64 / t) * 100.0,
                (sum_nice as f64 / t) * 100.0,
                (sum_idle as f64 / t) * 100.0,
            )
        } else {
            (0.0, 0.0, 0.0, 100.0)
        };

        let (load_1m, load_5m, load_15m) = Self::read_loadavg();
        let uptime_secs = Self::read_uptime_secs();
        let frequency_mhz = sysctl_u64("hw.cpufrequency")
            .or_else(|| sysctl_u64("hw.cpufrequency_max"))
            .filter(|&hz| hz > 1_000_000)
            .map(|hz| hz as f64 / 1_000_000.0);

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
            total_pct: (user_pct + system_pct + nice_pct).clamp(0.0, 100.0),
            cores,
            load_1m,
            load_5m,
            load_15m,
            uptime_secs,
            frequency_mhz,
        }
    }
}
