//! Pure-Rust, zero-crate Network Analyzer engine for OpenStatMenus.
//!
//! Provides cross-platform, strictly on-demand networking utilities:
//! - Deep Connection, Wi-Fi, Cellular/SIM & Interface Information (Gateway, DNS, Proxy, External IP, Boot Counters)
//! - IEEE MAC / OUI Vendor Browser with SLAP Quadrant, Unicast/Multicast, UAA/LAA, and EUI-64 IPv6 Link-Local
//! - Full IPv4 & IPv6 Subnet Calculator (Binary/Hex/Dec/rDNS, IPv4-Mapped/6to4/NAT64, Subnets, Supernet, Membership)
//! - LAN Host Scanner, Bonjour / mDNS Service Discovery, and UPnP / SSDP XML Device Discovery
//! - Diagnostic Tools: Ping, Pure-Rust Wire-Protocol DNS Lookup, Concurrent Port Scanner, WHOIS, Traceroute, Speed Test

use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LanScanProgress {
    pub running: bool,
    pub done: u32,
    pub total: u32,
    pub found: u32,
    pub current_ip: String,
    pub stage: String,
    pub cancelled: bool,
}

static LAN_SCAN_RUNNING: AtomicBool = AtomicBool::new(false);
static LAN_SCAN_CANCEL: AtomicBool = AtomicBool::new(false);
static LAN_SCAN_DONE: AtomicU32 = AtomicU32::new(0);
static LAN_SCAN_TOTAL: AtomicU32 = AtomicU32::new(0);
static LAN_SCAN_FOUND: AtomicU32 = AtomicU32::new(0);
static LAN_SCAN_CURRENT_IP: OnceLock<Mutex<String>> = OnceLock::new();
static LAN_SCAN_STAGE: OnceLock<Mutex<String>> = OnceLock::new();

fn set_lan_progress_text(stage: Option<&str>, ip: Option<&str>) {
    if let Some(s) = stage {
        if let Ok(mut g) = LAN_SCAN_STAGE.get_or_init(|| Mutex::new(String::new())).lock() {
            g.clear();
            g.push_str(s);
        }
    }
    if let Some(ip_s) = ip {
        if let Ok(mut g) = LAN_SCAN_CURRENT_IP.get_or_init(|| Mutex::new(String::new())).lock() {
            g.clear();
            g.push_str(ip_s);
        }
    }
}

pub fn get_lan_scan_progress() -> LanScanProgress {
    let current_ip = LAN_SCAN_CURRENT_IP
        .get_or_init(|| Mutex::new(String::new()))
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();
    let stage = LAN_SCAN_STAGE
        .get_or_init(|| Mutex::new(String::new()))
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();
    LanScanProgress {
        running: LAN_SCAN_RUNNING.load(Ordering::Relaxed),
        done: LAN_SCAN_DONE.load(Ordering::Relaxed),
        total: LAN_SCAN_TOTAL.load(Ordering::Relaxed),
        found: LAN_SCAN_FOUND.load(Ordering::Relaxed),
        current_ip,
        stage,
        cancelled: LAN_SCAN_CANCEL.load(Ordering::Relaxed),
    }
}

pub fn cancel_lan_scan() {
    LAN_SCAN_CANCEL.store(true, Ordering::Relaxed);
}

// ============================================================================
// 1. Deep Network & Interface Information
// ============================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConnectionInfo {
    pub default_gateway_v4: Option<String>,
    pub dns_servers_v4: Vec<String>,
    pub external_ipv4: Option<String>,
    pub default_gateway_v6: Option<String>,
    pub dns_servers_v6: Vec<String>,
    pub external_ipv6: Option<String>,
    pub http_proxy: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WifiAnalyzerInfo {
    pub connected: bool,
    pub interface: String,
    pub ssid: Option<String>,
    pub bssid: Option<String>,
    pub vendor: Option<String>,
    pub security_type: Option<String>,
    pub ipv4: Option<String>,
    pub subnet_mask: Option<String>,
    pub ipv6_addresses: Vec<String>,
    pub rx_since_boot_bytes: u64,
    pub tx_since_boot_bytes: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CellularAnalyzerInfo {
    pub connected: bool,
    pub interface: String,
    pub network_type: Option<String>,
    pub ipv4: Option<String>,
    pub subnet_mask: Option<String>,
    pub ipv6_addresses: Vec<String>,
    pub rx_since_boot_bytes: u64,
    pub tx_since_boot_bytes: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DetailedInterfaceInfo {
    pub name: String,
    pub kind: String,
    pub is_up: bool,
    pub mac: Option<String>,
    pub vendor: Option<String>,
    pub ipv4: Option<String>,
    pub subnet_mask: Option<String>,
    pub ipv6_addresses: Vec<String>,
    pub rx_since_boot_bytes: u64,
    pub tx_since_boot_bytes: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetworkAnalyzerInfo {
    pub timestamp: String,
    pub connection: ConnectionInfo,
    pub wifi: WifiAnalyzerInfo,
    pub data_sim: Option<CellularAnalyzerInfo>,
    pub non_data_sim_type: Option<String>,
    pub interfaces: Vec<DetailedInterfaceInfo>,
    #[serde(default)]
    pub vpn: crate::network::VpnInfo,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExternalIpResult {
    pub ipv4: Option<String>,
    pub ipv6: Option<String>,
    pub elapsed_ms: u64,
}

/// Collects deep local network configuration (gateways, DNS, proxy, Wi-Fi, Cellular, interfaces)
/// without making any external network calls (fast & local-only).
pub fn collect_network_info() -> NetworkAnalyzerInfo {
    let timestamp = Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    let interfaces = enumerate_detailed_interfaces();
    let (gw4, gw6) = discover_default_gateways();
    let (dns4, dns6) = discover_dns_servers();
    let http_proxy = discover_http_proxy();

    let wifi_meta = discover_wifi_metadata();
    let wifi_iface = interfaces
        .iter()
        .find(|i| i.kind == "Wi-Fi" && i.ipv4.is_some())
        .or_else(|| interfaces.iter().find(|i| i.kind == "Wi-Fi"))
        .or_else(|| {
            interfaces
                .iter()
                .find(|i| i.is_up && i.ipv4.is_some() && i.kind != "Loopback" && i.kind != "Cellular" && i.kind != "VPN")
        });

    let mut wifi = WifiAnalyzerInfo::default();
    if let Some(w) = wifi_iface {
        wifi.connected = w.is_up && (w.ipv4.is_some() || !w.ipv6_addresses.is_empty());
        wifi.interface = w.name.clone();
        wifi.ipv4 = w.ipv4.clone();
        wifi.subnet_mask = w.subnet_mask.clone();
        wifi.ipv6_addresses = w.ipv6_addresses.clone();
        wifi.rx_since_boot_bytes = w.rx_since_boot_bytes;
        wifi.tx_since_boot_bytes = w.tx_since_boot_bytes;
        wifi.ssid = wifi_meta.ssid;
        wifi.bssid = wifi_meta.bssid.clone();
        wifi.security_type = wifi_meta.security_type;
        if let Some(ref bssid) = wifi.bssid {
            let lk = lookup_mac(bssid);
            if lk.vendor != "Unknown Vendor" {
                wifi.vendor = Some(lk.vendor);
            }
        }
    }

    let cell_iface = interfaces
        .iter()
        .find(|i| i.kind == "Cellular" && (i.ipv4.is_some() || !i.ipv6_addresses.is_empty()));
    let data_sim = cell_iface.map(|c| CellularAnalyzerInfo {
        connected: c.is_up && (c.ipv4.is_some() || !c.ipv6_addresses.is_empty()),
        interface: c.name.clone(),
        network_type: None,
        ipv4: c.ipv4.clone(),
        subnet_mask: c.subnet_mask.clone(),
        ipv6_addresses: c.ipv6_addresses.clone(),
        rx_since_boot_bytes: c.rx_since_boot_bytes,
        tx_since_boot_bytes: c.tx_since_boot_bytes,
    });

    let net_ifaces_for_vpn: Vec<crate::network::NetworkInterface> = interfaces
        .iter()
        .map(|i| crate::network::NetworkInterface {
            name: i.name.clone(),
            is_primary: false,
            is_up: i.is_up,
            ipv4: i.ipv4.clone(),
            ipv6: i.ipv6_addresses.iter().find(|v| !v.to_ascii_lowercase().starts_with("fe80:")).cloned(),
            rx_bytes_per_sec: 0.0,
            tx_bytes_per_sec: 0.0,
            total_rx_bytes: i.rx_since_boot_bytes,
            total_tx_bytes: i.tx_since_boot_bytes,
        })
        .collect();
    let vpn = crate::network::detect_vpn_from_interfaces(&net_ifaces_for_vpn);

    NetworkAnalyzerInfo {
        timestamp,
        connection: ConnectionInfo {
            default_gateway_v4: gw4,
            dns_servers_v4: dns4,
            external_ipv4: None,
            default_gateway_v6: gw6,
            dns_servers_v6: dns6,
            external_ipv6: None,
            http_proxy,
        },
        wifi,
        data_sim,
        non_data_sim_type: None,
        interfaces,
        vpn,
    }
}

/// On-demand external IPv4 & IPv6 lookup (zero external traffic unless requested).
pub fn fetch_external_ips() -> ExternalIpResult {
    let t0 = Instant::now();
    let h4 = thread::spawn(|| http_get_plain_body("api4.ipify.org", 80, "/", false));
    let h6 = thread::spawn(|| http_get_plain_body("api6.ipify.org", 80, "/", true));
    let ipv4 = h4
        .join()
        .ok()
        .flatten()
        .and_then(|s| s.trim().parse::<Ipv4Addr>().ok().map(|ip| ip.to_string()));
    let ipv6 = h6
        .join()
        .ok()
        .flatten()
        .and_then(|s| s.trim().parse::<Ipv6Addr>().ok().map(|ip| ip.to_string()));
    ExternalIpResult {
        ipv4,
        ipv6,
        elapsed_ms: t0.elapsed().as_millis() as u64,
    }
}

fn http_get_plain_body(host: &str, port: u16, path: &str, want_v6: bool) -> Option<String> {
    let addrs: Vec<SocketAddr> = (host, port).to_socket_addrs().ok()?.collect();
    let addr = addrs.into_iter().find(|a| a.is_ipv6() == want_v6)?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(2200)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(2200)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1500)));
    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: OpenStatMenus/0.2\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(req.as_bytes()).ok()?;
    let mut buf = Vec::with_capacity(4096);
    let _ = stream.take(65536).read_to_end(&mut buf);
    let text = String::from_utf8_lossy(&buf);
    let idx = text.find("\r\n\r\n")?;
    Some(text[idx + 4..].trim().to_string())
}

/// Formats a clean plain-text Network Analyzer report for Copy / Share.
pub fn format_network_info_report(info: &NetworkAnalyzerInfo) -> String {
    let mut out = String::new();
    out.push_str(&format!("OpenStatMenus Network Analyzer ({})\n\n", info.timestamp));
    if info.vpn.active {
        out.push_str("VPN Tunnel (ACTIVE)\n");
        out.push_str(&format!(
            "- Protocol / Interface: {} ({})\n",
            info.vpn.protocol.as_deref().unwrap_or("VPN"),
            info.vpn.interface.as_deref().unwrap_or("tunnel")
        ));
        if let Some(ref v4) = info.vpn.ipv4 {
            out.push_str(&format!("- Tunnel IPv4: {v4}\n"));
        }
        if let Some(ref v6) = info.vpn.ipv6 {
            out.push_str(&format!("- Tunnel IPv6: {v6}\n"));
        }
        out.push('\n');
    }
    out.push_str("Connection\n");
    out.push_str(&format!(
        "- Default Gateway IP: {}\n",
        info.connection.default_gateway_v4.as_deref().unwrap_or("N/A")
    ));
    let dns4 = if info.connection.dns_servers_v4.is_empty() {
        "N/A".to_string()
    } else {
        info.connection.dns_servers_v4.join(", ")
    };
    out.push_str(&format!("- DNS Server IP: {dns4}\n"));
    if let Some(ref ext4) = info.connection.external_ipv4 {
        out.push_str(&format!("- External IP: {ext4}\n"));
    }
    out.push_str(&format!(
        "- Default Gateway IPv6: {}\n",
        info.connection.default_gateway_v6.as_deref().unwrap_or("N/A")
    ));
    let dns6 = if info.connection.dns_servers_v6.is_empty() {
        "N/A".to_string()
    } else {
        info.connection.dns_servers_v6.join(", ")
    };
    out.push_str(&format!("- DNS Server IPv6: {dns6}\n"));
    if let Some(ref ext6) = info.connection.external_ipv6 {
        out.push_str(&format!("- External IPv6: {ext6}\n"));
    }
    out.push_str(&format!(
        "- HTTP Proxy: {}\n\n",
        info.connection.http_proxy.as_deref().unwrap_or("N/A")
    ));

    out.push_str("Wi-Fi Information\n");
    out.push_str(&format!(
        "- Network Connected: {}\n",
        if info.wifi.connected { "Yes" } else { "No" }
    ));
    if let Some(ref s) = info.wifi.ssid {
        out.push_str(&format!("- SSID: {s}\n"));
    }
    if let Some(ref b) = info.wifi.bssid {
        out.push_str(&format!("- BSSID: {b}\n"));
    }
    if let Some(ref v) = info.wifi.vendor {
        out.push_str(&format!("- Vendor: {v}\n"));
    }
    if let Some(ref sec) = info.wifi.security_type {
        out.push_str(&format!("- Security Type: {sec}\n"));
    }
    out.push_str(&format!(
        "- IP Address: {}\n",
        info.wifi.ipv4.as_deref().unwrap_or("N/A")
    ));
    out.push_str(&format!(
        "- Subnet Mask: {}\n",
        info.wifi.subnet_mask.as_deref().unwrap_or("N/A")
    ));
    let v6s = if info.wifi.ipv6_addresses.is_empty() {
        "N/A".to_string()
    } else {
        info.wifi.ipv6_addresses.join(", ")
    };
    out.push_str(&format!("- IPv6 Addresses: {v6s}\n"));
    out.push_str(&format!(
        "- Received Since Boot: {}\n",
        crate::format::format_bytes(info.wifi.rx_since_boot_bytes)
    ));
    out.push_str(&format!(
        "- Sent Since Boot: {}\n",
        crate::format::format_bytes(info.wifi.tx_since_boot_bytes)
    ));

    if let Some(ref sim) = info.data_sim {
        out.push_str("\nData SIM Information\n");
        out.push_str(&format!(
            "- Network Connected: {}\n",
            if sim.connected { "Yes" } else { "No" }
        ));
        if let Some(ref nt) = sim.network_type {
            out.push_str(&format!("- Network Type: {nt}\n"));
        }
        out.push_str(&format!(
            "- IP Address: {}\n",
            sim.ipv4.as_deref().unwrap_or("N/A")
        ));
        let cv6 = if sim.ipv6_addresses.is_empty() {
            "N/A".to_string()
        } else {
            sim.ipv6_addresses.join(", ")
        };
        out.push_str(&format!("- IPv6 Addresses: {cv6}\n"));
        out.push_str(&format!(
            "- Received Since Boot: {}\n",
            crate::format::format_bytes(sim.rx_since_boot_bytes)
        ));
        out.push_str(&format!(
            "- Sent Since Boot: {}\n",
            crate::format::format_bytes(sim.tx_since_boot_bytes)
        ));
    }
    if let Some(ref nd) = info.non_data_sim_type {
        out.push_str("\nNon-Data SIM Information\n");
        out.push_str(&format!("- Network Type: {nd}\n"));
    }
    out
}

// --- Platform-specific interface, gateway, DNS, proxy, and Wi-Fi discovery ---

#[derive(Default)]
struct WifiMeta {
    ssid: Option<String>,
    bssid: Option<String>,
    security_type: Option<String>,
}

#[allow(dead_code)]
fn classify_interface_kind(name: &str) -> &'static str {
    if name.starts_with("lo") {
        "Loopback"
    } else if name.starts_with("pdp_ip") || name.starts_with("rmnet") || name.starts_with("ccmni") || name.starts_with("wwan") {
        "Cellular"
    } else if name.starts_with("utun") || name.starts_with("tun") || name.starts_with("wg") || name.starts_with("ipsec") || name.starts_with("ppp") {
        "VPN"
    } else if name == "en0" || name.starts_with("wl") || name.starts_with("Wi-Fi") || name.contains("Wireless") {
        "Wi-Fi"
    } else if name.starts_with("awdl") || name.starts_with("llw") || name.starts_with("anpi") {
        "Peer-to-Peer"
    } else if name.starts_with("bridge") || name.starts_with("br") || name.starts_with("docker") || name.starts_with("veth") {
        "Bridge"
    } else {
        "Ethernet"
    }
}

#[cfg(unix)]
fn count_ipv6_prefix(mask: Ipv6Addr) -> u8 {
    let mut bits = 0u8;
    for b in mask.octets() {
        bits += b.count_ones() as u8;
    }
    bits
}

#[cfg(unix)]
fn enumerate_detailed_interfaces() -> Vec<DetailedInterfaceInfo> {
    use std::ffi::CStr;
    let mut map: BTreeMap<String, DetailedInterfaceInfo> = BTreeMap::new();
    unsafe {
        let mut ifap: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut ifap) != 0 || ifap.is_null() {
            return Vec::new();
        }
        let mut cur = ifap;
        while !cur.is_null() {
            let ifa = &*cur;
            if !ifa.ifa_name.is_null() {
                let name = CStr::from_ptr(ifa.ifa_name).to_string_lossy().into_owned();
                let is_up = (ifa.ifa_flags & (libc::IFF_UP as u32)) != 0
                    && (ifa.ifa_flags & (libc::IFF_RUNNING as u32)) != 0;
                let entry = map.entry(name.clone()).or_insert_with(|| DetailedInterfaceInfo {
                    name: name.clone(),
                    kind: classify_interface_kind(&name).to_string(),
                    is_up,
                    ..Default::default()
                });
                entry.is_up = entry.is_up || is_up;

                if !ifa.ifa_addr.is_null() {
                    let family = (*ifa.ifa_addr).sa_family as i32;
                    if family == libc::AF_INET {
                        let sin = &*(ifa.ifa_addr as *const libc::sockaddr_in);
                        let ip = Ipv4Addr::from(u32::from_be(sin.sin_addr.s_addr));
                        if entry.ipv4.is_none() {
                            entry.ipv4 = Some(ip.to_string());
                        }
                        if !ifa.ifa_netmask.is_null() && entry.subnet_mask.is_none() {
                            let nm = &*(ifa.ifa_netmask as *const libc::sockaddr_in);
                            let mask = Ipv4Addr::from(u32::from_be(nm.sin_addr.s_addr));
                            entry.subnet_mask = Some(mask.to_string());
                        }
                    } else if family == libc::AF_INET6 {
                        let sin6 = &*(ifa.ifa_addr as *const libc::sockaddr_in6);
                        let mut octets = sin6.sin6_addr.s6_addr;
                        // Strip embedded KAME scope id in fe80:000x:: on BSD/Darwin
                        if octets[0] == 0xfe && (octets[1] & 0xc0) == 0x80 {
                            octets[2] = 0;
                            octets[3] = 0;
                        }
                        let ip6 = Ipv6Addr::from(octets);
                        let prefix = if !ifa.ifa_netmask.is_null() {
                            let nm6 = &*(ifa.ifa_netmask as *const libc::sockaddr_in6);
                            count_ipv6_prefix(Ipv6Addr::from(nm6.sin6_addr.s6_addr))
                        } else {
                            64
                        };
                        let formatted = format!("{ip6} / {prefix}");
                        if !entry.ipv6_addresses.contains(&formatted) {
                            entry.ipv6_addresses.push(formatted);
                        }
                    } else {
                        #[cfg(any(target_os = "macos", target_os = "ios", target_os = "tvos", target_os = "visionos", target_os = "watchos"))]
                        if family == libc::AF_LINK {
                            let sdl = &*(ifa.ifa_addr as *const libc::sockaddr_dl);
                            if sdl.sdl_alen == 6 {
                                let base = sdl.sdl_data.as_ptr() as *const u8;
                                let nlen = sdl.sdl_nlen as usize;
                                let mut mac_bytes = [0u8; 6];
                                std::ptr::copy_nonoverlapping(base.add(nlen), mac_bytes.as_mut_ptr(), 6);
                                if mac_bytes != [0; 6] {
                                    let mac_s = format!(
                                        "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
                                        mac_bytes[0], mac_bytes[1], mac_bytes[2], mac_bytes[3], mac_bytes[4], mac_bytes[5]
                                    );
                                    let lk = lookup_mac(&mac_s);
                                    entry.mac = Some(mac_s);
                                    if lk.vendor != "Unknown Vendor" {
                                        entry.vendor = Some(lk.vendor);
                                    }
                                }
                            }
                            if !ifa.ifa_data.is_null() {
                                let data = &*(ifa.ifa_data as *const libc::if_data);
                                entry.rx_since_boot_bytes = data.ifi_ibytes as u64;
                                entry.tx_since_boot_bytes = data.ifi_obytes as u64;
                            }
                        }
                        #[cfg(any(target_os = "linux", target_os = "android"))]
                        if family == libc::AF_PACKET {
                            if let Ok(mac_raw) = std::fs::read_to_string(format!("/sys/class/net/{name}/address")) {
                                let m = mac_raw.trim().to_string();
                                if m.len() == 17 && m != "00:00:00:00:00:00" {
                                    let lk = lookup_mac(&m);
                                    entry.mac = Some(m);
                                    if lk.vendor != "Unknown Vendor" {
                                        entry.vendor = Some(lk.vendor);
                                    }
                                }
                            }
                            if let Ok(rx) = std::fs::read_to_string(format!("/sys/class/net/{name}/statistics/rx_bytes")) {
                                entry.rx_since_boot_bytes = rx.trim().parse().unwrap_or(0);
                            }
                            if let Ok(tx) = std::fs::read_to_string(format!("/sys/class/net/{name}/statistics/tx_bytes")) {
                                entry.tx_since_boot_bytes = tx.trim().parse().unwrap_or(0);
                            }
                        }
                    }
                }
            }
            cur = ifa.ifa_next;
        }
        libc::freeifaddrs(ifap);
    }

    // Order active Wi-Fi & Cellular interfaces first, skip inactive clutter without IPs
    let mut out: Vec<DetailedInterfaceInfo> = map
        .into_values()
        .filter(|i| i.ipv4.is_some() || !i.ipv6_addresses.is_empty() || i.rx_since_boot_bytes > 0)
        .collect();
    out.sort_by_key(|i| match i.kind.as_str() {
        "Wi-Fi" => 0,
        "Ethernet" => 1,
        "Cellular" => 2,
        "VPN" => 3,
        "Bridge" => 4,
        "Peer-to-Peer" => 5,
        _ => 6,
    });
    out
}

#[cfg(target_os = "windows")]
fn enumerate_detailed_interfaces() -> Vec<DetailedInterfaceInfo> {
    let mut out = Vec::new();
    let Ok(cmd) = std::process::Command::new("ipconfig").arg("/all").output() else {
        return out;
    };
    let text = String::from_utf8_lossy(&cmd.stdout);
    let mut cur: Option<DetailedInterfaceInfo> = None;
    for raw in text.lines() {
        let line = raw.trim_end();
        if !line.starts_with(' ') && line.ends_with(':') && !line.starts_with("Windows IP") {
            if let Some(prev) = cur.take() {
                if prev.ipv4.is_some() || !prev.ipv6_addresses.is_empty() {
                    out.push(prev);
                }
            }
            let name = line.trim_end_matches(':').to_string();
            let kind = if name.contains("Wi-Fi") || name.contains("Wireless") {
                "Wi-Fi"
            } else if name.contains("Ethernet") {
                "Ethernet"
            } else {
                "Other"
            };
            cur = Some(DetailedInterfaceInfo {
                name,
                kind: kind.to_string(),
                is_up: true,
                ..Default::default()
            });
        } else if let Some(ref mut c) = cur {
            let t = line.trim();
            if let Some(val) = t.split(':').nth(1).map(|s| s.trim().to_string()) {
                if t.starts_with("Physical Address") {
                    let mac = val.replace('-', ":").to_lowercase();
                    let lk = lookup_mac(&mac);
                    c.mac = Some(mac);
                    if lk.vendor != "Unknown Vendor" {
                        c.vendor = Some(lk.vendor);
                    }
                } else if t.starts_with("IPv4 Address") {
                    let ip = val.split('(').next().unwrap_or(&val).trim().to_string();
                    c.ipv4 = Some(ip);
                } else if t.starts_with("Subnet Mask") {
                    c.subnet_mask = Some(val);
                } else if t.starts_with("IPv6 Address") || t.starts_with("Link-local IPv6") {
                    let v6 = t.splitn(2, ':').nth(1).unwrap_or("").trim();
                    let clean = v6.split('(').next().unwrap_or(v6).split('%').next().unwrap_or(v6).trim();
                    if clean.contains(':') {
                        c.ipv6_addresses.push(format!("{clean} / 64"));
                    }
                }
            }
        }
    }
    if let Some(prev) = cur {
        if prev.ipv4.is_some() || !prev.ipv6_addresses.is_empty() {
            out.push(prev);
        }
    }
    // Hydrate Received/Sent Since Boot counters from `netstat -e` on primary Windows interface
    if let Some(primary) = out.first_mut() {
        if let Ok(ns) = std::process::Command::new("netstat").arg("-e").output() {
            for line in String::from_utf8_lossy(&ns.stdout).lines() {
                let cols: Vec<&str> = line.split_whitespace().collect();
                if cols.len() >= 3 && cols[0].eq_ignore_ascii_case("Bytes") {
                    primary.rx_since_boot_bytes = cols[1].parse().unwrap_or(0);
                    primary.tx_since_boot_bytes = cols[2].parse().unwrap_or(0);
                    break;
                }
            }
        }
    }
    out
}

