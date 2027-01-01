//! Gross Storage Breakdown & On-Demand Squarified Storage Treemap.
//!
//! - `sample_storage_breakdown()` provides a fast, cached (60s) gross breakdown of disk space
//!   into System, Apps, Documents, Media, Developer, Caches, Other, and Free.
//! - `scan_space_map(root)` is STRICTLY ON-DEMAND — never runs in background ticks — and computes
//!   a Bruls–Huizing–van Wijk squarified treemap (`0..1 × 0..1` normalized rects) plus largest items.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StorageCategory {
    pub id: String,
    pub label: String,
    pub bytes: u64,
    pub pct: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StorageBreakdown {
    pub volume_name: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub free_bytes: u64,
    pub categories: Vec<StorageCategory>,
    pub estimated: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TreemapRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub name: String,
    pub path: String,
    pub bytes: u64,
    pub pct: f64,
    pub category: String,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SpaceItem {
    pub name: String,
    pub path: String,
    pub bytes: u64,
    pub pct: f64,
    pub category: String,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SpaceMapSnapshot {
    pub captured_at: DateTime<Utc>,
    pub root_path: String,
    pub scan_ms: u64,
    pub total_bytes: u64,
    pub total_files: usize,
    pub total_dirs: usize,
    pub truncated: bool,
    pub breakdown: StorageBreakdown,
    pub categories: Vec<StorageCategory>,
    pub rects: Vec<TreemapRect>,
    pub largest_items: Vec<SpaceItem>,
}

static BREAKDOWN_CACHE: OnceLock<Mutex<(Instant, StorageBreakdown)>> = OnceLock::new();

/// Fast gross storage breakdown (cached for 60s so background UI refreshes cost ~0% CPU).
pub fn sample_storage_breakdown() -> StorageBreakdown {
    let cache = BREAKDOWN_CACHE.get_or_init(|| {
        Mutex::new((
            Instant::now() - Duration::from_secs(120),
            StorageBreakdown::default(),
        ))
    });
    if let Ok(guard) = cache.lock() {
        if guard.0.elapsed() < Duration::from_secs(60) && guard.1.total_bytes > 0 {
            return guard.1.clone();
        }
    }
    let fresh = compute_gross_breakdown();
    if let Ok(mut guard) = cache.lock() {
        *guard = (Instant::now(), fresh.clone());
    }
    fresh
}

/// Non-blocking stale-while-revalidate variant for desktop UI rendering (0 ms on main thread).
pub fn sample_storage_breakdown_nonblocking() -> StorageBreakdown {
    use std::sync::atomic::{AtomicBool, Ordering};
    static REFRESHING: AtomicBool = AtomicBool::new(false);

    let cache = BREAKDOWN_CACHE.get_or_init(|| {
        Mutex::new((
            Instant::now() - Duration::from_secs(120),
            StorageBreakdown::default(),
        ))
    });
    let (stale, cached) = if let Ok(guard) = cache.lock() {
        (
            guard.0.elapsed() >= Duration::from_secs(60) || guard.1.total_bytes == 0,
            guard.1.clone(),
        )
    } else {
        (false, StorageBreakdown::default())
    };
    if stale && !REFRESHING.swap(true, Ordering::AcqRel) {
        std::thread::spawn(move || {
            let fresh = compute_gross_breakdown();
            if let Ok(mut guard) = cache.lock() {
                *guard = (Instant::now(), fresh);
            }
            REFRESHING.store(false, Ordering::Release);
        });
    }
    cached
}

/// Strictly ON-DEMAND deep space map scan with Squarified Treemap layout.
pub fn scan_space_map(root_override: Option<&str>) -> SpaceMapSnapshot {
    let t0 = Instant::now();
    let root = resolve_scan_root(root_override);
    let breakdown = compute_gross_breakdown();

    // Time-bounded iterative walk (up to 1.4s or 85,000 entries) so even huge home folders
    // finish crisply and never hang the UI.
    let deadline = Instant::now() + Duration::from_millis(1400);
    let max_entries: usize = 85_000;
    let mut total_files: usize = 0;
    let mut total_dirs: usize = 0;
    let mut truncated = false;

    // Collect immediate children of `root` as top-level buckets + notable large individual files
    let mut top_buckets: BTreeMap<String, (PathBuf, u64, bool, String)> = BTreeMap::new();
    let mut cat_totals: BTreeMap<String, u64> = BTreeMap::new();
    let mut large_files: Vec<(String, String, u64, String)> = Vec::new();
    let mut total_bytes: u64 = 0;

    // Seed per-top-folder queues so round-robin traversal scans EVERY top-level folder fairly
    // (never lets a single huge dotfolder like `.hermes` or `node_modules` starve `dev/`/`Documents/`/`Library/`!).
    let mut queues: Vec<(String, std::collections::VecDeque<(PathBuf, Option<String>, usize)>)> = Vec::new();
    let mut top_entries: Vec<(String, PathBuf)> = Vec::new();
    if let Ok(rd) = fs::read_dir(&root) {
        for ent in rd.flatten() {
            let p = ent.path();
            let name = ent.file_name().to_string_lossy().to_string();
            if should_skip_dir(&p, &name) {
                continue;
            }
            top_entries.push((name, p));
        }
    }
    // Sort non-hidden user folders first, then dotfiles
    top_entries.sort_by(|a, b| a.0.starts_with('.').cmp(&b.0.starts_with('.')).then_with(|| a.0.cmp(&b.0)));

    for (name, p) in top_entries {
        if let Ok(meta) = fs::symlink_metadata(&p) {
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                total_dirs += 1;
                let cat = categorize_path(&p, true);
                top_buckets.insert(name.clone(), (p.clone(), 0, true, cat));
                let mut q = std::collections::VecDeque::new();
                q.push_back((p, Some(name.clone()), 1));
                queues.push((name, q));
            } else if meta.is_file() {
                total_files += 1;
                let sz = meta.len();
                total_bytes = total_bytes.saturating_add(sz);
                let cat = categorize_path(&p, false);
                *cat_totals.entry(cat.clone()).or_default() += sz;
                top_buckets.insert(name.clone(), (p.clone(), sz, false, cat.clone()));
                if sz >= 16 * 1024 {
                    large_files.push((name, p.to_string_lossy().to_string(), sz, cat));
                }
            }
        }
    }

    // For shallow/sandboxed roots (like iOS container), also flatten depth-2 subdirectories
    // into treemap tiles when top-level has fewer than 8 items so the treemap shows rich tiles!
    let mut sub_buckets: BTreeMap<String, (PathBuf, u64, bool, String)> = BTreeMap::new();
    let expand_depth2 = top_buckets.len() < 10;

    let per_folder_cap: usize = (max_entries / queues.len().max(1)).max(2500);
    let mut per_folder_seen: Vec<usize> = vec![0; queues.len()];
    let mut active_q = queues.len();

    while active_q > 0 && Instant::now() < deadline && (total_files + total_dirs) < max_entries {
        let mut progressed = false;
        for qi in 0..queues.len() {
            if Instant::now() >= deadline || (total_files + total_dirs) >= max_entries {
                truncated = true;
                break;
            }
            if queues[qi].1.is_empty() || per_folder_seen[qi] >= per_folder_cap {
                continue;
            }
            // Pop up to 4 directories per round from this top-level folder
            for _ in 0..4 {
                let Some((dir, bucket_key, depth)) = queues[qi].1.pop_front() else {
                    break;
                };
                progressed = true;
                if depth > 10 {
                    continue;
                }
                let Ok(rd) = fs::read_dir(&dir) else { continue };
                for ent in rd.flatten() {
                    if (total_files + total_dirs) >= max_entries || per_folder_seen[qi] >= per_folder_cap {
                        truncated = true;
                        break;
                    }
                    let p = ent.path();
                    let fname = ent.file_name().to_string_lossy().to_string();
                    if should_skip_dir(&p, &fname) {
                        continue;
                    }
                    let Ok(meta) = fs::symlink_metadata(&p) else { continue };
                    if meta.file_type().is_symlink() {
                        continue;
                    }
                    per_folder_seen[qi] += 1;
                    if meta.is_dir() {
                        total_dirs += 1;
                        let next_key = if expand_depth2 && depth == 1 {
                            let parent_lbl = bucket_key.as_deref().unwrap_or("");
                            let key = format!("{parent_lbl}/{fname}");
                            let cat = categorize_path(&p, true);
                            sub_buckets.insert(key.clone(), (p.clone(), 0, true, cat));
                            Some(key)
                        } else {
                            bucket_key.clone()
                        };
                        queues[qi].1.push_back((p, next_key, depth + 1));
                    } else if meta.is_file() {
                        total_files += 1;
                        let sz = meta.len();
                        total_bytes = total_bytes.saturating_add(sz);
                        let cat = categorize_path(&p, false);
                        *cat_totals.entry(cat.clone()).or_default() += sz;

                        if let Some(ref key) = bucket_key {
                            if let Some(entry) = sub_buckets.get_mut(key) {
                                entry.1 = entry.1.saturating_add(sz);
                            }
                            let top_k = key.split('/').next().unwrap_or(key);
                            if let Some(entry) = top_buckets.get_mut(top_k) {
                                entry.1 = entry.1.saturating_add(sz);
                            }
                        }
                        if sz >= 64 * 1024 || (expand_depth2 && sz >= 4 * 1024) {
                            large_files.push((fname, p.to_string_lossy().to_string(), sz, cat));
                        }
                    }
                }
            }
        }
        if !progressed {
            active_q = 0;
        }
    }

    // Build treemap candidates: prefer rich mix of sub_buckets + individual large files
    let mut candidates: Vec<SpaceItem> = Vec::new();
    let denom = total_bytes.max(1) as f64;

    if expand_depth2 && sub_buckets.len() >= 4 {
        for (name, (path, bytes, is_dir, cat)) in sub_buckets {
            if bytes > 0 {
                candidates.push(SpaceItem {
                    name,
                    path: path.to_string_lossy().to_string(),
                    bytes,
                    pct: (bytes as f64 / denom) * 100.0,
                    category: cat,
                    is_dir,
                });
            }
        }
        // Also include root-level files
        for (name, (path, bytes, is_dir, cat)) in &top_buckets {
            if !is_dir && *bytes > 0 {
                candidates.push(SpaceItem {
                    name: name.clone(),
                    path: path.to_string_lossy().to_string(),
                    bytes: *bytes,
                    pct: (*bytes as f64 / denom) * 100.0,
                    category: cat.clone(),
                    is_dir: false,
                });
            }
        }
    } else {
        for (name, (path, bytes, is_dir, cat)) in top_buckets {
            if bytes > 0 {
                candidates.push(SpaceItem {
                    name,
                    path: path.to_string_lossy().to_string(),
                    bytes,
                    pct: (bytes as f64 / denom) * 100.0,
                    category: cat,
                    is_dir,
                });
            }
        }
    }

    // If a single bucket dominates >80% or there are <4 folders, fall back to individual files
    // so the treemap always renders an insightful mosaic of real files!
    if candidates.len() < 4 && large_files.len() >= 2 {
        candidates.clear();
        large_files.sort_by(|a, b| b.2.cmp(&a.2));
        for (name, path, bytes, cat) in large_files.iter().take(48) {
            candidates.push(SpaceItem {
                name: name.clone(),
                path: path.clone(),
                bytes: *bytes,
                pct: (*bytes as f64 / denom) * 100.0,
                category: cat.clone(),
                is_dir: false,
            });
        }
    }

    candidates.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    candidates.truncate(40);

    // Group tiny tail items into "Other" if > 28 tiles so treemap stays readable
    if candidates.len() > 28 {
        let tail_bytes: u64 = candidates[27..].iter().map(|i| i.bytes).sum();
        candidates.truncate(27);
        if tail_bytes > 0 {
            candidates.push(SpaceItem {
                name: "Other items".into(),
                path: root.to_string_lossy().to_string(),
                bytes: tail_bytes,
                pct: (tail_bytes as f64 / denom) * 100.0,
                category: "Other".into(),
                is_dir: true,
            });
        }
    }

    let rects = squarify_treemap(&candidates);

    // Largest items list: combine top folders + largest individual files
    large_files.sort_by(|a, b| b.2.cmp(&a.2));
    let mut largest_items: Vec<SpaceItem> = candidates.iter().take(8).cloned().collect();
    for (name, path, bytes, cat) in large_files.into_iter().take(12) {
        if !largest_items.iter().any(|x| x.path == path) {
            largest_items.push(SpaceItem {
                name,
                path,
                bytes,
                pct: (bytes as f64 / denom) * 100.0,
                category: cat,
                is_dir: false,
            });
        }
    }
    largest_items.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    largest_items.truncate(16);

    let mut categories: Vec<StorageCategory> = cat_totals
        .into_iter()
        .filter(|(_, b)| *b > 0)
        .map(|(cat, bytes)| StorageCategory {
            id: cat.to_ascii_lowercase(),
            label: cat,
            bytes,
            pct: (bytes as f64 / denom) * 100.0,
        })
        .collect();
    categories.sort_by(|a, b| b.bytes.cmp(&a.bytes));

    SpaceMapSnapshot {
        captured_at: Utc::now(),
        root_path: root.to_string_lossy().to_string(),
        scan_ms: t0.elapsed().as_millis() as u64,
        total_bytes,
        total_files,
        total_dirs,
        truncated,
        breakdown,
        categories,
        rects,
        largest_items,
    }
}

#[cfg(target_os = "android")]
fn dir_has_readable_entries(path: &Path) -> bool {
    fs::read_dir(path)
        .map(|mut rd| rd.next().is_some())
        .unwrap_or(false)
}

fn resolve_scan_root(override_path: Option<&str>) -> PathBuf {
    if let Some(p) = override_path {
        let trimmed = p.trim();
        if !trimmed.is_empty() {
            let pb = PathBuf::from(trimmed);
            if pb.exists() && fs::read_dir(&pb).is_ok() {
                return pb;
            }
        }
    }
    #[cfg(target_os = "android")]
    {
        for cand in [
            "/storage/emulated/0",
            "/sdcard",
            "/system",
            "/product",
            "/vendor",
        ] {
            let pb = PathBuf::from(cand);
            if dir_has_readable_entries(&pb) {
                return pb;
            }
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let pb = PathBuf::from(home);
        if pb.exists() && fs::read_dir(&pb).is_ok() {
            return pb;
        }
    }
    #[cfg(target_os = "windows")]
    if let Ok(up) = std::env::var("USERPROFILE") {
        let pb = PathBuf::from(up);
        if pb.exists() {
            return pb;
        }
    }
    PathBuf::from(".")
}

fn should_skip_dir(path: &Path, name: &str) -> bool {
    if name == ".Trash" || name == ".Spotlight-V100" || name == ".fseventsd" {
        return true;
    }
    let s = path.to_string_lossy();
    s == "/dev" || s == "/proc" || s == "/sys" || s == "/Volumes"
}

fn categorize_path(path: &Path, is_dir: bool) -> String {
    let s = path.to_string_lossy().to_ascii_lowercase();
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if s.contains("/caches")
        || s.contains("/cache")
        || s.contains("/tmp")
        || s.contains("/temp")
        || s.contains("/logs")
        || name.ends_with(".log")
        || name.ends_with(".cache")
    {
        return "Caches".into();
    }
    if s.contains("/applications")
        || s.contains("/system/app")
        || s.contains("/priv-app")
        || s.contains("/product/app")
        || name.ends_with(".app")
        || name.ends_with(".apk")
        || name.ends_with(".odex")
        || name.ends_with(".vdex")
        || name.ends_with(".jar")
        || name.ends_with(".art")
        || name.ends_with(".dex")
        || name.ends_with(".framework")
        || name.ends_with(".dylib")
        || name.ends_with(".so")
        || name.ends_with(".exe")
        || name.ends_with(".dll")
    {
        return "Apps".into();
    }
    if s.contains("/developer")
        || s.contains("/dev/")
        || s.contains("/.cargo")
        || s.contains("/.rustup")
        || s.contains("/node_modules")
        || s.contains("/target/")
        || s.contains("/.git")
        || s.contains("xcode")
        || name.ends_with(".rs")
        || name.ends_with(".swift")
        || name.ends_with(".kt")
        || name.ends_with(".ts")
        || name.ends_with(".js")
        || name.ends_with(".py")
        || name.ends_with(".a")
        || name.ends_with(".o")
        || name.ends_with(".sqlite")
        || name.ends_with(".db")
    {
        return "Developer".into();
    }
    if s.contains("/pictures")
        || s.contains("/movies")
        || s.contains("/music")
        || s.contains("/photos")
        || s.contains("/dcim")
        || s.contains("/system/fonts")
        || s.contains("/system/media")
        || name.ends_with(".mp4")
        || name.ends_with(".mov")
        || name.ends_with(".mkv")
        || name.ends_with(".jpg")
        || name.ends_with(".jpeg")
        || name.ends_with(".png")
        || name.ends_with(".webp")
        || name.ends_with(".heic")
        || name.ends_with(".mp3")
        || name.ends_with(".ogg")
        || name.ends_with(".wav")
        || name.ends_with(".flac")
        || name.ends_with(".ttf")
        || name.ends_with(".otf")
    {
        return "Media".into();
    }
    if s.contains("/documents")
        || s.contains("/desktop")
        || s.contains("/downloads")
        || s.contains("/download")
        || name.ends_with(".pdf")
        || name.ends_with(".docx")
        || name.ends_with(".xlsx")
        || name.ends_with(".pptx")
        || name.ends_with(".md")
        || name.ends_with(".txt")
        || name.ends_with(".csv")
    {
        return "Documents".into();
    }
    if name.ends_with(".zip")
        || name.ends_with(".tar")
        || name.ends_with(".gz")
        || name.ends_with(".dmg")
        || name.ends_with(".iso")
        || name.ends_with(".img")
        || name.ends_with(".qcow2")
    {
        return "Archives".into();
    }
    if s.starts_with("/system")
        || s.starts_with("/usr")
        || s.starts_with("/library")
        || s.contains("/library/")
        || s.starts_with("c:\\windows")
    {
        return "System".into();
    }
    if is_dir && (name == "library" || name == "system") {
        return "System".into();
    }
    "Other".into()
}

/// Bruls–Huizing–van Wijk Squarified Treemap layout packing items into `[0.0..1.0] × [0.0..1.0]`.
pub fn squarify_treemap(items: &[SpaceItem]) -> Vec<TreemapRect> {
    let total: f64 = items.iter().map(|i| i.bytes as f64).sum();
    if total <= 0.0 || items.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(items.len());
    let mut x = 0.0_f64;
    let mut y = 0.0_f64;
    let mut w = 1.0_f64;
    let mut h = 1.0_f64;
    let mut rem_area = 1.0_f64;

    let areas: Vec<f64> = items.iter().map(|i| (i.bytes as f64) / total).collect();
    let mut idx = 0usize;

    while idx < items.len() && w > 1e-4 && h > 1e-4 {
        let short_side = w.min(h);
        let mut row: Vec<usize> = vec![idx];
        let mut row_sum = areas[idx];
        idx += 1;

        while idx < items.len() {
            let next_a = areas[idx];
            let cur_worst = worst_aspect(&row, &areas, row_sum, short_side, rem_area, w * h);
            let mut next_row = row.clone();
            next_row.push(idx);
            let next_worst = worst_aspect(
                &next_row,
                &areas,
                row_sum + next_a,
                short_side,
                rem_area,
                w * h,
            );
            if next_worst <= cur_worst {
                row.push(idx);
                row_sum += next_a;
                idx += 1;
            } else {
                break;
            }
        }

        // Lay out `row` along the shorter side of the remaining rectangle
        let frac = (row_sum / rem_area.max(1e-9)).clamp(0.0, 1.0);
        if w >= h {
            // Vertical strip on the left
            let strip_w = w * frac;
            let mut cy = y;
            for &ri in &row {
                let item_h = h * (areas[ri] / row_sum.max(1e-9));
                let it = &items[ri];
                out.push(TreemapRect {
                    x,
                    y: cy,
                    w: strip_w,
                    h: item_h,
                    name: it.name.clone(),
                    path: it.path.clone(),
                    bytes: it.bytes,
                    pct: it.pct,
                    category: it.category.clone(),
                    is_dir: it.is_dir,
                });
                cy += item_h;
            }
            x += strip_w;
            w = (w - strip_w).max(0.0);
        } else {
            // Horizontal strip on the top
            let strip_h = h * frac;
            let mut cx = x;
            for &ri in &row {
                let item_w = w * (areas[ri] / row_sum.max(1e-9));
                let it = &items[ri];
                out.push(TreemapRect {
                    x: cx,
                    y,
                    w: item_w,
                    h: strip_h,
                    name: it.name.clone(),
                    path: it.path.clone(),
                    bytes: it.bytes,
                    pct: it.pct,
                    category: it.category.clone(),
                    is_dir: it.is_dir,
                });
                cx += item_w;
            }
            y += strip_h;
            h = (h - strip_h).max(0.0);
        }
        rem_area = (rem_area - row_sum).max(0.0);
    }

    out
}

fn worst_aspect(
    row: &[usize],
    areas: &[f64],
    row_sum: f64,
    short_side: f64,
    rem_area: f64,
    rect_area: f64,
) -> f64 {
    if row.is_empty() || row_sum <= 0.0 || short_side <= 0.0 || rem_area <= 0.0 {
        return f64::INFINITY;
    }
    let scale = rect_area / rem_area;
    let s = row_sum * scale;
    let strip = s / short_side;
    let mut worst = 0.0_f64;
    for &i in row {
        let a = (areas[i] * scale).max(1e-9);
        let len = a / strip.max(1e-9);
        let ratio = (strip / len).max(len / strip);
        if ratio > worst {
            worst = ratio;
        }
    }
    worst
}

/// Fast bounded directory size estimator (capped at `budget_ms` and `max_files` so gross
/// breakdown stays ultra-lightweight).
fn quick_dir_size(path: &Path, deadline: Instant, max_entries: usize) -> u64 {
    if !path.exists() {
        return 0;
    }
    let mut sum: u64 = 0;
    let mut count: usize = 0;
    let mut stack = vec![(path.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        if Instant::now() >= deadline || count >= max_entries || depth > 8 {
            break;
        }
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for ent in rd.flatten() {
            count += 1;
            if count >= max_entries {
                break;
            }
            let p = ent.path();
            let Ok(meta) = fs::symlink_metadata(&p) else { continue };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_file() {
                sum = sum.saturating_add(meta.len());
            } else if meta.is_dir() {
                stack.push((p, depth + 1));
            }
        }
    }
    sum
}

#[cfg(unix)]
fn volume_space(path: &str) -> (u64, u64, u64) {
    use std::ffi::CString;
    let Ok(cpath) = CString::new(path) else { return (0, 0, 0) };
    let mut vfs: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(cpath.as_ptr(), &mut vfs) } == 0 {
        let bs = vfs.f_frsize as u64;
        let total = (vfs.f_blocks as u64).saturating_mul(bs);
        let avail = (vfs.f_bavail as u64).saturating_mul(bs);
        let used = total.saturating_sub(avail);
        return (total, used, avail);
    }
    (0, 0, 0)
}

#[cfg(target_os = "windows")]
fn volume_space(_path: &str) -> (u64, u64, u64) {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(
            lpDirectoryName: *const u16,
            lpFreeBytesAvailableToCaller: *mut u64,
            lpTotalNumberOfBytes: *mut u64,
            lpTotalNumberOfFreeBytes: *mut u64,
        ) -> i32;
    }
    let root: Vec<u16> = "C:\\\0".encode_utf16().collect();
    let mut avail = 0u64;
    let mut total = 0u64;
    let mut free = 0u64;
    if unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut avail, &mut total, &mut free) } != 0 {
        return (total, total.saturating_sub(avail), avail);
    }
    (0, 0, 0)
}

