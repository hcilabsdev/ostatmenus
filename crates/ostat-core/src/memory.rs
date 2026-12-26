use serde::{Deserialize, Serialize};
#[cfg(target_os = "macos")]
use std::mem;

#[cfg(target_os = "macos")]
use crate::sys::mach::{
    host_page_size, host_statistics64, mach_host_self, sysctl_i32, sysctl_struct, sysctl_u64,
    vm_statistics64_data_t, xsw_usage, HOST_VM_INFO64, KERN_SUCCESS,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PressureLevel {
    Normal,
    Warning,
    Critical,
}

impl Default for PressureLevel {
    fn default() -> Self {
        Self::Normal
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MemoryStats {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub app_bytes: u64,
    pub wired_bytes: u64,
    pub compressed_bytes: u64,
    pub cached_files_bytes: u64,
    pub free_bytes: u64,
    pub used_pct: f64,
    pub pressure_pct: f64,
    pub pressure_level: PressureLevel,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
    pub swap_free_bytes: u64,
    pub pageins: u64,
    pub pageouts: u64,
    pub pageins_per_sec: f64,
    pub pageouts_per_sec: f64,
}

#[cfg(any(target_os = "linux", target_os = "android"))]
pub use crate::linux::MemoryCollector;
#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos", target_os = "watchos"))]
pub use crate::apple_mobile::MemoryCollector;
#[cfg(target_os = "windows")]
pub use crate::windows::MemoryCollector;

#[cfg(target_os = "macos")]
pub struct MemoryCollector {
    total_bytes: u64,
    page_size: u64,
    prev_pageins: Option<u64>,
    prev_pageouts: Option<u64>,
}

#[cfg(target_os = "macos")]
impl MemoryCollector {
    pub fn new() -> Self {
        let total_bytes = sysctl_u64("hw.memsize").unwrap_or(0);
        let mut ps: usize = 4096;
        unsafe {
            host_page_size(mach_host_self(), &mut ps);
        }
        Self {
            total_bytes,
            page_size: ps as u64,
            prev_pageins: None,
            prev_pageouts: None,
        }
    }

    pub fn sample(&mut self, dt_secs: f64) -> MemoryStats {
        let mut vm = vm_statistics64_data_t::default();
        let mut count = (mem::size_of::<vm_statistics64_data_t>() / mem::size_of::<i32>()) as u32;

        let kr = unsafe {
            host_statistics64(
                mach_host_self(),
                HOST_VM_INFO64,
                (&mut vm as *mut vm_statistics64_data_t).cast::<i32>(),
                &mut count,
            )
        };
        if kr != KERN_SUCCESS {
            return MemoryStats {
                total_bytes: self.total_bytes,
                ..Default::default()
            };
        }

        let ps = self.page_size;
        // Matches macOS Activity Monitor & iStat Menus memory accounting:
        // App Memory = (internal_page_count - purgeable_count) * page_size
        let app_pages = vm.internal_page_count.saturating_sub(vm.purgeable_count) as u64;
        let app_bytes = app_pages * ps;
        let wired_bytes = (vm.wire_count as u64) * ps;
        let compressed_bytes = (vm.compressor_page_count as u64) * ps;
        let cached_files_bytes =
            (vm.external_page_count as u64 + vm.purgeable_count as u64) * ps;
        let used_bytes = app_bytes + wired_bytes + compressed_bytes;
        let free_bytes = self.total_bytes.saturating_sub(used_bytes);

        let used_pct = if self.total_bytes > 0 {
            (used_bytes as f64 / self.total_bytes as f64 * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };

        // Memory pressure level from kernel + Activity Monitor style percentage
        let level_raw = sysctl_i32("kern.memorystatus_vm_pressure_level").unwrap_or(1);
        let pressure_level = match level_raw {
            2 => PressureLevel::Warning,
            4 => PressureLevel::Critical,
            _ => PressureLevel::Normal,
        };
        // Approximate pressure % combining wired + compressed ratio (and floor by kernel state)
        let base_pressure = if self.total_bytes > 0 {
            ((wired_bytes + compressed_bytes + app_bytes / 2) as f64 / self.total_bytes as f64
                * 100.0)
                .clamp(0.0, 100.0)
        } else {
            0.0
        };
        let pressure_pct = match pressure_level {
            PressureLevel::Normal => base_pressure.min(64.0),
            PressureLevel::Warning => base_pressure.max(65.0).min(85.0),
            PressureLevel::Critical => base_pressure.max(86.0),
        };

        let swap: xsw_usage = sysctl_struct("vm.swapusage").unwrap_or_default();

        let (pageins_per_sec, pageouts_per_sec) = if dt_secs > 0.05 {
            let pi = self
                .prev_pageins
                .map(|p| vm.pageins.saturating_sub(p) as f64 / dt_secs)
                .unwrap_or(0.0);
            let po = self
                .prev_pageouts
                .map(|p| vm.pageouts.saturating_sub(p) as f64 / dt_secs)
                .unwrap_or(0.0);
            (pi, po)
        } else {
            (0.0, 0.0)
        };
        self.prev_pageins = Some(vm.pageins);
        self.prev_pageouts = Some(vm.pageouts);

        MemoryStats {
            total_bytes: self.total_bytes,
            used_bytes,
            app_bytes,
            wired_bytes,
            compressed_bytes,
            cached_files_bytes,
            free_bytes,
            used_pct,
            pressure_pct,
            pressure_level,
            swap_total_bytes: swap.xsu_total,
            swap_used_bytes: swap.xsu_used,
            swap_free_bytes: swap.xsu_avail,
            pageins: vm.pageins,
            pageouts: vm.pageouts,
            pageins_per_sec,
            pageouts_per_sec,
        }
    }
}
