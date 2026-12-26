#![allow(non_camel_case_types, non_upper_case_globals, dead_code)]

use std::ffi::{c_char, c_int, c_void, CString};
use std::mem;
use std::ptr;

pub type mach_port_t = u32;
pub type host_t = mach_port_t;
pub type kern_return_t = i32;
pub type natural_t = u32;
pub type integer_t = i32;
pub type mach_msg_type_number_t = u32;
pub type vm_size_t = usize;
pub type vm_address_t = usize;

pub const KERN_SUCCESS: kern_return_t = 0;
pub const PROCESSOR_CPU_LOAD_INFO: i32 = 2;
pub const CPU_STATE_MAX: usize = 4;
pub const CPU_STATE_USER: usize = 0;
pub const CPU_STATE_SYSTEM: usize = 1;
pub const CPU_STATE_IDLE: usize = 2;
pub const CPU_STATE_NICE: usize = 3;

pub const HOST_VM_INFO64: i32 = 4;

#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct vm_statistics64_data_t {
    pub free_count: natural_t,
    pub active_count: natural_t,
    pub inactive_count: natural_t,
    pub wire_count: natural_t,
    pub zero_fill_count: u64,
    pub reactivations: u64,
    pub pageins: u64,
    pub pageouts: u64,
    pub faults: u64,
    pub cow_faults: u64,
    pub lookups: u64,
    pub hits: u64,
    pub purges: u64,
    pub purgeable_count: natural_t,
    pub speculative_count: natural_t,
    pub decompressions: u64,
    pub compressions: u64,
    pub swapins: u64,
    pub swapouts: u64,
    pub compressor_page_count: natural_t,
    pub throttled_count: natural_t,
    pub external_page_count: natural_t,
    pub internal_page_count: natural_t,
    pub total_uncompressed_pages_in_compressor: u64,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct xsw_usage {
    pub xsu_total: u64,
    pub xsu_avail: u64,
    pub xsu_used: u64,
    pub xsu_pagesize: u32,
    pub xsu_encrypted: bool,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct mach_timebase_info_data_t {
    pub numer: u32,
    pub denom: u32,
}

extern "C" {
    pub fn mach_host_self() -> host_t;
    pub fn mach_task_self() -> mach_port_t;
    pub fn host_page_size(host: host_t, out_page_size: *mut vm_size_t) -> kern_return_t;
    pub fn host_processor_info(
        host: host_t,
        flavor: i32,
        out_processor_count: *mut natural_t,
        out_processor_info: *mut *mut integer_t,
        out_processor_info_cnt: *mut mach_msg_type_number_t,
    ) -> kern_return_t;
    pub fn host_statistics64(
        host_priv: host_t,
        flavor: i32,
        host_info64_out: *mut integer_t,
        host_info64_out_cnt: *mut mach_msg_type_number_t,
    ) -> kern_return_t;
    pub fn vm_deallocate(
        target_task: mach_port_t,
        address: vm_address_t,
        size: vm_size_t,
    ) -> kern_return_t;
    pub fn mach_timebase_info(info: *mut mach_timebase_info_data_t) -> kern_return_t;
    pub fn mach_absolute_time() -> u64;
    pub fn getloadavg(loadavg: *mut f64, nelem: c_int) -> c_int;
}

pub fn sysctl_u64(name: &str) -> Option<u64> {
    let cname = CString::new(name).ok()?;
    let mut val: u64 = 0;
    let mut len = mem::size_of::<u64>();
    let ret = unsafe {
        libc::sysctlbyname(
            cname.as_ptr(),
            (&mut val as *mut u64).cast::<c_void>(),
            &mut len,
            ptr::null_mut(),
            0,
        )
    };
    if ret == 0 {
        if len == 4 {
            Some((val as u32) as u64)
        } else {
            Some(val)
        }
    } else {
        None
    }
}

pub fn sysctl_i32(name: &str) -> Option<i32> {
    let cname = CString::new(name).ok()?;
    let mut val: i32 = 0;
    let mut len = mem::size_of::<i32>();
    let ret = unsafe {
        libc::sysctlbyname(
            cname.as_ptr(),
            (&mut val as *mut i32).cast::<c_void>(),
            &mut len,
            ptr::null_mut(),
            0,
        )
    };
    if ret == 0 { Some(val) } else { None }
}

pub fn sysctl_string(name: &str) -> Option<String> {
    let cname = CString::new(name).ok()?;
    let mut len: usize = 0;
    let ret = unsafe {
        libc::sysctlbyname(cname.as_ptr(), ptr::null_mut(), &mut len, ptr::null_mut(), 0)
    };
    if ret != 0 || len == 0 {
        return None;
    }
    let mut buf = vec![0u8; len];
    let ret = unsafe {
        libc::sysctlbyname(
            cname.as_ptr(),
            buf.as_mut_ptr().cast::<c_void>(),
            &mut len,
            ptr::null_mut(),
            0,
        )
    };
    if ret != 0 {
        return None;
    }
    while buf.last() == Some(&0) {
        buf.pop();
    }
    String::from_utf8(buf).ok()
}

pub fn sysctl_struct<T: Default>(name: &str) -> Option<T> {
    let cname = CString::new(name).ok()?;
    let mut val = T::default();
    let mut len = mem::size_of::<T>();
    let ret = unsafe {
        libc::sysctlbyname(
            cname.as_ptr(),
            (&mut val as *mut T).cast::<c_void>(),
            &mut len,
            ptr::null_mut(),
            0,
        )
    };
    if ret == 0 { Some(val) } else { None }
}

pub fn timebase_ns_factor() -> f64 {
    let mut info = mach_timebase_info_data_t::default();
    unsafe { mach_timebase_info(&mut info) };
    if info.denom == 0 {
        1.0
    } else {
        info.numer as f64 / info.denom as f64
    }
}

pub fn c_char_array_to_string(arr: &[c_char]) -> String {
    let bytes: Vec<u8> = arr
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}