#[cfg(any(target_os = "macos", target_os = "ios", target_os = "tvos", target_os = "visionos", target_os = "watchos"))]
fn discover_default_gateways() -> (Option<String>, Option<String>) {
    // Parse BSD kernel routing table via sysctl(CTL_NET, PF_ROUTE, 0, 0, NET_RT_DUMP, 0)
    // Works natively on BOTH macOS and iOS (inside App Sandbox) with zero subprocesses!
    const NET_RT_DUMP: libc::c_int = 1;
    const RTA_DST: i32 = 0x1;
    const RTA_GATEWAY: i32 = 0x2;
    const RTA_NETMASK: i32 = 0x4;
    const RTF_GATEWAY: i32 = 0x2;
    const RTF_UP: i32 = 0x1;

    #[repr(C)]
    struct RtMsghdr {
        rtm_msglen: u16,
        rtm_version: u8,
        rtm_type: u8,
        rtm_index: u16,
        rtm_flags: i32,
        rtm_addrs: i32,
        rtm_pid: i32,
        rtm_seq: i32,
        rtm_errno: i32,
        rtm_use: i32,
        rtm_inits: u32,
        // rt_metrics follows: 14 x u32 = 56 bytes on Darwin
        _metrics: [u32; 14],
    }

    let mut mib: [libc::c_int; 6] = [libc::CTL_NET, libc::PF_ROUTE, 0, 0, NET_RT_DUMP, 0];
    let mut len: usize = 0;
    let mut gw4: Option<String> = None;
    let mut gw6: Option<String> = None;

    unsafe {
        if libc::sysctl(mib.as_mut_ptr(), 6, std::ptr::null_mut(), &mut len, std::ptr::null_mut(), 0) != 0 || len == 0 {
            return (gw4, gw6);
        }
        let mut buf = vec![0u8; len + 4096];
        len = buf.len();
        if libc::sysctl(mib.as_mut_ptr(), 6, buf.as_mut_ptr() as *mut _, &mut len, std::ptr::null_mut(), 0) != 0 {
            return (gw4, gw6);
        }
        buf.truncate(len);

        let mut offset = 0usize;
        let hdr_sz = std::mem::size_of::<RtMsghdr>();
        while offset + hdr_sz <= buf.len() {
            let rtm = &*(buf.as_ptr().add(offset) as *const RtMsghdr);
            let msg_len = rtm.rtm_msglen as usize;
            if msg_len == 0 || offset + msg_len > buf.len() {
                break;
            }
            if (rtm.rtm_flags & RTF_UP) != 0 && (rtm.rtm_flags & RTF_GATEWAY) != 0 {
                let mut sa_off = offset + hdr_sz;
                let mut dst_is_default_v4 = false;
                let mut dst_is_default_v6 = false;
                let mut cand_gw4: Option<Ipv4Addr> = None;
                let mut cand_gw6: Option<Ipv6Addr> = None;
                let mut mask_is_zero = true;

                for bit in [RTA_DST, RTA_GATEWAY, RTA_NETMASK] {
                    if (rtm.rtm_addrs & bit) == 0 {
                        continue;
                    }
                    if sa_off + 2 > offset + msg_len {
                        break;
                    }
                    let sa_len = buf[sa_off] as usize;
                    let sa_fam = buf[sa_off + 1] as i32;
                    let step = if sa_len == 0 { 4 } else { (sa_len + 3) & !3 };
                    if sa_off + step > offset + msg_len {
                        break;
                    }
                    if bit == RTA_DST {
                        if sa_fam == libc::AF_INET && sa_len >= 8 {
                            let ip = Ipv4Addr::new(buf[sa_off + 4], buf[sa_off + 5], buf[sa_off + 6], buf[sa_off + 7]);
                            if ip.is_unspecified() {
                                dst_is_default_v4 = true;
                            }
                        } else if sa_fam == libc::AF_INET6 && sa_len >= 24 {
                            let mut o = [0u8; 16];
                            o.copy_from_slice(&buf[sa_off + 8..sa_off + 24]);
                            if Ipv6Addr::from(o).is_unspecified() {
                                dst_is_default_v6 = true;
                            }
                        }
                    } else if bit == RTA_GATEWAY {
                        if sa_fam == libc::AF_INET && sa_len >= 8 {
                            let ip = Ipv4Addr::new(buf[sa_off + 4], buf[sa_off + 5], buf[sa_off + 6], buf[sa_off + 7]);
                            if !ip.is_unspecified() {
                                cand_gw4 = Some(ip);
                            }
                        } else if sa_fam == libc::AF_INET6 && sa_len >= 24 {
                            let mut o = [0u8; 16];
                            o.copy_from_slice(&buf[sa_off + 8..sa_off + 24]);
                            if o[0] == 0xfe && (o[1] & 0xc0) == 0x80 {
                                o[2] = 0;
                                o[3] = 0;
                            }
                            let ip6 = Ipv6Addr::from(o);
                            let non_trivial = o[4..].iter().any(|&b| b != 0);
                            if !ip6.is_unspecified() && non_trivial {
                                cand_gw6 = Some(ip6);
                            }
                        }
                    } else if bit == RTA_NETMASK {
                        if sa_len > 0 {
                            let slice = &buf[sa_off + 2..(sa_off + sa_len).min(offset + msg_len)];
                            mask_is_zero = slice.iter().all(|&b| b == 0);
                        }
                    }
                    sa_off += step;
                }

                if dst_is_default_v4 && mask_is_zero && gw4.is_none() {
                    gw4 = cand_gw4.map(|ip| ip.to_string());
                }
                if dst_is_default_v6 && mask_is_zero && gw6.is_none() {
                    gw6 = cand_gw6.map(|ip| ip.to_string());
                }
            }
            offset += msg_len;
        }
    }
    (gw4, gw6)
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn discover_default_gateways() -> (Option<String>, Option<String>) {
    let mut gw4 = None;
    let mut gw6 = None;
    if let Ok(raw) = std::fs::read_to_string("/proc/net/route") {
        for line in raw.lines().skip(1) {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() >= 3 && cols[1] == "00000000" {
                if let Ok(v) = u32::from_str_radix(cols[2], 16) {
                    let bytes = v.to_le_bytes();
                    let ip = Ipv4Addr::new(bytes[0], bytes[1], bytes[2], bytes[3]);
                    if !ip.is_unspecified() {
                        gw4 = Some(ip.to_string());
                        break;
                    }
                }
            }
        }
    }
    if let Ok(raw) = std::fs::read_to_string("/proc/net/ipv6_route") {
        for line in raw.lines() {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() >= 5 && cols[0] == "00000000000000000000000000000000" && cols[1] == "00" {
                let hex = cols[4];
                if hex.len() == 32 && hex != "00000000000000000000000000000000" {
                    let mut oct = [0u8; 16];
                    if (0..16).all(|i| {
                        u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16)
                            .map(|b| oct[i] = b)
                            .is_ok()
                    }) {
                        gw6 = Some(Ipv6Addr::from(oct).to_string());
                        break;
                    }
                }
            }
        }
    }
    (gw4, gw6)
}

#[cfg(target_os = "windows")]
fn discover_default_gateways() -> (Option<String>, Option<String>) {
    let mut gw4 = None;
    let mut gw6 = None;
    if let Ok(out) = std::process::Command::new("ipconfig").output() {
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines() {
            let t = line.trim();
            if t.starts_with("Default Gateway") {
                if let Some(val) = t.splitn(2, ':').nth(1).map(|s| s.trim()) {
                    if let Ok(ip) = val.parse::<Ipv4Addr>() {
                        if gw4.is_none() {
                            gw4 = Some(ip.to_string());
                        }
                    } else if val.contains(':') && gw6.is_none() {
                        gw6 = Some(val.split('%').next().unwrap_or(val).to_string());
                    }
                }
            }
        }
    }
    (gw4, gw6)
}

fn discover_dns_servers() -> (Vec<String>, Vec<String>) {
    let mut v4 = Vec::new();
    let mut v6 = Vec::new();

    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = std::process::Command::new("scutil").arg("--dns").output() {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                let t = line.trim();
                if let Some(rest) = t.strip_prefix("nameserver[") {
                    if let Some(ip_s) = rest.split(':').nth(1).map(|s| s.trim()) {
                        if let Ok(ip) = ip_s.parse::<Ipv4Addr>() {
                            let s = ip.to_string();
                            if !v4.contains(&s) {
                                v4.push(s);
                            }
                        } else if let Ok(ip) = ip_s.split('%').next().unwrap_or(ip_s).parse::<Ipv6Addr>() {
                            let s = ip.to_string();
                            if !v6.contains(&s) {
                                v6.push(s);
                            }
                        }
                    }
                }
            }
        }
    }

    // Apple Darwin (iOS, iPadOS, tvOS, visionOS, macOS fallback): public libresolv res_9_ninit + res_9_getservers!
    #[cfg(any(target_os = "ios", target_os = "tvos", target_os = "visionos", target_os = "watchos", target_os = "macos"))]
    if v4.is_empty() && v6.is_empty() {
        #[repr(C)]
        #[derive(Copy, Clone)]
        union ResSockAddr {
            sin: libc::sockaddr_in,
            sin6: libc::sockaddr_in6,
            raw: [u8; 28],
        }
        type FnNinit = unsafe extern "C" fn(*mut u8) -> libc::c_int;
        type FnGetServers = unsafe extern "C" fn(*mut u8, *mut ResSockAddr, libc::c_int) -> libc::c_int;
        type FnNdestroy = unsafe extern "C" fn(*mut u8);

        unsafe {
            let handle = libc::dlopen(b"/usr/lib/libresolv.9.dylib\0".as_ptr() as *const libc::c_char, libc::RTLD_LAZY);
            if !handle.is_null() {
                let p_init = libc::dlsym(handle, b"res_9_ninit\0".as_ptr() as *const libc::c_char);
                let p_get = libc::dlsym(handle, b"res_9_getservers\0".as_ptr() as *const libc::c_char);
                let p_dest = libc::dlsym(handle, b"res_9_ndestroy\0".as_ptr() as *const libc::c_char);
                if !p_init.is_null() && !p_get.is_null() && !p_dest.is_null() {
                    let f_init: FnNinit = std::mem::transmute(p_init);
                    let f_get: FnGetServers = std::mem::transmute(p_get);
                    let f_dest: FnNdestroy = std::mem::transmute(p_dest);
                    let mut state = [0u8; 1024];
                    if f_init(state.as_mut_ptr()) == 0 {
                        let mut addrs = [ResSockAddr { raw: [0u8; 28] }; 10];
                        let count = f_get(state.as_mut_ptr(), addrs.as_mut_ptr(), 10);
                        for i in 0..(count.clamp(0, 10) as usize) {
                            let fam = addrs[i].raw[1] as i32;
                            if fam == libc::AF_INET {
                                let ip = Ipv4Addr::from(u32::from_be(addrs[i].sin.sin_addr.s_addr));
                                if !ip.is_unspecified() {
                                    let s = ip.to_string();
                                    if !v4.contains(&s) { v4.push(s); }
                                }
                            } else if fam == libc::AF_INET6 {
                                let mut o = addrs[i].sin6.sin6_addr.s6_addr;
                                if o[0] == 0xfe && (o[1] & 0xc0) == 0x80 { o[2] = 0; o[3] = 0; }
                                let ip6 = Ipv6Addr::from(o);
                                if !ip6.is_unspecified() {
                                    let s = ip6.to_string();
                                    if !v6.contains(&s) { v6.push(s); }
                                }
                            }
                        }
                        f_dest(state.as_mut_ptr());
                    }
                }
            }
        }
    }

    // Parse /etc/resolv.conf (Linux, macOS fallback)
    #[cfg(unix)]
    if v4.is_empty() && v6.is_empty() {
        if let Ok(raw) = std::fs::read_to_string("/etc/resolv.conf") {
            for line in raw.lines() {
                let t = line.trim();
                if let Some(rest) = t.strip_prefix("nameserver") {
                    let ip_s = rest.trim().split_whitespace().next().unwrap_or("");
                    if let Ok(ip) = ip_s.parse::<Ipv4Addr>() {
                        let s = ip.to_string();
                        if !v4.contains(&s) {
                            v4.push(s);
                        }
                    } else if let Ok(ip) = ip_s.split('%').next().unwrap_or(ip_s).parse::<Ipv6Addr>() {
                        let s = ip.to_string();
                        if !v6.contains(&s) {
                            v6.push(s);
                        }
                    }
                }
            }
        }
    }

    // Android fallback via getprop net.dns1..4
    #[cfg(target_os = "android")]
    if v4.is_empty() && v6.is_empty() {
        for k in ["net.dns1", "net.dns2", "net.dns3", "net.dns4"] {
            if let Ok(out) = std::process::Command::new("getprop").arg(k).output() {
                let ip_s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if let Ok(ip) = ip_s.parse::<Ipv4Addr>() {
                    let s = ip.to_string();
                    if !v4.contains(&s) {
                        v4.push(s);
                    }
                } else if let Ok(ip) = ip_s.parse::<Ipv6Addr>() {
                    let s = ip.to_string();
                    if !v6.contains(&s) {
                        v6.push(s);
                    }
                }
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(out) = std::process::Command::new("ipconfig").arg("/all").output() {
            let text = String::from_utf8_lossy(&out.stdout);
            let mut in_dns = false;
            for line in text.lines() {
                let t = line.trim();
                if t.starts_with("DNS Servers") {
                    in_dns = true;
                    if let Some(val) = t.splitn(2, ':').nth(1).map(|s| s.trim()) {
                        if let Ok(ip) = val.parse::<Ipv4Addr>() {
                            if !v4.contains(&ip.to_string()) { v4.push(ip.to_string()); }
                        } else if let Ok(ip) = val.split('%').next().unwrap_or(val).parse::<Ipv6Addr>() {
                            if !v6.contains(&ip.to_string()) { v6.push(ip.to_string()); }
                        }
                    }
                } else if in_dns && !t.contains('.') && !t.contains(':') {
                    in_dns = false;
                } else if in_dns {
                    if t.contains(" . ") || t.ends_with(':') {
                        in_dns = false;
                    } else if let Ok(ip) = t.parse::<Ipv4Addr>() {
                        if !v4.contains(&ip.to_string()) { v4.push(ip.to_string()); }
                    } else if let Ok(ip) = t.split('%').next().unwrap_or(t).parse::<Ipv6Addr>() {
                        if !v6.contains(&ip.to_string()) { v6.push(ip.to_string()); }
                    }
                }
            }
        }
    }

    (v4, v6)
}

fn discover_http_proxy() -> Option<String> {
    for key in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"] {
        if let Ok(val) = std::env::var(key) {
            let t = val.trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = std::process::Command::new("scutil").arg("--proxy").output() {
            let text = String::from_utf8_lossy(&out.stdout);
            let mut enabled = false;
            let mut host = None;
            let mut port = None;
            for line in text.lines() {
                let t = line.trim();
                if t.starts_with("HTTPEnable :") && t.ends_with("1") {
                    enabled = true;
                } else if let Some(v) = t.strip_prefix("HTTPProxy :") {
                    host = Some(v.trim().to_string());
                } else if let Some(v) = t.strip_prefix("HTTPPort :") {
                    port = Some(v.trim().to_string());
                }
            }
            if enabled {
                if let Some(h) = host {
                    return Some(match port {
                        Some(p) => format!("{h}:{p}"),
                        None => h,
                    });
                }
            }
        }
    }
    None
}

fn discover_wifi_metadata() -> WifiMeta {
    #[allow(unused_mut)]
    let mut meta = WifiMeta::default();
    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = std::process::Command::new("ipconfig").args(["getsummary", "en0"]).output() {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                let t = line.trim();
                if let Some(v) = t.strip_prefix("SSID : ") {
                    let s = v.trim();
                    if !s.is_empty() && s != "<redacted>" {
                        meta.ssid = Some(s.to_string());
                    }
                } else if let Some(v) = t.strip_prefix("BSSID : ") {
                    let b = v.trim();
                    if !b.is_empty() && b != "<redacted>" {
                        meta.bssid = Some(b.to_string());
                    }
                } else if let Some(v) = t.strip_prefix("Security : ") {
                    let sec = v.trim();
                    if !sec.is_empty() {
                        meta.security_type = Some(sec.to_string());
                    }
                }
            }
        }
        if meta.ssid.is_none() {
            if let Ok(out) = std::process::Command::new("networksetup")
                .args(["-getairportnetwork", "en0"])
                .output()
            {
                let text = String::from_utf8_lossy(&out.stdout);
                if let Some(v) = text.split("Current Wi-Fi Network:").nth(1) {
                    let s = v.trim();
                    if !s.is_empty() {
                        meta.ssid = Some(s.to_string());
                    }
                }
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(out) = std::process::Command::new("nmcli")
            .args(["-t", "-f", "ACTIVE,SSID,BSSID,SECURITY", "dev", "wifi"])
            .output()
        {
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                if let Some(rest) = line.strip_prefix("yes:") {
                    // nmcli escapes colons inside BSSID as \:
                    let unesc = rest.replace("\\:", "@@");
                    let parts: Vec<&str> = unesc.split(':').collect();
                    if !parts.is_empty() && !parts[0].is_empty() {
                        meta.ssid = Some(parts[0].replace("@@", ":"));
                    }
                    if parts.len() >= 2 && !parts[1].is_empty() {
                        meta.bssid = Some(parts[1].replace("@@", ":").to_lowercase());
                    }
                    if parts.len() >= 3 && !parts[2].is_empty() {
                        meta.security_type = Some(parts[2].replace("@@", ":"));
                    }
                    break;
                }
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(out) = std::process::Command::new("netsh")
            .args(["wlan", "show", "interfaces"])
            .output()
        {
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                let t = line.trim();
                if t.starts_with("SSID") && !t.starts_with("BSSID") {
                    if let Some(v) = t.splitn(2, ':').nth(1) {
                        meta.ssid = Some(v.trim().to_string());
                    }
                } else if t.starts_with("BSSID") || t.starts_with("AP BSSID") {
                    if let Some(v) = t.splitn(2, ':').nth(1) {
                        meta.bssid = Some(v.trim().to_lowercase());
                    }
                } else if t.starts_with("Authentication") {
                    if let Some(v) = t.splitn(2, ':').nth(1) {
                        meta.security_type = Some(v.trim().to_string());
                    }
                }
            }
        }
    }
    meta
}

// ============================================================================
// 2. MAC / OUI Browser & IEEE 802 Bit Decoder
// ============================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MacLookupResult {
    pub valid: bool,
    pub normalized_mac: String,
    pub oui: String,
    pub vendor: String,
    pub registry: String,
    pub mac_type: String,
    pub is_multicast: bool,
    pub administration: String,
    pub is_locally_administered: bool,
    pub slap_quadrant: String,
    pub known_use: String,
    pub multicast_group: String,
    pub ipv6_link_local: String,
    pub base_vendor: String,
}

/// Built-in IEEE MA-L OUI vendor table (offline, zero network calls).
const OUI_TABLE: &[(&str, &str)] = &[
    // Classic / Reference
    ("000000", "XEROX CORPORATION"),
    ("00000C", "Cisco Systems, Inc"),
    ("000142", "Cisco Systems, Inc"),
    ("000C29", "VMware, Inc."),
    ("00155D", "Microsoft Corporation"),
    ("001B63", "Apple, Inc."),
    ("001C42", "Parallels, Inc."),
    ("005056", "VMware, Inc."),
    ("080027", "Oracle VirtualBox"),
    ("525400", "QEMU / KVM Virtual NIC"),
    // Ubiquiti Inc
    ("942A6F", "Ubiquiti Inc"),
    ("788A20", "Ubiquiti Inc"),
    ("F09FC2", "Ubiquiti Inc"),
    ("245A4C", "Ubiquiti Inc"),
    ("AC8BA9", "Ubiquiti Inc"),
    ("E063DA", "Ubiquiti Inc"),
    ("B4FBE4", "Ubiquiti Inc"),
    ("7483C2", "Ubiquiti Inc"),
    ("DC9FDB", "Ubiquiti Inc"),
    ("687251", "Ubiquiti Inc"),
    ("802AA8", "Ubiquiti Inc"),
    ("FCECDA", "Ubiquiti Inc"),
    ("18E829", "Ubiquiti Inc"),
    ("44D9E7", "Ubiquiti Inc"),
    ("D021F9", "Ubiquiti Inc"),
    ("70A741", "Ubiquiti Inc"),
    ("E43883", "Ubiquiti Inc"),
    ("28704E", "Ubiquiti Inc"),
    // Apple, Inc.
    ("000393", "Apple, Inc."),
    ("000502", "Apple, Inc."),
    ("001124", "Apple, Inc."),
    ("0016CB", "Apple, Inc."),
    ("0017F2", "Apple, Inc."),
    ("0019E3", "Apple, Inc."),
    ("001EC2", "Apple, Inc."),
    ("0023DF", "Apple, Inc."),
    ("002500", "Apple, Inc."),
    ("0026B0", "Apple, Inc."),
    ("14109F", "Apple, Inc."),
    ("28CFDA", "Apple, Inc."),
    ("3C0754", "Apple, Inc."),
    ("3C22FB", "Apple, Inc."),
    ("40331A", "Apple, Inc."),
    ("5855CA", "Apple, Inc."),
    ("600308", "Apple, Inc."),
    ("685B35", "Apple, Inc."),
    ("70DE1A", "Apple, Inc."),
    ("7831C1", "Apple, Inc."),
    ("8863DF", "Apple, Inc."),
    ("9801A7", "Apple, Inc."),
    ("A483E7", "Apple, Inc."),
    ("ACBC32", "Apple, Inc."),
    ("B8E856", "Apple, Inc."),
    ("C82A14", "Apple, Inc."),
    ("D0034B", "Apple, Inc."),
    ("DC2B2A", "Apple, Inc."),
    ("E0B52D", "Apple, Inc."),
    ("F01898", "Apple, Inc."),
    ("F45C89", "Apple, Inc."),
    ("68EFDC", "Apple, Inc."),
    ("449E8B", "Apple, Inc."),
    ("BCD074", "Apple, Inc."),
    ("A8667F", "Apple, Inc."),
    ("3C0630", "Apple, Inc."),
    ("DCA904", "Apple, Inc."),
    // Tesla, Inc.
    ("98ED5C", "Tesla, Inc."),
    ("4CFCAA", "Tesla, Inc."),
    ("044E5A", "Tesla, Inc."),
    // Google / Nest
    ("3C5AB4", "Google, Inc."),
    ("546009", "Google, Inc."),
    ("94EB2C", "Google, Inc."),
    ("F4F5D8", "Google, Inc."),
    ("F4F5E8", "Google, Inc."),
    ("18B430", "Nest Labs Inc."),
    ("641666", "Nest Labs Inc."),
    ("D8EB46", "Google, Inc."),
    ("E4F042", "Google, Inc."),
    ("48D6D5", "Google, Inc."),
    ("A47733", "Google, Inc."),
    // Samsung Electronics
    ("0012FB", "Samsung Electronics"),
    ("001599", "Samsung Electronics"),
    ("001D25", "Samsung Electronics"),
    ("002454", "Samsung Electronics"),
    ("183A2D", "Samsung Electronics"),
    ("244B81", "Samsung Electronics"),
    ("3423BA", "Samsung Electronics"),
    ("5001BB", "Samsung Electronics"),
    ("5C0A5B", "Samsung Electronics"),
    ("68EB50", "Samsung Electronics"),
    ("78471D", "Samsung Electronics"),
    ("8C7712", "Samsung Electronics"),
    ("A0821F", "Samsung Electronics"),
    ("B479A7", "Samsung Electronics"),
    ("C4576E", "Samsung Electronics"),
    ("D022BE", "Samsung Electronics"),
    ("E458E7", "Samsung Electronics"),
    ("F4428F", "Samsung Electronics"),
    // Amazon / Ring / eero
    ("0C47C9", "Amazon Technologies Inc."),
    ("18742E", "Amazon Technologies Inc."),
    ("34D270", "Amazon Technologies Inc."),
    ("44650D", "Amazon Technologies Inc."),
    ("50DC E7", "Amazon Technologies Inc."),
    ("6837E9", "Amazon Technologies Inc."),
    ("74C246", "Amazon Technologies Inc."),
    ("84D6D0", "Amazon Technologies Inc."),
    ("A002DC", "Amazon Technologies Inc."),
    ("B47C9C", "Amazon Technologies Inc."),
    ("FC65DE", "Amazon Technologies Inc."),
    ("50F5DA", "Amazon Technologies Inc."),
    ("343EA4", "Ring LLC"),
    // Networking: TP-Link, Netgear, Asus, Cisco, Aruba, MikroTik, Linksys
    ("50C7BF", "TP-Link Corporation"),
    ("B0BE76", "TP-Link Corporation"),
    ("C025E9", "TP-Link Corporation"),
    ("EC086B", "TP-Link Corporation"),
    ("F4F26D", "TP-Link Corporation"),
    ("98DA C4", "TP-Link Corporation"),
    ("00146C", "NETGEAR"),
    ("204E7F", "NETGEAR"),
    ("28C68E", "NETGEAR"),
    ("A021B7", "NETGEAR"),
    ("C40415", "NETGEAR"),
    ("04D4C4", "ASUSTek COMPUTER INC."),
    ("10C37B", "ASUSTek COMPUTER INC."),
    ("2C56DC", "ASUSTek COMPUTER INC."),
    ("38D547", "ASUSTek COMPUTER INC."),
    ("50465D", "ASUSTek COMPUTER INC."),
    ("704D7B", "ASUSTek COMPUTER INC."),
    ("AC9E17", "ASUSTek COMPUTER INC."),
    ("D45D64", "ASUSTek COMPUTER INC."),
    ("4C5E0C", "Routerboard.com (MikroTik)"),
    ("64D154", "Routerboard.com (MikroTik)"),
    ("B869F4", "Routerboard.com (MikroTik)"),
    ("CC2DE0", "Routerboard.com (MikroTik)"),
    ("D4CA6D", "Routerboard.com (MikroTik)"),
    ("001A1E", "Aruba, a Hewlett Packard Enterprise Co"),
    ("204C03", "Aruba, a Hewlett Packard Enterprise Co"),
    ("94B40F", "Aruba, a Hewlett Packard Enterprise Co"),
    ("00180A", "Cisco Meraki"),
    ("881544", "Cisco Meraki"),
    ("E0CBBC", "Cisco Meraki"),
    // IoT, Smart Home, Audio, Media, Compute
    ("000E58", "Sonos, Inc."),
    ("347E5C", "Sonos, Inc."),
    ("5CAAFD", "Sonos, Inc."),
    ("7828CA", "Sonos, Inc."),
    ("949F3E", "Sonos, Inc."),
    ("B8E937", "Sonos, Inc."),
    ("001788", "Signify (Philips Hue)"),
    ("ECB5FA", "Signify (Philips Hue)"),
    ("B827EB", "Raspberry Pi Foundation"),
    ("DC A632", "Raspberry Pi Trading Ltd"),
    ("E45F01", "Raspberry Pi Trading Ltd"),
    ("28CDC1", "Raspberry Pi Trading Ltd"),
    ("D83ADD", "Raspberry Pi Trading Ltd"),
    ("240AC4", "Espressif Inc."),
    ("30AEA4", "Espressif Inc."),
    ("7C9EBD", "Espressif Inc."),
    ("A4CF12", "Espressif Inc."),
    ("C82B96", "Espressif Inc."),
    ("EC6260", "Espressif Inc."),
    ("001132", "Synology Incorporated"),
    ("9009D0", "Synology Incorporated"),
    ("00089B", "QNAP Systems, Inc."),
    ("245EBE", "QNAP Systems, Inc."),
    ("000420", "Logitech"),
    ("0019B9", "Dell Inc."),
    ("180373", "Dell Inc."),
    ("B8AC6F", "Dell Inc."),
    ("F8B156", "Dell Inc."),
    ("001B21", "Intel Corporate"),
    ("001E67", "Intel Corporate"),
    ("3C970E", "Intel Corporate"),
    ("6805CA", "Intel Corporate"),
    ("8C8CAA", "Intel Corporate"),
    ("A4C3F0", "Intel Corporate"),
    ("D43D7E", "Intel Corporate"),
    ("0017A4", "Hewlett Packard"),
    ("3C5282", "Hewlett Packard"),
    ("9C8E99", "Hewlett Packard"),
    ("000D4B", "Roku, Inc."),
    ("B0A737", "Roku, Inc."),
    ("D83134", "Roku, Inc."),
    ("00044B", "NVIDIA Corporation"),
    ("48B02D", "NVIDIA Corporation"),
    ("001D0D", "Sony Interactive Entertainment"),
    ("283F69", "Sony Corporation"),
    ("AC9B0A", "Sony Corporation"),
    ("001E75", "LG Electronics"),
    ("64995D", "LG Electronics"),
    ("A816B2", "LG Electronics"),
    ("0026AB", "Seiko Epson Corporation"),
    ("001BA9", "Brother Industries, Ltd."),
    ("001E8F", "Canon Inc."),
    ("446132", "ecobee inc"),
    ("000F55", "Lutron Electronics Co., Inc."),
    ("7C78B2", "Wyze Labs Inc"),
];

