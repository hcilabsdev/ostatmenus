#![allow(non_camel_case_types, dead_code)]

use std::ffi::{c_void, CString};
use std::ptr;
use std::time::Instant;

use super::cf::{
    cf_dict_get, cf_string, cf_to_string, CFArrayGetCount, CFArrayGetValueAtIndex, CFDictionaryRef,
    CFMutableDictionaryRef, CFStringRef, CfRef,
};

type IOReportCopyChannelsInGroupFn =
    unsafe extern "C" fn(CFStringRef, CFStringRef, u64, u64, u64) -> CFMutableDictionaryRef;
type IOReportCreateSubscriptionFn = unsafe extern "C" fn(
    *const c_void,
    CFMutableDictionaryRef,
    *mut CFMutableDictionaryRef,
    u64,
    *const c_void,
) -> *const c_void;
type IOReportCreateSamplesFn =
    unsafe extern "C" fn(*const c_void, CFMutableDictionaryRef, *const c_void) -> CFDictionaryRef;
type IOReportCreateSamplesDeltaFn =
    unsafe extern "C" fn(CFDictionaryRef, CFDictionaryRef, *const c_void) -> CFDictionaryRef;
type IOReportChannelGetGroupFn = unsafe extern "C" fn(CFDictionaryRef) -> CFStringRef;
type IOReportChannelGetChannelNameFn = unsafe extern "C" fn(CFDictionaryRef) -> CFStringRef;
type IOReportChannelGetUnitLabelFn = unsafe extern "C" fn(CFDictionaryRef) -> CFStringRef;
type IOReportSimpleGetIntegerValueFn = unsafe extern "C" fn(CFDictionaryRef, i32) -> i64;

#[derive(Debug, Default, Clone)]
pub struct PowerSample {
    pub cpu_watts: f64,
    pub gpu_watts: f64,
    pub ane_watts: f64,
    pub dram_watts: f64,
    pub package_watts: f64,
    pub available: bool,
}

/// Dynamic loader for macOS `libIOReport.dylib` to read Apple Silicon CPU/GPU/ANE/DRAM power in Watts.
pub struct IoReportPowerReader {
    _lib: *mut c_void,
    subscription: *const c_void,
    sub_channels: CfRef,
    create_samples: IOReportCreateSamplesFn,
    create_delta: IOReportCreateSamplesDeltaFn,
    get_group: IOReportChannelGetGroupFn,
    get_name: IOReportChannelGetChannelNameFn,
    get_unit: IOReportChannelGetUnitLabelFn,
    get_int: IOReportSimpleGetIntegerValueFn,
    prev_sample: Option<(CfRef, Instant)>,
}

// SAFETY: IoReportPowerReader is only accessed while protected by external synchronization or single collector thread.
unsafe impl Send for IoReportPowerReader {}

impl IoReportPowerReader {
    pub fn new() -> Option<Self> {
        unsafe {
            let path = CString::new("/usr/lib/libIOReport.dylib").ok()?;
            let lib = libc::dlopen(path.as_ptr(), libc::RTLD_LAZY);
            if lib.is_null() {
                return None;
            }

            macro_rules! load_sym {
                ($name:literal, $ty:ty) => {{
                    let cname = CString::new($name).ok()?;
                    let ptr = libc::dlsym(lib, cname.as_ptr());
                    if ptr.is_null() {
                        libc::dlclose(lib);
                        return None;
                    }
                    std::mem::transmute::<*mut c_void, $ty>(ptr)
                }};
            }

            let copy_group =
                load_sym!("IOReportCopyChannelsInGroup", IOReportCopyChannelsInGroupFn);
            let create_sub =
                load_sym!("IOReportCreateSubscription", IOReportCreateSubscriptionFn);
            let create_samples = load_sym!("IOReportCreateSamples", IOReportCreateSamplesFn);
            let create_delta =
                load_sym!("IOReportCreateSamplesDelta", IOReportCreateSamplesDeltaFn);
            let get_group = load_sym!("IOReportChannelGetGroup", IOReportChannelGetGroupFn);
            let get_name =
                load_sym!("IOReportChannelGetChannelName", IOReportChannelGetChannelNameFn);
            let get_unit = load_sym!("IOReportChannelGetUnitLabel", IOReportChannelGetUnitLabelFn);
            let get_int =
                load_sym!("IOReportSimpleGetIntegerValue", IOReportSimpleGetIntegerValueFn);

            let group_name = cf_string("Energy Model")?;
            let channels_raw = copy_group(group_name.as_ptr(), ptr::null(), 0, 0, 0);
            let Some(_channels_guard) = CfRef::from_owned(channels_raw.cast::<c_void>()) else {
                libc::dlclose(lib);
                return None;
            };

            let mut sub_channels_raw: CFMutableDictionaryRef = ptr::null_mut();
            let subscription = create_sub(
                ptr::null(),
                channels_raw,
                &mut sub_channels_raw,
                0,
                ptr::null(),
            );
            if subscription.is_null() || sub_channels_raw.is_null() {
                libc::dlclose(lib);
                return None;
            }

            let sub_channels = CfRef::from_owned(sub_channels_raw.cast::<c_void>())?;

            let mut reader = Self {
                _lib: lib,
                subscription,
                sub_channels,
                create_samples,
                create_delta,
                get_group,
                get_name,
                get_unit,
                get_int,
                prev_sample: None,
            };
            // Take initial baseline sample
            let first = (reader.create_samples)(
                reader.subscription,
                reader.sub_channels.as_ptr() as CFMutableDictionaryRef,
                ptr::null(),
            );
            if let Some(first_ref) = CfRef::from_owned(first) {
                reader.prev_sample = Some((first_ref, Instant::now()));
            }
            Some(reader)
        }
    }

