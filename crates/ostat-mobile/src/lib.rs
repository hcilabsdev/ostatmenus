//! Pure-Rust C ABI (iOS, iPadOS, visionOS) and Android JNI bridge for OStatMenus.

use std::ffi::{c_char, CStr, CString};
use std::path::PathBuf;
use std::ptr;
use std::sync::{Mutex, OnceLock};

use ostat_core::TelemetryCollector;
#[cfg(not(target_os = "android"))]
use ostat_history::{HistoryRange, HistoryStore};

struct MobileEngine {
    collector: TelemetryCollector,
    #[cfg(not(target_os = "android"))]
    history_db: Option<HistoryStore>,
}

static ENGINE: OnceLock<Mutex<MobileEngine>> = OnceLock::new();

fn ensure_engine(db_path: Option<PathBuf>) -> &'static Mutex<MobileEngine> {
    ENGINE.get_or_init(|| {
        let mut collector = TelemetryCollector::new(120);
        let _ = collector.sample();
        #[cfg(not(target_os = "android"))]
        let history_db = db_path.and_then(|p| HistoryStore::open(&p).ok());
        #[cfg(target_os = "android")]
        let _ = db_path;
        Mutex::new(MobileEngine {
            collector,
            #[cfg(not(target_os = "android"))]
            history_db,
        })
    })
}

static NATIVE_BATTERY: Mutex<Option<(f64, bool, bool)>> = Mutex::new(None);

fn build_sample_json() -> String {
    let mtx = ensure_engine(None);
    let Ok(mut eng) = mtx.lock() else {
        return "{}".to_string();
    };
    let mut snap = eng.collector.sample();
    if let Ok(g) = NATIVE_BATTERY.lock() {
        if let Some((pct, charging, present)) = *g {
            snap.battery.present = present;
            snap.battery.percentage = pct.clamp(0.0, 100.0);
            snap.battery.is_charging = charging;
            snap.battery.external_connected = charging;
            snap.battery.is_charged = !charging && pct >= 99.0;
        }
    }
    if let Ok(g) = PEER_SERVER.lock() {
        if let Some(srv) = g.as_ref() {
            srv.update_telemetry(&snap, &eng.collector.history);
        }
    }
    #[cfg(not(target_os = "android"))]
    if let Some(db) = eng.history_db.as_mut() {
        let _ = db.record_snapshot(&snap, 2);
    }
    let h = &eng.collector.history;
    let payload = serde_json::json!({
        "snapshot": snap,
        "history": {
            "cpu": h.cpu.iter().copied().collect::<Vec<_>>(),
            "gpu": h.gpu.iter().copied().collect::<Vec<_>>(),
            "memory_pct": h.memory_pct.iter().copied().collect::<Vec<_>>(),
            "memory_pressure": h.memory_pressure.iter().copied().collect::<Vec<_>>(),
            "disk_io": h.disk_io.iter().copied().collect::<Vec<_>>(),
            "network": h.network.iter().copied().collect::<Vec<_>>(),
            "cpu_temp_c": h.cpu_temp_c.iter().copied().collect::<Vec<_>>(),
            "battery_pct": h.battery_pct.iter().copied().collect::<Vec<_>>(),
        }
    });
    serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string())
}