pub fn lookup_oui_vendor(b0: u8, b1: u8, b2: u8) -> Option<&'static str> {
    let key = format!("{b0:02X}{b1:02X}{b2:02X}");
    for &(prefix, vendor) in OUI_TABLE {
        let clean_prefix: String = prefix.chars().filter(|c| !c.is_whitespace()).collect();
        if clean_prefix.eq_ignore_ascii_case(&key) {
            return Some(vendor);
        }
    }
    None
}

pub fn lookup_mac(input: &str) -> MacLookupResult {
    let hex_only: String = input
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .collect();
    if hex_only.len() != 12 {
        return MacLookupResult {
            valid: false,
            normalized_mac: input.trim().to_string(),
            vendor: "Invalid MAC Address".to_string(),
            registry: "N/A".to_string(),
            mac_type: "N/A".to_string(),
            administration: "N/A".to_string(),
            slap_quadrant: "N/A".to_string(),
            known_use: "N/A".to_string(),
            multicast_group: "N/A".to_string(),
            ipv6_link_local: "N/A".to_string(),
            base_vendor: "N/A".to_string(),
            ..Default::default()
        };
    }

    let mut b = [0u8; 6];
    for i in 0..6 {
        b[i] = u8::from_str_radix(&hex_only[i * 2..i * 2 + 2], 16).unwrap_or(0);
    }

    let normalized_mac = format!(
        "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5]
    );
    let oui = format!("{:02X}:{:02X}:{:02X}", b[0], b[1], b[2]);
    let is_multicast = (b[0] & 0x01) != 0;
    let is_laa = (b[0] & 0x02) != 0;

    let mac_type = if b == [0xff; 6] {
        "Broadcast".to_string()
    } else if is_multicast {
        "Multicast".to_string()
    } else {
        "Unicast".to_string()
    };

    let administration = if is_laa {
        "Locally administered".to_string()
    } else {
        "Universally administered".to_string()
    };

    // IEEE 802c SLAP quadrant applies only to Locally Administered Addresses (bits 2-3 of octet 0)
    let slap_quadrant = if is_laa {
        match (b[0] >> 2) & 0x03 {
            0b10 => "ELI (Extended Local Identifier)".to_string(),
            0b11 => "SAI (Standard Assigned Identifier)".to_string(),
            0b00 => "AAI (Administratively Assigned)".to_string(),
            _ => "Reserved".to_string(),
        }
    } else {
        "N/A".to_string()
    };

    let known_use = if b == [0; 6] {
        "Null address".to_string()
    } else if b == [0xff; 6] {
        "Ethernet Broadcast".to_string()
    } else if b[0] == 0x01 && b[1] == 0x00 && b[2] == 0x5e {
        "IPv4 Multicast (RFC 1112)".to_string()
    } else if b[0] == 0x33 && b[1] == 0x33 {
        "IPv6 Multicast (RFC 2464)".to_string()
    } else if b == [0x01, 0x80, 0xc2, 0x00, 0x00, 0x00] {
        "Spanning Tree Protocol (STP)".to_string()
    } else if b == [0x01, 0x80, 0xc2, 0x00, 0x00, 0x0e] {
        "Link Layer Discovery Protocol (LLDP)".to_string()
    } else if is_laa {
        "Private / Randomized MAC".to_string()
    } else {
        "N/A".to_string()
    };

    let multicast_group = if b[0] == 0x01 && b[1] == 0x00 && b[2] == 0x5e && (b[3] & 0x80) == 0 {
        format!("224.{}.{}.{} (low 23 bits)", b[3], b[4], b[5])
    } else if b[0] == 0x33 && b[1] == 0x33 {
        format!("ff02::{:02x}{:02x}:{:02x}{:02x}", b[2], b[3], b[4], b[5])
    } else {
        "N/A".to_string()
    };

    // Derive EUI-64 IPv6 Link-Local (flip U/L bit 0x02 in octet 0, insert ff:fe)
    let eui = [b[0] ^ 0x02, b[1], b[2], 0xff, 0xfe, b[3], b[4], b[5]];
    let v6_ll = Ipv6Addr::new(
        0xfe80,
        0,
        0,
        0,
        u16::from_be_bytes([eui[0], eui[1]]),
        u16::from_be_bytes([eui[2], eui[3]]),
        u16::from_be_bytes([eui[4], eui[5]]),
        u16::from_be_bytes([eui[6], eui[7]]),
    );

    let vendor_hit = lookup_oui_vendor(b[0], b[1], b[2]);
    let base_hit = if is_laa {
        lookup_oui_vendor(b[0] & !0x02, b[1], b[2])
    } else {
        None
    };

    let vendor = if let Some(v) = vendor_hit {
        v.to_string()
    } else if is_laa {
        "Locally Administered (Private)".to_string()
    } else {
        "Unknown Vendor".to_string()
    };

    let registry = if !is_laa && !is_multicast {
        format!("MA-L ({:02x}:{:02x}:{:02x}:00:00:00/24)", b[0], b[1], b[2])
    } else if is_laa {
        "Local / Private (IEEE 802c)".to_string()
    } else {
        "IEEE Multicast".to_string()
    };

    MacLookupResult {
        valid: true,
        normalized_mac,
        oui,
        vendor,
        registry,
        mac_type,
        is_multicast,
        administration,
        is_locally_administered: is_laa,
        slap_quadrant,
        known_use,
        multicast_group,
        ipv6_link_local: v6_ll.to_string(),
        base_vendor: base_hit.unwrap_or("N/A").to_string(),
    }
}

// ============================================================================
// 3. IPv4 & IPv6 Subnet Calculator
// ============================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SubnetSlice {
    pub cidr: String,
    pub range: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IpCalcResult {
    pub valid: bool,
    pub error: Option<String>,
    pub is_ipv6: bool,
    pub address: String,
    pub prefix_len: u8,
    pub network_cidr: String,
    pub subnet_mask: String,
    pub wildcard_mask: String,
    pub broadcast: String,
    pub first_host: String,
    pub last_host: String,
    pub usable_hosts: String,
    pub total_addresses: String,
    pub address_type: String,
    pub registry_block: String,
    pub ip_class: String,
    pub binary_network: String,
    pub binary_host: String,
    pub hexadecimal: String,
    pub decimal: String,
    pub reverse_dns: String,
    pub ipv4_mapped: String,
    pub six_to_four: String,
    pub nat64: String,
    pub subnet_split_prefix: u8,
    pub subnet_count: String,
    pub subnets: Vec<SubnetSlice>,
    pub supernet: Option<String>,
    pub membership_result: Option<bool>,
}

fn fmt_u128_commas(v: u128) -> String {
    let s = v.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

fn parse_ip_and_prefix(input: &str) -> Option<(IpAddr, u8)> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    // Check CIDR notation: ip/prefix
    if let Some((ip_s, p_s)) = trimmed.split_once('/') {
        let ip: IpAddr = ip_s.trim().parse().ok()?;
        let max_p = if ip.is_ipv6() { 128 } else { 32 };
        let p: u8 = p_s.trim().parse().ok()?;
        if p <= max_p {
            return Some((ip, p));
        }
        return None;
    }
    // Check space-separated mask or wildcard: "198.51.100.20 255.255.255.0" or "0.0.0.255"
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    if parts.len() == 2 {
        if let (Ok(ip), Ok(mask_ip)) = (parts[0].parse::<Ipv4Addr>(), parts[1].parse::<Ipv4Addr>()) {
            let m = u32::from(mask_ip);
            // Subnet mask (contiguous 1s from MSB)
            if m == 0 {
                return Some((IpAddr::V4(ip), 0));
            }
            if (!m).wrapping_add(1).is_power_of_two() && (m & 0x8000_0000) != 0 {
                return Some((IpAddr::V4(ip), m.count_ones() as u8));
            }
            // Wildcard mask (contiguous 1s from LSB)
            let inv = !m;
            if (!inv).wrapping_add(1).is_power_of_two() {
                return Some((IpAddr::V4(ip), inv.count_ones() as u8));
            }
        }
    }
    let ip: IpAddr = trimmed.parse().ok()?;
    let default_p = if ip.is_ipv6() { 64 } else { 24 };
    Some((ip, default_p))
}

pub fn calculate_ip(
    input: &str,
    subnet_prefix_override: Option<u8>,
    supernet_other: Option<&str>,
    member_test: Option<&str>,
) -> IpCalcResult {
    let Some((ip, prefix)) = parse_ip_and_prefix(input) else {
        return IpCalcResult {
            valid: false,
            error: Some("Enter an IPv4 or IPv6 address (e.g. 198.51.100.20/24 or 2001:db8::/64)".to_string()),
            ..Default::default()
        };
    };

    match ip {
        IpAddr::V4(v4) => calc_ipv4(v4, prefix, subnet_prefix_override, supernet_other, member_test),
        IpAddr::V6(v6) => calc_ipv6(v6, prefix, subnet_prefix_override, supernet_other, member_test),
    }
}

fn calc_ipv4(
    v4: Ipv4Addr,
    prefix: u8,
    subnet_prefix_override: Option<u8>,
    supernet_other: Option<&str>,
    member_test: Option<&str>,
) -> IpCalcResult {
    let ip_u32 = u32::from(v4);
    let mask_u32: u32 = if prefix == 0 { 0 } else { !0u32 << (32 - prefix) };
    let wild_u32: u32 = !mask_u32;
    let net_u32 = ip_u32 & mask_u32;
    let bcast_u32 = net_u32 | wild_u32;
    let total: u64 = 1u64 << (32 - prefix);
    let (first, last, usable) = match prefix {
        32 => (Ipv4Addr::from(net_u32), Ipv4Addr::from(net_u32), 1u64),
        31 => (Ipv4Addr::from(net_u32), Ipv4Addr::from(bcast_u32), 2u64),
        _ => (
            Ipv4Addr::from(net_u32.saturating_add(1)),
            Ipv4Addr::from(bcast_u32.saturating_sub(1)),
            total.saturating_sub(2),
        ),
    };

    let oct = v4.octets();
    let (address_type, registry_block) = if oct[0] == 10 {
        ("Private Use", "10.0.0.0/8 (RFC 1918)")
    } else if oct[0] == 172 && (16..=31).contains(&oct[1]) {
        ("Private Use", "172.16.0.0/12 (RFC 1918)")
    } else if oct[0] == 192 && oct[1] == 168 {
        ("Private Use", "192.168.0.0/16 (RFC 1918)")
    } else if oct[0] == 100 && (64..=127).contains(&oct[1]) {
        ("Carrier-Grade NAT", "100.64.0.0/10 (RFC 6598)")
    } else if oct[0] == 127 {
        ("Loopback", "127.0.0.0/8 (RFC 1122)")
    } else if oct[0] == 169 && oct[1] == 254 {
        ("Link-Local", "169.254.0.0/16 (RFC 3927)")
    } else if (224..=239).contains(&oct[0]) {
        ("Multicast", "224.0.0.0/4 (RFC 5771)")
    } else if oct[0] >= 240 {
        ("Reserved", "240.0.0.0/4 (RFC 1112)")
    } else {
        ("Public Global", "Global Unicast (IANA)")
    };

    let ip_class = if oct[0] < 128 {
        "A"
    } else if oct[0] < 192 {
        "B"
    } else if oct[0] < 224 {
        "C"
    } else if oct[0] < 240 {
        "D"
    } else {
        "E"
    };

    // Binary split with dot separators at byte boundaries
    let full_bin = format!("{:08b}.{:08b}.{:08b}.{:08b}", oct[0], oct[1], oct[2], oct[3]);
    let split_idx = (prefix as usize) + (prefix as usize / 8).min(3);
    let (binary_network, binary_host) = if split_idx >= full_bin.len() {
        (full_bin, String::new())
    } else {
        (full_bin[..split_idx].to_string(), full_bin[split_idx..].to_string())
    };

    let hi16 = u16::from_be_bytes([oct[0], oct[1]]);
    let lo16 = u16::from_be_bytes([oct[2], oct[3]]);

    // Child Subnets
    let split_p = subnet_prefix_override
        .unwrap_or((prefix + 1).min(32))
        .clamp(prefix, 32);
    let sub_count: u64 = 1u64 << (split_p - prefix);
    let sub_step: u64 = 1u64 << (32 - split_p);
    let mut subnets = Vec::new();
    for i in 0..sub_count.min(32) {
        let s_net = (net_u32 as u64 + i * sub_step) as u32;
        let s_end = (s_net as u64 + sub_step - 1) as u32;
        subnets.push(SubnetSlice {
            cidr: format!("{}/{split_p}", Ipv4Addr::from(s_net)),
            range: format!("{} – {}", Ipv4Addr::from(s_net), Ipv4Addr::from(s_end)),
        });
    }

    // Supernet
    let supernet = supernet_other.and_then(|raw| {
        let (other_ip, other_p) = parse_ip_and_prefix(raw)?;
        let IpAddr::V4(o4) = other_ip else { return None };
        let o_mask: u32 = if other_p == 0 { 0 } else { !0u32 << (32 - other_p) };
        let o_net = u32::from(o4) & o_mask;
        let o_bcast = o_net | !o_mask;
        let min_ip = net_u32.min(o_net);
        let max_ip = bcast_u32.max(o_bcast);
        let diff = min_ip ^ max_ip;
        let sup_p = if diff == 0 { 32 } else { diff.leading_zeros() as u8 };
        let sup_mask = if sup_p == 0 { 0 } else { !0u32 << (32 - sup_p) };
        let sup_net = min_ip & sup_mask;
        Some(format!("{}/{sup_p}", Ipv4Addr::from(sup_net)))
    });

    // Membership Test
    let membership_result = member_test.and_then(|raw| {
        let t = raw.trim();
        if t.is_empty() {
            return None;
        }
        let (m_ip, m_p) = parse_ip_and_prefix(t)?;
        let IpAddr::V4(m4) = m_ip else { return Some(false) };
        let has_explicit_prefix = t.contains('/') || t.contains(' ');
        if has_explicit_prefix {
            let m_mask = if m_p == 0 { 0 } else { !0u32 << (32 - m_p) };
            let m_net = u32::from(m4) & m_mask;
            let m_bcast = m_net | !m_mask;
            Some(m_p >= prefix && m_net >= net_u32 && m_bcast <= bcast_u32)
        } else {
            let v = u32::from(m4);
            Some((v & mask_u32) == net_u32)
        }
    });

    IpCalcResult {
        valid: true,
        error: None,
        is_ipv6: false,
        address: v4.to_string(),
        prefix_len: prefix,
        network_cidr: format!("{}/{prefix}", Ipv4Addr::from(net_u32)),
        subnet_mask: Ipv4Addr::from(mask_u32).to_string(),
        wildcard_mask: Ipv4Addr::from(wild_u32).to_string(),
        broadcast: Ipv4Addr::from(bcast_u32).to_string(),
        first_host: first.to_string(),
        last_host: last.to_string(),
        usable_hosts: fmt_u128_commas(usable as u128),
        total_addresses: fmt_u128_commas(total as u128),
        address_type: address_type.to_string(),
        registry_block: registry_block.to_string(),
        ip_class: ip_class.to_string(),
        binary_network,
        binary_host,
        hexadecimal: format!("0x{ip_u32:08X}"),
        decimal: fmt_u128_commas(ip_u32 as u128),
        reverse_dns: format!("{}.{}.{}.{}.in-addr.arpa", oct[3], oct[2], oct[1], oct[0]),
        ipv4_mapped: format!("::ffff:{v4}"),
        six_to_four: format!("2002:{hi16:x}:{lo16:x}::/48"),
        nat64: format!("64:ff9b::{hi16:x}:{lo16:x}"),
        subnet_split_prefix: split_p,
        subnet_count: fmt_u128_commas(sub_count as u128),
        subnets,
        supernet,
        membership_result,
    }
}

fn calc_ipv6(
    v6: Ipv6Addr,
    prefix: u8,
    subnet_prefix_override: Option<u8>,
    supernet_other: Option<&str>,
    member_test: Option<&str>,
) -> IpCalcResult {
    let ip_u128 = u128::from(v6);
    let mask_u128: u128 = if prefix == 0 {
        0
    } else if prefix >= 128 {
        !0u128
    } else {
        !0u128 << (128 - prefix)
    };
    let net_u128 = ip_u128 & mask_u128;
    let end_u128 = net_u128 | !mask_u128;
    let host_bits = 128 - prefix;
    let total_str = if host_bits >= 64 {
        format!("2^{host_bits}")
    } else {
        fmt_u128_commas(1u128 << host_bits)
    };

    let seg = v6.segments();
    let (address_type, registry_block) = if v6.is_loopback() {
        ("Loopback", "::1/128 (RFC 4291)")
    } else if (seg[0] & 0xffc0) == 0xfe80 {
        ("Link-Local Unicast", "fe80::/10 (RFC 4291)")
    } else if (seg[0] & 0xfe00) == 0xfc00 {
        ("Unique Local (ULA)", "fc00::/7 (RFC 4193)")
    } else if (seg[0] & 0xff00) == 0xff00 {
        ("Multicast", "ff00::/8 (RFC 4291)")
    } else if (seg[0] & 0xe000) == 0x2000 {
        ("Global Unicast", "2000::/3 (IANA)")
    } else {
        ("Special Purpose", "Reserved / Special")
    };

    // Reverse DNS nibbles
    let oct = v6.octets();
    let mut rev = String::with_capacity(73);
    for b in oct.iter().rev() {
        rev.push_str(&format!("{:x}.{:x}.", b & 0x0f, b >> 4));
    }
    rev.push_str("ip6.arpa");

    let split_p = subnet_prefix_override
        .unwrap_or((prefix + 4).min(128))
        .clamp(prefix, 128);
    let split_bits = split_p - prefix;
    let sub_count_str = if split_bits >= 64 {
        format!("2^{split_bits}")
    } else {
        fmt_u128_commas(1u128 << split_bits)
    };
    let mut subnets = Vec::new();
    let preview_n = if split_bits >= 5 { 16u128 } else { 1u128 << split_bits };
    let step_bits = 128 - split_p;
    for i in 0..preview_n {
        let s_net = net_u128 | (i << step_bits);
        let s_end = if step_bits == 0 {
            s_net
        } else {
            s_net | ((1u128 << step_bits) - 1)
        };
        subnets.push(SubnetSlice {
            cidr: format!("{}/{split_p}", Ipv6Addr::from(s_net)),
            range: format!("{} – {}", Ipv6Addr::from(s_net), Ipv6Addr::from(s_end)),
        });
    }

    let supernet = supernet_other.and_then(|raw| {
        let (other_ip, other_p) = parse_ip_and_prefix(raw)?;
        let IpAddr::V6(o6) = other_ip else { return None };
        let o_mask = if other_p == 0 { 0 } else { !0u128 << (128 - other_p) };
        let o_net = u128::from(o6) & o_mask;
        let o_end = o_net | !o_mask;
        let min_ip = net_u128.min(o_net);
        let max_ip = end_u128.max(o_end);
        let diff = min_ip ^ max_ip;
        let sup_p = if diff == 0 { 128 } else { diff.leading_zeros() as u8 };
        let sup_mask = if sup_p == 0 { 0 } else { !0u128 << (128 - sup_p) };
        Some(format!("{}/{sup_p}", Ipv6Addr::from(min_ip & sup_mask)))
    });

    let membership_result = member_test.and_then(|raw| {
        let t = raw.trim();
        if t.is_empty() { return None; }
        let (m_ip, m_p) = parse_ip_and_prefix(t)?;
        let IpAddr::V6(m6) = m_ip else { return Some(false) };
        if t.contains('/') {
            let m_mask = if m_p == 0 { 0 } else { !0u128 << (128 - m_p) };
            let m_net = u128::from(m6) & m_mask;
            let m_end = m_net | !m_mask;
            Some(m_p >= prefix && m_net >= net_u128 && m_end <= end_u128)
        } else {
            Some((u128::from(m6) & mask_u128) == net_u128)
        }
    });

    IpCalcResult {
        valid: true,
        error: None,
        is_ipv6: true,
        address: v6.to_string(),
        prefix_len: prefix,
        network_cidr: format!("{}/{prefix}", Ipv6Addr::from(net_u128)),
        subnet_mask: Ipv6Addr::from(mask_u128).to_string(),
        wildcard_mask: Ipv6Addr::from(!mask_u128).to_string(),
        broadcast: "N/A (IPv6 uses Multicast)".to_string(),
        first_host: Ipv6Addr::from(net_u128).to_string(),
        last_host: Ipv6Addr::from(end_u128).to_string(),
        usable_hosts: total_str.clone(),
        total_addresses: total_str,
        address_type: address_type.to_string(),
        registry_block: registry_block.to_string(),
        ip_class: "N/A (IPv6)".to_string(),
        binary_network: format!("{:032X}", net_u128),
        binary_host: String::new(),
        hexadecimal: format!("0x{ip_u128:032X}"),
        decimal: fmt_u128_commas(ip_u128),
        reverse_dns: rev,
        ipv4_mapped: "N/A".to_string(),
        six_to_four: "N/A".to_string(),
        nat64: "N/A".to_string(),
        subnet_split_prefix: split_p,
        subnet_count: sub_count_str,
        subnets,
        supernet,
        membership_result,
    }
}

// ============================================================================
// 4. On-Demand LAN Scanner, Bonjour (mDNS), and UPnP (SSDP) Discovery
// ============================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LanHost {
    pub ip: String,
    pub hostname: Option<String>,
    pub mac: Option<String>,
    pub vendor: Option<String>,
    pub latency_ms: Option<f64>,
    pub open_ports: Vec<u16>,
    pub is_gateway: bool,
    pub is_self: bool,
    #[serde(default)]
    pub has_web: bool,
    #[serde(default)]
    pub has_bonjour: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LanScanResult {
    pub subnet_cidr: String,
    pub scan_ms: u64,
    pub hosts: Vec<LanHost>,
}

