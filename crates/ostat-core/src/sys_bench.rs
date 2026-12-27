//! On-Demand Cross-Platform System Performance Benchmark Engine.
//!
//! Strictly zero idle overhead: only allocates buffers and runs compute kernels
//! when explicitly invoked by the user (`run_sys_benchmark`).
//!
//! Measures four core dimensions with deterministic, reproducible workloads:
//! 1. **CPU Single-Core**: SHA-256/ARX crypto, FP64 ray-vector math, LZ-hash & sort
//! 2. **CPU Multi-Core**: Barrier-synchronized parallel execution across all logical cores + scaling ratio
//! 3. **Memory**: STREAM-style Triad sequential bandwidth (GB/s) + pointer-chase random latency (ns)
//! 4. **GPU / FP32 Compute**: High-density FP32 FMA matrix-vector compute kernel (GFLOP/s),
//!    upgraded to native Metal Compute shaders on Apple mobile/spatial frontends.

use serde::{Deserialize, Serialize};
use std::hint::black_box;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Barrier, Mutex, OnceLock};
use std::thread;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SysBenchProgress {
    pub running: bool,
    pub cancelled: bool,
    pub phase: String,
    pub subtest: String,
    pub pct: f64,
    pub elapsed_secs: f64,
    pub single_core_score: Option<u32>,
    pub multi_core_score: Option<u32>,
    pub memory_score: Option<u32>,
    pub gpu_score: Option<u32>,
    pub memory_bandwidth_gb_s: Option<f64>,
    pub gpu_gflops: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SysBenchSubtest {
    pub category: String,
    pub name: String,
    pub score: u32,
    pub metric_value: f64,
    pub metric_unit: String,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SysBenchHistoryEntry {
    pub timestamp_utc: String,
    pub single_core_score: u32,
    pub multi_core_score: u32,
    pub memory_score: u32,
    pub gpu_score: u32,
    pub gpu_gflops: f64,
    pub composite_score: u32,
    pub grade: String,
    pub gpu_backend: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SysBenchResult {
    pub single_core_score: u32,
    pub multi_core_score: u32,
    pub scaling_ratio: f64,
    pub memory_score: u32,
    pub memory_bandwidth_gb_s: f64,
    pub memory_latency_ns: f64,
    pub gpu_score: u32,
    pub gpu_gflops: f64,
    pub gpu_backend: String,
    pub composite_score: u32,
    pub grade: String,
    pub logical_cores: usize,
    pub arch: String,
    pub os: String,
    pub elapsed_ms: u64,
    pub cancelled: bool,
    pub subtests: Vec<SysBenchSubtest>,
    #[serde(default)]
    pub previous_composite: Option<u32>,
    #[serde(default)]
    pub delta_pct: Option<f64>,
    #[serde(default)]
    pub history: Vec<SysBenchHistoryEntry>,
}

static SYS_BENCH_CANCEL: AtomicBool = AtomicBool::new(false);

fn progress_slot() -> &'static Mutex<SysBenchProgress> {
    static SLOT: OnceLock<Mutex<SysBenchProgress>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(SysBenchProgress::default()))
}

fn update_progress(f: impl FnOnce(&mut SysBenchProgress)) {
    if let Ok(mut g) = progress_slot().lock() {
        f(&mut g);
    }
}

pub fn get_sys_bench_progress() -> SysBenchProgress {
    progress_slot().lock().map(|g| g.clone()).unwrap_or_default()
}

pub fn cancel_sys_benchmark() {
    SYS_BENCH_CANCEL.store(true, Ordering::SeqCst);
    update_progress(|p| {
        p.cancelled = true;
    });
}

// ---------------------------------------------------------------------------
// Deterministic Compute Kernels
// ---------------------------------------------------------------------------

/// Kernel 1: ARX + SHA-256-style 32-bit integer crypto mixing (returns processed bytes).
fn run_crypto_kernel(iterations: usize, seed: u32) -> (u64, u32) {
    let mut s = [
        0x6a09_e667u32 ^ seed,
        0xbb67_ae85u32,
        0x3c6e_f372u32,
        0xa54f_f53au32,
        0x510e_527fu32,
        0x9b05_688cu32,
        0x1f83_d9abu32,
        0x5be0_cd19u32,
    ];
    let k: [u32; 8] = [
        0x428a_2f98, 0x7137_4491, 0xb5c0_fbcf, 0xe9b5_dba5,
        0x3956_c25b, 0x59f1_11f1, 0x923f_82a4, 0xab1c_5ed5,
    ];
    for iter in 0..iterations {
        let mut a = s[0];
        let mut b = s[1];
        let mut c = s[2];
        let mut d = s[3];
        let mut e = s[4];
        let mut f = s[5];
        let mut g = s[6];
        let mut h = s[7];
        for r in 0..32usize {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(k[r & 7])
                .wrapping_add((iter as u32).wrapping_mul(0x9e37_79b9).wrapping_add(r as u32));
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        s[0] = s[0].wrapping_add(a);
        s[1] = s[1].wrapping_add(b);
        s[2] = s[2].wrapping_add(c);
        s[3] = s[3].wrapping_add(d);
        s[4] = s[4].wrapping_add(e);
        s[5] = s[5].wrapping_add(f);
        s[6] = s[6].wrapping_add(g);
        s[7] = s[7].wrapping_add(h);
    }
    let checksum = s.iter().fold(0u32, |acc, &v| acc ^ v);
    (iterations as u64 * 64, black_box(checksum))
}

/// Kernel 2: FP64 Ray-Sphere intersection + 3D lighting dot products (returns ops count).
fn run_fp_ray_kernel(rays: usize, seed: f64) -> (u64, f64) {
    let spheres: [(f64, f64, f64, f64); 4] = [
        (0.0, 0.0, -4.0, 1.15),
        (-1.8, 0.6, -5.2, 0.95),
        (1.7, -0.4, -4.6, 1.05),
        (0.3, 1.5, -6.4, 1.40),
    ];
    let mut accum = 0.0f64;
    let inv_n = 1.0 / (rays.max(1) as f64);
    for i in 0..rays {
        let u = (i as f64) * inv_n * 2.0 - 1.0 + seed * 0.0001;
        let v = ((i.wrapping_mul(2654435761) & 0xFFFF) as f64) / 32768.0 - 1.0;
        let inv_len = 1.0 / (u * u + v * v + 1.0).sqrt();
        let dx = u * inv_len;
        let dy = v * inv_len;
        let dz = -inv_len;

        let mut min_t = 1e9f64;
        for &(cx, cy, cz, rad) in &spheres {
            let ocx = -cx;
            let ocy = -cy;
            let ocz = -cz;
            let b = ocx * dx + ocy * dy + ocz * dz;
            let c = ocx * ocx + ocy * ocy + ocz * ocz - rad * rad;
            let disc = b * b - c;
            if disc > 0.0 {
                let t = -b - disc.sqrt();
                if t > 0.001 && t < min_t {
                    min_t = t;
                }
            }
        }
        if min_t < 1e8 {
            let hx = dx * min_t;
            let hy = dy * min_t;
            let hz = dz * min_t + 4.0;
            let n_inv = 1.0 / (hx * hx + hy * hy + hz * hz + 1e-6).sqrt();
            let diffuse = (hx * 0.577 + hy * 0.577 + hz * 0.577) * n_inv;
            accum += diffuse.max(0.0);
        }
    }
    (rays as u64 * 4, black_box(accum))
}

/// Kernel 3: Branch-heavy dataset sort + rolling LZ hash-table match (returns items processed).
fn run_sort_lz_kernel(count: usize, seed: u64) -> (u64, u64) {
    let mut data = Vec::with_capacity(count);
    let mut x = 0x9e37_79b9_7f4a_7c15u64 ^ seed;
    for _ in 0..count {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        data.push(x);
    }
    data.sort_unstable();

    let mut table = [0u32; 4096];
    let mut hits = 0u64;
    for (idx, &val) in data.iter().enumerate() {
        let h = ((val.wrapping_mul(0x517c_c1b7_2722_0a95)) >> 52) as usize & 4095;
        let prev = table[h];
        if prev != 0 && (idx as u32).wrapping_sub(prev) < 2048 {
            hits += 1;
        }
        table[h] = idx as u32;
    }
    (count as u64, black_box(hits ^ data[count / 2]))
}

/// Kernel 4: STREAM-style Triad sequential memory bandwidth (`a[i] = b[i] + s * c[i]`).
fn run_memory_triad_kernel(elems: usize, passes: usize) -> (f64, u64) {
    let mut a = vec![0.0f64; elems];
    let b = vec![1.25f64; elems];
    let c = vec![2.75f64; elems];
    let s = 3.141592653589793f64;

    // Warm touch pages
    for i in (0..elems).step_by(512) {
        a[i] = b[i];
    }

    let t0 = Instant::now();
    for p in 0..passes {
        let scalar = s + (p as f64) * 0.001;
        for i in 0..elems {
            a[i] = b[i] + scalar * c[i];
        }
        black_box(a[elems - 1]);
    }
    let dt = t0.elapsed().as_secs_f64().max(1e-6);
    // 3 arrays touched (read b, read c, write a) * 8 bytes/f64
    let bytes = (elems as f64) * 3.0 * 8.0 * (passes as f64);
    let gb_s = bytes / (dt * 1_000_000_000.0);
    (gb_s, t0.elapsed().as_millis() as u64)
}

/// Kernel 5: Sattolo random single-cycle pointer chase (measures true random memory latency in ns).
fn run_memory_latency_kernel(nodes: usize, hops: usize) -> (f64, u64) {
    let mut next: Vec<u32> = (0..nodes as u32).collect();
    let mut rng = 0x243f_6a88_85a3_08d3u64;
    for i in (1..nodes).rev() {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let j = (rng as usize) % i;
        next.swap(i, j);
    }

    let t0 = Instant::now();
    let mut idx = 0usize;
    for _ in 0..hops {
        idx = next[idx] as usize;
    }
    black_box(idx);
    let elapsed = t0.elapsed();
    let ns_per_hop = (elapsed.as_secs_f64() * 1e9) / (hops as f64);
    (ns_per_hop, elapsed.as_millis() as u64)
}

/// Kernel 6: Parallel FP32 FMA shader/compute workload (universal GFLOP/s fallback;
/// Apple mobile/spatial UI augments with native Metal Compute shaders).
fn run_fp32_compute_kernel(threads: usize, blocks_per_thread: usize) -> (f64, u64) {
    let n_threads = threads.max(1);
    let barrier = Arc::new(Barrier::new(n_threads));
    let t0_shared = Arc::new(Mutex::new(None::<Instant>));
    let mut handles = Vec::with_capacity(n_threads);

    for tid in 0..n_threads {
        let bar = Arc::clone(&barrier);
        let t0s = Arc::clone(&t0_shared);
        handles.push(thread::spawn(move || {
            let mut v0 = [1.001f32 + tid as f32 * 0.01; 8];
            let mut v1 = [0.997f32; 8];
            let c0 = 1.000_013f32;
            let c1 = -0.000_007f32;
            bar.wait();
            if tid == 0 {
                if let Ok(mut g) = t0s.lock() {
                    *g = Some(Instant::now());
                }
            }
            // 16 FMA ops * 2 FLOPs = 32 FLOPs per inner step * 64 steps = 2048 FLOPs per block
            for _ in 0..blocks_per_thread {
                for _ in 0..64 {
                    for k in 0..8 {
                        v0[k] = v0[k].mul_add(c0, v1[k]);
                        v1[k] = v1[k].mul_add(c1, v0[k]);
                    }
                }
            }
            black_box(v0[0] + v1[7])
        }));
    }

    for h in handles {
        let _ = h.join();
    }
    let dt = t0_shared
        .lock()
        .ok()
        .and_then(|g| *g)
        .map(|s| s.elapsed().as_secs_f64())
        .unwrap_or(0.05)
        .max(1e-6);

    let total_flops = (n_threads as f64) * (blocks_per_thread as f64) * 2048.0;
    let gflops = total_flops / (dt * 1_000_000_000.0);
    (gflops, (dt * 1000.0) as u64)
}

/// Native macOS Metal GPU Compute Shader benchmark (zero external crates via Metal.framework FFI).
/// Dispatches 1,048,576 GPU threads x 1,024 FP32 FMA iterations x 8 passes (137.4 GFLOPs) directly on Apple GPU.
/// Cleanly returns `None` on headless VMs without a Metal GPU so caller falls back to FP32 SIMD compute.
#[cfg(target_os = "macos")]
fn run_macos_metal_gpu_compute() -> Option<(f64, u64, String)> {
    use std::ffi::{c_char, c_void, CStr, CString};

    type Id = *mut c_void;
    type Sel = *const c_void;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MTLSize {
        width: usize,
        height: usize,
        depth: usize,
    }

    #[link(name = "Metal", kind = "framework")]
    extern "C" {
        fn MTLCreateSystemDefaultDevice() -> Id;
    }

    #[link(name = "Foundation", kind = "framework")]
    extern "C" {}

    extern "C" {
        fn objc_getClass(name: *const c_char) -> Id;
        fn sel_registerName(name: *const c_char) -> Sel;
        fn objc_msgSend();
        fn objc_autoreleasePoolPush() -> *mut c_void;
        fn objc_autoreleasePoolPop(pool: *mut c_void);
    }

    unsafe fn sel(name: &str) -> Sel {
        let c = CString::new(name).unwrap();
        sel_registerName(c.as_ptr())
    }

    unsafe fn ns_string(s: &str) -> Id {
        let cls = objc_getClass(b"NSString\0".as_ptr() as *const c_char);
        let c = CString::new(s).unwrap();
        let f: extern "C" fn(Id, Sel, *const c_char) -> Id = std::mem::transmute(objc_msgSend as *const ());
        f(cls, sel("stringWithUTF8String:"), c.as_ptr())
    }

    unsafe {
        let pool = objc_autoreleasePoolPush();
        struct PoolGuard(*mut c_void);
        impl Drop for PoolGuard {
            fn drop(&mut self) {
                unsafe { objc_autoreleasePoolPop(self.0) };
            }
        }
        let _guard = PoolGuard(pool);

        let device = MTLCreateSystemDefaultDevice();
        if device.is_null() {
            return None;
        }

        let msg_id: extern "C" fn(Id, Sel) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let msg_void: extern "C" fn(Id, Sel) = std::mem::transmute(objc_msgSend as *const ());
        let msg_usize: extern "C" fn(Id, Sel) -> usize = std::mem::transmute(objc_msgSend as *const ());
        let msg_utf8: extern "C" fn(Id, Sel) -> *const c_char = std::mem::transmute(objc_msgSend as *const ());

        let name_ns = msg_id(device, sel("name"));
        let gpu_name = if !name_ns.is_null() {
            let p = msg_utf8(name_ns, sel("UTF8String"));
            if !p.is_null() {
                CStr::from_ptr(p).to_string_lossy().into_owned()
            } else {
                "Apple GPU".into()
            }
        } else {
            "Apple GPU".into()
        };

        let queue = msg_id(device, sel("newCommandQueue"));
        if queue.is_null() {
            return None;
        }

        let shader_src = ns_string(
            "#include <metal_stdlib>\n\
             using namespace metal;\n\
             kernel void ostat_fma_bench(device float4 *out [[buffer(0)]], uint id [[thread_position_in_grid]]) {\n\
                 float4 a = float4(1.0001f + float(id & 255) * 0.0001f, 0.9997f, 1.0003f, 0.9993f);\n\
                 float4 b = float4(0.9999f, 1.0002f, 0.9998f, 1.0001f);\n\
                 float4 c = float4(1.00001f, -0.00001f, 1.00002f, -0.00002f);\n\
                 for (int i = 0; i < 1024; i++) {\n\
                     a = fma(a, b, c);\n\
                     b = fma(b, c, a);\n\
                 }\n\
                 out[id] = a + b;\n\
             }\n",
        );

        let mut err: Id = std::ptr::null_mut();
        let new_lib: extern "C" fn(Id, Sel, Id, Id, *mut Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let library = new_lib(device, sel("newLibraryWithSource:options:error:"), shader_src, std::ptr::null_mut(), &mut err);
        if library.is_null() {
            return None;
        }

        let new_fn: extern "C" fn(Id, Sel, Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let fn_name = ns_string("ostat_fma_bench");
        let func = new_fn(library, sel("newFunctionWithName:"), fn_name);
        if func.is_null() {
            return None;
        }

        let new_pipe: extern "C" fn(Id, Sel, Id, *mut Id) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let pipeline = new_pipe(device, sel("newComputePipelineStateWithFunction:error:"), func, &mut err);
        if pipeline.is_null() {
            return None;
        }

        let threads: usize = 1_048_576;
        let buf_len: usize = threads * 16; // float4 = 16 bytes
        let new_buf: extern "C" fn(Id, Sel, usize, usize) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let out_buf = new_buf(device, sel("newBufferWithLength:options:"), buf_len, 0);
        if out_buf.is_null() {
            return None;
        }

        let max_tg = msg_usize(pipeline, sel("maxTotalThreadsPerThreadgroup")).clamp(32, 256);
        let grid_size = MTLSize { width: threads, height: 1, depth: 1 };
        let tg_size = MTLSize { width: max_tg, height: 1, depth: 1 };

        let set_pipe: extern "C" fn(Id, Sel, Id) = std::mem::transmute(objc_msgSend as *const ());
        let set_buf: extern "C" fn(Id, Sel, Id, usize, usize) = std::mem::transmute(objc_msgSend as *const ());
        let dispatch: extern "C" fn(Id, Sel, MTLSize, MTLSize) = std::mem::transmute(objc_msgSend as *const ());

        let run_pass = |q: Id| -> bool {
            let cb = msg_id(q, sel("commandBuffer"));
            if cb.is_null() { return false; }
            let enc = msg_id(cb, sel("computeCommandEncoder"));
            if enc.is_null() { return false; }
            set_pipe(enc, sel("setComputePipelineState:"), pipeline);
            set_buf(enc, sel("setBuffer:offset:atIndex:"), out_buf, 0, 0);
            dispatch(enc, sel("dispatchThreads:threadsPerThreadgroup:"), grid_size, tg_size);
            msg_void(enc, sel("endEncoding"));
            msg_void(cb, sel("commit"));
            msg_void(cb, sel("waitUntilCompleted"));
            true
        };

        // Warm-up pass
        if !run_pass(queue) {
            return None;
        }

        // Timed 48-pass GPU compute run (48 * 1,048,576 * 1024 * 16 FLOPs = 824.6 GFLOPs)
        let passes = 48usize;
        let t0 = Instant::now();
        for _ in 0..passes {
            if !run_pass(queue) {
                return None;
            }
        }
        let dt = t0.elapsed().as_secs_f64().max(1e-5);
        let total_flops = (passes as f64) * (threads as f64) * 1024.0 * 16.0;
        let gflops = total_flops / (dt * 1_000_000_000.0);

        // Release owned objects created via `new*`
        let release: extern "C" fn(Id, Sel) = std::mem::transmute(objc_msgSend as *const ());
        let sel_rel = sel("release");
        release(out_buf, sel_rel);
        release(pipeline, sel_rel);
        release(func, sel_rel);
        release(library, sel_rel);
        release(queue, sel_rel);
        release(device, sel_rel);

        Some((gflops, (dt * 1000.0) as u64, format!("Metal Compute ({gpu_name})")))
    }
}

fn bench_history_path() -> Option<std::path::PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(std::path::PathBuf::from(home).join(".config").join("ostatmenus").join("bench_history.json"))
}

pub fn load_sys_bench_history() -> Vec<SysBenchHistoryEntry> {
    let Some(path) = bench_history_path() else { return Vec::new(); };
    let Ok(txt) = std::fs::read_to_string(path) else { return Vec::new(); };
    serde_json::from_str(&txt).unwrap_or_default()
}

fn record_sys_bench_history(entry: SysBenchHistoryEntry) -> (Option<u32>, Option<f64>, Vec<SysBenchHistoryEntry>) {
    let mut hist = load_sys_bench_history();
    let prev_comp = hist.first().map(|e| e.composite_score);
    let delta_pct = prev_comp.and_then(|p| {
        if p > 0 {
            Some((((entry.composite_score as f64 - p as f64) / p as f64) * 1000.0).round() / 10.0)
        } else {
            None
        }
    });
    hist.insert(0, entry);
    hist.truncate(12);
    if let Some(path) = bench_history_path() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&hist) {
            let _ = std::fs::write(path, json);
        }
    }
    (prev_comp, delta_pct, hist)
}

fn geo_mean(scores: &[u32]) -> u32 {
    if scores.is_empty() {
        return 0;
    }
    let sum_ln: f64 = scores.iter().map(|&s| (s.max(1) as f64).ln()).sum();
    (sum_ln / scores.len() as f64).exp().round() as u32
}

fn compute_grade(composite: u32) -> &'static str {
    if composite >= 6500 {
        "S+"
    } else if composite >= 4200 {
        "S"
    } else if composite >= 2800 {
        "A+"
    } else if composite >= 1800 {
        "A"
    } else if composite >= 1100 {
        "B"
    } else {
        "C"
    }
}

