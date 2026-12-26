//! Pure-Rust iPerf3-Compatible Client & Lightweight Peer Server with Real-Time Streaming Progress.
//!
//! Speaks the standard ESnet iPerf3 TCP control & data stream protocol (port 5201):
//! `COOKIE(37B) -> PARAM_EXCHANGE(9) -> CREATE_STREAMS(10) -> TEST_START(1)
//!  -> TEST_RUNNING(2) -> TEST_END(4) -> EXCHANGE_RESULTS(13) -> DISPLAY_RESULTS(14) -> IPERF_DONE(16)`.
//!
//! Features:
//! - Modes: `"both"` (Download -R then Upload, matching Internet Speed Test!), `"download"` (-R), `"upload"`
//! - Real-time 250ms streaming progress + live download/upload throughput sample arrays for animated charts
//! - TCP handshake RTT latency measurement (ms)
//! - Cooperative cancel (`cancel_iperf3()`)
//! - Built-in on-demand Peer Server (`start_iperf3_server(port)`) so two OpenStatMenus devices can test LAN speed directly.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

const TEST_START: u8 = 1;
const TEST_RUNNING: u8 = 2;
const TEST_END: u8 = 4;
const PARAM_EXCHANGE: u8 = 9;
const CREATE_STREAMS: u8 = 10;
const EXCHANGE_RESULTS: u8 = 13;
const DISPLAY_RESULTS: u8 = 14;
const IPERF_DONE: u8 = 16;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Iperf3Config {
    pub host: String,
    pub port: u16,
    pub duration_secs: u32,
    pub parallel: u8,
    /// Legacy single-direction flag (if `mode` is empty: true => "download", false => "upload")
    #[serde(default)]
    pub reverse: bool,
    /// "both" | "download" | "upload"
    #[serde(default)]
    pub mode: String,
}