    pub fn sample(&mut self) -> PowerSample {
        let now = Instant::now();
        let cur_raw = unsafe {
            (self.create_samples)(
                self.subscription,
                self.sub_channels.as_ptr() as CFMutableDictionaryRef,
                ptr::null(),
            )
        };
        let Some(cur) = (unsafe { CfRef::from_owned(cur_raw) }) else {
            return PowerSample::default();
        };

        let mut out = PowerSample::default();
        if let Some((prev, prev_time)) = self.prev_sample.take() {
            let dt = now.duration_since(prev_time).as_secs_f64();
            if dt > 0.05 {
                let delta_raw =
                    unsafe { (self.create_delta)(prev.as_ptr(), cur.as_ptr(), ptr::null()) };
                if let Some(delta) = unsafe { CfRef::from_owned(delta_raw) } {
                    let arr = unsafe { cf_dict_get(delta.as_ptr(), "IOReportChannels") };
                    if !arr.is_null() {
                        let count = unsafe { CFArrayGetCount(arr) };
                        for i in 0..count {
                            let ch = unsafe { CFArrayGetValueAtIndex(arr, i) };
                            if ch.is_null() {
                                continue;
                            }
                            let group = unsafe { cf_to_string((self.get_group)(ch)) }
                                .unwrap_or_default();
                            if group != "Energy Model" {
                                continue;
                            }
                            let name = unsafe { cf_to_string((self.get_name)(ch)) }
                                .unwrap_or_default();
                            let unit = unsafe { cf_to_string((self.get_unit)(ch)) }
                                .unwrap_or_default();
                            let raw_val = unsafe { (self.get_int)(ch, 0) } as f64;
                            if raw_val < 0.0 {
                                continue;
                            }
                            let joules = match unit.trim() {
                                "mJ" => raw_val * 1e-3,
                                "uJ" => raw_val * 1e-6,
                                "nJ" => raw_val * 1e-9,
                                "J" => raw_val,
                                _ => continue,
                            };
                            let watts = joules / dt;
                            if !watts.is_finite() || watts > 500.0 {
                                continue;
                            }
                            let nl = name.to_ascii_lowercase();
                            if nl == "cpu energy" || nl == "ecpu" || nl == "pcpu" {
                                out.cpu_watts += watts;
                                out.available = true;
                            } else if nl == "gpu energy" || nl == "gpu" {
                                out.gpu_watts += watts;
                                out.available = true;
                            } else if nl.starts_with("ane") {
                                out.ane_watts += watts;
                                out.available = true;
                            } else if nl.contains("dram") {
                                out.dram_watts += watts;
                                out.available = true;
                            }
                        }
                        if out.available {
                            out.package_watts =
                                out.cpu_watts + out.gpu_watts + out.ane_watts + out.dram_watts;
                        }
                    }
                }
            }
        }
        self.prev_sample = Some((cur, now));
        out
    }
}
