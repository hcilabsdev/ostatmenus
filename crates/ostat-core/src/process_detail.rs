//! On-demand Deep Process Inspector.
//!
//! Strictly ON-DEMAND — never runs on background telemetry ticks (0% background overhead).
//! When a user clicks any process row (or calls `ostatmenus proc <pid>` / MCP `inspect_process`),
//! gathers everything available from the OS for that exact PID:
//! identity, ancestor & child tree, full command line, executable path, CWD, architecture/Rosetta,
//! code signature & bundle ID, CPU/memory/peak RAM/disk I/O/faults/context-switches/wakeups,
//! open file descriptors, open TCP/UDP sockets, and secret-redacted environment variables.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::time::Instant;

use crate::format::{format_bytes, format_rate, format_uptime};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProcessRef {
    pub pid: i32,
    pub name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProcessFileEntry {
    pub fd: String,
    pub kind: String,
    pub access: String,
    pub path: String,
    pub is_locked: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProcessSocketEntry {
    pub protocol: String,
    pub local: String,
    pub remote: String,
    pub state: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProcessDetail {
    pub pid: i32,
    pub ppid: i32,
    pub parent_name: String,
    pub name: String,
    pub user: String,
    pub uid: u32,
    pub gid: u32,
    pub state: String,
    pub arch: String,
    pub nice: i32,
    pub priority: i32,
    pub start_time_unix: i64,
    pub uptime_secs: u64,
    pub exe_path: String,
    pub cwd: String,
    pub cmdline: String,
    pub args: Vec<String>,
    pub bundle_id: Option<String>,
    pub bundle_version: Option<String>,
    pub signing_authority: Option<String>,
    pub team_id: Option<String>,
    pub is_hardened: Option<bool>,
    pub is_sandboxed: Option<bool>,
    // CPU & Scheduling
    pub cpu_pct: f64,
    pub user_time_secs: f64,
    pub system_time_secs: f64,
    pub total_cpu_secs: f64,
    pub threads: u32,
    pub context_switches: u64,
    pub syscalls_mach: u64,
    pub syscalls_unix: u64,
    pub page_faults: u64,
    pub cow_faults: u64,
    pub pageins: u64,
    pub idle_wakeups: u64,
    pub interrupt_wakeups: u64,
    // Memory
    pub phys_footprint_bytes: u64,
    pub peak_phys_footprint_bytes: u64,
    pub rss_bytes: u64,
    pub virtual_bytes: u64,
    pub wired_bytes: u64,
    // Disk I/O
    pub disk_read_bytes_total: u64,
    pub disk_write_bytes_total: u64,
    pub disk_read_rate: f64,
    pub disk_write_rate: f64,
    // Lineage
    pub ancestors: Vec<ProcessRef>,
    pub children: Vec<ProcessRef>,
    // Open FDs & Sockets
    pub total_fds: usize,
    pub open_files: Vec<ProcessFileEntry>,
    pub total_sockets: usize,
    pub sockets: Vec<ProcessSocketEntry>,
    // Environment (secrets auto-redacted)
    pub total_env_vars: usize,
    pub env_preview: Vec<(String, String)>,
    // Metadata
    pub captured_at: DateTime<Utc>,
    pub scan_ms: u64,
}

impl ProcessDetail {
    /// Merge live rate metrics (CPU%, disk R/W rates) from the latest `ProcessEntry` snapshot
    /// so instantaneous deltas match the main process list.
    pub fn merge_live_rates(&mut self, entry: &crate::processes::ProcessEntry) {
        self.cpu_pct = entry.cpu_pct;
        self.disk_read_rate = entry.disk_read_bytes_per_sec;
        self.disk_write_rate = entry.disk_write_bytes_per_sec;
        if self.name.is_empty() {
            self.name = entry.name.clone();
        }
        if self.user.is_empty() {
            self.user = entry.user.clone();
        }
        if self.threads == 0 {
            self.threads = entry.threads;
        }
    }

    /// Build a clean, copy-ready engineering dossier of everything discovered about this process.
    pub fn format_dossier(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "Process: {} (PID {})\n",
            self.name, self.pid
        ));
        out.push_str(&format!(
            "User: {} (uid:{}, gid:{}) · State: {} · Arch: {} · Nice: {} · Uptime: {}\n",
            self.user,
            self.uid,
            self.gid,
            self.state,
            self.arch,
            self.nice,
            format_uptime(self.uptime_secs),
        ));
        if !self.parent_name.is_empty() || self.ppid > 0 {
            out.push_str(&format!("Parent: {} (PPID {})\n", self.parent_name, self.ppid));
        }
        if !self.ancestors.is_empty() {
            let chain: Vec<String> = self
                .ancestors
                .iter()
                .map(|a| format!("{} ({})", a.name, a.pid))
                .collect();
            out.push_str(&format!("Lineage: {} → {} ({})\n", chain.join(" → "), self.name, self.pid));
        }
        if !self.exe_path.is_empty() {
            out.push_str(&format!("Executable: {}\n", self.exe_path));
        }
        if !self.cwd.is_empty() {
            out.push_str(&format!("Working Dir: {}\n", self.cwd));
        }
        if !self.cmdline.is_empty() {
            out.push_str(&format!("Command: {}\n", self.cmdline));
        }
        if let Some(bid) = &self.bundle_id {
            out.push_str(&format!(
                "Bundle: {}{}\n",
                bid,
                self.bundle_version
                    .as_deref()
                    .map(|v| format!(" v{v}"))
                    .unwrap_or_default()
            ));
        }
        if let Some(sig) = &self.signing_authority {
            out.push_str(&format!(
                "Signing: {}{}{}\n",
                sig,
                self.team_id
                    .as_deref()
                    .map(|t| format!(" ({t})"))
                    .unwrap_or_default(),
                if self.is_hardened == Some(true) { " · Hardened" } else { "" }
            ));
        }
        out.push_str(&format!(
            "CPU: {:.1}% · Total {:.1}s (User {:.1}s / Sys {:.1}s) · {} threads · {} ctx switches\n",
            self.cpu_pct,
            self.total_cpu_secs,
            self.user_time_secs,
            self.system_time_secs,
            self.threads,
            self.context_switches,
        ));
        out.push_str(&format!(
            "Memory: Footprint {} · Peak {} · RSS {} · Virtual {}\n",
            format_bytes(self.phys_footprint_bytes),
            format_bytes(self.peak_phys_footprint_bytes),
            format_bytes(self.rss_bytes),
            format_bytes(self.virtual_bytes),
        ));
        out.push_str(&format!(
            "Disk I/O: Total Read {} / Write {} · Live R {} / W {}\n",
            format_bytes(self.disk_read_bytes_total),
            format_bytes(self.disk_write_bytes_total),
            format_rate(self.disk_read_rate),
            format_rate(self.disk_write_rate),
        ));
        out.push_str(&format!(
            "Open FDs: {} ({} files shown) · Sockets: {} · Children: {} · Env Vars: {}\n",
            self.total_fds,
            self.open_files.len(),
            self.total_sockets,
            self.children.len(),
            self.total_env_vars,
        ));
        if !self.sockets.is_empty() {
            out.push_str("\nSockets:\n");
            for s in self.sockets.iter().take(12) {
                if s.remote.is_empty() {
                    out.push_str(&format!("  {} {} [{}]\n", s.protocol, s.local, s.state));
                } else {
                    out.push_str(&format!("  {} {} -> {} [{}]\n", s.protocol, s.local, s.remote, s.state));
                }
            }
        }
        if !self.open_files.is_empty() {
            out.push_str("\nOpen Files:\n");
            for f in self.open_files.iter().take(12) {
                out.push_str(&format!("  [fd:{} {}] {}\n", f.fd, f.access, f.path));
            }
        }
        out
    }
}

/// Auto-redact sensitive environment variable values before displaying or exporting.
pub fn redact_env_value(key: &str, val: &str) -> String {
    let upper = key.to_ascii_uppercase();
    const SENSITIVE_MARKERS: &[&str] = &[
        "KEY", "SECRET", "TOKEN", "PASS", "PWD", "AUTH", "CRED", "COOKIE", "PRIVATE", "JWT",
        "BEARER", "SESSION", "SIGN", "CERT", "LICENSE", "DSN", "DATABASE_URL", "CONN",
    ];
    if SENSITIVE_MARKERS.iter().any(|m| upper.contains(m)) {
        "•••••••• (redacted)".to_string()
    } else if val.len() > 140 {
        format!("{}…", &val[..139])
    } else {
        val.to_string()
    }
}

/// Rank environment variables so developer/runtime context appears first.
#[allow(dead_code)]
fn env_priority(key: &str) -> u8 {
    match key {
        "VIRTUAL_ENV" | "CONDA_DEFAULT_ENV" | "NODE_ENV" | "RUST_LOG" | "RUST_BACKTRACE"
        | "CUDA_VISIBLE_DEVICES" | "DOCKER_HOST" | "KUBECONFIG" | "HOME" | "USER" | "SHELL"
        | "PWD" | "PATH" | "LANG" | "TERM" | "TMPDIR" | "XDG_CONFIG_HOME" => 0,
        k if k.starts_with("PYTHON") || k.starts_with("CARGO") || k.starts_with("RUST") || k.starts_with("OSTAT") => 1,
        _ => 2,
    }
}

/// Inspect everything available about a single PID on-demand.
pub fn inspect_process(pid: i32) -> Option<ProcessDetail> {
    if pid <= 0 {
        return None;
    }
    let t0 = Instant::now();
    let mut detail = inspect_platform(pid)?;
    detail.captured_at = Utc::now();
    detail.scan_ms = t0.elapsed().as_millis() as u64;
    Some(detail)
}

/// Send graceful termination (`force = false` → SIGTERM) or force kill (`force = true` → SIGKILL)
/// to a process. Protected against PID <= 1 or self-termination.
pub fn signal_process(pid: i32, force: bool) -> Result<String, String> {
    let self_pid = std::process::id() as i32;
    if pid <= 1 || pid == self_pid {
        return Err(format!("Refused to signal protected PID {pid}"));
    }
    #[cfg(unix)]
    {
        let sig = if force { libc::SIGKILL } else { libc::SIGTERM };
        let rc = unsafe { libc::kill(pid, sig) };
        if rc == 0 {
            Ok(if force {
                format!("Sent SIGKILL (Force Quit) to PID {pid}")
            } else {
                format!("Sent SIGTERM (Quit) to PID {pid}")
            })
        } else {
            let err = std::io::Error::last_os_error();
            Err(format!("Failed signaling PID {pid}: {err}"))
        }
    }
    #[cfg(target_os = "windows")]
    {
        let mut cmd = std::process::Command::new("taskkill.exe");
        if force {
            cmd.arg("/F");
        }
        cmd.args(["/PID", &pid.to_string()]);
        let out = cmd.output().map_err(|e| format!("taskkill failed: {e}"))?;
        if out.status.success() {
            Ok(if force {
                format!("Force-terminated PID {pid}")
            } else {
                format!("Sent close request to PID {pid}")
            })
        } else {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(if err.is_empty() { format!("Failed terminating PID {pid}") } else { err })
        }
    }
}

// ---------------------------------------------------------------------------
// macOS Native Implementation (libproc + sysctl KERN_PROCARGS2 + Mach-O + lsof + codesign)
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
fn inspect_platform(pid: i32) -> Option<ProcessDetail> {
    use crate::sys::mach::{c_char_array_to_string, timebase_ns_factor};
    use std::collections::HashMap;
    use std::ffi::{c_void, CStr};
    use std::mem;
    use std::process::Command;
    use std::ptr;

    const PROC_PIDTASKALLINFO: libc::c_int = 2;
    const PROC_PIDTBSDINFO: libc::c_int = 3;
    const PROC_PIDVNODEPATHINFO: libc::c_int = 9;
    const RUSAGE_INFO_V4: libc::c_int = 4;

    extern "C" {
        fn proc_listallpids(buffer: *mut c_void, buffersize: libc::c_int) -> libc::c_int;
        fn proc_pidinfo(
            pid: libc::c_int,
            flavor: libc::c_int,
            arg: u64,
            buffer: *mut c_void,
            buffersize: libc::c_int,
        ) -> libc::c_int;
        fn proc_pid_rusage(pid: libc::c_int, flavor: libc::c_int, buffer: *mut c_void) -> libc::c_int;
        fn proc_pidpath(pid: libc::c_int, buffer: *mut c_void, buffersize: u32) -> libc::c_int;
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
        return None;
    }

    let mut name = c_char_array_to_string(&info.pbsd.pbi_name);
    if name.is_empty() {
        name = c_char_array_to_string(&info.pbsd.pbi_comm);
    }

    let uid = info.pbsd.pbi_uid;
    let gid = info.pbsd.pbi_gid;
    let ppid = info.pbsd.pbi_ppid as i32;
    let user = unsafe {
        let pw = libc::getpwuid(uid);
        if !pw.is_null() && !(*pw).pw_name.is_null() {
            CStr::from_ptr((*pw).pw_name).to_string_lossy().to_string()
        } else {
            format!("uid:{uid}")
        }
    };

    let mut rusage: libc::rusage_info_v4 = unsafe { mem::zeroed() };
    let has_rusage = unsafe {
        proc_pid_rusage(
            pid,
            RUSAGE_INFO_V4,
            (&mut rusage as *mut libc::rusage_info_v4).cast::<c_void>(),
        ) == 0
    };

    let tb = timebase_ns_factor();
    let user_time_secs = (info.ptinfo.pti_total_user as f64 * tb) / 1e9;
    let system_time_secs = (info.ptinfo.pti_total_system as f64 * tb) / 1e9;
    let total_cpu_secs = user_time_secs + system_time_secs;

    let phys_footprint_bytes = if has_rusage && rusage.ri_phys_footprint > 0 {
        rusage.ri_phys_footprint
    } else {
        info.ptinfo.pti_resident_size
    };
    let peak_phys_footprint_bytes = if has_rusage && rusage.ri_lifetime_max_phys_footprint > 0 {
        rusage.ri_lifetime_max_phys_footprint
    } else {
        phys_footprint_bytes
    };

    let start_time_unix = info.pbsd.pbi_start_tvsec as i64;
    let now_unix = Utc::now().timestamp();
    let uptime_secs = if start_time_unix > 0 && now_unix >= start_time_unix {
        (now_unix - start_time_unix) as u64
    } else {
        0
    };

    // Full executable path
    let mut path_buf = vec![0u8; 4096];
    let plen = unsafe { proc_pidpath(pid, path_buf.as_mut_ptr().cast::<c_void>(), path_buf.len() as u32) };
    let exe_path = if plen > 0 {
        String::from_utf8_lossy(&path_buf[..(plen as usize).min(path_buf.len())]).to_string()
    } else {
        String::new()
    };

    // Current working directory via PROC_PIDVNODEPATHINFO
    let mut vpi: libc::proc_vnodepathinfo = unsafe { mem::zeroed() };
    let vret = unsafe {
        proc_pidinfo(
            pid,
            PROC_PIDVNODEPATHINFO,
            0,
            (&mut vpi as *mut libc::proc_vnodepathinfo).cast::<c_void>(),
            mem::size_of::<libc::proc_vnodepathinfo>() as libc::c_int,
        )
    };
    let cwd = if vret as usize == mem::size_of::<libc::proc_vnodepathinfo>() {
        unsafe {
            CStr::from_ptr(vpi.pvi_cdir.vip_path.as_ptr().cast::<libc::c_char>())
                .to_string_lossy()
                .to_string()
        }
    } else {
        String::new()
    };

    // Exact argv & envp via sysctl KERN_PROCARGS2 (sub-millisecond, zero shell parsing)
    let (mut args, env_all) = read_macos_procargs2(pid);
    let mut cmdline = if !args.is_empty() {
        args.join(" ")
    } else {
        String::new()
    };
    // Fallback for root/system processes where KERN_PROCARGS2 returns EPERM
    if cmdline.is_empty() {
        if let Ok(out) = Command::new("/bin/ps")
            .args(["-p", &pid.to_string(), "-o", "command="])
            .output()
        {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() {
                    cmdline = s.clone();
                    args = s.split_whitespace().map(|x| x.to_string()).collect();
                }
            }
        }
    }
    if cmdline.is_empty() && !exe_path.is_empty() {
        cmdline = exe_path.clone();
    }

    // Build redacted, prioritized environment preview
    let total_env_vars = env_all.len();
    let mut env_preview: Vec<(String, String)> = env_all
        .into_iter()
        .map(|(k, v)| {
            let rv = redact_env_value(&k, &v);
            (k, rv)
        })
        .collect();
    env_preview.sort_by(|a, b| env_priority(&a.0).cmp(&env_priority(&b.0)).then_with(|| a.0.cmp(&b.0)));
    env_preview.truncate(24);

    // Detect exact Mach-O binary architecture (Apple Silicon arm64 vs Rosetta x86_64 vs Universal)
    let arch = detect_macho_arch(&exe_path);

    // Parent, full ancestor chain, and direct children via single fast proc_listallpids pass
    let mut pid_map: HashMap<i32, (i32, String)> = HashMap::new();
    let pcount = unsafe { proc_listallpids(ptr::null_mut(), 0) };
    if pcount > 0 {
        let mut pids = vec![0i32; (pcount as usize) + 64];
        let actual = unsafe {
            proc_listallpids(
                pids.as_mut_ptr().cast::<c_void>(),
                (pids.len() * mem::size_of::<i32>()) as libc::c_int,
            )
        };
        let n = (actual.max(0) as usize).min(pids.len());
        for &p in &pids[..n] {
            if p <= 0 {
                continue;
            }
            let mut bsd: libc::proc_bsdinfo = unsafe { mem::zeroed() };
            let r = unsafe {
                proc_pidinfo(
                    p,
                    PROC_PIDTBSDINFO,
                    0,
                    (&mut bsd as *mut libc::proc_bsdinfo).cast::<c_void>(),
                    mem::size_of::<libc::proc_bsdinfo>() as libc::c_int,
                )
            };
            if r as usize == mem::size_of::<libc::proc_bsdinfo>() {
                let mut pname = c_char_array_to_string(&bsd.pbi_name);
                if pname.is_empty() {
                    pname = c_char_array_to_string(&bsd.pbi_comm);
                }
                pid_map.insert(p, (bsd.pbi_ppid as i32, pname));
            }
        }
    }

    let parent_name = pid_map
        .get(&ppid)
        .map(|(_, n)| n.clone())
        .unwrap_or_else(|| match ppid {
            0 => "kernel_task".into(),
            1 => "launchd".into(),
            _ => String::new(),
        });

    let mut ancestors = Vec::new();
    let mut cur_p = ppid;
    for _ in 0..10 {
        if cur_p <= 0 {
            break;
        }
        if let Some((next_ppid, pname)) = pid_map.get(&cur_p) {
            ancestors.push(ProcessRef {
                pid: cur_p,
                name: pname.clone(),
            });
            if *next_ppid == cur_p || *next_ppid <= 0 {
                break;
            }
            cur_p = *next_ppid;
        } else {
            break;
        }
    }
    ancestors.reverse();

    let mut children: Vec<ProcessRef> = pid_map
        .iter()
        .filter_map(|(&cpid, (cppid, cname))| {
            if *cppid == pid && cpid != pid {
                Some(ProcessRef {
                    pid: cpid,
                    name: cname.clone(),
                })
            } else {
                None
            }
        })
        .collect();
    children.sort_by_key(|c| c.pid);
    children.truncate(24);

    // Open FDs & TCP/UDP sockets scoped to this single PID (fast ~15ms!)
    let (total_fds, open_files, total_sockets, sockets) = collect_lsof_for_pid(pid);

    // App Bundle & Code Signature metadata (macOS)
    let (mut bundle_id, bundle_version) = read_app_bundle_info(&exe_path);
    let (sig_id, signing_authority, team_id, is_hardened) = read_macos_codesign(&exe_path);
    if bundle_id.is_none() {
        bundle_id = sig_id;
    }

    let state = match info.pbsd.pbi_status {
        1 => "Idle",
        2 => "Running",
        3 => "Sleeping",
        4 => "Stopped",
        5 => "Zombie",
        _ => "Running",
    }
    .to_string();

    Some(ProcessDetail {
        pid,
        ppid,
        parent_name,
        name,
        user,
        uid,
        gid,
        state,
        arch,
        nice: info.pbsd.pbi_nice,
        priority: info.ptinfo.pti_priority,
        start_time_unix,
        uptime_secs,
        exe_path,
        cwd,
        cmdline,
        args,
        bundle_id,
        bundle_version,
        signing_authority,
        team_id,
        is_hardened,
        is_sandboxed: None,
        cpu_pct: 0.0,
        user_time_secs,
        system_time_secs,
        total_cpu_secs,
        threads: info.ptinfo.pti_threadnum.max(0) as u32,
        context_switches: info.ptinfo.pti_csw.max(0) as u64,
        syscalls_mach: info.ptinfo.pti_syscalls_mach.max(0) as u64,
        syscalls_unix: info.ptinfo.pti_syscalls_unix.max(0) as u64,
        page_faults: info.ptinfo.pti_faults.max(0) as u64,
        cow_faults: info.ptinfo.pti_cow_faults.max(0) as u64,
        pageins: info.ptinfo.pti_pageins.max(0) as u64,
        idle_wakeups: if has_rusage { rusage.ri_pkg_idle_wkups } else { 0 },
        interrupt_wakeups: if has_rusage { rusage.ri_interrupt_wkups } else { 0 },
        phys_footprint_bytes,
        peak_phys_footprint_bytes,
        rss_bytes: info.ptinfo.pti_resident_size,
        virtual_bytes: info.ptinfo.pti_virtual_size,
        wired_bytes: if has_rusage { rusage.ri_wired_size } else { 0 },
        disk_read_bytes_total: if has_rusage { rusage.ri_diskio_bytesread } else { 0 },
        disk_write_bytes_total: if has_rusage { rusage.ri_diskio_byteswritten } else { 0 },
        disk_read_rate: 0.0,
        disk_write_rate: 0.0,
        ancestors,
        children,
        total_fds,
        open_files,
        total_sockets,
        sockets,
        total_env_vars,
        env_preview,
        captured_at: Utc::now(),
        scan_ms: 0,
    })
}