impl Default for Iperf3Config {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 5201,
            duration_secs: 4,
            parallel: 2,
            reverse: false,
            mode: "both".to_string(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Iperf3Progress {
    pub running: bool,
    /// "idle" | "connecting" | "download" | "upload" | "done" | "cancelled" | "error"
    pub phase: String,
    pub pct: f64,
    pub host: String,
    pub latency_ms: Option<f64>,
    pub current_mbps: f64,
    pub download_mbps: Option<f64>,
    pub upload_mbps: Option<f64>,
    pub download_samples_mbps: Vec<f64>,
    pub upload_samples_mbps: Vec<f64>,
    pub bytes_transferred: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Iperf3Result {
    pub captured_at: DateTime<Utc>,
    pub host: String,
    pub port: u16,
    pub direction: String,
    pub parallel: u8,
    pub duration_secs: f64,
    pub latency_ms: Option<f64>,
    pub mbps: f64,
    pub download_mbps: Option<f64>,
    pub upload_mbps: Option<f64>,
    pub download_bytes_per_sec: f64,
    pub upload_bytes_per_sec: f64,
    pub bytes_transferred: u64,
    pub intervals_mbps: Vec<f64>,
    pub download_samples_mbps: Vec<f64>,
    pub upload_samples_mbps: Vec<f64>,
    pub server_version: Option<String>,
    pub grade: String,
    pub summary: String,
    pub cancelled: bool,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Iperf3ServerStatus {
    pub running: bool,
    pub port: u16,
    pub bind_addr: String,
    pub sessions_served: u64,
    #[serde(default)]
    pub error: Option<String>,
}

static CLIENT_CANCEL: AtomicBool = AtomicBool::new(false);
static CLIENT_PROGRESS: OnceLock<Mutex<Iperf3Progress>> = OnceLock::new();

static SERVER_STOP: AtomicBool = AtomicBool::new(false);
static SERVER_RUNNING: AtomicBool = AtomicBool::new(false);
static SERVER_SESSIONS: AtomicU64 = AtomicU64::new(0);
static SERVER_PORT: AtomicU64 = AtomicU64::new(5201);

fn progress_lock() -> &'static Mutex<Iperf3Progress> {
    CLIENT_PROGRESS.get_or_init(|| Mutex::new(Iperf3Progress { phase: "idle".into(), ..Default::default() }))
}

fn server_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

pub fn cancel_iperf3() {
    CLIENT_CANCEL.store(true, Ordering::SeqCst);
}

pub fn get_iperf3_progress() -> Iperf3Progress {
    progress_lock()
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

fn update_progress(f: impl FnOnce(&mut Iperf3Progress)) {
    if let Ok(mut g) = progress_lock().lock() {
        f(&mut g);
    }
}

fn make_cookie() -> [u8; 37] {
    let mut c = [0u8; 37];
    let mut x = Utc::now().timestamp_nanos_opt().unwrap_or(0x51A7_1234) as u64 ^ (std::process::id() as u64);
    const ALPHA: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    for b in c.iter_mut().take(36) {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *b = ALPHA[(x as usize) % ALPHA.len()];
    }
    c[36] = 0;
    c
}

fn write_state(s: &mut TcpStream, state: u8) -> Result<(), String> {
    s.write_all(&[state]).map_err(|e| format!("Control write error: {e}"))
}

fn read_state(s: &mut TcpStream) -> Result<u8, String> {
    let mut b = [0u8; 1];
    s.read_exact(&mut b).map_err(|e| format!("Control read error: {e}"))?;
    Ok(b[0])
}

fn write_json_frame(s: &mut TcpStream, val: &serde_json::Value) -> Result<(), String> {
    let bytes = serde_json::to_vec(val).map_err(|e| e.to_string())?;
    let len = (bytes.len() as u32).to_be_bytes();
    s.write_all(&len).map_err(|e| format!("JSON len write error: {e}"))?;
    s.write_all(&bytes).map_err(|e| format!("JSON body write error: {e}"))
}

fn read_json_frame(s: &mut TcpStream) -> Result<serde_json::Value, String> {
    let mut len_b = [0u8; 4];
    s.read_exact(&mut len_b).map_err(|e| format!("JSON len read error: {e}"))?;
    let len = u32::from_be_bytes(len_b) as usize;
    if len > 2 * 1024 * 1024 {
        return Err("iPerf3 JSON frame too large".into());
    }
    let mut buf = vec![0u8; len];
    s.read_exact(&mut buf).map_err(|e| format!("JSON body read error: {e}"))?;
    serde_json::from_slice(&buf).map_err(|e| format!("Invalid iPerf3 JSON: {e}"))
}

fn grade_mbps(mbps: f64) -> &'static str {
    if mbps >= 800.0 { "S+" }
    else if mbps >= 400.0 { "A+" }
    else if mbps >= 150.0 { "A" }
    else if mbps >= 50.0 { "B" }
    else if mbps >= 15.0 { "C" }
    else { "D" }
}

struct LegOutput {
    mbps: f64,
    bytes: u64,
    elapsed_secs: f64,
    latency_ms: f64,
    samples_mbps: Vec<f64>,
    server_version: Option<String>,
}

fn run_single_leg(
    sock_addr: std::net::SocketAddr,
    addr_str: &str,
    duration_secs: u32,
    parallel: u8,
    reverse: bool,
    pct_base: f64,
    pct_span: f64,
) -> Result<LegOutput, String> {
    let phase_name = if reverse { "download" } else { "upload" };
    update_progress(|p| {
        p.phase = phase_name.into();
        p.pct = pct_base.max(2.0);
    });

    let tc0 = Instant::now();
    let mut ctrl = TcpStream::connect_timeout(&sock_addr, Duration::from_secs(4)).map_err(|e| {
        format!("Cannot connect to iPerf3 server at {addr_str} ({e}). Start `iperf3 -s` or enable Peer Server.")
    })?;
    let latency_ms = tc0.elapsed().as_secs_f64() * 1000.0;
    update_progress(|p| {
        if p.latency_ms.is_none() {
            p.latency_ms = Some(latency_ms);
        }
    });

    let _ = ctrl.set_nodelay(true);
    let _ = ctrl.set_read_timeout(Some(Duration::from_secs(8)));
    let _ = ctrl.set_write_timeout(Some(Duration::from_secs(8)));

    let cookie = make_cookie();
    ctrl.write_all(&cookie)
        .map_err(|e| format!("iPerf3 cookie handshake failed: {e}"))?;

    match read_state(&mut ctrl) {
        Ok(PARAM_EXCHANGE) => {}
        Ok(st) => return Err(format!("Unexpected iPerf3 state {st} (server busy with another client)")),
        Err(e) => return Err(format!("iPerf3 handshake failed: {e}")),
    }

    let mut params = serde_json::json!({
        "tcp": true,
        "omit": 0,
        "time": duration_secs,
        "parallel": parallel,
        "len": 131072,
        "client_version": "3.17",
    });
    if reverse {
        params["reverse"] = serde_json::json!(true);
    }
    write_json_frame(&mut ctrl, &params)?;

    match read_state(&mut ctrl) {
        Ok(CREATE_STREAMS) => {}
        Ok(st) => return Err(format!("Expected CREATE_STREAMS (10), got {st}")),
        Err(e) => return Err(e),
    }

    let mut data_streams = Vec::with_capacity(parallel as usize);
    for _ in 0..parallel {
        let mut ds = TcpStream::connect_timeout(&sock_addr, Duration::from_secs(4))
            .map_err(|e| format!("Data stream connect error: {e}"))?;
        let _ = ds.set_nodelay(true);
        let _ = ds.set_read_timeout(Some(Duration::from_millis(300)));
        let _ = ds.set_write_timeout(Some(Duration::from_secs(1)));
        ds.write_all(&cookie)
            .map_err(|e| format!("Data stream cookie error: {e}"))?;
        data_streams.push(ds);
    }

    for _ in 0..3 {
        match read_state(&mut ctrl) {
            Ok(TEST_RUNNING) => break,
            Ok(TEST_START) => continue,
            Ok(st) => return Err(format!("Unexpected state before TEST_RUNNING: {st}")),
            Err(e) => return Err(e),
        }
    }

    let stop_flag = Arc::new(AtomicBool::new(false));
    let total_bytes = Arc::new(AtomicU64::new(0));
    let mut handles = Vec::with_capacity(data_streams.len());

    let t0 = Instant::now();
    for mut stream in data_streams {
        let stop = stop_flag.clone();
        let bytes = total_bytes.clone();
        handles.push(thread::spawn(move || {
            let mut buf = vec![0x5Au8; 131072];
            while !stop.load(Ordering::Relaxed) && !CLIENT_CANCEL.load(Ordering::Relaxed) {
                if reverse {
                    match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            bytes.fetch_add(n as u64, Ordering::Relaxed);
                        }
                        Err(ref e)
                            if e.kind() == std::io::ErrorKind::WouldBlock
                                || e.kind() == std::io::ErrorKind::TimedOut =>
                        {
                            continue
                        }
                        Err(_) => break,
                    }
                } else {
                    match stream.write(&buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            bytes.fetch_add(n as u64, Ordering::Relaxed);
                        }
                        Err(ref e)
                            if e.kind() == std::io::ErrorKind::WouldBlock
                                || e.kind() == std::io::ErrorKind::TimedOut =>
                        {
                            continue
                        }
                        Err(_) => break,
                    }
                }
            }
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }));
    }

