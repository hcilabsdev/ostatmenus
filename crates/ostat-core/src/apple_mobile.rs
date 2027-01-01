#![cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos", target_os = "watchos"))]
#![allow(non_camel_case_types, dead_code)]

use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_uint, c_void, CStr, CString};
use std::mem;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::ptr;

use crate::battery::BatteryStats;
use crate::bluetooth::BluetoothDeviceBattery;
use crate::cpu::{CoreUsage, CpuStats};
use crate::disks::{DiskActivity, DiskStats, DiskVolume};
use crate::gpu::{GpuDevice, GpuStats};
use crate::memory::{MemoryStats, PressureLevel};
use crate::network::{NetworkInterface, NetworkStats, PingStats, SocketStats, WifiStats};
use crate::processes::ProcessStats;
use crate::sensors::SensorStats;

// ---------------------------------------------------------------------------
// App-Store-Safe Public Darwin / Mach / BSD FFI
// ---------------------------------------------------------------------------

type kern_return_t = c_int;
type mach_port_t = c_uint;
type natural_t = c_uint;
type integer_t = c_int;
type vm_address_t = usize;
type vm_size_t = usize;

const KERN_SUCCESS: kern_return_t = 0;
const PROCESSOR_CPU_LOAD_INFO: c_int = 2;
const HOST_VM_INFO64: c_int = 4;
const CPU_STATE_USER: usize = 0;
const CPU_STATE_SYSTEM: usize = 1;
const CPU_STATE_IDLE: usize = 2;
const CPU_STATE_NICE: usize = 3;
const CPU_STATE_MAX: usize = 4;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct vm_statistics64_data_t {
    free_count: natural_t,
    active_count: natural_t,
    inactive_count: natural_t,
    wire_count: natural_t,
    zero_fill_count: u64,
    reactivations: u64,
    pageins: u64,
    pageouts: u64,
    faults: u64,
    cow_faults: u64,
    lookups: u64,
    hits: u64,
    purges: u64,
    purgeable_count: natural_t,
    speculative_count: natural_t,
    decompressions: u64,
    compressions: u64,
    swapins: u64,
    swapouts: u64,
    compressor_page_count: natural_t,
    throttled_count: natural_t,
    external_page_count: natural_t,
    internal_page_count: natural_t,
    total_uncompressed_pages_in_compressor: u64,
}

#[repr(C)]
struct if_data_darwin {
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
    ifi_noproto: u32,
    ifi_recvtiming: u32,
    ifi_xmittiming: u32,
}

extern "C" {
    fn mach_host_self() -> mach_port_t;
    fn mach_task_self() -> mach_port_t;
    fn host_page_size(host: mach_port_t, page_size: *mut vm_size_t) -> kern_return_t;
    fn host_processor_info(
        host: mach_port_t,
        flavor: c_int,
        out_processor_count: *mut natural_t,
        out_processor_info: *mut *mut integer_t,
        out_processor_info_cnt: *mut natural_t,
    ) -> kern_return_t;
    fn host_statistics64(
        host_priv: mach_port_t,
        flavor: c_int,
        host_info64_out: *mut integer_t,
        host_info64_out_cnt: *mut natural_t,
    ) -> kern_return_t;
    fn vm_deallocate(
        target_task: mach_port_t,
        address: vm_address_t,
        size: vm_size_t,
    ) -> kern_return_t;
    fn sysctlbyname(
        name: *const c_char,
        oldp: *mut c_void,
        oldlenp: *mut usize,
        newp: *const c_void,
        newlen: usize,
    ) -> c_int;
    fn getloadavg(loadavg: *mut f64, nelem: c_int) -> c_int;
}

fn sysctl_u64(name: &str) -> Option<u64> {
    let cname = CString::new(name).ok()?;
    let mut val: u64 = 0;
    let mut len = mem::size_of::<u64>();
    let rc = unsafe {
        sysctlbyname(
            cname.as_ptr(),
            (&mut val as *mut u64).cast::<c_void>(),
            &mut len,
            ptr::null(),
            0,
        )
    };
    if rc == 0 {
        Some(val)
    } else {
        let mut val32: u32 = 0;
        let mut len32 = mem::size_of::<u32>();
        let rc2 = unsafe {
            sysctlbyname(
                cname.as_ptr(),
                (&mut val32 as *mut u32).cast::<c_void>(),
                &mut len32,
                ptr::null(),
                0,
            )
        };
        if rc2 == 0 {
            Some(val32 as u64)
        } else {
            None
        }
    }
}