/// Runs the full on-demand System Performance Benchmark synchronously (call from a background thread).
pub fn run_sys_benchmark() -> SysBenchResult {
    SYS_BENCH_CANCEL.store(false, Ordering::SeqCst);
    let t_all = Instant::now();
    let cores = thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);

    let is_mobile = cfg!(any(target_os = "ios", target_os = "android", target_os = "watchos", target_os = "tvos", target_os = "visionos"));
    let crypto_iters = if is_mobile { 1_200_000 } else { 3_600_000 };
    let ray_count = if is_mobile { 4_500_000 } else { 14_000_000 };
    let sort_count = if is_mobile { 550_000 } else { 1_800_000 };
    let mem_elems = if is_mobile { 1_048_576 } else { 4_194_304 }; // 24 MB vs 96 MB across 3 f64 arrays (busts L2/SLC!)
    let mem_passes = if is_mobile { 24 } else { 48 };
    let lat_nodes = if is_mobile { 1_048_576 } else { 8_388_608 }; // 4 MB vs 32 MB
    let lat_hops = if is_mobile { 3_000_000 } else { 8_000_000 };
    let gpu_blocks = if is_mobile { 600_000 } else { 2_200_000 };

    // Calibrated reference baselines (1000 pts = baseline reference core / DRAM / compute unit)
    const REF_CRYPTO_MBS: f64 = 240.0;
    const REF_RAY_MOPS: f64 = 220.0;
    const REF_SORT_MS: f64 = 22.0;
    const REF_MEM_GBS: f64 = 24.0;
    const REF_MEM_NS: f64 = 65.0;
    const REF_GPU_GFLOPS: f64 = 50.0;

    let mut subtests: Vec<SysBenchSubtest> = Vec::with_capacity(9);

    update_progress(|p| {
        *p = SysBenchProgress {
            running: true,
            cancelled: false,
            phase: "single_cpu".into(),
            subtest: "Single-Core · SHA-256 & ARX Crypto".into(),
            pct: 4.0,
            elapsed_secs: 0.0,
            ..Default::default()
        };
    });

    // -----------------------------------------------------------------------
    // Phase 1: CPU Single-Core
    // -----------------------------------------------------------------------
    let mut single_scores = Vec::new();
    if !SYS_BENCH_CANCEL.load(Ordering::Relaxed) {
        let t0 = Instant::now();
        let (bytes, _) = run_crypto_kernel(crypto_iters, 0x11);
        let dt = t0.elapsed().as_secs_f64().max(1e-5);
        let mb_s = (bytes as f64) / (dt * 1_000_000.0);
        let score = ((mb_s / REF_CRYPTO_MBS) * 1000.0).round().clamp(50.0, 50000.0) as u32;
        single_scores.push(score);
        subtests.push(SysBenchSubtest {
            category: "CPU Single".into(),
            name: "SHA-256 & ARX Crypto".into(),
            score,
            metric_value: (mb_s * 10.0).round() / 10.0,
            metric_unit: "MB/s".into(),
            elapsed_ms: t0.elapsed().as_millis() as u64,
        });
    }

    update_progress(|p| {
        p.subtest = "Single-Core · FP64 Ray & Vector Math".into();
        p.pct = 14.0;
        p.elapsed_secs = t_all.elapsed().as_secs_f64();
    });
    if !SYS_BENCH_CANCEL.load(Ordering::Relaxed) {
        let t0 = Instant::now();
        let (ops, _) = run_fp_ray_kernel(ray_count, 1.0);
        let dt = t0.elapsed().as_secs_f64().max(1e-5);
        let mops = (ops as f64) / (dt * 1_000_000.0);
        let score = ((mops / REF_RAY_MOPS) * 1000.0).round().clamp(50.0, 50000.0) as u32;
        single_scores.push(score);
        subtests.push(SysBenchSubtest {
            category: "CPU Single".into(),
            name: "FP64 Ray & Vector Math".into(),
            score,
            metric_value: (mops * 10.0).round() / 10.0,
            metric_unit: "MOPS".into(),
            elapsed_ms: t0.elapsed().as_millis() as u64,
        });
    }

    update_progress(|p| {
        p.subtest = "Single-Core · LZ Hash & Sort".into();
        p.pct = 24.0;
        p.elapsed_secs = t_all.elapsed().as_secs_f64();
    });
    if !SYS_BENCH_CANCEL.load(Ordering::Relaxed) {
        let t0 = Instant::now();
        let (items, _) = run_sort_lz_kernel(sort_count, 0x42);
        let dt = t0.elapsed().as_secs_f64().max(1e-5);
        let mitems = (items as f64) / (dt * 1_000_000.0);
        let score = ((mitems / REF_SORT_MS) * 1000.0).round().clamp(50.0, 50000.0) as u32;
        single_scores.push(score);
        subtests.push(SysBenchSubtest {
            category: "CPU Single".into(),
            name: "LZ Hash & Branch Sort".into(),
            score,
            metric_value: (mitems * 100.0).round() / 100.0,
            metric_unit: "M/s".into(),
            elapsed_ms: t_all.elapsed().as_millis() as u64,
        });
    }

    let single_core_score = geo_mean(&single_scores);
    update_progress(|p| {
        p.single_core_score = Some(single_core_score);
        p.phase = "multi_cpu".into();
        p.subtest = format!("Multi-Core ({cores}T) · Parallel Crypto");
        p.pct = 34.0;
        p.elapsed_secs = t_all.elapsed().as_secs_f64();
    });

    // -----------------------------------------------------------------------
    // Phase 2: CPU Multi-Core (Barrier-synchronized across all logical cores)
    // -----------------------------------------------------------------------
    let mut multi_scores = Vec::new();
    if !SYS_BENCH_CANCEL.load(Ordering::Relaxed) {
        let bar = Arc::new(Barrier::new(cores));
        let t0 = Instant::now();
        let mut hs = Vec::with_capacity(cores);
        for tid in 0..cores {
            let b = Arc::clone(&bar);
            hs.push(thread::spawn(move || {
                b.wait();
                run_crypto_kernel(crypto_iters, tid as u32 + 1).0
            }));
        }
        let total_bytes: u64 = hs.into_iter().filter_map(|h| h.join().ok()).sum();
        let dt = t0.elapsed().as_secs_f64().max(1e-5);
        let mb_s = (total_bytes as f64) / (dt * 1_000_000.0);
        let score = ((mb_s / REF_CRYPTO_MBS) * 1000.0).round().clamp(50.0, 500000.0) as u32;
        multi_scores.push(score);
        subtests.push(SysBenchSubtest {
            category: "CPU Multi".into(),
            name: format!("Parallel Crypto ({cores}T)"),
            score,
            metric_value: (mb_s * 10.0).round() / 10.0,
            metric_unit: "MB/s".into(),
            elapsed_ms: t0.elapsed().as_millis() as u64,
        });
    }

    update_progress(|p| {
        p.subtest = format!("Multi-Core ({cores}T) · Parallel FP64 Ray Math");
        p.pct = 48.0;
        p.elapsed_secs = t_all.elapsed().as_secs_f64();
    });
    if !SYS_BENCH_CANCEL.load(Ordering::Relaxed) {
        let bar = Arc::new(Barrier::new(cores));
        let t0 = Instant::now();
        let mut hs = Vec::with_capacity(cores);
        for tid in 0..cores {
            let b = Arc::clone(&bar);
            hs.push(thread::spawn(move || {
                b.wait();
                run_fp_ray_kernel(ray_count, tid as f64 + 1.0).0
            }));
        }
        let total_ops: u64 = hs.into_iter().filter_map(|h| h.join().ok()).sum();
        let dt = t0.elapsed().as_secs_f64().max(1e-5);
        let mops = (total_ops as f64) / (dt * 1_000_000.0);
        let score = ((mops / REF_RAY_MOPS) * 1000.0).round().clamp(50.0, 500000.0) as u32;
        multi_scores.push(score);
        subtests.push(SysBenchSubtest {
            category: "CPU Multi".into(),
            name: format!("Parallel Ray Math ({cores}T)"),
            score,
            metric_value: (mops * 10.0).round() / 10.0,
            metric_unit: "MOPS".into(),
            elapsed_ms: t0.elapsed().as_millis() as u64,
        });
    }

    update_progress(|p| {
        p.subtest = format!("Multi-Core ({cores}T) · Parallel LZ & Sort");
        p.pct = 60.0;
        p.elapsed_secs = t_all.elapsed().as_secs_f64();
    });
    if !SYS_BENCH_CANCEL.load(Ordering::Relaxed) {
        let bar = Arc::new(Barrier::new(cores));
        let t0 = Instant::now();
        let mut hs = Vec::with_capacity(cores);
        for tid in 0..cores {
            let b = Arc::clone(&bar);
            hs.push(thread::spawn(move || {
                b.wait();
                run_sort_lz_kernel(sort_count, tid as u64 + 7).0
            }));
        }
        let total_items: u64 = hs.into_iter().filter_map(|h| h.join().ok()).sum();
        let dt = t0.elapsed().as_secs_f64().max(1e-5);
        let mitems = (total_items as f64) / (dt * 1_000_000.0);
        let score = ((mitems / REF_SORT_MS) * 1000.0).round().clamp(50.0, 500000.0) as u32;
        multi_scores.push(score);
        subtests.push(SysBenchSubtest {
            category: "CPU Multi".into(),
            name: format!("Parallel LZ & Sort ({cores}T)"),
            score,
            metric_value: (mitems * 100.0).round() / 100.0,
            metric_unit: "M/s".into(),
            elapsed_ms: t0.elapsed().as_millis() as u64,
        });
    }

    let multi_core_score = geo_mean(&multi_scores);
    let scaling_ratio = if single_core_score > 0 {
        ((multi_core_score as f64 / single_core_score as f64) * 100.0).round() / 100.0
    } else {
        1.0
    };

    update_progress(|p| {
        p.multi_core_score = Some(multi_core_score);
        p.phase = "memory".into();
        p.subtest = "Memory · STREAM Triad Bandwidth".into();
        p.pct = 72.0;
        p.elapsed_secs = t_all.elapsed().as_secs_f64();
    });

    // -----------------------------------------------------------------------
    // Phase 3: Memory Bandwidth & Random Latency
    // -----------------------------------------------------------------------
    let mut mem_bw_gb_s = 0.0;
    let mut mem_lat_ns = 0.0;
    let mut mem_scores = Vec::new();
    if !SYS_BENCH_CANCEL.load(Ordering::Relaxed) {
        let (gb_s, ms) = run_memory_triad_kernel(mem_elems, mem_passes);
        mem_bw_gb_s = (gb_s * 10.0).round() / 10.0;
        let score = ((gb_s / REF_MEM_GBS) * 1000.0).round().clamp(50.0, 100000.0) as u32;
        mem_scores.push(score);
        subtests.push(SysBenchSubtest {
            category: "Memory".into(),
            name: "STREAM Triad Bandwidth".into(),
            score,
            metric_value: mem_bw_gb_s,
            metric_unit: "GB/s".into(),
            elapsed_ms: ms,
        });
    }

    update_progress(|p| {
        p.memory_bandwidth_gb_s = Some(mem_bw_gb_s);
        p.subtest = "Memory · Random Pointer-Chase Latency".into();
        p.pct = 82.0;
        p.elapsed_secs = t_all.elapsed().as_secs_f64();
    });
    if !SYS_BENCH_CANCEL.load(Ordering::Relaxed) {
        let (ns, ms) = run_memory_latency_kernel(lat_nodes, lat_hops);
        mem_lat_ns = (ns * 10.0).round() / 10.0;
        // Lower latency = higher score
        let score = ((REF_MEM_NS / ns.max(1.0)) * 1000.0).round().clamp(50.0, 100000.0) as u32;
        mem_scores.push(score);
        subtests.push(SysBenchSubtest {
            category: "Memory".into(),
            name: "Random Pointer Latency".into(),
            score,
            metric_value: mem_lat_ns,
            metric_unit: "ns".into(),
            elapsed_ms: ms,
        });
    }
    let memory_score = geo_mean(&mem_scores);

    update_progress(|p| {
        p.memory_score = Some(memory_score);
        p.phase = "gpu".into();
        p.subtest = "GPU / Compute · FP32 FMA Shader Kernel".into();
        p.pct = 90.0;
        p.elapsed_secs = t_all.elapsed().as_secs_f64();
    });

    // -----------------------------------------------------------------------
    // Phase 4: GPU Compute (Native Metal GPU on macOS, FP32 SIMD fallback elsewhere)
    // -----------------------------------------------------------------------
    let mut gpu_gflops = 0.0;
    let mut gpu_score = 0u32;
    let mut gpu_backend = format!("FP32 SIMD Compute ({cores}T)");
    if !SYS_BENCH_CANCEL.load(Ordering::Relaxed) {
        #[cfg(target_os = "macos")]
        let metal_opt = run_macos_metal_gpu_compute();
        #[cfg(not(target_os = "macos"))]
        let metal_opt: Option<(f64, u64, String)> = None;

        if let Some((gf, ms, backend)) = metal_opt {
            gpu_gflops = (gf * 10.0).round() / 10.0;
            gpu_score = ((gf / REF_GPU_GFLOPS) * 1000.0).round().clamp(50.0, 500000.0) as u32;
            gpu_backend = backend;
            subtests.push(SysBenchSubtest {
                category: "GPU Compute".into(),
                name: "Metal FP32 FMA Shader".into(),
                score: gpu_score,
                metric_value: gpu_gflops,
                metric_unit: "GFLOP/s".into(),
                elapsed_ms: ms,
            });
        } else {
            let (gf, ms) = run_fp32_compute_kernel(cores, gpu_blocks);
            gpu_gflops = (gf * 10.0).round() / 10.0;
            gpu_score = ((gf / REF_GPU_GFLOPS) * 1000.0).round().clamp(50.0, 500000.0) as u32;
            subtests.push(SysBenchSubtest {
                category: "GPU Compute".into(),
                name: "FP32 FMA Compute Kernel".into(),
                score: gpu_score,
                metric_value: gpu_gflops,
                metric_unit: "GFLOP/s".into(),
                elapsed_ms: ms,
            });
        }
    }

    let cancelled = SYS_BENCH_CANCEL.load(Ordering::Relaxed);
    let composite = geo_mean(&[
        single_core_score.max(1),
        multi_core_score.max(1),
        memory_score.max(1),
        gpu_score.max(1),
    ]);
    let grade = compute_grade(composite).to_string();

    let (previous_composite, delta_pct, history) = if !cancelled {
        record_sys_bench_history(SysBenchHistoryEntry {
            timestamp_utc: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            single_core_score,
            multi_core_score,
            memory_score,
            gpu_score,
            gpu_gflops,
            composite_score: composite,
            grade: grade.clone(),
            gpu_backend: gpu_backend.clone(),
        })
    } else {
        (None, None, load_sys_bench_history())
    };

    update_progress(|p| {
        p.running = false;
        p.cancelled = cancelled;
        p.phase = if cancelled { "cancelled" } else { "done" }.into();
        p.subtest = if cancelled { "Cancelled" } else { "Completed" }.into();
        p.pct = if cancelled { p.pct } else { 100.0 };
        p.elapsed_secs = t_all.elapsed().as_secs_f64();
        p.gpu_score = Some(gpu_score);
        p.gpu_gflops = Some(gpu_gflops);
    });

    SysBenchResult {
        single_core_score,
        multi_core_score,
        scaling_ratio,
        memory_score,
        memory_bandwidth_gb_s: mem_bw_gb_s,
        memory_latency_ns: mem_lat_ns,
        gpu_score,
        gpu_gflops,
        gpu_backend,
        composite_score: composite,
        grade,
        logical_cores: cores,
        arch: std::env::consts::ARCH.into(),
        os: std::env::consts::OS.into(),
        elapsed_ms: t_all.elapsed().as_millis() as u64,
        cancelled,
        subtests,
        previous_composite,
        delta_pct,
        history,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kernels_produce_nonzero_deterministic_metrics() {
        let (b, c1) = run_crypto_kernel(2000, 1);
        let (_, c2) = run_crypto_kernel(2000, 1);
        assert_eq!(c1, c2);
        assert_eq!(b, 2000 * 64);

        let (ops, r1) = run_fp_ray_kernel(2000, 1.0);
        let (_, r2) = run_fp_ray_kernel(2000, 1.0);
        assert_eq!(ops, 8000);
        assert!((r1 - r2).abs() < 1e-9);

        let (items, h1) = run_sort_lz_kernel(4096, 42);
        let (_, h2) = run_sort_lz_kernel(4096, 42);
        assert_eq!(items, 4096);
        assert_eq!(h1, h2);

        let (gb_s, _) = run_memory_triad_kernel(32_768, 4);
        assert!(gb_s > 0.0);

        let (ns, _) = run_memory_latency_kernel(16_384, 50_000);
        assert!(ns > 0.0);

        let (gf, _) = run_fp32_compute_kernel(2, 2000);
        assert!(gf > 0.0);
    }
}