fn build_history_json(metric: &str, range: &str, buckets: i32) -> String {
    let mtx = ensure_engine(None);
    let Ok(eng) = mtx.lock() else {
        return "{}".to_string();
    };
    let b = buckets.clamp(16, 180) as i64;

    #[cfg(not(target_os = "android"))]
    if let Some(db) = eng.history_db.as_ref() {
        let hr = match range {
            "1h" => HistoryRange::OneHour,
            "24h" => HistoryRange::TwentyFourHours,
            "7d" => HistoryRange::SevenDays,
            "30d" => HistoryRange::ThirtyDays,
            _ => HistoryRange::Live,
        };
        if hr != HistoryRange::Live {
            let now_unix = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let val = match metric {
                "cpu" => serde_json::json!({
                    "metric": "cpu", "range": range,
                    "series": db.query_cpu_series(hr, now_unix, b)
                }),
                "memory" => serde_json::json!({
                    "metric": "memory", "range": range,
                    "series": db.query_memory_pressure_series(hr, now_unix, b)
                }),
                "network" => serde_json::json!({
                    "metric": "network", "range": range,
                    "series": db.query_network_series(hr, now_unix, b)
                }),
                "disks" => serde_json::json!({
                    "metric": "disks", "range": range,
                    "series": db.query_disk_series(hr, now_unix, b)
                }),
                _ => serde_json::json!({ "metric": metric, "range": range, "series": [] }),
            };
            return serde_json::to_string(&val).unwrap_or_else(|_| "{}".to_string());
        }
    }

    let _ = b;
    let h = &eng.collector.history;
    let val = match metric {
        "cpu" => serde_json::json!({
            "metric": "cpu", "range": range,
            "series": h.cpu.iter().copied().collect::<Vec<_>>()
        }),
        "memory" => serde_json::json!({
            "metric": "memory", "range": range,
            "series": h.memory_pressure.iter().copied().collect::<Vec<_>>()
        }),
        "network" => serde_json::json!({
            "metric": "network", "range": range,
            "series": h.network.iter().copied().collect::<Vec<_>>()
        }),
        "disks" => serde_json::json!({
            "metric": "disks", "range": range,
            "series": h.disk_io.iter().copied().collect::<Vec<_>>()
        }),
        _ => serde_json::json!({ "metric": metric, "range": range, "series": [] }),
    };
    serde_json::to_string(&val).unwrap_or_else(|_| "{}".to_string())
}

// ---------------------------------------------------------------------------
// C ABI Exports (iOS, iPadOS, visionOS)
// ---------------------------------------------------------------------------

#[no_mangle]
pub extern "C" fn ostat_mobile_init(db_path_utf8: *const c_char) -> bool {
    let path = if !db_path_utf8.is_null() {
        let s = unsafe { CStr::from_ptr(db_path_utf8) }.to_string_lossy();
        if s.is_empty() {
            None
        } else {
            Some(PathBuf::from(s.into_owned()))
        }
    } else {
        None
    };
    let _ = ensure_engine(path);
    true
}

#[no_mangle]
pub extern "C" fn ostat_mobile_sample_json() -> *mut c_char {
    let s = build_sample_json();
    CString::new(s).map(CString::into_raw).unwrap_or(ptr::null_mut())
}

/// On-demand open ports & locked/open files scan (0% background overhead).
#[no_mangle]
pub extern "C" fn ostat_mobile_inspect_json() -> *mut c_char {
    let snap = ostat_core::inspector::sample_ports_and_files();
    let s = serde_json::to_string(&snap).unwrap_or_else(|_| "{}".to_string());
    CString::new(s).map(CString::into_raw).unwrap_or(ptr::null_mut())
}

/// Strictly on-demand Netflix "First 5 Minutes" (60s) 10-step performance triage playbook.
#[no_mangle]
pub extern "C" fn ostat_mobile_triage_json() -> *mut c_char {
    let snap = {
        let mtx = ensure_engine(None);
        mtx.lock().ok().map(|mut eng| eng.collector.sample())
    };
    let s = if let Some(sp) = snap {
        let rep = ostat_core::triage::run_first_five_minutes(&sp);
        serde_json::to_string(&rep).unwrap_or_else(|_| "{}".to_string())
    } else {
        "{}".to_string()
    };
    CString::new(s).map(CString::into_raw).unwrap_or(ptr::null_mut())
}

/// Fast cached gross storage breakdown (System, Apps, Docs, Media, Caches, Free).
#[no_mangle]
pub extern "C" fn ostat_mobile_storage_breakdown_json() -> *mut c_char {
    let br = ostat_core::storage_map::sample_storage_breakdown();
    let s = serde_json::to_string(&br).unwrap_or_else(|_| "{}".to_string());
    CString::new(s).map(CString::into_raw).unwrap_or(ptr::null_mut())
}