    // Stream live throughput samples every 250ms so graphs animate smoothly!
    let total_ticks = (duration_secs as usize) * 4;
    let mut samples_mbps = Vec::with_capacity(total_ticks);
    let mut prev_b = 0u64;
    let mut prev_t = Instant::now();

    for tick in 1..=total_ticks {
        if CLIENT_CANCEL.load(Ordering::Relaxed) {
            break;
        }
        thread::sleep(Duration::from_millis(250));
        let now = Instant::now();
        let dt = now.duration_since(prev_t).as_secs_f64().max(0.05);
        prev_t = now;
        let cur_b = total_bytes.load(Ordering::Relaxed);
        let delta = cur_b.saturating_sub(prev_b);
        prev_b = cur_b;
        let inst_mbps = (delta as f64 * 8.0) / (dt * 1_000_000.0);
        let avg_mbps = (cur_b as f64 * 8.0) / (t0.elapsed().as_secs_f64().max(0.05) * 1_000_000.0);
        samples_mbps.push(inst_mbps);

        let pct = pct_base + (tick as f64 / total_ticks.max(1) as f64) * pct_span;
        update_progress(|p| {
            p.pct = pct.min(99.0);
            p.current_mbps = inst_mbps;
            p.bytes_transferred = p.bytes_transferred.saturating_add(delta);
            if reverse {
                p.download_mbps = Some(avg_mbps);
                p.download_samples_mbps.push(inst_mbps);
            } else {
                p.upload_mbps = Some(avg_mbps);
                p.upload_samples_mbps.push(inst_mbps);
            }
        });
    }

