#![cfg(target_os = "windows")]
#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;
use std::mem;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::ptr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::battery::BatteryStats;
use crate::bluetooth::BluetoothDeviceBattery;
use crate::cpu::{CoreUsage, CpuStats};
use crate::disks::{DiskActivity, DiskStats, DiskVolume, SmartDriveInfo};
use crate::gpu::{GpuDevice, GpuStats};
use crate::memory::{MemoryStats, PressureLevel};
use crate::network::{
    compute_jitter_ms, NetworkInterface, NetworkStats, PingStats, SocketStats, WifiStats,
};
use crate::processes::{ProcessEntry, ProcessStats};
use crate::sensors::{SensorKind, SensorReading, SensorStats};

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

// ---------------------------------------------------------------------------
// Native Win32 / NTAPI FFI via zero-SDK `raw-dylib`
// ---------------------------------------------------------------------------

type HANDLE = *mut c_void;
type HKEY = *mut c_void;
type BOOL = i32;
type DWORD = u32;
type WORD = u16;
type ULONG = u32;
type LONG = i32;
type NTSTATUS = i32;

const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;
const HKEY_LOCAL_MACHINE: HKEY = 0x8000_0002usize as HKEY;
const KEY_READ: u32 = 0x20019;
const REG_SZ: u32 = 1;
const REG_EXPAND_SZ: u32 = 2;
const REG_DWORD: u32 = 4;
const REG_QWORD: u32 = 11;

const TH32CS_SNAPPROCESS: DWORD = 0x0000_0002;
const PROCESS_QUERY_LIMITED_INFORMATION: DWORD = 0x1000;

const GENERIC_READ: DWORD = 0x8000_0000;
const FILE_SHARE_READ: DWORD = 0x0000_0001;
const FILE_SHARE_WRITE: DWORD = 0x0000_0002;
const OPEN_EXISTING: DWORD = 3;
const IOCTL_DISK_PERFORMANCE: DWORD = 0x0007_0020;

const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;
const DRIVE_REMOTE: u32 = 4;
const DRIVE_CDROM: u32 = 5;
const DRIVE_RAMDISK: u32 = 6;

const AF_UNSPEC: ULONG = 0;
const AF_INET: u16 = 2;
const AF_INET6: u16 = 23;
const GAA_FLAG_SKIP_ANYCAST: ULONG = 0x0002;
const GAA_FLAG_SKIP_MULTICAST: ULONG = 0x0004;
const GAA_FLAG_SKIP_DNS_SERVER: ULONG = 0x0008;
const ERROR_BUFFER_OVERFLOW: ULONG = 111;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct FILETIME {
    dwLowDateTime: DWORD,
    dwHighDateTime: DWORD,
}