/// Strictly on-demand squarified treemap space scan (0% background overhead).
#[no_mangle]
pub extern "C" fn ostat_mobile_space_map_json(root_path: *const c_char) -> *mut c_char {
    let root = if !root_path.is_null() {
        let s = unsafe { CStr::from_ptr(root_path) }.to_string_lossy().into_owned();
        if s.is_empty() { None } else { Some(s) }
    } else {
        None
    };
    let snap = ostat_core::storage_map::scan_space_map(root.as_deref());
    let s = serde_json::to_string(&snap).unwrap_or_else(|_| "{}".to_string());
    CString::new(s).map(CString::into_raw).unwrap_or(ptr::null_mut())
}

#[no_mangle]
pub extern "C" fn ostat_mobile_history_json(
    metric: *const c_char,
    range: *const c_char,
    buckets: i32,
) -> *mut c_char {
    let m = if !metric.is_null() {
        unsafe { CStr::from_ptr(metric) }.to_string_lossy().into_owned()
    } else {
        "cpu".to_string()
    };
    let r = if !range.is_null() {
        unsafe { CStr::from_ptr(range) }.to_string_lossy().into_owned()
    } else {
        "Live".to_string()
    };
    let s = build_history_json(&m, &r, buckets);
    CString::new(s).map(CString::into_raw).unwrap_or(ptr::null_mut())
}

/// Strictly on-demand Network Analyzer dispatcher (info, external_ip, mac, ipcalc, lan, bonjour, upnp, ping, dns, ports, whois, route, speed).
#[no_mangle]
pub extern "C" fn ostat_mobile_net_analyzer_json(
    action: *const c_char,
    arg1: *const c_char,
    arg2: *const c_char,
    arg3: *const c_char,
) -> *mut c_char {
    let read_c = |p: *const c_char| -> String {
        if p.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
        }
    };
    let s = ostat_core::net_analyzer::dispatch_net_analyzer_json(
        &read_c(action),
        &read_c(arg1),
        &read_c(arg2),
        &read_c(arg3),
    );
    CString::new(s).map(CString::into_raw).unwrap_or(ptr::null_mut())
}

/// On-demand Disk Speed Test (sequential / random / mixed).
#[no_mangle]
pub extern "C" fn ostat_mobile_disk_bench_json(
    target_path: *const c_char,
    mode: *const c_char,
    size_mb: i32,
    block_kb: i32,
    direct_io: bool,
) -> *mut c_char {
    let read_c = |p: *const c_char| -> String {
        if p.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
        }
    };
    let cfg = ostat_core::disk_bench::DiskBenchConfig {
        target_path: read_c(target_path),
        mode: read_c(mode),
        size_mb: size_mb.max(16) as u32,
        block_kb: block_kb.max(4) as u32,
        direct_io,
    };
    let res = ostat_core::disk_bench::run_disk_bench(cfg);
    let s = serde_json::to_string(&res).unwrap_or_else(|_| "{}".to_string());
    CString::new(s).map(CString::into_raw).unwrap_or(ptr::null_mut())
}

/// Live progress snapshot of an in-flight Disk Speed Test.
#[no_mangle]
pub extern "C" fn ostat_mobile_disk_bench_progress_json() -> *mut c_char {
    let p = ostat_core::disk_bench::disk_bench_progress();
    let s = serde_json::to_string(&p).unwrap_or_else(|_| "{}".to_string());
    CString::new(s).map(CString::into_raw).unwrap_or(ptr::null_mut())
}

/// Cooperatively cancels an in-flight Disk Speed Test and triggers temp file cleanup.
#[no_mangle]
pub extern "C" fn ostat_mobile_disk_bench_cancel() {
    ostat_core::disk_bench::cancel_disk_bench();
}

/// On-demand System Performance Benchmark (CPU Single/Multi, Memory Bandwidth/Latency, FP32 Compute).
#[no_mangle]
pub extern "C" fn ostat_mobile_sys_bench_json() -> *mut c_char {
    let res = ostat_core::sys_bench::run_sys_benchmark();
    let s = serde_json::to_string(&res).unwrap_or_else(|_| "{}".to_string());
    CString::new(s).map(CString::into_raw).unwrap_or(ptr::null_mut())
}