    stop_flag.store(true, Ordering::SeqCst);
    let _ = write_state(&mut ctrl, TEST_END);
    for h in handles {
        let _ = h.join();
    }

    let elapsed_secs = t0.elapsed().as_secs_f64().max(0.05);
    let bytes = total_bytes.load(Ordering::Relaxed);
    let mbps = (bytes as f64 * 8.0) / (elapsed_secs * 1_000_000.0);

    let mut server_version: Option<String> = None;
    let _ = ctrl.set_read_timeout(Some(Duration::from_secs(2)));
    if let Ok(EXCHANGE_RESULTS) = read_state(&mut ctrl) {
        let client_res = serde_json::json!({
            "cpu_util_total": 0.0,
            "cpu_util_user": 0.0,
            "cpu_util_system": 0.0,
            "sender_has_retransmits": 0,
            "streams": [{
                "id": 1,
                "bytes": bytes,
                "retransmits": -1,
                "jitter": 0.0,
                "errors": 0,
                "packets": 0,
                "start_time": 0.0,
                "end_time": elapsed_secs,
            }]
        });
        let _ = write_json_frame(&mut ctrl, &client_res);
        if let Ok(srv_json) = read_json_frame(&mut ctrl) {
            server_version = srv_json
                .get("server_version")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
        }
        let _ = read_state(&mut ctrl);
        let _ = write_state(&mut ctrl, IPERF_DONE);
    }

    Ok(LegOutput {
        mbps,
        bytes,
        elapsed_secs,
        latency_ms,
        samples_mbps,
        server_version,
    })
}