/// Parses arbitrary IPv4 LAN scan specifications into a deduplicated target list (capped at 4094 hosts):
/// - Auto (None/empty): local interface `/24`
/// - Any IPv4 CIDR: `192.168.1.0/24`, `10.0.0.0/22`, `172.16.1.0/26`, `10.0.0.1/32`
/// - IPv4 ranges: `192.168.1.10-192.168.1.100`, `192.168.1.10-50`
/// - Bare IP or 3-octet prefix: `10.0.50.1`, `10.0.50`, `192.168.88.` -> `.1..=.254`
/// - Comma-separated combinations: `192.168.1.0/24, 10.0.0.0/24`
pub fn parse_lan_scan_targets(
    subnet_override: Option<&str>,
    fallback_ip: Option<&str>,
) -> (Vec<Ipv4Addr>, String) {
    const MAX_HOSTS: usize = 4094;
    let mut out: Vec<Ipv4Addr> = Vec::new();
    let mut seen: HashSet<Ipv4Addr> = HashSet::new();
    let mut labels: Vec<String> = Vec::new();

    let mut push_ip = |ip: Ipv4Addr| -> bool {
        if out.len() >= MAX_HOSTS {
            return false;
        }
        if seen.insert(ip) {
            out.push(ip);
        }
        out.len() < MAX_HOSTS
    };

    let raw = subnet_override.unwrap_or("").trim();
    if !raw.is_empty() {
        for part_raw in raw.split([',', ';']).map(|s| s.trim()).filter(|s| !s.is_empty()) {
            if let Some((lhs, rhs)) = part_raw.split_once('-') {
                let lhs = lhs.trim();
                let rhs = rhs.trim();
                if let Ok(start_ip) = lhs.parse::<Ipv4Addr>() {
                    let end_ip = if let Ok(e) = rhs.parse::<Ipv4Addr>() {
                        Some(e)
                    } else if let Ok(last_oct) = rhs.parse::<u8>() {
                        let o = start_ip.octets();
                        Some(Ipv4Addr::new(o[0], o[1], o[2], last_oct))
                    } else {
                        None
                    };
                    if let Some(end_ip) = end_ip {
                        let a = u32::from(start_ip);
                        let b = u32::from(end_ip);
                        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                        for v in lo..=hi {
                            if !push_ip(Ipv4Addr::from(v)) {
                                break;
                            }
                        }
                        labels.push(format!("{start_ip}-{end_ip}"));
                        continue;
                    }
                }
            }
            if let Some((ip_s, pfx_s)) = part_raw.split_once('/') {
                if let (Ok(v4), Ok(pfx)) = (ip_s.trim().parse::<Ipv4Addr>(), pfx_s.trim().parse::<u8>()) {
                    let pfx = pfx.clamp(20, 32);
                    let mask = if pfx == 0 { 0u32 } else { !0u32 << (32 - pfx) };
                    let net = u32::from(v4) & mask;
                    let bcast = net | !mask;
                    if pfx >= 31 {
                        for v in net..=bcast {
                            if !push_ip(Ipv4Addr::from(v)) {
                                break;
                            }
                        }
                    } else {
                        for v in (net + 1)..bcast {
                            if !push_ip(Ipv4Addr::from(v)) {
                                break;
                            }
                        }
                    }
                    labels.push(format!("{}/{pfx}", Ipv4Addr::from(net)));
                    continue;
                }
            }
            // Bare 3-octet prefix like "10.0.50" or "10.0.50."
            let trimmed_dot = part_raw.trim_end_matches('.');
            let octs: Vec<u8> = trimmed_dot
                .split('.')
                .filter_map(|o| o.parse::<u8>().ok())
                .collect();
            if octs.len() == 3 {
                for last in 1..=254u8 {
                    if !push_ip(Ipv4Addr::new(octs[0], octs[1], octs[2], last)) {
                        break;
                    }
                }
                labels.push(format!("{}.{}.{}.0/24", octs[0], octs[1], octs[2]));
                continue;
            }
            // Bare IPv4 address -> expand to its /24
            if let Ok(v4) = part_raw.parse::<Ipv4Addr>() {
                let o = v4.octets();
                for last in 1..=254u8 {
                    if !push_ip(Ipv4Addr::new(o[0], o[1], o[2], last)) {
                        break;
                    }
                }
                labels.push(format!("{}.{}.{}.0/24", o[0], o[1], o[2]));
            }
        }
    }
    drop(push_ip);

    if out.is_empty() {
        let base = fallback_ip
            .and_then(|s| s.parse::<Ipv4Addr>().ok())
            .map(|v4| {
                let o = v4.octets();
                [o[0], o[1], o[2]]
            })
            .unwrap_or([192, 168, 1]);
        for last in 1..=254u8 {
            out.push(Ipv4Addr::new(base[0], base[1], base[2], last));
        }
        return (out, format!("{}.{}.{}.0/24", base[0], base[1], base[2]));
    }

    let label = if labels.is_empty() {
        raw.to_string()
    } else {
        labels.join(", ")
    };
    (out, label)
}

/// Fast concurrent LAN subnet discovery (0% idle cost, strictly on-demand).
pub fn scan_lan_devices(subnet_override: Option<&str>) -> LanScanResult {
    let t0 = Instant::now();
    let info = collect_network_info();
    let self_ip_s = info.wifi.ipv4.clone().or_else(|| {
        info.interfaces
            .iter()
            .find(|i| i.is_up && i.kind != "Loopback" && i.ipv4.is_some())
            .and_then(|i| i.ipv4.clone())
    });
    let gw_ip_s = info.connection.default_gateway_v4.clone();

    let (target_ips, prefix_cidr) = parse_lan_scan_targets(subnet_override, self_ip_s.as_deref());
    let target_set: HashSet<Ipv4Addr> = target_ips.iter().copied().collect();

    // Initialize live atomic progress state
    LAN_SCAN_CANCEL.store(false, Ordering::Relaxed);
    LAN_SCAN_DONE.store(0, Ordering::Relaxed);
    LAN_SCAN_TOTAL.store(target_ips.len() as u32, Ordering::Relaxed);
    LAN_SCAN_FOUND.store(0, Ordering::Relaxed);
    LAN_SCAN_RUNNING.store(true, Ordering::Relaxed);
    set_lan_progress_text(Some(&format!("Sweeping {prefix_cidr}")), Some(""));

    // Read OS ARP table before & after probe
    let mut arp_map = read_arp_table();

    // Fast 2-phase concurrent TCP sweep across target_ips (32-48 worker threads):
    // Phase 1 probes 3 core ports (80, 443, 62078) at 110ms -> ~2.6s worst-case full /24!
    // Phase 2 fingerprints service ports only on hosts that responded (Open or RST).
    let fast_ports: &[u16] = &[80, 443, 62078];
    let extra_ports: &[u16] = &[22, 53, 445, 548, 8008, 8009, 9100];
    let found: Arc<Mutex<HashMap<Ipv4Addr, (f64, Vec<u16>)>>> = Arc::new(Mutex::new(HashMap::new()));
    let mut handles = Vec::new();
    let worker_count = if target_ips.len() > 260 { 48 } else { 32 };
    let chunk_size = (target_ips.len() / worker_count).max(1);
    for chunk in target_ips.chunks(chunk_size) {
        let ips: Vec<Ipv4Addr> = chunk.to_vec();
        let found_cl = Arc::clone(&found);
        handles.push(thread::spawn(move || {
            let fast_to = Duration::from_millis(110);
            let extra_to = Duration::from_millis(85);
            for ip in ips {
                if LAN_SCAN_CANCEL.load(Ordering::Relaxed) {
                    break;
                }
                set_lan_progress_text(None, Some(&ip.to_string()));
                let mut open = Vec::new();
                let mut best_ms: Option<f64> = None;
                let mut alive = false;
                for &port in fast_ports {
                    if LAN_SCAN_CANCEL.load(Ordering::Relaxed) {
                        break;
                    }
                    let start = Instant::now();
                    match TcpStream::connect_timeout(&SocketAddr::new(IpAddr::V4(ip), port), fast_to) {
                        Ok(_) => {
                            let ms = start.elapsed().as_secs_f64() * 1000.0;
                            best_ms = Some(best_ms.map_or(ms, |b| b.min(ms)));
                            open.push(port);
                            alive = true;
                        }
                        Err(e) => {
                            // ECONNREFUSED means the host is actively UP and sent TCP RST!
                            if e.kind() == std::io::ErrorKind::ConnectionRefused {
                                let ms = start.elapsed().as_secs_f64() * 1000.0;
                                best_ms = Some(best_ms.map_or(ms, |b| b.min(ms)));
                                alive = true;
                                break;
                            }
                        }
                    }
                }
                if alive && !LAN_SCAN_CANCEL.load(Ordering::Relaxed) {
                    for &port in extra_ports {
                        if open.len() >= 4 || LAN_SCAN_CANCEL.load(Ordering::Relaxed) {
                            break;
                        }
                        let start = Instant::now();
                        if TcpStream::connect_timeout(&SocketAddr::new(IpAddr::V4(ip), port), extra_to).is_ok() {
                            let ms = start.elapsed().as_secs_f64() * 1000.0;
                            best_ms = Some(best_ms.map_or(ms, |b| b.min(ms)));
                            open.push(port);
                        }
                    }
                    if let Ok(mut g) = found_cl.lock() {
                        g.insert(ip, (best_ms.unwrap_or(1.0), open));
                    }
                    LAN_SCAN_FOUND.fetch_add(1, Ordering::Relaxed);
                }
                LAN_SCAN_DONE.fetch_add(1, Ordering::Relaxed);
            }
        }));
    }
    for h in handles {
        let _ = h.join();
    }

    // Refresh ARP table after probes (kernel populates neighbor cache!)
    set_lan_progress_text(Some("Resolving hostnames & vendors…"), None);
    for (k, v) in read_arp_table() {
        arp_map.entry(k).or_insert(v);
    }

    let mut host_ips: HashSet<Ipv4Addr> = HashSet::new();
    let probed = found.lock().map(|g| g.clone()).unwrap_or_default();
    for &ip in probed.keys() {
        host_ips.insert(ip);
    }
    for ip_s in arp_map.keys() {
        if let Ok(v4) = ip_s.parse::<Ipv4Addr>() {
            if target_set.contains(&v4) {
                host_ips.insert(v4);
            }
        }
    }
    if let Some(ref s) = self_ip_s {
        if let Ok(v4) = s.parse::<Ipv4Addr>() {
            if target_set.contains(&v4) {
                host_ips.insert(v4);
            }
        }
    }
    if let Some(ref g) = gw_ip_s {
        if let Ok(v4) = g.parse::<Ipv4Addr>() {
            if target_set.contains(&v4) {
                host_ips.insert(v4);
            }
        }
    }

    let mut sorted_ips: Vec<Ipv4Addr> = host_ips.into_iter().collect();
    sorted_ips.sort();
    LAN_SCAN_FOUND.store(sorted_ips.len() as u32, Ordering::Relaxed);

    // Parallel reverse DNS lookup so dead PTRs never stall sequentially
    let dns_map: Arc<Mutex<HashMap<Ipv4Addr, Option<String>>>> = Arc::new(Mutex::new(HashMap::new()));
    if !LAN_SCAN_CANCEL.load(Ordering::Relaxed) && !sorted_ips.is_empty() {
        let mut rdns_handles = Vec::new();
        let rdns_chunk = (sorted_ips.len() / 12).max(1);
        for ch in sorted_ips.chunks(rdns_chunk) {
            let batch = ch.to_vec();
            let dm = Arc::clone(&dns_map);
            rdns_handles.push(thread::spawn(move || {
                for ip in batch {
                    if LAN_SCAN_CANCEL.load(Ordering::Relaxed) {
                        break;
                    }
                    let h = reverse_dns_lookup(IpAddr::V4(ip));
                    if let Ok(mut g) = dm.lock() {
                        g.insert(ip, h);
                    }
                }
            }));
        }
        for h in rdns_handles {
            let _ = h.join();
        }
    }
    let resolved_names = dns_map.lock().map(|g| g.clone()).unwrap_or_default();

    let mut hosts = Vec::with_capacity(sorted_ips.len());
    for ip in sorted_ips {
        let ip_s = ip.to_string();
        let is_self = self_ip_s.as_deref() == Some(ip_s.as_str());
        let is_gateway = gw_ip_s.as_deref() == Some(ip_s.as_str());
        let mac = if is_self {
            info.interfaces.iter().find(|i| i.ipv4.as_deref() == Some(ip_s.as_str())).and_then(|i| i.mac.clone())
        } else if is_gateway {
            arp_map.get(&ip_s).cloned().or_else(|| info.wifi.bssid.clone())
        } else {
            arp_map.get(&ip_s).cloned()
        };
        let vendor = mac.as_deref().and_then(|m| {
            let lk = lookup_mac(m);
            if lk.vendor != "Unknown Vendor" { Some(lk.vendor) } else { None }
        });
        let (latency_ms, open_ports) = probed
            .get(&ip)
            .map(|(ms, p)| (Some((*ms * 10.0).round() / 10.0), p.clone()))
            .unwrap_or((if is_self { Some(0.1) } else { None }, Vec::new()));
        let hostname = resolved_names.get(&ip).cloned().flatten();

        let has_web = open_ports.iter().any(|&p| matches!(p, 80 | 443 | 8080 | 8443 | 5000));
        let has_bonjour = open_ports.iter().any(|&p| matches!(p, 548 | 5353 | 7000 | 62078))
            || hostname.as_deref().map(|h| h.ends_with(".local")).unwrap_or(false);

        hosts.push(LanHost {
            ip: ip_s,
            hostname,
            mac,
            vendor,
            latency_ms,
            open_ports,
            is_gateway,
            is_self,
            has_web,
            has_bonjour,
        });
    }

    LAN_SCAN_DONE.store(254, Ordering::Relaxed);
    LAN_SCAN_RUNNING.store(false, Ordering::Relaxed);

    LanScanResult {
        subnet_cidr: prefix_cidr,
        scan_ms: t0.elapsed().as_millis() as u64,
        hosts,
    }
}

fn read_arp_table() -> HashMap<String, String> {
    #[allow(unused_mut)]
    let mut map = HashMap::new();
    #[cfg(any(target_os = "linux", target_os = "android"))]
    if let Ok(raw) = std::fs::read_to_string("/proc/net/arp") {
        for line in raw.lines().skip(1) {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() >= 4 && cols[3] != "00:00:00:00:00:00" && cols[3].contains(':') {
                map.insert(cols[0].to_string(), cols[3].to_lowercase());
            }
        }
    }
    #[cfg(target_os = "macos")]
    if let Ok(out) = std::process::Command::new("arp").args(["-an"]).output() {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            if let (Some(l), Some(r)) = (line.find('('), line.find(')')) {
                let ip = &line[l + 1..r];
                if let Some(at) = line.find(" at ") {
                    let mac_raw = line[at + 4..].split_whitespace().next().unwrap_or("");
                    if mac_raw.contains(':') && !mac_raw.contains("incomplete") {
                        // Pad single hex digits like 0:1:a -> 00:01:0a
                        let norm = mac_raw
                            .split(':')
                            .map(|p| format!("{:02x}", u8::from_str_radix(p, 16).unwrap_or(0)))
                            .collect::<Vec<_>>()
                            .join(":");
                        if norm != "ff:ff:ff:ff:ff:ff" && norm != "00:00:00:00:00:00" {
                            map.insert(ip.to_string(), norm);
                        }
                    }
                }
            }
        }
    }
    #[cfg(target_os = "windows")]
    if let Ok(out) = std::process::Command::new("arp").arg("-a").output() {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() >= 2 && cols[0].parse::<Ipv4Addr>().is_ok() && cols[1].contains('-') {
                let mac = cols[1].replace('-', ":").to_lowercase();
                if mac != "ff:ff:ff:ff:ff:ff" {
                    map.insert(cols[0].to_string(), mac);
                }
            }
        }
    }
    map
}

#[cfg(unix)]
fn reverse_dns_lookup(ip: IpAddr) -> Option<String> {
    let IpAddr::V4(v4) = ip else { return None };
    let mut sin: libc::sockaddr_in = unsafe { std::mem::zeroed() };
    sin.sin_family = libc::AF_INET as _;
    sin.sin_addr.s_addr = u32::from(v4).to_be();
    let mut host = [0 as libc::c_char; 256];
    let rc = unsafe {
        libc::getnameinfo(
            &sin as *const libc::sockaddr_in as *const libc::sockaddr,
            std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t,
            host.as_mut_ptr(),
            host.len() as _,
            std::ptr::null_mut(),
            0,
            libc::NI_NAMEREQD,
        )
    };
    if rc == 0 {
        let s = unsafe { std::ffi::CStr::from_ptr(host.as_ptr()) }
            .to_string_lossy()
            .into_owned();
        if !s.is_empty() && s != v4.to_string() {
            return Some(s);
        }
    }
    None
}

#[cfg(not(unix))]
fn reverse_dns_lookup(_ip: IpAddr) -> Option<String> {
    None
}

// --- Bonjour / mDNS Service Discovery (Pure Rust UDP 224.0.0.251:5353) ---

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BonjourHostDetail {
    pub ip: String,
    #[serde(default)]
    pub hostname: Option<String>,
    #[serde(default)]
    pub mac: Option<String>,
    #[serde(default)]
    pub vendor: Option<String>,
    #[serde(default)]
    pub port: Option<u16>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BonjourService {
    pub service_type: String,
    pub description: String,
    pub instances: Vec<String>,
    pub host_ips: Vec<String>,
    #[serde(default)]
    pub hosts: Vec<BonjourHostDetail>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BonjourScanResult {
    pub scan_ms: u64,
    pub services: Vec<BonjourService>,
}

fn describe_bonjour_service(stype: &str) -> &'static str {
    let s = stype.trim_end_matches(".local.").trim_end_matches('.');
    match s {
        "_adisk._tcp" => "Automatic Disk Discovery (Time Machine)",
        "_airplay._tcp" => "Protocol for streaming of audio/video content",
        "_raop._tcp" => "AirPlay Remote Audio Output Protocol",
        "_amzn-alexa._tcp" => "Amazon Alexa Device Discovery",
        "_androidtvremote2._tcp" => "Android TV / Google TV Remote Control",
        "_asquic._udp" => "Apple QUIC / Continuity Transport",
        "_bond._tcp" => "Bond Smart Home RF/IR Bridge",
        "_companion-link._tcp" => "Apple Companion Link (Continuity / Handoff)",
        "_device-info._tcp" => "Device Info (Model & Hardware Metadata)",
        "_display._tcp" => "Wireless Display / Sidecar",
        "_dns-sd._udp" => "DNS Service Discovery",
        "_googlecast._tcp" => "Google Cast / Chromecast",
        "_hap._tcp" => "Apple HomeKit Accessory Protocol",
        "_homekit._tcp" => "Apple HomeKit",
        "_http._tcp" => "World Wide Web HTTP Server",
        "_https._tcp" => "World Wide Web HTTPS Server",
        "_ipp._tcp" | "_ipps._tcp" => "Internet Printing Protocol (AirPrint)",
        "_matter._tcp" | "_matterc._udp" => "Matter Smart Home Protocol",
        "_rdlink._tcp" => "Apple Remote Device Link",
        "_rfb._tcp" => "VNC / Remote Framebuffer Screen Sharing",
        "_sftp-ssh._tcp" => "Secure File Transfer over SSH",
        "_sleep-proxy._udp" => "Bonjour Sleep Proxy Server",
        "_smb._tcp" => "SMB / CIFS Network File Sharing",
        "_sonos._tcp" => "Sonos Wireless Audio",
        "_spotify-connect._tcp" => "Spotify Connect Receiver",
        "_ssh._tcp" => "Secure Shell (SSH) Remote Login",
        "_workstation._tcp" => "Workstation / Host Presence",
        _ => "mDNS / DNS-SD Service",
    }
}

/// Discovers local Bonjour / mDNS services on the LAN via pure-Rust multicast DNS.
pub fn discover_bonjour_services(timeout_ms: u64) -> BonjourScanResult {
    let t0 = Instant::now();
    let mut svc_map: BTreeMap<String, (Vec<String>, Vec<String>)> = BTreeMap::new();
    let mut mdns_ip_hosts: HashMap<String, String> = HashMap::new();
    let mut svc_ip_ports: HashMap<(String, String), u16> = HashMap::new();

    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        let _ = sock.set_read_timeout(Some(Duration::from_millis(250)));
        let _ = sock.set_multicast_ttl_v4(255);
        // Pin multicast egress to the active Wi-Fi/LAN IPv4 so iOS doesn't route mDNS over Cellular!
        if let Some(ip4) = collect_network_info().wifi.ipv4.and_then(|s| s.parse::<Ipv4Addr>().ok()) {
            let _ = sock.join_multicast_v4(&Ipv4Addr::new(224, 0, 0, 251), &ip4);
            #[cfg(unix)]
            unsafe {
                use std::os::unix::io::AsRawFd;
                let addr = libc::in_addr { s_addr: u32::from(ip4).to_be() };
                libc::setsockopt(
                    sock.as_raw_fd(),
                    libc::IPPROTO_IP,
                    libc::IP_MULTICAST_IF,
                    &addr as *const _ as *const libc::c_void,
                    std::mem::size_of::<libc::in_addr>() as libc::socklen_t,
                );
            }
        }
        let mdns_dest: SocketAddr = "224.0.0.251:5353".parse().unwrap();

        let queries = [
            "_services._dns-sd._udp.local",
            "_airplay._tcp.local",
            "_raop._tcp.local",
            "_adisk._tcp.local",
            "_companion-link._tcp.local",
            "_device-info._tcp.local",
            "_googlecast._tcp.local",
            "_hap._tcp.local",
            "_smb._tcp.local",
            "_ssh._tcp.local",
            "_http._tcp.local",
            "_ipp._tcp.local",
            "_androidtvremote2._tcp.local",
            "_matter._tcp.local",
        ];

        for (qi, qname) in queries.iter().enumerate() {
            let pkt = build_dns_query(qi as u16 + 1, qname, 12 /* PTR */, false);
            let _ = sock.send_to(&pkt, mdns_dest);
        }

        let deadline = Instant::now() + Duration::from_millis(timeout_ms.clamp(600, 3500));
        let mut buf = [0u8; 4096];
        while Instant::now() < deadline {
            match sock.recv_from(&mut buf) {
                Ok((n, src)) if n > 12 => {
                    let src_ip = src.ip().to_string();
                    let recs = parse_dns_response(&buf[..n]);
                    for r in recs {
                        if r.rtype == "A" && r.value.parse::<Ipv4Addr>().is_ok() {
                            let h = r.name.trim_end_matches('.').to_string();
                            if !h.is_empty() {
                                mdns_ip_hosts.entry(r.value.clone()).or_insert(h);
                            }
                        } else if r.rtype == "SRV" {
                            // Format from parse_dns_response: "prio weight port target"
                            let parts: Vec<&str> = r.value.split_whitespace().collect();
                            if parts.len() >= 4 {
                                let port = parts[2].parse::<u16>().ok();
                                let tgt = parts[3].trim_end_matches('.').to_string();
                                if !tgt.is_empty() {
                                    mdns_ip_hosts.entry(src_ip.clone()).or_insert(tgt);
                                }
                                if let Some(p) = port {
                                    if let Some(pos) = r.name.find("._tcp").or_else(|| r.name.find("._udp")) {
                                        let prefix = &r.name[..pos];
                                        if let Some(dot) = prefix.rfind('.') {
                                            let st = format!("{}.", &r.name[dot + 1..].trim_end_matches('.').trim_end_matches(".local"));
                                            svc_ip_ports.insert((st, src_ip.clone()), p);
                                        }
                                    }
                                }
                            }
                        } else if r.rtype == "PTR" {
                            let val = r.value.trim_end_matches('.');
                            if r.name.starts_with("_services._dns-sd._udp") {
                                let clean = val.strip_suffix(".local").unwrap_or(val).to_string() + ".";
                                let entry = svc_map.entry(clean).or_default();
                                if !entry.1.contains(&src_ip) {
                                    entry.1.push(src_ip.clone());
                                }
                            } else if r.name.contains("._tcp") || r.name.contains("._udp") {
                                let st = r.name.trim_end_matches('.');
                                let clean_st = st.strip_suffix(".local").unwrap_or(st).to_string() + ".";
                                let inst = val
                                    .strip_suffix(&format!(".{st}"))
                                    .unwrap_or(val)
                                    .to_string();
                                let entry = svc_map.entry(clean_st).or_default();
                                if !inst.is_empty() && !entry.0.contains(&inst) {
                                    entry.0.push(inst);
                                }
                                if !entry.1.contains(&src_ip) {
                                    entry.1.push(src_ip.clone());
                                }
                            }
                        }
                    }
                }
                _ => continue,
            }
        }
    }

    // Collect all unique responder IPs and enrich in parallel with rDNS + ARP MAC + OUI Vendor!
    let mut unique_ips: Vec<String> = Vec::new();
    let mut seen_ips: HashSet<String> = HashSet::new();
    for (_, (_, ips)) in &svc_map {
        for ip in ips {
            if seen_ips.insert(ip.clone()) {
                unique_ips.push(ip.clone());
            }
        }
    }

    let arp_map = read_arp_table();
    let info = collect_network_info();
    let self_ip = info.wifi.ipv4.clone();
    let gw_ip = info.connection.default_gateway_v4.clone();

    let rdns_map: Arc<Mutex<HashMap<String, Option<String>>>> = Arc::new(Mutex::new(HashMap::new()));
    let mut rdns_handles = Vec::new();
    for ip_s in unique_ips {
        let rm = Arc::clone(&rdns_map);
        rdns_handles.push(thread::spawn(move || {
            let h = ip_s.parse::<IpAddr>().ok().and_then(reverse_dns_lookup);
            if let Ok(mut g) = rm.lock() {
                g.insert(ip_s, h);
            }
        }));
    }
    for h in rdns_handles {
        let _ = h.join();
    }
    let resolved_rdns = rdns_map.lock().map(|g| g.clone()).unwrap_or_default();

    let services = svc_map
        .into_iter()
        .map(|(stype, (instances, host_ips))| {
            let desc = describe_bonjour_service(&stype).to_string();
            let hosts: Vec<BonjourHostDetail> = host_ips
                .iter()
                .map(|ip_s| {
                    let hostname = resolved_rdns
                        .get(ip_s)
                        .cloned()
                        .flatten()
                        .or_else(|| mdns_ip_hosts.get(ip_s).cloned());
                    let mac = if self_ip.as_deref() == Some(ip_s.as_str()) {
                        info.interfaces
                            .iter()
                            .find(|i| i.ipv4.as_deref() == Some(ip_s.as_str()))
                            .and_then(|i| i.mac.clone())
                    } else if gw_ip.as_deref() == Some(ip_s.as_str()) {
                        arp_map.get(ip_s).cloned().or_else(|| info.wifi.bssid.clone())
                    } else {
                        arp_map.get(ip_s).cloned()
                    };
                    let vendor = mac.as_deref().and_then(|m| {
                        let lk = lookup_mac(m);
                        if lk.vendor != "Unknown Vendor" {
                            Some(lk.vendor)
                        } else {
                            None
                        }
                    });
                    let port = svc_ip_ports.get(&(stype.clone(), ip_s.clone())).copied();
                    BonjourHostDetail {
                        ip: ip_s.clone(),
                        hostname,
                        mac,
                        vendor,
                        port,
                    }
                })
                .collect();
            BonjourService {
                service_type: stype,
                description: desc,
                instances,
                host_ips,
                hosts,
            }
        })
        .collect();

    BonjourScanResult {
        scan_ms: t0.elapsed().as_millis() as u64,
        services,
    }
}

// --- UPnP / SSDP Device Discovery (Pure Rust UDP 239.255.255.250:1900 + XML) ---

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpnpDevice {
    pub ip: String,
    pub friendly_name: String,
    pub device_type: Option<String>,
    pub manufacturer: Option<String>,
    pub manufacturer_url: Option<String>,
    pub model_description: Option<String>,
    pub model_name: Option<String>,
    pub model_number: Option<String>,
    pub serial_number: Option<String>,
    pub udn: Option<String>,
    pub location_url: String,
    pub server: Option<String>,
    pub services: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpnpScanResult {
    pub scan_ms: u64,
    pub devices: Vec<UpnpDevice>,
}

fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let s = xml.find(&open)? + open.len();
    let e = xml[s..].find(&close)?;
    let val = xml[s..s + e].trim();
    if val.is_empty() {
        None
    } else {
        Some(val.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">"))
    }
}