/// Live progress snapshot of an in-flight System Performance Benchmark.
#[no_mangle]
pub extern "C" fn ostat_mobile_sys_bench_progress_json() -> *mut c_char {
    let p = ostat_core::sys_bench::get_sys_bench_progress();
    let s = serde_json::to_string(&p).unwrap_or_else(|_| "{}".to_string());
    CString::new(s).map(CString::into_raw).unwrap_or(ptr::null_mut())
}

/// Cooperatively cancels an in-flight System Performance Benchmark.
#[no_mangle]
pub extern "C" fn ostat_mobile_sys_bench_cancel() {
    ostat_core::sys_bench::cancel_sys_benchmark();
}

/// Returns JSON `{"edition":"Power"|"Store","is_power":true|false}`.
#[no_mangle]
pub extern "C" fn ostat_mobile_edition_json() -> *mut c_char {
    let s = format!(
        r#"{{"edition":"{}","is_power":{}}}"#,
        ostat_core::EDITION_NAME,
        ostat_core::IS_POWER_EDITION
    );
    CString::new(s).map(CString::into_raw).unwrap_or(ptr::null_mut())
}

/// Returns localized UI string catalog & supported language list JSON.
#[no_mangle]
pub extern "C" fn ostat_mobile_i18n_json(lang_code_utf8: *const c_char) -> *mut c_char {
    let code = if lang_code_utf8.is_null() {
        "auto".to_string()
    } else {
        unsafe { CStr::from_ptr(lang_code_utf8) }
            .to_string_lossy()
            .into_owned()
    };
    let s = ostat_core::i18n::catalog_json(&code);
    CString::new(s).map(CString::into_raw).unwrap_or(ptr::null_mut())
}

// ---------------------------------------------------------------------------
// Peer Discovery & Encrypted Read-Only Telemetry Mesh FFI
// ---------------------------------------------------------------------------

static PEER_STORAGE_DIR: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);
static PEER_SESSION: Mutex<Option<ostat_core::peer_mesh::RemotePeerSession>> = Mutex::new(None);
static PEER_SERVER: Mutex<Option<ostat_core::peer_mesh::PeerServer>> = Mutex::new(None);

fn peer_dir() -> std::path::PathBuf {
    PEER_STORAGE_DIR
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .unwrap_or_else(ostat_core::peer_mesh::default_storage_dir)
}

fn cstr_opt(p: *const c_char) -> String {
    if p.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
    }
}

#[no_mangle]
pub extern "C" fn ostat_mobile_peer_init(storage_dir_utf8: *const c_char) -> bool {
    let raw = cstr_opt(storage_dir_utf8);
    let dir = if raw.trim().is_empty() {
        ostat_core::peer_mesh::default_storage_dir()
    } else {
        std::path::PathBuf::from(raw.trim())
    };
    if let Ok(mut g) = PEER_STORAGE_DIR.lock() {
        *g = Some(dir.clone());
    }
    ostat_core::peer_mesh::PeerIdentity::load_or_create(&dir, None).is_ok()
}

#[no_mangle]
pub extern "C" fn ostat_mobile_peer_pair_json(
    host_utf8: *const c_char,
    port: u16,
    pin_utf8: *const c_char,
) -> *mut c_char {
    let host = cstr_opt(host_utf8);
    let pin = cstr_opt(pin_utf8);
    let port = if port == 0 {
        ostat_core::peer_mesh::DEFAULT_PEER_PORT
    } else {
        port
    };
    let s = match ostat_core::peer_mesh::pair_with_host(&peer_dir(), host.trim(), port, pin.trim())
    {
        Ok(peer) => serde_json::json!({ "ok": true, "peer": peer }).to_string(),
        Err(err) => serde_json::json!({ "ok": false, "error": err }).to_string(),
    };
    CString::new(s).map(CString::into_raw).unwrap_or(ptr::null_mut())
}

