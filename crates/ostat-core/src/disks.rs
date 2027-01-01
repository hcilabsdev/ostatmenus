use serde::{Deserialize, Serialize};
#[cfg(target_os = "macos")]
use std::collections::HashMap;
#[cfg(target_os = "macos")]
use std::ffi::{c_void, CString};
#[cfg(target_os = "macos")]
use std::ptr;

#[cfg(target_os = "macos")]
use crate::sys::cf::{cf_dict_get, cf_dict_get_i64, cf_dict_get_string, kCFAllocatorDefault, CfRef};
#[cfg(target_os = "macos")]
use crate::sys::iokit::{
    io_iterator_t, io_registry_entry_t, kIOMainPortDefault, IOIteratorNext,
    IORegistryEntryCreateCFProperties, IORegistryEntryGetChildIterator, IORegistryEntryGetName,
    IOServiceGetMatchingServices, IOServiceMatching, IoObj, KERN_SUCCESS,
};
#[cfg(target_os = "macos")]
use crate::sys::mach::c_char_array_to_string;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiskVolume {
    pub name: String,
    pub mount_point: String,
    pub device: String,
    pub fs_type: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub free_bytes: u64,
    pub used_pct: f64,
    pub is_removable: bool,
    pub is_network: bool,
    #[serde(default)]
    pub read_bytes_per_sec: f64,
    #[serde(default)]
    pub write_bytes_per_sec: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiskActivity {
    pub read_bytes_per_sec: f64,
    pub write_bytes_per_sec: f64,
    pub read_iops: f64,
    pub write_iops: f64,
    pub total_read_bytes: u64,
    pub total_write_bytes: u64,
    #[serde(default)]
    pub read_latency_ms: f64,
    #[serde(default)]
    pub write_latency_ms: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SmartDriveInfo {
    pub model: String,
    pub protocol: String,
    pub smart_capable: bool,
    pub status: String,
    #[serde(default)]
    pub health_pct: Option<f64>,
    #[serde(default)]
    pub percentage_used: Option<u8>,
    #[serde(default)]
    pub available_spare_pct: Option<u8>,
    #[serde(default)]
    pub temperature_c: Option<f64>,
    #[serde(default)]
    pub power_on_hours: Option<u64>,
    #[serde(default)]
    pub power_cycles: Option<u64>,
    #[serde(default)]
    pub data_read_bytes: Option<u64>,
    #[serde(default)]
    pub data_written_bytes: Option<u64>,
    #[serde(default)]
    pub media_errors: Option<u64>,
    #[serde(default)]
    pub unsafe_shutdowns: Option<u64>,
    #[serde(default)]
    pub firmware: Option<String>,
    #[serde(default)]
    pub capability_note: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiskStats {
    pub volumes: Vec<DiskVolume>,
    pub activity: DiskActivity,
    pub smart_drives: Vec<SmartDriveInfo>,
}

#[cfg(any(target_os = "linux", target_os = "android"))]
pub use crate::linux::DiskCollector;
#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos", target_os = "watchos"))]
pub use crate::apple_mobile::DiskCollector;
#[cfg(target_os = "windows")]
pub use crate::windows::DiskCollector;

#[cfg(target_os = "macos")]
#[derive(Clone, Default)]
struct RawIoCounters {
    read_bytes: u64,
    write_bytes: u64,
    read_ops: u64,
    write_ops: u64,
    read_time_ns: u64,
    write_time_ns: u64,
    bsd_names: Vec<String>,
}

#[cfg(target_os = "macos")]
fn collect_bsd_names_recursive(entry: io_registry_entry_t, depth: u8, out: &mut Vec<String>) {
    if depth == 0 {
        return;
    }
    let plane = c"IOService";
    let mut iter: io_iterator_t = 0;
    unsafe {
        if IORegistryEntryGetChildIterator(entry, plane.as_ptr(), &mut iter) != KERN_SUCCESS {
            return;
        }
        let Some(_iter_guard) = IoObj::new(iter) else {
            return;
        };
        loop {
            let child = IOIteratorNext(iter);
            let Some(child_guard) = IoObj::new(child) else {
                break;
            };
            let mut props_raw = ptr::null_mut();
            if IORegistryEntryCreateCFProperties(
                child_guard.0,
                &mut props_raw,
                kCFAllocatorDefault,
                0,
            ) == KERN_SUCCESS
                && !props_raw.is_null()
            {
                if let Some(props) = CfRef::from_owned(props_raw.cast::<c_void>()) {
                    if let Some(bsd) = cf_dict_get_string(props.as_ptr(), "BSD Name") {
                        if !bsd.is_empty() && !out.contains(&bsd) {
                            out.push(bsd);
                        }
                    }
                }
            }
            collect_bsd_names_recursive(child_guard.0, depth - 1, out);
        }
    }
}

#[cfg(target_os = "macos")]
pub struct DiskCollector {
    prev_counters: HashMap<String, RawIoCounters>,
}

#[cfg(target_os = "macos")]
impl DiskCollector {
    pub fn new() -> Self {
        let mut c = Self {
            prev_counters: HashMap::new(),
        };
        c.prev_counters = Self::read_block_storage_counters();
        c
    }

    fn read_block_storage_counters() -> HashMap<String, RawIoCounters> {
        let mut map = HashMap::new();
        let Ok(cname) = CString::new("IOBlockStorageDriver") else {
            return map;
        };

        unsafe {
            let matching = IOServiceMatching(cname.as_ptr());
            if matching.is_null() {
                return map;
            }
            let mut iter: io_iterator_t = 0;
            if IOServiceGetMatchingServices(kIOMainPortDefault, matching, &mut iter) != KERN_SUCCESS
            {
                return map;
            }
            let Some(_iter_guard) = IoObj::new(iter) else {
                return map;
            };

            let mut idx = 0usize;
            loop {
                let entry = IOIteratorNext(iter);
                let Some(entry_guard) = IoObj::new(entry) else {
                    break;
                };

                let mut props_raw = ptr::null_mut();
                if IORegistryEntryCreateCFProperties(
                    entry_guard.0,
                    &mut props_raw,
                    kCFAllocatorDefault,
                    0,
                ) != KERN_SUCCESS
                    || props_raw.is_null()
                {
                    continue;
                }
                let Some(props) = CfRef::from_owned(props_raw.cast::<c_void>()) else {
                    continue;
                };

                let stats = cf_dict_get(props.as_ptr(), "Statistics");
                if stats.is_null() {
                    continue;
                }

                let mut name_buf = [0i8; 128];
                let _ = IORegistryEntryGetName(entry_guard.0, name_buf.as_mut_ptr());
                let key = format!("{}_{}", c_char_array_to_string(&name_buf), idx);
                idx += 1;

                let read_bytes = cf_dict_get_i64(stats, "Bytes (Read)").unwrap_or(0).max(0) as u64;
                let write_bytes =
                    cf_dict_get_i64(stats, "Bytes (Write)").unwrap_or(0).max(0) as u64;
                let read_ops =
                    cf_dict_get_i64(stats, "Operations (Read)").unwrap_or(0).max(0) as u64;
                let write_ops =
                    cf_dict_get_i64(stats, "Operations (Write)").unwrap_or(0).max(0) as u64;
                let read_time_ns =
                    cf_dict_get_i64(stats, "Total Time (Read)").unwrap_or(0).max(0) as u64;
                let write_time_ns =
                    cf_dict_get_i64(stats, "Total Time (Write)").unwrap_or(0).max(0) as u64;

                let mut bsd_names = Vec::new();
                collect_bsd_names_recursive(entry_guard.0, 10, &mut bsd_names);
                map.insert(
                    key,
                    RawIoCounters {
                        read_bytes,
                        write_bytes,
                        read_ops,
                        write_ops,
                        read_time_ns,
                        write_time_ns,
                        bsd_names,
                    },
                );
            }
        }
        map
    }

    fn read_mounted_volumes() -> Vec<DiskVolume> {
        let count = unsafe { libc::getfsstat(ptr::null_mut(), 0, libc::MNT_NOWAIT) };
        if count <= 0 {
            return Vec::new();
        }
        let mut buf: Vec<libc::statfs> = vec![unsafe { std::mem::zeroed() }; count as usize];
        let bufsize = (buf.len() * std::mem::size_of::<libc::statfs>()) as libc::c_int;
        let actual = unsafe { libc::getfsstat(buf.as_mut_ptr(), bufsize, libc::MNT_NOWAIT) };
        if actual <= 0 {
            return Vec::new();
        }

        let mut seen_mounts = HashMap::new();
        let mut volumes = Vec::new();

        for st in &buf[..actual as usize] {
            let mount_point = c_char_array_to_string(&st.f_mntonname);
            let device = c_char_array_to_string(&st.f_mntfromname);
            let fs_type = c_char_array_to_string(&st.f_fstypename);

            // Filter pseudo/system APFS snapshots, simulator runtimes, and devfs
            if fs_type == "devfs" || fs_type == "autofs" || fs_type == "nullfs" {
                continue;
            }
            if mount_point.starts_with("/System/Volumes/")
                || mount_point.starts_with("/Library/Developer/CoreSimulator/")
                || mount_point.starts_with("/private/var/")
                || mount_point.starts_with("/dev")
            {
                continue;
            }
            if seen_mounts.contains_key(&mount_point) {
                continue;
            }
            seen_mounts.insert(mount_point.clone(), true);

            let block_size = st.f_bsize as u64;
            let total_bytes = st.f_blocks * block_size;
            let free_bytes = st.f_bavail * block_size;
            let used_bytes = total_bytes.saturating_sub(free_bytes);
            if total_bytes == 0 {
                continue;
            }
            let used_pct = (used_bytes as f64 / total_bytes as f64 * 100.0).clamp(0.0, 100.0);

            // Skip hidden macOS system volumes (e.g. /Volumes/Recovery, Preboot, VM) mounted with MNT_DONTBROWSE
            if mount_point != "/" && (st.f_flags & (libc::MNT_DONTBROWSE as u32)) != 0 {
                continue;
            }
            let is_local = (st.f_flags & (libc::MNT_LOCAL as u32)) != 0;
            let is_network = !is_local;
            let is_removable = mount_point.starts_with("/Volumes/") && is_local;

            let name = if mount_point == "/" {
                "Macintosh HD".to_string()
            } else {
                mount_point
                    .rsplit('/')
                    .next()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&mount_point)
                    .to_string()
            };

            volumes.push(DiskVolume {
                name,
                mount_point,
                device,
                fs_type,
                total_bytes,
                used_bytes,
                free_bytes,
                used_pct,
                is_removable,
                is_network,
                read_bytes_per_sec: 0.0,
                write_bytes_per_sec: 0.0,
            });
        }

        volumes.sort_by(|a, b| {
            let a_root = a.mount_point == "/";
            let b_root = b.mount_point == "/";
            b_root
                .cmp(&a_root)
                .then_with(|| a.is_network.cmp(&b.is_network))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        volumes
    }

    pub fn sample(&mut self, dt_secs: f64) -> DiskStats {
        let mut volumes = Self::read_mounted_volumes();
        let curr = Self::read_block_storage_counters();

        let mut d_read_bytes: u64 = 0;
        let mut d_write_bytes: u64 = 0;
        let mut d_read_ops: u64 = 0;
        let mut d_write_ops: u64 = 0;
        let mut d_read_ns: u64 = 0;
        let mut d_write_ns: u64 = 0;
        let mut total_read_bytes: u64 = 0;
        let mut total_write_bytes: u64 = 0;
        let mut per_bsd_rate: HashMap<String, (f64, f64)> = HashMap::new();

        for (k, c) in &curr {
            total_read_bytes = total_read_bytes.saturating_add(c.read_bytes);
            total_write_bytes = total_write_bytes.saturating_add(c.write_bytes);
            if let Some(p) = self.prev_counters.get(k) {
                let dr = c.read_bytes.saturating_sub(p.read_bytes);
                let dw = c.write_bytes.saturating_sub(p.write_bytes);
                d_read_bytes = d_read_bytes.saturating_add(dr);
                d_write_bytes = d_write_bytes.saturating_add(dw);
                d_read_ops = d_read_ops.saturating_add(c.read_ops.saturating_sub(p.read_ops));
                d_write_ops = d_write_ops.saturating_add(c.write_ops.saturating_sub(p.write_ops));
                d_read_ns = d_read_ns.saturating_add(c.read_time_ns.saturating_sub(p.read_time_ns));
                d_write_ns =
                    d_write_ns.saturating_add(c.write_time_ns.saturating_sub(p.write_time_ns));
                if dt_secs > 0.05 {
                    let rr = dr as f64 / dt_secs;
                    let wr = dw as f64 / dt_secs;
                    for bsd in &c.bsd_names {
                        let e = per_bsd_rate.entry(bsd.clone()).or_insert((0.0, 0.0));
                        e.0 += rr;
                        e.1 += wr;
                    }
                }
            }
        }
        self.prev_counters = curr;

        // Attach per-drive Read/Write rates to every matching mounted volume
        for v in &mut volumes {
            let bsd = v.device.trim_start_matches("/dev/");
            if let Some(&(rr, wr)) = per_bsd_rate.get(bsd).or_else(|| {
                // Fallback: match base disk prefix (e.g. disk3s5 -> disk3)
                let base = bsd.split('s').next().unwrap_or(bsd);
                per_bsd_rate.get(base)
            }) {
                v.read_bytes_per_sec = rr;
                v.write_bytes_per_sec = wr;
            }
        }

        let activity = if dt_secs > 0.05 {
            let read_latency_ms = if d_read_ops > 0 {
                (d_read_ns as f64 / d_read_ops as f64) / 1_000_000.0
            } else {
                0.0
            };
            let write_latency_ms = if d_write_ops > 0 {
                (d_write_ns as f64 / d_write_ops as f64) / 1_000_000.0
            } else {
                0.0
            };
            DiskActivity {
                read_bytes_per_sec: d_read_bytes as f64 / dt_secs,
                write_bytes_per_sec: d_write_bytes as f64 / dt_secs,
                read_iops: d_read_ops as f64 / dt_secs,
                write_iops: d_write_ops as f64 / dt_secs,
                total_read_bytes,
                total_write_bytes,
                read_latency_ms,
                write_latency_ms,
            }
        } else {
            DiskActivity {
                total_read_bytes,
                total_write_bytes,
                ..Default::default()
            }
        };

        let smart_drives = Self::read_smart_drives();
        DiskStats {
            volumes,
            activity,
            smart_drives,
        }
    }

    pub fn read_smart_drives() -> Vec<SmartDriveInfo> {
        use std::sync::{Mutex, OnceLock};
        use std::time::{Duration, Instant};

        static SMART_CACHE: OnceLock<Mutex<(Instant, Vec<SmartDriveInfo>)>> = OnceLock::new();
        let cache = SMART_CACHE.get_or_init(|| {
            Mutex::new((Instant::now() - Duration::from_secs(120), Vec::new()))
        });
        if let Ok(g) = cache.lock() {
            if g.0.elapsed() < Duration::from_secs(60) && !g.1.is_empty() {
                return g.1.clone();
            }
        }

        #[allow(unused_mut)]
        let mut drives = Self::read_iokit_drives();

        #[cfg(all(feature = "power", not(feature = "store")))]
        {
            Self::enrich_smartctl_macos(&mut drives);
        }

        if let Ok(mut g) = cache.lock() {
            *g = (Instant::now(), drives.clone());
        }
        drives
    }

    fn read_iokit_drives() -> Vec<SmartDriveInfo> {
        let mut drives = Vec::new();
        let Ok(cname) = CString::new("IOBlockStorageDevice") else {
            return drives;
        };
        unsafe {
            let matching = IOServiceMatching(cname.as_ptr());
            if matching.is_null() {
                return drives;
            }
            let mut iter: io_iterator_t = 0;
            if IOServiceGetMatchingServices(kIOMainPortDefault, matching, &mut iter) != KERN_SUCCESS {
                return drives;
            }
            let Some(_iter_guard) = IoObj::new(iter) else {
                return drives;
            };
            loop {
                let entry = IOIteratorNext(iter);
                let Some(entry_guard) = IoObj::new(entry) else {
                    break;
                };
                let mut props_raw = ptr::null_mut();
                if IORegistryEntryCreateCFProperties(
                    entry_guard.0,
                    &mut props_raw,
                    kCFAllocatorDefault,
                    0,
                ) != KERN_SUCCESS
                    || props_raw.is_null()
                {
                    continue;
                }
                let Some(props) = CfRef::from_owned(props_raw.cast::<c_void>()) else {
                    continue;
                };
                let dev_chars = cf_dict_get(props.as_ptr(), "Device Characteristics");
                let proto_chars = cf_dict_get(props.as_ptr(), "Protocol Characteristics");
                let protocol = if !proto_chars.is_null() {
                    crate::sys::cf::cf_dict_get_string(proto_chars, "Physical Interconnect")
                        .unwrap_or_else(|| "Internal".to_string())
                } else {
                    "Internal".to_string()
                };
                if protocol == "Virtual Interface" {
                    continue;
                }
                let model = if !dev_chars.is_null() {
                    crate::sys::cf::cf_dict_get_string(dev_chars, "Product Name")
                        .unwrap_or_default()
                        .trim()
                        .to_string()
                } else {
                    String::new()
                };
                if model.is_empty() || model == "Disk Image" {
                    continue;
                }
                let firmware = if !dev_chars.is_null() {
                    crate::sys::cf::cf_dict_get_string(dev_chars, "Product Revision Level")
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                } else {
                    None
                };
                let smart_capable = crate::sys::cf::cf_dict_get_bool(props.as_ptr(), "NVMe SMART Capable")
                    .or_else(|| crate::sys::cf::cf_dict_get_bool(props.as_ptr(), "SMART Capable"))
                    .unwrap_or(protocol.contains("NVMe") || protocol.contains("Apple Fabric"));
                drives.push(SmartDriveInfo {
                    model,
                    protocol,
                    smart_capable,
                    status: if smart_capable {
                        "Verified".to_string()
                    } else {
                        "N/A".to_string()
                    },
                    firmware,
                    capability_note: if !crate::IS_POWER_EDITION {
                        Some("Store Edition: install Power Edition for NVMe wear & TBW".into())
                    } else {
                        None
                    },
                    ..Default::default()
                });
            }
        }
        drives
    }

    #[cfg(all(feature = "power", not(feature = "store")))]
    fn enrich_smartctl_macos(drives: &mut Vec<SmartDriveInfo>) {
        use std::process::Command;

        let smartctl_bin = ["/opt/homebrew/bin/smartctl", "/usr/local/bin/smartctl", "smartctl"]
            .into_iter()
            .find(|p| *p == "smartctl" || std::path::Path::new(p).exists())
            .unwrap_or("smartctl");

        let Ok(scan_out) = Command::new(smartctl_bin).args(["--scan", "-j"]).output() else {
            for d in drives.iter_mut() {
                if d.smart_capable && d.health_pct.is_none() {
                    d.capability_note = Some("Install smartmontools (brew install smartmontools) for wear/TBW".into());
                }
            }
            return;
        };
        let Ok(scan_val) = serde_json::from_slice::<serde_json::Value>(&scan_out.stdout) else {
            return;
        };
        let Some(devs) = scan_val.get("devices").and_then(|v| v.as_array()) else {
            return;
        };

        for dev in devs.iter().take(6) {
            let Some(name) = dev.get("name").and_then(|v| v.as_str()) else { continue };
            let Ok(out) = Command::new(smartctl_bin).args(["-a", "-j", name]).output() else {
                continue;
            };
            let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else {
                continue;
            };
            let model_name = v
                .get("model_name")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let nvme = v.get("nvme_smart_health_information_log");
            let pct_used = nvme
                .and_then(|n| n.get("percentage_used"))
                .and_then(|x| x.as_u64())
                .map(|x| x.min(100) as u8);
            let avail_spare = nvme
                .and_then(|n| n.get("available_spare"))
                .and_then(|x| x.as_u64())
                .map(|x| x.min(100) as u8);
            let temp_c = nvme
                .and_then(|n| n.get("temperature"))
                .and_then(|x| x.as_f64())
                .or_else(|| v.pointer("/temperature/current").and_then(|x| x.as_f64()));
            let poh = nvme
                .and_then(|n| n.get("power_on_hours"))
                .and_then(|x| x.as_u64())
                .or_else(|| v.pointer("/power_on_time/hours").and_then(|x| x.as_u64()));
            let cycles = nvme
                .and_then(|n| n.get("power_cycles"))
                .and_then(|x| x.as_u64())
                .or_else(|| v.get("power_cycle_count").and_then(|x| x.as_u64()));
            let read_bytes = nvme
                .and_then(|n| n.get("data_units_read"))
                .and_then(|x| x.as_u64())
                .map(|u| u.saturating_mul(512_000));
            let written_bytes = nvme
                .and_then(|n| n.get("data_units_written"))
                .and_then(|x| x.as_u64())
                .map(|u| u.saturating_mul(512_000));
            let media_errors = nvme.and_then(|n| n.get("media_errors")).and_then(|x| x.as_u64());
            let unsafe_sd = nvme
                .and_then(|n| n.get("unsafe_shutdowns"))
                .and_then(|x| x.as_u64());
            let crit_warn = nvme
                .and_then(|n| n.get("critical_warning"))
                .and_then(|x| x.as_u64())
                .unwrap_or(0);
            let fw = v
                .get("firmware_version")
                .and_then(|x| x.as_str())
                .map(|s| s.trim().to_string());

            let health_pct = pct_used.map(|u| (100u8.saturating_sub(u)) as f64);
            let status = if crit_warn != 0 || media_errors.unwrap_or(0) > 0 {
                "Warning".to_string()
            } else if pct_used.unwrap_or(0) >= 85 {
                "Aged".to_string()
            } else {
                "Verified".to_string()
            };

            if let Some(target) = drives.iter_mut().find(|d| {
                !model_name.is_empty()
                    && (d.model.eq_ignore_ascii_case(&model_name)
                        || d.model.to_ascii_lowercase().contains(&model_name.to_ascii_lowercase())
                        || model_name.to_ascii_lowercase().contains(&d.model.to_ascii_lowercase()))
            }) {
                target.smart_capable = true;
                target.status = status;
                target.health_pct = health_pct;
                target.percentage_used = pct_used;
                target.available_spare_pct = avail_spare;
                target.temperature_c = temp_c;
                target.power_on_hours = poh;
                target.power_cycles = cycles;
                target.data_read_bytes = read_bytes;
                target.data_written_bytes = written_bytes;
                target.media_errors = media_errors;
                target.unsafe_shutdowns = unsafe_sd;
                if target.firmware.is_none() {
                    target.firmware = fw;
                }
                target.capability_note = None;
            } else if !model_name.is_empty() {
                drives.push(SmartDriveInfo {
                    model: model_name,
                    protocol: "NVMe".into(),
                    smart_capable: true,
                    status,
                    health_pct,
                    percentage_used: pct_used,
                    available_spare_pct: avail_spare,
                    temperature_c: temp_c,
                    power_on_hours: poh,
                    power_cycles: cycles,
                    data_read_bytes: read_bytes,
                    data_written_bytes: written_bytes,
                    media_errors,
                    unsafe_shutdowns: unsafe_sd,
                    firmware: fw,
                    capability_note: None,
                });
            }
        }
    }
}
