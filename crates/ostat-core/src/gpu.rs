use serde::{Deserialize, Serialize};
#[cfg(target_os = "macos")]
use std::collections::HashMap;
#[cfg(target_os = "macos")]
use std::ffi::{c_void, CString};
#[cfg(target_os = "macos")]
use std::ptr;

#[cfg(target_os = "macos")]
use crate::sys::cf::{
    cf_dict_get, cf_dict_get_i64, cf_dict_get_string, kCFAllocatorDefault, CFArrayGetCount,
    CFArrayGetValueAtIndex, CFArrayGetTypeID, CFGetTypeID, CfRef,
};
#[cfg(target_os = "macos")]
use crate::sys::iokit::{
    io_iterator_t, io_registry_entry_t, kIOMainPortDefault, IOIteratorNext,
    IORegistryEntryCreateCFProperties, IOServiceGetMatchingServices, IOServiceMatching, IoObj,
    KERN_SUCCESS,
};

#[cfg(target_os = "macos")]
#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IORegistryEntryGetChildIterator(
        entry: io_registry_entry_t,
        plane: *const std::ffi::c_char,
        iterator: *mut io_iterator_t,
    ) -> i32;
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GpuDevice {
    pub name: String,
    pub device_utilization_pct: f64,
    pub renderer_utilization_pct: f64,
    pub tiler_utilization_pct: f64,
    pub in_use_memory_bytes: u64,
    pub alloc_memory_bytes: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GpuProcessEntry {
    pub pid: i32,
    pub name: String,
    pub gpu_pct: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GpuStats {
    pub devices: Vec<GpuDevice>,
    pub primary_utilization_pct: f64,
    pub top_processes: Vec<GpuProcessEntry>,
}

#[cfg(any(target_os = "linux", target_os = "android"))]
pub use crate::linux::GpuCollector;
#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos", target_os = "watchos"))]
pub use crate::apple_mobile::GpuCollector;
#[cfg(target_os = "windows")]
pub use crate::windows::GpuCollector;

#[cfg(target_os = "macos")]
pub struct GpuCollector {
    prev_gpu_ns: HashMap<i32, u64>,
}

#[cfg(target_os = "macos")]
impl GpuCollector {
    pub fn new() -> Self {
        let mut c = Self {
            prev_gpu_ns: HashMap::new(),
        };
        let _ = c.sample(0.0);
        c
    }

    pub fn sample(&mut self, dt_secs: f64) -> GpuStats {
        let mut devices = Vec::new();
        let mut proc_ns: HashMap<i32, (String, u64)> = HashMap::new();
        let Ok(class_name) = CString::new("IOAccelerator") else {
            return GpuStats::default();
        };
        let Ok(plane_name) = CString::new("IOService") else {
            return GpuStats::default();
        };

        unsafe {
            let matching = IOServiceMatching(class_name.as_ptr());
            if matching.is_null() {
                return GpuStats::default();
            }
            let mut iter: io_iterator_t = 0;
            let kr = IOServiceGetMatchingServices(kIOMainPortDefault, matching, &mut iter);
            if kr != KERN_SUCCESS {
                return GpuStats::default();
            }
            let Some(_iter_guard) = IoObj::new(iter) else {
                return GpuStats::default();
            };

            loop {
                let service = IOIteratorNext(iter);
                let Some(svc_guard) = IoObj::new(service) else {
                    break;
                };

                let mut props_raw = ptr::null_mut();
                let kr = IORegistryEntryCreateCFProperties(
                    svc_guard.0,
                    &mut props_raw,
                    kCFAllocatorDefault,
                    0,
                );
                if kr == KERN_SUCCESS && !props_raw.is_null() {
                    if let Some(props) = CfRef::from_owned(props_raw.cast::<c_void>()) {
                        let name = cf_dict_get_string(props.as_ptr(), "model")
                            .or_else(|| cf_dict_get_string(props.as_ptr(), "MetalPluginName"))
                            .or_else(|| cf_dict_get_string(props.as_ptr(), "IOClass"))
                            .unwrap_or_else(|| "GPU".to_string());

                        let perf = cf_dict_get(props.as_ptr(), "PerformanceStatistics");
                        if !perf.is_null() {
                            let device_util = cf_dict_get_i64(perf, "Device Utilization %")
                                .or_else(|| cf_dict_get_i64(perf, "GPU Activity(%)"))
                                .unwrap_or(0) as f64;
                            let renderer_util =
                                cf_dict_get_i64(perf, "Renderer Utilization %").unwrap_or(0) as f64;
                            let tiler_util =
                                cf_dict_get_i64(perf, "Tiler Utilization %").unwrap_or(0) as f64;
                            let in_use_mem = cf_dict_get_i64(perf, "In use system memory")
                                .or_else(|| cf_dict_get_i64(perf, "vramUsedBytes"))
                                .unwrap_or(0)
                                .max(0) as u64;
                            let alloc_mem = cf_dict_get_i64(perf, "Alloc system memory")
                                .or_else(|| cf_dict_get_i64(perf, "vramFreeBytes"))
                                .unwrap_or(0)
                                .max(0) as u64;

                            devices.push(GpuDevice {
                                name,
                                device_utilization_pct: device_util.clamp(0.0, 100.0),
                                renderer_utilization_pct: renderer_util.clamp(0.0, 100.0),
                                tiler_utilization_pct: tiler_util.clamp(0.0, 100.0),
                                in_use_memory_bytes: in_use_mem,
                                alloc_memory_bytes: alloc_mem,
                            });
                        }
                    }
                }

                // Walk child IOUserClients to collect per-process accumulatedGPUTime
                let mut child_iter: io_iterator_t = 0;
                if IORegistryEntryGetChildIterator(svc_guard.0, plane_name.as_ptr(), &mut child_iter)
                    == KERN_SUCCESS
                {
                    if let Some(_cg) = IoObj::new(child_iter) {
                        loop {
                            let child = IOIteratorNext(child_iter);
                            let Some(child_guard) = IoObj::new(child) else {
                                break;
                            };
                            let mut cprops_raw = ptr::null_mut();
                            if IORegistryEntryCreateCFProperties(
                                child_guard.0,
                                &mut cprops_raw,
                                kCFAllocatorDefault,
                                0,
                            ) != KERN_SUCCESS
                                || cprops_raw.is_null()
                            {
                                continue;
                            }
                            let Some(cprops) = CfRef::from_owned(cprops_raw.cast::<c_void>()) else {
                                continue;
                            };
                            let Some(creator) =
                                cf_dict_get_string(cprops.as_ptr(), "IOUserClientCreator")
                            else {
                                continue;
                            };
                            let Some((pid, pname)) = parse_user_client_creator(&creator) else {
                                continue;
                            };

                            let app_usage = cf_dict_get(cprops.as_ptr(), "AppUsage");
                            if app_usage.is_null() || CFGetTypeID(app_usage) != CFArrayGetTypeID() {
                                continue;
                            }
                            let cnt = CFArrayGetCount(app_usage);
                            let mut total_ns: u64 = 0;
                            for i in 0..cnt {
                                let item = CFArrayGetValueAtIndex(app_usage, i);
                                if item.is_null() {
                                    continue;
                                }
                                let ns = cf_dict_get_i64(item, "accumulatedGPUTime")
                                    .unwrap_or(0)
                                    .max(0) as u64;
                                total_ns = total_ns.saturating_add(ns);
                            }
                            if total_ns > 0 {
                                let e = proc_ns.entry(pid).or_insert((pname, 0));
                                e.1 = e.1.saturating_add(total_ns);
                            }
                        }
                    }
                }
            }
        }

        let mut next_prev = HashMap::with_capacity(proc_ns.len());
        let mut top_processes = Vec::new();
        for (pid, (name, ns)) in proc_ns {
            if dt_secs > 0.05 {
                if let Some(&prev) = self.prev_gpu_ns.get(&pid) {
                    let delta_ns = ns.saturating_sub(prev) as f64;
                    let pct = ((delta_ns / (dt_secs * 1e9)) * 100.0).clamp(0.0, 100.0);
                    if pct > 0.05 {
                        top_processes.push(GpuProcessEntry {
                            pid,
                            name,
                            gpu_pct: pct,
                        });
                    }
                }
            }
            next_prev.insert(pid, ns);
        }
        self.prev_gpu_ns = next_prev;
        top_processes.sort_by(|a, b| b.gpu_pct.total_cmp(&a.gpu_pct));
        top_processes.truncate(5);

        let primary_utilization_pct = devices
            .first()
            .map(|d| d.device_utilization_pct)
            .unwrap_or(0.0);

        GpuStats {
            devices,
            primary_utilization_pct,
            top_processes,
        }
    }
}

#[cfg(target_os = "macos")]
fn parse_user_client_creator(s: &str) -> Option<(i32, String)> {
    // Format: "pid 1234, WindowServer"
    let rest = s.strip_prefix("pid ")?;
    let (pid_str, name) = rest.split_once(", ")?;
    let pid = pid_str.trim().parse::<i32>().ok()?;
    Some((pid, name.trim().to_string()))
}
