//! On-demand Open Ports & Locked/Open Files Inspector with Sankey Flow aggregation.
//!
//! Strictly ON-DEMAND — never invoked during background telemetry ticks so CPU and I/O
//! overhead remains 0% until the user actively inspects Ports & Files.

use std::collections::BTreeMap;
#[cfg(any(target_os = "linux", target_os = "android", target_os = "windows"))]
use std::collections::HashMap;
use std::time::Instant;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OpenPortEntry {
    pub pid: i32,
    pub process: String,
    pub protocol: String,
    pub local_addr: String,
    pub port: u16,
    pub remote_addr: Option<String>,
    pub state: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LockedFileEntry {
    pub pid: i32,
    pub process: String,
    pub path: String,
    pub short_name: String,
    pub category: String,
    pub access: String,
    pub is_locked: bool,
}

/// A weighted ribbon connecting a left-column Process node to a right-column Port or File node.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SankeyFlow {
    pub source: String,
    pub target: String,
    pub weight: u32,
    pub tag: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InspectorSnapshot {
    pub captured_at: DateTime<Utc>,
    pub scan_ms: u64,
    #[serde(default)]
    pub is_elevated: bool,
    pub total_listening_ports: usize,
    pub total_active_ports: usize,
    pub total_locked_files: usize,
    pub total_open_write_files: usize,
    pub ports: Vec<OpenPortEntry>,
    pub files: Vec<LockedFileEntry>,
    pub port_flows: Vec<SankeyFlow>,
    pub file_flows: Vec<SankeyFlow>,
    #[serde(default)]
    pub host_flows: Vec<SankeyFlow>,
}

/// Runs a single on-demand scan of open listening/active ports and locked/write-held files,
/// returning detailed rows plus pre-aggregated Sankey ribbon flows.
pub fn sample_ports_and_files() -> InspectorSnapshot {
    let t0 = Instant::now();
    let (ports, files) = collect_platform();
    finalize_snapshot(t0, false, ports, files)
}

/// Seamless on-demand privilege escalation (Power Edition on Desktops):
/// - macOS: triggers native Touch ID / Admin dialog via `osascript ... with administrator privileges`
/// - Linux: triggers native Polkit dialog via `pkexec`
/// - Windows: queries elevated `netstat -ano`
#[cfg(all(feature = "power", not(feature = "store")))]
pub fn sample_ports_and_files_elevated() -> Result<InspectorSnapshot, String> {
    let t0 = Instant::now();
    #[cfg(target_os = "macos")]
    {
        use std::process::Command;
        let script = r#"do shell script "lsof -nP -iTCP -iUDP -F pcnPTf 2>/dev/null; echo ___OSTAT_SPLIT___; lsof -nP -F pcnfatl 2>/dev/null" with administrator privileges"#;
        let out = Command::new("/usr/bin/osascript")
            .args(["-e", script])
            .output()
            .map_err(|e| format!("Authorization failed: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if err.is_empty() { "Authorization cancelled".into() } else { err });
        }
        let combined = String::from_utf8_lossy(&out.stdout);
        let mut parts = combined.split("___OSTAT_SPLIT___");
        let port_raw = parts.next().unwrap_or("");
        let file_raw = parts.next().unwrap_or("");
        let ports = parse_lsof_ports(port_raw);
        let files = parse_lsof_files(file_raw);
        return Ok(finalize_snapshot(t0, true, ports, files));
    }
    #[cfg(target_os = "linux")]
    {
        use std::process::Command;
        let cmd = "lsof -nP -iTCP -iUDP -F pcnPTf 2>/dev/null; echo ___OSTAT_SPLIT___; lsof -nP -F pcnfatl 2>/dev/null";
        let out = Command::new("pkexec")
            .args(["sh", "-c", cmd])
            .output()
            .map_err(|e| format!("Polkit elevation failed: {e}"))?;
        if !out.status.success() {
            return Err("Polkit authorization cancelled".into());
        }
        let combined = String::from_utf8_lossy(&out.stdout);
        let mut parts = combined.split("___OSTAT_SPLIT___");
        let ports = parse_lsof_ports(parts.next().unwrap_or(""));
        let files = parse_lsof_files(parts.next().unwrap_or(""));
        if !ports.is_empty() || !files.is_empty() {
            return Ok(finalize_snapshot(t0, true, ports, files));
        }
        let (p2, f2) = collect_platform();
        return Ok(finalize_snapshot(t0, true, p2, f2));
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let (ports, files) = collect_platform();
        Ok(finalize_snapshot(t0, false, ports, files))
    }
}

#[cfg(not(all(feature = "power", not(feature = "store"))))]
pub fn sample_ports_and_files_elevated() -> Result<InspectorSnapshot, String> {
    Err("Admin escalation is only available in OpenStatMenus Power Edition.".into())
}

fn finalize_snapshot(
    t0: Instant,
    is_elevated: bool,
    mut ports: Vec<OpenPortEntry>,
    mut files: Vec<LockedFileEntry>,
) -> InspectorSnapshot {

    // Sort ports: LISTEN first, then ESTABLISHED, then ascending port number
    ports.sort_by(|a, b| {
        let rank = |s: &str| match s {
            "LISTEN" => 0u8,
            "ESTABLISHED" => 1,
            _ => 2,
        };
        rank(&a.state)
            .cmp(&rank(&b.state))
            .then_with(|| a.port.cmp(&b.port))
            .then_with(|| a.process.cmp(&b.process))
    });

    // Deduplicate identical (pid, protocol, port, state) entries
    let mut seen_ports = std::collections::HashSet::new();
    ports.retain(|p| seen_ports.insert((p.pid, p.protocol.clone(), p.port, p.state.clone())));

    // Sort files: genuine locks first, then databases/locks/disk-images/workspace, then write files
    files.sort_by(|a, b| {
        let cat_rank = |c: &str| match c {
            "Lock" => 0u8,
            "Database" => 1,
            "Disk Image" => 2,
            "Workspace" => 3,
            "Log" => 4,
            _ => 5,
        };
        b.is_locked
            .cmp(&a.is_locked)
            .then_with(|| cat_rank(&a.category).cmp(&cat_rank(&b.category)))
            .then_with(|| a.process.cmp(&b.process))
            .then_with(|| a.short_name.cmp(&b.short_name))
    });
    let mut seen_files = std::collections::HashSet::new();
    files.retain(|f| seen_files.insert((f.pid, f.path.clone())));

    let total_listening_ports = ports.iter().filter(|p| p.state == "LISTEN").count();
    let total_active_ports = ports.len();
    let total_locked_files = files.iter().filter(|f| f.is_locked).count();
    let total_open_write_files = files.len();

    let port_flows = build_port_sankey(&ports, 14);
    let file_flows = build_file_sankey(&files, 14);
    let host_flows = build_host_sankey(&ports, 14);

    // Keep payload snappy for UI / IPC while preserving top entries
    ports.truncate(80);
    files.truncate(80);

    InspectorSnapshot {
        captured_at: Utc::now(),
        scan_ms: t0.elapsed().as_millis() as u64,
        is_elevated,
        total_listening_ports,
        total_active_ports,
        total_locked_files,
        total_open_write_files,
        ports,
        files,
        port_flows,
        file_flows,
        host_flows,
    }
}

fn short_display_path(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    let parts: Vec<&str> = trimmed.split('/').filter(|s| !s.is_empty()).collect();
    if parts.len() >= 2 {
        let fname = parts[parts.len() - 1];
        let parent = parts[parts.len() - 2];
        if fname.len() > 26 {
            fname.chars().take(26).collect()
        } else {
            format!("{}/{}", parent.chars().take(12).collect::<String>(), fname)
        }
    } else {
        parts.last().copied().unwrap_or(path).to_string()
    }
}

fn classify_file(path: &str, kernel_locked: bool) -> (String, bool) {
    let lower = path.to_ascii_lowercase();
    let fname = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    if kernel_locked
        || fname.ends_with(".lock")
        || fname.ends_with(".lck")
        || fname.ends_with(".pid")
        || fname == "lock"
        || fname == "singletonlock"
        || fname.contains(".lock.")
    {
        return ("Lock".into(), true);
    }
    if fname.ends_with(".sqlite")
        || fname.ends_with(".sqlite3")
        || fname.ends_with(".db")
        || fname.ends_with(".db-wal")
        || fname.ends_with(".db-shm")
        || fname.ends_with("-wal")
        || fname.ends_with("-shm")
        || fname.ends_with(".ldb")
    {
        let locked = fname.ends_with("-wal") || fname.ends_with("-shm") || fname.ends_with(".ldb");
        return ("Database".into(), locked);
    }
    if fname.ends_with(".img")
        || fname.ends_with(".qcow2")
        || fname.ends_with(".vmdk")
        || fname.ends_with(".dmg")
        || fname.ends_with(".sparsebundle")
    {
        return ("Disk Image".into(), true);
    }
    if fname.ends_with(".log") || lower.contains("/logs/") {
        return ("Log".into(), false);
    }
    if lower.contains("/users/") || lower.contains("/home/") || lower.contains("/volumes/") {
        return ("Workspace".into(), false);
    }
    ("Write File".into(), false)
}

fn build_port_sankey(ports: &[OpenPortEntry], max_flows: usize) -> Vec<SankeyFlow> {
    // Prefer LISTEN ports + top ESTABLISHED connections for clear Sankey ribbons
    let mut agg: BTreeMap<(String, String, String), u32> = BTreeMap::new();
    for p in ports.iter().take(48) {
        let src: String = p.process.chars().take(16).collect();
        let tgt = if p.port > 0 {
            format!(":{} {}", p.port, p.protocol)
        } else {
            format!("* {}", p.protocol)
        };
        let tag = if p.state == "LISTEN" {
            "LISTEN".to_string()
        } else if p.protocol == "UDP" {
            "UDP".to_string()
        } else {
            "ESTABLISHED".to_string()
        };
        *agg.entry((src, tgt, tag)).or_insert(0) += 1;
    }
    let mut flows: Vec<SankeyFlow> = agg
        .into_iter()
        .map(|((source, target, tag), weight)| SankeyFlow {
            source,
            target,
            weight,
            tag,
        })
        .collect();
    flows.sort_by(|a, b| {
        let r = |t: &str| match t {
            "LISTEN" => 0u8,
            "ESTABLISHED" => 1,
            _ => 2,
        };
        r(&a.tag)
            .cmp(&r(&b.tag))
            .then_with(|| b.weight.cmp(&a.weight))
            .then_with(|| a.source.cmp(&b.source))
    });
    flows.truncate(max_flows);
    flows
}

fn build_file_sankey(files: &[LockedFileEntry], max_flows: usize) -> Vec<SankeyFlow> {
    let mut agg: BTreeMap<(String, String, String), u32> = BTreeMap::new();
    for f in files.iter().take(64) {
        let src: String = f.process.chars().take(16).collect();
        let fname = f.path.rsplit('/').next().unwrap_or(&f.short_name);
        let clean: String = fname.chars().take(18).collect();
        let tgt = if f.is_locked {
            format!("🔒 {clean}")
        } else {
            clean
        };
        let tag = if f.is_locked {
            "LOCK".to_string()
        } else if f.category == "Database" || f.category == "Workspace" {
            f.category.clone()
        } else {
            f.access.clone()
        };
        *agg.entry((src, tgt, tag)).or_insert(0) += 1;
    }
    let mut flows: Vec<SankeyFlow> = agg
        .into_iter()
        .map(|((source, target, tag), weight)| SankeyFlow {
            source,
            target,
            weight,
            tag,
        })
        .collect();
    flows.sort_by(|a, b| {
        (b.tag == "LOCK")
            .cmp(&(a.tag == "LOCK"))
            .then_with(|| b.weight.cmp(&a.weight))
            .then_with(|| a.source.cmp(&b.source))
    });
    flows.truncate(max_flows);
    flows
}

fn split_remote_host_port(remote: &str) -> Option<(String, u16)> {
    let trimmed = remote.trim();
    if trimmed.is_empty() || trimmed == "*:*" {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix('[') {
        if let Some((ip, port_part)) = rest.split_once("]:") {
            let port = port_part.parse::<u16>().unwrap_or(0);
            if ip.is_empty() || ip == "::" || ip == "::1" {
                return None;
            }
            return Some((ip.to_string(), port));
        }
    }
    if let Some((ip, port_part)) = trimmed.rsplit_once(':') {
        let port = port_part.parse::<u16>().unwrap_or(0);
        if ip.is_empty() || ip == "*" || ip == "0.0.0.0" || ip == "127.0.0.1" || ip == "::1" || ip == "::" {
            return None;
        }
        return Some((ip.to_string(), port));
    }
    None
}

fn compact_host_label(raw: &str) -> String {
    let mut s = raw.trim().trim_end_matches('.').to_string();
    for suffix in [".local", ".lan", ".home", ".localdomain"] {
        if s.to_ascii_lowercase().ends_with(suffix) {
            s.truncate(s.len() - suffix.len());
            break;
        }
    }
    if s.len() <= 18 {
        return s;
    }
    let parts: Vec<&str> = s.split('.').filter(|p| !p.is_empty()).collect();
    if parts.len() >= 3 {
        let tail2 = format!("{}.{}", parts[parts.len() - 2], parts[parts.len() - 1]);
        if tail2.len() <= 18 {
            return tail2;
        }
    }
    s.chars().take(18).collect()
}

fn rdns_lookup_cached(ip: &str) -> String {
    use std::collections::HashMap as StdHashMap;
    use std::sync::{Mutex, OnceLock};

    static CACHE: OnceLock<Mutex<StdHashMap<String, String>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(StdHashMap::new()));
    if let Ok(g) = cache.lock() {
        if let Some(v) = g.get(ip) {
            return v.clone();
        }
    }

    let resolved = {
        #[cfg(unix)]
        {
            use std::net::IpAddr;
            if let Ok(addr) = ip.parse::<IpAddr>() {
                let mut host_buf = [0 as libc::c_char; 256];
                let ok = match addr {
                    IpAddr::V4(v4) => {
                        let mut sin: libc::sockaddr_in = unsafe { std::mem::zeroed() };
                        sin.sin_family = libc::AF_INET as libc::sa_family_t;
                        sin.sin_addr = libc::in_addr { s_addr: u32::from(v4).to_be() };
                        unsafe {
                            libc::getnameinfo(
                                (&sin as *const libc::sockaddr_in).cast(),
                                std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t,
                                host_buf.as_mut_ptr(),
                                host_buf.len() as _,
                                std::ptr::null_mut(),
                                0,
                                libc::NI_NAMEREQD,
                            ) == 0
                        }
                    }
                    IpAddr::V6(v6) => {
                        let mut sin6: libc::sockaddr_in6 = unsafe { std::mem::zeroed() };
                        sin6.sin6_family = libc::AF_INET6 as libc::sa_family_t;
                        sin6.sin6_addr = libc::in6_addr { s6_addr: v6.octets() };
                        unsafe {
                            libc::getnameinfo(
                                (&sin6 as *const libc::sockaddr_in6).cast(),
                                std::mem::size_of::<libc::sockaddr_in6>() as libc::socklen_t,
                                host_buf.as_mut_ptr(),
                                host_buf.len() as _,
                                std::ptr::null_mut(),
                                0,
                                libc::NI_NAMEREQD,
                            ) == 0
                        }
                    }
                };
                if ok {
                    let s = unsafe { std::ffi::CStr::from_ptr(host_buf.as_ptr()) }
                        .to_string_lossy()
                        .to_string();
                    if !s.is_empty() && s != ip {
                        compact_host_label(&s)
                    } else {
                        compact_host_label(ip)
                    }
                } else {
                    compact_host_label(ip)
                }
            } else {
                compact_host_label(ip)
            }
        }
        #[cfg(not(unix))]
        {
            compact_host_label(ip)
        }
    };

    if let Ok(mut g) = cache.lock() {
        if g.len() > 256 {
            g.clear();
        }
        g.insert(ip.to_string(), resolved.clone());
    }
    resolved
}

fn host_flow_tag(proto: &str, rport: u16) -> String {
    if proto.starts_with("UDP") {
        if rport == 53 || rport == 853 || rport == 5353 {
            "DNS".into()
        } else {
            "UDP".into()
        }
    } else {
        match rport {
            443 | 8443 => "HTTPS".into(),
            80 | 8080 => "HTTP".into(),
            53 | 853 => "DNS".into(),
            22 => "SSH".into(),
            _ => "ESTABLISHED".into(),
        }
    }
}

/// Aggregates active sockets into `Process -> Remote Host` Sankey ribbons.
pub fn build_host_sankey(ports: &[OpenPortEntry], max_flows: usize) -> Vec<SankeyFlow> {
    let mut raw_agg: BTreeMap<(String, String, String), u32> = BTreeMap::new();
    let mut unique_ips: Vec<String> = Vec::new();
    let mut ip_seen = std::collections::HashSet::new();

    for p in ports.iter() {
        let Some(ref rem) = p.remote_addr else { continue };
        let Some((ip, rport)) = split_remote_host_port(rem) else { continue };
        if ip_seen.insert(ip.clone()) && unique_ips.len() < 16 {
            unique_ips.push(ip.clone());
        }
        let src: String = p.process.chars().take(16).collect();
        let tag = host_flow_tag(&p.protocol, rport);
        *raw_agg.entry((src, ip, tag)).or_insert(0) += 1;
    }

    if raw_agg.is_empty() {
        return Vec::new();
    }

    // Resolve top unique remote IPs in parallel with bounded threads
    let resolved_map: std::collections::HashMap<String, String> = std::thread::scope(|s| {
        let handles: Vec<_> = unique_ips
            .into_iter()
            .map(|ip| {
                s.spawn(move || {
                    let h = rdns_lookup_cached(&ip);
                    (ip, h)
                })
            })
            .collect();
        handles
            .into_iter()
            .filter_map(|h| h.join().ok())
            .collect()
    });

    let mut agg: BTreeMap<(String, String, String), u32> = BTreeMap::new();
    for ((src, ip, tag), w) in raw_agg {
        let tgt = resolved_map
            .get(&ip)
            .cloned()
            .unwrap_or_else(|| compact_host_label(&ip));
        *agg.entry((src, tgt, tag)).or_insert(0) += w;
    }

    let mut flows: Vec<SankeyFlow> = agg
        .into_iter()
        .map(|((source, target, tag), weight)| SankeyFlow {
            source,
            target,
            weight,
            tag,
        })
        .collect();
    flows.sort_by(|a, b| {
        b.weight
            .cmp(&a.weight)
            .then_with(|| a.source.cmp(&b.source))
            .then_with(|| a.target.cmp(&b.target))
    });
    flows.truncate(max_flows);
    flows
}

/// Non-blocking stale-while-revalidate `Process -> Remote Host` traffic Sankey collector.
/// Returns the cached flows immediately (0 ms on main thread) and refreshes in the background.
pub fn sample_traffic_host_flows() -> Vec<SankeyFlow> {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, OnceLock};
    use std::time::Duration;

    static CACHE: OnceLock<Mutex<(Instant, Vec<SankeyFlow>)>> = OnceLock::new();
    static REFRESHING: AtomicBool = AtomicBool::new(false);

    let cache = CACHE.get_or_init(|| {
        Mutex::new((
            Instant::now() - Duration::from_secs(60),
            Vec::new(),
        ))
    });
    let (stale, cached) = if let Ok(g) = cache.lock() {
        (g.0.elapsed() >= Duration::from_secs(10) || g.1.is_empty(), g.1.clone())
    } else {
        (false, Vec::new())
    };
    if stale && !REFRESHING.swap(true, Ordering::AcqRel) {
        std::thread::spawn(move || {
            let ports = collect_sockets_only();
            let flows = build_host_sankey(&ports, 14);
            if let Ok(mut g) = cache.lock() {
                g.0 = Instant::now();
                g.1 = flows;
            }
            REFRESHING.store(false, Ordering::Release);
        });
    }
    cached
}

fn collect_sockets_only() -> Vec<OpenPortEntry> {
    #[cfg(target_os = "macos")]
    {
        use std::process::Command;
        Command::new("/usr/sbin/lsof")
            .args(["-nP", "-iTCP", "-iUDP", "-F", "pcnPTf"])
            .output()
            .map(|o| parse_lsof_ports(&String::from_utf8_lossy(&o.stdout)))
            .unwrap_or_default()
    }
    #[cfg(not(target_os = "macos"))]
    {
        collect_platform().0
    }
}

// ---------------------------------------------------------------------------
// macOS Implementation (`lsof -nP -iTCP -iUDP` + `lsof -nP -F pcnfatl`)
// ---------------------------------------------------------------------------

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn parse_lsof_ports(text: &str) -> Vec<OpenPortEntry> {
    let mut ports = Vec::new();
    let mut pid: i32 = 0;
    let mut cmd = String::new();
    let mut proto = String::new();
    let mut name = String::new();
    let mut state = String::new();

    let flush_port = |ports: &mut Vec<OpenPortEntry>,
                      pid: i32,
                      cmd: &str,
                      proto: &str,
                      name: &str,
                      state: &str| {
        if pid <= 0 || cmd.is_empty() || name.is_empty() {
            return;
        }
        let (local, remote) = if let Some((l, r)) = name.split_once("->") {
            (l.to_string(), Some(r.to_string()))
        } else {
            (name.to_string(), None)
        };
        let port = local
            .rsplit(':')
            .next()
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(0);
        if port == 0 {
            return;
        }
        let st = if !state.is_empty() {
            state.to_string()
        } else if proto == "UDP" {
            "BOUND".to_string()
        } else if remote.is_some() {
            "ESTABLISHED".to_string()
        } else {
            "LISTEN".to_string()
        };
        ports.push(OpenPortEntry {
            pid,
            process: cmd.to_string(),
            protocol: if proto.is_empty() { "TCP".into() } else { proto.to_string() },
            local_addr: local,
            port,
            remote_addr: remote,
            state: st,
        });
    };

    for line in text.lines() {
        if line.is_empty() {
            continue;
        }
        let (tag, val) = line.split_at(1);
        match tag {
            "p" => {
                flush_port(&mut ports, pid, &cmd, &proto, &name, &state);
                pid = val.parse().unwrap_or(0);
                cmd.clear();
                proto.clear();
                name.clear();
                state.clear();
            }
            "c" => cmd = val.replace("\\x20", " "),
            "f" => {
                flush_port(&mut ports, pid, &cmd, &proto, &name, &state);
                proto.clear();
                name.clear();
                state.clear();
            }
            "P" => proto = val.to_string(),
            "n" => name = val.to_string(),
            "T" => {
                if let Some(st) = val.strip_prefix("ST=") {
                    state = st.to_string();
                }
            }
            _ => {}
        }
    }
    flush_port(&mut ports, pid, &cmd, &proto, &name, &state);
    ports
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn parse_lsof_files(text: &str) -> Vec<LockedFileEntry> {
    let mut files = Vec::new();
    let mut pid: i32 = 0;
    let mut cmd = String::new();
    let mut access = String::new();
    let mut lock = String::new();
    let mut ftype = String::new();

    for line in text.lines() {
        if line.is_empty() {
            continue;
        }
        let (tag, val) = line.split_at(1);
        match tag {
            "p" => {
                pid = val.parse().unwrap_or(0);
                cmd.clear();
            }
            "c" => cmd = val.replace("\\x20", " "),
            "f" => {
                access.clear();
                lock.clear();
                ftype.clear();
            }
            "a" => access = val.to_string(),
            "l" => lock = val.trim().to_string(),
            "t" => ftype = val.to_string(),
            "n" => {
                if pid <= 0 || cmd.is_empty() || ftype != "REG" {
                    continue;
                }
                let kernel_locked = !lock.is_empty();
                let is_write = access == "w" || access == "u";
                if !kernel_locked && !is_write {
                    continue;
                }
                if val.starts_with("/dev")
                    || val.contains("/com.apple.metal/")
                    || val.contains("/CoreGraphics/")
                    || val.starts_with("/System/Library/")
                {
                    continue;
                }
                let (category, is_locked) = classify_file(val, kernel_locked);
                let acc_lbl = if is_locked {
                    "LOCK"
                } else if access == "u" {
                    "RW"
                } else {
                    "W"
                };
                files.push(LockedFileEntry {
                    pid,
                    process: cmd.clone(),
                    path: val.to_string(),
                    short_name: short_display_path(val),
                    category,
                    access: acc_lbl.into(),
                    is_locked,
                });
            }
            _ => {}
        }
    }
    files
}

#[cfg(target_os = "macos")]
fn collect_platform() -> (Vec<OpenPortEntry>, Vec<LockedFileEntry>) {
    use std::process::Command;

    let ports = Command::new("/usr/sbin/lsof")
        .args(["-nP", "-iTCP", "-iUDP", "-F", "pcnPTf"])
        .output()
        .map(|o| parse_lsof_ports(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default();

    let files = Command::new("/usr/sbin/lsof")
        .args(["-nP", "-F", "pcnfatl"])
        .output()
        .map(|o| parse_lsof_files(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default();

    (ports, files)
}

// ---------------------------------------------------------------------------
// Linux & Android Implementation (100% Pure Rust: /proc/net/*, /proc/locks, /proc/<pid>/fd)
// ---------------------------------------------------------------------------

#[cfg(any(target_os = "linux", target_os = "android"))]
fn collect_platform() -> (Vec<OpenPortEntry>, Vec<LockedFileEntry>) {
    use std::fs;
    use std::net::{Ipv4Addr, Ipv6Addr};

    // 1. Parse /proc/net/{tcp,tcp6,udp,udp6} -> map socket inode -> (proto, local, port, remote, state)
    struct RawSock {
        proto: &'static str,
        local_addr: String,
        port: u16,
        remote_addr: Option<String>,
        state: &'static str,
    }

    fn parse_hex_ip_port(token: &str, v6: bool) -> (String, u16) {
        let Some((ip_hex, port_hex)) = token.split_once(':') else {
            return (token.to_string(), 0);
        };
        let port = u16::from_str_radix(port_hex, 16).unwrap_or(0);
        if !v6 && ip_hex.len() == 8 {
            if let Ok(raw) = u32::from_str_radix(ip_hex, 16) {
                let ip = Ipv4Addr::from(u32::from_le(raw));
                let s = if ip.is_unspecified() { "*".to_string() } else { ip.to_string() };
                return (format!("{s}:{port}"), port);
            }
        } else if v6 && ip_hex.len() == 32 {
            let mut bytes = [0u8; 16];
            let mut ok = true;
            for chunk in 0..4 {
                if let Ok(w) = u32::from_str_radix(&ip_hex[chunk * 8..(chunk + 1) * 8], 16) {
                    let b = w.to_ne_bytes();
                    bytes[chunk * 4..chunk * 4 + 4].copy_from_slice(&b);
                } else {
                    ok = false;
                }
            }
            if ok {
                let ip = Ipv6Addr::from(bytes);
                let s = if ip.is_unspecified() { "*".to_string() } else { format!("[{ip}]") };
                return (format!("{s}:{port}"), port);
            }
        }
        (format!("*:{port}"), port)
    }

    let mut inode_to_sock: HashMap<u64, RawSock> = HashMap::new();
    for (path, proto, v6) in [
        ("/proc/net/tcp", "TCP", false),
        ("/proc/net/tcp6", "TCP", true),
        ("/proc/net/udp", "UDP", false),
        ("/proc/net/udp6", "UDP", true),
    ] {
        if let Ok(txt) = fs::read_to_string(path) {
            for line in txt.lines().skip(1) {
                let cols: Vec<&str> = line.split_whitespace().collect();
                if cols.len() < 10 {
                    continue;
                }
                let (local_addr, port) = parse_hex_ip_port(cols[1], v6);
                let (rem_str, rem_port) = parse_hex_ip_port(cols[2], v6);
                let st = match cols[3] {
                    "0A" => "LISTEN",
                    "01" => "ESTABLISHED",
                    "06" => "TIME_WAIT",
                    "07" if proto == "UDP" => "BOUND",
                    _ if proto == "UDP" => "BOUND",
                    _ => continue,
                };
                if st == "TIME_WAIT" || port == 0 {
                    continue;
                }
                if let Ok(inode) = cols[9].parse::<u64>() {
                    if inode > 0 {
                        inode_to_sock.insert(
                            inode,
                            RawSock {
                                proto,
                                local_addr,
                                port,
                                remote_addr: if rem_port > 0 { Some(rem_str) } else { None },
                                state: st,
                            },
                        );
                    }
                }
            }
        }
    }

    // 2. Parse /proc/locks -> set of (pid, inode) with genuine kernel FLOCK/POSIX locks!
    let mut locked_pid_inodes: HashMap<i32, Vec<u64>> = HashMap::new();
    if let Ok(txt) = fs::read_to_string("/proc/locks") {
        for line in txt.lines() {
            let cols: Vec<&str> = line.split_whitespace().collect();
            // Format: 1: POSIX ADVISORY WRITE 1234 08:01:54321 0 EOF
            if cols.len() >= 6 {
                if let Ok(pid) = cols[4].parse::<i32>() {
                    if let Some(ino_str) = cols[5].rsplit(':').next() {
                        if let Ok(ino) = ino_str.parse::<u64>() {
                            locked_pid_inodes.entry(pid).or_default().push(ino);
                        }
                    }
                }
            }
        }
    }

    let mut ports = Vec::new();
    let mut files = Vec::new();
    let mut matched_inodes = std::collections::HashSet::new();

    // 3. Walk /proc/<pid>/fd (or /proc/self/fd on sandboxed Android)
    let mut pids: Vec<i32> = Vec::new();
    if let Ok(entries) = fs::read_dir("/proc") {
        for e in entries.flatten() {
            if let Ok(p) = e.file_name().to_string_lossy().parse::<i32>() {
                pids.push(p);
            }
        }
    }
    if pids.is_empty() {
        pids.push(std::process::id() as i32);
    }

    for pid in pids {
        let pdir = format!("/proc/{pid}");
        let comm = fs::read_to_string(format!("{pdir}/comm"))
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| format!("pid-{pid}"));
        let Ok(fds) = fs::read_dir(format!("{pdir}/fd")) else {
            continue;
        };
        let pid_locks = locked_pid_inodes.get(&pid);

        for fd_ent in fds.flatten() {
            let Ok(link) = fs::read_link(fd_ent.path()) else {
                continue;
            };
            let target = link.to_string_lossy();
            if let Some(inner) = target
                .strip_prefix("socket:[")
                .and_then(|s| s.strip_suffix(']'))
            {
                if let Ok(ino) = inner.parse::<u64>() {
                    if let Some(sk) = inode_to_sock.get(&ino) {
                        matched_inodes.insert(ino);
                        ports.push(OpenPortEntry {
                            pid,
                            process: comm.clone(),
                            protocol: sk.proto.to_string(),
                            local_addr: sk.local_addr.clone(),
                            port: sk.port,
                            remote_addr: sk.remote_addr.clone(),
                            state: sk.state.to_string(),
                        });
                    }
                }
            } else if target.starts_with('/')
                && !target.starts_with("/dev")
                && !target.starts_with("/proc")
                && !target.starts_with("/sys")
                && !target.ends_with(" (deleted)")
            {
                // Check fdinfo open flags (O_WRONLY = 1, O_RDWR = 2) and kernel lock inode match
                let fd_name = fd_ent.file_name().to_string_lossy().to_string();
                let mut is_write = false;
                let mut access = "R";
                if let Ok(info) = fs::read_to_string(format!("{pdir}/fdinfo/{fd_name}")) {
                    for l in info.lines() {
                        if let Some(fl) = l.strip_prefix("flags:") {
                            if let Ok(bits) = u32::from_str_radix(fl.trim(), 8) {
                                let mode = bits & 3;
                                if mode == 1 {
                                    is_write = true;
                                    access = "W";
                                } else if mode == 2 {
                                    is_write = true;
                                    access = "RW";
                                }
                            }
                        }
                    }
                }
                let mut kernel_locked = false;
                if let Some(inodes) = pid_locks {
                    if let Ok(md) = fs::metadata(&*target) {
                        use std::os::unix::fs::MetadataExt;
                        if inodes.contains(&md.ino()) {
                            kernel_locked = true;
                        }
                    }
                }
                if kernel_locked || is_write {
                    let (category, is_locked) = classify_file(&target, kernel_locked);
                    files.push(LockedFileEntry {
                        pid,
                        process: comm.clone(),
                        path: target.to_string(),
                        short_name: short_display_path(&target),
                        category,
                        access: if is_locked { "LOCK".into() } else { access.into() },
                        is_locked,
                    });
                }
            }
        }
    }

    // Include remaining listening sockets owned by root/other users cleanly
    for (ino, sk) in inode_to_sock {
        if !matched_inodes.contains(&ino) && sk.state == "LISTEN" {
            ports.push(OpenPortEntry {
                pid: 0,
                process: "system/root".into(),
                protocol: sk.proto.to_string(),
                local_addr: sk.local_addr,
                port: sk.port,
                remote_addr: sk.remote_addr,
                state: sk.state.to_string(),
            });
        }
    }

    (ports, files)
}

// ---------------------------------------------------------------------------
// Windows 11 Implementation (`netstat -ano` + process PID table)
// ---------------------------------------------------------------------------

#[cfg(target_os = "windows")]
fn collect_platform() -> (Vec<OpenPortEntry>, Vec<LockedFileEntry>) {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    // Build PID -> Process Name lookup via tasklist /FO CSV /NH
    let mut pid_names: HashMap<i32, String> = HashMap::new();
    if let Ok(out) = Command::new("tasklist")
        .args(["/FO", "CSV", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let parts: Vec<&str> = line.split("\",\"").collect();
            if parts.len() >= 2 {
                let name = parts[0].trim_matches('"').trim_end_matches(".exe").to_string();
                if let Ok(pid) = parts[1].trim_matches('"').parse::<i32>() {
                    pid_names.insert(pid, name);
                }
            }
        }
    }

    let mut ports = Vec::new();
    if let Ok(out) = Command::new("netstat")
        .args(["-ano"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() < 4 {
                continue;
            }
            let proto = cols[0];
            if proto != "TCP" && proto != "UDP" {
                continue;
            }
            let local = cols[1].to_string();
            let port = local
                .rsplit(':')
                .next()
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(0);
            if port == 0 {
                continue;
            }
            let (remote, state, pid_str) = if proto == "TCP" && cols.len() >= 5 {
                let st = match cols[3] {
                    "LISTENING" => "LISTEN",
                    other => other,
                };
                if st == "TIME_WAIT" {
                    continue;
                }
                let rem = if cols[2].ends_with(":0") { None } else { Some(cols[2].to_string()) };
                (rem, st.to_string(), cols[4])
            } else {
                (None, "BOUND".to_string(), cols[3])
            };
            let pid = pid_str.parse::<i32>().unwrap_or(0);
            let process = pid_names
                .get(&pid)
                .cloned()
                .unwrap_or_else(|| if pid == 4 { "System".into() } else { format!("pid-{pid}") });
            ports.push(OpenPortEntry {
                pid,
                process,
                protocol: proto.to_string(),
                local_addr: local,
                port,
                remote_addr: remote,
                state,
            });
        }
    }

    // Enumerate OpenStatMenus & common user lock/database files in AppData / Temp
    let mut files = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        let dir = std::path::PathBuf::from(appdata).join("OStatMenus");
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for ent in rd.flatten() {
                let p = ent.path().to_string_lossy().to_string();
                let (category, is_locked) = classify_file(&p, false);
                files.push(LockedFileEntry {
                    pid: std::process::id() as i32,
                    process: "OpenStatMenus".into(),
                    short_name: short_display_path(&p.replace('\\', "/")),
                    path: p,
                    category,
                    access: if is_locked { "LOCK".into() } else { "RW".into() },
                    is_locked,
                });
            }
        }
    }

    (ports, files)
}

// ---------------------------------------------------------------------------
// Apple Mobile (iOS / iPadOS / tvOS / visionOS / watchOS) Sandbox-Safe Inspector
// ---------------------------------------------------------------------------

#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos", target_os = "watchos"))]
fn collect_platform() -> (Vec<OpenPortEntry>, Vec<LockedFileEntry>) {
    use std::ffi::CStr;

    let mut ports = Vec::new();
    let mut files = Vec::new();
    let pid = std::process::id() as i32;

    let subsystem_for_path = |p: &str| -> String {
        if p.contains("history.sqlite") || p.ends_with(".sqlite") || p.ends_with("-wal") || p.ends_with("-shm") {
            "History DB".into()
        } else if p.contains("/Library/Preferences") || p.contains("/Library/Caches") || p.contains("OStatMenus") {
            "App Sandbox".into()
        } else if p.contains("OStatMenus.app") || p.contains(".car") || p.contains(".nib") {
            "App Bundle".into()
        } else if p.contains("Font") || p.contains("Metal") || p.contains("CoreUI") {
            "UIKit / Metal".into()
        } else {
            "iOS Runtime".into()
        }
    };

    // Inspect own app's active file descriptors via public POSIX fcntl(F_GETPATH) & getsockname/getpeername
    for fd in 3..512 {
        let mut path_buf = [0i8; libc::PATH_MAX as usize];
        let r = unsafe { libc::fcntl(fd, libc::F_GETPATH, path_buf.as_mut_ptr()) };
        if r == 0 {
            let s = unsafe { CStr::from_ptr(path_buf.as_ptr()) }
                .to_string_lossy()
                .to_string();
            if !s.is_empty() && !s.starts_with("/dev") {
                let (category, is_locked) = classify_file(&s, false);
                let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
                let mode = flags & libc::O_ACCMODE;
                let access = if is_locked {
                    "LOCK"
                } else if mode == libc::O_RDWR {
                    "RW"
                } else if mode == libc::O_WRONLY {
                    "W"
                } else {
                    "R"
                };
                let process = subsystem_for_path(&s);
                files.push(LockedFileEntry {
                    pid,
                    process,
                    short_name: short_display_path(&s),
                    path: s,
                    category,
                    access: access.into(),
                    is_locked,
                });
            }
            continue;
        }

        // Check if fd is an active IPv4 / IPv6 / Unix domain socket
        let mut sa: libc::sockaddr_storage = unsafe { std::mem::zeroed() };
        let mut slen = std::mem::size_of::<libc::sockaddr_storage>() as libc::socklen_t;
        if unsafe { libc::getsockname(fd, (&mut sa as *mut libc::sockaddr_storage).cast(), &mut slen) } == 0 {
            let mut stype: libc::c_int = 0;
            let mut stlen = std::mem::size_of::<libc::c_int>() as libc::socklen_t;
            let _ = unsafe {
                libc::getsockopt(
                    fd,
                    libc::SOL_SOCKET,
                    libc::SO_TYPE,
                    (&mut stype as *mut libc::c_int).cast(),
                    &mut stlen,
                )
            };
            let proto = if stype == libc::SOCK_DGRAM { "UDP" } else { "TCP" };

            let mut peer: libc::sockaddr_storage = unsafe { std::mem::zeroed() };
            let mut plen = std::mem::size_of::<libc::sockaddr_storage>() as libc::socklen_t;
            let has_peer = unsafe {
                libc::getpeername(fd, (&mut peer as *mut libc::sockaddr_storage).cast(), &mut plen)
            } == 0;

            let family = sa.ss_family as i32;
            if family == libc::AF_INET {
                let sin = unsafe { &*(&sa as *const libc::sockaddr_storage as *const libc::sockaddr_in) };
                let lport = u16::from_be(sin.sin_port);
                let lip = std::net::Ipv4Addr::from(u32::from_be(sin.sin_addr.s_addr));
                let (remote_addr, rport) = if has_peer && peer.ss_family as i32 == libc::AF_INET {
                    let psin = unsafe { &*(&peer as *const libc::sockaddr_storage as *const libc::sockaddr_in) };
                    let pip = std::net::Ipv4Addr::from(u32::from_be(psin.sin_addr.s_addr));
                    let rp = u16::from_be(psin.sin_port);
                    (Some(format!("{pip}:{rp}")), rp)
                } else {
                    (None, 0)
                };
                let port = if rport > 0 { rport } else { lport };
                if port > 0 {
                    let state = if has_peer {
                        "ESTABLISHED"
                    } else if proto == "UDP" {
                        "BOUND"
                    } else {
                        "LISTEN"
                    };
                    let proc_label = if rport == 443 || rport == 80 {
                        "URLSession"
                    } else if proto == "UDP" {
                        "DNS / UDP"
                    } else {
                        "App Socket"
                    };
                    ports.push(OpenPortEntry {
                        pid,
                        process: proc_label.into(),
                        protocol: proto.into(),
                        local_addr: format!("{lip}:{lport}"),
                        port,
                        remote_addr,
                        state: state.into(),
                    });
                }
            } else if family == libc::AF_INET6 {
                let sin6 = unsafe { &*(&sa as *const libc::sockaddr_storage as *const libc::sockaddr_in6) };
                let lport = u16::from_be(sin6.sin6_port);
                let lip = std::net::Ipv6Addr::from(sin6.sin6_addr.s6_addr);
                let (remote_addr, rport) = if has_peer && peer.ss_family as i32 == libc::AF_INET6 {
                    let psin6 = unsafe { &*(&peer as *const libc::sockaddr_storage as *const libc::sockaddr_in6) };
                    let pip = std::net::Ipv6Addr::from(psin6.sin6_addr.s6_addr);
                    let rp = u16::from_be(psin6.sin6_port);
                    (Some(format!("[{pip}]:{rp}")), rp)
                } else {
                    (None, 0)
                };
                let port = if rport > 0 { rport } else { lport };
                if port > 0 {
                    let state = if has_peer { "ESTABLISHED" } else { "LISTEN" };
                    let proc_label = if rport == 443 || rport == 80 {
                        "URLSession v6"
                    } else {
                        "App Socket v6"
                    };
                    ports.push(OpenPortEntry {
                        pid,
                        process: proc_label.into(),
                        protocol: proto.into(),
                        local_addr: format!("[{lip}]:{lport}"),
                        port,
                        remote_addr,
                        state: state.into(),
                    });
                }
            } else if family == libc::AF_UNIX {
                let sun = unsafe {
                    &*((if has_peer { &peer } else { &sa }) as *const libc::sockaddr_storage
                        as *const libc::sockaddr_un)
                };
                let upath = unsafe { CStr::from_ptr(sun.sun_path.as_ptr()) }
                    .to_string_lossy()
                    .to_string();
                if !upath.is_empty() {
                    let svc = upath.rsplit('/').next().unwrap_or("ipc").to_string();
                    ports.push(OpenPortEntry {
                        pid,
                        process: "iOS IPC".into(),
                        protocol: "UNIX".into(),
                        local_addr: upath,
                        port: fd as u16,
                        remote_addr: Some(svc),
                        state: "ESTABLISHED".into(),
                    });
                }
            }
        }
    }

    (ports, files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_on_demand_ports_files_and_sankey_flows() {
        let snap = sample_ports_and_files();
        assert!(snap.scan_ms < 10_000);
        // On a live dev host, at least some ports or files should be discovered cleanly
        assert!(snap.ports.len() + snap.files.len() > 0);
        if !snap.ports.is_empty() {
            assert!(!snap.port_flows.is_empty());
        }
    }

    #[test]
    fn host_sankey_aggregates_remote_hosts_and_service_tags() {
        let synthetic = vec![
            OpenPortEntry {
                pid: 101,
                process: "Browser".into(),
                protocol: "TCP".into(),
                local_addr: "198.51.100.20:51000".into(),
                port: 51000,
                remote_addr: Some("198.51.100.10:443".into()),
                state: "ESTABLISHED".into(),
            },
            OpenPortEntry {
                pid: 101,
                process: "Browser".into(),
                protocol: "TCP".into(),
                local_addr: "198.51.100.20:51001".into(),
                port: 51001,
                remote_addr: Some("198.51.100.10:443".into()),
                state: "ESTABLISHED".into(),
            },
            OpenPortEntry {
                pid: 102,
                process: "Resolver".into(),
                protocol: "UDP".into(),
                local_addr: "198.51.100.20:51002".into(),
                port: 51002,
                remote_addr: Some("198.51.100.53:53".into()),
                state: "ESTABLISHED".into(),
            },
            OpenPortEntry {
                pid: 103,
                process: "Server".into(),
                protocol: "TCP".into(),
                local_addr: "*:8080".into(),
                port: 8080,
                remote_addr: None,
                state: "LISTEN".into(),
            },
        ];
        let flows = build_host_sankey(&synthetic, 10);
        assert_eq!(flows.len(), 2);
        assert!(flows.iter().any(|f| f.source == "Browser" && f.weight == 2 && f.tag == "HTTPS"));
        assert!(flows.iter().any(|f| f.source == "Resolver" && f.weight == 1 && f.tag == "DNS"));
        assert_eq!(compact_host_label("router01.local."), "router01");
        assert_eq!(compact_host_label("lga34s34-in-f14.1e100.net"), "1e100.net");
    }
}