fn extract_all_xml_tags(xml: &str, tag: &str) -> Vec<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(pos) = rest.find(&open) {
        let after = &rest[pos + open.len()..];
        let Some(end) = after.find(&close) else { break };
        let val = after[..end].trim().to_string();
        if !val.is_empty() && !out.contains(&val) {
            out.push(val);
        }
        rest = &after[end + close.len()..];
    }
    out
}

fn fetch_http_url_plain(url: &str) -> Option<String> {
    let rest = url.strip_prefix("http://")?;
    let (host_port, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().unwrap_or(80)),
        None => (host_port, 80),
    };
    http_get_plain_body(host, port, path, false)
}

/// Discovers UPnP / SSDP devices on the LAN and parses their XML device descriptors.
/// Uses BOTH multicast SSDP (239.255.255.250:1900 pinned to physical Wi-Fi/LAN) AND
/// unicast SSDP M-SEARCH across the local subnet + direct UPnP XML descriptor probing
/// so discovery works reliably on iOS (where raw multicast is kernel-restricted without
/// Apple's special multicast entitlement) and even while a VPN tunnel is active!
pub fn discover_upnp_devices(timeout_ms: u64) -> UpnpScanResult {
    let t0 = Instant::now();
    let mut locs: BTreeMap<String, (String, Option<String>)> = BTreeMap::new(); // location -> (ip, server)
    let net_info = collect_network_info();
    let wifi_ip4 = net_info.wifi.ipv4.as_deref().and_then(|s| s.parse::<Ipv4Addr>().ok());
    let gw_ip4 = net_info.connection.default_gateway_v4.as_deref().and_then(|s| s.parse::<Ipv4Addr>().ok());

    let bind_addr = wifi_ip4
        .map(|ip| format!("{ip}:0"))
        .unwrap_or_else(|| "0.0.0.0:0".to_string());
    let sock_opt = UdpSocket::bind(&bind_addr).or_else(|_| UdpSocket::bind("0.0.0.0:0"));

    if let Ok(sock) = sock_opt {
        let _ = sock.set_read_timeout(Some(Duration::from_millis(200)));
        let _ = sock.set_multicast_ttl_v4(4);
        let _ = sock.set_broadcast(true);
        // Pin SSDP multicast egress to the physical Wi-Fi/LAN IPv4 (critical on iOS dual-SIM & VPN!)
        #[cfg(unix)]
        if let Some(ip4) = wifi_ip4 {
            unsafe {
                use std::os::unix::io::AsRawFd;
                let addr = libc::in_addr { s_addr: u32::from(ip4).to_be() };
                libc::setsockopt(
                    sock.as_raw_fd(),
                    libc::IPPROTO_IP,
                    libc::IP_MULTICAST_IF,
                    &addr as *const _ as *const libc::c_void,
                    std::mem::size_of::<libc::in_addr>() as libc::socklen_t,
                );
            }
        }
        let ssdp_dest: SocketAddr = "239.255.255.250:1900".parse().unwrap();
        let req = concat!(
            "M-SEARCH * HTTP/1.1\r\n",
            "HOST: 239.255.255.250:1900\r\n",
            "MAN: \"ssdp:discover\"\r\n",
            "MX: 2\r\n",
            "ST: ssdp:all\r\n",
            "\r\n"
        );
        let _ = sock.send_to(req.as_bytes(), ssdp_dest);
        let req2 = concat!(
            "M-SEARCH * HTTP/1.1\r\n",
            "HOST: 239.255.255.250:1900\r\n",
            "MAN: \"ssdp:discover\"\r\n",
            "MX: 2\r\n",
            "ST: upnp:rootdevice\r\n",
            "\r\n"
        );
        let _ = sock.send_to(req2.as_bytes(), ssdp_dest);

        // Unicast SSDP M-SEARCH to gateway & local /24 hosts (works on iOS without multicast entitlement!)
        if let Some(base_ip) = wifi_ip4.or(gw_ip4) {
            let octs = base_ip.octets();
            if let Some(gw) = gw_ip4 {
                let u_req = format!(
                    "M-SEARCH * HTTP/1.1\r\nHOST: {gw}:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 1\r\nST: upnp:rootdevice\r\n\r\n"
                );
                let _ = sock.send_to(u_req.as_bytes(), SocketAddr::from((gw, 1900)));
            }
            for last in 1u8..=254u8 {
                if last == octs[3] {
                    continue;
                }
                let target = Ipv4Addr::new(octs[0], octs[1], octs[2], last);
                let _ = sock.send_to(req2.as_bytes(), SocketAddr::from((target, 1900)));
            }
            // Also try subnet directed broadcast
            let bcast = Ipv4Addr::new(octs[0], octs[1], octs[2], 255);
            let _ = sock.send_to(req2.as_bytes(), SocketAddr::from((bcast, 1900)));
        }

        let deadline = Instant::now() + Duration::from_millis(timeout_ms.clamp(800, 3000));
        let mut buf = [0u8; 4096];
        while Instant::now() < deadline {
            match sock.recv_from(&mut buf) {
                Ok((n, src)) => {
                    let text = String::from_utf8_lossy(&buf[..n]);
                    let mut location = None;
                    let mut server = None;
                    for line in text.lines() {
                        if let Some((k, v)) = line.split_once(':') {
                            let kl = k.trim().to_ascii_lowercase();
                            if kl == "location" {
                                location = Some(v.trim().to_string());
                            } else if kl == "server" {
                                server = Some(v.trim().to_string());
                            }
                        }
                    }
                    if let Some(loc) = location {
                        locs.entry(loc).or_insert((src.ip().to_string(), server));
                    }
                }
                _ => continue,
            }
        }
    }

    // Fallback direct HTTP UPnP XML probe on gateway + ARP neighbors (catches Chromecast, Sonos, Hue, routers when UDP 1900 is filtered)
    if locs.len() < 2 {
        let mut probe_ips: Vec<String> = Vec::new();
        if let Some(gw) = gw_ip4 {
            probe_ips.push(gw.to_string());
        }
        for (ip, _) in read_arp_table() {
            if !probe_ips.contains(&ip) && probe_ips.len() < 16 {
                probe_ips.push(ip);
            }
        }
        let found_locs: Arc<Mutex<Vec<(String, String)>>> = Arc::new(Mutex::new(Vec::new()));
        let mut phandles = Vec::new();
        let candidates: &[(u16, &str)] = &[
            (1400, "/xml/device_description.xml"), // Sonos
            (8008, "/ssdp/device-desc.xml"),       // Chromecast / Google TV
            (49152, "/rootDesc.xml"),              // MiniUPnP / Routers
            (5000, "/rootDesc.xml"),               // Synology / MiniUPnP
            (80, "/description.xml"),              // Philips Hue / Smart Bridges
            (8200, "/rootDesc.xml"),               // MiniDLNA
        ];
        for ip in probe_ips {
            let fl = Arc::clone(&found_locs);
            phandles.push(thread::spawn(move || {
                let Ok(ip_addr) = ip.parse::<IpAddr>() else { return };
                for &(port, path) in candidates {
                    if TcpStream::connect_timeout(&SocketAddr::new(ip_addr, port), Duration::from_millis(180)).is_ok() {
                        if let Some(body) = http_get_plain_body(&ip, port, path, false) {
                            if body.contains("<friendlyName>") || body.contains("<deviceType>") {
                                let url = format!("http://{ip}:{port}{path}");
                                if let Ok(mut g) = fl.lock() {
                                    g.push((url, ip.clone()));
                                }
                                break;
                            }
                        }
                    }
                }
            }));
        }
        for h in phandles {
            let _ = h.join();
        }
        if let Ok(g) = found_locs.lock() {
            for (url, ip) in g.iter() {
                locs.entry(url.clone()).or_insert((ip.clone(), Some("HTTP UPnP Probe".into())));
            }
        };
    }

    // Fetch each unique LOCATION XML concurrently
    let devices: Arc<Mutex<Vec<UpnpDevice>>> = Arc::new(Mutex::new(Vec::new()));
    let mut handles = Vec::new();
    for (loc, (ip, server)) in locs.into_iter().take(24) {
        let dev_cl = Arc::clone(&devices);
        handles.push(thread::spawn(move || {
            let xml = fetch_http_url_plain(&loc).unwrap_or_default();
            let friendly = extract_xml_tag(&xml, "friendlyName")
                .or_else(|| extract_xml_tag(&xml, "modelName"))
                .unwrap_or_else(|| format!("UPnP Device ({ip})"));
            let dev = UpnpDevice {
                ip,
                friendly_name: friendly,
                device_type: extract_xml_tag(&xml, "deviceType"),
                manufacturer: extract_xml_tag(&xml, "manufacturer"),
                manufacturer_url: extract_xml_tag(&xml, "manufacturerURL"),
                model_description: extract_xml_tag(&xml, "modelDescription"),
                model_name: extract_xml_tag(&xml, "modelName"),
                model_number: extract_xml_tag(&xml, "modelNumber"),
                serial_number: extract_xml_tag(&xml, "serialNumber"),
                udn: extract_xml_tag(&xml, "UDN"),
                location_url: loc,
                server,
                services: extract_all_xml_tags(&xml, "serviceType"),
            };
            if let Ok(mut g) = dev_cl.lock() {
                g.push(dev);
            }
        }));
    }
    for h in handles {
        let _ = h.join();
    }

    let mut out = devices.lock().map(|g| g.clone()).unwrap_or_default();
    out.sort_by(|a, b| a.ip.cmp(&b.ip).then(a.friendly_name.cmp(&b.friendly_name)));
    // Deduplicate identical UDN
    let mut seen_udn = HashSet::new();
    out.retain(|d| match d.udn {
        Some(ref u) => seen_udn.insert(u.clone()),
        None => true,
    });

    UpnpScanResult {
        scan_ms: t0.elapsed().as_millis() as u64,
        devices: out,
    }
}

// ============================================================================
// 5. Diagnostic Tools: Ping, Pure-Rust DNS, Port Scan, WHOIS, Traceroute, Speed
// ============================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PingSample {
    pub seq: u32,
    pub latency_ms: Option<f64>,
    #[serde(default)]
    pub ttl: Option<u8>,
    #[serde(default)]
    pub bytes: u16,
    #[serde(default)]
    pub status: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PingToolResult {
    pub host: String,
    pub resolved_ip: Option<String>,
    #[serde(default)]
    pub hostname: Option<String>,
    pub sent: usize,
    pub received: usize,
    pub loss_pct: f64,
    pub min_ms: Option<f64>,
    pub avg_ms: Option<f64>,
    pub max_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    #[serde(default)]
    pub median_ms: Option<f64>,
    #[serde(default)]
    pub p95_ms: Option<f64>,
    #[serde(default)]
    pub stddev_ms: Option<f64>,
    #[serde(default)]
    pub last_ttl: Option<u8>,
    #[serde(default)]
    pub protocol: String,
    #[serde(default)]
    pub payload_bytes: u16,
    #[serde(default)]
    pub dont_fragment: bool,
    #[serde(default)]
    pub quality_grade: String,
    pub samples_ms: Vec<f64>,
    #[serde(default)]
    pub packets: Vec<PingSample>,
    pub method: String,
    #[serde(default)]
    pub running: bool,
    #[serde(default)]
    pub cancelled: bool,
}

static PING_RUNNING: AtomicBool = AtomicBool::new(false);
static PING_CANCEL: AtomicBool = AtomicBool::new(false);
static PING_LIVE_STATE: OnceLock<Mutex<PingToolResult>> = OnceLock::new();