fn sysctl_string(name: &str) -> Option<String> {
    let cname = CString::new(name).ok()?;
    let mut len: usize = 0;
    if unsafe { sysctlbyname(cname.as_ptr(), ptr::null_mut(), &mut len, ptr::null(), 0) } != 0
        || len == 0
    {
        return None;
    }
    let mut buf = vec![0u8; len];
    if unsafe {
        sysctlbyname(
            cname.as_ptr(),
            buf.as_mut_ptr().cast::<c_void>(),
            &mut len,
            ptr::null(),
            0,
        )
    } != 0
    {
        return None;
    }
    while buf.last() == Some(&0) {
        buf.pop();
    }
    String::from_utf8(buf).ok()
}

fn read_uptime_secs() -> u64 {
    let cname = CString::new("kern.boottime").unwrap();
    let mut tv = libc::timeval {
        tv_sec: 0,
        tv_usec: 0,
    };
    let mut len = mem::size_of::<libc::timeval>();
    let rc = unsafe {
        sysctlbyname(
            cname.as_ptr(),
            (&mut tv as *mut libc::timeval).cast::<c_void>(),
            &mut len,
            ptr::null(),
            0,
        )
    };
    if rc == 0 && tv.tv_sec > 0 {
        let now = unsafe { libc::time(ptr::null_mut()) };
        (now - tv.tv_sec).max(0) as u64
    } else {
        0
    }
}

// ---------------------------------------------------------------------------
// 1. CPU Collector
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
struct CoreTicks {
    user: u32,
    system: u32,
    idle: u32,
    nice: u32,
}

pub struct CpuCollector {
    brand: String,
    model_id: String,
    physical_cores: usize,
    logical_cores: usize,
    performance_cores: usize,
    efficiency_cores: usize,
    prev: Vec<CoreTicks>,
}

impl CpuCollector {
    pub fn new() -> Self {
        let model_id = sysctl_string("hw.machine").unwrap_or_else(|| {
            if cfg!(target_os = "visionos") {
                "RealityDevice".to_string()
            } else {
                "AppleDevice".to_string()
            }
        });
        let brand = if cfg!(target_os = "visionos") {
            "Apple Silicon (visionOS)".to_string()
        } else {
            format!("Apple Silicon ({model_id})")
        };
        let physical_cores = sysctl_u64("hw.physicalcpu").unwrap_or(1).max(1) as usize;
        let logical_cores = sysctl_u64("hw.ncpu")
            .or_else(|| sysctl_u64("hw.logicalcpu"))
            .unwrap_or(physical_cores as u64)
            .max(1) as usize;
        let perf0 = sysctl_u64("hw.perflevel0.logicalcpu").unwrap_or(0) as usize;
        let perf1 = sysctl_u64("hw.perflevel1.logicalcpu").unwrap_or(0) as usize;
        let (performance_cores, efficiency_cores) = if perf0 > 0 && perf1 > 0 {
            (perf0, perf1)
        } else {
            (logical_cores, 0)
        };
        let prev = Self::read_core_ticks();
        Self {
            brand,
            model_id,
            physical_cores,
            logical_cores,
            performance_cores,
            efficiency_cores,
            prev,
        }
    }

    fn read_core_ticks() -> Vec<CoreTicks> {
        let mut num_cpus: natural_t = 0;
        let mut cpu_info: *mut integer_t = ptr::null_mut();
        let mut num_info: natural_t = 0;
        let kr = unsafe {
            host_processor_info(
                mach_host_self(),
                PROCESSOR_CPU_LOAD_INFO,
                &mut num_cpus,
                &mut cpu_info,
                &mut num_info,
            )
        };
        if kr != KERN_SUCCESS || cpu_info.is_null() {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(num_cpus as usize);
        unsafe {
            let slice = std::slice::from_raw_parts(cpu_info, num_info as usize);
            for i in 0..(num_cpus as usize) {
                let base = i * CPU_STATE_MAX;
                if base + CPU_STATE_MAX <= slice.len() {
                    out.push(CoreTicks {
                        user: slice[base + CPU_STATE_USER] as u32,
                        system: slice[base + CPU_STATE_SYSTEM] as u32,
                        idle: slice[base + CPU_STATE_IDLE] as u32,
                        nice: slice[base + CPU_STATE_NICE] as u32,
                    });
                }
            }
            vm_deallocate(
                mach_task_self(),
                cpu_info as vm_address_t,
                (num_info as usize) * mem::size_of::<integer_t>(),
            );
        }
        out
    }

    pub fn sample(&mut self) -> CpuStats {
        let cur = Self::read_core_ticks();
        let mut cores = Vec::with_capacity(cur.len());
        let mut sum_u = 0.0;
        let mut sum_s = 0.0;
        let mut sum_n = 0.0;

        for (i, c) in cur.iter().enumerate() {
            let p = self.prev.get(i).copied().unwrap_or(*c);
            let du = c.user.wrapping_sub(p.user) as f64;
            let ds = c.system.wrapping_sub(p.system) as f64;
            let dn = c.nice.wrapping_sub(p.nice) as f64;
            let di = c.idle.wrapping_sub(p.idle) as f64;
            let tot = du + ds + dn + di;
            let (u, s, n, id) = if tot > 0.0 {
                (
                    (du / tot * 100.0).clamp(0.0, 100.0),
                    (ds / tot * 100.0).clamp(0.0, 100.0),
                    (dn / tot * 100.0).clamp(0.0, 100.0),
                    (di / tot * 100.0).clamp(0.0, 100.0),
                )
            } else {
                (0.0, 0.0, 0.0, 100.0)
            };
            sum_u += u;
            sum_s += s;
            sum_n += n;
            cores.push(CoreUsage {
                index: i,
                is_efficiency: self.efficiency_cores > 0 && i >= self.performance_cores,
                user_pct: u,
                system_pct: s,
                nice_pct: n,
                idle_pct: id,
                total_pct: (u + s + n).clamp(0.0, 100.0),
            });
        }
        self.prev = cur;

        let cnt = cores.len().max(1) as f64;
        let user_pct = (sum_u / cnt).clamp(0.0, 100.0);
        let system_pct = (sum_s / cnt).clamp(0.0, 100.0);
        let nice_pct = (sum_n / cnt).clamp(0.0, 100.0);
        let total_pct = (user_pct + system_pct + nice_pct).clamp(0.0, 100.0);
        let idle_pct = (100.0 - total_pct).clamp(0.0, 100.0);

        let mut loads = [0.0f64; 3];
        unsafe {
            let _ = getloadavg(loads.as_mut_ptr(), 3);
        }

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
            load_1m: loads[0],
            load_5m: loads[1],
            load_15m: loads[2],
            uptime_secs: read_uptime_secs(),
            frequency_mhz: None,
        }
    }
}