/// Runs a real iPerf3 TCP throughput test (`both` = Download -R + Upload, `download` = -R, `upload` = standard).
pub fn run_iperf3_client(mut cfg: Iperf3Config) -> Iperf3Result {
    CLIENT_CANCEL.store(false, Ordering::SeqCst);
    cfg.host = cfg.host.trim().to_string();
    if cfg.host.is_empty() {
        cfg.host = "127.0.0.1".into();
    }
    if cfg.port == 0 {
        cfg.port = 5201;
    }
    cfg.duration_secs = cfg.duration_secs.clamp(1, 30);
    cfg.parallel = cfg.parallel.clamp(1, 8);

    let mode = match cfg.mode.trim().to_ascii_lowercase().as_str() {
        "both" | "bidir" | "full" => "both",
        "download" | "down" | "rev" | "reverse" | "r" => "download",
        "upload" | "up" | "send" => "upload",
        _ => if cfg.reverse { "download" } else { "upload" },
    };

    let dir_label = match mode {
        "both" => "Bi-Directional (↓ Download + ↑ Upload)".to_string(),
        "download" => "Download (-R Server → Client)".to_string(),
        _ => "Upload (Client → Server)".to_string(),
    };

    update_progress(|p| {
        *p = Iperf3Progress {
            running: true,
            phase: "connecting".into(),
            pct: 2.0,
            host: cfg.host.clone(),
            ..Default::default()
        };
    });

    let err_res = |msg: String| {
        update_progress(|p| {
            p.running = false;
            p.phase = "error".into();
        });
        Iperf3Result {
            captured_at: Utc::now(),
            host: cfg.host.clone(),
            port: cfg.port,
            direction: dir_label.clone(),
            parallel: cfg.parallel,
            grade: "—".into(),
            summary: msg.clone(),
            error: Some(msg),
            ..Default::default()
        }
    };

    let addr_str = format!("{}:{}", cfg.host, cfg.port);
    let sock_addr = match addr_str.to_socket_addrs().ok().and_then(|mut it| it.next()) {
        Some(a) => a,
        None => return err_res(format!("Could not resolve iPerf3 host '{addr_str}'")),
    };

    let mut dl_leg: Option<LegOutput> = None;
    let mut ul_leg: Option<LegOutput> = None;

    if mode == "both" {
        match run_single_leg(sock_addr, &addr_str, cfg.duration_secs, cfg.parallel, true, 0.0, 50.0) {
            Ok(d) => dl_leg = Some(d),
            Err(e) => return err_res(e),
        }
        if !CLIENT_CANCEL.load(Ordering::Relaxed) {
            // Brief breather so remote iperf3 -s resets back to accept()
            thread::sleep(Duration::from_millis(120));
            match run_single_leg(sock_addr, &addr_str, cfg.duration_secs, cfg.parallel, false, 50.0, 50.0) {
                Ok(u) => ul_leg = Some(u),
                Err(e) => return err_res(e),
            }
        }
    } else if mode == "download" {
        match run_single_leg(sock_addr, &addr_str, cfg.duration_secs, cfg.parallel, true, 0.0, 100.0) {
            Ok(d) => dl_leg = Some(d),
            Err(e) => return err_res(e),
        }
    } else {
        match run_single_leg(sock_addr, &addr_str, cfg.duration_secs, cfg.parallel, false, 0.0, 100.0) {
            Ok(u) => ul_leg = Some(u),
            Err(e) => return err_res(e),
        }
    }

    let cancelled = CLIENT_CANCEL.load(Ordering::Relaxed);
    let dl_mbps = dl_leg.as_ref().map(|l| l.mbps);
    let ul_mbps = ul_leg.as_ref().map(|l| l.mbps);
    let latency_ms = dl_leg.as_ref().or(ul_leg.as_ref()).map(|l| l.latency_ms);
    let bytes_transferred = dl_leg.as_ref().map(|l| l.bytes).unwrap_or(0)
        + ul_leg.as_ref().map(|l| l.bytes).unwrap_or(0);
    let duration_secs = dl_leg.as_ref().map(|l| l.elapsed_secs).unwrap_or(0.0)
        + ul_leg.as_ref().map(|l| l.elapsed_secs).unwrap_or(0.0);
    let primary_mbps = match (dl_mbps, ul_mbps) {
        (Some(d), Some(u)) => (d + u) * 0.5,
        (Some(d), None) => d,
        (None, Some(u)) => u,
        _ => 0.0,
    };
    let download_samples_mbps = dl_leg.as_ref().map(|l| l.samples_mbps.clone()).unwrap_or_default();
    let upload_samples_mbps = ul_leg.as_ref().map(|l| l.samples_mbps.clone()).unwrap_or_default();
    let intervals_mbps = if !download_samples_mbps.is_empty() {
        download_samples_mbps.clone()
    } else {
        upload_samples_mbps.clone()
    };
    let server_version = dl_leg
        .as_ref()
        .and_then(|l| l.server_version.clone())
        .or_else(|| ul_leg.as_ref().and_then(|l| l.server_version.clone()));
    let grade = grade_mbps(primary_mbps).to_string();

    let summary = match (dl_mbps, ul_mbps) {
        (Some(d), Some(u)) => format!(
            "iPerf3 ({}P · {:.1}ms): ↓ {:.1} Mbps · ↑ {:.1} Mbps · Grade {}",
            cfg.parallel,
            latency_ms.unwrap_or(0.0),
            d,
            u,
            grade
        ),
        (Some(d), None) => format!(
            "iPerf3 ↓ Download ({}P · {:.1}ms): {:.1} Mbps · Grade {}",
            cfg.parallel,
            latency_ms.unwrap_or(0.0),
            d,
            grade
        ),
        (None, Some(u)) => format!(
            "iPerf3 ↑ Upload ({}P · {:.1}ms): {:.1} Mbps · Grade {}",
            cfg.parallel,
            latency_ms.unwrap_or(0.0),
            u,
            grade
        ),
        _ => "iPerf3 cancelled".into(),
    };

    update_progress(|p| {
        p.running = false;
        p.phase = if cancelled { "cancelled".into() } else { "done".into() };
        p.pct = 100.0;
        p.download_mbps = dl_mbps;
        p.upload_mbps = ul_mbps;
    });

    Iperf3Result {
        captured_at: Utc::now(),
        host: cfg.host,
        port: cfg.port,
        direction: dir_label,
        parallel: cfg.parallel,
        duration_secs,
        latency_ms,
        mbps: primary_mbps,
        download_mbps: dl_mbps,
        upload_mbps: ul_mbps,
        download_bytes_per_sec: dl_mbps.unwrap_or(0.0) * 125_000.0,
        upload_bytes_per_sec: ul_mbps.unwrap_or(0.0) * 125_000.0,
        bytes_transferred,
        intervals_mbps,
        download_samples_mbps,
        upload_samples_mbps,
        server_version,
        grade,
        summary,
        cancelled,
        error: None,
    }
}

