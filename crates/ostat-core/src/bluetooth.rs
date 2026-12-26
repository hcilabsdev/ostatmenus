use serde::{Deserialize, Serialize};
#[cfg(target_os = "macos")]
use std::ffi::{c_void, CString};
#[cfg(target_os = "macos")]
use std::ptr;

#[cfg(target_os = "macos")]
use crate::sys::cf::{
    cf_dict_get_i64, cf_dict_get_string, kCFAllocatorDefault, CfRef,
};
#[cfg(target_os = "macos")]
use crate::sys::iokit::{
    io_iterator_t, kIOMainPortDefault, IOIteratorNext, IORegistryEntryCreateCFProperties,
    IOServiceGetMatchingServices, IOServiceMatching, IoObj, KERN_SUCCESS,
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BluetoothDeviceBattery {
    pub name: String,
    pub transport: String,
    pub battery_pct: i64,
    pub device_kind: String,
}

#[cfg(any(target_os = "linux", target_os = "android"))]
pub use crate::linux::sample_bluetooth_batteries;
#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos", target_os = "watchos"))]
pub use crate::apple_mobile::sample_bluetooth_batteries;
#[cfg(target_os = "windows")]
pub use crate::windows::sample_bluetooth_batteries;

/// Reads battery percentages of connected Bluetooth / Apple HID peripherals
/// (Magic Keyboard, Magic Mouse, Magic Trackpad, AirPods, headsets) via IOKit.
#[cfg(target_os = "macos")]
pub fn sample_bluetooth_batteries() -> Vec<BluetoothDeviceBattery> {
    let mut devices = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for class_name in [
        "AppleDeviceManagementHIDEventService",
        "IOHIDDevice",
        "BNBTrackpadDevice",
        "BNBMouseDevice",
        "AppleBluetoothHIDKeyboard",
    ] {
        let Ok(cname) = CString::new(class_name) else {
            continue;
        };
        unsafe {
            let matching = IOServiceMatching(cname.as_ptr());
            if matching.is_null() {
                continue;
            }
            let mut iter: io_iterator_t = 0;
            if IOServiceGetMatchingServices(kIOMainPortDefault, matching, &mut iter) != KERN_SUCCESS
            {
                continue;
            }
            let Some(_iter_guard) = IoObj::new(iter) else {
                continue;
            };

            loop {
                let entry = IOIteratorNext(iter);
                let Some(entry_guard) = IoObj::new(entry) else {
                    break;
                };
                let mut props_raw = ptr::null_mut();
                if IORegistryEntryCreateCFProperties(
                    entry_guard.0,
                    &mut props_raw,
                    kCFAllocatorDefault,
                    0,
                ) != KERN_SUCCESS
                    || props_raw.is_null()
                {
                    continue;
                }
                let Some(props) = CfRef::from_owned(props_raw.cast::<c_void>()) else {
                    continue;
                };
                let d = props.as_ptr();
                let Some(pct) = cf_dict_get_i64(d, "BatteryPercent") else {
                    continue;
                };
                if !(0..=100).contains(&pct) {
                    continue;
                }
                let name = cf_dict_get_string(d, "Product")
                    .or_else(|| cf_dict_get_string(d, "DeviceName"))
                    .unwrap_or_else(|| "Bluetooth Device".to_string());
                let transport = cf_dict_get_string(d, "Transport")
                    .unwrap_or_else(|| "Bluetooth".to_string());
                let key = format!("{name}:{pct}");
                if !seen.insert(key) {
                    continue;
                }
                let nl = name.to_ascii_lowercase();
                let device_kind = if nl.contains("airpods") || nl.contains("headphone") || nl.contains("beats") {
                    "audio"
                } else if nl.contains("keyboard") {
                    "keyboard"
                } else if nl.contains("mouse") {
                    "mouse"
                } else if nl.contains("trackpad") {
                    "trackpad"
                } else {
                    "peripheral"
                }
                .to_string();

                devices.push(BluetoothDeviceBattery {
                    name,
                    transport,
                    battery_pct: pct,
                    device_kind,
                });
            }
        }
    }

    devices.sort_by(|a, b| a.name.cmp(&b.name));
    devices
}
