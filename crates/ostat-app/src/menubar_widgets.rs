use ostat_core::{TelemetryHistory, TelemetrySnapshot};

use crate::cg::OwnedCgImage;
use crate::config::AppConfig;
use crate::theme::{Rgba, ThemePalette};
use crate::tokens::{default_tokens_for, render_token_bar};

/// Reads the active display refresh rate (e.g., 120 Hz ProMotion / 60 Hz) for the FPS readout.
pub fn display_refresh_fps() -> u32 {
    extern "C" {
        fn CGMainDisplayID() -> u32;
        fn CGDisplayCopyDisplayMode(display: u32) -> *const std::ffi::c_void;
        fn CGDisplayModeGetRefreshRate(mode: *const std::ffi::c_void) -> f64;
        fn CGDisplayModeRelease(mode: *const std::ffi::c_void);
    }
    unsafe {
        let did = CGMainDisplayID();
        let mode = CGDisplayCopyDisplayMode(did);
        if mode.is_null() {
            return 60;
        }
        let hz = CGDisplayModeGetRefreshRate(mode);
        CGDisplayModeRelease(mode);
        if hz > 10.0 {
            hz.round() as u32
        } else {
            // ProMotion / built-in panels can report 0.0 from CGDisplayModeGetRefreshRate
            120
        }
    }
}

fn render_module_tokens(
    mod_id: &str,
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    cfg: &AppConfig,
    pal: &ThemePalette,
    text_col: Rgba,
) -> Option<OwnedCgImage> {
    let toks = cfg.tokens_for(mod_id);
    if toks.is_empty() {
        let fallback = default_tokens_for(mod_id);
        render_token_bar(&fallback, snap, hist, cfg, pal, text_col)
    } else {
        render_token_bar(toks, snap, hist, cfg, pal, text_col)
    }
}

pub fn render_cpu_widget(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    cfg: &AppConfig,
    pal: &ThemePalette,
    text_col: Rgba,
) -> Option<OwnedCgImage> {
    render_module_tokens("cpu", snap, hist, cfg, pal, text_col)
}

pub fn render_mem_widget(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    cfg: &AppConfig,
    pal: &ThemePalette,
    text_col: Rgba,
) -> Option<OwnedCgImage> {
    render_module_tokens("memory", snap, hist, cfg, pal, text_col)
}

pub fn render_disk_widget(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    cfg: &AppConfig,
    pal: &ThemePalette,
    text_col: Rgba,
) -> Option<OwnedCgImage> {
    render_module_tokens("disks", snap, hist, cfg, pal, text_col)
}

pub fn render_net_widget(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    cfg: &AppConfig,
    pal: &ThemePalette,
    text_col: Rgba,
) -> Option<OwnedCgImage> {
    render_module_tokens("network", snap, hist, cfg, pal, text_col)
}

pub fn render_sensor_widget(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    cfg: &AppConfig,
    pal: &ThemePalette,
    text_col: Rgba,
) -> Option<OwnedCgImage> {
    render_module_tokens("sensors", snap, hist, cfg, pal, text_col)
}

pub fn render_battery_widget(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    cfg: &AppConfig,
    pal: &ThemePalette,
    text_col: Rgba,
) -> Option<OwnedCgImage> {
    render_module_tokens("battery", snap, hist, cfg, pal, text_col)
}

pub fn render_weather_widget(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    cfg: &AppConfig,
    pal: &ThemePalette,
    text_col: Rgba,
) -> Option<OwnedCgImage> {
    render_module_tokens("weather", snap, hist, cfg, pal, text_col)
}

pub fn render_astronomy_widget(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    cfg: &AppConfig,
    pal: &ThemePalette,
    text_col: Rgba,
) -> Option<OwnedCgImage> {
    render_module_tokens("astronomy", snap, hist, cfg, pal, text_col)
}

pub fn render_clock_widget(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    cfg: &AppConfig,
    pal: &ThemePalette,
    text_col: Rgba,
) -> Option<OwnedCgImage> {
    render_module_tokens("clock", snap, hist, cfg, pal, text_col)
}

pub fn render_combined_widget(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    cfg: &AppConfig,
    pal: &ThemePalette,
    text_col: Rgba,
) -> Option<OwnedCgImage> {
    render_module_tokens("combined", snap, hist, cfg, pal, text_col)
}

pub fn render_search_widget(
    _pal: &ThemePalette,
    text_col: Rgba,
) -> Option<OwnedCgImage> {
    let w = 22.0;
    let h = 22.0;
    let c = crate::cg::Canvas::new(w, h, 2.0)?;
    let cx = 10.0;
    let cy = 12.2;
    c.stroke_circle(cx, cy, 4.6, 1.55, text_col);
    c.line(cx + 3.2, cy - 3.2, cx + 7.2, cy - 7.2, 1.75, text_col);
    c.finish()
}
