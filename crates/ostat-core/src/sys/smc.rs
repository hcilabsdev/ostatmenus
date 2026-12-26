#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::ffi::{c_void, CString};
use std::mem;

use super::iokit::{
    io_connect_t, kIOMainPortDefault, IOConnectCallStructMethod, IOObjectRelease, IOServiceClose,
    IOServiceGetMatchingService, IOServiceMatching, IOServiceOpen, KERN_SUCCESS,
};
use super::mach::mach_task_self;

const KERNEL_INDEX_SMC: u32 = 2;
const SMC_CMD_READ_BYTES: u8 = 5;
const SMC_CMD_WRITE_BYTES: u8 = 6;
const SMC_CMD_READ_INDEX: u8 = 8;
const SMC_CMD_READ_KEYINFO: u8 = 9;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SMCKeyData_vers_t {
    major: u8,
    minor: u8,
    build: u8,
    reserved: u8,
    release: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SMCKeyData_pLimitData_t {
    version: u16,
    length: u16,
    cpu_p_limit: u32,
    gpu_p_limit: u32,
    mem_p_limit: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SMCKeyData_keyInfo_t {
    data_size: u32,
    data_type: u32,
    data_attributes: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct SMCKeyData_t {
    key: u32,
    vers: SMCKeyData_vers_t,
    p_limit_data: SMCKeyData_pLimitData_t,
    key_info: SMCKeyData_keyInfo_t,
    result: u8,
    status: u8,
    data8: u8,
    data32: u32,
    bytes: [u8; 32],
}

impl Default for SMCKeyData_t {
    fn default() -> Self {
        unsafe { mem::zeroed() }
    }
}

pub struct SmcConnection {
    conn: io_connect_t,
}

impl SmcConnection {
    pub fn open() -> Option<Self> {
        let name = CString::new("AppleSMC").ok()?;
        unsafe {
            let matching = IOServiceMatching(name.as_ptr());
            if matching.is_null() {
                return None;
            }
            let service = IOServiceGetMatchingService(kIOMainPortDefault, matching);
            if service == 0 {
                return None;
            }
            let mut conn: io_connect_t = 0;
            let kr = IOServiceOpen(service, mach_task_self(), 0, &mut conn);
            IOObjectRelease(service);
            if kr == KERN_SUCCESS && conn != 0 {
                Some(Self { conn })
            } else {
                None
            }
        }
    }

    fn str_to_key(key: &str) -> Option<u32> {
        let b = key.as_bytes();
        if b.len() != 4 {
            return None;
        }
        Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn key_to_type(dt: u32) -> [u8; 4] {
        dt.to_be_bytes()
    }

    fn call(&self, input: &SMCKeyData_t) -> Option<SMCKeyData_t> {
        let mut output = SMCKeyData_t::default();
        let mut out_size = mem::size_of::<SMCKeyData_t>();
        let kr = unsafe {
            IOConnectCallStructMethod(
                self.conn,
                KERNEL_INDEX_SMC,
                (input as *const SMCKeyData_t).cast::<c_void>(),
                mem::size_of::<SMCKeyData_t>(),
                (&mut output as *mut SMCKeyData_t).cast::<c_void>(),
                &mut out_size,
            )
        };
        if kr == KERN_SUCCESS && output.result == 0 {
            Some(output)
        } else {
            None
        }
    }

    /// Enumerates all SMC 4-character keys exposed by AppleSMC via `#KEY` + `SMC_CMD_READ_INDEX`.
    pub fn list_keys(&self) -> Vec<String> {
        let count = self.read_f64("#KEY").unwrap_or(0.0).round() as u32;
        let max_n = count.min(4096);
        let mut out = Vec::with_capacity(max_n as usize);
        for idx in 0..max_n {
            let mut input = SMCKeyData_t::default();
            input.data8 = SMC_CMD_READ_INDEX;
            input.data32 = idx;
            if let Some(res) = self.call(&input) {
                let b = res.key.to_be_bytes();
                if b.iter().all(|&c| c.is_ascii_graphic() || c == b' ') {
                    if let Ok(s) = std::str::from_utf8(&b) {
                        out.push(s.to_string());
                    }
                }
            }
        }
        out
    }

    pub fn read_key(&self, key: &str) -> Option<(u32, u32, [u8; 32])> {
        let k = Self::str_to_key(key)?;
        let mut info_in = SMCKeyData_t::default();
        info_in.key = k;
        info_in.data8 = SMC_CMD_READ_KEYINFO;
        let info_out = self.call(&info_in)?;

        let data_size = info_out.key_info.data_size;
        let data_type = info_out.key_info.data_type;
        if data_size == 0 || data_size > 32 {
            return None;
        }

        let mut read_in = SMCKeyData_t::default();
        read_in.key = k;
        read_in.key_info.data_size = data_size;
        read_in.data8 = SMC_CMD_READ_BYTES;
        let read_out = self.call(&read_in)?;
        Some((data_type, data_size, read_out.bytes))
    }

    pub fn read_f64(&self, key: &str) -> Option<f64> {
        let (dtype, size, bytes) = self.read_key(key)?;
        let t = Self::key_to_type(dtype);
        match &t {
            b"flt " if size >= 4 => {
                // Apple Silicon SMC stores IEEE 754 float in little-endian
                let v = f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                if v.is_finite() { Some(v as f64) } else { None }
            }
            b"sp78" if size >= 2 => {
                let raw = i16::from_be_bytes([bytes[0], bytes[1]]);
                Some(raw as f64 / 256.0)
            }
            b"sp87" if size >= 2 => {
                let raw = i16::from_be_bytes([bytes[0], bytes[1]]);
                Some(raw as f64 / 128.0)
            }
            b"sp69" if size >= 2 => {
                let raw = i16::from_be_bytes([bytes[0], bytes[1]]);
                Some(raw as f64 / 512.0)
            }
            b"sp5a" if size >= 2 => {
                let raw = i16::from_be_bytes([bytes[0], bytes[1]]);
                Some(raw as f64 / 1024.0)
            }
            b"sp4b" if size >= 2 => {
                let raw = i16::from_be_bytes([bytes[0], bytes[1]]);
                Some(raw as f64 / 2048.0)
            }
            b"fpe2" if size >= 2 => {
                let raw = u16::from_be_bytes([bytes[0], bytes[1]]);
                Some(raw as f64 / 4.0)
            }
            b"ui8 " if size >= 1 => Some(bytes[0] as f64),
            b"ui16" if size >= 2 => Some(u16::from_be_bytes([bytes[0], bytes[1]]) as f64),
            b"ui32" if size >= 4 => {
                Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f64)
            }
            b"si16" if size >= 2 => Some(i16::from_be_bytes([bytes[0], bytes[1]]) as f64),
            _ => None,
        }
    }

    /// Writes a target value to an SMC key (used for manual fan mode/target RPM when authorized).
    pub fn write_f64(&self, key: &str, value: f64) -> Result<(), String> {
        let k = Self::str_to_key(key).ok_or_else(|| "invalid SMC key".to_string())?;
        let (dtype, size, _) = self
            .read_key(key)
            .ok_or_else(|| format!("SMC key {key} not readable"))?;
        let t = Self::key_to_type(dtype);
        let mut bytes = [0u8; 32];
        match &t {
            b"flt " if size >= 4 => {
                let b = (value as f32).to_le_bytes();
                bytes[..4].copy_from_slice(&b);
            }
            b"fpe2" if size >= 2 => {
                let raw = ((value * 4.0).clamp(0.0, 65535.0)) as u16;
                let b = raw.to_be_bytes();
                bytes[..2].copy_from_slice(&b);
            }
            b"ui8 " if size >= 1 => {
                bytes[0] = value.clamp(0.0, 255.0) as u8;
            }
            _ => return Err(format!("unsupported SMC write type for {key}")),
        }

        let mut write_in = SMCKeyData_t::default();
        write_in.key = k;
        write_in.key_info.data_size = size;
        write_in.data8 = SMC_CMD_WRITE_BYTES;
        write_in.bytes = bytes;
        self.call(&write_in)
            .map(|_| ())
            .ok_or_else(|| "SMC write denied (requires root privileges)".to_string())
    }
}

impl Drop for SmcConnection {
    fn drop(&mut self) {
        if self.conn != 0 {
            unsafe { IOServiceClose(self.conn) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_smc_temperature_keys() {
        if let Some(smc) = SmcConnection::open() {
            let keys = smc.list_keys();
            assert!(!keys.is_empty());
        }
    }
}