#[cfg(target_os = "macos")]
fn read_macos_procargs2(pid: i32) -> (Vec<String>, Vec<(String, String)>) {
    use std::ffi::c_void;
    use std::ptr;

    let mut mib = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
    let mut size: libc::size_t = 0;
    let rc = unsafe {
        libc::sysctl(
            mib.as_mut_ptr(),
            3,
            ptr::null_mut(),
            &mut size,
            ptr::null_mut(),
            0,
        )
    };
    if rc != 0 || size < 8 || size > 4 * 1024 * 1024 {
        return (Vec::new(), Vec::new());
    }
    let mut buf = vec![0u8; size];
    let rc2 = unsafe {
        libc::sysctl(
            mib.as_mut_ptr(),
            3,
            buf.as_mut_ptr().cast::<c_void>(),
            &mut size,
            ptr::null_mut(),
            0,
        )
    };
    if rc2 != 0 || size < 8 {
        return (Vec::new(), Vec::new());
    }
    buf.truncate(size);

    let argc = i32::from_ne_bytes([buf[0], buf[1], buf[2], buf[3]]).clamp(0, 512) as usize;
    let mut pos = 4usize;

    // Skip exec_path (NUL-terminated) and any trailing NUL padding
    while pos < buf.len() && buf[pos] != 0 {
        pos += 1;
    }
    while pos < buf.len() && buf[pos] == 0 {
        pos += 1;
    }

    let mut args = Vec::with_capacity(argc);
    for _ in 0..argc {
        if pos >= buf.len() {
            break;
        }
        let start = pos;
        while pos < buf.len() && buf[pos] != 0 {
            pos += 1;
        }
        let s = String::from_utf8_lossy(&buf[start..pos]).to_string();
        args.push(s);
        if pos < buf.len() {
            pos += 1;
        }
    }

    let mut envs = Vec::new();
    while pos < buf.len() {
        while pos < buf.len() && buf[pos] == 0 {
            pos += 1;
        }
        if pos >= buf.len() {
            break;
        }
        let start = pos;
        while pos < buf.len() && buf[pos] != 0 {
            pos += 1;
        }
        let entry = String::from_utf8_lossy(&buf[start..pos]);
        if let Some((k, v)) = entry.split_once('=') {
            if !k.is_empty() {
                envs.push((k.to_string(), v.to_string()));
            }
        }
        pos += 1;
    }

    (args, envs)
}