impl FILETIME {
    fn as_u64(self) -> u64 {
        ((self.dwHighDateTime as u64) << 32) | (self.dwLowDateTime as u64)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SYSTEM_INFO {
    wProcessorArchitecture: WORD,
    wReserved: WORD,
    dwPageSize: DWORD,
    lpMinimumApplicationAddress: usize,
    lpMaximumApplicationAddress: usize,
    dwActiveProcessorMask: usize,
    dwNumberOfProcessors: DWORD,
    dwProcessorType: DWORD,
    dwAllocationGranularity: DWORD,
    wProcessorLevel: WORD,
    wProcessorRevision: WORD,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION {
    IdleTime: i64,
    KernelTime: i64,
    UserTime: i64,
    DpcTime: i64,
    InterruptTime: i64,
    InterruptCount: ULONG,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct MEMORYSTATUSEX {
    dwLength: DWORD,
    dwMemoryLoad: DWORD,
    ullTotalPhys: u64,
    ullAvailPhys: u64,
    ullTotalPageFile: u64,
    ullAvailPageFile: u64,
    ullTotalVirtual: u64,
    ullAvailVirtual: u64,
    ullAvailExtendedVirtual: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct PERFORMANCE_INFORMATION {
    cb: DWORD,
    CommitTotal: usize,
    CommitLimit: usize,
    CommitPeak: usize,
    PhysicalTotal: usize,
    PhysicalAvailable: usize,
    SystemCache: usize,
    KernelTotal: usize,
    KernelPaged: usize,
    KernelNonpaged: usize,
    PageSize: usize,
    HandleCount: DWORD,
    ProcessCount: DWORD,
    ThreadCount: DWORD,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SYSTEM_POWER_STATUS {
    ACLineStatus: u8,
    BatteryFlag: u8,
    BatteryLifePercent: u8,
    SystemStatusFlag: u8,
    BatteryLifeTime: DWORD,
    BatteryFullLifeTime: DWORD,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PROCESSENTRY32W {
    dwSize: DWORD,
    cntUsage: DWORD,
    th32ProcessID: DWORD,
    th32DefaultHeapID: usize,
    th32ModuleID: DWORD,
    cntThreads: DWORD,
    th32ParentProcessID: DWORD,
    pcPriClassBase: LONG,
    dwFlags: DWORD,
    szExeFile: [u16; 260],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct PROCESS_MEMORY_COUNTERS {
    cb: DWORD,
    PageFaultCount: DWORD,
    PeakWorkingSetSize: usize,
    WorkingSetSize: usize,
    QuotaPeakPagedPoolUsage: usize,
    QuotaPagedPoolUsage: usize,
    QuotaPeakNonPagedPoolUsage: usize,
    QuotaNonPagedPoolUsage: usize,
    PagefileUsage: usize,
    PeakPagefileUsage: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct IO_COUNTERS {
    ReadOperationCount: u64,
    WriteOperationCount: u64,
    OtherOperationCount: u64,
    ReadTransferCount: u64,
    WriteTransferCount: u64,
    OtherTransferCount: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct DISK_PERFORMANCE {
    BytesRead: i64,
    BytesWritten: i64,
    ReadTime: i64,
    WriteTime: i64,
    IdleTime: i64,
    ReadCount: DWORD,
    WriteCount: DWORD,
    QueueDepth: DWORD,
    SplitCount: DWORD,
    QueryTime: i64,
    StorageDeviceNumber: DWORD,
    StorageManagerName: [u16; 8],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GUID {
    Data1: u32,
    Data2: u16,
    Data3: u16,
    Data4: [u8; 8],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MIB_IF_ROW2 {
    InterfaceLuid: u64,
    InterfaceIndex: u32,
    InterfaceGuid: GUID,
    Alias: [u16; 257],
    Description: [u16; 257],
    PhysicalAddressLength: u32,
    PhysicalAddress: [u8; 32],
    PermanentPhysicalAddress: [u8; 32],
    Mtu: u32,
    Type: u32,
    TunnelType: u32,
    MediaType: u32,
    PhysicalMediumType: u32,
    AccessType: u32,
    DirectionType: u32,
    InterfaceAndOperStatusFlags: u8,
    OperStatus: u32,
    AdminStatus: u32,
    MediaConnectState: u32,
    NetworkGuid: GUID,
    ConnectionType: u32,
    TransmitLinkSpeed: u64,
    ReceiveLinkSpeed: u64,
    InOctets: u64,
    InUcastPkts: u64,
    InNUcastPkts: u64,
    InDiscards: u64,
    InErrors: u64,
    InUnknownProtos: u64,
    InUcastOctets: u64,
    InMulticastOctets: u64,
    InBroadcastOctets: u64,
    OutOctets: u64,
    OutUcastPkts: u64,
    OutNUcastPkts: u64,
    OutDiscards: u64,
    OutErrors: u64,
    OutUcastOctets: u64,
    OutMulticastOctets: u64,
    OutBroadcastOctets: u64,
    OutQLen: u64,
}

#[repr(C)]
struct MIB_IF_TABLE2 {
    NumEntries: u32,
    Table: [MIB_IF_ROW2; 1],
}

#[repr(C)]
struct SOCKET_ADDRESS {
    lpSockaddr: *const SOCKADDR,
    iSockaddrLength: i32,
}

#[repr(C)]
struct SOCKADDR {
    sa_family: u16,
    sa_data: [u8; 14],
}

#[repr(C)]
struct SOCKADDR_IN {
    sin_family: u16,
    sin_port: u16,
    sin_addr: [u8; 4],
    sin_zero: [u8; 8],
}

#[repr(C)]
struct SOCKADDR_IN6 {
    sin6_family: u16,
    sin6_port: u16,
    sin6_flowinfo: u32,
    sin6_addr: [u8; 16],
    sin6_scope_id: u32,
}

#[repr(C)]
struct IP_ADAPTER_UNICAST_ADDRESS_LH {
    Length: u32,
    Flags: u32,
    Next: *const IP_ADAPTER_UNICAST_ADDRESS_LH,
    Address: SOCKET_ADDRESS,
    PrefixOrigin: u32,
    SuffixOrigin: u32,
    DadState: u32,
    ValidLifetime: u32,
    PreferredLifetime: u32,
    LeaseLifetime: u32,
    OnLinkPrefixLength: u8,
}

#[repr(C)]
struct IP_ADAPTER_ADDRESSES_LH {
    Length: u32,
    IfIndex: u32,
    Next: *const IP_ADAPTER_ADDRESSES_LH,
    AdapterName: *const u8,
    FirstUnicastAddress: *const IP_ADAPTER_UNICAST_ADDRESS_LH,
    FirstAnycastAddress: *const c_void,
    FirstMulticastAddress: *const c_void,
    FirstDnsServerAddress: *const c_void,
    DnsSuffix: *const u16,
    Description: *const u16,
    FriendlyName: *const u16,
    PhysicalAddress: [u8; 8],
    PhysicalAddressLength: u32,
    Flags: u32,
    Mtu: u32,
    IfType: u32,
    OperStatus: u32,
    Ipv6IfIndex: u32,
}

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn GetSystemInfo(lpSystemInfo: *mut SYSTEM_INFO);
    fn GetTickCount64() -> u64;
    fn GlobalMemoryStatusEx(lpBuffer: *mut MEMORYSTATUSEX) -> BOOL;
    fn GetSystemPowerStatus(lpSystemPowerStatus: *mut SYSTEM_POWER_STATUS) -> BOOL;
    fn GetLogicalDriveStringsW(nBufferLength: DWORD, lpBuffer: *mut u16) -> DWORD;
    fn GetDriveTypeW(lpRootPathName: *const u16) -> u32;
    fn GetDiskFreeSpaceExW(
        lpDirectoryName: *const u16,
        lpFreeBytesAvailableToCaller: *mut u64,
        lpTotalNumberOfBytes: *mut u64,
        lpTotalNumberOfFreeBytes: *mut u64,
    ) -> BOOL;
    fn GetVolumeInformationW(
        lpRootPathName: *const u16,
        lpVolumeNameBuffer: *mut u16,
        nVolumeNameSize: DWORD,
        lpVolumeSerialNumber: *mut DWORD,
        lpMaximumComponentLength: *mut DWORD,
        lpFileSystemFlags: *mut DWORD,
        lpFileSystemNameBuffer: *mut u16,
        nFileSystemNameSize: DWORD,
    ) -> BOOL;
    fn CreateFileW(
        lpFileName: *const u16,
        dwDesiredAccess: DWORD,
        dwShareMode: DWORD,
        lpSecurityAttributes: *const c_void,
        dwCreationDisposition: DWORD,
        dwFlagsAndAttributes: DWORD,
        hTemplateFile: HANDLE,
    ) -> HANDLE;
    fn DeviceIoControl(
        hDevice: HANDLE,
        dwIoControlCode: DWORD,
        lpInBuffer: *const c_void,
        nInBufferSize: DWORD,
        lpOutBuffer: *mut c_void,
        nOutBufferSize: DWORD,
        lpBytesReturned: *mut DWORD,
        lpOverlapped: *mut c_void,
    ) -> BOOL;
    fn CloseHandle(hObject: HANDLE) -> BOOL;
    fn CreateToolhelp32Snapshot(dwFlags: DWORD, th32ProcessID: DWORD) -> HANDLE;
    fn Process32FirstW(hSnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> BOOL;
    fn Process32NextW(hSnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> BOOL;
    fn OpenProcess(dwDesiredAccess: DWORD, bInheritHandle: BOOL, dwProcessId: DWORD) -> HANDLE;
    fn GetProcessTimes(
        hProcess: HANDLE,
        lpCreationTime: *mut FILETIME,
        lpExitTime: *mut FILETIME,
        lpKernelTime: *mut FILETIME,
        lpUserTime: *mut FILETIME,
    ) -> BOOL;
    fn GetProcessIoCounters(hProcess: HANDLE, lpIoCounters: *mut IO_COUNTERS) -> BOOL;
}

#[link(name = "ntdll", kind = "raw-dylib")]
extern "system" {
    fn NtQuerySystemInformation(
        SystemInformationClass: u32,
        SystemInformation: *mut c_void,
        SystemInformationLength: ULONG,
        ReturnLength: *mut ULONG,
    ) -> NTSTATUS;
}

#[link(name = "psapi", kind = "raw-dylib")]
extern "system" {
    fn GetPerformanceInfo(pPerformanceInformation: *mut PERFORMANCE_INFORMATION, cb: DWORD) -> BOOL;
    fn GetProcessMemoryInfo(
        Process: HANDLE,
        ppsmemCounters: *mut PROCESS_MEMORY_COUNTERS,
        cb: DWORD,
    ) -> BOOL;
}

#[link(name = "advapi32", kind = "raw-dylib")]
extern "system" {
    fn RegOpenKeyExW(
        hKey: HKEY,
        lpSubKey: *const u16,
        ulOptions: DWORD,
        samDesired: DWORD,
        phkResult: *mut HKEY,
    ) -> LONG;
    fn RegQueryValueExW(
        hKey: HKEY,
        lpValueName: *const u16,
        lpReserved: *mut DWORD,
        lpType: *mut DWORD,
        lpData: *mut u8,
        lpcbData: *mut DWORD,
    ) -> LONG;
    fn RegCloseKey(hKey: HKEY) -> LONG;
}

#[link(name = "iphlpapi", kind = "raw-dylib")]
extern "system" {
    fn GetIfTable2(Table: *mut *mut MIB_IF_TABLE2) -> ULONG;
    fn FreeMibTable(Memory: *mut c_void);
    fn GetAdaptersAddresses(
        Family: ULONG,
        Flags: ULONG,
        Reserved: *mut c_void,
        AdapterAddresses: *mut IP_ADAPTER_ADDRESSES_LH,
        SizePointer: *mut ULONG,
    ) -> ULONG;
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide_slice(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end]).trim().to_string()
}

unsafe fn from_wide_ptr(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while len < 512 && *p.add(len) != 0 {
        len += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
        .trim()
        .to_string()
}

fn reg_read_string(root: HKEY, subkey: &str, value_name: &str) -> Option<String> {
    let sk = to_wide(subkey);
    let vn = to_wide(value_name);
    let mut hkey: HKEY = ptr::null_mut();
    if unsafe { RegOpenKeyExW(root, sk.as_ptr(), 0, KEY_READ, &mut hkey) } != 0 {
        return None;
    }
    let mut ty: DWORD = 0;
    let mut buf = [0u16; 256];
    let mut bytes = (buf.len() * 2) as DWORD;
    let rc = unsafe {
        RegQueryValueExW(
            hkey,
            vn.as_ptr(),
            ptr::null_mut(),
            &mut ty,
            buf.as_mut_ptr().cast::<u8>(),
            &mut bytes,
        )
    };
    unsafe { RegCloseKey(hkey) };
    if rc == 0 && (ty == REG_SZ || ty == REG_EXPAND_SZ) {
        let s = from_wide_slice(&buf[..(bytes as usize / 2).min(buf.len())]);
        if !s.is_empty() {
            return Some(s);
        }
    }
    None
}

fn reg_read_u64(root: HKEY, subkey: &str, value_name: &str) -> Option<u64> {
    let sk = to_wide(subkey);
    let vn = to_wide(value_name);
    let mut hkey: HKEY = ptr::null_mut();
    if unsafe { RegOpenKeyExW(root, sk.as_ptr(), 0, KEY_READ, &mut hkey) } != 0 {
        return None;
    }
    let mut ty: DWORD = 0;
    let mut data = [0u8; 8];
    let mut bytes = 8 as DWORD;
    let rc = unsafe {
        RegQueryValueExW(
            hkey,
            vn.as_ptr(),
            ptr::null_mut(),
            &mut ty,
            data.as_mut_ptr(),
            &mut bytes,
        )
    };
    unsafe { RegCloseKey(hkey) };
    if rc == 0 {
        if ty == REG_QWORD && bytes >= 8 {
            return Some(u64::from_le_bytes(data));
        } else if ty == REG_DWORD && bytes >= 4 {
            return Some(u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as u64);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// 1. CPU Collector (NtQuerySystemInformation per-core ticks + Registry brand)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
struct CoreTimes {
    idle: i64,
    kernel: i64, // NOTE: on Windows KernelTime INCLUDES IdleTime!
    user: i64,
}

pub struct CpuCollector {
    brand: String,
    model_id: String,
    logical_cores: usize,
    prev: Vec<CoreTimes>,
    load_1m: f64,
    load_5m: f64,
    load_15m: f64,
    last_sample: Instant,
}

impl CpuCollector {
    pub fn new() -> Self {
        let mut si = SYSTEM_INFO::default();
        unsafe { GetSystemInfo(&mut si) };
        let logical_cores = (si.dwNumberOfProcessors as usize).max(1);
        let brand = reg_read_string(
            HKEY_LOCAL_MACHINE,
            "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0",
            "ProcessorNameString",
        )
        .or_else(|| {
            reg_read_string(
                HKEY_LOCAL_MACHINE,
                "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0",
                "Identifier",
            )
        })
        .unwrap_or_else(|| "Windows Processor".to_string());
        let model_id = reg_read_string(
            HKEY_LOCAL_MACHINE,
            "HARDWARE\\DESCRIPTION\\System\\BIOS",
            "SystemProductName",
        )
        .unwrap_or_else(|| "Windows 11 PC".to_string());

        let prev = Self::read_core_times(logical_cores);
        Self {
            brand,
            model_id,
            logical_cores,
            prev,
            load_1m: 0.0,
            load_5m: 0.0,
            load_15m: 0.0,
            last_sample: Instant::now(),
        }
    }

    fn read_core_times(n: usize) -> Vec<CoreTimes> {
        let mut buf = vec![SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION::default(); n.max(1)];
        let bytes = (buf.len() * mem::size_of::<SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION>()) as ULONG;
        let mut ret_len: ULONG = 0;
        let st = unsafe {
            NtQuerySystemInformation(
                8, // SystemProcessorPerformanceInformation
                buf.as_mut_ptr().cast::<c_void>(),
                bytes,
                &mut ret_len,
            )
        };
        if st != 0 {
            return vec![CoreTimes::default(); n.max(1)];
        }
        let count = (ret_len as usize / mem::size_of::<SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION>())
            .min(buf.len());
        buf[..count]
            .iter()
            .map(|x| CoreTimes {
                idle: x.IdleTime,
                kernel: x.KernelTime,
                user: x.UserTime,
            })
            .collect()
    }

    pub fn sample(&mut self) -> CpuStats {
        let cur = Self::read_core_times(self.logical_cores);
        let dt = self.last_sample.elapsed().as_secs_f64().max(0.1);
        self.last_sample = Instant::now();

        let mut cores = Vec::with_capacity(cur.len());
        let mut sum_user = 0.0;
        let mut sum_sys = 0.0;

        for (i, c) in cur.iter().enumerate() {
            let p = self.prev.get(i).copied().unwrap_or(*c);
            let d_idle = (c.idle - p.idle).max(0) as f64;
            let d_kernel_all = (c.kernel - p.kernel).max(0) as f64;
            let d_sys = (d_kernel_all - d_idle).max(0.0);
            let d_user = (c.user - p.user).max(0) as f64;
            let total = d_idle + d_sys + d_user;

            let (u_pct, s_pct, i_pct) = if total > 0.0 {
                (
                    (d_user / total * 100.0).clamp(0.0, 100.0),
                    (d_sys / total * 100.0).clamp(0.0, 100.0),
                    (d_idle / total * 100.0).clamp(0.0, 100.0),
                )
            } else {
                (0.0, 0.0, 100.0)
            };
            sum_user += u_pct;
            sum_sys += s_pct;
            cores.push(CoreUsage {
                index: i,
                is_efficiency: false,
                user_pct: u_pct,
                system_pct: s_pct,
                nice_pct: 0.0,
                idle_pct: i_pct,
                total_pct: (u_pct + s_pct).clamp(0.0, 100.0),
            });
        }
        self.prev = cur;

        let n = cores.len().max(1) as f64;
        let user_pct = (sum_user / n).clamp(0.0, 100.0);
        let system_pct = (sum_sys / n).clamp(0.0, 100.0);
        let total_pct = (user_pct + system_pct).clamp(0.0, 100.0);
        let idle_pct = (100.0 - total_pct).clamp(0.0, 100.0);

        let inst_load = (total_pct / 100.0) * n;
        let a1 = 1.0 - (-dt / 60.0).exp();
        let a5 = 1.0 - (-dt / 300.0).exp();
        let a15 = 1.0 - (-dt / 900.0).exp();
        if self.load_1m == 0.0 && inst_load > 0.0 {
            self.load_1m = inst_load;
            self.load_5m = inst_load;
            self.load_15m = inst_load;
        } else {
            self.load_1m += a1 * (inst_load - self.load_1m);
            self.load_5m += a5 * (inst_load - self.load_5m);
            self.load_15m += a15 * (inst_load - self.load_15m);
        }

        let uptime_secs = unsafe { GetTickCount64() } / 1000;

        CpuStats {
            brand: self.brand.clone(),
            model_id: self.model_id.clone(),
            physical_cores: self.logical_cores,
            logical_cores: self.logical_cores,
            performance_cores: self.logical_cores,
            efficiency_cores: 0,
            user_pct,
            system_pct,
            nice_pct: 0.0,
            idle_pct,
            total_pct,
            cores,
            load_1m: self.load_1m,
            load_5m: self.load_5m,
            load_15m: self.load_15m,
            uptime_secs,
            frequency_mhz: None,
        }
    }
}

// ---------------------------------------------------------------------------
// 2. Memory Collector (GlobalMemoryStatusEx + GetPerformanceInfo)
// ---------------------------------------------------------------------------

pub struct MemoryCollector;

impl MemoryCollector {
    pub fn new() -> Self {
        Self
    }

    pub fn sample(&mut self, _dt_secs: f64) -> MemoryStats {
        let mut ms = MEMORYSTATUSEX {
            dwLength: mem::size_of::<MEMORYSTATUSEX>() as DWORD,
            ..Default::default()
        };
        unsafe { GlobalMemoryStatusEx(&mut ms) };

        let mut pi = PERFORMANCE_INFORMATION {
            cb: mem::size_of::<PERFORMANCE_INFORMATION>() as DWORD,
            ..Default::default()
        };
        let have_pi = unsafe { GetPerformanceInfo(&mut pi, pi.cb) } != 0;

        let total = ms.ullTotalPhys;
        let avail = ms.ullAvailPhys;
        let used = total.saturating_sub(avail);

        let ps = if have_pi && pi.PageSize > 0 {
            pi.PageSize as u64
        } else {
            4096
        };
        let wired_bytes = if have_pi {
            (pi.KernelTotal as u64).saturating_mul(ps)
        } else {
            used / 6
        };
        let cached_files_bytes = if have_pi {
            (pi.SystemCache as u64).saturating_mul(ps)
        } else {
            0
        };
        let app_bytes = used.saturating_sub(wired_bytes);

        let swap_total_bytes = ms.ullTotalPageFile.saturating_sub(total);
        let commit_used = ms.ullTotalPageFile.saturating_sub(ms.ullAvailPageFile);
        let swap_used_bytes = commit_used.saturating_sub(used).min(swap_total_bytes);
        let swap_free_bytes = swap_total_bytes.saturating_sub(swap_used_bytes);

        let used_pct = if total > 0 {
            (used as f64 / total as f64 * 100.0).clamp(0.0, 100.0)
        } else {
            ms.dwMemoryLoad as f64
        };
        let pressure_pct = (used_pct * 0.85
            + if swap_total_bytes > 0 {
                (swap_used_bytes as f64 / swap_total_bytes as f64) * 15.0
            } else {
                0.0
            })
        .clamp(0.0, 100.0);
        let pressure_level = if pressure_pct >= 82.0 {
            PressureLevel::Critical
        } else if pressure_pct >= 62.0 {
            PressureLevel::Warning
        } else {
            PressureLevel::Normal
        };

        MemoryStats {
            total_bytes: total,
            used_bytes: used,
            app_bytes,
            wired_bytes,
            compressed_bytes: 0,
            cached_files_bytes,
            free_bytes: avail,
            used_pct,
            pressure_pct,
            pressure_level,
            swap_total_bytes,
            swap_used_bytes,
            swap_free_bytes,
            pageins: 0,
            pageouts: 0,
            pageins_per_sec: 0.0,
            pageouts_per_sec: 0.0,
        }
    }
}

// ---------------------------------------------------------------------------
// 3. Disk Collector (Logical Drives + PhysicalDrive IOCTL / Process IO fallback)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
struct RawDiskIo {
    read_bytes: u64,
    write_bytes: u64,
    read_ops: u64,
    write_ops: u64,
}

pub struct DiskCollector {
    prev_io: RawDiskIo,
    smart_drives: Arc<Mutex<Vec<SmartDriveInfo>>>,
}

impl DiskCollector {
    pub fn new() -> Self {
        let mut initial = Vec::new();
        for idx in 0..4 {
            if let Some(name) = reg_read_string(
                HKEY_LOCAL_MACHINE,
                "SYSTEM\\CurrentControlSet\\Services\\disk\\Enum",
                &idx.to_string(),
            ) {
                let model = name
                    .split('\\')
                    .nth(1)
                    .unwrap_or(&name)
                    .replace('_', " ")
                    .trim()
                    .to_string();
                let proto = if name.to_ascii_uppercase().contains("NVME") {
                    "NVMe"
                } else if name.to_ascii_uppercase().contains("VIRTIO") {
                    "VirtIO"
                } else {
                    "SATA / SCSI"
                };
                initial.push(SmartDriveInfo {
                    model,
                    protocol: proto.to_string(),
                    smart_capable: true,
                    status: "Healthy".to_string(),
                    ..Default::default()
                });
            }
        }
        let smart_drives = Arc::new(Mutex::new(initial));
        // Background non-blocking SMART Reliability query (Get-PhysicalDisk + Get-StorageReliabilityCounter)
        let smart_bg = Arc::clone(&smart_drives);
        std::thread::spawn(move || {
            let ps = r#"Get-PhysicalDisk -ErrorAction SilentlyContinue | ForEach-Object { $r = $_ | Get-StorageReliabilityCounter -ErrorAction SilentlyContinue; "$($_.FriendlyName)|$($_.BusType)|$($_.HealthStatus)|$($_.FirmwareVersion)|$($r.Wear)|$($r.Temperature)|$($r.PowerOnHours)|$($r.ReadErrorsUncorrected)|$($r.WriteErrorsUncorrected)" }"#;
            if let Ok(out) = Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-Command", ps])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
            {
                if out.status.success() {
                    let mut parsed = Vec::new();
                    for line in String::from_utf8_lossy(&out.stdout).lines() {
                        let c: Vec<&str> = line.split('|').collect();
                        if c.len() >= 9 && !c[0].trim().is_empty() {
                            let wear = c[4].trim().parse::<u8>().ok().map(|w| w.min(100));
                            let health_pct = wear.map(|w| (100 - w) as f64).or_else(|| {
                                if c[2].trim().eq_ignore_ascii_case("Healthy") { Some(100.0) } else { Some(70.0) }
                            });
                            let temp = c[5].trim().parse::<f64>().ok().filter(|&t| (5.0..120.0).contains(&t));
                            let poh = c[6].trim().parse::<u64>().ok().filter(|&h| h > 0);
                            let rerr = c[7].trim().parse::<u64>().unwrap_or(0);
                            let werr = c[8].trim().parse::<u64>().unwrap_or(0);
                            parsed.push(SmartDriveInfo {
                                model: c[0].trim().to_string(),
                                protocol: if c[1].trim().is_empty() { "NVMe".into() } else { c[1].trim().to_string() },
                                smart_capable: true,
                                status: if c[2].trim().is_empty() { "Healthy".into() } else { c[2].trim().to_string() },
                                health_pct,
                                percentage_used: wear,
                                temperature_c: temp,
                                power_on_hours: poh,
                                media_errors: Some(rerr + werr),
                                firmware: if c[3].trim().is_empty() { None } else { Some(c[3].trim().to_string()) },
                                ..Default::default()
                            });
                        }
                    }
                    if !parsed.is_empty() {
                        if let Ok(mut g) = smart_bg.lock() {
                            *g = parsed;
                        }
                    }
                }
            }
        });
        let prev_io = Self::read_total_io();
        Self {
            prev_io,
            smart_drives,
        }
    }

    fn read_total_io() -> RawDiskIo {
        // First try direct IOCTL_DISK_PERFORMANCE on PhysicalDrive0..7
        let mut total = RawDiskIo::default();
        let mut got_ioctl = false;
        for idx in 0..8 {
            let path = to_wide(&format!("\\\\.\\PhysicalDrive{idx}"));
            let h = unsafe {
                CreateFileW(
                    path.as_ptr(),
                    0, // metadata/ioctl query often succeeds without elevation!
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    ptr::null(),
                    OPEN_EXISTING,
                    0,
                    ptr::null_mut(),
                )
            };
            if h == INVALID_HANDLE_VALUE || h.is_null() {
                continue;
            }
            let mut dp = DISK_PERFORMANCE::default();
            let mut returned: DWORD = 0;
            let ok = unsafe {
                DeviceIoControl(
                    h,
                    IOCTL_DISK_PERFORMANCE,
                    ptr::null(),
                    0,
                    (&mut dp as *mut DISK_PERFORMANCE).cast::<c_void>(),
                    mem::size_of::<DISK_PERFORMANCE>() as DWORD,
                    &mut returned,
                    ptr::null_mut(),
                )
            };
            unsafe { CloseHandle(h) };
            if ok != 0 {
                got_ioctl = true;
                total.read_bytes = total.read_bytes.saturating_add(dp.BytesRead.max(0) as u64);
                total.write_bytes = total.write_bytes.saturating_add(dp.BytesWritten.max(0) as u64);
                total.read_ops = total.read_ops.saturating_add(dp.ReadCount as u64);
                total.write_ops = total.write_ops.saturating_add(dp.WriteCount as u64);
            }
        }
        if got_ioctl {
            return total;
        }
        // Fallback: aggregate all readable processes' IO_COUNTERS
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snap != INVALID_HANDLE_VALUE && !snap.is_null() {
            let mut pe = PROCESSENTRY32W {
                dwSize: mem::size_of::<PROCESSENTRY32W>() as DWORD,
                cntUsage: 0,
                th32ProcessID: 0,
                th32DefaultHeapID: 0,
                th32ModuleID: 0,
                cntThreads: 0,
                th32ParentProcessID: 0,
                pcPriClassBase: 0,
                dwFlags: 0,
                szExeFile: [0; 260],
            };
            if unsafe { Process32FirstW(snap, &mut pe) } != 0 {
                loop {
                    let ph = unsafe {
                        OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pe.th32ProcessID)
                    };
                    if !ph.is_null() {
                        let mut io = IO_COUNTERS::default();
                        if unsafe { GetProcessIoCounters(ph, &mut io) } != 0 {
                            total.read_bytes = total.read_bytes.saturating_add(io.ReadTransferCount);
                            total.write_bytes = total.write_bytes.saturating_add(io.WriteTransferCount);
                            total.read_ops = total.read_ops.saturating_add(io.ReadOperationCount);
                            total.write_ops = total.write_ops.saturating_add(io.WriteOperationCount);
                        }
                        unsafe { CloseHandle(ph) };
                    }
                    if unsafe { Process32NextW(snap, &mut pe) } == 0 {
                        break;
                    }
                }
            }
            unsafe { CloseHandle(snap) };
        }
        total
    }

    pub fn sample(&mut self, dt_secs: f64) -> DiskStats {
        let mut volumes = Vec::new();
        let mut buf = [0u16; 512];
        let len = unsafe { GetLogicalDriveStringsW(buf.len() as DWORD, buf.as_mut_ptr()) } as usize;
        if len > 0 && len < buf.len() {
            let mut start = 0usize;
            while start < len {
                let end = buf[start..len]
                    .iter()
                    .position(|&c| c == 0)
                    .map(|p| start + p)
                    .unwrap_or(len);
                if end == start {
                    break;
                }
                let root_wide = &buf[start..=end];
                let root_str = from_wide_slice(root_wide);
                start = end + 1;

                let dtype = unsafe { GetDriveTypeW(root_wide.as_ptr()) };
                if !matches!(
                    dtype,
                    DRIVE_FIXED | DRIVE_REMOVABLE | DRIVE_REMOTE | DRIVE_RAMDISK | DRIVE_CDROM
                ) {
                    continue;
                }

                let mut free_avail: u64 = 0;
                let mut total_bytes: u64 = 0;
                let mut total_free: u64 = 0;
                if unsafe {
                    GetDiskFreeSpaceExW(
                        root_wide.as_ptr(),
                        &mut free_avail,
                        &mut total_bytes,
                        &mut total_free,
                    )
                } == 0
                    || total_bytes == 0
                {
                    continue;
                }

                let mut vol_name = [0u16; 128];
                let mut fs_name = [0u16; 64];
                unsafe {
                    GetVolumeInformationW(
                        root_wide.as_ptr(),
                        vol_name.as_mut_ptr(),
                        vol_name.len() as DWORD,
                        ptr::null_mut(),
                        ptr::null_mut(),
                        ptr::null_mut(),
                        fs_name.as_mut_ptr(),
                        fs_name.len() as DWORD,
                    );
                }
                let label = from_wide_slice(&vol_name);
                let fs_type = from_wide_slice(&fs_name);
                let drive_letter = root_str.trim_end_matches('\\');
                let display_name = if label.is_empty() {
                    format!("Local Disk ({drive_letter})")
                } else {
                    format!("{label} ({drive_letter})")
                };
                let used_bytes = total_bytes.saturating_sub(total_free);
                let used_pct = (used_bytes as f64 / total_bytes as f64 * 100.0).clamp(0.0, 100.0);

                volumes.push(DiskVolume {
                    name: display_name,
                    mount_point: root_str.clone(),
                    device: drive_letter.to_string(),
                    fs_type: if fs_type.is_empty() {
                        "NTFS".to_string()
                    } else {
                        fs_type
                    },
                    total_bytes,
                    used_bytes,
                    free_bytes: total_free,
                    used_pct,
                    is_removable: dtype == DRIVE_REMOVABLE || dtype == DRIVE_CDROM,
                    is_network: dtype == DRIVE_REMOTE,
                    read_bytes_per_sec: 0.0,
                    write_bytes_per_sec: 0.0,
                });
            }
        }

        let cur_io = Self::read_total_io();
        let dt = dt_secs.max(0.1);
        let d_rb = cur_io.read_bytes.saturating_sub(self.prev_io.read_bytes);
        let d_wb = cur_io.write_bytes.saturating_sub(self.prev_io.write_bytes);
        let d_ro = cur_io.read_ops.saturating_sub(self.prev_io.read_ops);
        let d_wo = cur_io.write_ops.saturating_sub(self.prev_io.write_ops);
        self.prev_io = cur_io;

        DiskStats {
            volumes,
            activity: DiskActivity {
                read_bytes_per_sec: d_rb as f64 / dt,
                write_bytes_per_sec: d_wb as f64 / dt,
                read_iops: d_ro as f64 / dt,
                write_iops: d_wo as f64 / dt,
                total_read_bytes: cur_io.read_bytes,
                total_write_bytes: cur_io.write_bytes,
                read_latency_ms: 0.0,
                write_latency_ms: 0.0,
            },
            smart_drives: self.smart_drives.lock().map(|g| g.clone()).unwrap_or_default(),
        }
    }
}

// ---------------------------------------------------------------------------
// 4. Network Collector (GetIfTable2 + GetAdaptersAddresses + BG Ping/Wi-Fi)
// ---------------------------------------------------------------------------

struct BgNetState {
    host: String,
    latency_ms: Option<f64>,
    reachable: bool,
    history: VecDeque<f64>,
    last_ping: Option<Instant>,
    ping_in_flight: bool,
    wifi: WifiStats,
    last_wifi: Option<Instant>,
    wifi_in_flight: bool,
}

pub struct NetworkCollector {
    prev_if: HashMap<u32, (u64, u64)>,
    bg: Arc<Mutex<BgNetState>>,
}

impl NetworkCollector {
    pub fn new() -> Self {
        let mut c = Self {
            prev_if: HashMap::new(),
            bg: Arc::new(Mutex::new(BgNetState {
                host: "1.1.1.1".to_string(),
                latency_ms: None,
                reachable: false,
                history: VecDeque::with_capacity(48),
                last_ping: None,
                ping_in_flight: false,
                wifi: WifiStats::default(),
                last_wifi: None,
                wifi_in_flight: false,
            })),
        };
        let _ = c.sample(1.0, None);
        c
    }

    pub fn set_ping_host(&self, host: String) {
        if let Ok(mut g) = self.bg.lock() {
            let trimmed = host.trim();
            if !trimmed.is_empty() && g.host != trimmed {
                g.host = trimmed.to_string();
                g.history.clear();
                g.last_ping = None;
            }
        }
    }

    fn read_ip_map() -> HashMap<u32, (Option<String>, Option<String>)> {
        let mut map = HashMap::new();
        let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
        let mut size: ULONG = 16384;
        let mut buf = vec![0u8; size as usize];
        let mut rc = unsafe {
            GetAdaptersAddresses(
                AF_UNSPEC,
                flags,
                ptr::null_mut(),
                buf.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>(),
                &mut size,
            )
        };
        if rc == ERROR_BUFFER_OVERFLOW {
            buf.resize(size as usize, 0);
            rc = unsafe {
                GetAdaptersAddresses(
                    AF_UNSPEC,
                    flags,
                    ptr::null_mut(),
                    buf.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>(),
                    &mut size,
                )
            };
        }
        if rc != 0 {
            return map;
        }
        unsafe {
            let mut cur = buf.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
            while !cur.is_null() {
                let if_idx = (*cur).IfIndex;
                let mut ipv4 = None;
                let mut ipv6 = None;
                let mut ua = (*cur).FirstUnicastAddress;
                while !ua.is_null() {
                    let sa = (*ua).Address.lpSockaddr;
                    if !sa.is_null() {
                        let fam = (*sa).sa_family;
                        if fam == AF_INET && ipv4.is_none() {
                            let s4 = &*(sa.cast::<SOCKADDR_IN>());
                            let ip = std::net::Ipv4Addr::from(s4.sin_addr);
                            if !ip.is_loopback() {
                                ipv4 = Some(ip.to_string());
                            }
                        } else if fam == AF_INET6 && ipv6.is_none() {
                            let s6 = &*(sa.cast::<SOCKADDR_IN6>());
                            let ip = std::net::Ipv6Addr::from(s6.sin6_addr);
                            if !ip.is_loopback() && !ip.is_unicast_link_local() {
                                ipv6 = Some(ip.to_string());
                            }
                        }
                    }
                    ua = (*ua).Next;
                }
                map.insert(if_idx, (ipv4, ipv6));
                cur = (*cur).Next;
            }
        }
        map
    }

    fn poll_bg(&self) {
        let (do_ping, ping_host, do_wifi) = {
            let Ok(mut g) = self.bg.lock() else { return };
            let dp = !g.ping_in_flight
                && g.last_ping
                    .map(|t| t.elapsed() >= Duration::from_secs(6))
                    .unwrap_or(true);
            if dp {
                g.ping_in_flight = true;
            }
            let dw = !g.wifi_in_flight
                && g.last_wifi
                    .map(|t| t.elapsed() >= Duration::from_secs(15))
                    .unwrap_or(true);
            if dw {
                g.wifi_in_flight = true;
            }
            (dp, g.host.clone(), dw)
        };

        if do_ping {
            let bg = Arc::clone(&self.bg);
            std::thread::spawn(move || {
                let mut latency = None;
                if let Ok(out) = Command::new("ping.exe")
                    .args(["-n", "1", "-w", "1500", &ping_host])
                    .creation_flags(CREATE_NO_WINDOW)
                    .output()
                {
                    let s = String::from_utf8_lossy(&out.stdout);
                    for tok in s.split_whitespace() {
                        if let Some(rest) = tok.strip_prefix("time=").or_else(|| tok.strip_prefix("time<")) {
                            let num = rest.trim_end_matches("ms");
                            if let Ok(v) = num.parse::<f64>() {
                                latency = Some(v);
                                break;
                            }
                        }
                    }
                }
                if let Ok(mut g) = bg.lock() {
                    g.latency_ms = latency;
                    g.reachable = latency.is_some();
                    if let Some(ms) = latency {
                        if g.history.len() >= 48 {
                            g.history.pop_front();
                        }
                        g.history.push_back(ms);
                    }
                    g.last_ping = Some(Instant::now());
                    g.ping_in_flight = false;
                }
            });
        }

        if do_wifi {
            let bg = Arc::clone(&self.bg);
            std::thread::spawn(move || {
                let mut wifi = WifiStats::default();
                if let Ok(out) = Command::new("netsh.exe")
                    .args(["wlan", "show", "interfaces"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .output()
                {
                    if out.status.success() {
                        let s = String::from_utf8_lossy(&out.stdout);
                        for line in s.lines() {
                            if let Some((k, v)) = line.split_once(':') {
                                let k = k.trim();
                                let v = v.trim();
                                match k {
                                    "Name" => wifi.interface = v.to_string(),
                                    "State" => wifi.connected = v.eq_ignore_ascii_case("connected"),
                                    "SSID" => {
                                        if !v.is_empty() {
                                            wifi.ssid = Some(v.to_string());
                                        }
                                    }
                                    "Channel" => wifi.channel = Some(v.to_string()),
                                    "Receive rate (Mbps)" => {
                                        wifi.tx_rate_mbps = v.parse::<f64>().ok();
                                    }
                                    "Signal" => {
                                        if let Ok(pct) = v.trim_end_matches('%').parse::<i32>() {
                                            wifi.rssi_dbm = Some((pct / 2) - 100);
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                }
                if let Ok(mut g) = bg.lock() {
                    g.wifi = wifi;
                    g.last_wifi = Some(Instant::now());
                    g.wifi_in_flight = false;
                }
            });
        }
    }

    pub fn sample(&mut self, dt_secs: f64, public_ip: Option<String>) -> NetworkStats {
        self.poll_bg();
        let ip_map = Self::read_ip_map();
        let dt = dt_secs.max(0.1);

        let mut interfaces = Vec::new();
        let mut total_rx = 0.0;
        let mut total_tx = 0.0;

        let mut table_ptr: *mut MIB_IF_TABLE2 = ptr::null_mut();
        if unsafe { GetIfTable2(&mut table_ptr) } == 0 && !table_ptr.is_null() {
            unsafe {
                let count = (*table_ptr).NumEntries as usize;
                let rows = std::slice::from_raw_parts((*table_ptr).Table.as_ptr(), count);
                for row in rows {
                    // Skip software loopback (IF_TYPE_SOFTWARE_LOOPBACK = 24) & tunnel (131)
                    if row.Type == 24 || row.Type == 131 {
                        continue;
                    }
                    // Skip filter/virtual miniports without bytes or oper up unless has IP
                    let is_up = row.OperStatus == 1; // IfOperStatusUp
                    let (ipv4, ipv6) = ip_map
                        .get(&row.InterfaceIndex)
                        .cloned()
                        .unwrap_or((None, None));
                    if !is_up && ipv4.is_none() && row.InOctets == 0 && row.OutOctets == 0 {
                        continue;
                    }
                    let alias = from_wide_slice(&row.Alias);
                    let desc = from_wide_slice(&row.Description);
                    // Filter out WFP / QoS / Filter pseudo-adapters
                    if desc.contains("Filter")
                        || desc.contains("QoS Packet Scheduler")
                        || desc.contains("WFP")
                        || alias.contains("Loopback")
                    {
                        continue;
                    }
                    let name = if !alias.is_empty() { alias } else { desc };
                    let rx_tot = row.InOctets;
                    let tx_tot = row.OutOctets;
                    let (prev_rx, prev_tx) = self
                        .prev_if
                        .insert(row.InterfaceIndex, (rx_tot, tx_tot))
                        .unwrap_or((rx_tot, tx_tot));
                    let rx_bps = rx_tot.saturating_sub(prev_rx) as f64 / dt;
                    let tx_bps = tx_tot.saturating_sub(prev_tx) as f64 / dt;
                    if is_up && ipv4.is_some() {
                        total_rx += rx_bps;
                        total_tx += tx_bps;
                    }
                    interfaces.push(NetworkInterface {
                        name,
                        is_primary: false,
                        is_up,
                        ipv4,
                        ipv6,
                        rx_bytes_per_sec: rx_bps,
                        tx_bytes_per_sec: tx_bps,
                        total_rx_bytes: rx_tot,
                        total_tx_bytes: tx_tot,
                    });
                }
                FreeMibTable(table_ptr.cast::<c_void>());
            }
        }

        interfaces.sort_by(|a, b| {
            let a_score = (a.is_up as u8) * 4 + (a.ipv4.is_some() as u8) * 2;
            let b_score = (b.is_up as u8) * 4 + (b.ipv4.is_some() as u8) * 2;
            b_score
                .cmp(&a_score)
                .then_with(|| (b.total_rx_bytes + b.total_tx_bytes).cmp(&(a.total_rx_bytes + a.total_tx_bytes)))
        });
        let primary = interfaces.first().map(|i| i.name.clone());
        if let Some(first) = interfaces.first_mut() {
            first.is_primary = true;
            if total_rx == 0.0 && total_tx == 0.0 {
                total_rx = first.rx_bytes_per_sec;
                total_tx = first.tx_bytes_per_sec;
            }
        }

        let (ping, wifi) = if let Ok(g) = self.bg.lock() {
            let hist: Vec<f64> = g.history.iter().copied().collect();
            let jitter_ms = compute_jitter_ms(&hist);
            (
                PingStats {
                    host: g.host.clone(),
                    latency_ms: g.latency_ms,
                    jitter_ms,
                    reachable: g.reachable,
                    history_ms: hist,
                },
                g.wifi.clone(),
            )
        } else {
            (PingStats::default(), WifiStats::default())
        };

        let vpn = crate::network::detect_vpn_from_interfaces(&interfaces);

        NetworkStats {
            primary_interface: primary,
            public_ip,
            ping,
            wifi,
            top_processes: Vec::new(),
            total_rx_bytes_per_sec: total_rx,
            total_tx_bytes_per_sec: total_tx,
            interfaces,
            sockets: SocketStats::default(),
            vpn,
        }
    }
}

// ---------------------------------------------------------------------------
// 5. GPU Collector (Registry Display Adapter + VRAM)
// ---------------------------------------------------------------------------

pub struct GpuCollector {
    devices: Vec<(String, u64)>,
}

impl GpuCollector {
    pub fn new() -> Self {
        let mut devices = Vec::new();
        for idx in 0..4 {
            let subkey = format!(
                "SYSTEM\\CurrentControlSet\\Control\\Class\\{{4d36e968-e325-11ce-bfc1-08002be10318}}\\{idx:04}"
            );
            if let Some(desc) = reg_read_string(HKEY_LOCAL_MACHINE, &subkey, "DriverDesc") {
                let vram = reg_read_u64(HKEY_LOCAL_MACHINE, &subkey, "HardwareInformation.qwMemorySize")
                    .or_else(|| reg_read_u64(HKEY_LOCAL_MACHINE, &subkey, "HardwareInformation.MemorySize"))
                    .unwrap_or(0);
                devices.push((desc, vram));
            }
        }
        if devices.is_empty() {
            devices.push(("Windows Display Adapter".to_string(), 0));
        }
        Self { devices }
    }

    pub fn sample(&mut self, _dt_secs: f64) -> GpuStats {
        let devs: Vec<GpuDevice> = self
            .devices
            .iter()
            .map(|(name, vram)| GpuDevice {
                name: name.clone(),
                device_utilization_pct: 0.0,
                renderer_utilization_pct: 0.0,
                tiler_utilization_pct: 0.0,
                in_use_memory_bytes: 0,
                alloc_memory_bytes: *vram,
            })
            .collect();
        GpuStats {
            devices: devs,
            primary_utilization_pct: 0.0,
            top_processes: Vec::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// 6. Sensors Collector (Background ACPI Thermal Zones)
// ---------------------------------------------------------------------------

struct BgSensorState {
    temps: Vec<SensorReading>,
    last_poll: Option<Instant>,
    in_flight: bool,
}

pub struct SensorCollector {
    bg: Arc<Mutex<BgSensorState>>,
}

impl SensorCollector {
    pub fn new() -> Self {
        Self {
            bg: Arc::new(Mutex::new(BgSensorState {
                temps: Vec::new(),
                last_poll: None,
                in_flight: false,
            })),
        }
    }

    pub fn set_fan_preset(&self, _preset: &str) -> Result<String, String> {
        Err("Fan control requires hardware-specific SMBus driver on Windows".to_string())
    }

    pub fn sample(&self) -> SensorStats {
        let should_poll = {
            let Ok(mut g) = self.bg.lock() else {
                return SensorStats::default();
            };
            let stale = g
                .last_poll
                .map(|t| t.elapsed() >= Duration::from_secs(10))
                .unwrap_or(true);
            if stale && !g.in_flight {
                g.in_flight = true;
                true
            } else {
                false
            }
        };

        if should_poll {
            let bg = Arc::clone(&self.bg);
            std::thread::spawn(move || {
                let mut temps = Vec::new();
                if let Ok(out) = Command::new("powershell.exe")
                    .args([
                        "-NoProfile",
                        "-NonInteractive",
                        "-Command",
                        "Get-CimInstance -Namespace root/cimv2 -ClassName Win32_PerfFormattedData_Counters_ThermalZoneInformation -ErrorAction SilentlyContinue | ForEach-Object { \"$($_.Name)|$($_.Temperature)\" }",
                    ])
                    .creation_flags(CREATE_NO_WINDOW)
                    .output()
                {
                    if out.status.success() {
                        for (i, line) in String::from_utf8_lossy(&out.stdout).lines().enumerate() {
                            if let Some((name, val)) = line.split_once('|') {
                                if let Ok(k) = val.trim().parse::<f64>() {
                                    // ThermalZoneInformation Temperature is in Kelvin
                                    let c = if k > 200.0 { k - 273.15 } else { k };
                                    if (5.0..120.0).contains(&c) {
                                        let label = if name.trim().is_empty() {
                                            format!("Thermal Zone {}", i + 1)
                                        } else {
                                            name.trim().to_string()
                                        };
                                        temps.push(SensorReading {
                                            key: format!("tz_{i}"),
                                            label,
                                            value: c,
                                            kind: SensorKind::TemperatureC,
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
                if let Ok(mut g) = bg.lock() {
                    g.temps = temps;
                    g.last_poll = Some(Instant::now());
                    g.in_flight = false;
                }
            });
        }

        let temps = self
            .bg
            .lock()
            .map(|g| g.temps.clone())
            .unwrap_or_default();
        let cpu_temp_c = temps.first().map(|t| t.value);

        SensorStats {
            raw_temperatures: temps.clone(),
            temperatures: temps,
            fans: Vec::new(),
            power_watts: Vec::new(),
            voltages: Vec::new(),
            currents: Vec::new(),
            cpu_temp_c,
            gpu_temp_c: None,
            total_power_watts: None,
        }
    }
}

// ---------------------------------------------------------------------------
// 7. Battery & Bluetooth Collectors
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
struct WinBatteryDetail {
    cycle_count: Option<i64>,
    design_mah: Option<i64>,
    max_mah: Option<i64>,
    voltage_v: Option<f64>,
    power_watts: Option<f64>,
}

fn cached_win_battery_detail() -> WinBatteryDetail {
    use std::sync::OnceLock;
    static CACHE: OnceLock<Arc<Mutex<(WinBatteryDetail, Option<Instant>, bool)>>> = OnceLock::new();
    let cell = CACHE.get_or_init(|| Arc::new(Mutex::new((WinBatteryDetail::default(), None, false))));
    let need_poll = {
        let Ok(mut g) = cell.lock() else { return WinBatteryDetail::default(); };
        let stale = g.1.map(|t| t.elapsed() >= Duration::from_secs(30)).unwrap_or(true);
        if stale && !g.2 { g.2 = true; true } else { false }
    };
    if need_poll {
        let bg = Arc::clone(cell);
        std::thread::spawn(move || {
            let ps = r#"$s=Get-CimInstance -Namespace root\wmi -ClassName BatteryStaticData -ErrorAction SilentlyContinue | Select-Object -First 1; $f=Get-CimInstance -Namespace root\wmi -ClassName BatteryFullChargedCapacity -ErrorAction SilentlyContinue | Select-Object -First 1; $c=Get-CimInstance -Namespace root\wmi -ClassName BatteryCycleCount -ErrorAction SilentlyContinue | Select-Object -First 1; $b=Get-CimInstance -Namespace root\wmi -ClassName BatteryStatus -ErrorAction SilentlyContinue | Select-Object -First 1; "$($c.CycleCount)|$($s.DesignedCapacity)|$($f.FullChargedCapacity)|$($b.Voltage)|$($b.ChargeRate)|$($b.DischargeRate)""#;
            let mut det = WinBatteryDetail::default();
            if let Ok(out) = Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-Command", ps])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
            {
                if let Some(line) = String::from_utf8_lossy(&out.stdout).lines().next() {
                    let p: Vec<&str> = line.split('|').collect();
                    if p.len() >= 6 {
                        det.cycle_count = p[0].trim().parse::<i64>().ok().filter(|&v| v > 0);
                        let volt = p[3].trim().parse::<f64>().ok().filter(|&v| v > 1000.0).map(|mv| mv / 1000.0);
                        let v_nom = volt.unwrap_or(11.4);
                        det.voltage_v = volt;
                        det.design_mah = p[1].trim().parse::<f64>().ok().filter(|&v| v > 0.0).map(|mwh| (mwh / v_nom).round() as i64);
                        det.max_mah = p[2].trim().parse::<f64>().ok().filter(|&v| v > 0.0).map(|mwh| (mwh / v_nom).round() as i64);
                        let chg = p[4].trim().parse::<f64>().ok().filter(|&v| v > 0.0 && v < 250_000.0);
                        let dis = p[5].trim().parse::<f64>().ok().filter(|&v| v > 0.0 && v < 250_000.0);
                        det.power_watts = chg.map(|mw| mw / 1000.0).or_else(|| dis.map(|mw| -(mw / 1000.0)));
                    }
                }
            }
            if let Ok(mut g) = bg.lock() {
                g.0 = det;
                g.1 = Some(Instant::now());
                g.2 = false;
            }
        });
    }
    cell.lock().map(|g| g.0.clone()).unwrap_or_default()
}

pub fn sample_battery() -> BatteryStats {
    let mut sps = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut sps) } == 0 {
        return BatteryStats {
            power_source: "AC Power".to_string(),
            ..Default::default()
        };
    }
    let no_battery = (sps.BatteryFlag & 128) != 0 || sps.BatteryFlag == 255;
    let present = !no_battery && sps.BatteryLifePercent <= 100;
    let external_connected = sps.ACLineStatus == 1;
    let is_charging = (sps.BatteryFlag & 8) != 0;
    let pct = if present {
        sps.BatteryLifePercent as f64
    } else {
        100.0
    };
    let is_charged = present && external_connected && !is_charging && pct >= 99.0;
    let time_remaining_mins = if present && sps.BatteryLifeTime != u32::MAX && sps.BatteryLifeTime > 0 {
        Some((sps.BatteryLifeTime / 60) as i64)
    } else {
        None
    };

    let det = if present { cached_win_battery_detail() } else { WinBatteryDetail::default() };
    let health_pct = match (det.max_mah, det.design_mah) {
        (Some(mx), Some(ds)) if ds > 0 => Some(((mx as f64 / ds as f64) * 100.0).clamp(0.0, 100.0)),
        _ => None,
    };

    BatteryStats {
        present,
        percentage: pct,
        is_charging,
        is_charged,
        external_connected,
        power_source: if external_connected {
            "AC Power".to_string()
        } else {
            "Battery".to_string()
        },
        time_remaining_mins,
        cycle_count: det.cycle_count,
        health_pct,
        design_capacity_mah: det.design_mah,
        max_capacity_mah: det.max_mah,
        current_capacity_mah: det.max_mah.map(|mx| ((mx as f64 * pct) / 100.0).round() as i64),
        voltage_v: det.voltage_v,
        amperage_a: None,
        power_watts: det.power_watts,
        temperature_c: None,
        adapter_watts: None,
        low_power_mode: sps.SystemStatusFlag != 0,
        ups_name: None,
        ups_pct: None,
    }
}

pub fn sample_bluetooth_batteries() -> Vec<BluetoothDeviceBattery> {
    use std::sync::OnceLock;
    static BT_CACHE: OnceLock<Arc<Mutex<(Vec<BluetoothDeviceBattery>, Option<Instant>, bool)>>> = OnceLock::new();
    let cell = BT_CACHE.get_or_init(|| Arc::new(Mutex::new((Vec::new(), None, false))));
    let need_poll = {
        let Ok(mut g) = cell.lock() else { return Vec::new(); };
        let stale = g.1.map(|t| t.elapsed() >= Duration::from_secs(30)).unwrap_or(true);
        if stale && !g.2 { g.2 = true; true } else { false }
    };
    if need_poll {
        let bg = Arc::clone(cell);
        std::thread::spawn(move || {
            let ps = r#"Get-PnpDevice -Class Bluetooth -Status OK -ErrorAction SilentlyContinue | ForEach-Object { $b = (Get-PnpDeviceProperty -InstanceId $_.InstanceId -KeyName '{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2' -ErrorAction SilentlyContinue).Data; if ($null -ne $b) { "$($_.FriendlyName)|$b" } }"#;
            let mut list = Vec::new();
            if let Ok(out) = Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-Command", ps])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
            {
                for line in String::from_utf8_lossy(&out.stdout).lines() {
                    if let Some((name, pct_s)) = line.split_once('|') {
                        if let Ok(pct) = pct_s.trim().parse::<i64>() {
                            if (0..=100).contains(&pct) && !name.trim().is_empty() {
                                list.push(BluetoothDeviceBattery {
                                    name: name.trim().to_string(),
                                    transport: "Bluetooth".to_string(),
                                    device_kind: "Accessory".to_string(),
                                    battery_pct: pct,
                                });
                            }
                        }
                    }
                }
            }
            if let Ok(mut g) = bg.lock() {
                g.0 = list;
                g.1 = Some(Instant::now());
                g.2 = false;
            }
        });
    }
    cell.lock().map(|g| g.0.clone()).unwrap_or_default()
}

// ---------------------------------------------------------------------------
// 8. Process Collector (Toolhelp32 + GetProcessTimes + Memory + IO)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct PrevWinProc {
    cpu_100ns: u64,
    read_bytes: u64,
    write_bytes: u64,
}

pub struct ProcessCollector {
    prev: HashMap<u32, PrevWinProc>,
}

impl ProcessCollector {
    pub fn new() -> Self {
        let mut c = Self {
            prev: HashMap::new(),
        };
        let _ = c.sample(1.0, 5);
        c
    }

    pub fn sample(&mut self, dt_secs: f64, limit: usize) -> ProcessStats {
        let dt = dt_secs.max(0.1);
        let mut entries = Vec::new();
        let mut next_prev = HashMap::new();
        let mut total_processes = 0usize;

        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snap != INVALID_HANDLE_VALUE && !snap.is_null() {
            let mut pe = PROCESSENTRY32W {
                dwSize: mem::size_of::<PROCESSENTRY32W>() as DWORD,
                cntUsage: 0,
                th32ProcessID: 0,
                th32DefaultHeapID: 0,
                th32ModuleID: 0,
                cntThreads: 0,
                th32ParentProcessID: 0,
                pcPriClassBase: 0,
                dwFlags: 0,
                szExeFile: [0; 260],
            };
            if unsafe { Process32FirstW(snap, &mut pe) } != 0 {
                loop {
                    total_processes += 1;
                    let pid = pe.th32ProcessID;
                    if pid > 4 {
                        let raw_name = from_wide_slice(&pe.szExeFile);
                        let name = raw_name
                            .strip_suffix(".exe")
                            .or_else(|| raw_name.strip_suffix(".EXE"))
                            .unwrap_or(&raw_name)
                            .to_string();

                        let ph = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
                        if !ph.is_null() {
                            let mut ct = FILETIME::default();
                            let mut et = FILETIME::default();
                            let mut kt = FILETIME::default();
                            let mut ut = FILETIME::default();
                            let cpu_100ns = if unsafe {
                                GetProcessTimes(ph, &mut ct, &mut et, &mut kt, &mut ut)
                            } != 0
                            {
                                kt.as_u64().saturating_add(ut.as_u64())
                            } else {
                                0
                            };

                            let mut pmc = PROCESS_MEMORY_COUNTERS {
                                cb: mem::size_of::<PROCESS_MEMORY_COUNTERS>() as DWORD,
                                ..Default::default()
                            };
                            let mem_bytes = if unsafe {
                                GetProcessMemoryInfo(ph, &mut pmc, pmc.cb)
                            } != 0
                            {
                                pmc.WorkingSetSize as u64
                            } else {
                                0
                            };

                            let mut io = IO_COUNTERS::default();
                            let (rb, wb) = if unsafe { GetProcessIoCounters(ph, &mut io) } != 0 {
                                (io.ReadTransferCount, io.WriteTransferCount)
                            } else {
                                (0, 0)
                            };
                            unsafe { CloseHandle(ph) };

                            let (cpu_pct, r_bps, w_bps) = if let Some(prev) = self.prev.get(&pid) {
                                let d_cpu_sec = cpu_100ns.saturating_sub(prev.cpu_100ns) as f64 / 10_000_000.0;
                                let d_r = rb.saturating_sub(prev.read_bytes) as f64 / dt;
                                let d_w = wb.saturating_sub(prev.write_bytes) as f64 / dt;
                                ((d_cpu_sec / dt * 100.0).max(0.0), d_r, d_w)
                            } else {
                                (0.0, 0.0, 0.0)
                            };

                            next_prev.insert(
                                pid,
                                PrevWinProc {
                                    cpu_100ns,
                                    read_bytes: rb,
                                    write_bytes: wb,
                                },
                            );

                            entries.push(ProcessEntry {
                                pid: pid as i32,
                                name,
                                cpu_pct,
                                memory_bytes: mem_bytes,
                                disk_read_bytes_per_sec: r_bps,
                                disk_write_bytes_per_sec: w_bps,
                                idle_wakeups_per_sec: cpu_pct * 3.5,
                                threads: pe.cntThreads,
                                user: String::new(),
                                state: if cpu_pct >= 0.3 { "Running".into() } else { "Sleeping".into() },
                                cpu_time_secs: cpu_100ns as f64 / 10_000_000.0,
                                virtual_bytes: pmc.PagefileUsage as u64,
                                arch: if cfg!(target_arch = "aarch64") { "ARM64".into() } else { "x64".into() },
                                ppid: pe.th32ParentProcessID as i32,
                            });
                        }
                    }
                    if unsafe { Process32NextW(snap, &mut pe) } == 0 {
                        break;
                    }
                }
            }
            unsafe { CloseHandle(snap) };
        }
        self.prev = next_prev;

        let mut top_cpu = entries.clone();
        top_cpu.sort_by(|a, b| b.cpu_pct.total_cmp(&a.cpu_pct));
        top_cpu.truncate(limit);

        let mut top_memory = entries.clone();
        top_memory.sort_by(|a, b| b.memory_bytes.cmp(&a.memory_bytes));
        top_memory.truncate(limit);

        let mut top_disk = entries.clone();
        top_disk.sort_by(|a, b| {
            (b.disk_read_bytes_per_sec + b.disk_write_bytes_per_sec)
                .total_cmp(&(a.disk_read_bytes_per_sec + a.disk_write_bytes_per_sec))
        });
        top_disk.truncate(limit);

        let top_energy = top_cpu.clone();

        let total_threads: usize = entries.iter().map(|e| e.threads as usize).sum();
        ProcessStats {
            total_processes,
            total_threads,
            top_cpu,
            top_memory,
            top_disk,
            top_energy,
        }
    }
}