pub fn get_ping_progress() -> PingToolResult {
    PING_LIVE_STATE
        .get_or_init(|| Mutex::new(PingToolResult::default()))
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

pub fn cancel_ping_tool() {
    PING_CANCEL.store(true, Ordering::Relaxed);
}

#[allow(dead_code)]
fn icmp_checksum(data: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let mut i = 0;
    while i + 1 < data.len() {
        sum += u16::from_be_bytes([data[i], data[i + 1]]) as u32;
        i += 2;
    }
    if i < data.len() {
        sum += (data[i] as u32) << 8;
    }
    while (sum >> 16) != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    !(sum as u16)
}

/// Unprivileged SOCK_DGRAM ICMP Echo on Apple Darwin (iOS/iPadOS/tvOS/visionOS/macOS).
#[cfg(any(target_os = "macos", target_os = "ios", target_os = "tvos", target_os = "visionos", target_os = "watchos"))]
fn probe_icmp_dgram_darwin(ip: Ipv4Addr, seq: u16, payload_bytes: u16, df: bool) -> Option<(f64, Option<u8>, u16)> {
    unsafe {
        let fd = libc::socket(libc::AF_INET, libc::SOCK_DGRAM, libc::IPPROTO_ICMP);
        if fd < 0 {
            return None;
        }
        let tv = libc::timeval { tv_sec: 1, tv_usec: 200_000 };
        libc::setsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_RCVTIMEO,
            (&tv as *const libc::timeval).cast(),
            std::mem::size_of::<libc::timeval>() as libc::socklen_t,
        );
        if df {
            let one: libc::c_int = 1;
            const IP_DONTFRAG: libc::c_int = 28;
            libc::setsockopt(
                fd,
                libc::IPPROTO_IP,
                IP_DONTFRAG,
                (&one as *const libc::c_int).cast(),
                std::mem::size_of::<libc::c_int>() as libc::socklen_t,
            );
        }
        let plen = (payload_bytes as usize).clamp(8, 1472);
        let mut pkt = vec![0u8; 8 + plen];
        pkt[0] = 8; // Echo Request
        pkt[1] = 0;
        let ident = (std::process::id() as u16) ^ 0x5A3C;
        pkt[4..6].copy_from_slice(&ident.to_be_bytes());
        pkt[6..8].copy_from_slice(&seq.to_be_bytes());
        for (idx, b) in pkt[8..].iter_mut().enumerate() {
            *b = (idx & 0xFF) as u8;
        }
        let csum = icmp_checksum(&pkt);
        pkt[2..4].copy_from_slice(&csum.to_be_bytes());

        let mut sa: libc::sockaddr_in = std::mem::zeroed();
        sa.sin_len = std::mem::size_of::<libc::sockaddr_in>() as u8;
        sa.sin_family = libc::AF_INET as _;
        sa.sin_addr = libc::in_addr { s_addr: u32::from_ne_bytes(ip.octets()) };

        let t0 = Instant::now();
        let sent = libc::sendto(
            fd,
            pkt.as_ptr().cast(),
            pkt.len(),
            0,
            (&sa as *const libc::sockaddr_in).cast(),
            std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t,
        );
        if sent < 0 {
            libc::close(fd);
            return None;
        }
        let mut rbuf = [0u8; 2048];
        let mut from: libc::sockaddr_in = std::mem::zeroed();
        let mut from_len = std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t;
        let n = libc::recvfrom(
            fd,
            rbuf.as_mut_ptr().cast(),
            rbuf.len(),
            0,
            (&mut from as *mut libc::sockaddr_in).cast(),
            &mut from_len,
        );
        let ms = (t0.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0;
        libc::close(fd);
        if n >= 8 {
            // Darwin SOCK_DGRAM ICMP includes the 20-byte IP header in recvfrom
            let ttl = if n >= 28 && (rbuf[0] >> 4) == 4 { Some(rbuf[8]) } else { None };
            let ihl = if n >= 20 && (rbuf[0] >> 4) == 4 { ((rbuf[0] & 0x0F) as usize) * 4 } else { 0 };
            let rx_bytes = (n as usize).saturating_sub(ihl).min(65535) as u16;
            Some((ms, ttl, rx_bytes.max(8)))
        } else {
            None
        }
    }
}

#[cfg(any(target_os = "android", target_os = "linux", target_os = "macos"))]
fn probe_icmp_cli(ip_s: &str, payload_bytes: u16, df: bool) -> Option<(f64, Option<u8>, u16)> {
    let bin = if cfg!(target_os = "android") { "/system/bin/ping" } else { "ping" };
    let sz = payload_bytes.clamp(8, 1472).to_string();
    let mut cmd = std::process::Command::new(bin);
    cmd.args(["-n", "-c", "1", "-s", &sz]);
    if cfg!(target_os = "macos") {
        cmd.args(["-W", "1200"]);
        if df {
            cmd.arg("-D");
        }
    } else {
        cmd.args(["-W", "1"]);
        if df {
            cmd.args(["-M", "do"]);
        }
    }
    cmd.arg(ip_s);
    let t0 = Instant::now();
    let out = cmd.output().ok()?;
    let elapsed = (t0.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0;
    let txt = String::from_utf8_lossy(&out.stdout);
    for line in txt.lines() {
        let low = line.to_ascii_lowercase();
        if low.contains("bytes from ") {
            let bytes = line
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(payload_bytes + 8);
            let ttl = low.find("ttl=").and_then(|i| {
                line[i + 4..]
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse::<u8>().ok())
            });
            let ms = low
                .find("time=")
                .and_then(|i| {
                    line[i + 5..]
                        .split_whitespace()
                        .next()
                        .and_then(|s| s.parse::<f64>().ok())
                })
                .filter(|v| v.is_finite() && *v >= 0.0 && *v <= 30_000.0)
                .unwrap_or(elapsed);
            return Some(((ms * 100.0).round() / 100.0, ttl, bytes));
        }
    }
    None
}

fn compute_ping_stats(
    host: String,
    resolved_ip: Option<String>,
    hostname: Option<String>,
    protocol: String,
    payload_bytes: u16,
    dont_fragment: bool,
    method: String,
    packets: &[PingSample],
    running: bool,
    cancelled: bool,
) -> PingToolResult {
    let sent = packets.len();
    let samples: Vec<f64> = packets.iter().filter_map(|p| p.latency_ms).collect();
    let recv = samples.len();
    let loss_pct = if sent > 0 {
        ((sent - recv) as f64 / sent as f64 * 1000.0).round() / 10.0
    } else {
        0.0
    };
    let min_ms = samples.iter().copied().reduce(f64::min);
    let max_ms = samples.iter().copied().reduce(f64::max);
    let avg_ms = if recv > 0 {
        Some((samples.iter().sum::<f64>() / recv as f64 * 100.0).round() / 100.0)
    } else {
        None
    };
    let jitter_ms = crate::network::compute_jitter_ms(&samples).map(|j| (j * 100.0).round() / 100.0);

    let (median_ms, p95_ms, stddev_ms) = if recv > 0 {
        let mut sorted = samples.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let med = if recv % 2 == 1 {
            sorted[recv / 2]
        } else {
            ((sorted[recv / 2 - 1] + sorted[recv / 2]) * 50.0).round() / 100.0
        };
        let p95_idx = ((recv as f64 * 0.95).ceil() as usize).saturating_sub(1).min(recv - 1);
        let p95 = sorted[p95_idx];
        let mean = samples.iter().sum::<f64>() / recv as f64;
        let var = samples.iter().map(|&x| (x - mean).powi(2)).sum::<f64>() / recv as f64;
        let sd = (var.sqrt() * 100.0).round() / 100.0;
        (Some(med), Some(p95), Some(sd))
    } else {
        (None, None, None)
    };

    let last_ttl = packets.iter().rev().find_map(|p| p.ttl);
    let quality_grade = if recv == 0 {
        "Loss".to_string()
    } else if loss_pct >= 10.0 || avg_ms.unwrap_or(999.0) >= 180.0 {
        "Degraded".to_string()
    } else if loss_pct >= 2.0 || avg_ms.unwrap_or(999.0) >= 90.0 || jitter_ms.unwrap_or(0.0) >= 25.0 {
        "Fair".to_string()
    } else if avg_ms.unwrap_or(999.0) >= 35.0 || jitter_ms.unwrap_or(0.0) >= 10.0 {
        "Good".to_string()
    } else {
        "Excellent".to_string()
    };

    PingToolResult {
        host,
        resolved_ip,
        hostname,
        sent,
        received: recv,
        loss_pct,
        min_ms,
        avg_ms,
        max_ms,
        jitter_ms,
        median_ms,
        p95_ms,
        stddev_ms,
        last_ttl,
        protocol,
        payload_bytes,
        dont_fragment,
        quality_grade,
        samples_ms: samples,
        packets: packets.to_vec(),
        method,
        running,
        cancelled,
    }
}

pub fn run_ping_tool(host: &str, count: usize) -> PingToolResult {
    run_ping_advanced(host, count, "ICMP", 350, 56, false, 443)
}

/// Pro-grade streaming Ping supporting ICMP, TCP (custom port), and UDP,
/// configurable interval, payload size, Don't Fragment (DF), and continuous mode (`count == 0`).
pub fn run_ping_advanced(
    host: &str,
    count: usize,
    protocol: &str,
    interval_ms: u64,
    payload_bytes: u16,
    dont_fragment: bool,
    tcp_port: u16,
) -> PingToolResult {
    let target = host.trim().to_string();
    let proto = match protocol.trim().to_ascii_uppercase().as_str() {
        "TCP" => "TCP".to_string(),
        "UDP" => "UDP".to_string(),
        _ => "ICMP".to_string(),
    };
    let max_pkts: usize = if count == 0 { 240 } else { count.clamp(1, 100) };
    let delay_ms = interval_ms.clamp(120, 3000);
    let payload = payload_bytes.clamp(8, 1472);

    PING_CANCEL.store(false, Ordering::Relaxed);
    PING_RUNNING.store(true, Ordering::Relaxed);

    if target.is_empty() {
        PING_RUNNING.store(false, Ordering::Relaxed);
        return PingToolResult { host: target, ..Default::default() };
    }

    let resolved = if let Ok(ip) = target.parse::<IpAddr>() {
        Some(ip)
    } else {
        (target.as_str(), 443u16)
            .to_socket_addrs()
            .ok()
            .and_then(|it| {
                let all: Vec<SocketAddr> = it.collect();
                all.iter()
                    .find(|a| a.is_ipv4())
                    .or_else(|| all.first())
                    .map(|s| s.ip())
            })
    };
    let Some(ip) = resolved else {
        let res = PingToolResult {
            host: target,
            sent: 1,
            received: 0,
            loss_pct: 100.0,
            protocol: proto,
            payload_bytes: payload,
            dont_fragment,
            quality_grade: "Loss".to_string(),
            method: "DNS failed".to_string(),
            ..Default::default()
        };
        if let Ok(mut g) = PING_LIVE_STATE.get_or_init(|| Mutex::new(PingToolResult::default())).lock() {
            *g = res.clone();
        }
        PING_RUNNING.store(false, Ordering::Relaxed);
        return res;
    };

    let ip_s = ip.to_string();
    let rdns_host = reverse_dns_lookup(ip);

    // Choose TCP probe port cleanly when TCP mode is selected (or fallback)
    let mut chosen_tcp_port = if tcp_port > 0 { tcp_port } else { 443 };
    if proto == "TCP" && tcp_port == 0 {
        for &p in &[443u16, 80, 53, 22] {
            match TcpStream::connect_timeout(&SocketAddr::new(ip, p), Duration::from_millis(600)) {
                Ok(_) => { chosen_tcp_port = p; break; }
                Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => { chosen_tcp_port = p; break; }
                _ => continue,
            }
        }
    }

    let method_label = match proto.as_str() {
        "TCP" => format!("TCP:{chosen_tcp_port}"),
        "UDP" => format!("UDP:{}", if tcp_port > 0 { tcp_port } else { 53 }),
        _ => if dont_fragment { format!("ICMP ({payload}B DF)") } else { format!("ICMP ({payload}B)") },
    };

    let mut packets: Vec<PingSample> = Vec::with_capacity(max_pkts.min(64));

    // Publish initial empty state immediately so UI shows resolved IP + hostname right away
    let init_snap = compute_ping_stats(
        target.clone(),
        Some(ip_s.clone()),
        rdns_host.clone(),
        proto.clone(),
        payload,
        dont_fragment,
        method_label.clone(),
        &packets,
        true,
        false,
    );
    if let Ok(mut g) = PING_LIVE_STATE.get_or_init(|| Mutex::new(PingToolResult::default())).lock() {
        *g = init_snap;
    }

    for i in 0..max_pkts {
        if PING_CANCEL.load(Ordering::Relaxed) {
            break;
        }
        let seq = (i + 1) as u32;
        let sample = match proto.as_str() {
            "TCP" => {
                let t0 = Instant::now();
                let res = TcpStream::connect_timeout(&SocketAddr::new(ip, chosen_tcp_port), Duration::from_millis(1400));
                let alive = match res {
                    Ok(_) => true,
                    Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => true,
                    _ => false,
                };
                if alive {
                    let ms = (t0.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0;
                    PingSample { seq, latency_ms: Some(ms), ttl: None, bytes: 0, status: "OK".into() }
                } else {
                    PingSample { seq, latency_ms: None, ttl: None, bytes: 0, status: "Timeout".into() }
                }
            }
            "UDP" => {
                let uport = if tcp_port > 0 { tcp_port } else { 53 };
                let t0 = Instant::now();
                let mut hit: Option<(f64, u16)> = None;
                if let Ok(sock) = UdpSocket::bind(if ip.is_ipv6() { "[::]:0" } else { "0.0.0.0:0" }) {
                    let _ = sock.set_read_timeout(Some(Duration::from_millis(1100)));
                    let dest = SocketAddr::new(ip, uport);
                    if sock.connect(dest).is_ok() {
                        let data = if uport == 53 {
                            build_dns_query(0x5100 + (seq as u16), "example.com", 1, true)
                        } else {
                            vec![0x50u8; payload as usize]
                        };
                        if sock.send(&data).is_ok() {
                            let mut rb = [0u8; 1500];
                            match sock.recv(&mut rb) {
                                Ok(n) => {
                                    let ms = (t0.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0;
                                    hit = Some((ms, n.min(65535) as u16));
                                }
                                Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => {
                                    // ICMP Port Unreachable confirms host responded!
                                    let ms = (t0.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0;
                                    hit = Some((ms, 0));
                                }
                                _ => {}
                            }
                        }
                    }
                }
                if let Some((ms, b)) = hit {
                    PingSample { seq, latency_ms: Some(ms), ttl: None, bytes: b, status: "OK".into() }
                } else {
                    PingSample { seq, latency_ms: None, ttl: None, bytes: 0, status: "Timeout".into() }
                }
            }
            _ => {
                // ICMP: try native unprivileged Darwin SOCK_DGRAM ICMP or OS ping CLI, then TCP fallback
                #[allow(unused_assignments, unused_mut)]
                let mut icmp_hit: Option<(f64, Option<u8>, u16)> = None;
                #[cfg(any(target_os = "ios", target_os = "tvos", target_os = "visionos", target_os = "watchos"))]
                if let IpAddr::V4(v4) = ip {
                    icmp_hit = probe_icmp_dgram_darwin(v4, seq as u16, payload, dont_fragment);
                }
                #[cfg(any(target_os = "android", target_os = "linux", target_os = "macos"))]
                {
                    icmp_hit = probe_icmp_cli(&ip_s, payload, dont_fragment);
                }
                #[cfg(target_os = "macos")]
                if icmp_hit.is_none() {
                    if let IpAddr::V4(v4) = ip {
                        icmp_hit = probe_icmp_dgram_darwin(v4, seq as u16, payload, dont_fragment);
                    }
                }
                if let Some((ms, ttl, b)) = icmp_hit {
                    PingSample { seq, latency_ms: Some(ms), ttl, bytes: b, status: "OK".into() }
                } else if !dont_fragment {
                    // Fallback to TCP:443 if ICMP blocked (never mask DF fragmentation test failures)
                    let t0 = Instant::now();
                    let res = TcpStream::connect_timeout(&SocketAddr::new(ip, 443), Duration::from_millis(900));
                    let alive = matches!(res, Ok(_))
                        || matches!(res, Err(ref e) if e.kind() == std::io::ErrorKind::ConnectionRefused);
                    if alive {
                        let ms = (t0.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0;
                        PingSample { seq, latency_ms: Some(ms), ttl: None, bytes: 0, status: "TCP".into() }
                    } else {
                        PingSample { seq, latency_ms: None, ttl: None, bytes: 0, status: "Timeout".into() }
                    }
                } else {
                    PingSample { seq, latency_ms: None, ttl: None, bytes: 0, status: "DF/Timeout".into() }
                }
            }
        };

        packets.push(sample);
        let live_snap = compute_ping_stats(
            target.clone(),
            Some(ip_s.clone()),
            rdns_host.clone(),
            proto.clone(),
            payload,
            dont_fragment,
            method_label.clone(),
            &packets,
            true,
            PING_CANCEL.load(Ordering::Relaxed),
        );
        if let Ok(mut g) = PING_LIVE_STATE.get_or_init(|| Mutex::new(PingToolResult::default())).lock() {
            *g = live_snap;
        }

        if i + 1 < max_pkts {
            // Interruptible sleep in 40ms increments for instant Stop response
            let mut slept = 0u64;
            while slept < delay_ms && !PING_CANCEL.load(Ordering::Relaxed) {
                let step = (delay_ms - slept).min(40);
                thread::sleep(Duration::from_millis(step));
                slept += step;
            }
        }
    }

    let cancelled = PING_CANCEL.load(Ordering::Relaxed);
    PING_RUNNING.store(false, Ordering::Relaxed);
    let final_snap = compute_ping_stats(
        target,
        Some(ip_s),
        rdns_host,
        proto,
        payload,
        dont_fragment,
        method_label,
        &packets,
        false,
        cancelled,
    );
    if let Ok(mut g) = PING_LIVE_STATE.get_or_init(|| Mutex::new(PingToolResult::default())).lock() {
        *g = final_snap.clone();
    }
    final_snap
}

// --- Pure-Rust Wire-Protocol DNS Lookup ---

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DnsRecord {
    pub name: String,
    pub rtype: String,
    pub ttl: u32,
    pub value: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DnsLookupResult {
    pub host: String,
    pub server: String,
    pub query_ms: u64,
    pub records: Vec<DnsRecord>,
    pub error: Option<String>,
}

fn build_dns_query(id: u16, host: &str, qtype: u16, rd: bool) -> Vec<u8> {
    let mut pkt = Vec::with_capacity(64);
    pkt.extend_from_slice(&id.to_be_bytes());
    let flags: u16 = if rd { 0x0100 } else { 0x0000 };
    pkt.extend_from_slice(&flags.to_be_bytes());
    pkt.extend_from_slice(&1u16.to_be_bytes()); // QDCOUNT
    pkt.extend_from_slice(&0u16.to_be_bytes()); // ANCOUNT
    pkt.extend_from_slice(&0u16.to_be_bytes()); // NSCOUNT
    pkt.extend_from_slice(&0u16.to_be_bytes()); // ARCOUNT
    for label in host.trim_end_matches('.').split('.') {
        if label.is_empty() {
            continue;
        }
        let b = label.as_bytes();
        pkt.push(b.len().min(63) as u8);
        pkt.extend_from_slice(&b[..b.len().min(63)]);
    }
    pkt.push(0);
    pkt.extend_from_slice(&qtype.to_be_bytes());
    pkt.extend_from_slice(&1u16.to_be_bytes()); // IN
    pkt
}

fn read_dns_name(buf: &[u8], mut offset: usize) -> Option<(String, usize)> {
    let mut labels = Vec::new();
    let mut jumped = false;
    let mut end_offset = offset;
    let mut guard = 0;
    while offset < buf.len() && guard < 64 {
        guard += 1;
        let len = buf[offset];
        if len == 0 {
            if !jumped {
                end_offset = offset + 1;
            }
            break;
        } else if (len & 0xC0) == 0xC0 {
            if offset + 1 >= buf.len() {
                return None;
            }
            let ptr = (((len & 0x3F) as usize) << 8) | (buf[offset + 1] as usize);
            if !jumped {
                end_offset = offset + 2;
                jumped = true;
            }
            offset = ptr;
        } else {
            let l = len as usize;
            if offset + 1 + l > buf.len() {
                return None;
            }
            labels.push(String::from_utf8_lossy(&buf[offset + 1..offset + 1 + l]).into_owned());
            offset += 1 + l;
            if !jumped {
                end_offset = offset;
            }
        }
    }
    Some((labels.join("."), end_offset))
}

fn parse_dns_response(buf: &[u8]) -> Vec<DnsRecord> {
    let mut out = Vec::new();
    if buf.len() < 12 {
        return out;
    }
    let qdcount = u16::from_be_bytes([buf[4], buf[5]]) as usize;
    let ancount = u16::from_be_bytes([buf[6], buf[7]]) as usize;
    let nscount = u16::from_be_bytes([buf[8], buf[9]]) as usize;
    let arcount = u16::from_be_bytes([buf[10], buf[11]]) as usize;
    let mut off = 12;

    for _ in 0..qdcount {
        let Some((_, next)) = read_dns_name(buf, off) else { return out };
        off = next + 4;
        if off > buf.len() {
            return out;
        }
    }

    let total_rr = ancount + nscount + arcount;
    for _ in 0..total_rr.min(64) {
        let Some((name, next)) = read_dns_name(buf, off) else { break };
        if next + 10 > buf.len() {
            break;
        }
        let rtype = u16::from_be_bytes([buf[next], buf[next + 1]]);
        let ttl = u32::from_be_bytes([buf[next + 4], buf[next + 5], buf[next + 6], buf[next + 7]]);
        let rdlen = u16::from_be_bytes([buf[next + 8], buf[next + 9]]) as usize;
        let rdata_off = next + 10;
        if rdata_off + rdlen > buf.len() {
            break;
        }
        let rdata = &buf[rdata_off..rdata_off + rdlen];
        let (rtype_s, val) = match rtype {
            1 if rdlen == 4 => (
                "A",
                Ipv4Addr::new(rdata[0], rdata[1], rdata[2], rdata[3]).to_string(),
            ),
            28 if rdlen == 16 => {
                let mut o = [0u8; 16];
                o.copy_from_slice(rdata);
                ("AAAA", Ipv6Addr::from(o).to_string())
            }
            5 => (
                "CNAME",
                read_dns_name(buf, rdata_off).map(|x| x.0).unwrap_or_default(),
            ),
            2 => (
                "NS",
                read_dns_name(buf, rdata_off).map(|x| x.0).unwrap_or_default(),
            ),
            12 => (
                "PTR",
                read_dns_name(buf, rdata_off).map(|x| x.0).unwrap_or_default(),
            ),
            15 if rdlen >= 3 => {
                let pref = u16::from_be_bytes([rdata[0], rdata[1]]);
                let exch = read_dns_name(buf, rdata_off + 2).map(|x| x.0).unwrap_or_default();
                ("MX", format!("{pref} {exch}"))
            }
            6 => {
                if let Some((mname, off1)) = read_dns_name(buf, rdata_off) {
                    if let Some((rname, _)) = read_dns_name(buf, off1) {
                        ("SOA", format!("{mname} {rname}"))
                    } else {
                        ("SOA", mname)
                    }
                } else {
                    ("SOA", String::new())
                }
            }
            33 if rdlen >= 7 => {
                let prio = u16::from_be_bytes([rdata[0], rdata[1]]);
                let weight = u16::from_be_bytes([rdata[2], rdata[3]]);
                let port = u16::from_be_bytes([rdata[4], rdata[5]]);
                let tgt = read_dns_name(buf, rdata_off + 6).map(|x| x.0).unwrap_or_default();
                ("SRV", format!("{prio} {weight} {port} {tgt}"))
            }
            257 if rdlen >= 3 => {
                let flags = rdata[0];
                let tlen = rdata[1] as usize;
                if 2 + tlen <= rdata.len() {
                    let tag = String::from_utf8_lossy(&rdata[2..2 + tlen]);
                    let val = String::from_utf8_lossy(&rdata[2 + tlen..]);
                    ("CAA", format!("{flags} {tag} \"{val}\""))
                } else {
                    ("CAA", String::new())
                }
            }
            16 => {
                let mut parts = Vec::new();
                let mut i = 0;
                while i < rdata.len() {
                    let l = rdata[i] as usize;
                    i += 1;
                    if i + l <= rdata.len() {
                        parts.push(String::from_utf8_lossy(&rdata[i..i + l]).into_owned());
                        i += l;
                    } else {
                        break;
                    }
                }
                ("TXT", parts.join(""))
            }
            _ => {
                off = rdata_off + rdlen;
                continue;
            }
        };
        if !val.is_empty() {
            out.push(DnsRecord {
                name,
                rtype: rtype_s.to_string(),
                ttl,
                value: val,
            });
        }
        off = rdata_off + rdlen;
    }
    out
}

pub fn run_dns_lookup(host: &str, record_type: &str, server_override: Option<&str>) -> DnsLookupResult {
    let t0 = Instant::now();
    let target = host.trim().to_string();
    let (sys_dns4, _) = discover_dns_servers();
    let server = server_override
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string())
        .or_else(|| sys_dns4.into_iter().next())
        .unwrap_or_else(|| "1.1.1.1".to_string());

    if target.is_empty() {
        return DnsLookupResult {
            host: target,
            server,
            error: Some("Enter a hostname or IP".to_string()),
            ..Default::default()
        };
    }

    // If user entered an IPv4 address, automatically do a PTR reverse lookup
    let (qhost, qtypes): (String, Vec<u16>) = if let Ok(v4) = target.parse::<Ipv4Addr>() {
        let o = v4.octets();
        (format!("{}.{}.{}.{}.in-addr.arpa", o[3], o[2], o[1], o[0]), vec![12])
    } else {
        let types = match record_type.to_ascii_uppercase().as_str() {
            "A" => vec![1],
            "AAAA" => vec![28],
            "CAA" => vec![257],
            "CNAME" => vec![5],
            "MX" => vec![15],
            "NS" => vec![2],
            "PTR" => vec![12],
            "SOA" => vec![6],
            "SRV" => vec![33],
            "TXT" => vec![16],
            _ => vec![1, 28, 5, 15, 2, 6, 16, 257], // ALL
        };
        (target.clone(), types)
    };

    let dest = format!("{server}:53");
    let mut records = Vec::new();
    let mut seen = HashSet::new();
    let mut err = None;

    match UdpSocket::bind("0.0.0.0:0") {
        Ok(sock) => {
            let _ = sock.set_read_timeout(Some(Duration::from_millis(1500)));
            for (idx, &qt) in qtypes.iter().enumerate() {
                let pkt = build_dns_query(0x4100 + idx as u16, &qhost, qt, true);
                if sock.send_to(&pkt, &dest).is_ok() {
                    let mut buf = [0u8; 2048];
                    if let Ok((n, _)) = sock.recv_from(&mut buf) {
                        for r in parse_dns_response(&buf[..n]) {
                            let key = format!("{}|{}", r.rtype, r.value);
                            if seen.insert(key) {
                                records.push(r);
                            }
                        }
                    }
                }
            }
        }
        Err(e) => err = Some(e.to_string()),
    }

    // Fallback to OS resolver for A/AAAA if UDP failed
    if records.is_empty() && err.is_none() {
        if let Ok(addrs) = (target.as_str(), 80u16).to_socket_addrs() {
            for a in addrs {
                let (rt, v) = match a.ip() {
                    IpAddr::V4(ip) => ("A", ip.to_string()),
                    IpAddr::V6(ip) => ("AAAA", ip.to_string()),
                };
                let key = format!("{rt}|{v}");
                if seen.insert(key) {
                    records.push(DnsRecord {
                        name: target.clone(),
                        rtype: rt.to_string(),
                        ttl: 0,
                        value: v,
                    });
                }
            }
        }
    }

    DnsLookupResult {
        host: target,
        server,
        query_ms: t0.elapsed().as_millis() as u64,
        records,
        error: err,
    }
}

// --- Concurrent TCP Port Scanner ---

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScannedPort {
    pub port: u16,
    pub service: String,
    pub latency_ms: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PortScanResult {
    pub host: String,
    pub resolved_ip: Option<String>,
    pub scanned_count: usize,
    pub scan_ms: u64,
    pub open_ports: Vec<ScannedPort>,
}

const COMMON_PORTS: &[(u16, &str)] = &[
    (21, "FTP"), (22, "SSH"), (23, "Telnet"), (25, "SMTP"), (53, "DNS"),
    (80, "HTTP"), (110, "POP3"), (123, "NTP"), (135, "MS-RPC"), (139, "NetBIOS"),
    (143, "IMAP"), (161, "SNMP"), (389, "LDAP"), (443, "HTTPS"), (445, "SMB"),
    (500, "IKE"), (548, "AFP"), (554, "RTSP"), (587, "SMTP-TLS"), (631, "IPP / AirPrint"),
    (993, "IMAPS"), (995, "POP3S"), (1433, "MSSQL"), (1883, "MQTT"), (1900, "UPnP/SSDP"),
    (3000, "Dev HTTP"), (3306, "MySQL"), (3389, "RDP"), (5000, "UPnP / AirPlay"),
    (5353, "mDNS"), (5432, "PostgreSQL"), (5900, "VNC"), (6379, "Redis"),
    (7000, "AirPlay"), (8000, "HTTP Alt"), (8008, "Google Cast"), (8009, "Cast TLS"),
    (8080, "HTTP Proxy"), (8443, "HTTPS Alt"), (8888, "HTTP Alt"), (9000, "Sonar/PHP"),
    (9100, "JetDirect Print"), (27017, "MongoDB"), (62078, "Apple lockdownd"),
];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PortScanProgress {
    pub running: bool,
    pub host: String,
    pub done: u32,
    pub total: u32,
    pub current_port: u32,
    pub open_count: u32,
    pub open_ports: Vec<ScannedPort>,
    pub cancelled: bool,
}

static PORT_SCAN_RUNNING: AtomicBool = AtomicBool::new(false);
static PORT_SCAN_CANCEL: AtomicBool = AtomicBool::new(false);
static PORT_SCAN_DONE: AtomicU32 = AtomicU32::new(0);
static PORT_SCAN_TOTAL: AtomicU32 = AtomicU32::new(0);
static PORT_SCAN_CURRENT_PORT: AtomicU32 = AtomicU32::new(0);
static PORT_SCAN_HOST: OnceLock<Mutex<String>> = OnceLock::new();
static PORT_SCAN_OPEN_LIVE: OnceLock<Mutex<Vec<ScannedPort>>> = OnceLock::new();

pub fn get_port_scan_progress() -> PortScanProgress {
    let host = PORT_SCAN_HOST
        .get_or_init(|| Mutex::new(String::new()))
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();
    let open_ports = PORT_SCAN_OPEN_LIVE
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();
    PortScanProgress {
        running: PORT_SCAN_RUNNING.load(Ordering::Relaxed),
        host,
        done: PORT_SCAN_DONE.load(Ordering::Relaxed),
        total: PORT_SCAN_TOTAL.load(Ordering::Relaxed),
        current_port: PORT_SCAN_CURRENT_PORT.load(Ordering::Relaxed),
        open_count: open_ports.len() as u32,
        open_ports,
        cancelled: PORT_SCAN_CANCEL.load(Ordering::Relaxed),
    }
}

pub fn cancel_port_scan() {
    PORT_SCAN_CANCEL.store(true, Ordering::Relaxed);
}

fn service_name_for_port(port: u16) -> &'static str {
    for &(p, name) in COMMON_PORTS {
        if p == port {
            return name;
        }
    }
    match port {
        81 => "HTTP Alt",
        465 => "SMTPS",
        514 => "Syslog",
        515 => "LPD Print",
        636 => "LDAPS",
        853 => "DoT DNS",
        1080 => "SOCKS",
        1194 => "OpenVPN",
        2049 => "NFS",
        2375 => "Docker",
        2376 => "Docker TLS",
        3128 => "Squid Proxy",
        5001 => "Synology/iPerf",
        5060 => "SIP",
        5433 => "Postgres Alt",
        7001 => "WebLogic",
        8081 => "HTTP Alt",
        8123 => "Home Assistant",
        8200 => "DLNA",
        8883 => "MQTTS",
        9090 => "Prometheus",
        9443 => "HTTPS Alt",
        32400 => "Plex",
        49152 => "UPnP Dyn",
        51820 => "WireGuard",
        _ => "TCP",
    }
}

#[cfg(unix)]
fn scan_ports_batch_unix(
    ip: IpAddr,
    ports: &[u16],
    batch_timeout_ms: u64,
    out_open: &mut Vec<ScannedPort>,
) {
    struct Pending {
        fd: libc::c_int,
        port: u16,
        started: Instant,
    }
    let mut pending: Vec<Pending> = Vec::with_capacity(ports.len());
    for &port in ports {
        if PORT_SCAN_CANCEL.load(Ordering::Relaxed) {
            break;
        }
        let family = match ip {
            IpAddr::V4(_) => libc::AF_INET,
            IpAddr::V6(_) => libc::AF_INET6,
        };
        let fd = unsafe { libc::socket(family, libc::SOCK_STREAM, 0) };
        if fd < 0 {
            continue;
        }
        unsafe {
            let flags = libc::fcntl(fd, libc::F_GETFL, 0);
            libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
        }
        let started = Instant::now();
        let rc = match ip {
            IpAddr::V4(v4) => unsafe {
                let mut sa: libc::sockaddr_in = std::mem::zeroed();
                #[cfg(any(
                    target_os = "macos",
                    target_os = "ios",
                    target_os = "tvos",
                    target_os = "visionos",
                    target_os = "watchos"
                ))]
                {
                    sa.sin_len = std::mem::size_of::<libc::sockaddr_in>() as u8;
                }
                sa.sin_family = libc::AF_INET as _;
                sa.sin_port = port.to_be();
                sa.sin_addr = libc::in_addr {
                    s_addr: u32::from_ne_bytes(v4.octets()),
                };
                libc::connect(
                    fd,
                    (&sa as *const libc::sockaddr_in).cast(),
                    std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t,
                )
            },
            IpAddr::V6(v6) => unsafe {
                let mut sa: libc::sockaddr_in6 = std::mem::zeroed();
                #[cfg(any(
                    target_os = "macos",
                    target_os = "ios",
                    target_os = "tvos",
                    target_os = "visionos",
                    target_os = "watchos"
                ))]
                {
                    sa.sin6_len = std::mem::size_of::<libc::sockaddr_in6>() as u8;
                }
                sa.sin6_family = libc::AF_INET6 as _;
                sa.sin6_port = port.to_be();
                sa.sin6_addr = libc::in6_addr {
                    s6_addr: v6.octets(),
                };
                libc::connect(
                    fd,
                    (&sa as *const libc::sockaddr_in6).cast(),
                    std::mem::size_of::<libc::sockaddr_in6>() as libc::socklen_t,
                )
            },
        };
        if rc == 0 {
            let ms = (started.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0;
            let sp = ScannedPort {
                port,
                service: service_name_for_port(port).to_string(),
                latency_ms: ms,
            };
            out_open.push(sp.clone());
            if let Ok(mut g) = PORT_SCAN_OPEN_LIVE.get_or_init(|| Mutex::new(Vec::new())).lock() {
                g.push(sp);
            }
            unsafe { libc::close(fd) };
        } else {
            let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
            if err == libc::EINPROGRESS {
                pending.push(Pending { fd, port, started });
            } else {
                unsafe { libc::close(fd) };
            }
        }
    }

    let deadline = Instant::now() + Duration::from_millis(batch_timeout_ms);
    while !pending.is_empty() && !PORT_SCAN_CANCEL.load(Ordering::Relaxed) {
        let rem = deadline.saturating_duration_since(Instant::now());
        if rem.is_zero() {
            break;
        }
        let mut pfds: Vec<libc::pollfd> = pending
            .iter()
            .map(|p| libc::pollfd {
                fd: p.fd,
                events: libc::POLLOUT,
                revents: 0,
            })
            .collect();
        let wait_ms = rem.as_millis().clamp(1, 50) as libc::c_int;
        let ready = unsafe { libc::poll(pfds.as_mut_ptr(), pfds.len() as _, wait_ms) };
        if ready <= 0 {
            continue;
        }
        let mut still = Vec::with_capacity(pending.len());
        for (p, pfd) in pending.into_iter().zip(pfds.into_iter()) {
            if pfd.revents == 0 {
                still.push(p);
                continue;
            }
            let mut so_err: libc::c_int = 0;
            let mut len = std::mem::size_of::<libc::c_int>() as libc::socklen_t;
            let gok = unsafe {
                libc::getsockopt(
                    p.fd,
                    libc::SOL_SOCKET,
                    libc::SO_ERROR,
                    (&mut so_err as *mut libc::c_int).cast(),
                    &mut len,
                )
            };
            if gok == 0 && so_err == 0 && (pfd.revents & libc::POLLOUT) != 0 {
                let ms = (p.started.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0;
                let sp = ScannedPort {
                    port: p.port,
                    service: service_name_for_port(p.port).to_string(),
                    latency_ms: ms,
                };
                out_open.push(sp.clone());
                if let Ok(mut g) = PORT_SCAN_OPEN_LIVE.get_or_init(|| Mutex::new(Vec::new())).lock() {
                    g.push(sp);
                }
            }
            unsafe { libc::close(p.fd) };
        }
        pending = still;
    }

    // Always close any timed-out or cancelled fds
    for p in pending {
        unsafe { libc::close(p.fd) };
    }
}

pub fn run_port_scan(host: &str) -> PortScanResult {
    run_port_scan_mode(host, "common")
}

pub fn run_port_scan_mode(host: &str, mode: &str) -> PortScanResult {
    let t0 = Instant::now();
    let target = host.trim().to_string();
    let resolved = (target.as_str(), 80u16)
        .to_socket_addrs()
        .ok()
        .and_then(|it| {
            let all: Vec<SocketAddr> = it.collect();
            all.iter()
                .find(|a| a.is_ipv4())
                .or_else(|| all.first())
                .map(|s| s.ip())
        });
    let Some(ip) = resolved else {
        return PortScanResult { host: target, ..Default::default() };
    };

    let m = mode.trim().to_ascii_lowercase();
    let ports_to_scan: Vec<u16> = if m == "all" || m == "full" || m == "65535" {
        (1u16..=65535u16).collect()
    } else if let Some((a, b)) = m.split_once('-') {
        let start = a.trim().parse::<u16>().unwrap_or(1).max(1);
        let end = b.trim().parse::<u16>().unwrap_or(1024).max(start);
        (start..=end).collect()
    } else {
        COMMON_PORTS.iter().map(|&(p, _)| p).collect()
    };

    let total = ports_to_scan.len() as u32;
    PORT_SCAN_CANCEL.store(false, Ordering::Relaxed);
    PORT_SCAN_DONE.store(0, Ordering::Relaxed);
    PORT_SCAN_TOTAL.store(total, Ordering::Relaxed);
    PORT_SCAN_CURRENT_PORT.store(0, Ordering::Relaxed);
    if let Ok(mut g) = PORT_SCAN_HOST.get_or_init(|| Mutex::new(String::new())).lock() {
        *g = target.clone();
    }
    if let Ok(mut g) = PORT_SCAN_OPEN_LIVE.get_or_init(|| Mutex::new(Vec::new())).lock() {
        g.clear();
    }
    PORT_SCAN_RUNNING.store(true, Ordering::Relaxed);

    let is_lan = is_non_public_ip_str(&ip.to_string());
    #[allow(unused_assignments)]
    let mut out: Vec<ScannedPort> = Vec::new();
    #[allow(unused_assignments)]
    let mut scanned_count: usize = 0;

    #[cfg(unix)]
    {
        let batch_size: usize = if cfg!(any(target_os = "ios", target_os = "tvos", target_os = "visionos", target_os = "watchos")) {
            128
        } else {
            192
        };
        let batch_timeout_ms: u64 = if total > 200 {
            if is_lan { 115 } else { 220 }
        } else {
            if is_lan { 180 } else { 280 }
        };
        for chunk in ports_to_scan.chunks(batch_size) {
            if PORT_SCAN_CANCEL.load(Ordering::Relaxed) {
                break;
            }
            if let Some(&last_p) = chunk.last() {
                PORT_SCAN_CURRENT_PORT.store(last_p as u32, Ordering::Relaxed);
            }
            scan_ports_batch_unix(ip, chunk, batch_timeout_ms, &mut out);
            scanned_count += chunk.len();
            PORT_SCAN_DONE.store(scanned_count as u32, Ordering::Relaxed);
        }
    }

    #[cfg(not(unix))]
    {
        let open: Arc<Mutex<Vec<ScannedPort>>> = Arc::new(Mutex::new(Vec::new()));
        let timeout = Duration::from_millis(if is_lan { 120 } else { 220 });
        let workers = 64usize.min(ports_to_scan.len().max(1));
        let chunk_sz = (ports_to_scan.len() + workers - 1) / workers;
        let mut handles = Vec::new();
        for ch in ports_to_scan.chunks(chunk_sz) {
            let items = ch.to_vec();
            let open_cl = Arc::clone(&open);
            handles.push(thread::spawn(move || {
                for port in items {
                    if PORT_SCAN_CANCEL.load(Ordering::Relaxed) {
                        break;
                    }
                    PORT_SCAN_CURRENT_PORT.store(port as u32, Ordering::Relaxed);
                    let s = Instant::now();
                    if TcpStream::connect_timeout(&SocketAddr::new(ip, port), timeout).is_ok() {
                        let ms = (s.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0;
                        let sp = ScannedPort {
                            port,
                            service: service_name_for_port(port).to_string(),
                            latency_ms: ms,
                        };
                        if let Ok(mut g) = open_cl.lock() {
                            g.push(sp.clone());
                        }
                        if let Ok(mut g) = PORT_SCAN_OPEN_LIVE.get_or_init(|| Mutex::new(Vec::new())).lock() {
                            g.push(sp);
                        }
                    }
                    PORT_SCAN_DONE.fetch_add(1, Ordering::Relaxed);
                }
            }));
        }
        for h in handles {
            let _ = h.join();
        }
        out = open.lock().map(|g| g.clone()).unwrap_or_default();
        scanned_count = PORT_SCAN_DONE.load(Ordering::Relaxed) as usize;
    }

    out.sort_by_key(|p| p.port);
    out.dedup_by_key(|p| p.port);
    PORT_SCAN_RUNNING.store(false, Ordering::Relaxed);

    PortScanResult {
        host: target,
        resolved_ip: Some(ip.to_string()),
        scanned_count,
        scan_ms: t0.elapsed().as_millis() as u64,
        open_ports: out,
    }
}

// --- Pure-Rust WHOIS Client (Port 43 with IANA referral) ---

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WhoisResult {
    pub query: String,
    pub server: String,
    pub elapsed_ms: u64,
    pub lines: Vec<String>,
    pub error: Option<String>,
}

fn whois_query_server(server: &str, query: &str) -> Result<String, String> {
    let addr = (server, 43u16)
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or_else(|| "Unable to resolve WHOIS server".to_string())?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(3000))
        .map_err(|e| e.to_string())?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(3000)));
    stream
        .write_all(format!("{query}\r\n").as_bytes())
        .map_err(|e| e.to_string())?;
    let mut buf = Vec::with_capacity(8192);
    let _ = stream.take(65536).read_to_end(&mut buf);
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

