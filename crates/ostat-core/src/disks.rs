use serde::{Deserialize, Serialize};
#[cfg(target_os = "macos")]
use std::collections::HashMap;
#[cfg(target_os = "macos")]
use std::ffi::{c_void, CString};
#[cfg(target_os = "macos")]
use std::ptr;

#[cfg(target_os = "macos")]
use crate::sys::cf::{cf_dict_get, cf_dict_get_i64, kCFAllocatorDefault, CfRef};
#[cfg(target_os = "macos")]
use crate::sys::iokit::{
    io_iterator_t, kIOMainPortDefault, IOIteratorNext, IORegistryEntryCreateCFProperties,
    IORegistryEntryGetName, IOServiceGetMatchingServices, IOServiceMatching, IoObj, KERN_SUCCESS,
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
#[derive(Clone, Copy, Default)]
struct RawIoCounters {
    read_bytes: u64,
    write_bytes: u64,
    read_ops: u64,
    write_ops: u64,
    read_time_ns: u64,
    write_time_ns: u64,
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

                map.insert(
                    key,
                    RawIoCounters {
                        read_bytes,
                        write_bytes,
                        read_ops,
                        write_ops,
                        read_time_ns,
                        write_time_ns,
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
            });
        }

        volumes.sort_by(|a, b| {
            let a_root = a.mount_point == "/";
            let b_root = b.mount_point == "/";
            b_root.cmp(&a_root).then_with(|| a.name.cmp(&b.name))
        });
        volumes
    }

    pub fn sample(&mut self, dt_secs: f64) -> DiskStats {
        let volumes = Self::read_mounted_volumes();
        let curr = Self::read_block_storage_counters();

        let mut d_read_bytes: u64 = 0;
        let mut d_write_bytes: u64 = 0;
        let mut d_read_ops: u64 = 0;
        let mut d_write_ops: u64 = 0;
        let mut d_read_ns: u64 = 0;
        let mut d_write_ns: u64 = 0;
        let mut total_read_bytes: u64 = 0;
        let mut total_write_bytes: u64 = 0;

        for (k, c) in &curr {
            total_read_bytes = total_read_bytes.saturating_add(c.read_bytes);
            total_write_bytes = total_write_bytes.saturating_add(c.write_bytes);
            if let Some(p) = self.prev_counters.get(k) {
                d_read_bytes = d_read_bytes.saturating_add(c.read_bytes.saturating_sub(p.read_bytes));
                d_write_bytes =
                    d_write_bytes.saturating_add(c.write_bytes.saturating_sub(p.write_bytes));
                d_read_ops = d_read_ops.saturating_add(c.read_ops.saturating_sub(p.read_ops));
                d_write_ops = d_write_ops.saturating_add(c.write_ops.saturating_sub(p.write_ops));
                d_read_ns = d_read_ns.saturating_add(c.read_time_ns.saturating_sub(p.read_time_ns));
                d_write_ns =
                    d_write_ns.saturating_add(c.write_time_ns.saturating_sub(p.write_time_ns));
            }
        }
        self.prev_counters = curr;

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
                let model = if !dev_chars.is_null() {
                    crate::sys::cf::cf_dict_get_string(dev_chars, "Product Name")
                        .unwrap_or_default()
                        .trim()
                        .to_string()
                } else {
                    String::new()
                };
                if model.is_empty() {
                    continue;
                }
                let protocol = if !proto_chars.is_null() {
                    crate::sys::cf::cf_dict_get_string(proto_chars, "Physical Interconnect")
                        .unwrap_or_else(|| "Internal".to_string())
                } else {
                    "Internal".to_string()
                };
                let smart_capable = crate::sys::cf::cf_dict_get_bool(props.as_ptr(), "SMART Capable")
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
                });
            }
        }
        drives
    }
}