#[no_mangle]
pub extern "C" fn ostat_mobile_peer_list_json() -> *mut c_char {
    let ts = ostat_core::peer_mesh::PeerTrustStore::load(&peer_dir());
    let s = serde_json::to_string(&ts.peers).unwrap_or_else(|_| "[]".to_string());
    CString::new(s).map(CString::into_raw).unwrap_or(ptr::null_mut())
}

#[no_mangle]
pub extern "C" fn ostat_mobile_peer_revoke(peer_id_utf8: *const c_char) -> bool {
    let id = cstr_opt(peer_id_utf8);
    let dir = peer_dir();
    let mut ts = ostat_core::peer_mesh::PeerTrustStore::load(&dir);
    let removed = ts.revoke(id.trim());
    if removed {
        let _ = ts.save(&dir);
    }
    removed
}

#[no_mangle]
pub extern "C" fn ostat_mobile_peer_connect(
    peer_id_utf8: *const c_char,
    host_utf8: *const c_char,
    port: u16,
) -> bool {
    let peer_id = cstr_opt(peer_id_utf8);
    if peer_id.trim().is_empty() {
        return false;
    }
    let host_raw = cstr_opt(host_utf8);
    let host_ov = if host_raw.trim().is_empty() {
        None
    } else {
        Some(host_raw.trim().to_string())
    };
    let port_ov = if port == 0 { None } else { Some(port) };
    let session = ostat_core::peer_mesh::RemotePeerSession::connect(
        peer_dir(),
        peer_id.trim().to_string(),
        host_ov,
        port_ov,
        1000,
    );
    if let Ok(mut g) = PEER_SESSION.lock() {
        *g = Some(session);
        true
    } else {
        false
    }
}

#[no_mangle]
pub extern "C" fn ostat_mobile_peer_disconnect() {
    if let Ok(mut g) = PEER_SESSION.lock() {
        *g = None;
    }
}

#[no_mangle]
pub extern "C" fn ostat_mobile_peer_latest_json() -> *mut c_char {
    let state = PEER_SESSION
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|s| s.latest_state()))
        .unwrap_or_default();
    let s = serde_json::to_string(&state).unwrap_or_else(|_| "{}".to_string());
    CString::new(s).map(CString::into_raw).unwrap_or(ptr::null_mut())
}

#[no_mangle]
pub extern "C" fn ostat_mobile_peer_server_start_json(
    device_name_utf8: *const c_char,
    port: u16,
) -> *mut c_char {
    let name_raw = cstr_opt(device_name_utf8);
    let name_opt = if name_raw.trim().is_empty() {
        None
    } else {
        Some(name_raw.trim())
    };
    let preferred_port = if port == 0 {
        ostat_core::peer_mesh::DEFAULT_PEER_PORT
    } else {
        port
    };
    // On iOS/Apple Mobile, native Swift NetService handles Bonjour advertising cleanly.
    let s = match ostat_core::peer_mesh::PeerServer::start(
        peer_dir(),
        name_opt,
        preferred_port,
        false,
    ) {
        Ok(srv) => {
            let ident = srv.identity().clone();
            let bound = srv.bound_port();
            let host_hint = ostat_core::peer_mesh::local_lan_ipv4_hint();
            if let Ok(mut g) = PEER_SERVER.lock() {
                *g = Some(srv);
            }
            serde_json::json!({
                "ok": true,
                "port": bound,
                "device_id": ident.id,
                "fingerprint": ident.fingerprint,
                "host_hint": host_hint,
                "name": ident.name,
                "os": ident.os,
                "arch": ident.arch
            })
            .to_string()
        }
        Err(err) => serde_json::json!({ "ok": false, "error": err }).to_string(),
    };
    CString::new(s).map(CString::into_raw).unwrap_or(ptr::null_mut())
}

#[no_mangle]
pub extern "C" fn ostat_mobile_peer_server_stop() {
    if let Ok(mut g) = PEER_SERVER.lock() {
        *g = None;
    }
}

