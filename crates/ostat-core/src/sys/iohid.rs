#![allow(non_camel_case_types, non_upper_case_globals, dead_code)]

use std::ffi::c_void;

use super::cf::{
    cf_number_i32, cf_string, cf_to_string, kCFAllocatorDefault, kCFTypeDictionaryKeyCallBacks,
    kCFTypeDictionaryValueCallBacks, CFAllocatorRef, CFArrayGetCount, CFArrayGetValueAtIndex,
    CFArrayRef, CFDictionaryCreateMutable, CFDictionaryRef, CFDictionarySetValue, CFRelease,
    CFStringRef, CFTypeRef, CfRef,
};

pub type IOHIDEventSystemClientRef = *const c_void;
pub type IOHIDServiceClientRef = *const c_void;
pub type IOHIDEventRef = *const c_void;

const kIOHIDEventTypeTemperature: i32 = 15;
const kIOHIDEventFieldTemperatureLevel: i32 = 15 << 16;

// Apple Silicon vendor-defined thermal sensor page/usage
const kHIDPage_AppleVendor: i32 = 0xff00;
const kHIDUsage_AppleVendor_TemperatureSensor: i32 = 5;

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOHIDEventSystemClientCreate(allocator: CFAllocatorRef) -> IOHIDEventSystemClientRef;
    fn IOHIDEventSystemClientSetMatching(
        client: IOHIDEventSystemClientRef,
        match_dict: CFDictionaryRef,
    );
    fn IOHIDEventSystemClientCopyServices(client: IOHIDEventSystemClientRef) -> CFArrayRef;
    fn IOHIDServiceClientCopyProperty(
        service: IOHIDServiceClientRef,
        key: CFStringRef,
    ) -> CFTypeRef;
    fn IOHIDServiceClientCopyEvent(
        service: IOHIDServiceClientRef,
        event_type: i64,
        matching: i32,
        options: i64,
    ) -> IOHIDEventRef;
    fn IOHIDEventGetFloatValue(event: IOHIDEventRef, field: i32) -> f64;
}

/// Reads Apple Silicon IOHIDEventSystem thermal sensors (works unprivileged!).
pub fn read_iohid_temperatures() -> Vec<(String, f64)> {
    let mut results = Vec::new();
    unsafe {
        let client_raw = IOHIDEventSystemClientCreate(kCFAllocatorDefault);
        let Some(client) = CfRef::from_owned(client_raw) else {
            return results;
        };

        let matching_raw = CFDictionaryCreateMutable(
            kCFAllocatorDefault,
            2,
            &kCFTypeDictionaryKeyCallBacks,
            &kCFTypeDictionaryValueCallBacks,
        );
        let Some(matching) = CfRef::from_owned(matching_raw.cast::<c_void>()) else {
            return results;
        };

        if let (Some(k_page), Some(v_page), Some(k_usage), Some(v_usage)) = (
            cf_string("PrimaryUsagePage"),
            cf_number_i32(kHIDPage_AppleVendor),
            cf_string("PrimaryUsage"),
            cf_number_i32(kHIDUsage_AppleVendor_TemperatureSensor),
        ) {
            CFDictionarySetValue(matching_raw, k_page.as_ptr(), v_page.as_ptr());
            CFDictionarySetValue(matching_raw, k_usage.as_ptr(), v_usage.as_ptr());
            IOHIDEventSystemClientSetMatching(client.as_ptr(), matching.as_ptr());
        }

        let services_raw = IOHIDEventSystemClientCopyServices(client.as_ptr());
        let Some(services) = CfRef::from_owned(services_raw) else {
            return results;
        };

        let Some(k_product) = cf_string("Product") else {
            return results;
        };

        let count = CFArrayGetCount(services.as_ptr());
        for i in 0..count {
            let svc = CFArrayGetValueAtIndex(services.as_ptr(), i);
            if svc.is_null() {
                continue;
            }
            let name_ref = IOHIDServiceClientCopyProperty(svc, k_product.as_ptr());
            let name = if !name_ref.is_null() {
                let s = cf_to_string(name_ref);
                CFRelease(name_ref);
                s
            } else {
                None
            };
            let Some(name) = name else {
                continue;
            };

            let event = IOHIDServiceClientCopyEvent(
                svc,
                kIOHIDEventTypeTemperature as i64,
                0,
                0,
            );
            if event.is_null() {
                continue;
            }
            let temp = IOHIDEventGetFloatValue(event, kIOHIDEventFieldTemperatureLevel);
            CFRelease(event);
            if temp.is_finite() && temp > -20.0 && temp < 140.0 {
                results.push((name, temp));
            }
        }
    }
    results
}