pub fn run_whois(query: &str) -> WhoisResult {
    let t0 = Instant::now();
    let q = query.trim().to_string();
    if q.is_empty() {
        return WhoisResult {
            query: q,
            error: Some("Enter a domain or IP".to_string()),
            ..Default::default()
        };
    }
    let mut server = if q.parse::<IpAddr>().is_ok() {
        "whois.arin.net".to_string()
    } else {
        "whois.iana.org".to_string()
    };
    match whois_query_server(&server, &q) {
        Ok(mut text) => {
            // Follow referral if IANA points to an authoritative WHOIS server
            if server == "whois.iana.org" {
                if let Some(ref_srv) = text.lines().find_map(|l| {
                    l.trim()
                        .strip_prefix("refer:")
                        .or_else(|| l.trim().strip_prefix("whois:"))
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                }) {
                    if let Ok(t2) = whois_query_server(&ref_srv, &q) {
                        server = ref_srv;
                        text = t2;
                    }
                }
            }
            let lines: Vec<String> = text
                .lines()
                .map(|l| l.trim_end().to_string())
                .filter(|l| !l.is_empty() && !l.starts_with('%') && !l.starts_with('#'))
                .take(40)
                .collect();
            WhoisResult {
                query: q,
                server,
                elapsed_ms: t0.elapsed().as_millis() as u64,
                lines,
                error: None,
            }
        }
        Err(e) => WhoisResult {
            query: q,
            server,
            elapsed_ms: t0.elapsed().as_millis() as u64,
            lines: Vec::new(),
            error: Some(e),
        },
    }
}

// --- Traceroute ---

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TraceHop {
    pub hop: u8,
    pub ip: String,
    #[serde(default)]
    pub hostname: Option<String>,
    pub latency_ms: Option<f64>,
    #[serde(default)]
    pub city: Option<String>,
    #[serde(default)]
    pub region: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub country_code: Option<String>,
    #[serde(default)]
    pub isp: Option<String>,
    #[serde(default)]
    pub asn: Option<String>,
    #[serde(default)]
    pub lat: Option<f64>,
    #[serde(default)]
    pub lon: Option<f64>,
    #[serde(default)]
    pub is_private: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IpGeoInfo {
    pub ip: String,
    pub hostname: Option<String>,
    pub city: Option<String>,
    pub region: Option<String>,
    pub country: Option<String>,
    pub country_code: Option<String>,
    pub isp: Option<String>,
    pub org: Option<String>,
    pub asn: Option<String>,
    pub timezone: Option<String>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub is_private: bool,
    pub elapsed_ms: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TracerouteResult {
    pub host: String,
    #[serde(default)]
    pub resolved_ip: Option<String>,
    pub elapsed_ms: u64,
    pub hops: Vec<TraceHop>,
    pub note: Option<String>,
}

fn is_non_public_ip_str(ip_s: &str) -> bool {
    let Ok(ip) = ip_s.parse::<IpAddr>() else { return true };
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || (o[0] == 100 && (o[1] & 0xC0) == 64) // CGNAT 100.64.0.0/10
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                || (v6.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

fn http_post_json(host: &str, port: u16, path: &str, body: &str) -> Option<String> {
    let addrs: Vec<SocketAddr> = (host, port).to_socket_addrs().ok()?.collect();
    let addr = addrs.into_iter().find(|a| a.is_ipv4())?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(2400)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(2800)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1800)));
    let req = format!(
        "POST {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: OpenStatMenus/0.2\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(req.as_bytes()).ok()?;
    let mut buf = Vec::with_capacity(8192);
    let _ = stream.take(131072).read_to_end(&mut buf);
    let text = String::from_utf8_lossy(&buf);
    let idx = text.find("\r\n\r\n")?;
    let raw_body = text[idx + 4..].trim();
    // Handle HTTP chunked transfer encoding if present
    if raw_body.starts_with('[') || raw_body.starts_with('{') {
        Some(raw_body.to_string())
    } else if let Some(pos) = raw_body.find(|c| c == '[' || c == '{') {
        let end = raw_body.rfind(|c| c == ']' || c == '}').map(|e| e + 1).unwrap_or(raw_body.len());
        Some(raw_body[pos..end].to_string())
    } else {
        None
    }
}

/// On-demand GeoIP + GPS + Reverse DNS lookup for a single IP (e.g. clicking your Public IP).
pub fn lookup_ip_geo(ip_input: &str) -> IpGeoInfo {
    let t0 = Instant::now();
    let mut ip_s = ip_input.trim().to_string();
    if ip_s.is_empty() {
        if let Some(ext) = fetch_external_ips().ipv4 {
            ip_s = ext;
        }
    }
    if ip_s.is_empty() {
        return IpGeoInfo {
            error: Some("No IP address provided".into()),
            elapsed_ms: t0.elapsed().as_millis() as u64,
            ..Default::default()
        };
    }
    let resolved_ip = if ip_s.parse::<IpAddr>().is_ok() {
        ip_s.clone()
    } else {
        (ip_s.as_str(), 80)
            .to_socket_addrs()
            .ok()
            .and_then(|mut it| it.next())
            .map(|a| a.ip().to_string())
            .unwrap_or_else(|| ip_s.clone())
    };

    let is_priv = is_non_public_ip_str(&resolved_ip);
    let hostname = resolved_ip.parse::<IpAddr>().ok().and_then(reverse_dns_lookup);
    if is_priv {
        return IpGeoInfo {
            ip: resolved_ip,
            hostname,
            city: Some("Local Network".into()),
            is_private: true,
            elapsed_ms: t0.elapsed().as_millis() as u64,
            ..Default::default()
        };
    }

    let path = format!(
        "/json/{resolved_ip}?fields=status,message,country,countryCode,regionName,city,lat,lon,timezone,isp,org,as,query"
    );
    if let Some(body) = http_get_plain_body("ip-api.com", 80, &path, false) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) {
            if v.get("status").and_then(|s| s.as_str()) == Some("success") {
                let s = |k: &str| {
                    v.get(k)
                        .and_then(|x| x.as_str())
                        .map(|x| x.trim().to_string())
                        .filter(|x| !x.is_empty())
                };
                return IpGeoInfo {
                    ip: s("query").unwrap_or(resolved_ip),
                    hostname,
                    city: s("city"),
                    region: s("regionName"),
                    country: s("country"),
                    country_code: s("countryCode"),
                    isp: s("isp"),
                    org: s("org"),
                    asn: s("as"),
                    timezone: s("timezone"),
                    lat: v.get("lat").and_then(|x| x.as_f64()),
                    lon: v.get("lon").and_then(|x| x.as_f64()),
                    is_private: false,
                    elapsed_ms: t0.elapsed().as_millis() as u64,
                    error: None,
                };
            }
        }
    }

    IpGeoInfo {
        ip: resolved_ip,
        hostname,
        is_private: false,
        elapsed_ms: t0.elapsed().as_millis() as u64,
        error: Some("GeoIP lookup timed out".into()),
        ..Default::default()
    }
}

fn batch_lookup_geo(public_ips: &[String]) -> HashMap<String, IpGeoInfo> {
    let mut out = HashMap::new();
    if public_ips.is_empty() {
        return out;
    }
    let payload: Vec<serde_json::Value> = public_ips
        .iter()
        .take(32)
        .map(|ip| {
            serde_json::json!({
                "query": ip,
                "fields": "status,country,countryCode,regionName,city,lat,lon,isp,org,as,query"
            })
        })
        .collect();
    let Ok(body_req) = serde_json::to_string(&payload) else {
        return out;
    };
    let Some(resp) = http_post_json("ip-api.com", 80, "/batch", &body_req) else {
        return out;
    };
    let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(&resp) else {
        return out;
    };
    for v in arr {
        if v.get("status").and_then(|s| s.as_str()) != Some("success") {
            continue;
        }
        let s = |k: &str| {
            v.get(k)
                .and_then(|x| x.as_str())
                .map(|x| x.trim().to_string())
                .filter(|x| !x.is_empty())
        };
        if let Some(q) = s("query") {
            out.insert(
                q.clone(),
                IpGeoInfo {
                    ip: q,
                    city: s("city"),
                    region: s("regionName"),
                    country: s("country"),
                    country_code: s("countryCode"),
                    isp: s("isp"),
                    org: s("org"),
                    asn: s("as"),
                    lat: v.get("lat").and_then(|x| x.as_f64()),
                    lon: v.get("lon").and_then(|x| x.as_f64()),
                    ..Default::default()
                },
            );
        }
    }
    out
}

#[cfg(target_os = "android")]
fn parse_android_ping_hop(stdout: &str, elapsed_ms: f64) -> Option<(String, Option<f64>, bool)> {
    // 1. Target reply: "64 bytes from 1.1.1.1: icmp_seq=1 ttl=57 time=17.2 ms"
    for line in stdout.lines() {
        let low = line.to_ascii_lowercase();
        if let Some(idx) = low.find("bytes from ") {
            let after = &line[idx + 11..];
            let ip = after
                .split(|c: char| c == ':' || c.is_whitespace() || c == '(' || c == ')')
                .find(|tok| tok.parse::<IpAddr>().is_ok())
                .map(|s| s.to_string());
            let ms = low
                .find("time=")
                .and_then(|ti| {
                    line[ti + 5..]
                        .split_whitespace()
                        .next()
                        .and_then(|v| v.parse::<f64>().ok())
                })
                .or(Some((elapsed_ms * 10.0).round() / 10.0));
            if let Some(ip_s) = ip {
                return Some((ip_s, ms, true));
            }
        }
        // 2. Intermediate hop: "From 192.168.2.1: icmp_seq=1 Time to live exceeded"
        if low.starts_with("from ") && low.contains("exceeded") {
            let after = &line[5..];
            let ip = after
                .split(|c: char| c == ':' || c.is_whitespace() || c == '(' || c == ')')
                .find(|tok| tok.parse::<IpAddr>().is_ok())
                .map(|s| s.to_string());
            if let Some(ip_s) = ip {
                return Some((ip_s, Some((elapsed_ms * 10.0).round() / 10.0), false));
            }
        }
    }
    None
}

pub fn run_traceroute(host: &str) -> TracerouteResult {
    let t0 = Instant::now();
    let target = host.trim().to_string();
    if target.is_empty() {
        return TracerouteResult { host: target, ..Default::default() };
    }
    let resolved_ip = if target.parse::<IpAddr>().is_ok() {
        Some(target.clone())
    } else {
        (target.as_str(), 80)
            .to_socket_addrs()
            .ok()
            .and_then(|it| {
                let all: Vec<SocketAddr> = it.collect();
                all.iter()
                    .find(|a| a.is_ipv4())
                    .or_else(|| all.first())
                    .map(|a| a.ip().to_string())
            })
    };
    let probe_target = resolved_ip.clone().unwrap_or_else(|| target.clone());
    let mut hops: Vec<TraceHop> = Vec::new();
    let mut note = None;

    #[cfg(target_os = "android")]
    {
        // Stock non-rooted Android has /system/bin/ping with -t <TTL> support!
        // Run TTL 1..=18 in parallel threads -> full multi-hop traceroute in ~1.2s!
        let max_ttl: u8 = 18;
        let results: Arc<Mutex<Vec<(u8, Option<(String, Option<f64>, bool)>)>>> =
            Arc::new(Mutex::new(Vec::new()));
        let mut handles = Vec::new();
        for ttl in 1..=max_ttl {
            let tgt = probe_target.clone();
            let res_cl = Arc::clone(&results);
            handles.push(thread::spawn(move || {
                let p0 = Instant::now();
                let parsed = std::process::Command::new("/system/bin/ping")
                    .args(["-n", "-c", "1", "-t", &ttl.to_string(), "-W", "1", &tgt])
                    .output()
                    .ok()
                    .and_then(|out| {
                        let combined = format!(
                            "{}\n{}",
                            String::from_utf8_lossy(&out.stdout),
                            String::from_utf8_lossy(&out.stderr)
                        );
                        parse_android_ping_hop(&combined, p0.elapsed().as_secs_f64() * 1000.0)
                    });
                if let Ok(mut g) = res_cl.lock() {
                    g.push((ttl, parsed));
                }
            }));
        }
        for h in handles {
            let _ = h.join();
        }
        let mut rows = results.lock().map(|g| g.clone()).unwrap_or_default();
        rows.sort_by_key(|r| r.0);

        // Find the earliest hop that reached the destination IP
        let dest_ttl = rows
            .iter()
            .find(|(_, opt)| {
                opt.as_ref()
                    .map(|(ip, _, reached)| *reached || ip == &probe_target)
                    .unwrap_or(false)
            })
            .map(|(ttl, _)| *ttl);

        // Trim trailing silent hops if destination wasn't reached
        let last_active_ttl = dest_ttl.unwrap_or_else(|| {
            rows.iter()
                .rev()
                .find(|(_, opt)| opt.is_some())
                .map(|(ttl, _)| *ttl)
                .unwrap_or(0)
        });

        for (ttl, opt) in rows {
            if ttl > last_active_ttl {
                break;
            }
            if let Some((ip, ms, _)) = opt {
                hops.push(TraceHop {
                    hop: ttl,
                    ip,
                    latency_ms: ms,
                    ..Default::default()
                });
            } else {
                hops.push(TraceHop {
                    hop: ttl,
                    ip: "*".to_string(),
                    latency_ms: None,
                    ..Default::default()
                });
            }
        }
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        if let Ok(out) = std::process::Command::new("traceroute")
            .args(["-n", "-q", "1", "-w", "1", "-m", "18", &probe_target])
            .output()
        {
            for line in String::from_utf8_lossy(&out.stdout).lines().skip(1) {
                let cols: Vec<&str> = line.split_whitespace().collect();
                if cols.len() >= 2 {
                    if let Ok(hop_n) = cols[0].parse::<u8>() {
                        let ip = cols[1].to_string();
                        let ms = cols.get(2).and_then(|s| s.parse::<f64>().ok());
                        hops.push(TraceHop {
                            hop: hop_n,
                            ip,
                            latency_ms: ms,
                            ..Default::default()
                        });
                    }
                }
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(out) = std::process::Command::new("tracert")
            .args(["-d", "-h", "18", "-w", "900", &probe_target])
            .output()
        {
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                let cols: Vec<&str> = line.split_whitespace().collect();
                if cols.len() >= 5 {
                    if let Ok(hop_n) = cols[0].parse::<u8>() {
                        let ip = cols.last().copied().unwrap_or("*").to_string();
                        let ms = cols[1].trim_end_matches("ms").parse::<f64>().ok();
                        hops.push(TraceHop {
                            hop: hop_n,
                            ip,
                            latency_ms: ms,
                            ..Default::default()
                        });
                    }
                }
            }
        }
    }

    // Mobile sandbox fallback (e.g. iOS where raw ICMP / /system/bin/ping is unavailable):
    // Show Gateway -> Public ISP Edge -> Target endpoint so the GPS map still renders a real route!
    if hops.is_empty() {
        let info = collect_network_info();
        if let Some(gw) = info.connection.default_gateway_v4 {
            let p1 = run_ping_tool(&gw, 1);
            hops.push(TraceHop {
                hop: 1,
                ip: gw,
                latency_ms: p1.avg_ms,
                ..Default::default()
            });
        }
        if let Some(ext4) = fetch_external_ips().ipv4 {
            hops.push(TraceHop {
                hop: (hops.len() + 1) as u8,
                ip: ext4,
                latency_ms: None,
                ..Default::default()
            });
        }
        let pt = run_ping_tool(&probe_target, 1);
        hops.push(TraceHop {
            hop: (hops.len() + 1) as u8,
            ip: pt.resolved_ip.unwrap_or_else(|| probe_target.clone()),
            latency_ms: pt.avg_ms,
            ..Default::default()
        });
        note = Some("Sandbox restricts raw ICMP TTL sockets; showing Gateway → Public Edge → Endpoint.".to_string());
    }

    // Enrich ALL hops with parallel Reverse DNS + single-request Batch GeoIP GPS!
    let unique_ips: Vec<String> = {
        let mut seen = HashSet::new();
        hops.iter()
            .filter(|h| h.ip != "*" && h.ip.parse::<IpAddr>().is_ok())
            .filter(|h| seen.insert(h.ip.clone()))
            .map(|h| h.ip.clone())
            .collect()
    };
    let public_ips: Vec<String> = unique_ips
        .iter()
        .filter(|ip| !is_non_public_ip_str(ip))
        .cloned()
        .collect();

    // Run batch GeoIP in parallel with reverse DNS threads!
    let pub_cl = public_ips.clone();
    let geo_handle = thread::spawn(move || batch_lookup_geo(&pub_cl));

    let rdns_map: Arc<Mutex<HashMap<String, Option<String>>>> = Arc::new(Mutex::new(HashMap::new()));
    let mut rdns_handles = Vec::new();
    for ip_s in unique_ips {
        let rm = Arc::clone(&rdns_map);
        rdns_handles.push(thread::spawn(move || {
            let host = ip_s.parse::<IpAddr>().ok().and_then(reverse_dns_lookup);
            if let Ok(mut g) = rm.lock() {
                g.insert(ip_s, host);
            }
        }));
    }
    for h in rdns_handles {
        let _ = h.join();
    }
    let geo_map = geo_handle.join().unwrap_or_default();
    let rdns = rdns_map.lock().map(|g| g.clone()).unwrap_or_default();

    for hop in &mut hops {
        if hop.ip == "*" {
            continue;
        }
        hop.is_private = is_non_public_ip_str(&hop.ip);
        hop.hostname = rdns.get(&hop.ip).cloned().flatten();
        if let Some(g) = geo_map.get(&hop.ip) {
            hop.city = g.city.clone();
            hop.region = g.region.clone();
            hop.country = g.country.clone();
            hop.country_code = g.country_code.clone();
            hop.isp = g.isp.clone();
            hop.asn = g.asn.clone();
            hop.lat = g.lat;
            hop.lon = g.lon;
        }
    }

    TracerouteResult {
        host: target,
        resolved_ip,
        elapsed_ms: t0.elapsed().as_millis() as u64,
        hops,
        note,
    }
}

// --- On-Demand Speed Test (Zero-Idle) ---

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SpeedTestResult {
    pub latency_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub download_mbps: Option<f64>,
    pub upload_mbps: Option<f64>,
    #[serde(default)]
    pub download_bytes_per_sec: f64,
    #[serde(default)]
    pub upload_bytes_per_sec: f64,
    #[serde(default)]
    pub download_samples_mbps: Vec<f64>,
    #[serde(default)]
    pub upload_samples_mbps: Vec<f64>,
    pub server: String,
    pub elapsed_ms: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SpeedTestProgress {
    pub running: bool,
    pub cancelled: bool,
    pub phase: String, // "ping" | "download" | "upload" | "done"
    pub pct: f64,
    pub elapsed_secs: f64,
    pub latency_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub current_down_mbps: f64,
    pub current_up_mbps: f64,
    pub bytes_transferred: u64,
    #[serde(default)]
    pub download_samples_mbps: Vec<f64>,
    #[serde(default)]
    pub upload_samples_mbps: Vec<f64>,
}

static SPEED_CANCEL: AtomicBool = AtomicBool::new(false);
static SPEED_PROGRESS: OnceLock<Mutex<SpeedTestProgress>> = OnceLock::new();

fn update_speed_progress<F: FnOnce(&mut SpeedTestProgress)>(f: F) {
    if let Ok(mut g) = SPEED_PROGRESS
        .get_or_init(|| Mutex::new(SpeedTestProgress::default()))
        .lock()
    {
        f(&mut g);
    }
}

pub fn get_speed_test_progress() -> SpeedTestProgress {
    SPEED_PROGRESS
        .get_or_init(|| Mutex::new(SpeedTestProgress::default()))
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

pub fn cancel_speed_test() {
    SPEED_CANCEL.store(true, Ordering::SeqCst);
    update_speed_progress(|p| p.cancelled = true);
}

/// Runs a sustained, multi-stream (4 parallel TCP streams) Internet speed test
/// against Cloudflare Edge (8s Download + 8s Upload with 1.5s TCP slow-start warm-up
/// excluded from steady-state average, live 250ms streaming samples, and instant cancel).
pub fn run_speed_test() -> SpeedTestResult {
    run_speed_test_with_duration(8)
}

/// Preflight-probe public HTTP/1.1 download endpoints for HTTP 200 OK (avoids Cloudflare 429 rate limits).
fn select_http_download_endpoint() -> (&'static str, u16, &'static str, &'static str) {
    const CANDIDATES: &[(&str, u16, &str, &str)] = &[
        ("cachefly.cachefly.net", 80, "/100mb.test", "CacheFly Anycast"),
        ("speed.cloudflare.com", 80, "/__down?bytes=5000000", "Cloudflare Edge"),
        ("ipv4.download.thinkbroadband.com", 80, "/100MB.zip", "ThinkBroadband"),
    ];
    for &(host, port, path, label) in CANDIDATES {
        let Some(addr) = (host, port).to_socket_addrs().ok().and_then(|mut i| i.next()) else {
            continue;
        };
        let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(1800)) else {
            continue;
        };
        let _ = stream.set_read_timeout(Some(Duration::from_millis(1800)));
        let _ = stream.set_write_timeout(Some(Duration::from_millis(1200)));
        let req = format!(
            "HEAD {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: OpenStatMenus/0.2\r\nConnection: close\r\n\r\n"
        );
        if stream.write_all(req.as_bytes()).is_err() {
            continue;
        }
        let mut buf = [0u8; 256];
        if let Ok(n) = stream.read(&mut buf) {
            let line = String::from_utf8_lossy(&buf[..n]);
            if line.starts_with("HTTP/1.") && line.contains(" 200") {
                return (host, port, path, label);
            }
        }
    }
    CANDIDATES[0]
}

pub fn run_speed_test_with_duration(phase_secs: u32) -> SpeedTestResult {
    let phase_secs = phase_secs.clamp(3, 20);
    let streams = 4usize;
    let t0 = Instant::now();
    SPEED_CANCEL.store(false, Ordering::SeqCst);
    let (dl_host, dl_port, dl_path, dl_label) = select_http_download_endpoint();
    update_speed_progress(|p| {
        *p = SpeedTestProgress {
            running: true,
            cancelled: false,
            phase: "ping".into(),
            pct: 2.0,
            elapsed_secs: 0.0,
            ..Default::default()
        };
    });

    // Phase 1: Latency & Jitter (6 probes)
    let ping = run_ping_tool(dl_host, 6);
    update_speed_progress(|p| {
        p.latency_ms = ping.avg_ms;
        p.jitter_ms = ping.jitter_ms;
        p.pct = 8.0;
        p.elapsed_secs = t0.elapsed().as_secs_f64();
        p.phase = "download".into();
    });

    // Phase 2: Sustained 4-stream Download (phase_secs seconds)
    let (download_mbps, dl_bps, dl_samples, dl_bytes) = if SPEED_CANCEL.load(Ordering::Relaxed) {
        (None, 0.0, Vec::new(), 0)
    } else {
        measure_http_download_sustained(dl_host, dl_port, dl_path, streams, phase_secs, t0)
    };

    // Phase 3: Sustained 4-stream Upload (phase_secs seconds)
    update_speed_progress(|p| {
        p.phase = "upload".into();
        p.pct = 54.0;
        p.elapsed_secs = t0.elapsed().as_secs_f64();
    });
    let (upload_mbps, ul_bps, ul_samples, _ul_bytes) = if SPEED_CANCEL.load(Ordering::Relaxed) {
        (None, 0.0, Vec::new(), 0)
    } else {
        measure_http_upload_sustained("speed.cloudflare.com", 80, streams, phase_secs, dl_bytes, t0)
    };

    let was_cancelled = SPEED_CANCEL.load(Ordering::Relaxed);
    update_speed_progress(|p| {
        p.running = false;
        p.cancelled = was_cancelled;
        p.phase = "done".into();
        p.pct = 100.0;
        p.elapsed_secs = t0.elapsed().as_secs_f64();
        if let Some(d) = download_mbps {
            p.current_down_mbps = d;
        }
        if let Some(u) = upload_mbps {
            p.current_up_mbps = u;
        }
    });

    let err = if was_cancelled {
        Some("Speed test cancelled".to_string())
    } else if download_mbps.is_none() && upload_mbps.is_none() {
        Some(format!("Unable to reach {dl_host}"))
    } else {
        None
    };

    SpeedTestResult {
        latency_ms: ping.avg_ms,
        jitter_ms: ping.jitter_ms,
        download_mbps,
        upload_mbps,
        download_bytes_per_sec: dl_bps,
        upload_bytes_per_sec: ul_bps,
        download_samples_mbps: dl_samples,
        upload_samples_mbps: ul_samples,
        server: format!("{dl_label} ({streams}x · {phase_secs}s)"),
        elapsed_ms: t0.elapsed().as_millis() as u64,
        error: err,
    }
}

fn measure_http_download_sustained(
    host: &str,
    port: u16,
    path: &str,
    streams: usize,
    duration_secs: u32,
    test_t0: Instant,
) -> (Option<f64>, f64, Vec<f64>, u64) {
    let Some(addr) = (host, port).to_socket_addrs().ok().and_then(|mut i| i.next()) else {
        return (None, 0.0, Vec::new(), 0);
    };
    let host_owned = host.to_string();
    let path_owned = path.to_string();
    let stop = Arc::new(AtomicBool::new(false));
    let total_bytes = Arc::new(AtomicU64::new(0));
    let mut handles = Vec::with_capacity(streams);

    let phase_start = Instant::now();
    for _ in 0..streams {
        let stop_c = Arc::clone(&stop);
        let bytes_c = Arc::clone(&total_bytes);
        let h_c = host_owned.clone();
        let p_c = path_owned.clone();
        handles.push(thread::spawn(move || {
            let req = format!(
                "GET {p_c} HTTP/1.1\r\nHost: {h_c}\r\nUser-Agent: OpenStatMenus/0.2\r\nConnection: close\r\n\r\n"
            );
            let mut buf = vec![0u8; 65536];
            while !stop_c.load(Ordering::Relaxed) && !SPEED_CANCEL.load(Ordering::Relaxed) {
                let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(2500)) else {
                    thread::sleep(Duration::from_millis(120));
                    continue;
                };
                let _ = stream.set_nodelay(true);
                let _ = stream.set_read_timeout(Some(Duration::from_millis(400)));
                let _ = stream.set_write_timeout(Some(Duration::from_millis(2000)));
                if stream.write_all(req.as_bytes()).is_err() {
                    continue;
                }
                let mut hdr_done = false;
                let mut hdr_tail: Vec<u8> = Vec::with_capacity(512);
                while !stop_c.load(Ordering::Relaxed) && !SPEED_CANCEL.load(Ordering::Relaxed) {
                    match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            if hdr_done {
                                bytes_c.fetch_add(n as u64, Ordering::Relaxed);
                            } else {
                                let prev_len = hdr_tail.len();
                                hdr_tail.extend_from_slice(&buf[..n]);
                                if let Some(pos) = hdr_tail.windows(4).position(|w| w == b"\r\n\r\n") {
                                    let hdr_str = String::from_utf8_lossy(&hdr_tail[..pos]);
                                    if let Some(first_line) = hdr_str.lines().next() {
                                        if !first_line.contains(" 200") {
                                            thread::sleep(Duration::from_millis(250));
                                            break;
                                        }
                                    }
                                    hdr_done = true;
                                    let body_in_chunk = hdr_tail.len().saturating_sub(pos + 4);
                                    if body_in_chunk > 0 {
                                        bytes_c.fetch_add(body_in_chunk as u64, Ordering::Relaxed);
                                    }
                                    hdr_tail.clear();
                                } else if prev_len > 8192 {
                                    // Unlikely huge header: treat as body
                                    hdr_done = true;
                                    bytes_c.fetch_add(n as u64, Ordering::Relaxed);
                                    hdr_tail.clear();
                                }
                            }
                        }
                        Err(ref e)
                            if e.kind() == std::io::ErrorKind::WouldBlock
                                || e.kind() == std::io::ErrorKind::TimedOut =>
                        {
                            continue;
                        }
                        Err(_) => break,
                    }
                }
                let _ = stream.shutdown(std::net::Shutdown::Both);
            }
        }));
    }

    let total_ticks = (duration_secs as usize) * 4;
    let warmup_ticks = 6usize; // 1.5s TCP slow-start warm-up excluded from steady-state average
    let mut samples = Vec::with_capacity(total_ticks);
    let mut prev_b = 0u64;
    let mut prev_t = Instant::now();
    let mut steady_start_b = 0u64;
    let mut steady_start_t: Option<Instant> = None;

    for tick in 1..=total_ticks {
        if SPEED_CANCEL.load(Ordering::Relaxed) {
            break;
        }
        thread::sleep(Duration::from_millis(250));
        let now = Instant::now();
        let dt = now.duration_since(prev_t).as_secs_f64().max(0.05);
        prev_t = now;
        let cur_b = total_bytes.load(Ordering::Relaxed);
        let delta = cur_b.saturating_sub(prev_b);
        prev_b = cur_b;

        if tick == warmup_ticks {
            steady_start_b = cur_b;
            steady_start_t = Some(now);
        }

        let inst_mbps = ((delta as f64 * 8.0) / (dt * 1_000_000.0) * 10.0).round() / 10.0;
        samples.push(inst_mbps);

        let cur_avg = if let Some(st) = steady_start_t {
            let sdt = now.duration_since(st).as_secs_f64();
            if sdt >= 0.45 && cur_b > steady_start_b {
                ((cur_b - steady_start_b) as f64 * 8.0) / (sdt * 1_000_000.0)
            } else {
                (cur_b as f64 * 8.0) / (phase_start.elapsed().as_secs_f64().max(0.05) * 1_000_000.0)
            }
        } else {
            (cur_b as f64 * 8.0) / (phase_start.elapsed().as_secs_f64().max(0.05) * 1_000_000.0)
        };

        let pct = 8.0 + (tick as f64 / total_ticks.max(1) as f64) * 46.0;
        update_speed_progress(|p| {
            p.pct = pct.min(54.0);
            p.elapsed_secs = test_t0.elapsed().as_secs_f64();
            p.current_down_mbps = (cur_avg * 100.0).round() / 100.0;
            p.bytes_transferred = cur_b;
            p.download_samples_mbps.push(inst_mbps);
        });
    }

    stop.store(true, Ordering::SeqCst);
    for h in handles {
        let _ = h.join();
    }

    let final_b = total_bytes.load(Ordering::Relaxed);
    let total_secs = phase_start.elapsed().as_secs_f64().max(0.05);
    if final_b < 4096 {
        return (None, 0.0, samples, final_b);
    }
    let bps = if let Some(st) = steady_start_t {
        let sdt = st.elapsed().as_secs_f64();
        if sdt >= 1.0 && final_b > steady_start_b + 8192 {
            (final_b - steady_start_b) as f64 / sdt
        } else {
            final_b as f64 / total_secs
        }
    } else {
        final_b as f64 / total_secs
    };
    let mbps = (bps * 8.0 / 1_000_000.0 * 100.0).round() / 100.0;
    if samples.is_empty() {
        samples.push(mbps);
    }
    (Some(mbps), bps, samples, final_b)
}