#[no_mangle]
pub extern "C" fn ostat_mobile_peer_server_start_pairing_json() -> *mut c_char {
    let s = if let Ok(g) = PEER_SERVER.lock() {
        if let Some(srv) = g.as_ref() {
            match srv.start_pairing() {
                Ok(ticket) => serde_json::json!({ "ok": true, "ticket": ticket }).to_string(),
                Err(err) => serde_json::json!({ "ok": false, "error": err }).to_string(),
            }
        } else {
            serde_json::json!({ "ok": false, "error": "Peer sharing is not enabled" }).to_string()
        }
    } else {
        serde_json::json!({ "ok": false, "error": "Lock error" }).to_string()
    };
    CString::new(s).map(CString::into_raw).unwrap_or(ptr::null_mut())
}

#[no_mangle]
pub extern "C" fn ostat_mobile_peer_server_status_json() -> *mut c_char {
    let s = if let Ok(g) = PEER_SERVER.lock() {
        if let Some(srv) = g.as_ref() {
            let active = srv.active_pairing();
            serde_json::json!({
                "running": true,
                "port": srv.bound_port(),
                "host_hint": ostat_core::peer_mesh::local_lan_ipv4_hint(),
                "active_pin": active.as_ref().map(|t| t.pin.clone()),
                "pin_ttl_secs": active.as_ref().map(|t| t.expires_in_secs).unwrap_or(0),
                "paired_count": srv.paired_peers().len(),
                "connected_count": srv.connected_clients()
            })
            .to_string()
        } else {
            serde_json::json!({
                "running": false,
                "port": ostat_core::peer_mesh::DEFAULT_PEER_PORT,
                "host_hint": "",
                "active_pin": null,
                "pin_ttl_secs": 0,
                "paired_count": ostat_core::peer_mesh::PeerTrustStore::load(&peer_dir()).peers.len(),
                "connected_count": 0
            })
            .to_string()
        }
    } else {
        "{}".to_string()
    };
    CString::new(s).map(CString::into_raw).unwrap_or(ptr::null_mut())
}

#[no_mangle]
pub extern "C" fn ostat_mobile_set_native_battery(pct: f64, charging: bool, present: bool) {
    if let Ok(mut g) = NATIVE_BATTERY.lock() {
        *g = Some((pct, charging, present));
    }
}

#[no_mangle]
pub extern "C" fn ostat_mobile_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe {
            let _ = CString::from_raw(ptr);
        }
    }
}

// ---------------------------------------------------------------------------
// Zero-Crate Raw Android JNI Exports (`org.ostatmenus.OStatBridge`)
// ---------------------------------------------------------------------------

#[cfg(target_os = "android")]
#[allow(non_snake_case, non_camel_case_types)]
mod android_jni {
    use super::*;
    use std::ffi::c_void;

    type jclass = *mut c_void;
    type jstring = *mut c_void;
    type jint = i32;
    type jboolean = u8;

    #[repr(C)]
    pub struct JNINativeInterface {
        _reserved: [*const c_void; 4],
        _fn_table_head: [*const c_void; 163],
        NewStringUTF: unsafe extern "C" fn(*mut *const JNINativeInterface, *const c_char) -> jstring,
        _mid: [*const c_void; 1],
        GetStringUTFChars: unsafe extern "C" fn(
            *mut *const JNINativeInterface,
            jstring,
            *mut jboolean,
        ) -> *const c_char,
        ReleaseStringUTFChars: unsafe extern "C" fn(
            *mut *const JNINativeInterface,
            jstring,
            *const c_char,
        ),
    }

    type JNIEnv = *mut *const JNINativeInterface;

    unsafe fn jstr_to_string(env: JNIEnv, s: jstring) -> String {
        if env.is_null() || s.is_null() {
            return String::new();
        }
        let vtbl = &**env;
        let ptr = (vtbl.GetStringUTFChars)(env, s, ptr::null_mut());
        if ptr.is_null() {
            return String::new();
        }
        let out = CStr::from_ptr(ptr).to_string_lossy().into_owned();
        (vtbl.ReleaseStringUTFChars)(env, s, ptr);
        out
    }

