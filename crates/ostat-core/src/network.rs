use serde::{Deserialize, Serialize};
#[cfg(target_os = "macos")]
use std::collections::{HashMap, VecDeque};
#[cfg(target_os = "macos")]
use std::ffi::{c_void, CStr};
#[cfg(target_os = "macos")]
use std::net::{Ipv4Addr, Ipv6Addr};
#[cfg(target_os = "macos")]
use std::process::Command;
#[cfg(target_os = "macos")]
use std::ptr;
#[cfg(target_os = "macos")]
use std::sync::{Arc, Mutex};
#[cfg(target_os = "macos")]
use std::time::{Duration, Instant};

#[cfg(target_os = "macos")]
use crate::sys::cf::{cf_dict_get_string, cf_string, kCFAllocatorDefault, CfRef};

#[cfg(target_os = "macos")]
#[link(name = "SystemConfiguration", kind = "framework")]
extern "C" {
    fn SCDynamicStoreCreate(
        allocator: *const c_void,
        name: *const c_void,
        callout: *const c_void,
        context: *const c_void,
    ) -> *const c_void;
    fn SCDynamicStoreCopyValue(store: *const c_void, key: *const c_void) -> *const c_void;
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PingStats {
    pub host: String,
    pub latency_ms: Option<f64>,
    #[serde(default)]
    pub jitter_ms: Option<f64>,
    pub reachable: bool,
    pub history_ms: Vec<f64>,
}

/// Computes rolling ping jitter (mean absolute consecutive delta in ms).
pub fn compute_jitter_ms(history: &[f64]) -> Option<f64> {
    let valid: Vec<f64> = history
        .iter()
        .copied()
        .filter(|&v| v.is_finite() && v > 0.0 && v < 10_000.0)
        .collect();
    if valid.len() < 2 {
        return None;
    }
    let start = valid.len().saturating_sub(12);
    let slice = &valid[start..];
    let mut sum = 0.0;
    for w in slice.windows(2) {
        sum += (w[1] - w[0]).abs();
    }
    Some(sum / (slice.len() - 1) as f64)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SocketStats {
    pub tcp_established: usize,
    pub tcp_listen: usize,
    pub tcp_time_wait: usize,
    pub udp_sockets: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WifiStats {
    pub connected: bool,
    pub interface: String,
    pub ssid: Option<String>,
    pub rssi_dbm: Option<i32>,
    pub noise_dbm: Option<i32>,
    pub tx_rate_mbps: Option<f64>,
    pub channel: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetworkProcessEntry {
    pub name: String,
    pub rx_bytes_per_sec: f64,
    pub tx_bytes_per_sec: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetworkInterface {
    pub name: String,
    pub is_primary: bool,
    pub is_up: bool,
    pub ipv4: Option<String>,
    pub ipv6: Option<String>,
    pub rx_bytes_per_sec: f64,
    pub tx_bytes_per_sec: f64,
    pub total_rx_bytes: u64,
    pub total_tx_bytes: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VpnInfo {
    pub active: bool,
    pub interface: Option<String>,
    pub protocol: Option<String>,
    pub ipv4: Option<String>,
    pub ipv6: Option<String>,
}

/// Detects an active VPN tunnel from enumerated OS interfaces without false positives
/// from macOS/iOS internal `utun0..2` (iCloud/APNs/Continuity) or iOS Wi-Fi Calling ePDG
/// (`ipsec0` on RFC 7335 `192.0.0.0/24`).
pub fn detect_vpn_from_interfaces(interfaces: &[NetworkInterface]) -> VpnInfo {
    fn is_routable_vpn_v4(ip: &str) -> bool {
        !ip.is_empty()
            && !ip.starts_with("127.")
            && !ip.starts_with("169.254.")
            && !ip.starts_with("192.0.0.") // RFC 7335: Apple Wi-Fi Calling ePDG / DS-Lite (NOT user VPN!)
            && ip != "0.0.0.0"
    }
    fn is_non_link_local_v6(ip: &str) -> bool {
        let low = ip.to_ascii_lowercase();
        !low.is_empty() && !low.starts_with("fe80:") && low != "::1" && low != "::"
    }
    fn classify_vpn(name_low: &str, ipv4: Option<&str>) -> Option<&'static str> {
        if name_low.contains("tailscale") {
            return Some("Tailscale");
        }
        if name_low.starts_with("wg") || name_low.contains("wireguard") || name_low.contains("nordlynx") || name_low.contains("mullvad") {
            return Some("WireGuard");
        }
        if name_low.contains("proton") {
            return Some("Proton VPN");
        }
        if name_low.contains("warp") {
            return Some("Cloudflare WARP");
        }
        if name_low.starts_with("ipsec") {
            // Ignore RFC 7335 192.0.0.x Wi-Fi Calling / ePDG tunnels (Apple CommCenter)
            if ipv4.map(|v| v.starts_with("192.0.0.")).unwrap_or(true) {
                return None;
            }
            return Some("IPsec / IKEv2");
        }
        if name_low.starts_with("ppp") {
            return Some("PPP / L2TP VPN");
        }
        if name_low.starts_with("cscotun") || name_low.contains("anyconnect") {
            return Some("Cisco AnyConnect");
        }
        if name_low.starts_with("gpd") || name_low.contains("globalprotect") {
            return Some("GlobalProtect");
        }
        if name_low.starts_with("zt") || name_low.contains("zerotier") {
            return Some("ZeroTier");
        }
        if name_low.starts_with("utun") || name_low.starts_with("tun") || name_low.starts_with("tap")
            || name_low.contains("openvpn") || name_low.contains("wintun") || name_low.contains("vpn")
        {
            if let Some(v4) = ipv4 {
                if v4.starts_with("100.") {
                    if let Some(oct2) = v4.split('.').nth(1).and_then(|s| s.parse::<u8>().ok()) {
                        if (64..=127).contains(&oct2) {
                            return Some("Tailscale / CGNAT VPN");
                        }
                    }
                }
            }
            return Some("VPN Tunnel");
        }
        None
    }

    // Prefer interfaces with a real routable IPv4 tunnel address
    let mut best: Option<(u8, VpnInfo)> = None;
    for iface in interfaces {
        if !iface.is_up {
            continue;
        }
        let low = iface.name.to_ascii_lowercase();
        let has_v4 = iface.ipv4.as_deref().map(is_routable_vpn_v4).unwrap_or(false);
        let has_v6 = iface.ipv6.as_deref().map(is_non_link_local_v6).unwrap_or(false);
        let Some(proto) = classify_vpn(&low, iface.ipv4.as_deref()) else {
            continue;
        };
        // Guard against Apple's internal utun0..N (link-local or IPv6-only Continuity/iCloud tunnels):
        // require a real routable IPv4 for generic utun*, and at least v4 or v6 for explicit VPN names.
        if low.starts_with("utun") {
            if !has_v4 {
                continue;
            }
        } else if !has_v4 && !has_v6 {
            continue;
        }
        let score: u8 = if has_v4 { 4 } else { 2 }
            + if proto != "VPN Tunnel" { 2 } else { 0 }
            + if iface.total_rx_bytes + iface.total_tx_bytes > 0 { 1 } else { 0 };
        if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
            best = Some((
                score,
                VpnInfo {
                    active: true,
                    interface: Some(iface.name.clone()),
                    protocol: Some(proto.to_string()),
                    ipv4: if has_v4 { iface.ipv4.clone() } else { None },
                    ipv6: if has_v6 { iface.ipv6.clone() } else { None },
                },
            ));
        }
    }
    best.map(|(_, v)| v).unwrap_or_default()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetworkStats {
    pub primary_interface: Option<String>,
    pub public_ip: Option<String>,
    pub ping: PingStats,
    pub wifi: WifiStats,
    pub top_processes: Vec<NetworkProcessEntry>,
    pub total_rx_bytes_per_sec: f64,
    pub total_tx_bytes_per_sec: f64,
    pub interfaces: Vec<NetworkInterface>,
    #[serde(default)]
    pub sockets: SocketStats,
    #[serde(default)]
    pub vpn: VpnInfo,
}

#[cfg(any(target_os = "linux", target_os = "android"))]
pub use crate::linux::NetworkCollector;
#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos", target_os = "watchos"))]
pub use crate::apple_mobile::NetworkCollector;
#[cfg(target_os = "windows")]
pub use crate::windows::NetworkCollector;

#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Default)]
struct RawIfCounters {
    rx_bytes: u64,
    tx_bytes: u64,
}

#[cfg(target_os = "macos")]
struct BgNetAuxState {
    host: String,
    latency_ms: Option<f64>,
    reachable: bool,
    history: VecDeque<f64>,
    last_ping: Option<Instant>,
    ping_in_flight: bool,

    wifi: WifiStats,
    last_wifi: Option<Instant>,
    wifi_in_flight: bool,

    prev_nettop: HashMap<String, (u64, u64)>,
    prev_nettop_time: Option<Instant>,
    top_processes: Vec<NetworkProcessEntry>,
    last_nettop: Option<Instant>,
    nettop_in_flight: bool,

    sockets: SocketStats,
    last_sockets: Option<Instant>,
    sockets_in_flight: bool,
}

#[cfg(target_os = "macos")]
pub struct NetworkCollector {
    prev: HashMap<String, RawIfCounters>,
    aux: Arc<Mutex<BgNetAuxState>>,
}

#[cfg(target_os = "macos")]
impl NetworkCollector {
    pub fn new() -> Self {
        let mut c = Self {
            prev: HashMap::new(),
            aux: Arc::new(Mutex::new(BgNetAuxState {
                host: "1.1.1.1".to_string(),
                latency_ms: None,
                reachable: false,
                history: VecDeque::with_capacity(40),
                last_ping: None,
                ping_in_flight: false,
                wifi: WifiStats::default(),
                last_wifi: None,
                wifi_in_flight: false,
                prev_nettop: HashMap::new(),
                prev_nettop_time: None,
                top_processes: Vec::new(),
                last_nettop: None,
                nettop_in_flight: false,
                sockets: SocketStats::default(),
                last_sockets: None,
                sockets_in_flight: false,
            })),
        };
        let (_, counters) = Self::read_ifaddrs();
        c.prev = counters;
        c
    }

    pub fn set_ping_host(&self, host: String) {
        if let Ok(mut g) = self.aux.lock() {
            if g.host != host {
                g.host = host;
                g.history.clear();
                g.last_ping = None;
            }
        }
    }

    fn poll_background(&self) -> (PingStats, WifiStats, Vec<NetworkProcessEntry>, SocketStats) {
        let (spawn_ping, spawn_wifi, spawn_nettop, spawn_sockets) = {
            let Ok(mut g) = self.aux.lock() else {
                return (
                    PingStats::default(),
                    WifiStats::default(),
                    Vec::new(),
                    SocketStats::default(),
                );
            };
            let ping_host = if !g.ping_in_flight
                && g.last_ping
                    .map(|t| t.elapsed() >= Duration::from_secs(6))
                    .unwrap_or(true)
            {
                g.ping_in_flight = true;
                Some(g.host.clone())
            } else {
                None
            };
            let wifi = if !g.wifi_in_flight
                && g.last_wifi
                    .map(|t| t.elapsed() >= Duration::from_secs(15))
                    .unwrap_or(true)
            {
                g.wifi_in_flight = true;
                true
            } else {
                false
            };
            let nettop = if !g.nettop_in_flight
                && g.last_nettop
                    .map(|t| t.elapsed() >= Duration::from_secs(4))
                    .unwrap_or(true)
            {
                g.nettop_in_flight = true;
                true
            } else {
                false
            };
            let sockets = if !g.sockets_in_flight
                && g.last_sockets
                    .map(|t| t.elapsed() >= Duration::from_secs(6))
                    .unwrap_or(true)
            {
                g.sockets_in_flight = true;
                true
            } else {
                false
            };
            (ping_host, wifi, nettop, sockets)
        };

        if let Some(host) = spawn_ping {
            let st = Arc::clone(&self.aux);
            std::thread::spawn(move || {
                let measured = run_single_ping(&host);
                if let Ok(mut g) = st.lock() {
                    g.latency_ms = measured;
                    g.reachable = measured.is_some();
                    if let Some(ms) = measured {
                        if g.history.len() >= 40 {
                            g.history.pop_front();
                        }
                        g.history.push_back(ms);
                    }
                    g.last_ping = Some(Instant::now());
                    g.ping_in_flight = false;
                }
            });
        }

        if spawn_wifi {
            let st = Arc::clone(&self.aux);
            std::thread::spawn(move || {
                let wf = sample_wifi_stats();
                if let Ok(mut g) = st.lock() {
                    g.wifi = wf;
                    g.last_wifi = Some(Instant::now());
                    g.wifi_in_flight = false;
                }
            });
        }

        if spawn_nettop {
            let st = Arc::clone(&self.aux);
            std::thread::spawn(move || {
                let raw = sample_nettop_totals();
                let now = Instant::now();
                if let Ok(mut g) = st.lock() {
                    if let Some(prev_t) = g.prev_nettop_time {
                        let dt = now.duration_since(prev_t).as_secs_f64();
                        if dt > 0.2 {
                            let mut list = Vec::new();
                            for (name, &(rx, tx)) in &raw {
                                if let Some(&(prx, ptx)) = g.prev_nettop.get(name) {
                                    let drx = rx.saturating_sub(prx) as f64 / dt;
                                    let dtx = tx.saturating_sub(ptx) as f64 / dt;
                                    if drx + dtx > 64.0 {
                                        list.push(NetworkProcessEntry {
                                            name: name.clone(),
                                            rx_bytes_per_sec: drx,
                                            tx_bytes_per_sec: dtx,
                                        });
                                    }
                                }
                            }
                            list.sort_by(|a, b| {
                                (b.rx_bytes_per_sec + b.tx_bytes_per_sec)
                                    .total_cmp(&(a.rx_bytes_per_sec + a.tx_bytes_per_sec))
                            });
                            list.truncate(5);
                            if !list.is_empty() || !g.prev_nettop.is_empty() {
                                g.top_processes = list;
                            }
                        }
                    }
                    g.prev_nettop = raw;
                    g.prev_nettop_time = Some(now);
                    g.last_nettop = Some(now);
                    g.nettop_in_flight = false;
                }
            });
        }

        if spawn_sockets {
            let st = Arc::clone(&self.aux);
            std::thread::spawn(move || {
                let s = sample_macos_sockets();
                if let Ok(mut g) = st.lock() {
                    g.sockets = s;
                    g.last_sockets = Some(Instant::now());
                    g.sockets_in_flight = false;
                }
            });
        }

        if let Ok(g) = self.aux.lock() {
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
                g.top_processes.clone(),
                g.sockets.clone(),
            )
        } else {
            (
                PingStats::default(),
                WifiStats::default(),
                Vec::new(),
                SocketStats::default(),
            )
        }
    }

    fn primary_interface_name() -> Option<String> {
        unsafe {
            let name = cf_string("ostatmenus")?;
            let store_raw =
                SCDynamicStoreCreate(kCFAllocatorDefault, name.as_ptr(), ptr::null(), ptr::null());
            let store = CfRef::from_owned(store_raw)?;
            let key = cf_string("State:/Network/Global/IPv4")?;
            let val_raw = SCDynamicStoreCopyValue(store.as_ptr(), key.as_ptr());
            let val = CfRef::from_owned(val_raw)?;
            cf_dict_get_string(val.as_ptr(), "PrimaryInterface")
        }
    }

    fn read_ifaddrs() -> (HashMap<String, NetworkInterface>, HashMap<String, RawIfCounters>) {
        let mut ifaces: HashMap<String, NetworkInterface> = HashMap::new();
        let mut counters: HashMap<String, RawIfCounters> = HashMap::new();

        let mut addrs: *mut libc::ifaddrs = ptr::null_mut();
        if unsafe { libc::getifaddrs(&mut addrs) } != 0 || addrs.is_null() {
            return (ifaces, counters);
        }

        let mut cur = addrs;
        while !cur.is_null() {
            unsafe {
                let ifa = &*cur;
                cur = ifa.ifa_next;
                if ifa.ifa_name.is_null() {
                    continue;
                }
                let name = CStr::from_ptr(ifa.ifa_name).to_string_lossy().into_owned();
                let flags = ifa.ifa_flags as i32;
                let is_loopback = (flags & libc::IFF_LOOPBACK) != 0;
                let is_up = (flags & libc::IFF_UP) != 0 && (flags & libc::IFF_RUNNING) != 0;

                if is_loopback
                    || name.starts_with("awdl")
                    || name.starts_with("llw")
                    || name.starts_with("anpi")
                    || name.starts_with("ap")
                    || name.starts_with("gif")
                    || name.starts_with("stf")
                {
                    continue;
                }

                let entry = ifaces.entry(name.clone()).or_insert_with(|| NetworkInterface {
                    name: name.clone(),
                    is_up,
                    ..Default::default()
                });
                entry.is_up = entry.is_up || is_up;

                if !ifa.ifa_addr.is_null() {
                    let family = (*ifa.ifa_addr).sa_family as i32;
                    if family == libc::AF_LINK && !ifa.ifa_data.is_null() {
                        let data = &*(ifa.ifa_data as *const libc::if_data);
                        let rx = data.ifi_ibytes as u64;
                        let tx = data.ifi_obytes as u64;
                        entry.total_rx_bytes = rx;
                        entry.total_tx_bytes = tx;
                        counters.insert(name, RawIfCounters { rx_bytes: rx, tx_bytes: tx });
                    } else if family == libc::AF_INET {
                        let sin = &*(ifa.ifa_addr as *const libc::sockaddr_in);
                        let ip = Ipv4Addr::from(u32::from_be(sin.sin_addr.s_addr));
                        if entry.ipv4.is_none() {
                            entry.ipv4 = Some(ip.to_string());
                        }
                    } else if family == libc::AF_INET6 {
                        let sin6 = &*(ifa.ifa_addr as *const libc::sockaddr_in6);
                        let ip = Ipv6Addr::from(sin6.sin6_addr.s6_addr);
                        if !ip.is_unicast_link_local() || entry.ipv6.is_none() {
                            entry.ipv6 = Some(ip.to_string());
                        }
                    }
                }
            }
        }

        unsafe { libc::freeifaddrs(addrs) };
        (ifaces, counters)
    }

    pub fn sample(&mut self, dt_secs: f64, public_ip: Option<String>) -> NetworkStats {
        let primary = Self::primary_interface_name();
        let (mut ifaces, counters) = Self::read_ifaddrs();

        let mut total_rx_rate = 0.0;
        let mut total_tx_rate = 0.0;

        for (name, iface) in ifaces.iter_mut() {
            iface.is_primary = primary.as_deref() == Some(name.as_str());
            if let (Some(curr), Some(prev)) = (counters.get(name), self.prev.get(name)) {
                if dt_secs > 0.05 {
                    let drx = curr.rx_bytes.saturating_sub(prev.rx_bytes) as f64 / dt_secs;
                    let dtx = curr.tx_bytes.saturating_sub(prev.tx_bytes) as f64 / dt_secs;
                    iface.rx_bytes_per_sec = drx;
                    iface.tx_bytes_per_sec = dtx;
                    if name.starts_with("en") || name.starts_with("utun") {
                        total_rx_rate += drx;
                        total_tx_rate += dtx;
                    }
                }
            }
        }
        self.prev = counters;

        let mut list: Vec<NetworkInterface> = ifaces
            .into_values()
            .filter(|i| {
                i.is_primary || i.ipv4.is_some() || i.total_rx_bytes > 0 || i.total_tx_bytes > 0
            })
            .collect();

        list.sort_by(|a, b| {
            b.is_primary
                .cmp(&a.is_primary)
                .then_with(|| b.is_up.cmp(&a.is_up))
                .then_with(|| a.name.cmp(&b.name))
        });

        let (ping, wifi, top_processes, sockets) = self.poll_background();
        let vpn = detect_vpn_from_interfaces(&list);

        NetworkStats {
            primary_interface: primary,
            public_ip,
            ping,
            wifi,
            top_processes,
            total_rx_bytes_per_sec: total_rx_rate,
            total_tx_bytes_per_sec: total_tx_rate,
            interfaces: list,
            sockets,
            vpn,
        }
    }
}

#[cfg(target_os = "macos")]
fn sample_macos_sockets() -> SocketStats {
    let mut s = SocketStats::default();
    if let Ok(out) = Command::new("/usr/sbin/netstat").args(["-an", "-p", "tcp"]).output() {
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines() {
            if line.contains("ESTABLISHED") {
                s.tcp_established += 1;
            } else if line.contains("LISTEN") {
                s.tcp_listen += 1;
            } else if line.contains("TIME_WAIT") {
                s.tcp_time_wait += 1;
            }
        }
    }
    if let Ok(out) = Command::new("/usr/sbin/netstat").args(["-an", "-p", "udp"]).output() {
        let text = String::from_utf8_lossy(&out.stdout);
        s.udp_sockets = text.lines().filter(|l| l.starts_with("udp")).count();
    }
    s
}

#[cfg(target_os = "macos")]
fn run_single_ping(host: &str) -> Option<f64> {
    let out = Command::new("/sbin/ping")
        .args(["-c", "1", "-t", "2", host])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        if let Some(idx) = line.find("time=") {
            let rest = &line[idx + 5..];
            let num_str: String = rest
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            if let Ok(ms) = num_str.parse::<f64>() {
                return Some(ms);
            }
        }
    }
    None
}

#[cfg(target_os = "macos")]
fn sample_nettop_totals() -> HashMap<String, (u64, u64)> {
    let mut totals: HashMap<String, (u64, u64)> = HashMap::new();
    let Ok(out) = Command::new("/usr/bin/nettop")
        .args(["-P", "-L", "1", "-x", "-J", "bytes_in,bytes_out"])
        .output()
    else {
        return totals;
    };
    if !out.status.success() {
        return totals;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines().skip(1) {
        // CSV line: "process.pid,bytes_in,bytes_out,"
        let parts: Vec<&str> = line.split(',').collect();
        if parts.len() < 3 {
            continue;
        }
        let raw_name = parts[0].trim();
        let name = raw_name
            .rsplit_once('.')
            .map(|(n, _)| n)
            .unwrap_or(raw_name)
            .to_string();
        if name.is_empty() {
            continue;
        }
        let rx = parts[1].trim().parse::<u64>().unwrap_or(0);
        let tx = parts[2].trim().parse::<u64>().unwrap_or(0);
        if rx > 0 || tx > 0 {
            let e = totals.entry(name).or_insert((0, 0));
            e.0 = e.0.saturating_add(rx);
            e.1 = e.1.saturating_add(tx);
        }
    }
    totals
}

#[cfg(target_os = "macos")]
fn sample_wifi_stats() -> WifiStats {
    let Ok(out) = Command::new("/usr/sbin/system_profiler")
        .args(["SPAirPortDataType", "-detailLevel", "basic"])
        .output()
    else {
        return WifiStats::default();
    };
    if !out.status.success() {
        return WifiStats::default();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut stats = WifiStats::default();
    let mut in_current_net = false;
    let mut current_iface = String::new();

    for line in text.lines() {
        let tr = line.trim();
        if tr.ends_with(':') && tr.starts_with("en") && tr.len() <= 6 {
            current_iface = tr.trim_end_matches(':').to_string();
            in_current_net = false;
            continue;
        }
        if tr == "Current Network Information:" {
            in_current_net = true;
            stats.connected = true;
            stats.interface = current_iface.clone();
            continue;
        }
        if tr == "Other Local Wi-Fi Networks:" {
            in_current_net = false;
            continue;
        }
        if !in_current_net {
            continue;
        }
        if stats.ssid.is_none() && tr.ends_with(':') && !tr.contains("Status") {
            let s = tr.trim_end_matches(':');
            if !s.is_empty() && s != "<redacted>" {
                stats.ssid = Some(s.to_string());
            } else {
                stats.ssid = Some("Wi-Fi Connected".to_string());
            }
        } else if let Some(val) = tr.strip_prefix("Signal / Noise:") {
            // e.g., "-54 dBm / -92 dBm"
            let nums: Vec<i32> = val
                .split('/')
                .filter_map(|p| {
                    p.split_whitespace()
                        .next()
                        .and_then(|n| n.parse::<i32>().ok())
                })
                .collect();
            if let Some(&r) = nums.first() {
                stats.rssi_dbm = Some(r);
            }
            if let Some(&n) = nums.get(1) {
                stats.noise_dbm = Some(n);
            }
        } else if let Some(val) = tr.strip_prefix("Transmit Rate:") {
            if let Ok(r) = val.trim().parse::<f64>() {
                stats.tx_rate_mbps = Some(r);
            }
        } else if let Some(val) = tr.strip_prefix("Channel:") {
            stats.channel = Some(val.trim().to_string());
        }
    }
    stats
}

#[cfg(test)]
mod vpn_tests {
    use super::*;

    #[test]
    fn vpn_detection_avoids_apple_utun_false_positives_and_detects_real_tunnels() {
        // Idle Apple internal utun0..2 (link-local fe80 only) MUST NOT trigger VPN
        let idle = vec![
            NetworkInterface {
                name: "en0".into(),
                is_primary: true,
                is_up: true,
                ipv4: Some("198.51.100.20".into()),
                ..Default::default()
            },
            NetworkInterface {
                name: "utun0".into(),
                is_up: true,
                ipv4: None,
                ipv6: Some("fe80::1234".into()),
                ..Default::default()
            },
            // Carrier Wi-Fi Calling (ePDG) ipsec0 on RFC 7335 192.0.0.6 MUST NOT trigger VPN
            NetworkInterface {
                name: "ipsec0".into(),
                is_up: true,
                ipv4: Some("192.0.0.6".into()),
                ..Default::default()
            },
        ];
        assert!(!detect_vpn_from_interfaces(&idle).active);

        // Tailscale / CGNAT utun4 with 100.x IPv4 MUST trigger VPN
        let mut ts = idle.clone();
        ts.push(NetworkInterface {
            name: "utun4".into(),
            is_up: true,
            ipv4: Some("100.88.12.5".into()),
            ..Default::default()
        });
        let v = detect_vpn_from_interfaces(&ts);
        assert!(v.active);
        assert_eq!(v.interface.as_deref(), Some("utun4"));
        assert_eq!(v.protocol.as_deref(), Some("Tailscale / CGNAT VPN"));
        assert_eq!(v.ipv4.as_deref(), Some("100.88.12.5"));

        // WireGuard / NordLynx utun4 with 10.5.0.2 IPv4 MUST trigger VPN (even alongside idle utun0 + Wi-Fi Calling ipsec0)
        let mut nord = idle.clone();
        nord.push(NetworkInterface {
            name: "utun4".into(),
            is_up: true,
            ipv4: Some("10.5.0.2".into()),
            ..Default::default()
        });
        let vn = detect_vpn_from_interfaces(&nord);
        assert!(vn.active);
        assert_eq!(vn.interface.as_deref(), Some("utun4"));
        assert_eq!(vn.ipv4.as_deref(), Some("10.5.0.2"));

        // WireGuard wg0 MUST trigger WireGuard
        let wg = vec![NetworkInterface {
            name: "wg0".into(),
            is_up: true,
            ipv4: Some("10.66.0.2".into()),
            ..Default::default()
        }];
        let vw = detect_vpn_from_interfaces(&wg);
        assert!(vw.active);
        assert_eq!(vw.protocol.as_deref(), Some("WireGuard"));
    }
}