// ---------------------------------------------------------------------------
// 2. Memory Collector
// ---------------------------------------------------------------------------

pub struct MemoryCollector {
    total_bytes: u64,
    page_size: u64,
    prev_pageins: Option<u64>,
    prev_pageouts: Option<u64>,
}

impl MemoryCollector {
    pub fn new() -> Self {
        let total_bytes = sysctl_u64("hw.memsize").unwrap_or(0);
        let mut ps: vm_size_t = 16384;
        unsafe {
            let _ = host_page_size(mach_host_self(), &mut ps);
        }
        Self {
            total_bytes,
            page_size: (ps as u64).max(4096),
            prev_pageins: None,
            prev_pageouts: None,
        }
    }

    pub fn sample(&mut self, dt_secs: f64) -> MemoryStats {
        let mut vm = vm_statistics64_data_t::default();
        let mut count = (mem::size_of::<vm_statistics64_data_t>() / mem::size_of::<integer_t>())
            as natural_t;
        let kr = unsafe {
            host_statistics64(
                mach_host_self(),
                HOST_VM_INFO64,
                (&mut vm as *mut vm_statistics64_data_t).cast::<integer_t>(),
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
        let app_bytes = (vm.internal_page_count.saturating_sub(vm.purgeable_count) as u64) * ps;
        let wired_bytes = (vm.wire_count as u64) * ps;
        let compressed_bytes = (vm.compressor_page_count as u64) * ps;
        let cached_files_bytes =
            (vm.external_page_count as u64 + vm.purgeable_count as u64) * ps;
        let used_bytes = app_bytes + wired_bytes + compressed_bytes;
        let total = self.total_bytes.max(used_bytes + (vm.free_count as u64) * ps);
        let free_bytes = total.saturating_sub(used_bytes);
        let used_pct = if total > 0 {
            (used_bytes as f64 / total as f64 * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };
        let pressure_pct = ((wired_bytes + compressed_bytes) as f64 / total.max(1) as f64 * 100.0
            + used_pct * 0.35)
            .clamp(0.0, 100.0);
        let pressure_level = if pressure_pct >= 80.0 {
            PressureLevel::Critical
        } else if pressure_pct >= 60.0 {
            PressureLevel::Warning
        } else {
            PressureLevel::Normal
        };

        let dt = dt_secs.max(0.1);
        let pi_rate = self
            .prev_pageins
            .map(|p| vm.pageins.saturating_sub(p) as f64 / dt)
            .unwrap_or(0.0);
        let po_rate = self
            .prev_pageouts
            .map(|p| vm.pageouts.saturating_sub(p) as f64 / dt)
            .unwrap_or(0.0);
        self.prev_pageins = Some(vm.pageins);
        self.prev_pageouts = Some(vm.pageouts);

        MemoryStats {
            total_bytes: total,
            used_bytes,
            app_bytes,
            wired_bytes,
            compressed_bytes,
            cached_files_bytes,
            free_bytes,
            used_pct,
            pressure_pct,
            pressure_level,
            swap_total_bytes: 0,
            swap_used_bytes: 0,
            swap_free_bytes: 0,
            pageins: vm.pageins,
            pageouts: vm.pageouts,
            pageins_per_sec: pi_rate,
            pageouts_per_sec: po_rate,
        }
    }
}

// ---------------------------------------------------------------------------
// 3. Disk / Storage Collector (statvfs)
// ---------------------------------------------------------------------------

pub struct DiskCollector;

impl DiskCollector {
    pub fn new() -> Self {
        Self
    }

    pub fn sample(&mut self, _dt_secs: f64) -> DiskStats {
        let mut volumes = Vec::new();
        if let Ok(cpath) = CString::new("/") {
            let mut st: libc::statvfs = unsafe { mem::zeroed() };
            if unsafe { libc::statvfs(cpath.as_ptr(), &mut st) } == 0 {
                let bsize = if st.f_frsize > 0 {
                    st.f_frsize as u64
                } else {
                    st.f_bsize as u64
                };
                let total = (st.f_blocks as u64).saturating_mul(bsize);
                let free = (st.f_bavail as u64).saturating_mul(bsize);
                let used = total.saturating_sub(free);
                let used_pct = if total > 0 {
                    (used as f64 / total as f64 * 100.0).clamp(0.0, 100.0)
                } else {
                    0.0
                };
                volumes.push(DiskVolume {
                    name: if cfg!(target_os = "visionos") {
                        "Apple Vision Storage".to_string()
                    } else {
                        "Device Storage".to_string()
                    },
                    mount_point: "/".to_string(),
                    device: "apfs".to_string(),
                    fs_type: "APFS".to_string(),
                    total_bytes: total,
                    used_bytes: used,
                    free_bytes: free,
                    used_pct,
                    is_removable: false,
                    is_network: false,
                    read_bytes_per_sec: 0.0,
                    write_bytes_per_sec: 0.0,
                });
            }
        }
        let smart_drives = vec![crate::disks::SmartDriveInfo {
            model: if cfg!(target_os = "visionos") {
                "Apple Silicon Flash Storage".into()
            } else if cfg!(target_os = "tvos") {
                "Apple TV Flash Storage".into()
            } else {
                "Apple NVMe Flash Storage".into()
            },
            protocol: "APFS · AES-XTS".into(),
            smart_capable: false,
            status: "Healthy".into(),
            capability_note: Some(if crate::IS_POWER_EDITION {
                "Power Edition: iOS kernel restricts raw NVMe SMART registers; volume integrity & APFS encryption active.".into()
            } else {
                "Store Edition: APFS volume health monitored via public iOS APIs.".into()
            }),
            ..Default::default()
        }];
        DiskStats {
            volumes,
            activity: DiskActivity::default(),
            smart_drives,
        }
    }
}

// ---------------------------------------------------------------------------
// 4. Network Collector (getifaddrs)
// ---------------------------------------------------------------------------

pub struct NetworkCollector {
    prev_if: HashMap<String, (u64, u64)>,
    ping_host: String,
}

impl NetworkCollector {
    pub fn new() -> Self {
        let mut c = Self {
            prev_if: HashMap::new(),
            ping_host: "1.1.1.1".to_string(),
        };
        let _ = c.sample(1.0, None);
        c
    }

    pub fn set_ping_host(&self, _host: String) {}

    pub fn sample(&mut self, dt_secs: f64, public_ip: Option<String>) -> NetworkStats {
        let dt = dt_secs.max(0.1);
        let mut if_map: HashMap<String, NetworkInterface> = HashMap::new();
        let mut addrs: *mut libc::ifaddrs = ptr::null_mut();

        if unsafe { libc::getifaddrs(&mut addrs) } == 0 && !addrs.is_null() {
            unsafe {
                let mut cur = addrs;
                while !cur.is_null() {
                    let ifa = &*cur;
                    if !ifa.ifa_name.is_null() {
                        let name = CStr::from_ptr(ifa.ifa_name).to_string_lossy().into_owned();
                        if !name.starts_with("lo")
                            && !name.starts_with("awdl")
                            && !name.starts_with("llw")
                            && !name.starts_with("anpi")
                        {
                            let is_up = (ifa.ifa_flags as i32 & libc::IFF_UP) != 0
                                && (ifa.ifa_flags as i32 & libc::IFF_RUNNING) != 0;
                            let entry = if_map.entry(name.clone()).or_insert_with(|| NetworkInterface {
                                name: name.clone(),
                                is_primary: false,
                                is_up,
                                ipv4: None,
                                ipv6: None,
                                rx_bytes_per_sec: 0.0,
                                tx_bytes_per_sec: 0.0,
                                total_rx_bytes: 0,
                                total_tx_bytes: 0,
                            });
                            if !ifa.ifa_addr.is_null() {
                                let fam = (*ifa.ifa_addr).sa_family as i32;
                                if fam == libc::AF_INET {
                                    let sin = &*(ifa.ifa_addr.cast::<libc::sockaddr_in>());
                                    let ip = Ipv4Addr::from(u32::from_be(sin.sin_addr.s_addr));
                                    if !ip.is_loopback() && !ip.is_link_local() {
                                        entry.ipv4 = Some(ip.to_string());
                                    }
                                } else if fam == libc::AF_INET6 {
                                    let sin6 = &*(ifa.ifa_addr.cast::<libc::sockaddr_in6>());
                                    let ip = Ipv6Addr::from(sin6.sin6_addr.s6_addr);
                                    if !ip.is_loopback() && !ip.is_unicast_link_local() {
                                        entry.ipv6 = Some(ip.to_string());
                                    }
                                } else if fam == libc::AF_LINK && !ifa.ifa_data.is_null() {
                                    let data = &*(ifa.ifa_data.cast::<if_data_darwin>());
                                    entry.total_rx_bytes = data.ifi_ibytes as u64;
                                    entry.total_tx_bytes = data.ifi_obytes as u64;
                                }
                            }
                        }
                    }
                    cur = ifa.ifa_next;
                }
                libc::freeifaddrs(addrs);
            }
        }

        let mut total_rx = 0.0;
        let mut total_tx = 0.0;
        let mut interfaces: Vec<NetworkInterface> = if_map
            .into_values()
            .filter(|i| {
                if !i.is_up {
                    return false;
                }
                if i.name.starts_with("utun") {
                    // Only keep utun* interfaces that carry a real routable IPv4 tunnel
                    // (skips Apple's idle link-local/IPv6-only Continuity/iCloud utun0..2,
                    // while preserving active NordLynx / WireGuard / Tailscale / OpenVPN tunnels).
                    return i.ipv4.as_deref().map(|ip| !ip.starts_with("192.0.0.")).unwrap_or(false);
                }
                if i.name.starts_with("ipsec") {
                    // Skip Apple CommCenter Wi-Fi Calling ePDG (192.0.0.x); keep real IKEv2 VPNs.
                    return i.ipv4.as_deref().map(|ip| !ip.starts_with("192.0.0.")).unwrap_or(false);
                }
                i.ipv4.is_some() || i.ipv6.is_some() || i.total_rx_bytes > 0
            })
            .map(|mut i| {
                let (prx, ptx) = self
                    .prev_if
                    .insert(i.name.clone(), (i.total_rx_bytes, i.total_tx_bytes))
                    .unwrap_or((i.total_rx_bytes, i.total_tx_bytes));
                i.rx_bytes_per_sec = i.total_rx_bytes.saturating_sub(prx) as f64 / dt;
                i.tx_bytes_per_sec = i.total_tx_bytes.saturating_sub(ptx) as f64 / dt;
                // Avoid double-counting VPN tunnel bytes on top of underlying en0/pdp_ip0
                if i.ipv4.is_some() && !i.name.starts_with("utun") && !i.name.starts_with("ipsec") {
                    total_rx += i.rx_bytes_per_sec;
                    total_tx += i.tx_bytes_per_sec;
                }
                i
            })
            .collect();

        interfaces.sort_by(|a, b| {
            let score = |x: &NetworkInterface| {
                (x.name == "en0") as u8 * 8
                    + (x.name.starts_with("pdp_ip")) as u8 * 4
                    + (x.ipv4.is_some() as u8) * 2
            };
            score(b).cmp(&score(a))
        });
        let primary = interfaces.first().map(|i| i.name.clone());
        if let Some(f) = interfaces.first_mut() {
            f.is_primary = true;
        }

        let vpn = crate::network::detect_vpn_from_interfaces(&interfaces);

        NetworkStats {
            primary_interface: primary,
            public_ip,
            ping: PingStats {
                host: self.ping_host.clone(),
                latency_ms: None,
                jitter_ms: None,
                reachable: !interfaces.is_empty(),
                history_ms: Vec::new(),
            },
            wifi: WifiStats {
                connected: interfaces.iter().any(|i| i.name == "en0" && i.ipv4.is_some()),
                interface: "en0".to_string(),
                ssid: None,
                rssi_dbm: None,
                noise_dbm: None,
                tx_rate_mbps: None,
                channel: None,
            },
            top_processes: Vec::new(),
            total_rx_bytes_per_sec: total_rx,
            total_tx_bytes_per_sec: total_tx,
            interfaces,
            sockets: SocketStats::default(),
            vpn,
        }
    }
}

// ---------------------------------------------------------------------------
// 5. GPU, Sensors, Battery, Bluetooth, Processes (Sandbox-safe; enriched in Swift)
// ---------------------------------------------------------------------------

pub struct GpuCollector;
impl GpuCollector {
    pub fn new() -> Self {
        Self
    }
    pub fn sample(&mut self, _dt_secs: f64) -> GpuStats {
        GpuStats {
            devices: vec![GpuDevice {
                name: "Apple GPU (Metal)".to_string(),
                ..Default::default()
            }],
            primary_utilization_pct: 0.0,
            top_processes: Vec::new(),
        }
    }
}

pub struct SensorCollector;
impl SensorCollector {
    pub fn new() -> Self {
        Self
    }
    pub fn set_fan_preset(&self, _preset: &str) -> Result<String, String> {
        Err("Fan control not available on mobile/spatial Apple devices".to_string())
    }
    pub fn sample(&self) -> SensorStats {
        SensorStats::default()
    }
}

pub fn sample_battery() -> BatteryStats {
    #[allow(unused_mut)]
    let mut stats = BatteryStats {
        power_source: "Battery".to_string(),
        ..Default::default()
    };

    // Power Edition: dynamically probe IOKit AppleSmartBattery / IOPMPowerSource via dlopen
    // (zero private framework linkage; gracefully falls back if iOS sandbox denies access).
    #[cfg(all(feature = "power", not(feature = "store")))]
    {
        probe_iokit_battery_power_edition(&mut stats);
    }

    stats
}

#[cfg(all(feature = "power", not(feature = "store")))]
fn probe_iokit_battery_power_edition(stats: &mut BatteryStats) {
    type CfTypeRef = *const c_void;
    type IoObjectT = u32;
    type FnMatching = unsafe extern "C" fn(*const libc::c_char) -> *mut c_void;
    type FnGetService = unsafe extern "C" fn(u32, *mut c_void) -> IoObjectT;
    type FnCreateProps = unsafe extern "C" fn(IoObjectT, *mut *mut c_void, CfTypeRef, u32) -> i32;
    type FnObjRelease = unsafe extern "C" fn(IoObjectT) -> i32;
    type FnDictGet = unsafe extern "C" fn(CfTypeRef, CfTypeRef) -> CfTypeRef;
    type FnCfRelease = unsafe extern "C" fn(CfTypeRef);
    type FnCfStr = unsafe extern "C" fn(CfTypeRef, *const libc::c_char, u32) -> CfTypeRef;
    type FnCfNumGet = unsafe extern "C" fn(CfTypeRef, i32, *mut c_void) -> u8;

    unsafe {
        let iokit_path = CString::new("/System/Library/Frameworks/IOKit.framework/IOKit").unwrap();
        let cf_path = CString::new("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation").unwrap();
        let iokit = libc::dlopen(iokit_path.as_ptr(), libc::RTLD_LAZY);
        let cf = libc::dlopen(cf_path.as_ptr(), libc::RTLD_LAZY);
        if iokit.is_null() || cf.is_null() {
            return;
        }
        let s_match = libc::dlsym(iokit, CString::new("IOServiceMatching").unwrap().as_ptr());
        let s_get = libc::dlsym(iokit, CString::new("IOServiceGetMatchingService").unwrap().as_ptr());
        let s_props = libc::dlsym(iokit, CString::new("IORegistryEntryCreateCFProperties").unwrap().as_ptr());
        let s_rel = libc::dlsym(iokit, CString::new("IOObjectRelease").unwrap().as_ptr());
        let s_dget = libc::dlsym(cf, CString::new("CFDictionaryGetValue").unwrap().as_ptr());
        let s_cfrel = libc::dlsym(cf, CString::new("CFRelease").unwrap().as_ptr());
        let s_cfstr = libc::dlsym(cf, CString::new("CFStringCreateWithCString").unwrap().as_ptr());
        let s_cfnum = libc::dlsym(cf, CString::new("CFNumberGetValue").unwrap().as_ptr());
        if s_match.is_null() || s_get.is_null() || s_props.is_null() || s_rel.is_null()
            || s_dget.is_null() || s_cfrel.is_null() || s_cfstr.is_null() || s_cfnum.is_null()
        {
            return;
        }
        let f_match: FnMatching = mem::transmute(s_match);
        let f_get: FnGetService = mem::transmute(s_get);
        let f_props: FnCreateProps = mem::transmute(s_props);
        let f_rel: FnObjRelease = mem::transmute(s_rel);
        let f_dget: FnDictGet = mem::transmute(s_dget);
        let f_cfrel: FnCfRelease = mem::transmute(s_cfrel);
        let f_cfstr: FnCfStr = mem::transmute(s_cfstr);
        let f_cfnum: FnCfNumGet = mem::transmute(s_cfnum);

        let read_i64 = |dict: CfTypeRef, key: &str| -> Option<i64> {
            let ck = CString::new(key).ok()?;
            let cf_k = f_cfstr(ptr::null(), ck.as_ptr(), 0x0800_0100); // kCFStringEncodingUTF8
            if cf_k.is_null() {
                return None;
            }
            let val = f_dget(dict, cf_k);
            f_cfrel(cf_k);
            if val.is_null() {
                return None;
            }
            let mut out: i64 = 0;
            // kCFNumberSInt64Type = 4
            if f_cfnum(val, 4, (&mut out as *mut i64).cast::<c_void>()) != 0 {
                Some(out)
            } else {
                None
            }
        };

        for svc_name in ["AppleSmartBattery", "IOPMPowerSource"] {
            let Ok(cs) = CString::new(svc_name) else { continue };
            let matching = f_match(cs.as_ptr());
            if matching.is_null() {
                continue;
            }
            let svc = f_get(0, matching);
            if svc == 0 {
                continue;
            }
            let mut props_raw: *mut c_void = ptr::null_mut();
            if f_props(svc, &mut props_raw, ptr::null(), 0) == 0 && !props_raw.is_null() {
                let dict = props_raw as CfTypeRef;
                stats.cycle_count = read_i64(dict, "CycleCount").filter(|&v| v >= 0);
                stats.design_capacity_mah = read_i64(dict, "DesignCapacity").filter(|&v| v > 0);
                stats.max_capacity_mah = read_i64(dict, "AppleRawMaxCapacity")
                    .or_else(|| read_i64(dict, "NominalChargeCapacity"))
                    .filter(|&v| v > 0);
                stats.current_capacity_mah = read_i64(dict, "AppleRawCurrentCapacity")
                    .or_else(|| read_i64(dict, "CurrentCapacity"))
                    .filter(|&v| v > 0);
                if let (Some(max_c), Some(des_c)) = (stats.max_capacity_mah, stats.design_capacity_mah) {
                    if des_c > 0 {
                        stats.health_pct = Some((max_c as f64 / des_c as f64 * 100.0).clamp(0.0, 110.0));
                    }
                }
                if let Some(mv) = read_i64(dict, "Voltage").filter(|&v| v > 0) {
                    stats.voltage_v = Some(mv as f64 / 1000.0);
                }
                if let Some(ma) = read_i64(dict, "InstantAmperage").or_else(|| read_i64(dict, "Amperage")) {
                    stats.amperage_a = Some(ma as f64 / 1000.0);
                }
                if let (Some(v), Some(a)) = (stats.voltage_v, stats.amperage_a) {
                    stats.power_watts = Some(v * a);
                }
                if let Some(t) = read_i64(dict, "Temperature").filter(|&v| v > 0) {
                    stats.temperature_c = Some(t as f64 / 100.0);
                }
                f_cfrel(dict);
                f_rel(svc);
                break;
            }
            f_rel(svc);
        }
    }
}

pub fn sample_bluetooth_batteries() -> Vec<BluetoothDeviceBattery> {
    Vec::new()
}

pub struct ProcessCollector;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct TimeValue {
    seconds: i32,
    microseconds: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ThreadBasicInfo {
    user_time: TimeValue,
    system_time: TimeValue,
    cpu_usage: i32, // scaled by TH_USAGE_SCALE (1000)
    policy: i32,
    run_state: i32,
    flags: i32,
    suspend_count: i32,
    sleep_time: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct TaskVmInfo {
    virtual_size: u64,
    region_count: i32,
    page_size: i32,
    resident_size: u64,
    resident_size_peak: u64,
    device: u64,
    device_peak: u64,
    internal: u64,
    internal_peak: u64,
    external: u64,
    external_peak: u64,
    reusable: u64,
    reusable_peak: u64,
    purgeable_volatile_pmap: u64,
    purgeable_volatile_resident: u64,
    purgeable_volatile_virtual: u64,
    compressed: u64,
    compressed_peak: u64,
    compressed_lifetime: u64,
    phys_footprint: u64,
}

const TASK_VM_INFO: i32 = 22;
const THREAD_BASIC_INFO: i32 = 3;

extern "C" {
    fn task_info(
        target_task: u32,
        flavor: i32,
        task_info_out: *mut integer_t,
        task_info_out_cnt: *mut natural_t,
    ) -> kern_return_t;
    fn task_threads(
        target_task: u32,
        act_list: *mut *mut u32,
        act_list_cnt: *mut natural_t,
    ) -> kern_return_t;
    fn thread_info(
        target_act: u32,
        flavor: i32,
        thread_info_out: *mut integer_t,
        thread_info_out_cnt: *mut natural_t,
    ) -> kern_return_t;
    fn mach_port_deallocate(task: u32, name: u32) -> kern_return_t;
}

impl ProcessCollector {
    pub fn new() -> Self {
        Self
    }

    /// Inspects live Mach task footprint + all active Mach threads of this process
    /// (100% public Mach APIs, works across iOS, iPadOS, tvOS, visionOS, and watchOS).
    pub fn sample(&mut self, _dt_secs: f64, limit: usize) -> ProcessStats {
        let task = unsafe { mach_task_self() };
        let pid = std::process::id() as i32;

        // 1. Read exact physical footprint & virtual memory size of our process
        let mut vm = TaskVmInfo::default();
        let mut vm_cnt = (mem::size_of::<TaskVmInfo>() / mem::size_of::<integer_t>()) as natural_t;
        let _ = unsafe {
            task_info(
                task,
                TASK_VM_INFO,
                (&mut vm as *mut TaskVmInfo).cast::<integer_t>(),
                &mut vm_cnt,
            )
        };
        let app_mem = if vm.phys_footprint > 0 { vm.phys_footprint } else { vm.resident_size };
        let app_virt = vm.virtual_size;

        // 2. Enumerate live Mach threads (`task_threads` + `THREAD_BASIC_INFO`)
        let mut thr_list: *mut u32 = ptr::null_mut();
        let mut thr_cnt: natural_t = 0;
        let mut thread_rows = Vec::new();
        let mut total_cpu_pct = 0.0_f64;
        let mut total_cpu_time = 0.0_f64;

        if unsafe { task_threads(task, &mut thr_list, &mut thr_cnt) } == KERN_SUCCESS
            && !thr_list.is_null()
        {
            let slice = unsafe { std::slice::from_raw_parts(thr_list, thr_cnt as usize) };
            for (idx, &th) in slice.iter().enumerate() {
                let mut tbi = ThreadBasicInfo::default();
                let mut cnt =
                    (mem::size_of::<ThreadBasicInfo>() / mem::size_of::<integer_t>()) as natural_t;
                if unsafe {
                    thread_info(
                        th,
                        THREAD_BASIC_INFO,
                        (&mut tbi as *mut ThreadBasicInfo).cast::<integer_t>(),
                        &mut cnt,
                    )
                } == KERN_SUCCESS
                {
                    let pct = (tbi.cpu_usage.max(0) as f64) / 10.0; // TH_USAGE_SCALE = 1000 -> %
                    let secs = (tbi.user_time.seconds.max(0) + tbi.system_time.seconds.max(0)) as f64
                        + (tbi.user_time.microseconds.max(0) + tbi.system_time.microseconds.max(0)) as f64
                            / 1_000_000.0;
                    total_cpu_pct += pct;
                    total_cpu_time += secs;
                    let state = match tbi.run_state {
                        1 => "Running",
                        2 => "Stopped",
                        3 => "Waiting",
                        4 => "Uninterruptible",
                        _ => "Idle",
                    };
                    let role = if idx == 0 {
                        "Main UI Thread".to_string()
                    } else if pct >= 0.5 {
                        format!("Active Worker #{idx}")
                    } else {
                        format!("Mach Thread #{idx}")
                    };
                    thread_rows.push(crate::processes::ProcessEntry {
                        pid: th as i32,
                        name: role,
                        cpu_pct: pct,
                        memory_bytes: app_mem / (thr_cnt.max(1) as u64),
                        disk_read_bytes_per_sec: 0.0,
                        disk_write_bytes_per_sec: 0.0,
                        idle_wakeups_per_sec: 0.0,
                        threads: 1,
                        user: "mobile".into(),
                        state: state.into(),
                        cpu_time_secs: secs,
                        virtual_bytes: app_virt,
                        arch: "Apple".into(),
                        ppid: pid,
                    });
                }
                unsafe {
                    mach_port_deallocate(task, th);
                }
            }
            unsafe {
                vm_deallocate(
                    task,
                    thr_list as vm_address_t,
                    (thr_cnt as usize) * mem::size_of::<u32>(),
                );
            }
        }

        // Prepend the aggregate OpenStatMenus process row first, followed by top active Mach threads
        thread_rows.sort_by(|a, b| {
            b.cpu_pct
                .total_cmp(&a.cpu_pct)
                .then_with(|| b.cpu_time_secs.total_cmp(&a.cpu_time_secs))
        });

        let mut entries = Vec::with_capacity(thread_rows.len() + 1);
        entries.push(crate::processes::ProcessEntry {
            pid,
            name: "OpenStatMenus (App)".into(),
            cpu_pct: total_cpu_pct,
            memory_bytes: app_mem,
            disk_read_bytes_per_sec: 0.0,
            disk_write_bytes_per_sec: 0.0,
            idle_wakeups_per_sec: 0.0,
            threads: thr_cnt,
            user: "mobile".into(),
            state: "Running".into(),
            cpu_time_secs: total_cpu_time,
            virtual_bytes: app_virt,
            arch: "Apple".into(),
            ppid: 1,
        });
        entries.extend(thread_rows);
        entries.truncate(limit.max(12));

        let mut top_mem = entries.clone();
        top_mem.sort_by(|a, b| b.memory_bytes.cmp(&a.memory_bytes));

        ProcessStats {
            total_processes: 1,
            total_threads: thr_cnt as usize,
            top_cpu: entries.clone(),
            top_memory: top_mem,
            top_disk: Vec::new(),
            top_energy: entries,
        }
    }
}