    unsafe fn string_to_jstr(env: JNIEnv, s: &str) -> jstring {
        if env.is_null() {
            return ptr::null_mut();
        }
        let vtbl = &**env;
        let cs = CString::new(s).unwrap_or_else(|_| CString::new("{}").unwrap());
        (vtbl.NewStringUTF)(env, cs.as_ptr())
    }

    #[no_mangle]
    pub unsafe extern "C" fn Java_org_ostatmenus_OStatBridge_nativeInit(
        env: JNIEnv,
        _cls: jclass,
        db_path: jstring,
    ) -> jboolean {
        let p = jstr_to_string(env, db_path);
        let opt = if p.is_empty() { None } else { Some(PathBuf::from(p)) };
        let _ = ensure_engine(opt);
        1
    }

    #[no_mangle]
    pub unsafe extern "C" fn Java_org_ostatmenus_OStatBridge_nativeSampleJson(
        env: JNIEnv,
        _cls: jclass,
    ) -> jstring {
        let json = build_sample_json();
        string_to_jstr(env, &json)
    }

    #[no_mangle]
    pub unsafe extern "C" fn Java_org_ostatmenus_OStatBridge_nativeHistoryJson(
        env: JNIEnv,
        _cls: jclass,
        metric: jstring,
        range: jstring,
        buckets: jint,
    ) -> jstring {
        let m = jstr_to_string(env, metric);
        let r = jstr_to_string(env, range);
        let json = build_history_json(&m, &r, buckets);
        string_to_jstr(env, &json)
    }

    #[no_mangle]
    pub unsafe extern "C" fn Java_org_ostatmenus_OStatBridge_nativeInspectJson(
        env: JNIEnv,
        _cls: jclass,
    ) -> jstring {
        let snap = ostat_core::inspector::sample_ports_and_files();
        let json = serde_json::to_string(&snap).unwrap_or_else(|_| "{}".to_string());
        string_to_jstr(env, &json)
    }

    #[no_mangle]
    pub unsafe extern "C" fn Java_org_ostatmenus_OStatBridge_nativeStorageBreakdownJson(
        env: JNIEnv,
        _cls: jclass,
    ) -> jstring {
        let br = ostat_core::storage_map::sample_storage_breakdown();
        let json = serde_json::to_string(&br).unwrap_or_else(|_| "{}".to_string());
        string_to_jstr(env, &json)
    }

    #[no_mangle]
    pub unsafe extern "C" fn Java_org_ostatmenus_OStatBridge_nativeSpaceMapJson(
        env: JNIEnv,
        _cls: jclass,
        root_path: jstring,
    ) -> jstring {
        let rp = jstr_to_string(env, root_path);
        let opt = if rp.is_empty() { None } else { Some(rp) };
        let snap = ostat_core::storage_map::scan_space_map(opt.as_deref());
        let json = serde_json::to_string(&snap).unwrap_or_else(|_| "{}".to_string());
        string_to_jstr(env, &json)
    }

    #[no_mangle]
    pub unsafe extern "C" fn Java_org_ostatmenus_OStatBridge_nativeNetAnalyzerJson(
        env: JNIEnv,
        _cls: jclass,
        action: jstring,
        arg1: jstring,
        arg2: jstring,
        arg3: jstring,
    ) -> jstring {
        let a = jstr_to_string(env, action);
        let p1 = jstr_to_string(env, arg1);
        let p2 = jstr_to_string(env, arg2);
        let p3 = jstr_to_string(env, arg3);
        let json = ostat_core::net_analyzer::dispatch_net_analyzer_json(&a, &p1, &p2, &p3);
        string_to_jstr(env, &json)
    }