fn measure_http_upload_sustained(
    host: &str,
    port: u16,
    streams: usize,
    duration_secs: u32,
    prior_bytes: u64,
    test_t0: Instant,
) -> (Option<f64>, f64, Vec<f64>, u64) {
    let Some(addr) = (host, port).to_socket_addrs().ok().and_then(|mut i| i.next()) else {
        return (None, 0.0, Vec::new(), 0);
    };
    let host_owned = host.to_string();
    let stop = Arc::new(AtomicBool::new(false));
    let total_bytes = Arc::new(AtomicU64::new(0));
    let mut handles = Vec::with_capacity(streams);

    let phase_start = Instant::now();
    for _ in 0..streams {
        let stop_c = Arc::clone(&stop);
        let bytes_c = Arc::clone(&total_bytes);
        let h_c = host_owned.clone();
        handles.push(thread::spawn(move || {
            let chunk_total: usize = 10_000_000;
            let hdr = format!(
                "POST /__up HTTP/1.1\r\nHost: {h_c}\r\nUser-Agent: OpenStatMenus/0.2\r\nContent-Length: {chunk_total}\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n"
            );
            let buf = vec![0x5Au8; 65536];
            while !stop_c.load(Ordering::Relaxed) && !SPEED_CANCEL.load(Ordering::Relaxed) {
                let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(2500)) else {
                    thread::sleep(Duration::from_millis(120));
                    continue;
                };
                let _ = stream.set_nodelay(true);
                let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
                let _ = stream.set_read_timeout(Some(Duration::from_millis(300)));
                if stream.write_all(hdr.as_bytes()).is_err() {
                    continue;
                }
                let mut sent = 0usize;
                while sent < chunk_total
                    && !stop_c.load(Ordering::Relaxed)
                    && !SPEED_CANCEL.load(Ordering::Relaxed)
                {
                    let to_send = (chunk_total - sent).min(buf.len());
                    match stream.write(&buf[..to_send]) {
                        Ok(0) => break,
                        Ok(n) => {
                            sent += n;
                            bytes_c.fetch_add(n as u64, Ordering::Relaxed);
                        }
                        Err(ref e)
                            if e.kind() == std::io::ErrorKind::WouldBlock
                                || e.kind() == std::io::ErrorKind::TimedOut =>
                        {
                            continue;
                        }
                        Err(_) => break,
                    }
                }
                let _ = stream.flush();
                let _ = stream.shutdown(std::net::Shutdown::Both);
            }
        }));
    }

    let total_ticks = (duration_secs as usize) * 4;
    let warmup_ticks = 6usize; // 1.5s TCP slow-start warm-up excluded from steady-state average
    let mut samples = Vec::with_capacity(total_ticks);
    let mut prev_b = 0u64;
    let mut prev_t = Instant::now();
    let mut steady_start_b = 0u64;
    let mut steady_start_t: Option<Instant> = None;

    for tick in 1..=total_ticks {
        if SPEED_CANCEL.load(Ordering::Relaxed) {
            break;
        }
        thread::sleep(Duration::from_millis(250));
        let now = Instant::now();
        let dt = now.duration_since(prev_t).as_secs_f64().max(0.05);
        prev_t = now;
        let cur_b = total_bytes.load(Ordering::Relaxed);
        let delta = cur_b.saturating_sub(prev_b);
        prev_b = cur_b;

        if tick == warmup_ticks {
            steady_start_b = cur_b;
            steady_start_t = Some(now);
        }

        let inst_mbps = ((delta as f64 * 8.0) / (dt * 1_000_000.0) * 10.0).round() / 10.0;
        samples.push(inst_mbps);

        let cur_avg = if let Some(st) = steady_start_t {
            let sdt = now.duration_since(st).as_secs_f64();
            if sdt >= 0.45 && cur_b > steady_start_b {
                ((cur_b - steady_start_b) as f64 * 8.0) / (sdt * 1_000_000.0)
            } else {
                (cur_b as f64 * 8.0) / (phase_start.elapsed().as_secs_f64().max(0.05) * 1_000_000.0)
            }
        } else {
            (cur_b as f64 * 8.0) / (phase_start.elapsed().as_secs_f64().max(0.05) * 1_000_000.0)
        };

        let pct = 54.0 + (tick as f64 / total_ticks.max(1) as f64) * 45.0;
        update_speed_progress(|p| {
            p.pct = pct.min(99.0);
            p.elapsed_secs = test_t0.elapsed().as_secs_f64();
            p.current_up_mbps = (cur_avg * 100.0).round() / 100.0;
            p.bytes_transferred = prior_bytes.saturating_add(cur_b);
            p.upload_samples_mbps.push(inst_mbps);
        });
    }

    stop.store(true, Ordering::SeqCst);
    for h in handles {
        let _ = h.join();
    }

    let final_b = total_bytes.load(Ordering::Relaxed);
    let total_secs = phase_start.elapsed().as_secs_f64().max(0.05);
    if final_b < 4096 {
        return (None, 0.0, samples, final_b);
    }
    let bps = if let Some(st) = steady_start_t {
        let sdt = st.elapsed().as_secs_f64();
        if sdt >= 1.0 && final_b > steady_start_b + 8192 {
            (final_b - steady_start_b) as f64 / sdt
        } else {
            final_b as f64 / total_secs
        }
    } else {
        final_b as f64 / total_secs
    };
    let mbps = (bps * 8.0 / 1_000_000.0 * 100.0).round() / 100.0;
    if samples.is_empty() {
        samples.push(mbps);
    }
    (Some(mbps), bps, samples, final_b)
}

/// Unified JSON dispatcher for FFI (iOS/macOS/Android), GNOME daemon, and CLI.
///
/// Supported actions:
/// - `"info"` -> `NetworkAnalyzerInfo`
/// - `"report"` -> `{"report": "..."}`
/// - `"external_ip"` -> `ExternalIpResult`
/// - `"mac"` (`arg1`: MAC address) -> `MacLookupResult`
/// - `"ipcalc"` (`arg1`: IP/CIDR, `arg2`: optional child prefix, `arg3`: `"supernet|member"`) -> `IpCalcResult`
/// - `"lan"` (`arg1`: optional subnet) -> `LanScanResult`
/// - `"bonjour"` (`arg1`: optional timeout ms) -> `BonjourScanResult`
/// - `"upnp"` (`arg1`: optional timeout ms) -> `UpnpScanResult`
/// - `"ping"` (`arg1`: host, `arg2`: optional count) -> `PingToolResult`
/// - `"dns"` (`arg1`: host, `arg2`: record type, `arg3`: optional DNS server) -> `DnsLookupResult`
/// - `"ports"` (`arg1`: host) -> `PortScanResult`
/// - `"whois"` (`arg1`: query) -> `WhoisResult`
/// - `"route"` (`arg1`: host) -> `TracerouteResult`
/// - `"speed"` -> `SpeedTestResult`
pub fn dispatch_net_analyzer_json(action: &str, arg1: &str, arg2: &str, arg3: &str) -> String {
    match action.trim().to_ascii_lowercase().as_str() {
        "info" => serde_json::to_string(&collect_network_info()),
        "report" => {
            let info = collect_network_info();
            serde_json::to_string(&serde_json::json!({ "report": format_network_info_report(&info) }))
        }
        "external_ip" | "extip" => serde_json::to_string(&fetch_external_ips()),
        "mac" => serde_json::to_string(&lookup_mac(arg1)),
        "ipcalc" | "ip" => {
            let sub_p = arg2.trim().parse::<u8>().ok();
            let (sup, mem) = if let Some((a, b)) = arg3.split_once('|') {
                (
                    if a.trim().is_empty() { None } else { Some(a.trim()) },
                    if b.trim().is_empty() { None } else { Some(b.trim()) },
                )
            } else if !arg3.trim().is_empty() {
                (Some(arg3.trim()), None)
            } else {
                (None, None)
            };
            serde_json::to_string(&calculate_ip(arg1, sub_p, sup, mem))
        }
        "lan" => {
            let ov = if arg1.trim().is_empty() { None } else { Some(arg1.trim()) };
            serde_json::to_string(&scan_lan_devices(ov))
        }
        "lan_progress" => serde_json::to_string(&get_lan_scan_progress()),
        "lan_cancel" => {
            cancel_lan_scan();
            serde_json::to_string(&serde_json::json!({ "cancelled": true }))
        }
        "bonjour" | "mdns" => {
            let ms = arg1.trim().parse::<u64>().unwrap_or(1400);
            serde_json::to_string(&discover_bonjour_services(ms))
        }
        "upnp" | "ssdp" => {
            let ms = arg1.trim().parse::<u64>().unwrap_or(1500);
            serde_json::to_string(&discover_upnp_devices(ms))
        }
        "ping" | "ping_adv" => {
            // Supports both legacy `arg2 = "5"` and pro `arg2 = "count|proto|interval_ms|payload|df|port"`
            let parts: Vec<&str> = arg2.split('|').collect();
            let cnt = parts.first().and_then(|s| s.trim().parse::<usize>().ok()).unwrap_or(5);
            let proto = parts
                .get(1)
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .or_else(|| if !arg3.trim().is_empty() { Some(arg3.trim()) } else { None })
                .unwrap_or("ICMP");
            let interval = parts.get(2).and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(400);
            let payload = parts.get(3).and_then(|s| s.trim().parse::<u16>().ok()).unwrap_or(56);
            let df = parts.get(4).map(|s| s.trim() == "1" || s.trim().eq_ignore_ascii_case("true")).unwrap_or(false);
            let port = parts.get(5).and_then(|s| s.trim().parse::<u16>().ok()).unwrap_or(443);
            serde_json::to_string(&run_ping_advanced(arg1, cnt, proto, interval, payload, df, port))
        }
        "ping_progress" => serde_json::to_string(&get_ping_progress()),
        "ping_cancel" => {
            cancel_ping_tool();
            serde_json::to_string(&serde_json::json!({ "cancelled": true }))
        }
        "dns" => {
            let rt = if arg2.trim().is_empty() { "ALL" } else { arg2.trim() };
            let srv = if arg3.trim().is_empty() { None } else { Some(arg3.trim()) };
            serde_json::to_string(&run_dns_lookup(arg1, rt, srv))
        }
        "ports" | "portscan" => serde_json::to_string(&run_port_scan_mode(arg1, arg2)),
        "port_progress" => serde_json::to_string(&get_port_scan_progress()),
        "port_cancel" => {
            cancel_port_scan();
            serde_json::to_string(&serde_json::json!({ "cancelled": true }))
        }
        "whois" => serde_json::to_string(&run_whois(arg1)),
        "route" | "traceroute" => serde_json::to_string(&run_traceroute(arg1)),
        "geo" | "ipgeo" => serde_json::to_string(&lookup_ip_geo(arg1)),
        "speed" | "speedtest" => {
            if let Ok(sec) = arg1.trim().parse::<u32>() {
                serde_json::to_string(&run_speed_test_with_duration(sec))
            } else {
                serde_json::to_string(&run_speed_test())
            }
        }
        "speed_progress" => serde_json::to_string(&get_speed_test_progress()),
        "speed_cancel" => {
            cancel_speed_test();
            serde_json::to_string(&get_speed_test_progress())
        }
        "iperf3" => {
            // arg1: "host" or "host:port", arg2: "secs|parallel|mode" (mode: "both"|"download"|"upload"|"true"|"false"), arg3: optional port
            let (host, parsed_port) = if let Some((h, p)) = arg1.trim().rsplit_once(':') {
                (h.to_string(), p.parse::<u16>().unwrap_or(5201))
            } else {
                (arg1.trim().to_string(), arg3.trim().parse::<u16>().unwrap_or(5201))
            };
            let parts: Vec<&str> = arg2.split('|').collect();
            let duration_secs = parts.first().and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(4);
            let parallel = parts.get(1).and_then(|s| s.trim().parse::<u8>().ok()).unwrap_or(2);
            let raw_mode = parts.get(2).map(|s| s.trim().to_ascii_lowercase()).unwrap_or_else(|| "both".into());
            let (mode, reverse) = match raw_mode.as_str() {
                "both" | "bidir" | "full" => ("both".to_string(), false),
                "download" | "down" | "rev" | "reverse" | "r" | "1" | "true" => ("download".to_string(), true),
                "upload" | "up" | "send" | "0" | "false" => ("upload".to_string(), false),
                _ => ("both".to_string(), false),
            };
            serde_json::to_string(&crate::iperf3::run_iperf3_client(crate::iperf3::Iperf3Config {
                host,
                port: parsed_port,
                duration_secs,
                parallel,
                reverse,
                mode,
            }))
        }
        "iperf3_progress" => serde_json::to_string(&crate::iperf3::get_iperf3_progress()),
        "iperf3_cancel" => {
            crate::iperf3::cancel_iperf3();
            serde_json::to_string(&crate::iperf3::get_iperf3_progress())
        }
        "iperf3_server_start" => {
            let port = arg1.trim().parse::<u16>().unwrap_or(5201);
            serde_json::to_string(&crate::iperf3::start_iperf3_server(port))
        }
        "iperf3_server_stop" => serde_json::to_string(&crate::iperf3::stop_iperf3_server()),
        "iperf3_server_status" => serde_json::to_string(&crate::iperf3::iperf3_server_status()),
        other => Ok(serde_json::json!({ "error": format!("Unknown net analyzer action: {other}") }).to_string()),
    }
    .unwrap_or_else(|_| "{}".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_lookup_matches_ieee_and_oui() {
        let ubnt = lookup_mac("94:2a:6f:00:00:01");
        assert!(ubnt.valid);
        assert_eq!(ubnt.vendor, "Ubiquiti Inc");
        assert_eq!(ubnt.mac_type, "Unicast");
        assert_eq!(ubnt.administration, "Universally administered");

        let zero = lookup_mac("00:00:00:00:00:00");
        assert!(zero.valid);
        assert_eq!(zero.vendor, "XEROX CORPORATION");
        assert_eq!(zero.known_use, "Null address");
        assert_eq!(zero.ipv6_link_local, "fe80::200:ff:fe00:0");
        assert_eq!(zero.slap_quadrant, "N/A");
    }

    #[test]
    fn ip_calculator_ipv4_and_ipv6_exact() {
        let res = calculate_ip("198.51.100.20/24", Some(25), Some("198.51.101.1/24"), Some("198.51.100.99"));
        assert!(res.valid);
        assert_eq!(res.network_cidr, "198.51.100.0/24");
        assert_eq!(res.subnet_mask, "255.255.255.0");
        assert_eq!(res.wildcard_mask, "0.0.0.255");
        assert_eq!(res.broadcast, "198.51.100.255");
        assert_eq!(res.first_host, "198.51.100.1");
        assert_eq!(res.last_host, "198.51.100.254");
        assert_eq!(res.usable_hosts, "254");
        assert_eq!(res.total_addresses, "256");
        assert_eq!(res.hexadecimal, "0xC6336414");
        assert_eq!(res.decimal, "3,325,256,724");
        assert_eq!(res.reverse_dns, "20.100.51.198.in-addr.arpa");
        assert_eq!(res.ipv4_mapped, "::ffff:198.51.100.20");
        assert_eq!(res.six_to_four, "2002:c633:6414::/48");
        assert_eq!(res.nat64, "64:ff9b::c633:6414");
        assert_eq!(res.subnets.len(), 2);
        assert_eq!(res.supernet.as_deref(), Some("198.51.100.0/23"));
        assert_eq!(res.membership_result, Some(true));

        let v6 = calculate_ip("2001:db8:85a3::8a2e:370:7334/64", None, None, Some("2001:db8:85a3::1"));
        assert!(v6.valid);
        assert!(v6.is_ipv6);
        assert_eq!(v6.membership_result, Some(true));
    }

    #[test]
    fn collects_live_network_analyzer_info() {
        let info = collect_network_info();
        assert!(!info.interfaces.is_empty());
        let report = format_network_info_report(&info);
        assert!(report.contains("Connection"));
        assert!(report.contains("Wi-Fi Information"));
    }

    #[test]
    fn ping_advanced_and_dispatcher_regression() {
        let res = run_ping_advanced("127.0.0.1", 2, "ICMP", 120, 56, false, 443);
        assert_eq!(res.host, "127.0.0.1");
        assert!(res.sent >= 1);
        assert!(!res.quality_grade.is_empty());
        assert!(!res.packets.is_empty());

        let raw_ping = dispatch_net_analyzer_json("ping", "127.0.0.1", "2|ICMP|120|56|0|443", "");
        let v: serde_json::Value = serde_json::from_str(&raw_ping).expect("valid ping json");
        assert_eq!(v["host"], "127.0.0.1");

        let raw_alias = dispatch_net_analyzer_json("ping_adv", "127.0.0.1", "1|ICMP|120|56|0|443", "");
        let va: serde_json::Value = serde_json::from_str(&raw_alias).expect("valid ping_adv json");
        assert_eq!(va["host"], "127.0.0.1");

        for act in ["lan_progress", "lan_cancel", "ping_progress", "ping_cancel", "info", "report"] {
            let out = dispatch_net_analyzer_json(act, "", "", "");
            let parsed: serde_json::Value = serde_json::from_str(&out).expect("valid action json");
            assert!(parsed.get("error").is_none(), "action {act} returned error: {out}");
        }

        let geo_priv = lookup_ip_geo("192.168.1.1");
        assert!(geo_priv.is_private);
    }

    #[test]
    fn port_scanner_detects_local_ephemeral_listener_in_full_65k_mode() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
        let port = listener.local_addr().unwrap().port();
        let res = run_port_scan_mode("127.0.0.1", "all");
        assert_eq!(res.scanned_count, 65535);
        assert!(
            res.open_ports.iter().any(|p| p.port == port),
            "expected ephemeral listener :{port} in open_ports {:?}",
            res.open_ports.iter().map(|p| p.port).collect::<Vec<_>>()
        );
        drop(listener);
        for act in ["port_progress", "port_cancel"] {
            let out = dispatch_net_analyzer_json(act, "", "", "");
            let parsed: serde_json::Value = serde_json::from_str(&out).expect("valid port action json");
            assert!(parsed.get("error").is_none(), "action {act} returned error: {out}");
        }
    }

    #[test]
    fn parses_custom_lan_cidrs_and_ip_ranges() {
        let (ips26, lbl26) = parse_lan_scan_targets(Some("10.0.1.0/26"), None);
        assert_eq!(ips26.len(), 62);
        assert_eq!(lbl26, "10.0.1.0/26");
        assert_eq!(ips26[0], Ipv4Addr::new(10, 0, 1, 1));
        assert_eq!(*ips26.last().unwrap(), Ipv4Addr::new(10, 0, 1, 62));

        let (ips22, _) = parse_lan_scan_targets(Some("10.0.0.0/22"), None);
        assert_eq!(ips22.len(), 1022);

        let (ips_rng, _) = parse_lan_scan_targets(Some("192.168.1.10-50"), None);
        assert_eq!(ips_rng.len(), 41);
        assert_eq!(ips_rng[0], Ipv4Addr::new(192, 168, 1, 10));
        assert_eq!(*ips_rng.last().unwrap(), Ipv4Addr::new(192, 168, 1, 50));

        let (ips_multi, _) = parse_lan_scan_targets(Some("192.168.1.1-5, 10.0.0.1-3"), None);
        assert_eq!(ips_multi.len(), 8);

        let (ips_pfx, lbl_pfx) = parse_lan_scan_targets(Some("172.16.50"), None);
        assert_eq!(ips_pfx.len(), 254);
        assert_eq!(lbl_pfx, "172.16.50.0/24");
    }
}
