//! On-Demand Cross-Platform Disk Speed Test Engine.
//!
//! Supports:
//! - Target volume / mount-point selection (with automatic writable directory resolution)
//! - Workload modes: `sequential`, `random`, `mixed` (70% read / 30% write)
//! - Configurable payload size (`64..=4096` MB) and block size (`4..=4096` KB)
//! - OS page-cache bypass where supported (`F_NOCACHE` on macOS/iOS, `sync_all()` flush everywhere)
//! - Live progress polling & cooperative cancellation via global atomics
//! - Read/Write MB/s, IOPS, avg/p95 latency (ms), and video/workload readiness badges
//! - Guaranteed cleanup of temporary benchmark file on completion, error, or cancellation.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskBenchConfig {
    /// Target volume mount point or writable folder (empty = best writable volume/temp dir)
    pub target_path: String,
    /// "sequential" | "random" | "mixed"
    pub mode: String,
    /// Total test payload size in MiB (clamped to 16..=4096; mobile defaults to 128..256 MiB)
    pub size_mb: u32,
    /// Block size in KiB (e.g. 4, 64, 1024, 4096)
    pub block_kb: u32,
    /// Bypass OS page cache / force fsync flush (true by default for realistic disk speed)
    pub direct_io: bool,
}

impl Default for DiskBenchConfig {
    fn default() -> Self {
        Self {
            target_path: String::new(),
            mode: "sequential".to_string(),
            size_mb: 256,
            block_kb: 1024,
            direct_io: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiskBenchProgress {
    pub running: bool,
    /// "idle" | "writing" | "reading" | "done" | "cancelled" | "error"
    pub phase: String,
    pub pct: f64,
    pub current_write_mb_s: f64,
    pub current_read_mb_s: f64,
    pub target_path: String,
    pub mode: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoFormatVerdict {
    pub label: String,
    pub req_mb_s: f64,
    pub write_ok: bool,
    pub read_ok: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiskBenchResult {
    pub captured_at: DateTime<Utc>,
    pub target_path: String,
    pub resolved_dir: String,
    pub mode: String,
    pub size_mb: u32,
    pub block_kb: u32,
    pub direct_io: bool,
    pub cache_bypass_active: bool,
    pub write_mb_s: f64,
    pub read_mb_s: f64,
    pub write_iops: f64,
    pub read_iops: f64,
    pub write_latency_ms: f64,
    pub read_latency_ms: f64,
    pub p95_latency_ms: f64,
    pub elapsed_ms: u64,
    /// "S+" | "A+" | "A" | "B" | "C" | "D"
    pub grade: String,
    pub summary: String,
    pub formats: Vec<VideoFormatVerdict>,
    pub cancelled: bool,
    #[serde(default)]
    pub error: Option<String>,
}

static BENCH_CANCEL: AtomicBool = AtomicBool::new(false);
static BENCH_RUNNING: AtomicBool = AtomicBool::new(false);
static BENCH_PCT_X10: AtomicU64 = AtomicU64::new(0);
static BENCH_WRITE_X10: AtomicU64 = AtomicU64::new(0);
static BENCH_READ_X10: AtomicU64 = AtomicU64::new(0);
static BENCH_PHASE: OnceLock<Mutex<(String, String, String)>> = OnceLock::new();

fn phase_lock() -> &'static Mutex<(String, String, String)> {
    BENCH_PHASE.get_or_init(|| Mutex::new(("idle".into(), String::new(), "sequential".into())))
}

pub fn cancel_disk_bench() {
    BENCH_CANCEL.store(true, Ordering::SeqCst);
}

pub fn disk_bench_progress() -> DiskBenchProgress {
    let (phase, target_path, mode) = phase_lock()
        .lock()
        .map(|g| g.clone())
        .unwrap_or_else(|_| ("idle".into(), String::new(), "sequential".into()));
    DiskBenchProgress {
        running: BENCH_RUNNING.load(Ordering::Relaxed),
        phase,
        pct: BENCH_PCT_X10.load(Ordering::Relaxed) as f64 / 10.0,
        current_write_mb_s: BENCH_WRITE_X10.load(Ordering::Relaxed) as f64 / 10.0,
        current_read_mb_s: BENCH_READ_X10.load(Ordering::Relaxed) as f64 / 10.0,
        target_path,
        mode,
    }
}

fn set_progress(phase: &str, pct: f64, w_mbs: f64, r_mbs: f64, target: &str, mode: &str) {
    BENCH_PCT_X10.store((pct.clamp(0.0, 100.0) * 10.0).round() as u64, Ordering::Relaxed);
    BENCH_WRITE_X10.store((w_mbs.max(0.0) * 10.0).round() as u64, Ordering::Relaxed);
    BENCH_READ_X10.store((r_mbs.max(0.0) * 10.0).round() as u64, Ordering::Relaxed);
    if let Ok(mut g) = phase_lock().lock() {
        *g = (phase.to_string(), target.to_string(), mode.to_string());
    }
}

fn probe_writable_dir(dir: &Path) -> bool {
    let test = dir.join(format!(".ostat_probe_{}", std::process::id()));
    match OpenOptions::new().write(true).create(true).truncate(true).open(&test) {
        Ok(_) => {
            let _ = fs::remove_file(&test);
            true
        }
        Err(_) => false,
    }
}

/// Resolves a user-selected volume mount point (e.g. `/`, `/Volumes/SSD`, `C:\`) into a writable directory
/// on that same volume so we accurately benchmark the selected drive without tripping read-only OS roots.
fn resolve_writable_dir(target_path: &str) -> Result<PathBuf, String> {
    let trimmed = target_path.trim();
    let mut candidates: Vec<PathBuf> = Vec::new();
    if !trimmed.is_empty() {
        let p = PathBuf::from(trimmed);
        if trimmed == "/" {
            // On macOS/Linux/iOS, `/` itself is often read-only (sealed APFS system snapshot);
            // the user's temp/home directory lives on the exact same root Data volume!
            candidates.push(std::env::temp_dir());
            if let Ok(home) = std::env::var("HOME") {
                candidates.push(PathBuf::from(&home).join(".cache"));
                candidates.push(PathBuf::from(&home));
            }
        } else {
            candidates.push(p.clone());
            candidates.push(p.join(".ostatmenus_bench_tmp"));
            candidates.push(p.join("tmp"));
        }
    }
    candidates.push(std::env::temp_dir());
    if let Ok(home) = std::env::var("HOME") {
        candidates.push(PathBuf::from(home));
    }

    for cand in &candidates {
        if cand.exists() && cand.is_dir() && probe_writable_dir(cand) {
            return Ok(cand.clone());
        }
    }
    Err(format!(
        "No writable directory found on volume '{}' (read-only volume or permission denied).",
        if trimmed.is_empty() { "default" } else { trimmed }
    ))
}

#[cfg(any(target_os = "macos", target_os = "ios", target_os = "tvos", target_os = "visionos", target_os = "watchos"))]
fn enable_nocache(file: &File) -> bool {
    use std::os::unix::io::AsRawFd;
    unsafe { libc::fcntl(file.as_raw_fd(), libc::F_NOCACHE, 1) == 0 }
}

#[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "tvos", target_os = "visionos", target_os = "watchos")))]
fn enable_nocache(_file: &File) -> bool {
    false
}

/// Fast deterministic xorshift64 PRNG for incompressible test payload & random LBA offsets.
struct XorShift64(u64);
impl XorShift64 {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

fn fill_incompressible(buf: &mut [u8], seed: u64) {
    let mut rng = XorShift64(seed | 1);
    let mut i = 0;
    while i + 8 <= buf.len() {
        let v = rng.next().to_le_bytes();
        buf[i..i + 8].copy_from_slice(&v);
        i += 8;
    }
    while i < buf.len() {
        buf[i] = (rng.next() & 0xff) as u8;
        i += 1;
    }
}

/// Disk Speed Test "Will It Work?" video/workload compatibility matrix (in MB/s).
fn build_video_formats(write_mb_s: f64, read_mb_s: f64) -> Vec<VideoFormatVerdict> {
    let specs: [(&str, f64); 6] = [
        ("1080p60 ProRes 422", 37.0),
        ("4K30 ProRes 422 HQ", 110.0),
        ("4K60 ProRes 422 HQ", 220.0),
        ("4K60 12-bit RAW", 440.0),
        ("8K30 ProRes 422 HQ", 445.0),
        ("8K60 Uncompressed RAW", 1600.0),
    ];
    specs
        .iter()
        .map(|(label, req)| VideoFormatVerdict {
            label: (*label).to_string(),
            req_mb_s: *req,
            write_ok: write_mb_s >= *req,
            read_ok: read_mb_s >= *req,
        })
        .collect()
}

fn grade_disk(mode: &str, write_mb_s: f64, read_mb_s: f64, read_iops: f64) -> &'static str {
    let avg = (write_mb_s + read_mb_s) * 0.5;
    if mode == "random" {
        if read_iops >= 40_000.0 || avg >= 250.0 { "S+" }
        else if read_iops >= 15_000.0 || avg >= 120.0 { "A+" }
        else if read_iops >= 5_000.0 || avg >= 50.0 { "A" }
        else if read_iops >= 1_500.0 || avg >= 20.0 { "B" }
        else if read_iops >= 400.0 || avg >= 6.0 { "C" }
        else { "D" }
    } else {
        if avg >= 2500.0 { "S+" }
        else if avg >= 1200.0 { "A+" }
        else if avg >= 500.0 { "A" }
        else if avg >= 200.0 { "B" }
        else if avg >= 80.0 { "C" }
        else { "D" }
    }
}

struct TempFileGuard(PathBuf);
impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Runs the on-demand Disk Speed Test synchronously (call from background thread).
pub fn run_disk_bench(mut cfg: DiskBenchConfig) -> DiskBenchResult {
    let t_start = Instant::now();
    BENCH_CANCEL.store(false, Ordering::SeqCst);
    BENCH_RUNNING.store(true, Ordering::SeqCst);

    let mode = match cfg.mode.to_ascii_lowercase().as_str() {
        "random" | "rand" | "4k" => "random".to_string(),
        "mixed" | "mix" | "70/30" => "mixed".to_string(),
        _ => "sequential".to_string(),
    };
    cfg.mode = mode.clone();
    cfg.size_mb = cfg.size_mb.clamp(16, 8192);
    cfg.block_kb = match cfg.block_kb {
        0..=4 => 4,
        5..=16 => 16,
        17..=64 => 64,
        65..=256 => 256,
        257..=1024 => 1024,
        _ => 4096,
    };
    // For random/mixed 4K tests, cap total payload so random seek ops finish in ~2-5s
    let effective_size_mb = if mode != "sequential" && cfg.block_kb <= 64 {
        cfg.size_mb.min(64)
    } else {
        cfg.size_mb
    };

    let target_label = if cfg.target_path.trim().is_empty() {
        "/".to_string()
    } else {
        cfg.target_path.clone()
    };

    set_progress("writing", 1.0, 0.0, 0.0, &target_label, &mode);

    let resolved = match resolve_writable_dir(&cfg.target_path) {
        Ok(d) => d,
        Err(e) => {
            BENCH_RUNNING.store(false, Ordering::SeqCst);
            set_progress("error", 0.0, 0.0, 0.0, &target_label, &mode);
            return DiskBenchResult {
                captured_at: Utc::now(),
                target_path: target_label,
                mode,
                size_mb: effective_size_mb,
                block_kb: cfg.block_kb,
                direct_io: cfg.direct_io,
                grade: "—".into(),
                summary: e.clone(),
                error: Some(e),
                ..Default::default()
            };
        }
    };

    let file_path = resolved.join(format!(
        ".ostatmenus_bench_{}_{}.tmp",
        std::process::id(),
        Utc::now().timestamp_millis()
    ));
    let _cleanup = TempFileGuard(file_path.clone());

    let block_bytes = (cfg.block_kb as usize) * 1024;
    let total_bytes = (effective_size_mb as u64) * 1024 * 1024;
    let total_blocks = (total_bytes / block_bytes as u64).max(1) as usize;
    // Cap random ops to keep runtime crisp (~2-6 seconds even on slow SD/eMMC)
    let random_ops = if mode == "sequential" {
        total_blocks
    } else {
        total_blocks.min(2048).max(128)
    };

    let mut buf = vec![0u8; block_bytes];
    fill_incompressible(&mut buf, 0x51A7_B3C9_1234_5678);

    // 1. WRITE PHASE
    let mut cache_bypass_active = false;
    let mut write_latencies_ms: Vec<f64> = Vec::with_capacity(random_ops.min(2048));
    let mut write_mb_s = 0.0;
    let mut write_iops = 0.0;
    let mut write_lat_avg = 0.0;

    let write_res: Result<(), String> = (|| {
        let mut f = OpenOptions::new()
            .create(true)
            .write(true)
            .read(true)
            .truncate(true)
            .open(&file_path)
            .map_err(|e| format!("Failed to create benchmark file: {e}"))?;

        if cfg.direct_io {
            cache_bypass_active = enable_nocache(&f);
        }

        if mode == "sequential" {
            let tw0 = Instant::now();
            #[cfg(unix)]
            let (bytes_written, ops_count) = {
                use std::os::unix::fs::FileExt;
                use std::sync::atomic::AtomicU64;
                use std::sync::Arc;

                // Saturate NVMe / Thunderbolt PCIe lanes with QD=4 parallel 4 MB aligned pwrite streams
                let chunk_bytes = (block_bytes * 4).clamp(1024 * 1024, 4 * 1024 * 1024);
                let mut big_buf = vec![0u8; chunk_bytes];
                fill_incompressible(&mut big_buf, 0x51A7_B3C9_1234_5678);
                let shared_buf = Arc::new(big_buf);
                let f_arc = Arc::new(f);
                let num_workers = if total_bytes >= 64 * 1024 * 1024 { 4usize } else { 2usize };
                let total_chunks = ((total_bytes as usize) + chunk_bytes - 1) / chunk_bytes;
                let done_bytes = Arc::new(AtomicU64::new(0));
                let next_chunk = Arc::new(AtomicU64::new(0));
                let err_slot: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
                let lats: Arc<Mutex<Vec<f64>>> = Arc::new(Mutex::new(Vec::new()));

                // For 1 GB+ sustained stress runs, loop passes until at least 2.0s have elapsed
                let min_sustain = if effective_size_mb >= 1024 {
                    std::time::Duration::from_secs(2)
                } else {
                    std::time::Duration::ZERO
                };
                let mut handles = Vec::with_capacity(num_workers);
                for _ in 0..num_workers {
                    let f_c = Arc::clone(&f_arc);
                    let b_c = Arc::clone(&shared_buf);
                    let db_c = Arc::clone(&done_bytes);
                    let nc_c = Arc::clone(&next_chunk);
                    let es_c = Arc::clone(&err_slot);
                    let lt_c = Arc::clone(&lats);
                    let tl = target_label.clone();
                    let md = mode.clone();
                    handles.push(std::thread::spawn(move || {
                        let mut local_lats = Vec::with_capacity(128);
                        loop {
                            if BENCH_CANCEL.load(Ordering::Relaxed) {
                                break;
                            }
                            let raw_idx = nc_c.fetch_add(1, Ordering::Relaxed) as usize;
                            if raw_idx >= total_chunks && tw0.elapsed() >= min_sustain {
                                break;
                            }
                            let idx = raw_idx % total_chunks;
                            let off = (idx as u64) * (chunk_bytes as u64);
                            let rem = total_bytes.saturating_sub(off) as usize;
                            let n = rem.min(chunk_bytes);
                            if n == 0 {
                                break;
                            }
                            let op0 = Instant::now();
                            if let Err(e) = f_c.write_all_at(&b_c[..n], off) {
                                if let Ok(mut eg) = es_c.lock() {
                                    if eg.is_none() {
                                        *eg = Some(format!("Write error: {e}"));
                                    }
                                }
                                break;
                            }
                            if local_lats.len() < 512 {
                                local_lats.push(op0.elapsed().as_secs_f64() * 1000.0);
                            }
                            let cur = db_c.fetch_add(n as u64, Ordering::Relaxed) + n as u64;
                            if raw_idx % 4 == 0 || raw_idx + 1 == total_chunks {
                                let secs = tw0.elapsed().as_secs_f64().max(0.001);
                                let cur_mbs = (cur as f64 / (1024.0 * 1024.0)) / secs;
                                let byte_frac = (cur as f64 / total_bytes.max(1) as f64).min(1.0);
                                let time_frac = if min_sustain.is_zero() {
                                    1.0
                                } else {
                                    (secs / min_sustain.as_secs_f64()).min(1.0)
                                };
                                let pct = (byte_frac.min(time_frac) * 50.0).min(50.0);
                                set_progress("writing", pct, cur_mbs, 0.0, &tl, &md);
                            }
                        }
                        if let Ok(mut lg) = lt_c.lock() {
                            lg.extend(local_lats);
                        }
                    }));
                }
                for h in handles {
                    let _ = h.join();
                }
                if let Ok(eg) = err_slot.lock() {
                    if let Some(err) = eg.as_ref() {
                        return Err(err.clone());
                    }
                }
                if let Ok(lg) = lats.lock() {
                    write_latencies_ms.extend(lg.iter().copied().take(2048));
                }
                if cfg.direct_io {
                    let _ = f_arc.sync_all();
                }
                let bw = done_bytes.load(Ordering::Relaxed);
                let ops = (bw / block_bytes.max(1) as u64).max(1) as usize;
                (bw, ops)
            };
            #[cfg(not(unix))]
            let (bytes_written, ops_count) = {
                let mut bytes_written: u64 = 0;
                for i in 0..total_blocks {
                    if BENCH_CANCEL.load(Ordering::Relaxed) {
                        return Ok(());
                    }
                    let op0 = Instant::now();
                    f.write_all(&buf).map_err(|e| format!("Write error: {e}"))?;
                    let op_ms = op0.elapsed().as_secs_f64() * 1000.0;
                    if write_latencies_ms.len() < 2048 {
                        write_latencies_ms.push(op_ms);
                    }
                    bytes_written += block_bytes as u64;
                    if i % 4 == 0 || i + 1 == total_blocks {
                        let secs = tw0.elapsed().as_secs_f64().max(0.001);
                        let cur_mbs = (bytes_written as f64 / (1024.0 * 1024.0)) / secs;
                        let pct = ((i + 1) as f64 / total_blocks as f64) * 50.0;
                        set_progress("writing", pct, cur_mbs, 0.0, &target_label, &mode);
                    }
                }
                if cfg.direct_io {
                    let _ = f.sync_all();
                }
                (bytes_written, total_blocks)
            };
            let secs = tw0.elapsed().as_secs_f64().max(0.001);
            write_mb_s = (bytes_written as f64 / (1024.0 * 1024.0)) / secs;
            write_iops = ops_count as f64 / secs;
        } else {
            // Pre-allocate contiguous file first so random seeks hit real blocks on disk
            let pre_bytes = (effective_size_mb as u64).min(64) * 1024 * 1024;
            let pre_chunk = vec![0xA5u8; 1024 * 1024];
            let mut rem = pre_bytes;
            while rem > 0 {
                if BENCH_CANCEL.load(Ordering::Relaxed) {
                    return Ok(());
                }
                let n = (rem as usize).min(pre_chunk.len());
                f.write_all(&pre_chunk[..n]).map_err(|e| format!("Pre-alloc write error: {e}"))?;
                rem -= n as u64;
            }
            let _ = f.sync_all();

            let max_slot = (pre_bytes / block_bytes as u64).max(1);
            let mut rng = XorShift64(0x9E37_79B9_7F4A_7C15);
            let tw0 = Instant::now();
            let mut bytes_written: u64 = 0;
            let mut ops_done: usize = 0;
            for i in 0..random_ops {
                if BENCH_CANCEL.load(Ordering::Relaxed) {
                    return Ok(());
                }
                let slot = rng.next() % max_slot;
                let off = slot * block_bytes as u64;
                let op0 = Instant::now();
                f.seek(SeekFrom::Start(off)).map_err(|e| format!("Seek error: {e}"))?;
                f.write_all(&buf).map_err(|e| format!("Random write error: {e}"))?;
                let op_ms = op0.elapsed().as_secs_f64() * 1000.0;
                write_latencies_ms.push(op_ms);
                bytes_written += block_bytes as u64;
                ops_done += 1;
                if i % 32 == 0 || i + 1 == random_ops {
                    let secs = tw0.elapsed().as_secs_f64().max(0.001);
                    let cur_mbs = (bytes_written as f64 / (1024.0 * 1024.0)) / secs;
                    let pct = ((i + 1) as f64 / random_ops as f64) * 50.0;
                    set_progress("writing", pct, cur_mbs, 0.0, &target_label, &mode);
                }
            }
            if cfg.direct_io {
                let _ = f.sync_all();
            }
            let secs = tw0.elapsed().as_secs_f64().max(0.001);
            write_mb_s = (bytes_written as f64 / (1024.0 * 1024.0)) / secs;
            write_iops = ops_done as f64 / secs;
        }
        Ok(())
    })();

    if let Err(e) = write_res {
        BENCH_RUNNING.store(false, Ordering::SeqCst);
        set_progress("error", 0.0, write_mb_s, 0.0, &target_label, &mode);
        return DiskBenchResult {
            captured_at: Utc::now(),
            target_path: target_label,
            resolved_dir: resolved.display().to_string(),
            mode,
            size_mb: effective_size_mb,
            block_kb: cfg.block_kb,
            direct_io: cfg.direct_io,
            cache_bypass_active,
            elapsed_ms: t_start.elapsed().as_millis() as u64,
            grade: "—".into(),
            summary: e.clone(),
            error: Some(e),
            ..Default::default()
        };
    }

    if !write_latencies_ms.is_empty() {
        write_lat_avg = write_latencies_ms.iter().sum::<f64>() / write_latencies_ms.len() as f64;
    }

    if BENCH_CANCEL.load(Ordering::Relaxed) {
        BENCH_RUNNING.store(false, Ordering::SeqCst);
        set_progress("cancelled", 50.0, write_mb_s, 0.0, &target_label, &mode);
        return DiskBenchResult {
            captured_at: Utc::now(),
            target_path: target_label,
            resolved_dir: resolved.display().to_string(),
            mode,
            size_mb: effective_size_mb,
            block_kb: cfg.block_kb,
            direct_io: cfg.direct_io,
            cache_bypass_active,
            write_mb_s,
            write_iops,
            write_latency_ms: write_lat_avg,
            elapsed_ms: t_start.elapsed().as_millis() as u64,
            grade: "—".into(),
            summary: "Benchmark cancelled by user (temp file cleaned up).".into(),
            cancelled: true,
            ..Default::default()
        };
    }

    // 2. READ PHASE (or MIXED 70/30 R/W PHASE)
    let mut read_latencies_ms: Vec<f64> = Vec::with_capacity(random_ops.min(2048));
    let mut read_mb_s = 0.0;
    let mut read_iops = 0.0;
    let mut read_lat_avg = 0.0;

    let read_res: Result<(), String> = (|| {
        let mut f = OpenOptions::new()
            .read(true)
            .write(mode == "mixed")
            .open(&file_path)
            .map_err(|e| format!("Failed to reopen benchmark file for read: {e}"))?;

        if cfg.direct_io {
            cache_bypass_active = enable_nocache(&f) || cache_bypass_active;
        }
        let file_len = f.metadata().map(|m| m.len()).unwrap_or(total_bytes);

        if mode == "sequential" {
            let tr0 = Instant::now();
            #[cfg(unix)]
            let (bytes_read, ops) = {
                use std::os::unix::fs::FileExt;
                use std::sync::atomic::AtomicU64;
                use std::sync::Arc;

                let chunk_bytes = (block_bytes * 4).clamp(1024 * 1024, 4 * 1024 * 1024);
                let f_arc = Arc::new(f);
                let num_workers = if file_len >= 64 * 1024 * 1024 { 4usize } else { 2usize };
                let total_chunks = ((file_len as usize) + chunk_bytes - 1) / chunk_bytes;
                let done_bytes = Arc::new(AtomicU64::new(0));
                let next_chunk = Arc::new(AtomicU64::new(0));
                let err_slot: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
                let lats: Arc<Mutex<Vec<f64>>> = Arc::new(Mutex::new(Vec::new()));

                let min_sustain = if effective_size_mb >= 1024 {
                    std::time::Duration::from_secs(2)
                } else {
                    std::time::Duration::ZERO
                };
                let mut handles = Vec::with_capacity(num_workers);
                for _ in 0..num_workers {
                    let f_c = Arc::clone(&f_arc);
                    let db_c = Arc::clone(&done_bytes);
                    let nc_c = Arc::clone(&next_chunk);
                    let es_c = Arc::clone(&err_slot);
                    let lt_c = Arc::clone(&lats);
                    let tl = target_label.clone();
                    let md = mode.clone();
                    handles.push(std::thread::spawn(move || {
                        let mut rbuf = vec![0u8; chunk_bytes];
                        let mut local_lats = Vec::with_capacity(128);
                        loop {
                            if BENCH_CANCEL.load(Ordering::Relaxed) {
                                break;
                            }
                            let raw_idx = nc_c.fetch_add(1, Ordering::Relaxed) as usize;
                            if raw_idx >= total_chunks && tr0.elapsed() >= min_sustain {
                                break;
                            }
                            let idx = raw_idx % total_chunks;
                            let off = (idx as u64) * (chunk_bytes as u64);
                            let rem = file_len.saturating_sub(off) as usize;
                            let n = rem.min(chunk_bytes);
                            if n == 0 {
                                break;
                            }
                            let op0 = Instant::now();
                            if let Err(e) = f_c.read_exact_at(&mut rbuf[..n], off) {
                                if let Ok(mut eg) = es_c.lock() {
                                    if eg.is_none() {
                                        *eg = Some(format!("Read error: {e}"));
                                    }
                                }
                                break;
                            }
                            if local_lats.len() < 512 {
                                local_lats.push(op0.elapsed().as_secs_f64() * 1000.0);
                            }
                            let cur = db_c.fetch_add(n as u64, Ordering::Relaxed) + n as u64;
                            if raw_idx % 4 == 0 || raw_idx + 1 == total_chunks {
                                let secs = tr0.elapsed().as_secs_f64().max(0.001);
                                let cur_r = (cur as f64 / (1024.0 * 1024.0)) / secs;
                                let byte_frac = (cur as f64 / file_len.max(1) as f64).min(1.0);
                                let time_frac = if min_sustain.is_zero() {
                                    1.0
                                } else {
                                    (secs / min_sustain.as_secs_f64()).min(1.0)
                                };
                                let pct = (50.0 + byte_frac.min(time_frac) * 50.0).min(100.0);
                                set_progress("reading", pct, write_mb_s, cur_r, &tl, &md);
                            }
                        }
                        if let Ok(mut lg) = lt_c.lock() {
                            lg.extend(local_lats);
                        }
                    }));
                }
                for h in handles {
                    let _ = h.join();
                }
                if let Ok(eg) = err_slot.lock() {
                    if let Some(err) = eg.as_ref() {
                        return Err(err.clone());
                    }
                }
                if let Ok(lg) = lats.lock() {
                    read_latencies_ms.extend(lg.iter().copied().take(2048));
                }
                let br = done_bytes.load(Ordering::Relaxed);
                let ops = (br / block_bytes.max(1) as u64).max(1) as usize;
                (br, ops)
            };
            #[cfg(not(unix))]
            let (bytes_read, ops) = {
                let mut bytes_read: u64 = 0;
                let mut ops: usize = 0;
                for i in 0..total_blocks {
                    if BENCH_CANCEL.load(Ordering::Relaxed) {
                        return Ok(());
                    }
                    let op0 = Instant::now();
                    let n = f.read(&mut buf).map_err(|e| format!("Read error: {e}"))?;
                    if n == 0 {
                        break;
                    }
                    let op_ms = op0.elapsed().as_secs_f64() * 1000.0;
                    if read_latencies_ms.len() < 2048 {
                        read_latencies_ms.push(op_ms);
                    }
                    bytes_read += n as u64;
                    ops += 1;
                    if i % 4 == 0 || i + 1 == total_blocks {
                        let secs = tr0.elapsed().as_secs_f64().max(0.001);
                        let cur_r = (bytes_read as f64 / (1024.0 * 1024.0)) / secs;
                        let pct = 50.0 + ((i + 1) as f64 / total_blocks as f64) * 50.0;
                        set_progress("reading", pct, write_mb_s, cur_r, &target_label, &mode);
                    }
                }
                (bytes_read, ops)
            };
            let secs = tr0.elapsed().as_secs_f64().max(0.001);
            read_mb_s = (bytes_read as f64 / (1024.0 * 1024.0)) / secs;
            read_iops = ops as f64 / secs;
        } else {
            let max_slot = (file_len / block_bytes as u64).max(1);
            let mut rng = XorShift64(0xD1B5_4A32_D192_ED03);
            let tr0 = Instant::now();
            let mut bytes_io: u64 = 0;
            let mut ops: usize = 0;
            for i in 0..random_ops {
                if BENCH_CANCEL.load(Ordering::Relaxed) {
                    return Ok(());
                }
                let slot = rng.next() % max_slot;
                let off = slot * block_bytes as u64;
                let do_write = mode == "mixed" && (i % 10) >= 7; // 70% read / 30% write
                let op0 = Instant::now();
                f.seek(SeekFrom::Start(off)).map_err(|e| format!("Seek error: {e}"))?;
                if do_write {
                    f.write_all(&buf).map_err(|e| format!("Mixed write error: {e}"))?;
                    bytes_io += block_bytes as u64;
                } else {
                    let n = f.read(&mut buf).map_err(|e| format!("Random read error: {e}"))?;
                    bytes_io += n as u64;
                }
                let op_ms = op0.elapsed().as_secs_f64() * 1000.0;
                read_latencies_ms.push(op_ms);
                ops += 1;
                if i % 32 == 0 || i + 1 == random_ops {
                    let secs = tr0.elapsed().as_secs_f64().max(0.001);
                    let cur_r = (bytes_io as f64 / (1024.0 * 1024.0)) / secs;
                    let pct = 50.0 + ((i + 1) as f64 / random_ops as f64) * 50.0;
                    set_progress("reading", pct, write_mb_s, cur_r, &target_label, &mode);
                }
            }
            let secs = tr0.elapsed().as_secs_f64().max(0.001);
            read_mb_s = (bytes_io as f64 / (1024.0 * 1024.0)) / secs;
            read_iops = ops as f64 / secs;
        }
        Ok(())
    })();

    let cancelled = BENCH_CANCEL.load(Ordering::Relaxed);
    BENCH_RUNNING.store(false, Ordering::SeqCst);

    if let Err(e) = read_res {
        set_progress("error", 50.0, write_mb_s, read_mb_s, &target_label, &mode);
        return DiskBenchResult {
            captured_at: Utc::now(),
            target_path: target_label,
            resolved_dir: resolved.display().to_string(),
            mode,
            size_mb: effective_size_mb,
            block_kb: cfg.block_kb,
            direct_io: cfg.direct_io,
            cache_bypass_active,
            write_mb_s,
            write_iops,
            write_latency_ms: write_lat_avg,
            elapsed_ms: t_start.elapsed().as_millis() as u64,
            grade: "—".into(),
            summary: e.clone(),
            error: Some(e),
            ..Default::default()
        };
    }

    if !read_latencies_ms.is_empty() {
        read_lat_avg = read_latencies_ms.iter().sum::<f64>() / read_latencies_ms.len() as f64;
    }
    let mut all_lats = write_latencies_ms;
    all_lats.extend_from_slice(&read_latencies_ms);
    all_lats.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let p95_latency_ms = if all_lats.is_empty() {
        0.0
    } else {
        all_lats[((all_lats.len() - 1) as f64 * 0.95).round() as usize]
    };

    let grade = grade_disk(&mode, write_mb_s, read_mb_s, read_iops).to_string();
    let formats = build_video_formats(write_mb_s, read_mb_s);
    let summary = if cancelled {
        "Benchmark cancelled (temp file cleaned up).".into()
    } else {
        format!(
            "{} {}KB ({} MB): Write {:.0} MB/s ({:.0} IOPS) · Read {:.0} MB/s ({:.0} IOPS) · p95 {:.2} ms · Grade {}",
            mode.to_uppercase(),
            cfg.block_kb,
            effective_size_mb,
            write_mb_s,
            write_iops,
            read_mb_s,
            read_iops,
            p95_latency_ms,
            grade
        )
    };

    set_progress(
        if cancelled { "cancelled" } else { "done" },
        100.0,
        write_mb_s,
        read_mb_s,
        &target_label,
        &mode,
    );

    DiskBenchResult {
        captured_at: Utc::now(),
        target_path: target_label,
        resolved_dir: resolved.display().to_string(),
        mode,
        size_mb: effective_size_mb,
        block_kb: cfg.block_kb,
        direct_io: cfg.direct_io,
        cache_bypass_active,
        write_mb_s,
        read_mb_s,
        write_iops,
        read_iops,
        write_latency_ms: write_lat_avg,
        read_latency_ms: read_lat_avg,
        p95_latency_ms,
        elapsed_ms: t_start.elapsed().as_millis() as u64,
        grade,
        summary,
        formats,
        cancelled,
        error: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_bench_sequential_and_random_work_and_cleanup() {
        let dir = std::env::temp_dir();
        let before: usize = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().starts_with(".ostatmenus_bench_"))
            .count();

        let seq = run_disk_bench(DiskBenchConfig {
            target_path: dir.display().to_string(),
            mode: "sequential".into(),
            size_mb: 16,
            block_kb: 1024,
            direct_io: true,
        });
        assert!(seq.error.is_none(), "seq error: {:?}", seq.error);
        assert!(seq.write_mb_s > 0.0);
        assert!(seq.read_mb_s > 0.0);
        assert_eq!(seq.formats.len(), 6);
        assert!(!seq.cancelled);

        let rnd = run_disk_bench(DiskBenchConfig {
            target_path: dir.display().to_string(),
            mode: "random".into(),
            size_mb: 16,
            block_kb: 4,
            direct_io: true,
        });
        assert!(rnd.error.is_none(), "rnd error: {:?}", rnd.error);
        assert!(rnd.write_iops > 0.0);
        assert!(rnd.read_iops > 0.0);
        assert!(rnd.p95_latency_ms >= 0.0);

        let after: usize = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().starts_with(".ostatmenus_bench_"))
            .count();
        assert_eq!(before, after, "Temp benchmark files must always be cleaned up!");
    }
}
