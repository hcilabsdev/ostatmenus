use serde::{Deserialize, Serialize};
#[cfg(target_os = "macos")]
use std::ffi::{c_void, CString};
#[cfg(target_os = "macos")]
use std::ptr;

#[cfg(target_os = "macos")]
use crate::sys::cf::{
    cf_dict_get, cf_dict_get_bool, cf_dict_get_i64, cf_dict_get_string, kCFAllocatorDefault,
    CFArrayGetCount, CFArrayGetValueAtIndex, CfRef,
};
#[cfg(target_os = "macos")]
use crate::sys::iokit::{
    kIOMainPortDefault, IOPSCopyPowerSourcesInfo, IOPSCopyPowerSourcesList,
    IOPSGetPowerSourceDescription, IORegistryEntryCreateCFProperties, IOServiceGetMatchingService,
    IOServiceMatching, IoObj, KERN_SUCCESS,
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BatteryStats {
    pub present: bool,
    pub percentage: f64,
    pub is_charging: bool,
    pub is_charged: bool,
    pub external_connected: bool,
    pub power_source: String,
    pub time_remaining_mins: Option<i64>,
    pub cycle_count: Option<i64>,
    pub health_pct: Option<f64>,
    pub design_capacity_mah: Option<i64>,
    pub max_capacity_mah: Option<i64>,
    pub current_capacity_mah: Option<i64>,
    pub voltage_v: Option<f64>,
    pub amperage_a: Option<f64>,
    pub power_watts: Option<f64>,
    pub temperature_c: Option<f64>,
    pub adapter_watts: Option<i64>,
    pub low_power_mode: bool,
    pub ups_name: Option<String>,
    pub ups_pct: Option<f64>,
}

#[cfg(any(target_os = "linux", target_os = "android"))]
pub use crate::linux::sample_battery;
#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos", target_os = "watchos"))]
pub use crate::apple_mobile::sample_battery;
#[cfg(target_os = "windows")]
pub use crate::windows::sample_battery;

#[cfg(target_os = "macos")]
pub fn sample_battery() -> BatteryStats {
    let mut stats = BatteryStats {
        power_source: "AC Power".to_string(),
        ..Default::default()
    };

    // 1. Read IOPowerSources summary
    unsafe {
        if let Some(blob) = CfRef::from_owned(IOPSCopyPowerSourcesInfo()) {
            if let Some(list) = CfRef::from_owned(IOPSCopyPowerSourcesList(blob.as_ptr())) {
                let count = CFArrayGetCount(list.as_ptr());
                for i in 0..count {
                    let ps = CFArrayGetValueAtIndex(list.as_ptr(), i);
                    let desc = IOPSGetPowerSourceDescription(blob.as_ptr(), ps);
                    if desc.is_null() {
                        continue;
                    }
                    let ps_type = cf_dict_get_string(desc, "Type").unwrap_or_default();
                    if ps_type == "UPS" {
                        let cur = cf_dict_get_i64(desc, "Current Capacity").unwrap_or(0) as f64;
                        let max = cf_dict_get_i64(desc, "Max Capacity").unwrap_or(100).max(1) as f64;
                        stats.ups_name = cf_dict_get_string(desc, "Name").or_else(|| Some("UPS".into()));
                        stats.ups_pct = Some((cur / max * 100.0).clamp(0.0, 100.0));
                        continue;
                    }
                    if ps_type != "InternalBattery" {
                        continue;
                    }
                    stats.present = true;
                    let cur = cf_dict_get_i64(desc, "Current Capacity").unwrap_or(0) as f64;
                    let max = cf_dict_get_i64(desc, "Max Capacity").unwrap_or(100).max(1) as f64;
                    stats.percentage = (cur / max * 100.0).clamp(0.0, 100.0);
                    stats.is_charging = cf_dict_get_bool(desc, "Is Charging").unwrap_or(false);
                    stats.is_charged = cf_dict_get_bool(desc, "Is Charged").unwrap_or(false);
                    if let Some(src) = cf_dict_get_string(desc, "Power Source State") {
                        stats.external_connected = src == "AC Power";
                        stats.power_source = src;
                    }
                    let mins = if stats.is_charging {
                        cf_dict_get_i64(desc, "Time to Full Charge")
                    } else {
                        cf_dict_get_i64(desc, "Time to Empty")
                    };
                    if let Some(m) = mins {
                        if m > 0 && m < 6000 {
                            stats.time_remaining_mins = Some(m);
                        }
                    }
                }
            }
        }
    }

    // 2. Enrich from IOKit AppleSmartBattery
    if let Ok(cname) = CString::new("AppleSmartBattery") {
        unsafe {
            let matching = IOServiceMatching(cname.as_ptr());
            if !matching.is_null() {
                let svc = IOServiceGetMatchingService(kIOMainPortDefault, matching);
                if let Some(svc_guard) = IoObj::new(svc) {
                    let mut props_raw = ptr::null_mut();
                    if IORegistryEntryCreateCFProperties(
                        svc_guard.0,
                        &mut props_raw,
                        kCFAllocatorDefault,
                        0,
                    ) == KERN_SUCCESS
                        && !props_raw.is_null()
                    {
                        if let Some(props) = CfRef::from_owned(props_raw.cast::<c_void>()) {
                            let d = props.as_ptr();
                            if cf_dict_get_bool(d, "BatteryInstalled").unwrap_or(false) {
                                stats.present = true;
                            }
                            stats.cycle_count = cf_dict_get_i64(d, "CycleCount");
                            let design = cf_dict_get_i64(d, "DesignCapacity");
                            let raw_max = cf_dict_get_i64(d, "AppleRawMaxCapacity")
                                .or_else(|| cf_dict_get_i64(d, "NominalChargeCapacity"))
                                .or_else(|| cf_dict_get_i64(d, "MaxCapacity"));
                            let raw_cur = cf_dict_get_i64(d, "AppleRawCurrentCapacity")
                                .or_else(|| cf_dict_get_i64(d, "CurrentCapacity"));
                            stats.design_capacity_mah = design;
                            stats.max_capacity_mah = raw_max;
                            stats.current_capacity_mah = raw_cur;

                            if let (Some(des), Some(mx)) = (design, raw_max) {
                                if des > 0 && mx > 0 {
                                    stats.health_pct =
                                        Some(((mx as f64 / des as f64) * 100.0).clamp(0.0, 110.0));
                                }
                            }

                            if let Some(ext) = cf_dict_get_bool(d, "ExternalConnected") {
                                stats.external_connected = ext;
                            }
                            if let Some(chg) = cf_dict_get_bool(d, "IsCharging") {
                                stats.is_charging = chg;
                            }

                            if let Some(mv) = cf_dict_get_i64(d, "Voltage") {
                                let v = mv as f64 / 1000.0;
                                stats.voltage_v = Some(v);
                                if let Some(ma) = cf_dict_get_i64(d, "InstantAmperage")
                                    .or_else(|| cf_dict_get_i64(d, "Amperage"))
                                {
                                    let a = ma as f64 / 1000.0;
                                    stats.amperage_a = Some(a);
                                    stats.power_watts = Some(v * a);
                                }
                            }

                            if let Some(temp_raw) = cf_dict_get_i64(d, "Temperature") {
                                // AppleSmartBattery reports temperature in deci-Kelvin or centi-Celsius
                                let c = if temp_raw > 2000 {
                                    (temp_raw as f64 / 100.0) - 273.15
                                } else {
                                    temp_raw as f64 / 100.0
                                };
                                if c > -10.0 && c < 90.0 {
                                    stats.temperature_c = Some(c);
                                }
                            }

                            let adapter = cf_dict_get(d, "AdapterDetails");
                            if !adapter.is_null() {
                                stats.adapter_watts = cf_dict_get_i64(adapter, "Watts");
                            }
                        }
                    }
                }
            }
        }
    }

    // Cache `pmset -g` (low power mode) for 15s so we never spawn a subprocess on every 2s UI tick.
    static LPM_CACHE: std::sync::OnceLock<std::sync::Mutex<(std::time::Instant, bool)>> =
        std::sync::OnceLock::new();
    let cache = LPM_CACHE.get_or_init(|| {
        std::sync::Mutex::new((
            std::time::Instant::now() - std::time::Duration::from_secs(60),
            false,
        ))
    });
    stats.low_power_mode = if let Ok(mut guard) = cache.lock() {
        if guard.0.elapsed() >= std::time::Duration::from_secs(15) {
            let lpm = std::process::Command::new("/usr/bin/pmset")
                .args(["-g"])
                .output()
                .ok()
                .map(|o| {
                    String::from_utf8_lossy(&o.stdout)
                        .lines()
                        .any(|l| l.contains("lowpowermode") && l.trim().ends_with('1'))
                })
                .unwrap_or(false);
            *guard = (std::time::Instant::now(), lpm);
        }
        guard.1
    } else {
        false
    };

    stats
}
