use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
use std::process::Command;
use std::time::{Duration, Instant};

use crate::TelemetrySnapshot;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AlertMetric {
    CpuUsagePct,
    CpuTempC,
    MemoryPressurePct,
    BatteryLowPct,
    DiskFreeGb,
    PublicIpChanged,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertRule {
    pub id: String,
    pub enabled: bool,
    pub metric: AlertMetric,
    pub threshold: f64,
    pub duration_secs: u64,
    pub cooldown_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertEvent {
    pub rule_id: String,
    pub title: String,
    pub message: String,
    pub timestamp: DateTime<Utc>,
}

pub fn default_alert_rules() -> Vec<AlertRule> {
    vec![
        AlertRule {
            id: "cpu_high".to_string(),
            enabled: true,
            metric: AlertMetric::CpuUsagePct,
            threshold: 92.0,
            duration_secs: 15,
            cooldown_secs: 300,
        },
        AlertRule {
            id: "temp_high".to_string(),
            enabled: true,
            metric: AlertMetric::CpuTempC,
            threshold: 90.0,
            duration_secs: 10,
            cooldown_secs: 300,
        },
        AlertRule {
            id: "mem_pressure".to_string(),
            enabled: true,
            metric: AlertMetric::MemoryPressurePct,
            threshold: 88.0,
            duration_secs: 15,
            cooldown_secs: 300,
        },
        AlertRule {
            id: "battery_low".to_string(),
            enabled: true,
            metric: AlertMetric::BatteryLowPct,
            threshold: 15.0,
            duration_secs: 5,
            cooldown_secs: 600,
        },
        AlertRule {
            id: "disk_low".to_string(),
            enabled: true,
            metric: AlertMetric::DiskFreeGb,
            threshold: 15.0,
            duration_secs: 10,
            cooldown_secs: 1800,
        },
        AlertRule {
            id: "public_ip_changed".to_string(),
            enabled: false,
            metric: AlertMetric::PublicIpChanged,
            threshold: 0.0,
            duration_secs: 0,
            cooldown_secs: 60,
        },
    ]
}

pub struct AlertEngine {
    breach_started: HashMap<String, Instant>,
    last_fired: HashMap<String, Instant>,
    last_public_ip: Option<String>,
    pub recent_events: Vec<AlertEvent>,
}

impl AlertEngine {
    pub fn new() -> Self {
        Self {
            breach_started: HashMap::new(),
            last_fired: HashMap::new(),
            last_public_ip: None,
            recent_events: Vec::new(),
        }
    }

    pub fn evaluate(
        &mut self,
        snap: &TelemetrySnapshot,
        rules: &[AlertRule],
        send_os_notifications: bool,
    ) -> Vec<AlertEvent> {
        let now = Instant::now();
        let mut fired = Vec::new();

        for rule in rules {
            if !rule.enabled {
                self.breach_started.remove(&rule.id);
                continue;
            }

            let breach: Option<(String, String)> = match rule.metric {
                AlertMetric::CpuUsagePct => {
                    if snap.cpu.total_pct >= rule.threshold {
                        Some((
                            "High CPU Usage".to_string(),
                            format!("CPU usage at {:.0}% (threshold {:.0}%)", snap.cpu.total_pct, rule.threshold),
                        ))
                    } else {
                        None
                    }
                }
                AlertMetric::CpuTempC => {
                    if let Some(t) = snap.sensors.cpu_temp_c {
                        if t >= rule.threshold {
                            Some((
                                "High CPU Temperature".to_string(),
                                format!("CPU die temperature reached {:.0}°C", t),
                            ))
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                }
                AlertMetric::MemoryPressurePct => {
                    if snap.memory.pressure_pct >= rule.threshold {
                        Some((
                            "High Memory Pressure".to_string(),
                            format!("Memory pressure at {:.0}%", snap.memory.pressure_pct),
                        ))
                    } else {
                        None
                    }
                }
                AlertMetric::BatteryLowPct => {
                    if snap.battery.present
                        && !snap.battery.external_connected
                        && snap.battery.percentage <= rule.threshold
                    {
                        Some((
                            "Low Battery".to_string(),
                            format!("Battery at {:.0}%", snap.battery.percentage),
                        ))
                    } else {
                        None
                    }
                }
                AlertMetric::DiskFreeGb => {
                    if let Some(root) = snap.disks.volumes.iter().find(|v| v.mount_point == "/") {
                        let free_gb = root.free_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
                        if free_gb <= rule.threshold {
                            Some((
                                "Low Disk Space".to_string(),
                                format!("Macintosh HD has {:.1} GB free", free_gb),
                            ))
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                }
                AlertMetric::PublicIpChanged => {
                    if let Some(cur_ip) = &snap.network.public_ip {
                        let changed = self
                            .last_public_ip
                            .as_ref()
                            .map(|prev| prev != cur_ip)
                            .unwrap_or(false);
                        let prev = self.last_public_ip.replace(cur_ip.clone());
                        if changed {
                            Some((
                                "Public IP Changed".to_string(),
                                format!(
                                    "Changed from {} to {}",
                                    prev.unwrap_or_default(),
                                    cur_ip
                                ),
                            ))
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                }
            };

            if let Some((title, message)) = breach {
                let start = *self.breach_started.entry(rule.id.clone()).or_insert(now);
                let held_enough = now.duration_since(start) >= Duration::from_secs(rule.duration_secs);
                let cooled = self
                    .last_fired
                    .get(&rule.id)
                    .map(|t| now.duration_since(*t) >= Duration::from_secs(rule.cooldown_secs))
                    .unwrap_or(true);
                if held_enough && cooled {
                    self.last_fired.insert(rule.id.clone(), now);
                    let ev = AlertEvent {
                        rule_id: rule.id.clone(),
                        title: title.clone(),
                        message: message.clone(),
                        timestamp: Utc::now(),
                    };
                    if send_os_notifications {
                        dispatch_os_notification(&title, &message);
                    }
                    self.recent_events.push(ev.clone());
                    if self.recent_events.len() > 20 {
                        self.recent_events.remove(0);
                    }
                    fired.push(ev);
                }
            } else {
                self.breach_started.remove(&rule.id);
            }
        }

        fired
    }
}

#[cfg(target_os = "macos")]
fn dispatch_os_notification(title: &str, message: &str) {
    let esc_t = title.replace('"', "\\\"");
    let esc_m = message.replace('"', "\\\"");
    let script = format!(
        "display notification \"{esc_m}\" with title \"OpenStatMenus\" subtitle \"{esc_t}\""
    );
    let _ = Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .spawn();
}

#[cfg(target_os = "linux")]
fn dispatch_os_notification(title: &str, message: &str) {
    let _ = Command::new("notify-send")
        .args(["--app-name=OpenStatMenus", title, message])
        .spawn();
}

#[cfg(target_os = "windows")]
fn dispatch_os_notification(title: &str, message: &str) {
    use std::os::windows::process::CommandExt;
    let esc_t = title.replace('\'', "''");
    let esc_m = message.replace('\'', "''");
    let ps = format!(
        "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null; \
         $tpl = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); \
         $nodes = $tpl.GetElementsByTagName('text'); \
         $nodes.Item(0).AppendChild($tpl.CreateTextNode('OpenStatMenus — {esc_t}')) | Out-Null; \
         $nodes.Item(1).AppendChild($tpl.CreateTextNode('{esc_m}')) | Out-Null; \
         $toast = [Windows.UI.Notifications.ToastNotification]::new($tpl); \
         [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('OpenStatMenus').Show($toast)"
    );
    let _ = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &ps])
        .creation_flags(0x0800_0000)
        .spawn();
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
fn dispatch_os_notification(_title: &str, _message: &str) {}
