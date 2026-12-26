use serde::{Deserialize, Serialize};
#[cfg(target_os = "macos")]
use std::collections::BTreeMap;

#[cfg(target_os = "macos")]
use crate::disks::DiskCollector;
#[cfg(target_os = "macos")]
use crate::sys::iohid::read_iohid_temperatures;
#[cfg(target_os = "macos")]
use crate::sys::ioreport::IoReportPowerReader;
#[cfg(target_os = "macos")]
use crate::sys::smc::SmcConnection;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SensorKind {
    TemperatureC,
    PowerWatts,
    VoltageV,
    CurrentA,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensorReading {
    pub key: String,
    pub label: String,
    pub value: f64,
    pub kind: SensorKind,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FanReading {
    pub index: usize,
    pub label: String,
    pub actual_rpm: f64,
    pub min_rpm: f64,
    pub max_rpm: f64,
    pub target_rpm: f64,
}

impl FanReading {
    /// Percentage of controllable fan range (`0%` at idle `min_rpm`, `100%` at `max_rpm`).
    pub fn speed_pct(&self) -> f64 {
        if self.max_rpm > self.min_rpm + 1.0 {
            ((self.actual_rpm - self.min_rpm) / (self.max_rpm - self.min_rpm) * 100.0)
                .clamp(0.0, 100.0)
        } else if self.max_rpm > 0.0 {
            (self.actual_rpm / self.max_rpm * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SensorStats {
    pub temperatures: Vec<SensorReading>,
    #[serde(default)]
    pub raw_temperatures: Vec<SensorReading>,
    pub fans: Vec<FanReading>,
    pub power_watts: Vec<SensorReading>,
    pub voltages: Vec<SensorReading>,
    pub currents: Vec<SensorReading>,
    pub cpu_temp_c: Option<f64>,
    pub gpu_temp_c: Option<f64>,
    pub total_power_watts: Option<f64>,
}

#[cfg(any(target_os = "linux", target_os = "android"))]
pub use crate::linux::SensorCollector;
#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos", target_os = "watchos"))]
pub use crate::apple_mobile::SensorCollector;
#[cfg(target_os = "windows")]
pub use crate::windows::SensorCollector;

#[cfg(target_os = "macos")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum TempGroup {
    InternalSsd,
    AirflowFront,
    AirflowRear,
    AirflowLeft,
    AirflowRight,
    Battery,
    CpuEfficiencyCores,
    CpuPerformanceCores,
    CpuSuperCores,
    CpuDie,
    Graphics,
    Memory,
    PalmRest,
    PowerSupply,
    ThunderboltPorts,
    UsbCPorts,
    Wifi,
}

#[cfg(target_os = "macos")]
const SMC_POWER_KEYS: &[(&str, &str)] = &[
    ("PSTR", "Total Power"),
    ("PDTR", "DC In"),
    ("PCPC", "CPU Package"),
    ("PCPG", "GPU Package"),
    ("PB0R", "Battery Rail"),
];

#[cfg(target_os = "macos")]
const SMC_VOLTAGE_KEYS: &[(&str, &str)] = &[
    ("VD0R", "DC In Voltage"),
    ("VP0R", "12V Bus"),
    ("VC0C", "CPU Core Voltage"),
    ("VG0C", "GPU Core Voltage"),
    ("VBAT", "Battery Voltage"),
];

#[cfg(target_os = "macos")]
const SMC_CURRENT_KEYS: &[(&str, &str)] = &[
    ("ID0R", "DC In Current"),
    ("IP0R", "System Current"),
    ("IC0C", "CPU Current"),
    ("IG0C", "GPU Current"),
    ("IB0R", "Battery Current"),
];

#[cfg(target_os = "macos")]
pub struct SensorCollector {
    smc: Option<SmcConnection>,
    ioreport: Option<IoReportPowerReader>,
    discovered_temp_keys: Vec<(String, TempGroup)>,
    internal_ssd_name: String,
    has_super_tier: bool,
}

#[cfg(target_os = "macos")]
impl SensorCollector {
    pub fn new() -> Self {
        let smc = SmcConnection::open();
        let ioreport = IoReportPowerReader::new();
        let internal_ssd_name = DiskCollector::read_smart_drives()
            .into_iter()
            .find(|d| d.protocol.contains("Apple Fabric") || d.model.starts_with("APPLE SSD"))
            .map(|d| d.model)
            .unwrap_or_else(|| "Internal SSD".to_string());

        let (discovered_temp_keys, has_super_tier) = if let Some(ref conn) = smc {
            discover_curated_smc_temp_keys(conn)
        } else {
            (Vec::new(), false)
        };

        Self {
            smc,
            ioreport,
            discovered_temp_keys,
            internal_ssd_name,
            has_super_tier,
        }
    }

    /// Sets fan preset ("auto", "med", "high", "max") via AppleSMC if write-permitted.
    pub fn set_fan_preset(&self, preset: &str) -> Result<String, String> {
        let smc = self
            .smc
            .as_ref()
            .ok_or_else(|| "AppleSMC unavailable".to_string())?;
        let count = smc.read_f64("FNum").unwrap_or(0.0).round() as usize;
        if count == 0 {
            return Err("No SMC fans detected".to_string());
        }
        for idx in 0..count.min(8) {
            let min = smc.read_f64(&format!("F{idx}Mn")).unwrap_or(1200.0);
            let max = smc.read_f64(&format!("F{idx}Mx")).unwrap_or(4500.0);
            match preset {
                "auto" => {
                    smc.write_f64(&format!("F{idx}Md"), 0.0)?;
                }
                "med" => {
                    smc.write_f64(&format!("F{idx}Md"), 1.0)?;
                    smc.write_f64(&format!("F{idx}Tg"), min + (max - min) * 0.45)?;
                }
                "high" => {
                    smc.write_f64(&format!("F{idx}Md"), 1.0)?;
                    smc.write_f64(&format!("F{idx}Tg"), min + (max - min) * 0.78)?;
                }
                "max" => {
                    smc.write_f64(&format!("F{idx}Md"), 1.0)?;
                    smc.write_f64(&format!("F{idx}Tg"), max)?;
                }
                _ => return Err("Unknown fan preset".to_string()),
            }
        }
        Ok(format!("Fan set to {}", preset.to_uppercase()))
    }

    pub fn sample(&mut self) -> SensorStats {
        let mut grouped: BTreeMap<TempGroup, Vec<f64>> = BTreeMap::new();
        let mut raw_temperatures: Vec<SensorReading> = Vec::new();
        let mut fans = Vec::new();
        let mut power_watts = Vec::new();
        let mut voltages = Vec::new();
        let mut currents = Vec::new();

        // 1. Curated AppleSMC temperature keys (cached once at startup -> ~1ms per tick!)
        if let Some(smc) = &self.smc {
            for (key, group) in &self.discovered_temp_keys {
                if let Some(v) = smc.read_f64(key) {
                    if v > 5.0 && v < 125.0 {
                        grouped.entry(*group).or_default().push(v);
                        raw_temperatures.push(SensorReading {
                            key: key.clone(),
                            label: format!("{} ({key})", group_label(*group, &self.internal_ssd_name, self.has_super_tier)),
                            value: v,
                            kind: SensorKind::TemperatureC,
                        });
                    }
                }
            }

            if let Some(fnum) = smc.read_f64("FNum") {
                let count = (fnum.round() as usize).min(8);
                for idx in 0..count {
                    let actual = smc.read_f64(&format!("F{idx}Ac")).unwrap_or(0.0);
                    let min = smc.read_f64(&format!("F{idx}Mn")).unwrap_or(0.0);
                    let max = smc.read_f64(&format!("F{idx}Mx")).unwrap_or(0.0);
                    let target = smc.read_f64(&format!("F{idx}Tg")).unwrap_or(0.0);
                    if max > 0.0 || actual > 0.0 {
                        fans.push(FanReading {
                            index: idx,
                            label: if count == 1 {
                                "System Fan".to_string()
                            } else if idx == 0 {
                                "Left Fan".to_string()
                            } else if idx == 1 {
                                "Right Fan".to_string()
                            } else {
                                format!("Fan {}", idx + 1)
                            },
                            actual_rpm: actual,
                            min_rpm: min,
                            max_rpm: max,
                            target_rpm: target,
                        });
                    }
                }
            }

            for &(key, label) in SMC_POWER_KEYS {
                if let Some(v) = smc.read_f64(key) {
                    if v > 0.01 && v < 400.0 {
                        power_watts.push(SensorReading {
                            key: key.to_string(),
                            label: label.to_string(),
                            value: v,
                            kind: SensorKind::PowerWatts,
                        });
                    }
                }
            }

            for &(key, label) in SMC_VOLTAGE_KEYS {
                if let Some(v) = smc.read_f64(key) {
                    if v > 0.1 && v < 30.0 {
                        voltages.push(SensorReading {
                            key: key.to_string(),
                            label: label.to_string(),
                            value: v,
                            kind: SensorKind::VoltageV,
                        });
                    }
                }
            }

            for &(key, label) in SMC_CURRENT_KEYS {
                if let Some(v) = smc.read_f64(key) {
                    if v.abs() > 0.01 && v.abs() < 40.0 {
                        currents.push(SensorReading {
                            key: key.to_string(),
                            label: label.to_string(),
                            value: v,
                            kind: SensorKind::CurrentA,
                        });
                    }
                }
            }
        }

        // 2. Apple Silicon unprivileged IOHIDEventSystem thermal sensors (used as fallback + Raw tab)
        let mut iohid_cpu_dies = Vec::new();
        for (name, val) in read_iohid_temperatures() {
            if val > 5.0 && val < 125.0 {
                let lower = name.to_ascii_lowercase();
                if name.contains("NAND") {
                    if !grouped.contains_key(&TempGroup::InternalSsd) {
                        grouped.entry(TempGroup::InternalSsd).or_default().push(val);
                    }
                } else if lower.contains("battery") || lower.contains("gas gauge") {
                    grouped.entry(TempGroup::Battery).or_default().push(val);
                } else if name.contains("PMU tdie") {
                    iohid_cpu_dies.push(val);
                }
                raw_temperatures.push(SensorReading {
                    key: name.clone(),
                    label: prettify_raw_iohid_name(&name, &self.internal_ssd_name),
                    value: val,
                    kind: SensorKind::TemperatureC,
                });
            }
        }
        // Only fall back to IOHID CPU die if SMC didn't expose CPU core clusters
        if !iohid_cpu_dies.is_empty()
            && !grouped.contains_key(&TempGroup::CpuSuperCores)
            && !grouped.contains_key(&TempGroup::CpuPerformanceCores)
            && !grouped.contains_key(&TempGroup::CpuDie)
        {
            grouped.insert(TempGroup::CpuDie, iohid_cpu_dies);
        }

        // 3. IOReport Apple Silicon CPU/GPU/ANE/DRAM power metrics
        if let Some(ior) = &mut self.ioreport {
            let p = ior.sample();
            if p.available {
                if p.cpu_watts > 0.001 {
                    power_watts.push(SensorReading {
                        key: "IOReport.CPU".to_string(),
                        label: "CPU Power".to_string(),
                        value: p.cpu_watts,
                        kind: SensorKind::PowerWatts,
                    });
                }
                if p.gpu_watts > 0.001 {
                    power_watts.push(SensorReading {
                        key: "IOReport.GPU".to_string(),
                        label: "GPU Power".to_string(),
                        value: p.gpu_watts,
                        kind: SensorKind::PowerWatts,
                    });
                }
                if p.ane_watts > 0.001 {
                    power_watts.push(SensorReading {
                        key: "IOReport.ANE".to_string(),
                        label: "ANE Power".to_string(),
                        value: p.ane_watts,
                        kind: SensorKind::PowerWatts,
                    });
                }
                if p.dram_watts > 0.001 {
                    power_watts.push(SensorReading {
                        key: "IOReport.DRAM".to_string(),
                        label: "DRAM Power".to_string(),
                        value: p.dram_watts,
                        kind: SensorKind::PowerWatts,
                    });
                }
            }
        }

        // Build clean, human-readable grouped temperatures sorted alphabetically by label!
        let mut temperatures: Vec<SensorReading> = grouped
            .iter()
            .filter_map(|(&group, vals)| {
                if vals.is_empty() {
                    return None;
                }
                let avg = vals.iter().sum::<f64>() / vals.len() as f64;
                let label = group_label(group, &self.internal_ssd_name, self.has_super_tier);
                Some(SensorReading {
                    key: format!("{group:?}"),
                    label,
                    value: avg,
                    kind: SensorKind::TemperatureC,
                })
            })
            .collect();
        temperatures.sort_by(|a, b| a.label.to_ascii_lowercase().cmp(&b.label.to_ascii_lowercase()));

        // Aggregate CPU temperature across real CPU core clusters
        let mut cpu_vals = Vec::new();
        for g in [
            TempGroup::CpuSuperCores,
            TempGroup::CpuPerformanceCores,
            TempGroup::CpuEfficiencyCores,
            TempGroup::CpuDie,
        ] {
            if let Some(vs) = grouped.get(&g) {
                cpu_vals.extend(vs.iter().copied());
            }
        }
        let cpu_temp_c = if !cpu_vals.is_empty() {
            Some(cpu_vals.iter().sum::<f64>() / cpu_vals.len() as f64)
        } else {
            temperatures.first().map(|t| t.value)
        };

        // Real distinct GPU cluster temperature (`Tg*` / `TG0D`)
        let gpu_temp_c = grouped.get(&TempGroup::Graphics).and_then(|vs| {
            if vs.is_empty() {
                None
            } else {
                Some(vs.iter().sum::<f64>() / vs.len() as f64)
            }
        });

        let total_power_watts = power_watts
            .iter()
            .find(|p| p.key == "PSTR")
            .map(|p| p.value)
            .or_else(|| {
                let sum: f64 = power_watts
                    .iter()
                    .filter(|p| p.key.starts_with("IOReport."))
                    .map(|p| p.value)
                    .sum();
                if sum > 0.01 { Some(sum) } else { None }
            });

        SensorStats {
            temperatures,
            raw_temperatures,
            fans,
            power_watts,
            voltages,
            currents,
            cpu_temp_c,
            gpu_temp_c,
            total_power_watts,
        }
    }
}

#[cfg(target_os = "macos")]
fn discover_curated_smc_temp_keys(smc: &SmcConnection) -> (Vec<(String, TempGroup)>, bool) {
    let all_keys = smc.list_keys();
    let has_tcmb = all_keys.iter().any(|k| k == "TCMb");
    let has_tp1 = all_keys.iter().any(|k| k.starts_with("Tp1"));
    let has_super_tier = has_tcmb || has_tp1;

    let mut per_group_counts: BTreeMap<TempGroup, usize> = BTreeMap::new();
    let mut selected = Vec::new();

    for key in all_keys {
        if !key.starts_with('T') {
            continue;
        }
        let Some(group) = classify_smc_temp_key(&key, has_super_tier) else {
            continue;
        };
        // Keep up to 10 representative sensors per cluster so every tick stays <2ms
        let entry = per_group_counts.entry(group).or_insert(0);
        if *entry >= 10 {
            continue;
        }
        if let Some(v) = smc.read_f64(&key) {
            if v > 5.0 && v < 125.0 {
                *entry += 1;
                selected.push((key, group));
            }
        }
    }
    (selected, has_super_tier)
}

#[cfg(target_os = "macos")]
fn classify_smc_temp_key(key: &str, has_super_tier: bool) -> Option<TempGroup> {
    let b = key.as_bytes();
    if b.len() != 4 || b[0] != b'T' {
        return None;
    }
    match key {
        // Airflow (Mac Studio / Mac Pro / iMac / MacBook)
        "TaFL" | "TaFR" => Some(TempGroup::AirflowFront),
        "TaRL" | "TaRR" => Some(TempGroup::AirflowRear),
        "TaLP" => Some(TempGroup::AirflowLeft),
        "TaRF" => Some(TempGroup::AirflowRight),
        // Internal SSD / NAND
        "TH0x" | "TH0a" | "TH0b" | "TN00" | "TN01" | "TN0D" => Some(TempGroup::InternalSsd),
        // Power Supply
        "TPSD" | "TP0P" | "TPSp" => Some(TempGroup::PowerSupply),
        // Thunderbolt Ports
        "TB0p" | "TB1p" | "TBBp" => Some(TempGroup::ThunderboltPorts),
        // USB-C Ports
        "TUCp" | "TI0p" | "TUD0" | "TUD1" | "TUD2" | "TUD3" => Some(TempGroup::UsbCPorts),
        // Wi-Fi
        "TW0p" | "TW0P" => Some(TempGroup::Wifi),
        // Battery (MacBooks)
        "TB0T" | "TB1T" | "TB2T" => Some(TempGroup::Battery),
        // Palm Rest (MacBooks)
        "Ts0P" | "Ts1P" => Some(TempGroup::PalmRest),
        // Intel CPU / GPU fallbacks
        "TC0P" | "TC0D" | "TC0E" | "TC0F" => Some(TempGroup::CpuDie),
        "TG0D" | "TG0P" => Some(TempGroup::Graphics),
        // M5 Max Super Core die max/cluster
        "TCMb" => Some(TempGroup::CpuSuperCores),
        _ => {
            if key.starts_with("Tp0") {
                if has_super_tier {
                    Some(TempGroup::CpuSuperCores)
                } else {
                    Some(TempGroup::CpuPerformanceCores)
                }
            } else if key.starts_with("Tp1") {
                Some(TempGroup::CpuPerformanceCores)
            } else if key.starts_with("Te0") || key.starts_with("Te1") {
                Some(TempGroup::CpuEfficiencyCores)
            } else if key.starts_with("Tg") {
                Some(TempGroup::Graphics)
            } else if key.starts_with("Tm0") || key == "TM1p" || key == "TMVR" {
                Some(TempGroup::Memory)
            } else {
                None
            }
        }
    }
}

#[cfg(target_os = "macos")]
fn group_label(group: TempGroup, internal_ssd_name: &str, has_super_tier: bool) -> String {
    match group {
        TempGroup::InternalSsd => internal_ssd_name.to_string(),
        TempGroup::AirflowFront => "Airflow Front".to_string(),
        TempGroup::AirflowRear => "Airflow Rear".to_string(),
        TempGroup::AirflowLeft => "Airflow Left".to_string(),
        TempGroup::AirflowRight => "Airflow Right".to_string(),
        TempGroup::Battery => "Battery".to_string(),
        TempGroup::CpuEfficiencyCores => "CPU Efficiency Cores".to_string(),
        TempGroup::CpuPerformanceCores => "CPU Performance Cores".to_string(),
        TempGroup::CpuSuperCores => {
            if has_super_tier {
                "CPU Super Cores".to_string()
            } else {
                "CPU Performance Cores".to_string()
            }
        }
        TempGroup::CpuDie => "CPU Die".to_string(),
        TempGroup::Graphics => "Graphics".to_string(),
        TempGroup::Memory => "Memory".to_string(),
        TempGroup::PalmRest => "Palm Rest".to_string(),
        TempGroup::PowerSupply => "Power Supply".to_string(),
        TempGroup::ThunderboltPorts => "Thunderbolt Ports".to_string(),
        TempGroup::UsbCPorts => "USB-C Ports".to_string(),
        TempGroup::Wifi => "Wi-Fi".to_string(),
    }
}

#[cfg(target_os = "macos")]
fn prettify_raw_iohid_name(raw: &str, ssd_name: &str) -> String {
    if let Some(rest) = raw.strip_prefix("PMU tdie") {
        format!("CPU Die {rest}")
    } else if let Some(rest) = raw.strip_prefix("PMU tdev") {
        format!("SoC Thermal {rest}")
    } else if raw == "PMU tcal" {
        "PMU Calibration".to_string()
    } else if raw.contains("NAND") {
        ssd_name.to_string()
    } else if raw.to_ascii_lowercase().contains("battery") || raw.contains("gas gauge") {
        "Battery Thermal".to_string()
    } else {
        raw.to_string()
    }
}