#[cfg(target_os = "macos")]
fn detect_macho_arch(exe_path: &str) -> String {
    use std::io::Read;
    let default = if cfg!(target_arch = "aarch64") {
        "Apple Silicon (arm64)".to_string()
    } else {
        "Intel (x86_64)".to_string()
    };
    if exe_path.is_empty() {
        return default;
    }
    let Ok(mut f) = std::fs::File::open(exe_path) else {
        return default;
    };
    let mut hdr = [0u8; 8];
    if f.read_exact(&mut hdr).is_err() {
        return default;
    }
    let magic = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]);
    match magic {
        0xFEED_FACF => {
            let cputype = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]);
            match cputype {
                0x0100_000C => "Apple Silicon (arm64)".into(),
                0x0100_0007 => {
                    if cfg!(target_arch = "aarch64") {
                        "Rosetta 2 (x86_64)".into()
                    } else {
                        "Intel (x86_64)".into()
                    }
                }
                _ => default,
            }
        }
        0xBEBA_FECA | 0xBFBA_FECA => {
            if cfg!(target_arch = "aarch64") {
                "Universal (arm64)".into()
            } else {
                "Universal (x86_64)".into()
            }
        }
        _ => default,
    }
}

#[cfg(target_os = "macos")]
fn read_app_bundle_info(exe_path: &str) -> (Option<String>, Option<String>) {
    let Some(idx) = exe_path.find(".app/Contents/MacOS/") else {
        return (None, None);
    };
    let plist_path = format!("{}.app/Contents/Info.plist", &exe_path[..idx]);
    let Ok(out) = std::process::Command::new("/usr/libexec/PlistBuddy")
        .args([
            "-c",
            "Print :CFBundleIdentifier",
            "-c",
            "Print :CFBundleShortVersionString",
            &plist_path,
        ])
        .output()
    else {
        return (None, None);
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let bid = lines.next().map(|s| s.to_string());
    let ver = lines.next().map(|s| s.to_string());
    (bid, ver)
}

#[cfg(target_os = "macos")]
fn read_macos_codesign(exe_path: &str) -> (Option<String>, Option<String>, Option<String>, Option<bool>) {
    if exe_path.is_empty() {
        return (None, None, None, None);
    }
    let Ok(out) = std::process::Command::new("/usr/bin/codesign")
        .args(["-dvv", exe_path])
        .output()
    else {
        return (None, None, None, None);
    };
    let raw = String::from_utf8_lossy(&out.stderr);
    let mut ident = None;
    let mut auth = None;
    let mut team = None;
    let mut hardened = None;
    for line in raw.lines() {
        if let Some(v) = line.strip_prefix("Identifier=") {
            if !v.is_empty() {
                ident = Some(v.trim().to_string());
            }
        } else if let Some(v) = line.strip_prefix("Authority=") {
            if auth.is_none() && !v.is_empty() {
                auth = Some(v.trim().to_string());
            }
        } else if let Some(v) = line.strip_prefix("TeamIdentifier=") {
            let t = v.trim();
            if !t.is_empty() && t != "not set" {
                team = Some(t.to_string());
            }
        } else if let Some(v) = line.strip_prefix("CodeDirectory ") {
            hardened = Some(v.contains("runtime"));
        } else if line.contains("Signature=adhoc") && auth.is_none() {
            auth = Some("Ad-hoc Signed".into());
        } else if line.contains("code object is not signed") && auth.is_none() {
            auth = Some("Unsigned".into());
        }
    }
    (ident, auth, team, hardened)
}

#[cfg(target_os = "macos")]
fn collect_lsof_for_pid(
    pid: i32,
) -> (usize, Vec<ProcessFileEntry>, usize, Vec<ProcessSocketEntry>) {
    let Ok(out) = std::process::Command::new("/usr/sbin/lsof")
        .args(["-nP", "-a", "-p", &pid.to_string(), "-F", "ftnPTal"])
        .output()
    else {
        return (0, Vec::new(), 0, Vec::new());
    };
    let raw = String::from_utf8_lossy(&out.stdout);

    let mut total_fds = 0usize;
    let mut files: Vec<ProcessFileEntry> = Vec::new();
    let mut sockets: Vec<ProcessSocketEntry> = Vec::new();

    let mut cur_fd = String::new();
    let mut cur_type = String::new();
    let mut cur_access = String::new();
    let mut cur_proto = String::new();
    let mut cur_state = String::new();
    let mut cur_lock = false;
    let mut cur_name = String::new();

    let flush = |fd: &str,
                 ftype: &str,
                 access: &str,
                 proto: &str,
                 state: &str,
                 locked: bool,
                 name: &str,
                 total_fds: &mut usize,
                 files: &mut Vec<ProcessFileEntry>,
                 sockets: &mut Vec<ProcessSocketEntry>| {
        if fd.is_empty() {
            return;
        }
        // Count numeric FDs (exclude cwd/txt/rtd virtual tags from open-FD count)
        if fd.chars().all(|c| c.is_ascii_digit()) {
            *total_fds += 1;
        }
        if matches!(ftype, "IPv4" | "IPv6") || !proto.is_empty() {
            let (local, remote) = if let Some((l, r)) = name.split_once("->") {
                (l.to_string(), r.to_string())
            } else {
                (name.to_string(), String::new())
            };
            let st = if !state.is_empty() {
                state.to_string()
            } else if proto == "UDP" {
                "UDP".into()
            } else {
                "OPEN".into()
            };
            sockets.push(ProcessSocketEntry {
                protocol: if proto.is_empty() { ftype.to_string() } else { proto.to_string() },
                local,
                remote,
                state: st,
            });
        } else if !name.is_empty()
            && !matches!(fd, "txt" | "rtd")
            && (name.starts_with('/') || ftype == "REG" || ftype == "DIR" || ftype == "FIFO")
        {
            let acc_lbl = match access {
                "w" => "W",
                "u" => "RW",
                "r" => "R",
                _ => "R",
            };
            files.push(ProcessFileEntry {
                fd: fd.to_string(),
                kind: ftype.to_string(),
                access: if locked { format!("{acc_lbl}·LOCK") } else { acc_lbl.to_string() },
                path: name.to_string(),
                is_locked: locked,
            });
        }
    };

    for line in raw.lines() {
        let Some(tag) = line.chars().next() else {
            continue;
        };
        let val = &line[1..];
        match tag {
            'f' => {
                flush(
                    &cur_fd,
                    &cur_type,
                    &cur_access,
                    &cur_proto,
                    &cur_state,
                    cur_lock,
                    &cur_name,
                    &mut total_fds,
                    &mut files,
                    &mut sockets,
                );
                cur_fd = val.to_string();
                cur_type.clear();
                cur_access.clear();
                cur_proto.clear();
                cur_state.clear();
                cur_lock = false;
                cur_name.clear();
            }
            't' => cur_type = val.to_string(),
            'a' => cur_access = val.to_string(),
            'P' => cur_proto = val.to_string(),
            'l' => cur_lock = !val.trim().is_empty(),
            'T' => {
                if let Some(st) = val.strip_prefix("ST=") {
                    cur_state = st.to_string();
                }
            }
            'n' => cur_name = val.to_string(),
            _ => {}
        }
    }
    flush(
        &cur_fd,
        &cur_type,
        &cur_access,
        &cur_proto,
        &cur_state,
        cur_lock,
        &cur_name,
        &mut total_fds,
        &mut files,
        &mut sockets,
    );

    // Prioritize locked / writable / non-system files first
    files.sort_by(|a, b| {
        let rank = |f: &ProcessFileEntry| -> u8 {
            if f.is_locked {
                0
            } else if f.access.starts_with('W') || f.access.starts_with("RW") {
                1
            } else if f.path.starts_with("/Users/") || f.path.starts_with("/Volumes/") || f.path.starts_with("/tmp/") {
                2
            } else {
                3
            }
        };
        rank(a).cmp(&rank(b)).then_with(|| a.path.cmp(&b.path))
    });
    let mut seen_f = std::collections::HashSet::new();
    files.retain(|f| seen_f.insert(f.path.clone()));
    files.truncate(40);

    // Prioritize LISTEN, then ESTABLISHED, and deduplicate identical dup'd socket FDs
    sockets.sort_by(|a, b| {
        let rank = |s: &str| match s {
            "LISTEN" => 0u8,
            "ESTABLISHED" => 1,
            _ => 2,
        };
        rank(&a.state).cmp(&rank(&b.state)).then_with(|| a.local.cmp(&b.local))
    });
    let mut seen_s = std::collections::HashSet::new();
    sockets.retain(|s| seen_s.insert((s.protocol.clone(), s.local.clone(), s.remote.clone(), s.state.clone())));
    let total_sockets = sockets.len();
    sockets.truncate(30);

    (total_fds, files, total_sockets, sockets)
}

// ---------------------------------------------------------------------------
// Linux / Android Native Implementation (/proc/<pid>)
// ---------------------------------------------------------------------------

#[cfg(any(target_os = "linux", target_os = "android"))]
fn inspect_platform(pid: i32) -> Option<ProcessDetail> {
    use std::fs;
    let base = format!("/proc/{pid}");
    let status = fs::read_to_string(format!("{base}/status")).ok()?;

    let mut name = String::new();
    let mut ppid = 0i32;
    let mut uid = 0u32;
    let mut gid = 0u32;
    let mut state = "Running".to_string();
    let mut threads = 1u32;
    let mut rss_bytes = 0u64;
    let mut peak_bytes = 0u64;
    let mut virtual_bytes = 0u64;
    let mut ctx_sw = 0u64;

    for line in status.lines() {
        if let Some(v) = line.strip_prefix("Name:") {
            name = v.trim().to_string();
        } else if let Some(v) = line.strip_prefix("State:") {
            state = v.trim().to_string();
        } else if let Some(v) = line.strip_prefix("PPid:") {
            ppid = v.trim().parse().unwrap_or(0);
        } else if let Some(v) = line.strip_prefix("Uid:") {
            uid = v.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
        } else if let Some(v) = line.strip_prefix("Gid:") {
            gid = v.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
        } else if let Some(v) = line.strip_prefix("Threads:") {
            threads = v.trim().parse().unwrap_or(1);
        } else if let Some(v) = line.strip_prefix("VmRSS:") {
            let kb: u64 = v.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
            rss_bytes = kb * 1024;
        } else if let Some(v) = line.strip_prefix("VmHWM:") {
            let kb: u64 = v.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
            peak_bytes = kb * 1024;
        } else if let Some(v) = line.strip_prefix("VmSize:") {
            let kb: u64 = v.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
            virtual_bytes = kb * 1024;
        } else if let Some(v) = line.strip_prefix("voluntary_ctxt_switches:") {
            ctx_sw += v.trim().parse::<u64>().unwrap_or(0);
        } else if let Some(v) = line.strip_prefix("nonvoluntary_ctxt_switches:") {
            ctx_sw += v.trim().parse::<u64>().unwrap_or(0);
        }
    }

    let exe_path = fs::read_link(format!("{base}/exe"))
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let cwd = fs::read_link(format!("{base}/cwd"))
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    let args: Vec<String> = fs::read(format!("{base}/cmdline"))
        .map(|b| {
            b.split(|&c| c == 0)
                .filter(|s| !s.is_empty())
                .map(|s| String::from_utf8_lossy(s).to_string())
                .collect()
        })
        .unwrap_or_default();
    let cmdline = if !args.is_empty() {
        args.join(" ")
    } else {
        exe_path.clone()
    };

    let mut disk_read_bytes_total = 0u64;
    let mut disk_write_bytes_total = 0u64;
    if let Ok(io_txt) = fs::read_to_string(format!("{base}/io")) {
        for line in io_txt.lines() {
            if let Some(v) = line.strip_prefix("read_bytes:") {
                disk_read_bytes_total = v.trim().parse().unwrap_or(0);
            } else if let Some(v) = line.strip_prefix("write_bytes:") {
                disk_write_bytes_total = v.trim().parse().unwrap_or(0);
            }
        }
    }

    let mut env_preview = Vec::new();
    let mut total_env_vars = 0usize;
    if let Ok(env_bytes) = fs::read(format!("{base}/environ")) {
        for item in env_bytes.split(|&c| c == 0).filter(|s| !s.is_empty()) {
            let s = String::from_utf8_lossy(item);
            if let Some((k, v)) = s.split_once('=') {
                total_env_vars += 1;
                env_preview.push((k.to_string(), redact_env_value(k, v)));
            }
        }
    }
    env_preview.sort_by(|a, b| env_priority(&a.0).cmp(&env_priority(&b.0)).then_with(|| a.0.cmp(&b.0)));
    env_preview.truncate(24);

    let mut open_files = Vec::new();
    let mut total_fds = 0usize;
    if let Ok(entries) = fs::read_dir(format!("{base}/fd")) {
        for ent in entries.flatten() {
            total_fds += 1;
            let fd = ent.file_name().to_string_lossy().to_string();
            if let Ok(target) = fs::read_link(ent.path()) {
                let path = target.to_string_lossy().to_string();
                if path.starts_with('/') && open_files.len() < 40 {
                    open_files.push(ProcessFileEntry {
                        fd,
                        kind: "REG".into(),
                        access: "RW".into(),
                        path,
                        is_locked: false,
                    });
                }
            }
        }
    }

    let mut parent_name = String::new();
    if ppid > 0 {
        if let Ok(pcomm) = fs::read_to_string(format!("/proc/{ppid}/comm")) {
            parent_name = pcomm.trim().to_string();
        }
    }

    Some(ProcessDetail {
        pid,
        ppid,
        parent_name,
        name,
        user: format!("uid:{uid}"),
        uid,
        gid,
        state,
        arch: std::env::consts::ARCH.to_string(),
        nice: 0,
        priority: 0,
        start_time_unix: 0,
        uptime_secs: 0,
        exe_path,
        cwd,
        cmdline,
        args,
        bundle_id: None,
        bundle_version: None,
        signing_authority: None,
        team_id: None,
        is_hardened: None,
        is_sandboxed: None,
        cpu_pct: 0.0,
        user_time_secs: 0.0,
        system_time_secs: 0.0,
        total_cpu_secs: 0.0,
        threads,
        context_switches: ctx_sw,
        syscalls_mach: 0,
        syscalls_unix: 0,
        page_faults: 0,
        cow_faults: 0,
        pageins: 0,
        idle_wakeups: 0,
        interrupt_wakeups: 0,
        phys_footprint_bytes: rss_bytes,
        peak_phys_footprint_bytes: peak_bytes.max(rss_bytes),
        rss_bytes,
        virtual_bytes,
        wired_bytes: 0,
        disk_read_bytes_total,
        disk_write_bytes_total,
        disk_read_rate: 0.0,
        disk_write_rate: 0.0,
        ancestors: Vec::new(),
        children: Vec::new(),
        total_fds,
        open_files,
        total_sockets: 0,
        sockets: Vec::new(),
        total_env_vars,
        env_preview,
        captured_at: Utc::now(),
        scan_ms: 0,
    })
}

// ---------------------------------------------------------------------------
// Windows Implementation (PowerShell CIM + netstat scoped to PID)
// ---------------------------------------------------------------------------

#[cfg(target_os = "windows")]
fn inspect_platform(pid: i32) -> Option<ProcessDetail> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let ps = format!(
        "$p=Get-CimInstance Win32_Process -Filter 'ProcessId={pid}' -ErrorAction SilentlyContinue; \
         if($p){{ $gp=Get-Process -Id {pid} -ErrorAction SilentlyContinue; \
         $own=Invoke-CimMethod -InputObject $p -MethodName GetOwner -ErrorAction SilentlyContinue; \
         $ch=@(Get-CimInstance Win32_Process -Filter 'ParentProcessId={pid}' -ErrorAction SilentlyContinue | Select-Object -First 16 | ForEach-Object {{ @{{pid=[int]$_.ProcessId;name=[string]$_.Name}} }}); \
         $par=Get-CimInstance Win32_Process -Filter ('ProcessId='+$p.ParentProcessId) -ErrorAction SilentlyContinue; \
         [PSCustomObject]@{{ \
           pid=[int]$p.ProcessId; ppid=[int]$p.ParentProcessId; parent_name=[string]$par.Name; \
           name=[string]$p.Name; user=[string]$own.User; exe_path=[string]$p.ExecutablePath; \
           cmdline=[string]$p.CommandLine; threads=[int]$p.ThreadCount; priority=[int]$p.Priority; \
           rss=[int64]$p.WorkingSetSize; peak=[int64]$p.PeakWorkingSetSize; virt=[int64]$p.VirtualSize; \
           rbytes=[int64]$p.ReadTransferCount; wbytes=[int64]$p.WriteTransferCount; \
           fds=[int]$p.HandleCount; cpu_s=$(if($gp){{[double]$gp.CPU}}else{{0.0}}); \
           children=$ch \
         }} | ConvertTo-Json -Compress }}"
    );

    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let txt = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if txt.is_empty() {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(&txt).ok()?;

    let mut sockets = Vec::new();
    if let Ok(ns) = Command::new("netstat.exe")
        .args(["-ano"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        let pid_str = pid.to_string();
        for line in String::from_utf8_lossy(&ns.stdout).lines() {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() >= 4 && cols.last().copied() == Some(pid_str.as_str()) {
                let proto = cols[0].to_string();
                let local = cols[1].to_string();
                let (remote, state) = if cols.len() >= 5 {
                    (cols[2].to_string(), cols[3].to_string())
                } else {
                    (cols[2].to_string(), "UDP".to_string())
                };
                sockets.push(ProcessSocketEntry {
                    protocol: proto,
                    local,
                    remote,
                    state,
                });
            }
        }
    }
    let total_sockets = sockets.len();
    sockets.truncate(30);

    let children: Vec<ProcessRef> = v["children"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|c| {
                    Some(ProcessRef {
                        pid: c["pid"].as_i64()? as i32,
                        name: c["name"].as_str()?.to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let rss = v["rss"].as_u64().unwrap_or(0);
    let peak = v["peak"].as_u64().unwrap_or(rss);
    let cmdline = v["cmdline"].as_str().unwrap_or("").to_string();
    let exe_path = v["exe_path"].as_str().unwrap_or("").to_string();

    Some(ProcessDetail {
        pid,
        ppid: v["ppid"].as_i64().unwrap_or(0) as i32,
        parent_name: v["parent_name"].as_str().unwrap_or("").to_string(),
        name: v["name"].as_str().unwrap_or("").to_string(),
        user: v["user"].as_str().unwrap_or("").to_string(),
        uid: 0,
        gid: 0,
        state: "Running".into(),
        arch: std::env::consts::ARCH.to_string(),
        nice: 0,
        priority: v["priority"].as_i64().unwrap_or(0) as i32,
        start_time_unix: 0,
        uptime_secs: 0,
        exe_path,
        cwd: String::new(),
        cmdline: cmdline.clone(),
        args: cmdline.split_whitespace().map(|s| s.to_string()).collect(),
        bundle_id: None,
        bundle_version: None,
        signing_authority: None,
        team_id: None,
        is_hardened: None,
        is_sandboxed: None,
        cpu_pct: 0.0,
        user_time_secs: v["cpu_s"].as_f64().unwrap_or(0.0),
        system_time_secs: 0.0,
        total_cpu_secs: v["cpu_s"].as_f64().unwrap_or(0.0),
        threads: v["threads"].as_u64().unwrap_or(0) as u32,
        context_switches: 0,
        syscalls_mach: 0,
        syscalls_unix: 0,
        page_faults: 0,
        cow_faults: 0,
        pageins: 0,
        idle_wakeups: 0,
        interrupt_wakeups: 0,
        phys_footprint_bytes: rss,
        peak_phys_footprint_bytes: peak.max(rss),
        rss_bytes: rss,
        virtual_bytes: v["virt"].as_u64().unwrap_or(0),
        wired_bytes: 0,
        disk_read_bytes_total: v["rbytes"].as_u64().unwrap_or(0),
        disk_write_bytes_total: v["wbytes"].as_u64().unwrap_or(0),
        disk_read_rate: 0.0,
        disk_write_rate: 0.0,
        ancestors: Vec::new(),
        children,
        total_fds: v["fds"].as_u64().unwrap_or(0) as usize,
        open_files: Vec::new(),
        total_sockets,
        sockets,
        total_env_vars: 0,
        env_preview: Vec::new(),
        captured_at: Utc::now(),
        scan_ms: 0,
    })
}

// ---------------------------------------------------------------------------
// Apple Mobile / Spatial Fallback (App Store Sandbox Compliant)
// ---------------------------------------------------------------------------

#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos", target_os = "watchos"))]
fn inspect_platform(pid: i32) -> Option<ProcessDetail> {
    Some(ProcessDetail {
        pid,
        name: "OpenStatMenus".into(),
        state: "Running".into(),
        arch: std::env::consts::ARCH.to_string(),
        captured_at: Utc::now(),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspect_self_process_returns_rich_details() {
        let pid = std::process::id() as i32;
        let det = inspect_process(pid).expect("self process must be inspectable");
        assert_eq!(det.pid, pid);
        assert!(!det.name.is_empty());
        assert!(det.threads >= 1);
        assert!(det.phys_footprint_bytes > 0 || det.rss_bytes > 0);
        assert!(!det.exe_path.is_empty());
        assert_eq!(redact_env_value("OPENAI_API_KEY", "sk-12345"), "•••••••• (redacted)");
        assert_eq!(redact_env_value("RUST_LOG", "info"), "info");
        let dossier = det.format_dossier();
        assert!(dossier.contains(&format!("PID {pid}")));
    }
}