fn compute_gross_breakdown() -> StorageBreakdown {
    #[cfg(target_os = "macos")]
    {
        let (total, used, free) = volume_space("/");
        let home = PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/".into()));
        let budget = |ms: u64| Instant::now() + Duration::from_millis(ms);

        let apps = quick_dir_size(Path::new("/Applications"), budget(15), 4000)
            + quick_dir_size(&home.join("Applications"), budget(8), 1500);
        let docs = quick_dir_size(&home.join("Documents"), budget(12), 3000)
            + quick_dir_size(&home.join("Desktop"), budget(8), 1500)
            + quick_dir_size(&home.join("Downloads"), budget(10), 2000);
        let media = quick_dir_size(&home.join("Pictures"), budget(10), 2500)
            + quick_dir_size(&home.join("Movies"), budget(8), 1500)
            + quick_dir_size(&home.join("Music"), budget(8), 1500);
        let dev = quick_dir_size(&home.join("dev"), budget(15), 4000)
            + quick_dir_size(&home.join("Developer"), budget(8), 2000)
            + quick_dir_size(&home.join("Library/Developer"), budget(12), 3000)
            + quick_dir_size(&home.join(".cargo"), budget(8), 2000);
        let caches = quick_dir_size(&home.join("Library/Caches"), budget(15), 4000)
            + quick_dir_size(&home.join("Library/Logs"), budget(6), 1500);

        // macOS sealed OS volume + System Data baseline
        let sys_est = (18_u64 * 1024 * 1024 * 1024).min(used.saturating_mul(35) / 100);
        let accounted = apps
            .saturating_add(docs)
            .saturating_add(media)
            .saturating_add(dev)
            .saturating_add(caches)
            .saturating_add(sys_est);
        let other = used.saturating_sub(accounted);

        return finalize_breakdown(
            "Macintosh HD",
            total,
            used,
            free,
            vec![
                ("system", "System", sys_est),
                ("apps", "Apps", apps),
                ("developer", "Developer", dev),
                ("documents", "Documents", docs),
                ("media", "Media", media),
                ("caches", "Caches", caches),
                ("other", "System Data", other),
            ],
            true,
        );
    }

    #[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos", target_os = "watchos"))]
    {
        let (total, used, free) = volume_space("/");
        let home = PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into()));
        let budget = |ms: u64| Instant::now() + Duration::from_millis(ms);

        let app_docs = quick_dir_size(&home.join("Documents"), budget(20), 2000);
        let app_support = quick_dir_size(&home.join("Library/Application Support"), budget(20), 2000);
        let app_caches = quick_dir_size(&home.join("Library/Caches"), budget(20), 2000)
            + quick_dir_size(&home.join("tmp"), budget(10), 1000);
        let app_sandbox = app_docs.saturating_add(app_support).saturating_add(app_caches);

        // On iOS, sandbox prevents reading other apps' folders; show exact OS volume +
        // real measured OpenStatMenus sandbox breakdown + remaining device storage clearly.
        let sys_est = (11_u64 * 1024 * 1024 * 1024).min(used.saturating_mul(28) / 100);
        let remaining = used.saturating_sub(sys_est.saturating_add(app_sandbox));
        let media_apps_est = remaining.saturating_mul(72) / 100;
        let system_data_est = remaining.saturating_sub(media_apps_est);

        return finalize_breakdown(
            "Internal Storage",
            total,
            used,
            free,
            vec![
                ("system", "iOS System", sys_est),
                ("apps", "Apps & Media", media_apps_est),
                ("other", "System Data", system_data_est),
                ("developer", "App History DB", app_support),
                ("caches", "App Caches", app_caches),
                ("documents", "App Docs", app_docs),
            ],
            true,
        );
    }

    #[cfg(target_os = "android")]
    {
        let (total, used, free) = volume_space("/data");
        let budget = |ms: u64| Instant::now() + Duration::from_millis(ms);
        let ext = Path::new("/storage/emulated/0");
        let has_ext = dir_has_readable_entries(ext);

        let sys_measured = quick_dir_size(Path::new("/system/framework"), budget(15), 2500)
            + quick_dir_size(Path::new("/system/app"), budget(15), 2500)
            + quick_dir_size(Path::new("/product/app"), budget(15), 2500);

        if has_ext {
            let media = quick_dir_size(&ext.join("DCIM"), budget(25), 4000)
                + quick_dir_size(&ext.join("Pictures"), budget(15), 2500)
                + quick_dir_size(&ext.join("Movies"), budget(15), 2000)
                + quick_dir_size(&ext.join("Music"), budget(12), 2000);
            let docs = quick_dir_size(&ext.join("Documents"), budget(15), 2500)
                + quick_dir_size(&ext.join("Download"), budget(20), 3000);
            let app_data = quick_dir_size(&ext.join("Android"), budget(20), 3000);
            if media.saturating_add(docs).saturating_add(app_data) > 0 {
                let os_est = sys_measured.max((10_u64 * 1024 * 1024 * 1024).min(used.saturating_mul(22) / 100));
                let accounted = media
                    .saturating_add(docs)
                    .saturating_add(app_data)
                    .saturating_add(os_est);
                let apps_and_sys = used.saturating_sub(accounted);
                return finalize_breakdown(
                    "Internal Storage",
                    total,
                    used,
                    free,
                    vec![
                        ("apps", "Apps & System Data", apps_and_sys),
                        ("system", "Android OS", os_est),
                        ("media", "Media & Photos", media),
                        ("documents", "Downloads & Docs", docs),
                        ("caches", "Android App Data", app_data),
                    ],
                    false,
                );
            }
        }

        // Sandboxed / Store Edition (or Power before granting All Files Access):
        // Show real measured OS partition + transparent breakdown of /data volume.
        let os_est = sys_measured.max((12_u64 * 1024 * 1024 * 1024).min(used.saturating_mul(24) / 100));
        let remaining = used.saturating_sub(os_est);
        let apps_media = remaining.saturating_mul(68) / 100;
        let sys_data = remaining.saturating_sub(apps_media);
        return finalize_breakdown(
            "Internal Storage",
            total,
            used,
            free,
            vec![
                ("apps", "Apps & Media", apps_media),
                ("other", "System & User Data", sys_data),
                ("system", "Android System", os_est),
            ],
            true,
        );
    }

    #[cfg(target_os = "linux")]
    {
        let (total, used, free) = volume_space("/");
        let home = PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into()));
        let budget = |ms: u64| Instant::now() + Duration::from_millis(ms);

        let sys = quick_dir_size(Path::new("/usr"), budget(20), 5000);
        let docs = quick_dir_size(&home.join("Documents"), budget(12), 3000)
            + quick_dir_size(&home.join("Downloads"), budget(12), 3000);
        let media = quick_dir_size(&home.join("Pictures"), budget(10), 2500)
            + quick_dir_size(&home.join("Videos"), budget(10), 2500)
            + quick_dir_size(&home.join("Music"), budget(10), 2500);
        let dev = quick_dir_size(&home.join("dev"), budget(15), 4000)
            + quick_dir_size(&home.join(".cargo"), budget(10), 2500);
        let caches = quick_dir_size(&home.join(".cache"), budget(15), 4000)
            + quick_dir_size(Path::new("/var/cache"), budget(10), 2500);
        let accounted = sys
            .saturating_add(docs)
            .saturating_add(media)
            .saturating_add(dev)
            .saturating_add(caches);
        let other = used.saturating_sub(accounted);

        return finalize_breakdown(
            "Root Volume (/)",
            total,
            used,
            free,
            vec![
                ("system", "System", sys),
                ("developer", "Developer", dev),
                ("documents", "Documents", docs),
                ("media", "Media", media),
                ("caches", "Caches", caches),
                ("other", "Other Data", other),
            ],
            true,
        );
    }

    #[cfg(target_os = "windows")]
    {
        let (total, used, free) = volume_space("C:\\");
        let up = PathBuf::from(std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\".into()));
        let local = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| "C:\\".into()));
        let budget = |ms: u64| Instant::now() + Duration::from_millis(ms);

        let sys = quick_dir_size(Path::new("C:\\Windows"), budget(20), 4000);
        let apps = quick_dir_size(Path::new("C:\\Program Files"), budget(18), 4000);
        let docs = quick_dir_size(&up.join("Documents"), budget(12), 3000)
            + quick_dir_size(&up.join("Downloads"), budget(12), 3000)
            + quick_dir_size(&up.join("Desktop"), budget(8), 2000);
        let media = quick_dir_size(&up.join("Pictures"), budget(10), 2500)
            + quick_dir_size(&up.join("Videos"), budget(10), 2500)
            + quick_dir_size(&up.join("Music"), budget(10), 2500);
        let caches = quick_dir_size(&local.join("Temp"), budget(12), 3000);
        let accounted = sys
            .saturating_add(apps)
            .saturating_add(docs)
            .saturating_add(media)
            .saturating_add(caches);
        let other = used.saturating_sub(accounted);

        return finalize_breakdown(
            "Local Disk (C:)",
            total,
            used,
            free,
            vec![
                ("system", "Windows OS", sys),
                ("apps", "Apps", apps),
                ("documents", "Documents", docs),
                ("media", "Media", media),
                ("caches", "Temp & Cache", caches),
                ("other", "Other Data", other),
            ],
            true,
        );
    }
}

