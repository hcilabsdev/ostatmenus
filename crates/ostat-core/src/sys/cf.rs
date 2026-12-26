#![allow(non_camel_case_types, non_upper_case_globals, dead_code)]

use std::ffi::{c_char, c_void, CStr, CString};
use std::ptr;

pub type CFTypeRef = *const c_void;
pub type CFAllocatorRef = *const c_void;
pub type CFStringRef = *const c_void;
pub type CFDictionaryRef = *const c_void;
pub type CFMutableDictionaryRef = *mut c_void;
pub type CFArrayRef = *const c_void;
pub type CFNumberRef = *const c_void;
pub type CFBooleanRef = *const c_void;
pub type CFDataRef = *const c_void;
pub type CFIndex = isize;
pub type CFTypeID = usize;
pub type CFStringEncoding = u32;

pub const kCFStringEncodingUTF8: CFStringEncoding = 0x0800_0100;
pub const kCFNumberSInt32Type: i32 = 3;
pub const kCFNumberSInt64Type: i32 = 4;
pub const kCFNumberFloat64Type: i32 = 6;
pub const kCFNumberIntType: i32 = 9;

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    pub static kCFAllocatorDefault: CFAllocatorRef;
    pub static kCFTypeDictionaryKeyCallBacks: c_void;
    pub static kCFTypeDictionaryValueCallBacks: c_void;

    pub fn CFRelease(cf: CFTypeRef);
    pub fn CFRetain(cf: CFTypeRef) -> CFTypeRef;
    pub fn CFGetTypeID(cf: CFTypeRef) -> CFTypeID;

    pub fn CFStringGetTypeID() -> CFTypeID;
    pub fn CFNumberGetTypeID() -> CFTypeID;
    pub fn CFBooleanGetTypeID() -> CFTypeID;
    pub fn CFDictionaryGetTypeID() -> CFTypeID;
    pub fn CFArrayGetTypeID() -> CFTypeID;
    pub fn CFDataGetTypeID() -> CFTypeID;

    pub fn CFStringCreateWithCString(
        alloc: CFAllocatorRef,
        c_str: *const c_char,
        encoding: CFStringEncoding,
    ) -> CFStringRef;
    pub fn CFStringGetCString(
        the_string: CFStringRef,
        buffer: *mut c_char,
        buffer_size: CFIndex,
        encoding: CFStringEncoding,
    ) -> bool;
    pub fn CFStringGetLength(the_string: CFStringRef) -> CFIndex;

    pub fn CFDictionaryCreateMutable(
        allocator: CFAllocatorRef,
        capacity: CFIndex,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> CFMutableDictionaryRef;
    pub fn CFDictionarySetValue(
        the_dict: CFMutableDictionaryRef,
        key: *const c_void,
        value: *const c_void,
    );
    pub fn CFDictionaryGetValue(the_dict: CFDictionaryRef, key: *const c_void) -> *const c_void;
    pub fn CFDictionaryGetCount(the_dict: CFDictionaryRef) -> CFIndex;
    pub fn CFDictionaryGetKeysAndValues(
        the_dict: CFDictionaryRef,
        keys: *mut *const c_void,
        values: *mut *const c_void,
    );

    pub fn CFArrayGetCount(the_array: CFArrayRef) -> CFIndex;
    pub fn CFArrayGetValueAtIndex(the_array: CFArrayRef, idx: CFIndex) -> *const c_void;

    pub fn CFNumberCreate(
        allocator: CFAllocatorRef,
        the_type: i32,
        value_ptr: *const c_void,
    ) -> CFNumberRef;
    pub fn CFNumberGetValue(
        number: CFNumberRef,
        the_type: i32,
        value_ptr: *mut c_void,
    ) -> bool;

    pub fn CFBooleanGetValue(boolean: CFBooleanRef) -> bool;
}

/// Owned CoreFoundation reference that calls `CFRelease` on drop.
pub struct CfRef(pub CFTypeRef);

impl CfRef {
    pub unsafe fn from_owned(ptr: CFTypeRef) -> Option<Self> {
        if ptr.is_null() {
            None
        } else {
            Some(Self(ptr))
        }
    }

    pub fn as_ptr(&self) -> CFTypeRef {
        self.0
    }
}

impl Drop for CfRef {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CFRelease(self.0) };
        }
    }
}