pub fn iperf3_server_status() -> Iperf3ServerStatus {
    let running = SERVER_RUNNING.load(Ordering::Relaxed);
    let port = SERVER_PORT.load(Ordering::Relaxed) as u16;
    Iperf3ServerStatus {
        running,
        port,
        bind_addr: format!("0.0.0.0:{port}"),
        sessions_served: SERVER_SESSIONS.load(Ordering::Relaxed),
        error: None,
    }
}

pub fn stop_iperf3_server() -> Iperf3ServerStatus {
    SERVER_STOP.store(true, Ordering::SeqCst);
    SERVER_RUNNING.store(false, Ordering::SeqCst);
    iperf3_server_status()
}

/// Starts an on-demand lightweight iPerf3-compatible peer server in the background (default port 5201).
pub fn start_iperf3_server(port: u16) -> Iperf3ServerStatus {
    let _g = server_lock().lock();
    let p = if port == 0 { 5201 } else { port };
    if SERVER_RUNNING.load(Ordering::Relaxed) && SERVER_PORT.load(Ordering::Relaxed) as u16 == p {
        return iperf3_server_status();
    }
    let listener = match TcpListener::bind(("0.0.0.0", p)) {
        Ok(l) => l,
        Err(e) => {
            return Iperf3ServerStatus {
                running: false,
                port: p,
                bind_addr: format!("0.0.0.0:{p}"),
                sessions_served: SERVER_SESSIONS.load(Ordering::Relaxed),
                error: Some(format!("Cannot bind iPerf3 server on port {p}: {e}")),
            };
        }
    };
    let _ = listener.set_nonblocking(true);
    SERVER_STOP.store(false, Ordering::SeqCst);
    SERVER_PORT.store(p as u64, Ordering::SeqCst);
    SERVER_RUNNING.store(true, Ordering::SeqCst);

    thread::spawn(move || {
        while !SERVER_STOP.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((ctrl, _)) => {
                    handle_server_session(ctrl, &listener);
                    SERVER_SESSIONS.fetch_add(1, Ordering::Relaxed);
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(40));
                }
                Err(_) => break,
            }
        }
        SERVER_RUNNING.store(false, Ordering::SeqCst);
    });

    iperf3_server_status()
}