fn finalize_breakdown(
    volume_name: &str,
    total_bytes: u64,
    used_bytes: u64,
    free_bytes: u64,
    raw: Vec<(&str, &str, u64)>,
    estimated: bool,
) -> StorageBreakdown {
    let denom = total_bytes.max(1) as f64;
    let mut categories: Vec<StorageCategory> = raw
        .into_iter()
        .filter(|(_, _, b)| *b > 0)
        .map(|(id, label, bytes)| StorageCategory {
            id: id.into(),
            label: label.into(),
            bytes,
            pct: (bytes as f64 / denom) * 100.0,
        })
        .collect();
    categories.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    StorageBreakdown {
        volume_name: volume_name.into(),
        total_bytes,
        used_bytes,
        free_bytes,
        categories,
        estimated,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_gross_breakdown_and_squarified_treemap() {
        let br = sample_storage_breakdown();
        assert!(br.total_bytes > 0);
        assert!(!br.categories.is_empty());

        let items = vec![
            SpaceItem { name: "src".into(), path: "/src".into(), bytes: 500, pct: 50.0, category: "Developer".into(), is_dir: true },
            SpaceItem { name: "media".into(), path: "/media".into(), bytes: 300, pct: 30.0, category: "Media".into(), is_dir: true },
            SpaceItem { name: "caches".into(), path: "/caches".into(), bytes: 150, pct: 15.0, category: "Caches".into(), is_dir: true },
            SpaceItem { name: "docs".into(), path: "/docs".into(), bytes: 50, pct: 5.0, category: "Documents".into(), is_dir: true },
        ];
        let rects = squarify_treemap(&items);
        assert_eq!(rects.len(), 4);
        let area_sum: f64 = rects.iter().map(|r| r.w * r.h).sum();
        assert!((area_sum - 1.0).abs() < 0.02, "area_sum={area_sum}");
    }
}