pub fn cf_string(s: &str) -> Option<CfRef> {
    let c = CString::new(s).ok()?;
    unsafe {
        CfRef::from_owned(CFStringCreateWithCString(
            kCFAllocatorDefault,
            c.as_ptr(),
            kCFStringEncodingUTF8,
        ))
    }
}

pub fn cf_number_i32(v: i32) -> Option<CfRef> {
    unsafe {
        CfRef::from_owned(CFNumberCreate(
            kCFAllocatorDefault,
            kCFNumberSInt32Type,
            (&v as *const i32).cast::<c_void>(),
        ))
    }
}

pub unsafe fn cf_to_string(ptr: CFTypeRef) -> Option<String> {
    if ptr.is_null() || CFGetTypeID(ptr) != CFStringGetTypeID() {
        return None;
    }
    let len = CFStringGetLength(ptr);
    let cap = (len as usize) * 4 + 16;
    let mut buf = vec![0u8; cap];
    if CFStringGetCString(
        ptr,
        buf.as_mut_ptr().cast::<c_char>(),
        cap as CFIndex,
        kCFStringEncodingUTF8,
    ) {
        let cstr = CStr::from_ptr(buf.as_ptr().cast::<c_char>());
        return Some(cstr.to_string_lossy().into_owned());
    }
    None
}

pub unsafe fn cf_to_i64(ptr: CFTypeRef) -> Option<i64> {
    if ptr.is_null() {
        return None;
    }
    let tid = CFGetTypeID(ptr);
    if tid == CFNumberGetTypeID() {
        let mut v: i64 = 0;
        if CFNumberGetValue(ptr, kCFNumberSInt64Type, (&mut v as *mut i64).cast::<c_void>()) {
            return Some(v);
        }
        let mut f: f64 = 0.0;
        if CFNumberGetValue(ptr, kCFNumberFloat64Type, (&mut f as *mut f64).cast::<c_void>()) {
            return Some(f as i64);
        }
    } else if tid == CFBooleanGetTypeID() {
        return Some(if CFBooleanGetValue(ptr) { 1 } else { 0 });
    }
    None
}

pub unsafe fn cf_to_f64(ptr: CFTypeRef) -> Option<f64> {
    if ptr.is_null() {
        return None;
    }
    let tid = CFGetTypeID(ptr);
    if tid == CFNumberGetTypeID() {
        let mut f: f64 = 0.0;
        if CFNumberGetValue(ptr, kCFNumberFloat64Type, (&mut f as *mut f64).cast::<c_void>()) {
            return Some(f);
        }
        let mut v: i64 = 0;
        if CFNumberGetValue(ptr, kCFNumberSInt64Type, (&mut v as *mut i64).cast::<c_void>()) {
            return Some(v as f64);
        }
    }
    None
}

pub unsafe fn cf_to_bool(ptr: CFTypeRef) -> Option<bool> {
    if ptr.is_null() {
        return None;
    }
    let tid = CFGetTypeID(ptr);
    if tid == CFBooleanGetTypeID() {
        return Some(CFBooleanGetValue(ptr));
    }
    if tid == CFNumberGetTypeID() {
        return cf_to_i64(ptr).map(|v| v != 0);
    }
    None
}

pub unsafe fn cf_dict_get(dict: CFDictionaryRef, key: &str) -> CFTypeRef {
    if dict.is_null() || CFGetTypeID(dict) != CFDictionaryGetTypeID() {
        return ptr::null();
    }
    let Some(k) = cf_string(key) else {
        return ptr::null();
    };
    CFDictionaryGetValue(dict, k.as_ptr())
}

pub unsafe fn cf_dict_get_string(dict: CFDictionaryRef, key: &str) -> Option<String> {
    cf_to_string(cf_dict_get(dict, key))
}

pub unsafe fn cf_dict_get_i64(dict: CFDictionaryRef, key: &str) -> Option<i64> {
    cf_to_i64(cf_dict_get(dict, key))
}

pub unsafe fn cf_dict_get_f64(dict: CFDictionaryRef, key: &str) -> Option<f64> {
    cf_to_f64(cf_dict_get(dict, key))
}

pub unsafe fn cf_dict_get_bool(dict: CFDictionaryRef, key: &str) -> Option<bool> {
    cf_to_bool(cf_dict_get(dict, key))
}
