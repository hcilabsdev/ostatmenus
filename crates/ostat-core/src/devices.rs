use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
#[cfg(any(target_os = "linux", target_os = "windows"))]
use std::path::Path;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DeviceBus {
    Thunderbolt,
    Usb,
    Nvme,
    Pcie,
    Display,
    Audio,
    Bluetooth,
    Network,
    Share,
    Other,
}

impl DeviceBus {
    pub const ALL: &'static [DeviceBus] = &[
        DeviceBus::Thunderbolt,
        DeviceBus::Usb,
        DeviceBus::Nvme,
        DeviceBus::Pcie,
        DeviceBus::Display,
        DeviceBus::Audio,
        DeviceBus::Bluetooth,
        DeviceBus::Network,
        DeviceBus::Share,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DeviceBus::Thunderbolt => "Thunderbolt / USB4",
            DeviceBus::Usb => "USB",
            DeviceBus::Nvme => "NVMe Storage",
            DeviceBus::Pcie => "PCIe",
            DeviceBus::Display => "Displays",
            DeviceBus::Audio => "Audio",
            DeviceBus::Bluetooth => "Bluetooth",
            DeviceBus::Network => "Network",
            DeviceBus::Share => "Shared Drives",
            DeviceBus::Other => "Other",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            DeviceBus::Thunderbolt => "TB",
            DeviceBus::Usb => "USB",
            DeviceBus::Nvme => "NVMe",
            DeviceBus::Pcie => "PCIe",
            DeviceBus::Display => "DISP",
            DeviceBus::Audio => "AUD",
            DeviceBus::Bluetooth => "BT",
            DeviceBus::Network => "NET",
            DeviceBus::Share => "SHR",
            DeviceBus::Other => "DEV",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            DeviceBus::Thunderbolt => "thunderbolt",
            DeviceBus::Usb => "usb",
            DeviceBus::Nvme => "nvme",
            DeviceBus::Pcie => "pcie",
            DeviceBus::Display => "display",
            DeviceBus::Audio => "audio",
            DeviceBus::Bluetooth => "bluetooth",
            DeviceBus::Network => "network",
            DeviceBus::Share => "share",
            DeviceBus::Other => "other",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "tb" | "tb3" | "tb4" | "tb5" | "thunderbolt" | "usb4" => Some(DeviceBus::Thunderbolt),
            "usb" => Some(DeviceBus::Usb),
            "nvme" | "ssd" | "storage" => Some(DeviceBus::Nvme),
            "pci" | "pcie" => Some(DeviceBus::Pcie),
            "display" | "displays" | "disp" | "gpu" => Some(DeviceBus::Display),
            "audio" | "aud" | "sound" => Some(DeviceBus::Audio),
            "bt" | "bluetooth" => Some(DeviceBus::Bluetooth),
            "net" | "network" | "eth" | "wifi" => Some(DeviceBus::Network),
            "share" | "shares" | "smb" | "nfs" | "afp" | "webdav" | "nas" | "cifs" => Some(DeviceBus::Share),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FindingSeverity {
    Optimal,
    Info,
    Warn,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceFinding {
    pub severity: FindingSeverity,
    pub code: String,
    pub device_id: Option<String>,
    pub device_name: String,
    pub title: String,
    pub detail: String,
    pub recommendation: String,
    pub penalty: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceNode {
    pub id: String,
    pub parent_id: Option<String>,
    pub root_id: String,
    pub depth: u8,
    pub name: String,
    pub bus: DeviceBus,
    pub vendor: Option<String>,
    pub vendor_id: Option<String>,
    pub product_id: Option<String>,
    pub serial: Option<String>,
    pub location: Option<String>,
    pub driver: Option<String>,
    pub protocol: Option<String>,
    pub link_speed_label: Option<String>,
    pub negotiated_mbps: Option<f64>,
    pub capable_mbps: Option<f64>,
    pub power_ma: Option<u32>,
    pub is_hub: bool,
    pub is_removable: bool,
    pub connected: bool,
    pub high_bandwidth: bool,
    pub children_count: usize,
    pub bandwidth_share_count: usize,
    pub score: u8,
    pub grade: String,
    pub findings: Vec<DeviceFinding>,
    pub kv_details: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusSummary {
    pub bus: DeviceBus,
    pub label: String,
    pub count: usize,
    pub degraded_count: usize,
    pub avg_score: u8,
    pub grade: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceEventKind {
    Connected,
    Disconnected,
    LinkDowngrade,
    LinkUpgrade,
    GradeChange,
}

impl DeviceEventKind {
    pub fn label(self) -> &'static str {
        match self {
            DeviceEventKind::Connected => "Connected",
            DeviceEventKind::Disconnected => "Disconnected",
            DeviceEventKind::LinkDowngrade => "Link Downgrade",
            DeviceEventKind::LinkUpgrade => "Link Upgrade",
            DeviceEventKind::GradeChange => "Grade Change",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceHistoryEvent {
    pub timestamp: DateTime<Utc>,
    pub device_id: String,
    pub device_name: String,
    pub bus: DeviceBus,
    pub kind: DeviceEventKind,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceHistoryPoint {
    pub timestamp: DateTime<Utc>,
    pub score: u8,
    pub negotiated_mbps: Option<f64>,
    pub power_ma: Option<u32>,
    pub connected: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PersistedDeviceHistory {
    pub last_seen_names: HashMap<String, (String, DeviceBus)>,
    pub last_seen_mbps: HashMap<String, f64>,
    pub last_seen_score: HashMap<String, u8>,
    pub points: BTreeMap<String, Vec<DeviceHistoryPoint>>,
    pub events: Vec<DeviceHistoryEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceSnapshot {
    pub timestamp: DateTime<Utc>,
    pub scan_ms: u64,
    pub devices: Vec<DeviceNode>,
    pub buses: Vec<BusSummary>,
    pub overall_score: u8,
    pub overall_grade: String,
    pub bottleneck_summary: String,
    pub total_devices: usize,
    pub optimal_count: usize,
    pub warn_count: usize,
    pub critical_count: usize,
    pub findings: Vec<DeviceFinding>,
    pub history_events: Vec<DeviceHistoryEvent>,
    pub device_history: BTreeMap<String, Vec<DeviceHistoryPoint>>,
}

pub fn score_to_grade(score: u8) -> &'static str {
    match score {
        90..=100 => "A",
        80..=89 => "B",
        70..=79 => "C",
        55..=69 => "D",
        _ => "F",
    }
}

pub fn format_mbps(mbps: f64) -> String {
    if mbps >= 1000.0 {
        let gbps = mbps / 1000.0;
        if (gbps - gbps.round()).abs() < 0.05 {
            format!("{:.0} Gb/s", gbps)
        } else {
            format!("{:.1} Gb/s", gbps)
        }
    } else if mbps >= 1.0 {
        format!("{:.0} Mb/s", mbps)
    } else {
        format!("{:.1} Mb/s", mbps)
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn parse_speed_mbps(raw: &str) -> Option<f64> {
    let s = raw.trim().to_ascii_lowercase();
    if s.is_empty() {
        return None;
    }
    let mut num_buf = String::new();
    let mut started = false;
    for ch in s.chars() {
        if ch.is_ascii_digit() || (ch == '.' && started) {
            num_buf.push(ch);
            started = true;
        } else if started {
            break;
        }
    }
    let val: f64 = num_buf.parse().ok()?;
    if s.contains("gb/s") || s.contains("gbps") || s.contains("gt/s") {
        Some(val * 1000.0)
    } else if s.contains("mb/s") || s.contains("mbps") {
        Some(val)
    } else if s.contains("kb/s") || s.contains("kbps") {
        Some(val / 1000.0)
    } else {
        None
    }
}

fn default_history_path() -> PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".config").join("ostatmenus").join("device_history.json")
}

pub fn load_device_history() -> PersistedDeviceHistory {
    let p = default_history_path();
    let Ok(raw) = std::fs::read_to_string(&p) else {
        return PersistedDeviceHistory::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

fn save_device_history(h: &PersistedDeviceHistory) {
    let p = default_history_path();
    if let Some(parent) = p.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string(h) {
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
}

fn sanitize_id(prefix: &str, raw: &str) -> String {
    let clean: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ':' {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = clean.trim_matches('_');
    if trimmed.is_empty() {
        format!("{prefix}:unknown")
    } else {
        format!("{prefix}:{trimmed}")
    }
}

fn push_kv(kv: &mut Vec<(String, String)>, k: &str, v: Option<&str>) {
    if let Some(val) = v {
        let t = val.trim();
        if !t.is_empty() {
            kv.push((k.to_string(), t.to_string()));
        }
    }
}

fn v_str<'a>(obj: &'a serde_json::Map<String, Value>, key: &str) -> Option<&'a str> {
    obj.get(key).and_then(|v| v.as_str()).map(|s| s.trim()).filter(|s| !s.is_empty())
}

/// Core grading engine: scores every node and the overall connection tree.
pub fn grade_connection_tree(devices: &mut [DeviceNode]) -> (u8, String, String, Vec<DeviceFinding>) {
    // Count children & high-bandwidth peers sharing each root controller.
    let mut children_map: HashMap<String, usize> = HashMap::new();
    let mut root_hbw_count: HashMap<String, usize> = HashMap::new();
    for d in devices.iter() {
        if let Some(pid) = &d.parent_id {
            *children_map.entry(pid.clone()).or_default() += 1;
        }
        if d.connected && d.high_bandwidth && !d.is_hub {
            *root_hbw_count.entry(d.root_id.clone()).or_default() += 1;
        }
    }

    let mut all_findings: Vec<DeviceFinding> = Vec::new();
    for d in devices.iter_mut() {
        d.children_count = children_map.get(&d.id).copied().unwrap_or(0);
        d.bandwidth_share_count = if d.high_bandwidth && !d.is_hub {
            root_hbw_count.get(&d.root_id).copied().unwrap_or(1)
        } else {
            0
        };
        d.findings.clear();
        let mut score: i32 = 100;

        if !d.connected {
            d.score = 100;
            d.grade = "—".to_string();
            continue;
        }

        // 1. Negotiated vs capable link speed ratio
        if let (Some(neg), Some(cap)) = (d.negotiated_mbps, d.capable_mbps) {
            if cap > 0.0 && neg < cap * 0.85 {
                let ratio = neg / cap;
                let (sev, pen, title) = if ratio < 0.25 {
                    (FindingSeverity::Critical, 40, "Severe Link Speed Downgrade")
                } else if ratio < 0.6 {
                    (FindingSeverity::Warn, 25, "Link Running Below Capability")
                } else {
                    (FindingSeverity::Info, 10, "Slightly Reduced Link Speed")
                };
                score -= pen as i32;
                let rec = match d.bus {
                    DeviceBus::Usb | DeviceBus::Thunderbolt => {
                        "Use a certified USB4/Thunderbolt or USB 3.2 Gen2 cable and connect directly to a host port."
                    }
                    DeviceBus::Pcie | DeviceBus::Nvme => {
                        "Reseat the card/drive or move it to a full-width native PCIe slot."
                    }
                    DeviceBus::Network => {
                        "Check Ethernet cable (Cat6+) and switch port negotiation speed."
                    }
                    _ => "Inspect cable, adapter, and upstream port capability.",
                };
                d.findings.push(DeviceFinding {
                    severity: sev,
                    code: "LINK_DOWNGRADE".to_string(),
                    device_id: Some(d.id.clone()),
                    device_name: d.name.clone(),
                    title: title.to_string(),
                    detail: format!(
                        "Negotiated {} vs {} capable ({:.0}% of peak).",
                        format_mbps(neg),
                        format_mbps(cap),
                        ratio * 100.0
                    ),
                    recommendation: rec.to_string(),
                    penalty: pen,
                });
            }
        }

        // 2. High-bandwidth device stuck on USB 2.0 (<= 480 Mbps)
        if d.bus == DeviceBus::Usb && d.high_bandwidth && !d.is_hub {
            if let Some(neg) = d.negotiated_mbps {
                if neg <= 485.0 {
                    score -= 32;
                    d.findings.push(DeviceFinding {
                        severity: FindingSeverity::Critical,
                        code: "USB2_BOTTLENECK".to_string(),
                        device_id: Some(d.id.clone()),
                        device_name: d.name.clone(),
                        title: "High-Bandwidth Device on USB 2.0".to_string(),
                        detail: format!(
                            "{} is limited to {} on a USB 2.0 link.",
                            d.name,
                            format_mbps(neg)
                        ),
                        recommendation: "Move to a direct USB 3.x (10 Gb/s) or Thunderbolt/USB4 port for up to 20–80× more headroom.".to_string(),
                        penalty: 32,
                    });
                }
            }
        }

        // 3. Shared root controller contention (multiple high-BW physical peers)
        if d.bus != DeviceBus::Share && d.high_bandwidth && !d.is_hub && d.bandwidth_share_count >= 2 {
            let peers = d.bandwidth_share_count - 1;
            let (sev, pen) = if peers >= 3 {
                (FindingSeverity::Warn, 20)
            } else if peers >= 2 {
                (FindingSeverity::Warn, 12)
            } else {
                (FindingSeverity::Info, 6)
            };
            score -= pen as i32;
            d.findings.push(DeviceFinding {
                severity: sev,
                code: "ROOT_CONTENTION".to_string(),
                device_id: Some(d.id.clone()),
                device_name: d.name.clone(),
                title: "Shared Root Controller Bandwidth".to_string(),
                detail: format!(
                    "Sharing upstream bus with {} other high-bandwidth device{}.",
                    peers,
                    if peers == 1 { "" } else { "s" }
                ),
                recommendation: "Spread displays, SSDs, and capture/network adapters across separate host ports.".to_string(),
                penalty: pen,
            });
        }

        // 4. Deep daisy-chain / hub hop depth
        if d.depth >= 4 {
            score -= 18;
            d.findings.push(DeviceFinding {
                severity: FindingSeverity::Warn,
                code: "DEEP_CHAIN".to_string(),
                device_id: Some(d.id.clone()),
                device_name: d.name.clone(),
                title: format!("Deep Daisy Chain ({} hops)", d.depth),
                detail: "Multiple intermediate hubs add latency and reduce scheduling reliability.".to_string(),
                recommendation: "Connect directly to the host or reduce intermediate hubs to 1–2 hops.".to_string(),
                penalty: 18,
            });
        } else if d.depth == 3 {
            score -= 8;
            d.findings.push(DeviceFinding {
                severity: FindingSeverity::Info,
                code: "CHAIN_DEPTH".to_string(),
                device_id: Some(d.id.clone()),
                device_name: d.name.clone(),
                title: "Nested Hub Connection (3 hops)".to_string(),
                detail: "Device passes through two intermediate hubs.".to_string(),
                recommendation: "Prefer a direct port for latency-sensitive audio or storage.".to_string(),
                penalty: 8,
            });
        }

        // 5. High bus power draw
        if let Some(ma) = d.power_ma {
            if ma >= 900 && d.depth >= 2 {
                score -= 10;
                d.findings.push(DeviceFinding {
                    severity: FindingSeverity::Warn,
                    code: "HIGH_BUS_POWER".to_string(),
                    device_id: Some(d.id.clone()),
                    device_name: d.name.clone(),
                    title: format!("High Bus Power Draw ({ma} mA)"),
                    detail: "Drawing high current downstream of a hub may cause brownouts or disconnects.".to_string(),
                    recommendation: "Use a powered dock/hub or attach directly to the host.".to_string(),
                    penalty: 10,
                });
            }
        }

        // 6. Shared drive protocol / encryption / free space checks
        if d.bus == DeviceBus::Share && !d.is_hub {
            let proto_l = d.protocol.as_deref().unwrap_or("").to_ascii_lowercase();
            let smb_ver = d
                .kv_details
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("SMB Version"))
                .map(|(_, v)| v.to_ascii_lowercase())
                .unwrap_or_default();
            if proto_l.contains("afp") {
                score -= 22;
                d.findings.push(DeviceFinding {
                    severity: FindingSeverity::Warn,
                    code: "LEGACY_AFP".to_string(),
                    device_id: Some(d.id.clone()),
                    device_name: d.name.clone(),
                    title: "Deprecated AFP Share Protocol".to_string(),
                    detail: "AFP is deprecated and lacks modern SMB 3.1.1 encryption & multichannel.".to_string(),
                    recommendation: "Re-mount or re-export this share over SMB 3.1.1.".to_string(),
                    penalty: 22,
                });
            } else if smb_ver.starts_with('1') || smb_ver.contains("1.0") {
                score -= 35;
                d.findings.push(DeviceFinding {
                    severity: FindingSeverity::Critical,
                    code: "LEGACY_SMB1".to_string(),
                    device_id: Some(d.id.clone()),
                    device_name: d.name.clone(),
                    title: "Insecure SMB 1.0 Protocol".to_string(),
                    detail: format!("Share is negotiated at SMB {smb_ver}."),
                    recommendation: "Upgrade server & mount to SMB 3.1.1 with encryption.".to_string(),
                    penalty: 35,
                });
            } else if smb_ver.starts_with('2') || smb_ver.contains("2.0") || smb_ver.contains("2.1") {
                score -= 14;
                d.findings.push(DeviceFinding {
                    severity: FindingSeverity::Warn,
                    code: "LEGACY_SMB2".to_string(),
                    device_id: Some(d.id.clone()),
                    device_name: d.name.clone(),
                    title: format!("Older SMB {smb_ver} Negotiation"),
                    detail: "SMB 2.x misses multichannel & modern encryption performance gains.".to_string(),
                    recommendation: "Enable SMB 3.x on the NAS/server for better throughput & security.".to_string(),
                    penalty: 14,
                });
            }
            if let Some((_, used_s)) = d.kv_details.iter().find(|(k, _)| k.eq_ignore_ascii_case("Used %")) {
                if let Ok(pct) = used_s.trim_end_matches('%').trim().parse::<f64>() {
                    if pct >= 97.0 {
                        score -= 30;
                        d.findings.push(DeviceFinding {
                            severity: FindingSeverity::Critical,
                            code: "SHARE_FULL".to_string(),
                            device_id: Some(d.id.clone()),
                            device_name: d.name.clone(),
                            title: format!("Shared Drive Critically Full ({pct:.0}%)"),
                            detail: "Very low free space can stall writes and corrupt snapshots.".to_string(),
                            recommendation: "Free space or expand the remote share quota immediately.".to_string(),
                            penalty: 30,
                        });
                    } else if pct >= 90.0 {
                        score -= 15;
                        d.findings.push(DeviceFinding {
                            severity: FindingSeverity::Warn,
                            code: "SHARE_LOW_SPACE".to_string(),
                            device_id: Some(d.id.clone()),
                            device_name: d.name.clone(),
                            title: format!("Shared Drive Running Low ({pct:.0}% used)"),
                            detail: "Less than 10% free capacity remains on this shared volume.".to_string(),
                            recommendation: "Clean up old files or expand the volume.".to_string(),
                            penalty: 15,
                        });
                    }
                }
            }
            if let Some((_, enc)) = d.kv_details.iter().find(|(k, _)| k.eq_ignore_ascii_case("Signing")) {
                if enc.eq_ignore_ascii_case("off") || enc.eq_ignore_ascii_case("false") || enc.eq_ignore_ascii_case("no") {
                    score -= 6;
                    d.findings.push(DeviceFinding {
                        severity: FindingSeverity::Info,
                        code: "SMB_UNSIGNED".to_string(),
                        device_id: Some(d.id.clone()),
                        device_name: d.name.clone(),
                        title: "SMB Signing Disabled".to_string(),
                        detail: "Packets on this SMB session are not cryptographically signed.".to_string(),
                        recommendation: "Enable SMB signing/encryption on trusted or shared LANs.".to_string(),
                        penalty: 6,
                    });
                }
            }
        }

        let final_score = score.clamp(0, 100) as u8;
        d.score = final_score;
        d.grade = score_to_grade(final_score).to_string();
        for f in &d.findings {
            all_findings.push(f.clone());
        }
    }

    // Sort findings by penalty descending.
    all_findings.sort_by(|a, b| b.penalty.cmp(&a.penalty));

    // Roll up overall tree score (70% average connected score + 30% worst device score).
    let connected_scores: Vec<u8> = devices
        .iter()
        .filter(|d| d.connected)
        .map(|d| d.score)
        .collect();
    if connected_scores.is_empty() {
        return (100, "A".to_string(), "No active devices enumerated".to_string(), all_findings);
    }
    let avg = connected_scores.iter().map(|&s| s as f64).sum::<f64>() / connected_scores.len() as f64;
    let worst = *connected_scores.iter().min().unwrap_or(&100) as f64;
    let overall = (avg * 0.7 + worst * 0.3).round().clamp(0.0, 100.0) as u8;
    let grade = score_to_grade(overall).to_string();
    let bottleneck = if let Some(top) = all_findings.first() {
        format!("{}: {}", top.device_name, top.title)
    } else {
        "All enumerated links running optimally".to_string()
    };
    (overall, grade, bottleneck, all_findings)
}

fn build_bus_summaries(devices: &[DeviceNode]) -> Vec<BusSummary> {
    let mut out = Vec::new();
    for &bus in DeviceBus::ALL {
        let items: Vec<&DeviceNode> = devices.iter().filter(|d| d.bus == bus && d.connected).collect();
        if items.is_empty() {
            continue;
        }
        let degraded = items.iter().filter(|d| d.score < 85).count();
        let avg = (items.iter().map(|d| d.score as f64).sum::<f64>() / items.len() as f64).round() as u8;
        out.push(BusSummary {
            bus,
            label: bus.label().to_string(),
            count: items.len(),
            degraded_count: degraded,
            avg_score: avg,
            grade: score_to_grade(avg).to_string(),
        });
    }
    out
}

pub fn update_device_history(
    devices: &[DeviceNode],
    now: DateTime<Utc>,
    hist: &mut PersistedDeviceHistory,
) {
    let mut current_ids: HashSet<String> = HashSet::new();
    let is_first_run = hist.last_seen_names.is_empty();

    for d in devices {
        if !d.connected {
            continue;
        }
        current_ids.insert(d.id.clone());

        if !is_first_run && !hist.last_seen_names.contains_key(&d.id) {
            hist.events.push(DeviceHistoryEvent {
                timestamp: now,
                device_id: d.id.clone(),
                device_name: d.name.clone(),
                bus: d.bus,
                kind: DeviceEventKind::Connected,
                detail: d
                    .link_speed_label
                    .clone()
                    .unwrap_or_else(|| format!("{} enumerated", d.bus.short())),
            });
        }

        if let Some(neg) = d.negotiated_mbps {
            if let Some(&prev_mbps) = hist.last_seen_mbps.get(&d.id) {
                if prev_mbps > 0.0 && neg < prev_mbps * 0.8 {
                    hist.events.push(DeviceHistoryEvent {
                        timestamp: now,
                        device_id: d.id.clone(),
                        device_name: d.name.clone(),
                        bus: d.bus,
                        kind: DeviceEventKind::LinkDowngrade,
                        detail: format!("{} → {}", format_mbps(prev_mbps), format_mbps(neg)),
                    });
                } else if prev_mbps > 0.0 && neg > prev_mbps * 1.2 {
                    hist.events.push(DeviceHistoryEvent {
                        timestamp: now,
                        device_id: d.id.clone(),
                        device_name: d.name.clone(),
                        bus: d.bus,
                        kind: DeviceEventKind::LinkUpgrade,
                        detail: format!("{} → {}", format_mbps(prev_mbps), format_mbps(neg)),
                    });
                }
            }
            hist.last_seen_mbps.insert(d.id.clone(), neg);
        }

        if let Some(&prev_score) = hist.last_seen_score.get(&d.id) {
            let prev_g = score_to_grade(prev_score);
            let cur_g = score_to_grade(d.score);
            if prev_g != cur_g {
                hist.events.push(DeviceHistoryEvent {
                    timestamp: now,
                    device_id: d.id.clone(),
                    device_name: d.name.clone(),
                    bus: d.bus,
                    kind: DeviceEventKind::GradeChange,
                    detail: format!("{prev_g} ({prev_score}) → {cur_g} ({})", d.score),
                });
            }
        }
        hist.last_seen_score.insert(d.id.clone(), d.score);
        hist.last_seen_names.insert(d.id.clone(), (d.name.clone(), d.bus));

        let series = hist.points.entry(d.id.clone()).or_default();
        series.push(DeviceHistoryPoint {
            timestamp: now,
            score: d.score,
            negotiated_mbps: d.negotiated_mbps,
            power_ma: d.power_ma,
            connected: d.connected,
        });
        if series.len() > 120 {
            let drain = series.len() - 120;
            series.drain(0..drain);
        }
    }

    if !is_first_run {
        let prev_keys: Vec<String> = hist.last_seen_names.keys().cloned().collect();
        for id in prev_keys {
            if !current_ids.contains(&id) {
                if let Some((name, bus)) = hist.last_seen_names.remove(&id) {
                    hist.events.push(DeviceHistoryEvent {
                        timestamp: now,
                        device_id: id.clone(),
                        device_name: name,
                        bus,
                        kind: DeviceEventKind::Disconnected,
                        detail: "Removed from bus".to_string(),
                    });
                }
            }
        }
    }

    if hist.events.len() > 200 {
        let drain = hist.events.len() - 200;
        hist.events.drain(0..drain);
    }
}

/// Samples all host device enumerations, grades the connection tree, and updates persistent historics.
pub fn sample_devices() -> DeviceSnapshot {
    let t0 = Instant::now();
    let now = Utc::now();
    let mut devices = collect_platform_devices();
    let (overall_score, overall_grade, bottleneck_summary, findings) = grade_connection_tree(&mut devices);
    let buses = build_bus_summaries(&devices);
    let optimal_count = devices.iter().filter(|d| d.connected && d.score >= 90).count();
    let warn_count = devices.iter().filter(|d| d.connected && (70..90).contains(&d.score)).count();
    let critical_count = devices.iter().filter(|d| d.connected && d.score < 70).count();
    let total_devices = devices.iter().filter(|d| d.connected).count();

    let mut hist = load_device_history();
    update_device_history(&devices, now, &mut hist);
    save_device_history(&hist);

    let mut events = hist.events.clone();
    events.reverse(); // newest first

    DeviceSnapshot {
        timestamp: now,
        scan_ms: t0.elapsed().as_millis() as u64,
        devices,
        buses,
        overall_score,
        overall_grade,
        bottleneck_summary,
        total_devices,
        optimal_count,
        warn_count,
        critical_count,
        findings,
        history_events: events,
        device_history: hist.points,
    }
}

/// Read-only helper returning the latest persisted events without running a fresh scan.
pub fn recent_device_events(limit: usize) -> Vec<DeviceHistoryEvent> {
    let mut events = load_device_history().events;
    events.reverse();
    events.truncate(limit);
    events
}

// ---------------------------------------------------------------------------
// macOS Collector (system_profiler JSON)
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
fn collect_platform_devices() -> Vec<DeviceNode> {
    use std::process::Command;

    let out = Command::new("system_profiler")
        .args([
            "SPThunderboltDataType",
            "SPUSBHostDataType",
            "SPUSBDataType",
            "SPNVMeDataType",
            "SPPCIDataType",
            "SPDisplaysDataType",
            "SPAudioDataType",
            "SPBluetoothDataType",
            "-json",
        ])
        .output();

    let Ok(output) = out else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let Ok(root) = serde_json::from_slice::<Value>(&output.stdout) else {
        return Vec::new();
    };

    let mut devices = Vec::new();
    if let Some(arr) = root.get("SPThunderboltDataType").and_then(|v| v.as_array()) {
        for item in arr {
            parse_tb_node(item, None, None, 0, &mut devices);
        }
    }
    if let Some(arr) = root.get("SPUSBHostDataType").and_then(|v| v.as_array()) {
        for item in arr {
            parse_usb_node(item, None, None, 0, &mut devices);
        }
    }
    if let Some(arr) = root.get("SPUSBDataType").and_then(|v| v.as_array()) {
        for item in arr {
            let loc = item.get("USBKeyLocationID").and_then(|v| v.as_str()).unwrap_or("");
            if !loc.is_empty() && devices.iter().any(|d| d.bus == DeviceBus::Usb && d.location.as_deref() == Some(loc)) {
                continue;
            }
            parse_usb_node(item, None, None, 0, &mut devices);
        }
    }
    if let Some(arr) = root.get("SPNVMeDataType").and_then(|v| v.as_array()) {
        for item in arr {
            parse_nvme_node(item, None, None, 0, &mut devices);
        }
    }
    if let Some(arr) = root.get("SPPCIDataType").and_then(|v| v.as_array()) {
        for item in arr {
            parse_pci_node(item, &mut devices);
        }
    }
    if let Some(arr) = root.get("SPDisplaysDataType").and_then(|v| v.as_array()) {
        for item in arr {
            parse_display_node(item, &mut devices);
        }
    }
    if let Some(arr) = root.get("SPAudioDataType").and_then(|v| v.as_array()) {
        for item in arr {
            parse_audio_node(item, &mut devices);
        }
    }
    if let Some(arr) = root.get("SPBluetoothDataType").and_then(|v| v.as_array()) {
        for item in arr {
            parse_bt_root(item, &mut devices);
        }
    }
    collect_shared_drives_macos(&mut devices);
    devices
}

#[cfg(target_os = "macos")]
fn collect_shared_drives_macos(out: &mut Vec<DeviceNode>) {
    use std::process::Command;

    let mount_out = Command::new("mount").output().ok();
    let mount_txt = mount_out
        .as_ref()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();

    let smb_attrs = parse_smbutil_statshares(
        &Command::new("smbutil")
            .args(["statshares", "-a"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
            .unwrap_or_default(),
    );

    let local_exports = parse_macos_sharing_list(
        &Command::new("sharing")
            .arg("-l")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
            .unwrap_or_default(),
    );

    let mut children = parse_unix_share_mounts(&mount_txt, &smb_attrs, true);
    children.extend(local_exports);

    if children.is_empty() {
        return;
    }
    let root_id = sanitize_id("share", "root");
    out.push(DeviceNode {
        id: root_id.clone(),
        parent_id: None,
        root_id: root_id.clone(),
        depth: 0,
        name: "Shared Drives".to_string(),
        bus: DeviceBus::Share,
        vendor: None,
        vendor_id: None,
        product_id: None,
        serial: None,
        location: None,
        driver: Some("VFS / SMB".to_string()),
        protocol: Some("Network & Local Shares".to_string()),
        link_speed_label: Some(format!("{} share{}", children.len(), if children.len() == 1 { "" } else { "s" })),
        negotiated_mbps: None,
        capable_mbps: None,
        power_ma: None,
        is_hub: true,
        is_removable: false,
        connected: true,
        high_bandwidth: false,
        children_count: children.len(),
        bandwidth_share_count: 0,
        score: 100,
        grade: "A".to_string(),
        findings: Vec::new(),
        kv_details: vec![("Subsystems".to_string(), "SMB, NFS, AFP, WebDAV, Local Exports".to_string())],
    });
    for mut d in children {
        d.parent_id = Some(root_id.clone());
        d.root_id = root_id.clone();
        d.depth = 1;
        out.push(d);
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn format_bytes_short(bytes: u64) -> String {
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    const TIB: f64 = GIB * 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= TIB {
        format!("{:.2} TB", b / TIB)
    } else if b >= GIB {
        format!("{:.1} GB", b / GIB)
    } else {
        format!("{:.0} MB", b / MIB)
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn query_df_k(mount_point: &str) -> Option<(u64, u64, u64, f64)> {
    let out = std::process::Command::new("df")
        .args(["-k", mount_point])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let txt = String::from_utf8_lossy(&out.stdout);
    let line = txt.lines().nth(1)?;
    let cols: Vec<&str> = line.split_whitespace().collect();
    if cols.len() < 4 {
        return None;
    }
    let total_kb: u64 = cols[1].parse().ok()?;
    let used_kb: u64 = cols[2].parse().ok()?;
    let avail_kb: u64 = cols[3].parse().ok()?;
    let pct = if total_kb > 0 {
        (used_kb as f64 / total_kb as f64) * 100.0
    } else {
        0.0
    };
    Some((total_kb * 1024, used_kb * 1024, avail_kb * 1024, pct))
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn parse_smbutil_statshares(txt: &str) -> HashMap<String, HashMap<String, String>> {
    let mut map: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut cur_share: Option<String> = None;
    for line in txt.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with("===") || t.starts_with("---") || t.starts_with("SHARE ") {
            continue;
        }
        let parts: Vec<&str> = t.split_whitespace().collect();
        if parts.len() >= 3 && !line.starts_with(' ') && !line.starts_with('\t') {
            let share = parts[0].to_string();
            let attr = parts[1].to_string();
            let val = parts[2..].join(" ");
            cur_share = Some(share.clone());
            map.entry(share).or_default().insert(attr, val);
        } else if parts.len() >= 2 {
            if let Some(sh) = &cur_share {
                let attr = parts[0].to_string();
                let val = parts[1..].join(" ");
                map.entry(sh.clone()).or_default().insert(attr, val);
            }
        }
    }
    map
}

#[cfg(target_os = "macos")]
fn parse_macos_sharing_list(txt: &str) -> Vec<DeviceNode> {
    let mut out = Vec::new();
    let mut name: Option<String> = None;
    let mut path: Option<String> = None;
    let mut smb_shared: Option<String> = None;
    let mut guest: Option<String> = None;
    let mut ro: Option<String> = None;

    let flush = |out: &mut Vec<DeviceNode>,
                 name: &mut Option<String>,
                 path: &mut Option<String>,
                 smb_shared: &mut Option<String>,
                 guest: &mut Option<String>,
                 ro: &mut Option<String>| {
        if let Some(n) = name.take() {
            let p = path.take();
            let smb = smb_shared.take();
            let g = guest.take();
            let r = ro.take();
            let mut kv = Vec::new();
            kv.push(("Direction".to_string(), "Local Export (File Sharing)".to_string()));
            push_kv(&mut kv, "Local Path", p.as_deref());
            push_kv(&mut kv, "SMB Shared", smb.as_deref());
            push_kv(&mut kv, "Guest Access", g.as_deref());
            push_kv(&mut kv, "Read Only", r.as_deref());
            let id = sanitize_id("share_local", &n);
            out.push(DeviceNode {
                id,
                parent_id: None,
                root_id: "share:root".to_string(),
                depth: 1,
                name: format!("{n} (Shared)"),
                bus: DeviceBus::Share,
                vendor: Some("Local Host".to_string()),
                vendor_id: None,
                product_id: None,
                serial: None,
                location: p,
                driver: Some("smbd".to_string()),
                protocol: Some("SMB Export".to_string()),
                link_speed_label: Some("Local Export".to_string()),
                negotiated_mbps: None,
                capable_mbps: None,
                power_ma: None,
                is_hub: false,
                is_removable: false,
                connected: true,
                high_bandwidth: false,
                children_count: 0,
                bandwidth_share_count: 0,
                score: 100,
                grade: "A".to_string(),
                findings: Vec::new(),
                kv_details: kv,
            });
        }
    };

    for line in txt.lines() {
        let t = line.trim();
        if t.is_empty() || t.eq_ignore_ascii_case("no share point records.") {
            continue;
        }
        if let Some(v) = t.strip_prefix("name:").map(str::trim) {
            flush(&mut out, &mut name, &mut path, &mut smb_shared, &mut guest, &mut ro);
            name = Some(v.to_string());
        } else if let Some(v) = t.strip_prefix("path:").map(str::trim) {
            path = Some(v.to_string());
        } else if let Some(v) = t.strip_prefix("smb shared:").map(str::trim) {
            smb_shared = Some(v.to_string());
        } else if let Some(v) = t.strip_prefix("smb guest access:").map(str::trim) {
            guest = Some(v.to_string());
        } else if let Some(v) = t.strip_prefix("smb read-only:").map(str::trim) {
            ro = Some(v.to_string());
        }
    }
    flush(&mut out, &mut name, &mut path, &mut smb_shared, &mut guest, &mut ro);
    out
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn parse_unix_share_mounts(
    txt: &str,
    smb_attrs: &HashMap<String, HashMap<String, String>>,
    query_space: bool,
) -> Vec<DeviceNode> {
    let mut out = Vec::new();
    for line in txt.lines() {
        let t = line.trim();
        // macOS format: `//user@host/share on /Volumes/share (smbfs, nodev, ...)`
        let (src, rest) = match t.split_once(" on ") {
            Some(p) => p,
            None => continue,
        };
        let (mp, opts_raw) = match rest.split_once(" (") {
            Some((m, o)) => (m.trim(), o.trim_end_matches(')').trim()),
            None => continue,
        };
        let fs_type = opts_raw.split(',').next().unwrap_or("").trim().to_ascii_lowercase();
        let proto = match fs_type.as_str() {
            "smbfs" | "cifs" | "smb3" => "SMB",
            "nfs" | "nfs4" => "NFS",
            "afpfs" => "AFP",
            "webdav" | "davfs" => "WebDAV",
            "sshfs" | "osxfuse" | "macfuse" => "SSHFS/FUSE",
            _ => continue,
        };
        let share_name = mp
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or(src);
        let server = src
            .trim_start_matches("//")
            .split('/')
            .next()
            .map(|h| h.rsplit('@').next().unwrap_or(h))
            .map(String::from);
        let is_ro = opts_raw.split(',').any(|o| o.trim() == "read-only" || o.trim() == "ro");

        let mut kv = Vec::new();
        kv.push(("Protocol".to_string(), proto.to_string()));
        kv.push(("Server".to_string(), server.clone().unwrap_or_else(|| "—".to_string())));
        kv.push(("Remote Export".to_string(), src.to_string()));
        kv.push(("Mount Point".to_string(), mp.to_string()));
        kv.push(("Access".to_string(), if is_ro { "Read-Only".to_string() } else { "Read / Write".to_string() }));

        let mut label_extra = proto.to_string();
        if proto == "SMB" {
            if let Some(attrs) = smb_attrs.get(share_name) {
                if let Some(v) = attrs.get("SMB_VERSION") {
                    let clean_v = v.trim_start_matches("SMB_").replace('_', ".");
                    kv.push(("SMB Version".to_string(), clean_v.clone()));
                    label_extra = format!("SMB {clean_v}");
                }
                if let Some(v) = attrs.get("SIGNING_ON") {
                    kv.push(("Signing".to_string(), v.clone()));
                }
                if let Some(v) = attrs.get("ENCRYPTION_SUPPORTED") {
                    kv.push(("Encryption".to_string(), v.clone()));
                }
                if let Some(v) = attrs.get("MULTI_CHANNEL") {
                    kv.push(("Multichannel".to_string(), v.clone()));
                }
            }
        }

        if query_space {
            if let Some((total, used, free, pct)) = query_df_k(mp) {
                kv.push(("Capacity".to_string(), format_bytes_short(total)));
                kv.push(("Used".to_string(), format_bytes_short(used)));
                kv.push(("Free".to_string(), format_bytes_short(free)));
                kv.push(("Used %".to_string(), format!("{pct:.1}%")));
                label_extra = format!("{} · {} free", label_extra, format_bytes_short(free));
            }
        }
        kv.push(("Options".to_string(), opts_raw.to_string()));

        let id = sanitize_id("share", &format!("{proto}:{src}:{mp}"));
        out.push(DeviceNode {
            id,
            parent_id: None,
            root_id: "share:root".to_string(),
            depth: 1,
            name: share_name.to_string(),
            bus: DeviceBus::Share,
            vendor: server,
            vendor_id: None,
            product_id: None,
            serial: None,
            location: Some(mp.to_string()),
            driver: Some(fs_type),
            protocol: Some(proto.to_string()),
            link_speed_label: Some(label_extra),
            negotiated_mbps: None,
            capable_mbps: None,
            power_ma: None,
            is_hub: false,
            is_removable: true,
            connected: true,
            high_bandwidth: true,
            children_count: 0,
            bandwidth_share_count: 0,
            score: 100,
            grade: "A".to_string(),
            findings: Vec::new(),
            kv_details: kv,
        });
    }
    out
}

#[cfg(target_os = "macos")]
fn parse_tb_node(
    val: &Value,
    parent_id: Option<&str>,
    root_id: Option<&str>,
    depth: u8,
    out: &mut Vec<DeviceNode>,
) {
    let Some(obj) = val.as_object() else { return };
    let name = v_str(obj, "device_name_key")
        .or_else(|| v_str(obj, "_name"))
        .unwrap_or("Thunderbolt Bus");
    let uid = v_str(obj, "switch_uid_key")
        .or_else(|| v_str(obj, "domain_uuid_key"))
        .or_else(|| v_str(obj, "route_string_key"))
        .unwrap_or(name);
    let id = sanitize_id("tb", uid);
    let my_root = root_id.unwrap_or(&id).to_string();

    let vendor = v_str(obj, "vendor_name_key").map(String::from);
    let vendor_id = v_str(obj, "vendor_id_key").map(String::from);
    let product_id = v_str(obj, "device_id_key").map(String::from);
    let mode = v_str(obj, "mode_key").map(String::from);
    let speed_raw = v_str(obj, "receptacle_1_tag")
        .and_then(|_| v_str(obj, "current_speed_key"))
        .or_else(|| v_str(obj, "link_speed_key"))
        .or_else(|| v_str(obj, "speed_key"));
    let negotiated_mbps = speed_raw.and_then(parse_speed_mbps).or_else(|| {
        mode.as_deref().and_then(|m| {
            let ml = m.to_ascii_lowercase();
            if ml.contains("thunderbolt 5") || ml.contains("usb4 v2") {
                Some(80_000.0)
            } else if ml.contains("thunderbolt 4") || ml.contains("thunderbolt 3") || ml.contains("usb4") {
                Some(40_000.0)
            } else if ml.contains("thunderbolt 2") {
                Some(20_000.0)
            } else if ml.contains("thunderbolt") {
                Some(10_000.0)
            } else {
                None
            }
        })
    });
    let capable_mbps = mode.as_deref().and_then(|m| {
        let ml = m.to_ascii_lowercase();
        if ml.contains("5") { Some(80_000.0) }
        else if ml.contains("4") || ml.contains("3") { Some(40_000.0) }
        else { None }
    });
    let has_children = obj
        .get("_items")
        .and_then(|v| v.as_array())
        .is_some_and(|a| !a.is_empty());

    let mut kv = Vec::new();
    push_kv(&mut kv, "Vendor", vendor.as_deref());
    push_kv(&mut kv, "Mode", mode.as_deref());
    push_kv(&mut kv, "Route", v_str(obj, "route_string_key"));
    push_kv(&mut kv, "Switch UID", v_str(obj, "switch_uid_key"));
    push_kv(&mut kv, "Domain UUID", v_str(obj, "domain_uuid_key"));
    push_kv(&mut kv, "Receptacle", v_str(obj, "receptacle_1_tag"));
    push_kv(&mut kv, "Revision", v_str(obj, "device_revision_key"));

    out.push(DeviceNode {
        id: id.clone(),
        parent_id: parent_id.map(String::from),
        root_id: my_root.clone(),
        depth,
        name: name.to_string(),
        bus: DeviceBus::Thunderbolt,
        vendor,
        vendor_id,
        product_id,
        serial: v_str(obj, "switch_uid_key").map(String::from),
        location: v_str(obj, "route_string_key").map(String::from),
        driver: None,
        protocol: mode.or_else(|| Some("Thunderbolt".to_string())),
        link_speed_label: speed_raw
            .map(String::from)
            .or_else(|| negotiated_mbps.map(format_mbps)),
        negotiated_mbps,
        capable_mbps,
        power_ma: None,
        is_hub: depth == 0 || has_children,
        is_removable: depth > 0,
        connected: true,
        high_bandwidth: true,
        children_count: 0,
        bandwidth_share_count: 0,
        score: 100,
        grade: "A".to_string(),
        findings: Vec::new(),
        kv_details: kv,
    });

    if let Some(items) = obj.get("_items").and_then(|v| v.as_array()) {
        for child in items {
            parse_tb_node(child, Some(&id), Some(&my_root), depth + 1, out);
        }
    }
}

#[cfg(target_os = "macos")]
fn parse_usb_node(
    val: &Value,
    parent_id: Option<&str>,
    root_id: Option<&str>,
    depth: u8,
    out: &mut Vec<DeviceNode>,
) {
    let Some(obj) = val.as_object() else { return };
    let name = v_str(obj, "_name").unwrap_or("USB Device");
    let loc = v_str(obj, "USBKeyLocationID").or_else(|| v_str(obj, "location_id"));
    let vid = v_str(obj, "vendor_id").map(String::from);
    let pid = v_str(obj, "product_id").map(String::from);
    let serial = v_str(obj, "serial_num").map(String::from);
    let id_seed = loc
        .or(serial.as_deref())
        .map(|s| format!("{name}:{s}"))
        .unwrap_or_else(|| format!("{name}:{depth}"));
    let id = sanitize_id("usb", &id_seed);
    let my_root = root_id.unwrap_or(&id).to_string();

    let speed_raw = v_str(obj, "device_speed")
        .or_else(|| v_str(obj, "speed"))
        .or_else(|| v_str(obj, "USBKeySpeed"));
    let negotiated_mbps = speed_raw.and_then(parse_speed_mbps).or_else(|| {
        let nl = name.to_ascii_lowercase();
        if nl.contains("usb 4") || nl.contains("usb4") { Some(40_000.0) }
        else if nl.contains("3.1") || nl.contains("3.2") || nl.contains("super") { Some(10_000.0) }
        else if nl.contains("3.0") { Some(5_000.0) }
        else if nl.contains("2.0") || nl.contains("high") { Some(480.0) }
        else { None }
    });
    let nl = name.to_ascii_lowercase();
    let capable_mbps = if nl.contains("usb4") || nl.contains("usb 4") {
        Some(40_000.0)
    } else if nl.contains("gen2") || nl.contains("3.2") || nl.contains("3.1") {
        Some(10_000.0)
    } else if nl.contains("3.0") || nl.contains("ssd") || nl.contains("nvme") {
        Some(5_000.0)
    } else {
        None
    };

    let power_ma = obj.get("bus_power_used").and_then(|v| {
        v.as_u64()
            .map(|n| n as u32)
            .or_else(|| v.as_str().and_then(|s| s.split_whitespace().next()?.parse().ok()))
    });
    let has_children = obj
        .get("_items")
        .and_then(|v| v.as_array())
        .is_some_and(|a| !a.is_empty());
    let is_hub = depth == 0 || has_children || nl.contains("hub") || nl.contains("bus");
    let high_bw = nl.contains("ssd")
        || nl.contains("nvme")
        || nl.contains("disk")
        || nl.contains("storage")
        || nl.contains("display")
        || nl.contains("ethernet")
        || nl.contains("lan")
        || nl.contains("capture")
        || nl.contains("camera")
        || nl.contains("dock");

    let mut kv = Vec::new();
    push_kv(&mut kv, "Driver", v_str(obj, "Driver"));
    push_kv(&mut kv, "Hardware Type", v_str(obj, "USBKeyHardwareType"));
    push_kv(&mut kv, "Location ID", loc);
    push_kv(&mut kv, "Manufacturer", v_str(obj, "manufacturer"));
    push_kv(&mut kv, "Vendor ID", vid.as_deref());
    push_kv(&mut kv, "Product ID", pid.as_deref());
    push_kv(&mut kv, "Serial", serial.as_deref());
    push_kv(&mut kv, "Link Speed", speed_raw);
    if let Some(ma) = power_ma {
        kv.push(("Bus Power".to_string(), format!("{ma} mA")));
    }

    out.push(DeviceNode {
        id: id.clone(),
        parent_id: parent_id.map(String::from),
        root_id: my_root.clone(),
        depth,
        name: name.to_string(),
        bus: DeviceBus::Usb,
        vendor: v_str(obj, "manufacturer").map(String::from),
        vendor_id: vid,
        product_id: pid,
        serial,
        location: loc.map(String::from),
        driver: v_str(obj, "Driver").map(String::from),
        protocol: Some(if nl.contains("usb 4") || nl.contains("usb4") { "USB4".to_string() } else { "USB".to_string() }),
        link_speed_label: speed_raw
            .map(String::from)
            .or_else(|| negotiated_mbps.map(format_mbps)),
        negotiated_mbps,
        capable_mbps,
        power_ma,
        is_hub,
        is_removable: v_str(obj, "USBKeyHardwareType").map(|h| h != "Built-in").unwrap_or(depth > 0),
        connected: true,
        high_bandwidth: high_bw,
        children_count: 0,
        bandwidth_share_count: 0,
        score: 100,
        grade: "A".to_string(),
        findings: Vec::new(),
        kv_details: kv,
    });

    if let Some(items) = obj.get("_items").and_then(|v| v.as_array()) {
        for child in items {
            parse_usb_node(child, Some(&id), Some(&my_root), depth + 1, out);
        }
    }
}

#[cfg(target_os = "macos")]
fn parse_nvme_node(
    val: &Value,
    parent_id: Option<&str>,
    root_id: Option<&str>,
    depth: u8,
    out: &mut Vec<DeviceNode>,
) {
    let Some(obj) = val.as_object() else { return };
    let name = v_str(obj, "device_model")
        .or_else(|| v_str(obj, "_name"))
        .unwrap_or("NVMe Controller");
    let serial = v_str(obj, "device_serial").map(String::from);
    let bsd = v_str(obj, "bsd_name").map(String::from);
    let seed = serial.as_deref().or(bsd.as_deref()).unwrap_or(name);
    let id = sanitize_id("nvme", seed);
    let my_root = root_id.unwrap_or(&id).to_string();
    let has_children = obj.get("_items").and_then(|v| v.as_array()).is_some_and(|a| !a.is_empty());

    let mut kv = Vec::new();
    push_kv(&mut kv, "BSD Name", bsd.as_deref());
    push_kv(&mut kv, "Capacity", v_str(obj, "size"));
    push_kv(&mut kv, "Revision", v_str(obj, "device_revision"));
    push_kv(&mut kv, "Serial", serial.as_deref());
    push_kv(&mut kv, "SMART", v_str(obj, "smart_status"));
    push_kv(&mut kv, "TRIM", v_str(obj, "spnvme_trim_support"));
    push_kv(&mut kv, "Partition Map", v_str(obj, "partition_map_type"));

    let removable = v_str(obj, "removable_media") == Some("yes")
        || v_str(obj, "detachable_drive") == Some("yes");

    out.push(DeviceNode {
        id: id.clone(),
        parent_id: parent_id.map(String::from),
        root_id: my_root.clone(),
        depth,
        name: name.to_string(),
        bus: DeviceBus::Nvme,
        vendor: None,
        vendor_id: None,
        product_id: None,
        serial,
        location: bsd,
        driver: None,
        protocol: Some("NVMe".to_string()),
        link_speed_label: v_str(obj, "size").map(String::from),
        negotiated_mbps: None,
        capable_mbps: None,
        power_ma: None,
        is_hub: depth == 0 && has_children,
        is_removable: removable,
        connected: true,
        high_bandwidth: true,
        children_count: 0,
        bandwidth_share_count: 0,
        score: 100,
        grade: "A".to_string(),
        findings: Vec::new(),
        kv_details: kv,
    });

    if let Some(items) = obj.get("_items").and_then(|v| v.as_array()) {
        for child in items {
            parse_nvme_node(child, Some(&id), Some(&my_root), depth + 1, out);
        }
    }
}

#[cfg(target_os = "macos")]
fn parse_pci_node(val: &Value, out: &mut Vec<DeviceNode>) {
    let Some(obj) = val.as_object() else { return };
    let name = v_str(obj, "_name").unwrap_or("PCIe Device");
    let slot = v_str(obj, "sppci_slot_name").or_else(|| v_str(obj, "sppci_bus"));
    let id = sanitize_id("pcie", slot.unwrap_or(name));
    let link_speed = v_str(obj, "sppci_link-speed");
    let link_width = v_str(obj, "sppci_link-width");
    let speed_label = match (link_width, link_speed) {
        (Some(w), Some(s)) => Some(format!("{w} · {s}")),
        (Some(w), None) => Some(w.to_string()),
        (None, Some(s)) => Some(s.to_string()),
        (None, None) => None,
    };
    let negotiated_mbps = link_speed.and_then(|s| {
        let per_lane = parse_speed_mbps(s)?;
        let lanes: f64 = link_width
            .and_then(|w| w.trim_start_matches('x').parse().ok())
            .unwrap_or(1.0);
        Some(per_lane * lanes)
    });

    let mut kv = Vec::new();
    push_kv(&mut kv, "Type", v_str(obj, "sppci_device_type"));
    push_kv(&mut kv, "Bus", v_str(obj, "sppci_bus"));
    push_kv(&mut kv, "Slot", v_str(obj, "sppci_slot_name"));
    push_kv(&mut kv, "Link Speed", link_speed);
    push_kv(&mut kv, "Link Width", link_width);
    push_kv(&mut kv, "Link Status", v_str(obj, "sppci_link-status"));
    push_kv(&mut kv, "Driver Installed", v_str(obj, "sppci_driver_installed"));
    push_kv(&mut kv, "Tunnel Compatible", v_str(obj, "sppci_tunnel-compatible"));
    push_kv(&mut kv, "Vendor ID", v_str(obj, "sppci_vendor-id"));
    push_kv(&mut kv, "Device ID", v_str(obj, "sppci_device-id"));

    out.push(DeviceNode {
        id: id.clone(),
        parent_id: None,
        root_id: id,
        depth: 0,
        name: name.to_string(),
        bus: DeviceBus::Pcie,
        vendor: None,
        vendor_id: v_str(obj, "sppci_vendor-id").map(String::from),
        product_id: v_str(obj, "sppci_device-id").map(String::from),
        serial: v_str(obj, "sppci_serialnumber").map(String::from),
        location: slot.map(String::from),
        driver: v_str(obj, "sppci_driver_installed").map(String::from),
        protocol: Some("PCIe".to_string()),
        link_speed_label: speed_label,
        negotiated_mbps,
        capable_mbps: None,
        power_ma: None,
        is_hub: false,
        is_removable: false,
        connected: true,
        high_bandwidth: true,
        children_count: 0,
        bandwidth_share_count: 0,
        score: 100,
        grade: "A".to_string(),
        findings: Vec::new(),
        kv_details: kv,
    });
}

#[cfg(target_os = "macos")]
fn parse_display_node(val: &Value, out: &mut Vec<DeviceNode>) {
    let Some(obj) = val.as_object() else { return };
    let gpu_name = v_str(obj, "sppci_model")
        .or_else(|| v_str(obj, "_name"))
        .unwrap_or("Display Controller");
    let root_id = sanitize_id("disp_gpu", gpu_name);
    let mut kv = Vec::new();
    push_kv(&mut kv, "Vendor", v_str(obj, "spdisplays_vendor"));
    push_kv(&mut kv, "Cores", v_str(obj, "sppci_cores"));
    push_kv(&mut kv, "Metal", v_str(obj, "spdisplays_mtlgpufamilysupport"));
    push_kv(&mut kv, "Bus", v_str(obj, "sppci_bus"));

    out.push(DeviceNode {
        id: root_id.clone(),
        parent_id: None,
        root_id: root_id.clone(),
        depth: 0,
        name: gpu_name.to_string(),
        bus: DeviceBus::Display,
        vendor: v_str(obj, "spdisplays_vendor").map(String::from),
        vendor_id: None,
        product_id: None,
        serial: None,
        location: v_str(obj, "sppci_bus").map(String::from),
        driver: None,
        protocol: Some("Metal GPU".to_string()),
        link_speed_label: v_str(obj, "sppci_cores").map(|c| format!("{c} cores")),
        negotiated_mbps: None,
        capable_mbps: None,
        power_ma: None,
        is_hub: true,
        is_removable: false,
        connected: true,
        high_bandwidth: true,
        children_count: 0,
        bandwidth_share_count: 0,
        score: 100,
        grade: "A".to_string(),
        findings: Vec::new(),
        kv_details: kv,
    });

    if let Some(ndrvs) = obj.get("spdisplays_ndrvs").and_then(|v| v.as_array()) {
        for (i, dval) in ndrvs.iter().enumerate() {
            let Some(dobj) = dval.as_object() else { continue };
            let dname = v_str(dobj, "_name").unwrap_or("Display");
            let id = sanitize_id("disp", &format!("{dname}:{i}"));
            let res = v_str(dobj, "_spdisplays_resolution")
                .or_else(|| v_str(dobj, "spdisplays_resolution"));
            let conn = v_str(dobj, "spdisplays_connection_type");
            let mut dkv = Vec::new();
            push_kv(&mut dkv, "Resolution", res);
            push_kv(&mut dkv, "Connection", conn);
            push_kv(&mut dkv, "Display Type", v_str(dobj, "spdisplays_display_type"));
            push_kv(&mut dkv, "Main Display", v_str(dobj, "spdisplays_main"));
            push_kv(&mut dkv, "Online", v_str(dobj, "spdisplays_online"));

            out.push(DeviceNode {
                id,
                parent_id: Some(root_id.clone()),
                root_id: root_id.clone(),
                depth: 1,
                name: dname.to_string(),
                bus: DeviceBus::Display,
                vendor: None,
                vendor_id: None,
                product_id: None,
                serial: None,
                location: conn.map(String::from),
                driver: None,
                protocol: conn.map(String::from).or_else(|| Some("Display".to_string())),
                link_speed_label: res.map(String::from),
                negotiated_mbps: None,
                capable_mbps: None,
                power_ma: None,
                is_hub: false,
                is_removable: conn.is_some_and(|c| !c.to_ascii_lowercase().contains("internal")),
                connected: v_str(dobj, "spdisplays_online") != Some("spdisplays_no"),
                high_bandwidth: true,
                children_count: 0,
                bandwidth_share_count: 0,
                score: 100,
                grade: "A".to_string(),
                findings: Vec::new(),
                kv_details: dkv,
            });
        }
    }
}

#[cfg(target_os = "macos")]
fn parse_audio_node(val: &Value, out: &mut Vec<DeviceNode>) {
    let Some(obj) = val.as_object() else { return };
    let root_id = sanitize_id("aud", "coreaudio_root");
    let items = obj.get("_items").and_then(|v| v.as_array());
    if items.is_none_or(|a| a.is_empty()) {
        return;
    }
    out.push(DeviceNode {
        id: root_id.clone(),
        parent_id: None,
        root_id: root_id.clone(),
        depth: 0,
        name: "CoreAudio Bus".to_string(),
        bus: DeviceBus::Audio,
        vendor: Some("Apple".to_string()),
        vendor_id: None,
        product_id: None,
        serial: None,
        location: None,
        driver: Some("CoreAudio".to_string()),
        protocol: Some("CoreAudio".to_string()),
        link_speed_label: None,
        negotiated_mbps: None,
        capable_mbps: None,
        power_ma: None,
        is_hub: true,
        is_removable: false,
        connected: true,
        high_bandwidth: false,
        children_count: 0,
        bandwidth_share_count: 0,
        score: 100,
        grade: "A".to_string(),
        findings: Vec::new(),
        kv_details: vec![("Subsystem".to_string(), "CoreAudio".to_string())],
    });
    for item in items.unwrap_or(&Vec::new()) {
        let Some(aobj) = item.as_object() else { continue };
        let name = v_str(aobj, "_name").unwrap_or("Audio Device");
        let id = sanitize_id("aud", name);
        let transport = v_str(aobj, "coreaudio_device_transport")
            .map(|s| s.trim_start_matches("coreaudio_device_type_").to_string());
        let srate = aobj.get("coreaudio_device_srate").and_then(|v| {
            v.as_f64()
                .map(|hz| format!("{:.1} kHz", hz / 1000.0))
                .or_else(|| v.as_str().map(String::from))
        });
        let mut akv = Vec::new();
        push_kv(&mut akv, "Manufacturer", v_str(aobj, "coreaudio_device_manufacturer"));
        push_kv(&mut akv, "Transport", transport.as_deref());
        push_kv(&mut akv, "Sample Rate", srate.as_deref());
        push_kv(&mut akv, "Output Source", v_str(aobj, "coreaudio_output_source"));

        out.push(DeviceNode {
            id,
            parent_id: Some(root_id.clone()),
            root_id: root_id.clone(),
            depth: 1,
            name: name.to_string(),
            bus: DeviceBus::Audio,
            vendor: v_str(aobj, "coreaudio_device_manufacturer").map(String::from),
            vendor_id: None,
            product_id: None,
            serial: None,
            location: transport.clone(),
            driver: None,
            protocol: transport,
            link_speed_label: srate,
            negotiated_mbps: None,
            capable_mbps: None,
            power_ma: None,
            is_hub: false,
            is_removable: true,
            connected: true,
            high_bandwidth: false,
            children_count: 0,
            bandwidth_share_count: 0,
            score: 100,
            grade: "A".to_string(),
            findings: Vec::new(),
            kv_details: akv,
        });
    }
}

#[cfg(target_os = "macos")]
fn parse_bt_root(val: &Value, out: &mut Vec<DeviceNode>) {
    let Some(obj) = val.as_object() else { return };
    let root_id = sanitize_id("bt", "controller");
    let ctrl = obj.get("controller_properties").and_then(|v| v.as_object());
    let mut ckv = Vec::new();
    if let Some(c) = ctrl {
        push_kv(&mut ckv, "Chipset", v_str(c, "controller_chipset"));
        push_kv(&mut ckv, "Transport", v_str(c, "controller_transport"));
        push_kv(&mut ckv, "Firmware", v_str(c, "controller_firmwareVersion"));
        push_kv(&mut ckv, "Address", v_str(c, "controller_address"));
        push_kv(&mut ckv, "State", v_str(c, "controller_state"));
    }
    out.push(DeviceNode {
        id: root_id.clone(),
        parent_id: None,
        root_id: root_id.clone(),
        depth: 0,
        name: "Bluetooth Controller".to_string(),
        bus: DeviceBus::Bluetooth,
        vendor: Some("Apple".to_string()),
        vendor_id: None,
        product_id: None,
        serial: None,
        location: ctrl.and_then(|c| v_str(c, "controller_transport")).map(String::from),
        driver: None,
        protocol: Some("Bluetooth".to_string()),
        link_speed_label: ctrl.and_then(|c| v_str(c, "controller_chipset")).map(String::from),
        negotiated_mbps: None,
        capable_mbps: None,
        power_ma: None,
        is_hub: true,
        is_removable: false,
        connected: true,
        high_bandwidth: false,
        children_count: 0,
        bandwidth_share_count: 0,
        score: 100,
        grade: "A".to_string(),
        findings: Vec::new(),
        kv_details: ckv,
    });

    if let Some(conn) = obj.get("device_connected").and_then(|v| v.as_array()) {
        for entry in conn {
            let Some(map) = entry.as_object() else { continue };
            for (dname, dval) in map {
                let Some(dobj) = dval.as_object() else { continue };
                let addr = v_str(dobj, "device_address");
                let id = sanitize_id("bt", addr.unwrap_or(dname));
                let batt = v_str(dobj, "device_batteryLevelMain");
                let mut dkv = Vec::new();
                push_kv(&mut dkv, "Address", addr);
                push_kv(&mut dkv, "Type", v_str(dobj, "device_minorType"));
                push_kv(&mut dkv, "Battery", batt);
                push_kv(&mut dkv, "Firmware", v_str(dobj, "device_firmwareVersion"));
                push_kv(&mut dkv, "Vendor ID", v_str(dobj, "device_vendorID"));
                push_kv(&mut dkv, "Product ID", v_str(dobj, "device_productID"));
                out.push(DeviceNode {
                    id,
                    parent_id: Some(root_id.clone()),
                    root_id: root_id.clone(),
                    depth: 1,
                    name: dname.clone(),
                    bus: DeviceBus::Bluetooth,
                    vendor: None,
                    vendor_id: v_str(dobj, "device_vendorID").map(String::from),
                    product_id: v_str(dobj, "device_productID").map(String::from),
                    serial: addr.map(String::from),
                    location: None,
                    driver: None,
                    protocol: Some("Bluetooth".to_string()),
                    link_speed_label: batt.map(String::from),
                    negotiated_mbps: None,
                    capable_mbps: None,
                    power_ma: None,
                    is_hub: false,
                    is_removable: true,
                    connected: true,
                    high_bandwidth: false,
                    children_count: 0,
                    bandwidth_share_count: 0,
                    score: 100,
                    grade: "A".to_string(),
                    findings: Vec::new(),
                    kv_details: dkv,
                });
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Linux Collector (/sys)
// ---------------------------------------------------------------------------

#[cfg(target_os = "linux")]
fn collect_platform_devices() -> Vec<DeviceNode> {
    let mut out = Vec::new();
    // USB devices from /sys/bus/usb/devices
    if let Ok(entries) = std::fs::read_dir("/sys/bus/usb/devices") {
        let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
        paths.sort();
        for p in paths {
            let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if fname.contains(':') {
                continue; // skip USB interface sub-entries
            }
            let read_s = |k: &str| std::fs::read_to_string(p.join(k)).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
            let name = read_s("product").unwrap_or_else(|| format!("USB Device {fname}"));
            let vid = read_s("idVendor");
            let pid = read_s("idProduct");
            let speed = read_s("speed");
            let mbps = speed.as_deref().and_then(|s| s.parse::<f64>().ok());
            let depth = if fname.starts_with("usb") { 0 } else { fname.matches('.').count() as u8 + 1 };
            let root_id = format!("usb:root:{}", fname.split('-').next().unwrap_or(fname));
            let id = sanitize_id("usb", fname);
            let mut kv = Vec::new();
            push_kv(&mut kv, "Manufacturer", read_s("manufacturer").as_deref());
            push_kv(&mut kv, "Vendor ID", vid.as_deref());
            push_kv(&mut kv, "Product ID", pid.as_deref());
            push_kv(&mut kv, "Serial", read_s("serial").as_deref());
            push_kv(&mut kv, "Speed", mbps.map(format_mbps).as_deref());
            out.push(DeviceNode {
                id: id.clone(),
                parent_id: if depth == 0 { None } else { Some(root_id.clone()) },
                root_id,
                depth,
                name,
                bus: DeviceBus::Usb,
                vendor: read_s("manufacturer"),
                vendor_id: vid,
                product_id: pid,
                serial: read_s("serial"),
                location: Some(fname.to_string()),
                driver: None,
                protocol: Some("USB".to_string()),
                link_speed_label: mbps.map(format_mbps),
                negotiated_mbps: mbps,
                capable_mbps: None,
                power_ma: None,
                is_hub: fname.starts_with("usb"),
                is_removable: !fname.starts_with("usb"),
                connected: true,
                high_bandwidth: false,
                children_count: 0,
                bandwidth_share_count: 0,
                score: 100,
                grade: "A".to_string(),
                findings: Vec::new(),
                kv_details: kv,
            });
        }
    }
    // PCIe devices from /sys/bus/pci/devices
    if let Ok(entries) = std::fs::read_dir("/sys/bus/pci/devices") {
        for p in entries.filter_map(|e| e.ok().map(|x| x.path())).take(32) {
            let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            let read_s = |k: &str| std::fs::read_to_string(p.join(k)).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
            let cur_w = read_s("current_link_width");
            let max_w = read_s("max_link_width");
            let cur_s = read_s("current_link_speed");
            let max_s = read_s("max_link_speed");
            let id = sanitize_id("pcie", fname);
            let neg = cur_s.as_deref().and_then(parse_speed_mbps).map(|p| {
                p * cur_w.as_deref().and_then(|w| w.parse::<f64>().ok()).unwrap_or(1.0)
            });
            let cap = max_s.as_deref().and_then(parse_speed_mbps).map(|p| {
                p * max_w.as_deref().and_then(|w| w.parse::<f64>().ok()).unwrap_or(1.0)
            });
            let mut kv = Vec::new();
            push_kv(&mut kv, "Slot", Some(fname));
            push_kv(&mut kv, "Link", cur_s.as_deref());
            push_kv(&mut kv, "Width", cur_w.as_deref());
            push_kv(&mut kv, "Max Width", max_w.as_deref());
            out.push(DeviceNode {
                id: id.clone(),
                parent_id: None,
                root_id: id,
                depth: 0,
                name: format!("PCIe {fname}"),
                bus: DeviceBus::Pcie,
                vendor: None,
                vendor_id: read_s("vendor"),
                product_id: read_s("device"),
                serial: None,
                location: Some(fname.to_string()),
                driver: None,
                protocol: Some("PCIe".to_string()),
                link_speed_label: cur_w.as_deref().zip(cur_s.as_deref()).map(|(w, s)| format!("x{w} · {s}")),
                negotiated_mbps: neg,
                capable_mbps: cap,
                power_ma: None,
                is_hub: false,
                is_removable: false,
                connected: true,
                high_bandwidth: true,
                children_count: 0,
                bandwidth_share_count: 0,
                score: 100,
                grade: "A".to_string(),
                findings: Vec::new(),
                kv_details: kv,
            });
        }
    }
    let _ = Path::new("/sys");
    collect_shared_drives_linux(&mut out);
    out
}

#[cfg(target_os = "linux")]
fn collect_shared_drives_linux(out: &mut Vec<DeviceNode>) {
    let Ok(raw) = std::fs::read_to_string("/proc/mounts") else {
        return;
    };
    let mut normalized = String::new();
    for line in raw.lines() {
        let p: Vec<&str> = line.split_whitespace().collect();
        if p.len() >= 4 {
            let fs = p[2];
            if matches!(fs, "cifs" | "smb3" | "nfs" | "nfs4" | "davfs" | "sshfs" | "fuse.sshfs" | "glusterfs" | "ceph") {
                let norm_fs = fs.strip_prefix("fuse.").unwrap_or(fs);
                normalized.push_str(&format!("{} on {} ({}, {})\n", p[0], p[1], norm_fs, p[3]));
            }
        }
    }
    let children = parse_unix_share_mounts(&normalized, &HashMap::new(), true);
    if children.is_empty() {
        return;
    }
    let root_id = sanitize_id("share", "root");
    out.push(DeviceNode {
        id: root_id.clone(),
        parent_id: None,
        root_id: root_id.clone(),
        depth: 0,
        name: "Shared Drives".to_string(),
        bus: DeviceBus::Share,
        vendor: None,
        vendor_id: None,
        product_id: None,
        serial: None,
        location: None,
        driver: Some("VFS / CIFS / NFS".to_string()),
        protocol: Some("Network Shares".to_string()),
        link_speed_label: Some(format!("{} share{}", children.len(), if children.len() == 1 { "" } else { "s" })),
        negotiated_mbps: None,
        capable_mbps: None,
        power_ma: None,
        is_hub: true,
        is_removable: false,
        connected: true,
        high_bandwidth: false,
        children_count: children.len(),
        bandwidth_share_count: 0,
        score: 100,
        grade: "A".to_string(),
        findings: Vec::new(),
        kv_details: Vec::new(),
    });
    for mut d in children {
        d.parent_id = Some(root_id.clone());
        d.root_id = root_id.clone();
        d.depth = 1;
        out.push(d);
    }
}

// ---------------------------------------------------------------------------
// Windows Collector (PowerShell PnP JSON)
// ---------------------------------------------------------------------------

#[cfg(target_os = "windows")]
fn collect_platform_devices() -> Vec<DeviceNode> {
    use std::process::Command;
    let script = "Get-PnpDevice -PresentOnly | Select-Object -First 60 FriendlyName,Class,InstanceId,Status,Manufacturer | ConvertTo-Json -Compress";
    let Ok(output) = Command::new("powershell")
        .args(["-NoProfile", "-Command", script])
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let Ok(val) = serde_json::from_slice::<Value>(&output.stdout) else {
        return Vec::new();
    };
    let arr = match val {
        Value::Array(a) => a,
        Value::Object(_) => vec![val],
        _ => Vec::new(),
    };
    let mut out = Vec::new();
    for item in arr {
        let Some(obj) = item.as_object() else { continue };
        let name = v_str(obj, "FriendlyName").unwrap_or("Device");
        let cls = v_str(obj, "Class").unwrap_or("");
        let bus = match cls.to_ascii_lowercase().as_str() {
            "usb" | "usbdevice" => DeviceBus::Usb,
            "display" | "monitor" => DeviceBus::Display,
            "media" | "audioendpoint" => DeviceBus::Audio,
            "bluetooth" => DeviceBus::Bluetooth,
            "net" => DeviceBus::Network,
            "diskdrive" | "sciadapter" => DeviceBus::Nvme,
            _ => continue,
        };
        let inst = v_str(obj, "InstanceId").unwrap_or(name);
        let id = sanitize_id(bus.slug(), inst);
        let mut kv = Vec::new();
        push_kv(&mut kv, "Class", Some(cls));
        push_kv(&mut kv, "Manufacturer", v_str(obj, "Manufacturer"));
        push_kv(&mut kv, "Instance ID", Some(inst));
        push_kv(&mut kv, "Status", v_str(obj, "Status"));
        out.push(DeviceNode {
            id: id.clone(),
            parent_id: None,
            root_id: id,
            depth: 0,
            name: name.to_string(),
            bus,
            vendor: v_str(obj, "Manufacturer").map(String::from),
            vendor_id: None,
            product_id: None,
            serial: None,
            location: Some(inst.to_string()),
            driver: None,
            protocol: Some(cls.to_string()),
            link_speed_label: None,
            negotiated_mbps: None,
            capable_mbps: None,
            power_ma: None,
            is_hub: false,
            is_removable: bus == DeviceBus::Usb,
            connected: true,
            high_bandwidth: matches!(bus, DeviceBus::Display | DeviceBus::Nvme),
            children_count: 0,
            bandwidth_share_count: 0,
            score: 100,
            grade: "A".to_string(),
            findings: Vec::new(),
            kv_details: kv,
        });
    }
    let _ = Path::new(".");
    collect_shared_drives_windows(&mut out);
    out
}

#[cfg(target_os = "windows")]
fn collect_shared_drives_windows(out: &mut Vec<DeviceNode>) {
    use std::process::Command;
    let script = "Get-PSDrive -PSProvider FileSystem | Where-Object { $_.DisplayRoot } | Select-Object Name,DisplayRoot,Used,Free | ConvertTo-Json -Compress";
    let Ok(output) = Command::new("powershell")
        .args(["-NoProfile", "-Command", script])
        .output()
    else {
        return;
    };
    if !output.status.success() {
        return;
    }
    let Ok(val) = serde_json::from_slice::<Value>(&output.stdout) else {
        return;
    };
    let arr = match val {
        Value::Array(a) => a,
        Value::Object(_) => vec![val],
        _ => Vec::new(),
    };
    if arr.is_empty() {
        return;
    }
    let root_id = sanitize_id("share", "root");
    let mut children = Vec::new();
    for item in arr {
        let Some(obj) = item.as_object() else { continue };
        let drive = v_str(obj, "Name").unwrap_or("?");
        let unc = v_str(obj, "DisplayRoot").unwrap_or("");
        let used = obj.get("Used").and_then(|v| v.as_u64()).unwrap_or(0);
        let free = obj.get("Free").and_then(|v| v.as_u64()).unwrap_or(0);
        let total = used + free;
        let pct = if total > 0 { (used as f64 / total as f64) * 100.0 } else { 0.0 };
        let mut kv = vec![
            ("Protocol".to_string(), "SMB / UNC".to_string()),
            ("Drive".to_string(), format!("{drive}:")),
            ("Remote Export".to_string(), unc.to_string()),
            ("Used %".to_string(), format!("{pct:.1}%")),
        ];
        if total > 0 {
            kv.push(("Capacity".to_string(), format!("{:.1} GB", total as f64 / 1073741824.0)));
            kv.push(("Free".to_string(), format!("{:.1} GB", free as f64 / 1073741824.0)));
        }
        let id = sanitize_id("share", &format!("{drive}:{unc}"));
        children.push(DeviceNode {
            id,
            parent_id: Some(root_id.clone()),
            root_id: root_id.clone(),
            depth: 1,
            name: format!("{drive}: ({unc})"),
            bus: DeviceBus::Share,
            vendor: unc.trim_start_matches('\\').split('\\').next().map(String::from),
            vendor_id: None,
            product_id: None,
            serial: None,
            location: Some(unc.to_string()),
            driver: Some("SMB".to_string()),
            protocol: Some("SMB".to_string()),
            link_speed_label: if free > 0 { Some(format!("{:.1} GB free", free as f64 / 1073741824.0)) } else { Some("SMB".to_string()) },
            negotiated_mbps: None,
            capable_mbps: None,
            power_ma: None,
            is_hub: false,
            is_removable: true,
            connected: true,
            high_bandwidth: true,
            children_count: 0,
            bandwidth_share_count: 0,
            score: 100,
            grade: "A".to_string(),
            findings: Vec::new(),
            kv_details: kv,
        });
    }
    if children.is_empty() {
        return;
    }
    out.push(DeviceNode {
        id: root_id.clone(),
        parent_id: None,
        root_id,
        depth: 0,
        name: "Shared Drives".to_string(),
        bus: DeviceBus::Share,
        vendor: None,
        vendor_id: None,
        product_id: None,
        serial: None,
        location: None,
        driver: Some("SMB".to_string()),
        protocol: Some("Network Shares".to_string()),
        link_speed_label: Some(format!("{} share{}", children.len(), if children.len() == 1 { "" } else { "s" })),
        negotiated_mbps: None,
        capable_mbps: None,
        power_ma: None,
        is_hub: true,
        is_removable: false,
        connected: true,
        high_bandwidth: false,
        children_count: children.len(),
        bandwidth_share_count: 0,
        score: 100,
        grade: "A".to_string(),
        findings: Vec::new(),
        kv_details: Vec::new(),
    });
    out.extend(children);
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
fn collect_platform_devices() -> Vec<DeviceNode> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_dev(id: &str, root: &str, depth: u8, bus: DeviceBus, neg: Option<f64>, cap: Option<f64>, hbw: bool) -> DeviceNode {
        DeviceNode {
            id: id.to_string(),
            parent_id: if depth == 0 { None } else { Some(root.to_string()) },
            root_id: root.to_string(),
            depth,
            name: id.to_string(),
            bus,
            vendor: None,
            vendor_id: None,
            product_id: None,
            serial: None,
            location: None,
            driver: None,
            protocol: None,
            link_speed_label: neg.map(format_mbps),
            negotiated_mbps: neg,
            capable_mbps: cap,
            power_ma: None,
            is_hub: false,
            is_removable: true,
            connected: true,
            high_bandwidth: hbw,
            children_count: 0,
            bandwidth_share_count: 0,
            score: 100,
            grade: "A".to_string(),
            findings: Vec::new(),
            kv_details: Vec::new(),
        }
    }

    #[test]
    fn grader_detects_usb2_bottleneck_and_shared_root() {
        let mut devs = vec![
            mk_dev("ssd_usb2", "hub1", 2, DeviceBus::Usb, Some(480.0), Some(10_000.0), true),
            mk_dev("nic_fast", "hub1", 2, DeviceBus::Usb, Some(5_000.0), Some(5_000.0), true),
        ];
        let (overall, grade, summary, findings) = grade_connection_tree(&mut devs);
        assert!(devs[0].score < 40, "expected heavy penalty, got {}", devs[0].score);
        assert_eq!(devs[0].grade, "F");
        assert!(devs[1].score >= 90);
        assert!(overall < 70);
        assert_ne!(grade, "A");
        assert!(summary.contains("ssd_usb2"));
        assert!(findings.iter().any(|f| f.code == "USB2_BOTTLENECK"));
        assert!(findings.iter().any(|f| f.code == "LINK_DOWNGRADE"));
    }

    #[test]
    fn history_tracks_connect_downgrade_and_disconnect() {
        let mut hist = PersistedDeviceHistory::default();
        let t0 = Utc::now();
        let mut d1 = vec![mk_dev("usb:ssd", "r", 1, DeviceBus::Usb, Some(10_000.0), Some(10_000.0), true)];
        let _ = grade_connection_tree(&mut d1);
        update_device_history(&d1, t0, &mut hist);
        assert_eq!(hist.points["usb:ssd"].len(), 1);

        let mut d2 = vec![mk_dev("usb:ssd", "r", 1, DeviceBus::Usb, Some(480.0), Some(10_000.0), true)];
        let _ = grade_connection_tree(&mut d2);
        update_device_history(&d2, t0, &mut hist);
        assert!(hist.events.iter().any(|e| e.kind == DeviceEventKind::LinkDowngrade));
        assert!(hist.events.iter().any(|e| e.kind == DeviceEventKind::GradeChange));

        update_device_history(&[], t0, &mut hist);
        assert!(hist.events.iter().any(|e| e.kind == DeviceEventKind::Disconnected));
    }

    #[test]
    fn collects_live_devices_snapshot() {
        let snap = sample_devices();
        assert!(snap.overall_score <= 100);
        #[cfg(target_os = "macos")]
        assert!(snap.total_devices > 0, "expected at least 1 enumerated macOS device");
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn parses_and_grades_shared_drives() {
        let smb_txt = "\
SHARE                         ATTRIBUTE TYPE                VALUE
nas_media                     SMB_VERSION                   SMB_2.1
                              SIGNING_ON                    FALSE
";
        let attrs = parse_smbutil_statshares(smb_txt);
        let mount_txt = "//alice@nas.local/nas_media on /Volumes/nas_media (smbfs, nodev, nosuid, mounted by alice)\n";
        let mut shares = parse_unix_share_mounts(mount_txt, &attrs, false);
        assert_eq!(shares.len(), 1);
        shares[0].kv_details.push(("Used %".to_string(), "93.5%".to_string()));
        let (_, _, _, findings) = grade_connection_tree(&mut shares);
        assert!(shares[0].score < 70, "expected penalty for SMB 2.1 + unsigned + 93% used, got {}", shares[0].score);
        assert!(findings.iter().any(|f| f.code == "LEGACY_SMB2"));
        assert!(findings.iter().any(|f| f.code == "SHARE_LOW_SPACE"));
        assert!(findings.iter().any(|f| f.code == "SMB_UNSIGNED"));
    }
}