    #[no_mangle]
    pub unsafe extern "C" fn Java_org_ostatmenus_OStatBridge_nativeTriageJson(
        env: JNIEnv,
        _cls: jclass,
    ) -> jstring {
        let snap = {
            let mtx = ensure_engine(None);
            mtx.lock().ok().map(|mut eng| eng.collector.sample())
        };
        let json = if let Some(sp) = snap {
            let rep = ostat_core::triage::run_first_five_minutes(&sp);
            serde_json::to_string(&rep).unwrap_or_else(|_| "{}".to_string())
        } else {
            "{}".to_string()
        };
        string_to_jstr(env, &json)
    }

    #[no_mangle]
    pub unsafe extern "C" fn Java_org_ostatmenus_OStatBridge_nativeDiskBenchJson(
        env: JNIEnv,
        _cls: jclass,
        target_path: jstring,
        mode: jstring,
        size_mb: jint,
        block_kb: jint,
        direct_io: jboolean,
    ) -> jstring {
        let cfg = ostat_core::disk_bench::DiskBenchConfig {
            target_path: jstr_to_string(env, target_path),
            mode: jstr_to_string(env, mode),
            size_mb: size_mb.max(16) as u32,
            block_kb: block_kb.max(4) as u32,
            direct_io: direct_io != 0,
        };
        let res = ostat_core::disk_bench::run_disk_bench(cfg);
        let json = serde_json::to_string(&res).unwrap_or_else(|_| "{}".to_string());
        string_to_jstr(env, &json)
    }

    #[no_mangle]
    pub unsafe extern "C" fn Java_org_ostatmenus_OStatBridge_nativeDiskBenchProgressJson(
        env: JNIEnv,
        _cls: jclass,
    ) -> jstring {
        let p = ostat_core::disk_bench::disk_bench_progress();
        let json = serde_json::to_string(&p).unwrap_or_else(|_| "{}".to_string());
        string_to_jstr(env, &json)
    }

    #[no_mangle]
    pub unsafe extern "C" fn Java_org_ostatmenus_OStatBridge_nativeDiskBenchCancel(
        _env: JNIEnv,
        _cls: jclass,
    ) {
        ostat_core::disk_bench::cancel_disk_bench();
    }

    #[no_mangle]
    pub unsafe extern "C" fn Java_org_ostatmenus_OStatBridge_nativeSysBenchJson(
        env: JNIEnv,
        _cls: jclass,
    ) -> jstring {
        let res = ostat_core::sys_bench::run_sys_benchmark();
        let json = serde_json::to_string(&res).unwrap_or_else(|_| "{}".to_string());
        string_to_jstr(env, &json)
    }

    #[no_mangle]
    pub unsafe extern "C" fn Java_org_ostatmenus_OStatBridge_nativeSysBenchProgressJson(
        env: JNIEnv,
        _cls: jclass,
    ) -> jstring {
        let p = ostat_core::sys_bench::get_sys_bench_progress();
        let json = serde_json::to_string(&p).unwrap_or_else(|_| "{}".to_string());
        string_to_jstr(env, &json)
    }

    #[no_mangle]
    pub unsafe extern "C" fn Java_org_ostatmenus_OStatBridge_nativeSysBenchCancel(
        _env: JNIEnv,
        _cls: jclass,
    ) {
        ostat_core::sys_bench::cancel_sys_benchmark();
    }

    #[no_mangle]
    pub unsafe extern "C" fn Java_org_ostatmenus_OStatBridge_nativeEditionJson(
        env: JNIEnv,
        _cls: jclass,
    ) -> jstring {
        let json = format!(
            r#"{{"edition":"{}","is_power":{}}}"#,
            ostat_core::EDITION_NAME,
            ostat_core::IS_POWER_EDITION
        );
        string_to_jstr(env, &json)
    }

    #[no_mangle]
    pub unsafe extern "C" fn Java_org_ostatmenus_OStatBridge_nativeI18nJson(
        env: JNIEnv,
        _cls: jclass,
        lang_code: jstring,
    ) -> jstring {
        let code = jstr_to_string(env, lang_code);
        let json = ostat_core::i18n::catalog_json(&code);
        string_to_jstr(env, &json)
    }
}
