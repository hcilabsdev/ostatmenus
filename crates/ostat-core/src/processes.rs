use serde::{Deserialize, Serialize};
#[cfg(target_os = "macos")]
use std::collections::HashMap;
#[cfg(target_os = "macos")]
use std::ffi::c_void;
#[cfg(target_os = "macos")]
use std::mem;
#[cfg(target_os = "macos")]
use std::ptr;

#[cfg(target_os = "macos")]
use crate::sys::mach::{c_char_array_to_string, timebase_ns_factor};

#[cfg(target_os = "macos")]
const PROC_PIDTASKALLINFO: libc::c_int = 2;
#[cfg(target_os = "macos")]
const RUSAGE_INFO_V4: libc::c_int = 4;

#[cfg(target_os = "macos")]
extern "C" {
    fn proc_listallpids(buffer: *mut c_void, buffersize: libc::c_int) -> libc::c_int;
    fn proc_pidinfo(
        pid: libc::c_int,
        flavor: libc::c_int,
        arg: u64,
        buffer: *mut c_void,
        buffersize: libc::c_int,
    ) -> libc::c_int;
    fn proc_pid_rusage(
        pid: libc::c_int,
        flavor: libc::c_int,
        buffer: *mut c_void,
    ) -> libc::c_int;
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProcessEntry {
    pub pid: i32,
    pub name: String,
    pub cpu_pct: f64,
    pub memory_bytes: u64,
    pub disk_read_bytes_per_sec: f64,
    pub disk_write_bytes_per_sec: f64,
    pub idle_wakeups_per_sec: f64,
    #[serde(default)]
    pub threads: u32,
    #[serde(default)]
    pub user: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub cpu_time_secs: f64,
    #[serde(default)]
    pub virtual_bytes: u64,
    #[serde(default)]
    pub arch: String,
    #[serde(default)]
    pub ppid: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProcessStats {
    pub total_processes: usize,
    #[serde(default)]
    pub total_threads: usize,
    pub top_cpu: Vec<ProcessEntry>,
    pub top_memory: Vec<ProcessEntry>,
    pub top_disk: Vec<ProcessEntry>,
    pub top_energy: Vec<ProcessEntry>,
}

#[cfg(any(target_os = "linux", target_os = "android"))]
pub use crate::linux::ProcessCollector;
#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos", target_os = "watchos"))]
pub use crate::apple_mobile::ProcessCollector;
#[cfg(target_os = "windows")]
pub use crate::windows::ProcessCollector;

#[cfg(target_os = "macos")]
#[derive(Clone, Copy)]
struct PrevProc {
    cpu_ns: u64,
    disk_read: u64,
    disk_write: u64,
    wakeups: u64,
}

#[cfg(target_os = "macos")]
pub struct ProcessCollector {
    timebase_ns: f64,
    prev: HashMap<i32, PrevProc>,
    uid_cache: HashMap<u32, String>,
}

#[cfg(target_os = "macos")]
impl ProcessCollector {
    pub fn new() -> Self {
        let mut c = Self {
            timebase_ns: timebase_ns_factor(),
            prev: HashMap::new(),
            uid_cache: HashMap::new(),
        };
        let _ = c.sample(0.0, 16);
        c
    }

    fn resolve_user(&mut self, uid: u32) -> String {
        if let Some(u) = self.uid_cache.get(&uid) {
            return u.clone();
        }
        let name = unsafe {
            let pw = libc::getpwuid(uid);
            if !pw.is_null() && !(*pw).pw_name.is_null() {
                std::ffi::CStr::from_ptr((*pw).pw_name)
                    .to_string_lossy()
                    .to_string()
            } else {
                format!("uid:{uid}")
            }
        };
        self.uid_cache.insert(uid, name.clone());
        name
    }

    pub fn sample(&mut self, dt_secs: f64, top_n: usize) -> ProcessStats {
        let count = unsafe { proc_listallpids(ptr::null_mut(), 0) };
        if count <= 0 {
            return ProcessStats::default();
        }
        let mut pids = vec![0i32; (count as usize) + 64];
        let actual = unsafe {
            proc_listallpids(
                pids.as_mut_ptr().cast::<c_void>(),
                (pids.len() * mem::size_of::<i32>()) as libc::c_int,
            )
        };
        if actual <= 0 {
            return ProcessStats::default();
        }
        let pid_count = (actual as usize).min(pids.len());

        let mut next_prev = HashMap::with_capacity(pid_count);
        let mut entries = Vec::with_capacity(pid_count);

        for &pid in &pids[..pid_count] {
            if pid <= 0 {
                continue;
            }
            let mut info: libc::proc_taskallinfo = unsafe { mem::zeroed() };
            let ret = unsafe {
                proc_pidinfo(
                    pid,
                    PROC_PIDTASKALLINFO,
                    0,
                    (&mut info as *mut libc::proc_taskallinfo).cast::<c_void>(),
                    mem::size_of::<libc::proc_taskallinfo>() as libc::c_int,
                )
            };
            if ret as usize != mem::size_of::<libc::proc_taskallinfo>() {
                continue;
            }

            let mut name = c_char_array_to_string(&info.pbsd.pbi_name);
            if name.is_empty() {
                name = c_char_array_to_string(&info.pbsd.pbi_comm);
            }
            if name.is_empty() {
                continue;
            }

            let mut rusage: libc::rusage_info_v4 = unsafe { mem::zeroed() };
            let has_rusage = unsafe {
                proc_pid_rusage(
                    pid,
                    RUSAGE_INFO_V4,
                    (&mut rusage as *mut libc::rusage_info_v4).cast::<c_void>(),
                ) == 0
            };

            let cpu_ticks = info.ptinfo.pti_total_user + info.ptinfo.pti_total_system;
            let cpu_ns = (cpu_ticks as f64 * self.timebase_ns) as u64;
            let mem_bytes = if has_rusage && rusage.ri_phys_footprint > 0 {
                rusage.ri_phys_footprint
            } else {
                info.ptinfo.pti_resident_size
            };
            let disk_read = if has_rusage { rusage.ri_diskio_bytesread } else { 0 };
            let disk_write = if has_rusage { rusage.ri_diskio_byteswritten } else { 0 };
            let wakeups = if has_rusage {
                rusage.ri_pkg_idle_wkups + rusage.ri_interrupt_wkups
            } else {
                0
            };

            let (cpu_pct, disk_r_rate, disk_w_rate, wakeup_rate) =
                if dt_secs > 0.05 {
                    if let Some(p) = self.prev.get(&pid) {
                        let dcpu = cpu_ns.saturating_sub(p.cpu_ns) as f64;
                        let pct = (dcpu / (dt_secs * 1e9)) * 100.0;
                        let dr = disk_read.saturating_sub(p.disk_read) as f64 / dt_secs;
                        let dw = disk_write.saturating_sub(p.disk_write) as f64 / dt_secs;
                        let dwk = wakeups.saturating_sub(p.wakeups) as f64 / dt_secs;
                        (pct, dr, dw, dwk)
                    } else {
                        (0.0, 0.0, 0.0, 0.0)
                    }
                } else {
                    (0.0, 0.0, 0.0, 0.0)
                };

            next_prev.insert(
                pid,
                PrevProc {
                    cpu_ns,
                    disk_read,
                    disk_write,
                    wakeups,
                },
            );

            let user = self.resolve_user(info.pbsd.pbi_uid);
            let state = match info.pbsd.pbi_status {
                1 => "Idle",
                2 => if cpu_pct >= 0.3 { "Running" } else { "Sleeping" },
                3 => "Sleeping",
                4 => "Stopped",
                5 => "Zombie",
                _ => if cpu_pct >= 0.3 { "Running" } else { "Sleeping" },
            };
            let arch = if cfg!(target_arch = "aarch64") { "Apple" } else { "Intel" };

            entries.push(ProcessEntry {
                pid,
                name,
                cpu_pct,
                memory_bytes: mem_bytes,
                disk_read_bytes_per_sec: disk_r_rate,
                disk_write_bytes_per_sec: disk_w_rate,
                idle_wakeups_per_sec: wakeup_rate,
                threads: info.ptinfo.pti_threadnum.max(0) as u32,
                user,
                state: state.to_string(),
                cpu_time_secs: cpu_ns as f64 / 1e9,
                virtual_bytes: info.ptinfo.pti_virtual_size,
                arch: arch.to_string(),
                ppid: info.pbsd.pbi_ppid as i32,
            });
        }

        self.prev = next_prev;
        let total_processes = entries.len();
        let total_threads: usize = entries.iter().map(|e| e.threads as usize).sum();

        let mut top_cpu = entries.clone();
        top_cpu.sort_by(|a, b| b.cpu_pct.total_cmp(&a.cpu_pct));
        top_cpu.truncate(top_n);

        let mut top_memory = entries.clone();
        top_memory.sort_by(|a, b| b.memory_bytes.cmp(&a.memory_bytes));
        top_memory.truncate(top_n);

        let mut top_disk = entries.clone();
        top_disk.sort_by(|a, b| {
            (b.disk_read_bytes_per_sec + b.disk_write_bytes_per_sec)
                .total_cmp(&(a.disk_read_bytes_per_sec + a.disk_write_bytes_per_sec))
        });
        top_disk.truncate(top_n);

        let mut top_energy = entries;
        top_energy.sort_by(|a, b| {
            (b.cpu_pct + b.idle_wakeups_per_sec * 0.05)
                .total_cmp(&(a.cpu_pct + a.idle_wakeups_per_sec * 0.05))
        });
        top_energy.truncate(top_n);

        ProcessStats {
            total_processes,
            total_threads,
            top_cpu,
            top_memory,
            top_disk,
            top_energy,
        }
    }
}