fn handle_server_session(mut ctrl: TcpStream, listener: &TcpListener) {
    let _ = ctrl.set_nonblocking(false);
    let _ = ctrl.set_nodelay(true);
    let _ = ctrl.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = ctrl.set_write_timeout(Some(Duration::from_secs(5)));

    let mut cookie = [0u8; 37];
    if ctrl.read_exact(&mut cookie).is_err() {
        return;
    }
    if write_state(&mut ctrl, PARAM_EXCHANGE).is_err() {
        return;
    }
    let Ok(params) = read_json_frame(&mut ctrl) else { return };
    let parallel = params.get("parallel").and_then(|v| v.as_u64()).unwrap_or(1).clamp(1, 8) as usize;
    let reverse = params.get("reverse").and_then(|v| v.as_bool()).unwrap_or(false);
    let dur = params.get("time").and_then(|v| v.as_u64()).unwrap_or(5).clamp(1, 30);

    if write_state(&mut ctrl, CREATE_STREAMS).is_err() {
        return;
    }

    let mut streams = Vec::with_capacity(parallel);
    let deadline = Instant::now() + Duration::from_secs(4);
    while streams.len() < parallel && Instant::now() < deadline {
        match listener.accept() {
            Ok((mut ds, _)) => {
                let _ = ds.set_nonblocking(false);
                let _ = ds.set_read_timeout(Some(Duration::from_millis(300)));
                let _ = ds.set_write_timeout(Some(Duration::from_millis(300)));
                let mut c2 = [0u8; 37];
                if ds.read_exact(&mut c2).is_ok() && c2 == cookie {
                    streams.push(ds);
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(12));
            }
            Err(_) => break,
        }
    }
    if streams.is_empty() {
        return;
    }

    if write_state(&mut ctrl, TEST_START).is_err() || write_state(&mut ctrl, TEST_RUNNING).is_err() {
        return;
    }

    let stop = Arc::new(AtomicBool::new(false));
    let mut workers = Vec::with_capacity(streams.len());
    for mut ds in streams {
        let st = stop.clone();
        workers.push(thread::spawn(move || {
            let mut buf = vec![0xA5u8; 131072];
            while !st.load(Ordering::Relaxed) {
                if reverse {
                    match ds.write(&buf) {
                        Ok(0) => break,
                        Ok(_) => {}
                        Err(ref e)
                            if e.kind() == std::io::ErrorKind::WouldBlock
                                || e.kind() == std::io::ErrorKind::TimedOut =>
                        {
                            continue
                        }
                        Err(_) => break,
                    }
                } else {
                    match ds.read(&mut buf) {
                        Ok(0) => break,
                        Ok(_) => {}
                        Err(ref e)
                            if e.kind() == std::io::ErrorKind::WouldBlock
                                || e.kind() == std::io::ErrorKind::TimedOut =>
                        {
                            continue
                        }
                        Err(_) => break,
                    }
                }
            }
            let _ = ds.shutdown(std::net::Shutdown::Both);
        }));
    }

    let _ = ctrl.set_read_timeout(Some(Duration::from_secs(dur + 3)));
    let _ = read_state(&mut ctrl);
    stop.store(true, Ordering::SeqCst);
    for w in workers {
        let _ = w.join();
    }

    if write_state(&mut ctrl, EXCHANGE_RESULTS).is_ok() {
        let _ = read_json_frame(&mut ctrl);
        let srv_res = serde_json::json!({
            "server_version": "OpenStatMenus-iPerf3",
            "cpu_util_total": 0.0,
            "streams": [],
        });
        let _ = write_json_frame(&mut ctrl, &srv_res);
        let _ = write_state(&mut ctrl, DISPLAY_RESULTS);
        let _ = read_state(&mut ctrl);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pure_rust_iperf3_bidirectional_and_live_samples_work() {
        let port = {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let st = start_iperf3_server(port);
        assert!(st.running, "server start err: {:?}", st.error);
        thread::sleep(Duration::from_millis(60));

        let res = run_iperf3_client(Iperf3Config {
            host: "127.0.0.1".into(),
            port,
            duration_secs: 1,
            parallel: 2,
            reverse: false,
            mode: "both".into(),
        });
        assert!(res.error.is_none(), "iperf3 both error: {:?}", res.error);
        assert!(res.download_mbps.unwrap_or(0.0) > 10.0);
        assert!(res.upload_mbps.unwrap_or(0.0) > 10.0);
        assert!(!res.download_samples_mbps.is_empty());
        assert!(!res.upload_samples_mbps.is_empty());
        assert!(res.latency_ms.is_some());

        let prog = get_iperf3_progress();
        assert!(!prog.running);
        assert_eq!(prog.phase, "done");

        let st_off = stop_iperf3_server();
        assert!(!st_off.running);
    }
}
