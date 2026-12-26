use chrono::{Datelike, Duration, FixedOffset, Local, NaiveDate, Timelike, Utc};
use ostat_core::format::{format_bytes, format_minutes, format_rate, format_uptime};
use ostat_core::memory::PressureLevel;
use ostat_core::{TelemetryHistory, TelemetrySnapshot};
use ostat_history::{HistoryRange, HistoryStore};

use crate::cg::{CGRect, Canvas, OwnedCgImage};
use crate::config::AppConfig;
use crate::menubar_widgets::display_refresh_fps;
use crate::theme::{Rgba, ThemeId, ThemePalette};

pub const PANEL_WIDTH: f64 = 340.0;
pub const FLYOUT_W: f64 = 396.0;
pub const FLYOUT_H: f64 = 224.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DetailChartKind {
    CpuHistory,
    CpuCores,
    GpuHistory,
    MemoryPressure,
    DiskActivity,
    NetworkBandwidth,
    SensorsTemp,
    BatteryLevel,
}

#[derive(Debug, Clone, Copy)]
pub struct HoverFlyoutRegion {
    pub rect: CGRect,
    pub kind: DetailChartKind,
}

pub struct RenderedFlyout {
    pub image: OwnedCgImage,
    pub hits: Vec<HitRegion>,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PanelKind {
    Cpu,
    Memory,
    Disks,
    Network,
    Sensors,
    Battery,
    Time,
    Astronomy,
    Weather,
    Combined,
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub enum UiAction {
    SelectRange(HistoryRange),
    CalendarPrevMonth,
    CalendarToday,
    CalendarNextMonth,
    ToggleCompactCalendar,
    CopyText(String),
    RevealPath(String),
    EjectVolume(String),
    LaunchApp(&'static str),
    OpenSettings,
    ToggleTempUnit,
    CycleTheme,
    SetFanPreset(&'static str),
    SelectSensorTab(usize),
    DetachCurrentPanel,
    CloseDetachedPanel,
    ToggleDetachedFloat,
    FlyoutSelectRange(HistoryRange),
    Quit,
    // Studio 3-Pane Settings actions
    SelectSettingsTab(usize),
    ToggleModule(&'static str),
    CycleModuleStyle(&'static str),
    ToggleTokenPicker,
    AddMenubarToken(&'static str, crate::tokens::MenubarToken),
    RemoveMenubarToken(&'static str, usize),
    ResetMenubarTokens(&'static str),
    ToggleCombinedSection(&'static str),
    CycleProcessCount,
    ToggleCenteredWaveforms,
    SetTheme(ThemeId),
    SetInterval(u64),
    SetPingHost(&'static str),
    ToggleWorldClock(usize),
    SetWeatherPreset(Option<(&'static str, f64, f64)>),
    ToggleAlertRule(usize),
    AdjustAlertThreshold(usize, f64),
    TestNotification,
    ToggleLaunchAtLogin,
    ToggleRecordHistory,
    ToggleNotifications,
}

#[derive(Debug, Clone)]
pub struct HitRegion {
    pub rect: CGRect,
    pub action: UiAction,
}

pub struct PanelUiState {
    pub history_range: HistoryRange,
    pub calendar_month_offset: i32,
    pub sensor_tab: usize,
    pub hover_pos: Option<(f64, f64)>,
    pub copied_toast: Option<String>,
    pub fan_status: Option<String>,
    pub detached: bool,
    pub pinned_on_top: bool,
    pub active_flyout: Option<DetailChartKind>,
}

impl Default for PanelUiState {
    fn default() -> Self {
        Self {
            history_range: HistoryRange::Live,
            calendar_month_offset: 0,
            sensor_tab: 0,
            hover_pos: None,
            copied_toast: None,
            fan_status: None,
            detached: false,
            pinned_on_top: true,
            active_flyout: None,
        }
    }
}

pub struct RenderedPanel {
    pub image: OwnedCgImage,
    pub hits: Vec<HitRegion>,
    pub flyouts: Vec<HoverFlyoutRegion>,
    pub width: f64,
    pub height: f64,
}

fn hovered(ui: &PanelUiState, rect: CGRect) -> bool {
    ui.hover_pos
        .map(|(x, y)| rect.contains(x, y))
        .unwrap_or(false)
}

fn draw_pill_button(
    c: &Canvas,
    hits: &mut Vec<HitRegion>,
    ui: &PanelUiState,
    pal: &ThemePalette,
    rect: CGRect,
    label: &str,
    active: bool,
    action: UiAction,
) {
    let is_hov = hovered(ui, rect);
    let bg = if active {
        pal.pill_active
    } else if is_hov {
        pal.card_hover
    } else {
        pal.pill_bg
    };
    let fg = if active { pal.accent } else { pal.text_secondary };
    c.fill_rounded_rect(
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
        rect.size.height * 0.5,
        bg,
    );
    if active || is_hov {
        c.stroke_rounded_rect(
            rect.origin.x,
            rect.origin.y,
            rect.size.width,
            rect.size.height,
            rect.size.height * 0.5,
            0.8,
            if active {
                pal.accent.with_alpha(0.6)
            } else {
                pal.border
            },
        );
    }
    c.draw_text_center(
        label,
        rect.origin.x + rect.size.width * 0.5,
        rect.origin.y + rect.size.height * 0.27,
        9.4,
        false,
        active || is_hov,
        fg,
    );
    hits.push(HitRegion { rect, action });
}

fn draw_range_selector(
    c: &Canvas,
    hits: &mut Vec<HitRegion>,
    ui: &PanelUiState,
    pal: &ThemePalette,
    right_x: f64,
    y: f64,
) {
    let ranges = [
        HistoryRange::Live,
        HistoryRange::OneHour,
        HistoryRange::TwentyFourHours,
        HistoryRange::SevenDays,
        HistoryRange::ThirtyDays,
    ];
    let pw = 29.0;
    let ph = 16.5;
    let gap = 3.0;
    let total_w = ranges.len() as f64 * pw + (ranges.len() - 1) as f64 * gap;
    let mut x = right_x - total_w;
    for r in ranges {
        draw_pill_button(
            c,
            hits,
            ui,
            pal,
            CGRect::new(x, y, pw, ph),
            r.label(),
            ui.history_range == r,
            UiAction::SelectRange(r),
        );
        x += pw + gap;
    }
}

fn draw_chart_hover_overlay(
    c: &Canvas,
    ui: &PanelUiState,
    pal: &ThemePalette,
    rect: CGRect,
    values: &[f64],
    max_val: f64,
    accent: Rgba,
    fmt_val: impl Fn(f64) -> String,
) {
    let Some((hx, hy)) = ui.hover_pos else {
        return;
    };
    if values.len() < 2 || max_val <= 0.0 || !rect.contains(hx, hy) {
        return;
    }
    let frac_x = ((hx - rect.origin.x) / rect.size.width).clamp(0.0, 1.0);
    let idx = ((frac_x * (values.len() - 1) as f64).round() as usize).min(values.len() - 1);
    let val = values[idx];
    let px = rect.origin.x + (idx as f64 / (values.len() - 1) as f64) * rect.size.width;
    let py = rect.origin.y + (val / max_val).clamp(0.0, 1.0) * (rect.size.height - 2.0) + 1.0;

    c.line(
        px,
        rect.origin.y + 1.0,
        px,
        rect.origin.y + rect.size.height - 1.0,
        0.9,
        accent.with_alpha(0.75),
    );
    c.fill_circle(px, py, 5.0, accent.with_alpha(0.28));
    c.fill_circle(px, py, 2.6, accent);

    let label = fmt_val(val);
    let tw = (label.len() as f64 * 6.2 + 12.0).max(46.0);
    let th = 16.5;
    let tx = (px - tw * 0.5).clamp(rect.origin.x + 2.0, rect.origin.x + rect.size.width - tw - 2.0);
    let ty = rect.origin.y + rect.size.height - th - 2.5;
    c.fill_rounded_rect(tx, ty, tw, th, 4.5, pal.window_tint.with_alpha(0.96));
    c.stroke_rounded_rect(tx, ty, tw, th, 4.5, 0.8, accent.with_alpha(0.8));
    c.draw_text_center(&label, tx + tw * 0.5, ty + 4.2, 8.6, true, true, pal.text_primary);
}

fn draw_panel_shell(c: &Canvas, pal: &ThemePalette, w: f64, h: f64) {
    c.draw_liquid_glass_shell(w, h, 18.0, pal.window_tint, pal.border, pal.specular, pal.is_light);
    // Subtle top-center drag handle pill indicating you can grab & detach onto desktop!
    c.fill_rounded_rect(w * 0.5 - 18.0, h - 6.8, 36.0, 2.8, 1.4, pal.specular.with_alpha(0.42));
}

fn register_chart_card(
    c: &Canvas,
    flyouts: &mut Vec<HoverFlyoutRegion>,
    ui: &PanelUiState,
    pal: &ThemePalette,
    rect: CGRect,
    kind: DetailChartKind,
) {
    let is_active = hovered(ui, rect) || ui.active_flyout == Some(kind);
    if is_active {
        // Luminous blue focus border matching iStat Menus 7 hovered chart card!
        c.stroke_rounded_rect(
            rect.origin.x + 0.5,
            rect.origin.y + 0.5,
            rect.size.width - 1.0,
            rect.size.height - 1.0,
            10.0,
            1.4,
            pal.accent.with_alpha(0.88),
        );
    }
    flyouts.push(HoverFlyoutRegion { rect, kind });
}

/// Iconic App Launcher Dock at the bottom of every dropdown (+ Detach / Pin / Close controls!)
fn draw_app_launcher_dock(
    c: &Canvas,
    hits: &mut Vec<HitRegion>,
    ui: &PanelUiState,
    pal: &ThemePalette,
    w: f64,
) {
    let y = 9.0;
    let h = 28.0;
    c.draw_glass_card(10.0, y, w - 20.0, h, 9.0, pal.card_bg, pal.border, pal.specular);

    let items: Vec<(&str, Rgba, UiAction)> = if ui.detached {
        vec![
            ("activity", pal.good, UiAction::LaunchApp("Activity Monitor")),
            ("terminal", pal.text_primary, UiAction::LaunchApp("Terminal")),
            ("gear", pal.text_secondary, UiAction::OpenSettings),
            ("theme", pal.sun, UiAction::CycleTheme),
            (
                "pin",
                if ui.pinned_on_top { pal.accent } else { pal.text_secondary },
                UiAction::ToggleDetachedFloat,
            ),
            ("close", pal.crit, UiAction::CloseDetachedPanel),
        ]
    } else {
        vec![
            ("activity", pal.good, UiAction::LaunchApp("Activity Monitor")),
            ("terminal", pal.text_primary, UiAction::LaunchApp("Terminal")),
            ("disks", pal.accent, UiAction::LaunchApp("Disk Utility")),
            ("detach", pal.accent, UiAction::DetachCurrentPanel),
            ("gear", pal.text_secondary, UiAction::OpenSettings),
            ("theme", pal.sun, UiAction::CycleTheme),
            ("battery", pal.crit, UiAction::Quit),
        ]
    };
    let slot_w = (w - 28.0) / items.len() as f64;
    for (i, (icon, col, act)) in items.iter().enumerate() {
        let rx = 14.0 + i as f64 * slot_w;
        let rect = CGRect::new(rx + 3.0, y + 3.0, slot_w - 6.0, h - 6.0);
        let active_pin = *icon == "pin" && ui.pinned_on_top;
        if hovered(ui, rect) || active_pin {
            c.fill_rounded_rect(
                rect.origin.x,
                rect.origin.y,
                rect.size.width,
                rect.size.height,
                6.0,
                if active_pin { pal.pill_active } else { pal.card_hover },
            );
        }
        let cx = rect.origin.x + rect.size.width * 0.5;
        let cy = rect.origin.y + rect.size.height * 0.5;
        match *icon {
            "battery" => {
                c.stroke_circle(cx, cy, 5.2, 1.4, *col);
                c.line(cx, cy + 1.5, cx, cy + 6.5, 1.6, *col);
            }
            "detach" => {
                // Crisp pop-out / detach-to-desktop glyph
                c.stroke_rounded_rect(cx - 5.5, cy - 5.0, 9.0, 8.5, 1.8, 1.25, *col);
                c.line(cx + 0.5, cy + 0.5, cx + 6.0, cy + 5.5, 1.35, *col);
                c.line(cx + 2.5, cy + 5.5, cx + 6.0, cy + 5.5, 1.35, *col);
                c.line(cx + 6.0, cy + 2.0, cx + 6.0, cy + 5.5, 1.35, *col);
            }
            "pin" => {
                // Floating always-on-top pin glyph
                c.fill_circle(cx, cy + 2.2, 3.2, *col);
                c.line(cx, cy - 1.0, cx, cy - 6.0, 1.5, *col);
                c.line(cx - 4.0, cy - 0.5, cx + 4.0, cy - 0.5, 1.3, *col);
            }
            "close" => {
                c.line(cx - 4.2, cy - 4.2, cx + 4.2, cy + 4.2, 1.6, *col);
                c.line(cx - 4.2, cy + 4.2, cx + 4.2, cy - 4.2, 1.6, *col);
            }
            _ => {
                c.draw_vector_icon(icon, cx, cy, 14.0, *col);
            }
        }
        hits.push(HitRegion {
            rect,
            action: act.clone(),
        });
    }
}

fn draw_app_badge(c: &Canvas, x: f64, y: f64, name: &str, col: Rgba) {
    c.fill_rounded_rect(x, y - 2.0, 14.0, 14.0, 3.5, col.with_alpha(0.24));
    c.stroke_rounded_rect(x, y - 2.0, 14.0, 14.0, 3.5, 0.7, col.with_alpha(0.55));
    let ch = name.chars().next().unwrap_or('•').to_ascii_uppercase().to_string();
    c.draw_text_center(&ch, x + 7.0, y + 1.5, 8.2, false, true, col);
}

fn draw_process_card(
    c: &Canvas,
    pal: &ThemePalette,
    x: f64,
    top_y: f64,
    w: f64,
    title: &str,
    rows: &[(String, String, f64, Rgba)],
) -> f64 {
    let card_h = 26.0 + rows.len().max(1) as f64 * 20.0 + 6.0;
    let y0 = top_y - card_h;
    c.draw_glass_card(x, y0, w, card_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text(title, x + 12.0, top_y - 17.0, 9.8, true, pal.text_muted);

    if rows.is_empty() {
        c.draw_text("No active processes", x + 12.0, top_y - 35.0, 10.2, false, pal.text_secondary);
        return card_h;
    }

    for (i, (name, val, frac, col)) in rows.iter().enumerate() {
        let ry = top_y - 35.0 - i as f64 * 20.0;
        let bar_w = ((w - 24.0) * frac.clamp(0.0, 1.0)).max(2.0);
        c.fill_rounded_rect(x + 12.0, ry - 3.0, bar_w, 15.0, 4.0, col.with_alpha(0.11));
        draw_app_badge(c, x + 12.0, ry, name, *col);
        let trunc: String = name.chars().take(22).collect();
        c.draw_text(&trunc, x + 31.0, ry, 10.8, false, pal.text_primary);
        c.draw_text_right(val, x + w - 12.0, ry, 10.2, true, true, pal.text_primary);
    }
    card_h
}

pub fn render_panel(
    kind: PanelKind,
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    db: Option<&HistoryStore>,
    cfg: &AppConfig,
    ui: &PanelUiState,
) -> Option<RenderedPanel> {
    let pal = cfg.theme.palette();
    match kind {
        PanelKind::Cpu => render_cpu_panel(snap, hist, db, cfg, ui, &pal),
        PanelKind::Memory => render_memory_panel(snap, hist, db, cfg, ui, &pal),
        PanelKind::Disks => render_disks_panel(snap, hist, db, cfg, ui, &pal),
        PanelKind::Network => render_network_panel(snap, hist, db, cfg, ui, &pal),
        PanelKind::Sensors => render_sensors_panel(snap, hist, db, cfg, ui, &pal),
        PanelKind::Battery => render_battery_panel(snap, hist, db, cfg, ui, &pal),
        PanelKind::Time => render_time_panel(snap, cfg, ui, &pal),
        PanelKind::Astronomy => render_astronomy_panel(snap, cfg, ui, &pal),
        PanelKind::Weather => render_weather_panel(snap, cfg, ui, &pal),
        PanelKind::Combined => render_combined_panel(snap, hist, db, cfg, ui, &pal),
    }
}

// ---------------------------------------------------------------------------
// 1. CPU & GPU PANEL (Screenshot 1 Parity!)
// ---------------------------------------------------------------------------
fn render_cpu_panel(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    db: Option<&HistoryStore>,
    cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = PANEL_WIDTH;
    let proc_n = snap.processes.top_cpu.len().min(cfg.process_count.clamp(2, 6));
    let gpu_proc_n = snap.gpu.top_processes.len().min(2);
    let cpu_card_h = 98.0;
    let cores_card_h = 84.0;
    let proc_card_h = 26.0 + proc_n.max(1) as f64 * 20.0 + 6.0;
    let gpu_card_h = 104.0 + gpu_proc_n as f64 * 20.0;
    let load_h = 34.0;
    let uptime_h = 34.0;
    let h = 12.0 + cpu_card_h + 8.0 + cores_card_h + 8.0 + proc_card_h + 8.0 + gpu_card_h + 8.0 + load_h + 8.0 + uptime_h + 12.0 + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let mut flyouts = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    // 1. CPU Stacked Histogram Card (Blue User + Pink System + Live Temp!)
    let cpu_card_rect = CGRect::new(10.0, y - cpu_card_h, w - 20.0, cpu_card_h);
    c.draw_glass_card(10.0, y - cpu_card_h, w - 20.0, cpu_card_h, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut flyouts, ui, pal, cpu_card_rect, DetailChartKind::CpuHistory);
    c.draw_text("CPU", 22.0, y - 18.0, 10.5, true, pal.text_muted);
    if let Some(t) = snap.sensors.cpu_temp_c {
        c.draw_mono(&cfg.format_temp_short(t), 52.0, y - 18.0, 10.5, true, pal.text_primary);
    }
    draw_range_selector(&c, &mut hits, ui, pal, w - 20.0, y - 22.0);

    let series: Vec<(f64, f64)> = if ui.history_range == HistoryRange::Live {
        hist.cpu.iter().copied().collect()
    } else if let Some(store) = db {
        let s = store.query_cpu_series(ui.history_range, snap.timestamp.timestamp(), 60);
        if s.is_empty() { hist.cpu.iter().copied().collect() } else { s }
    } else {
        hist.cpu.iter().copied().collect()
    };

    let chart_rect = CGRect::new(20.0, y - cpu_card_h + 24.0, w - 40.0, 44.0);
    c.fill_rounded_rect(chart_rect.origin.x, chart_rect.origin.y, chart_rect.size.width, chart_rect.size.height, 4.0, pal.well_bg);
    c.draw_stacked_histogram(chart_rect, &series, 56, pal.cpu_user, pal.cpu_sys);
    let totals: Vec<f64> = series.iter().map(|&(u, s)| (u + s).min(100.0)).collect();
    draw_chart_hover_overlay(&c, ui, pal, chart_rect, &totals, 100.0, pal.cpu_user, |v| {
        format!("{:.1}% CPU", v)
    });

    // Footer legend: ● User 22%   ● System 17%
    c.fill_circle(25.0, y - cpu_card_h + 12.0, 3.6, pal.cpu_user);
    c.draw_text("User", 34.0, y - cpu_card_h + 8.5, 10.5, false, pal.text_secondary);
    c.draw_mono(&format!("{:.0}%", snap.cpu.user_pct.round()), 134.0, y - cpu_card_h + 8.5, 10.5, true, pal.text_primary);
    c.fill_circle(176.0, y - cpu_card_h + 12.0, 3.6, pal.cpu_sys);
    c.draw_text("System", 185.0, y - cpu_card_h + 8.5, 10.5, false, pal.text_secondary);
    c.draw_text_right(
        &format!("{:.0}%", snap.cpu.system_pct.round()),
        w - 22.0,
        y - cpu_card_h + 8.5,
        10.5,
        true,
        true,
        pal.text_primary,
    );
    y -= cpu_card_h + 8.0;

    // 2. Per-Core Glowing Ring Row (Screenshot 1!)
    let cores_card_rect = CGRect::new(10.0, y - cores_card_h, w - 20.0, cores_card_h);
    c.draw_glass_card(10.0, y - cores_card_h, w - 20.0, cores_card_h, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut flyouts, ui, pal, cores_card_rect, DetailChartKind::CpuCores);
    let max_rings = snap.cpu.cores.len().clamp(1, 18);
    let row_w = w - 44.0;
    let slot = row_w / max_rings as f64;
    let radius = (slot * 0.36).clamp(5.0, 8.5);
    let ring_y = y - 22.0;

    let mut p_sum = 0.0;
    let mut p_cnt = 0usize;
    let mut e_sum = 0.0;
    let mut e_cnt = 0usize;

    // Display Performance cores (pink) on left, Efficiency cores (blue) on right — matching Screenshot 1!
    let mut ordered_cores: Vec<_> = snap.cpu.cores.iter().filter(|co| !co.is_efficiency).collect();
    ordered_cores.extend(snap.cpu.cores.iter().filter(|co| co.is_efficiency));

    for (i, core) in ordered_cores.iter().take(max_rings).enumerate() {
        let cx = 22.0 + (i as f64 + 0.5) * slot;
        let col = if core.is_efficiency { pal.ecore } else { pal.pcore };
        c.draw_ring_gauge(
            cx,
            ring_y,
            radius,
            2.4,
            (core.total_pct / 100.0).max(0.12),
            col.with_alpha(0.24),
            col,
        );
        if core.is_efficiency {
            e_sum += core.total_pct;
            e_cnt += 1;
        } else {
            p_sum += core.total_pct;
            p_cnt += 1;
        }
    }
    let p_avg = if p_cnt > 0 { p_sum / p_cnt as f64 } else { snap.cpu.total_pct };
    let e_avg = if e_cnt > 0 { e_sum / e_cnt as f64 } else { 0.0 };

    c.fill_circle(25.0, y - 50.0, 3.6, pal.pcore);
    c.draw_text(
        &format!("Performance Cores ({p_cnt})"),
        34.0,
        y - 53.5,
        10.5,
        false,
        pal.text_secondary,
    );
    c.draw_text_right(&format!("{:.0}%", p_avg.round()), w - 22.0, y - 53.5, 10.5, true, true, pal.text_primary);

    c.fill_circle(25.0, y - 70.0, 3.6, pal.ecore);
    c.draw_text(
        &format!("Efficiency Cores ({e_cnt})"),
        34.0,
        y - 73.5,
        10.5,
        false,
        pal.text_secondary,
    );
    c.draw_text_right(&format!("{:.0}%", e_avg.round()), w - 22.0, y - 73.5, 10.5, true, true, pal.text_primary);
    y -= cores_card_h + 8.0;

    // 3. CPU Processes Card
    let max_cpu = snap.processes.top_cpu.first().map(|p| p.cpu_pct.max(100.0)).unwrap_or(100.0);
    let rows: Vec<_> = snap
        .processes
        .top_cpu
        .iter()
        .take(proc_n)
        .map(|p| (p.name.clone(), format!("{:4.1}%", p.cpu_pct), p.cpu_pct / max_cpu, pal.cpu_user))
        .collect();
    draw_process_card(&c, pal, 10.0, y, w - 20.0, "CPU PROCESSES", &rows);
    y -= proc_card_h + 8.0;

    // 4. GPU 4-Ring Gauge Card (GPU | MEM | TMP | FPS) + Top GPU Processes! (Screenshot 1!)
    let gpu_card_rect = CGRect::new(10.0, y - gpu_card_h, w - 20.0, gpu_card_h);
    c.draw_glass_card(10.0, y - gpu_card_h, w - 20.0, gpu_card_h, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut flyouts, ui, pal, gpu_card_rect, DetailChartKind::GpuHistory);
    let gpu_name = snap.gpu.devices.first().map(|g| g.name.as_str()).unwrap_or("GPU");
    let fps = display_refresh_fps();
    c.draw_text(&format!("GPU · {gpu_name}"), 22.0, y - 18.0, 9.8, true, pal.text_muted);
    c.draw_text_right(&format!("{fps} FPS"), w - 22.0, y - 18.0, 10.0, true, true, pal.text_primary);

    let gpu_util = snap.gpu.primary_utilization_pct;
    let gpu_mem_pct = snap
        .gpu
        .devices
        .first()
        .map(|g| {
            if snap.memory.total_bytes > 0 {
                (g.in_use_memory_bytes as f64 / snap.memory.total_bytes as f64 * 100.0).clamp(0.0, 100.0)
            } else {
                0.0
            }
        })
        .unwrap_or(0.0);
    let gpu_temp = snap.sensors.gpu_temp_c.or(snap.sensors.cpu_temp_c).unwrap_or(35.0);
    let gpu_rend = snap.gpu.devices.first().map(|g| g.renderer_utilization_pct).unwrap_or(0.0);

    let rings = [
        (format!("{:.0}%", gpu_util.round()), "GPU", gpu_util / 100.0, pal.cpu_user),
        (format!("{:.0}%", gpu_mem_pct.round()), "MEM", gpu_mem_pct / 100.0, pal.cpu_user),
        (cfg.format_temp_short(gpu_temp), "TMP", (gpu_temp / 105.0).clamp(0.0, 1.0), pal.cpu_sys),
        (format!("{:.0}%", gpu_rend.round()), "REND", gpu_rend / 100.0, pal.gpu),
    ];
    let r_slot = (w - 36.0) / 4.0;
    let r_cy = y - 60.0;
    for (i, (val, lbl, frac, col)) in rings.iter().enumerate() {
        let cx = 18.0 + (i as f64 + 0.5) * r_slot;
        c.draw_ring_gauge(cx, r_cy, 25.0, 4.0, *frac, pal.well_bg, *col);
        c.draw_text_center(val, cx, r_cy + 1.5, 11.2, true, true, pal.text_primary);
        c.draw_text_center(lbl, cx, r_cy - 11.5, 7.8, false, true, pal.text_secondary);
    }

    for (i, gp) in snap.gpu.top_processes.iter().take(gpu_proc_n).enumerate() {
        let gy = y - 104.0 - i as f64 * 20.0;
        draw_app_badge(&c, 22.0, gy, &gp.name, pal.gpu);
        c.draw_text(&gp.name.chars().take(22).collect::<String>(), 41.0, gy, 10.5, false, pal.text_primary);
        c.draw_text_right(&format!("{:4.1}%", gp.gpu_pct), w - 22.0, gy, 10.2, true, true, pal.text_primary);
    }
    y -= gpu_card_h + 8.0;

    // 5. LOAD & UPTIME Rows (Screenshot 1!)
    c.draw_glass_card(10.0, y - load_h, w - 20.0, load_h, 9.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("LOAD", 22.0, y - 21.0, 10.2, true, pal.text_muted);
    c.draw_text_right(
        &format!("{:.2}  {:.2}  {:.2}", snap.cpu.load_1m, snap.cpu.load_5m, snap.cpu.load_15m),
        w - 22.0,
        y - 21.0,
        10.8,
        true,
        true,
        pal.text_primary,
    );
    y -= load_h + 8.0;

    c.draw_glass_card(10.0, y - uptime_h, w - 20.0, uptime_h, 9.0, pal.card_bg, pal.border, pal.specular);
    let freq_tag = snap
        .cpu
        .frequency_mhz
        .map(|m| format!(" · {:.2} GHz", m / 1000.0))
        .unwrap_or_default();
    c.draw_text("UPTIME", 22.0, y - 21.0, 10.2, true, pal.text_muted);
    let up_detail = if snap.processes.total_threads > 0 {
        format!(
            "{} · {}p/{}t{}",
            format_uptime(snap.cpu.uptime_secs),
            snap.processes.total_processes,
            snap.processes.total_threads,
            freq_tag
        )
    } else {
        format!("{}{}", format_uptime(snap.cpu.uptime_secs), freq_tag)
    };
    c.draw_text_right(
        &up_detail,
        w - 22.0,
        y - 21.0,
        10.2,
        false,
        true,
        pal.text_primary,
    );

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts,
        width: w,
        height: h,
    })
}

// ---------------------------------------------------------------------------
// 2. MEMORY PANEL (Screenshot 3 Parity: Dual Rings + Multi-Segment Ring!)
// ---------------------------------------------------------------------------
fn render_memory_panel(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    db: Option<&HistoryStore>,
    cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = PANEL_WIDTH;
    let m = &snap.memory;
    let proc_n = snap.processes.top_memory.len().min(cfg.process_count.clamp(2, 6));
    let rings_h = 196.0;
    let hist_h = 84.0;
    let proc_h = 26.0 + proc_n.max(1) as f64 * 20.0 + 6.0;
    let pages_h = 48.0;
    let swap_h = 46.0;
    let h = 12.0 + rings_h + 8.0 + hist_h + 8.0 + proc_h + 8.0 + pages_h + 8.0 + swap_h + 12.0 + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let mut flyouts = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    // Dual Large Rings + Breakdown Rows Card (Screenshot 3!)
    let mem_rings_rect = CGRect::new(10.0, y - rings_h, w - 20.0, rings_h);
    c.draw_glass_card(10.0, y - rings_h, w - 20.0, rings_h, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut flyouts, ui, pal, mem_rings_rect, DetailChartKind::MemoryPressure);
    let p_col = match m.pressure_level {
        PressureLevel::Normal => pal.cpu_user,
        PressureLevel::Warning => pal.warn,
        PressureLevel::Critical => pal.crit,
    };
    let r_cy = y - 56.0;
    // Left Ring: PRESSURE
    c.draw_ring_gauge(w * 0.28, r_cy, 40.0, 5.5, m.pressure_pct / 100.0, pal.well_bg, p_col);
    c.draw_text_center(&format!("{:.0}%", m.pressure_pct.round()), w * 0.28, r_cy + 1.0, 17.0, true, true, pal.text_primary);
    c.draw_text_center("PRESSURE", w * 0.28, r_cy - 14.0, 8.2, false, true, pal.text_secondary);

    // Right Ring: Multi-segment MEMORY (App blue + Wired pink + Compressed gold!)
    let t = m.total_bytes.max(1) as f64;
    c.draw_multi_segment_ring(
        w * 0.72,
        r_cy,
        40.0,
        5.5,
        pal.well_bg,
        &[
            (m.app_bytes as f64 / t, pal.mem_app),
            (m.wired_bytes as f64 / t, pal.mem_wired),
            (m.compressed_bytes as f64 / t, pal.mem_comp),
        ],
    );
    c.draw_text_center(&format!("{:.0}%", m.used_pct.round()), w * 0.72, r_cy + 1.0, 17.0, true, true, pal.text_primary);
    c.draw_text_center("MEMORY", w * 0.72, r_cy - 14.0, 8.2, false, true, pal.text_secondary);

    // 4 Breakdown rows (● App, ● Wired, ● Compressed, ● Free)
    let breakdown = [
        ("App", format_bytes(m.app_bytes), pal.mem_app),
        ("Wired", format_bytes(m.wired_bytes), pal.mem_wired),
        ("Compressed", format_bytes(m.compressed_bytes), pal.mem_comp),
        ("Free", format_bytes(m.free_bytes), pal.text_muted),
    ];
    for (i, (lbl, val, col)) in breakdown.iter().enumerate() {
        let ry = y - 120.0 - i as f64 * 19.0;
        c.fill_circle(24.0, ry + 3.5, 3.4, *col);
        c.draw_text(lbl, 34.0, ry, 10.6, false, pal.text_secondary);
        c.draw_text_right(val, w - 22.0, ry, 10.5, true, true, pal.text_primary);
    }
    y -= rings_h + 8.0;

    // Pressure History Chart
    let mem_hist_rect = CGRect::new(10.0, y - hist_h, w - 20.0, hist_h);
    c.draw_glass_card(10.0, y - hist_h, w - 20.0, hist_h, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut flyouts, ui, pal, mem_hist_rect, DetailChartKind::MemoryPressure);
    c.draw_text("PRESSURE HISTORY", 22.0, y - 18.0, 9.5, true, pal.text_muted);
    draw_range_selector(&c, &mut hits, ui, pal, w - 20.0, y - 22.0);
    let series: Vec<f64> = if ui.history_range == HistoryRange::Live {
        hist.memory_pressure.iter().copied().collect()
    } else if let Some(store) = db {
        let s = store.query_memory_pressure_series(ui.history_range, snap.timestamp.timestamp(), 60);
        if s.is_empty() { hist.memory_pressure.iter().copied().collect() } else { s }
    } else {
        hist.memory_pressure.iter().copied().collect()
    };
    let chart_rect = CGRect::new(20.0, y - hist_h + 10.0, w - 40.0, 44.0);
    c.fill_rounded_rect(chart_rect.origin.x, chart_rect.origin.y, chart_rect.size.width, chart_rect.size.height, 4.0, pal.well_bg);
    c.draw_smooth_area_chart(chart_rect, &series, 100.0, p_col, 0.36);
    draw_chart_hover_overlay(&c, ui, pal, chart_rect, &series, 100.0, p_col, |v| {
        format!("{:.0}% Press", v)
    });
    y -= hist_h + 8.0;

    // Processes Card
    let max_m = snap.processes.top_memory.first().map(|p| p.memory_bytes.max(1) as f64).unwrap_or(1.0);
    let rows: Vec<_> = snap
        .processes
        .top_memory
        .iter()
        .take(proc_n)
        .map(|p| (p.name.clone(), format_bytes(p.memory_bytes), p.memory_bytes as f64 / max_m, pal.mem_app))
        .collect();
    draw_process_card(&c, pal, 10.0, y, w - 20.0, "PROCESSES", &rows);
    y -= proc_h + 8.0;

    // Page Ins / Page Outs Card
    c.draw_glass_card(10.0, y - pages_h, w - 20.0, pages_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("Page Ins", 22.0, y - 19.0, 10.5, false, pal.text_secondary);
    c.draw_text_right(&format!("{} ({:.0}/s)", m.pageins, m.pageins_per_sec), w - 22.0, y - 19.0, 10.2, true, true, pal.text_primary);
    c.draw_text("Page Outs", 22.0, y - 38.0, 10.5, false, pal.text_secondary);
    c.draw_text_right(&format!("{} ({:.0}/s)", m.pageouts, m.pageouts_per_sec), w - 22.0, y - 38.0, 10.2, true, true, pal.text_primary);
    y -= pages_h + 8.0;

    // SWAP Card
    c.draw_glass_card(10.0, y - swap_h, w - 20.0, swap_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("SWAP", 22.0, y - 18.0, 10.0, true, pal.text_muted);
    c.draw_text_right(
        &format!("{} of {}", format_bytes(m.swap_used_bytes), format_bytes(m.swap_total_bytes)),
        w - 22.0,
        y - 18.0,
        10.2,
        true,
        true,
        pal.text_primary,
    );
    let sw_frac = if m.swap_total_bytes > 0 {
        m.swap_used_bytes as f64 / m.swap_total_bytes as f64
    } else {
        0.0
    };
    c.draw_segmented_bar(22.0, y - 36.0, w - 44.0, 7.0, pal.well_bg, &[(sw_frac, pal.cpu_user)]);

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts,
        width: w,
        height: h,
    })
}

// ---------------------------------------------------------------------------
// 3. DISKS PANEL (Screenshot 4 Parity: Ring Volumes + Centered Mirrored Waveform!)
// ---------------------------------------------------------------------------
fn render_disks_panel(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    db: Option<&HistoryStore>,
    cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = PANEL_WIDTH;
    let vols: Vec<_> = snap.disks.volumes.iter().take(4).collect();
    let vols_h = 12.0 + vols.len().max(1) as f64 * 40.0;
    let wave_h = 136.0;
    let smart_n = snap.disks.smart_drives.len().min(2);
    let smart_h = if smart_n > 0 { 26.0 + smart_n as f64 * 20.0 + 6.0 } else { 0.0 };
    let proc_n = snap.processes.top_disk.len().min(4);
    let proc_h = 26.0 + proc_n.max(1) as f64 * 20.0 + 6.0;
    let h = 12.0 + vols_h + 8.0 + wave_h + 8.0 + if smart_h > 0.0 { smart_h + 8.0 } else { 0.0 } + proc_h + 12.0 + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let mut flyouts = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    // 1. Volumes Card with Circular % Ring Badges (Screenshot 4!)
    c.draw_glass_card(10.0, y - vols_h, w - 20.0, vols_h, 10.0, pal.card_bg, pal.border, pal.specular);
    for (i, v) in vols.iter().enumerate() {
        let ry = y - 26.0 - i as f64 * 40.0;
        let right_lim = if v.is_removable { w - 72.0 } else { w - 20.0 };
        let row_rect = CGRect::new(16.0, ry - 16.0, right_lim - 16.0, 34.0);
        if hovered(ui, row_rect) {
            c.fill_rounded_rect(row_rect.origin.x, row_rect.origin.y, row_rect.size.width, row_rect.size.height, 6.0, pal.card_hover);
        }
        hits.push(HitRegion {
            rect: row_rect,
            action: UiAction::RevealPath(v.mount_point.clone()),
        });

        let ring_col = if v.used_pct >= 90.0 {
            pal.crit
        } else if v.used_pct >= 75.0 {
            pal.warn
        } else {
            pal.cpu_user
        };
        c.draw_ring_gauge(34.0, ry, 13.0, 2.4, v.used_pct / 100.0, pal.well_bg, ring_col);
        c.draw_text_center(&format!("{:.0}", v.used_pct.round()), 34.0, ry - 3.5, 8.8, true, true, pal.text_primary);

        c.draw_text(&v.name.chars().take(20).collect::<String>(), 56.0, ry + 3.0, 11.2, true, pal.text_primary);
        c.draw_text(
            &format!("{} available · {}", format_bytes(v.free_bytes), v.fs_type),
            56.0,
            ry - 11.0,
            9.5,
            false,
            pal.text_secondary,
        );

        if v.is_removable {
            draw_pill_button(
                &c,
                &mut hits,
                ui,
                pal,
                CGRect::new(w - 66.0, ry - 10.0, 44.0, 20.0),
                "Eject",
                false,
                UiAction::EjectVolume(v.mount_point.clone()),
            );
        }
    }
    y -= vols_h + 8.0;

    // 2. Centered Mirrored Disk Activity Waveform Card (Screenshot 4!)
    let disk_wave_rect = CGRect::new(10.0, y - wave_h, w - 20.0, wave_h);
    c.draw_glass_card(10.0, y - wave_h, w - 20.0, wave_h, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut flyouts, ui, pal, disk_wave_rect, DetailChartKind::DiskActivity);
    draw_range_selector(&c, &mut hits, ui, pal, w - 20.0, y - 22.0);
    c.draw_text("ACTIVITY", 22.0, y - 18.0, 9.8, true, pal.text_muted);

    // Dual large speed headers
    c.draw_text_center(
        &format_rate(snap.disks.activity.read_bytes_per_sec),
        w * 0.28,
        y - 41.0,
        14.0,
        true,
        true,
        pal.text_primary,
    );
    c.fill_circle(w * 0.28 - 22.0, y - 50.0, 3.2, pal.disk_read);
    c.draw_text("Read", w * 0.28 - 14.0, y - 53.5, 9.8, false, pal.text_secondary);

    c.draw_text_center(
        &format_rate(snap.disks.activity.write_bytes_per_sec),
        w * 0.72,
        y - 41.0,
        14.0,
        true,
        true,
        pal.text_primary,
    );
    c.fill_circle(w * 0.72 - 22.0, y - 50.0, 3.2, pal.disk_write);
    c.draw_text("Write", w * 0.72 - 14.0, y - 53.5, 9.8, false, pal.text_secondary);

    let series: Vec<(f64, f64)> = if ui.history_range == HistoryRange::Live {
        hist.disk_io.iter().copied().collect()
    } else if let Some(store) = db {
        let s = store.query_disk_series(ui.history_range, snap.timestamp.timestamp(), 60);
        if s.is_empty() { hist.disk_io.iter().copied().collect() } else { s }
    } else {
        hist.disk_io.iter().copied().collect()
    };
    let peak = series.iter().map(|&(a, b)| a.max(b)).fold(1024.0 * 64.0, f64::max);
    let wrect = CGRect::new(20.0, y - wave_h + 24.0, w - 40.0, 50.0);
    c.fill_rounded_rect(wrect.origin.x, wrect.origin.y, wrect.size.width, wrect.size.height, 4.0, pal.well_bg);
    if cfg.centered_waveforms {
        c.draw_centered_mirrored_waveform(wrect, &series, peak, 56, pal.disk_read, pal.disk_write, pal.grid);
    } else {
        let rs: Vec<f64> = series.iter().map(|&(a, _)| a).collect();
        let ws: Vec<f64> = series.iter().map(|&(_, b)| b).collect();
        c.draw_smooth_area_chart(wrect, &rs, peak, pal.disk_read, 0.35);
        c.draw_smooth_area_chart(wrect, &ws, peak, pal.disk_write, 0.30);
    }
    let rs: Vec<f64> = series.iter().map(|&(a, _)| a).collect();
    draw_chart_hover_overlay(&c, ui, pal, wrect, &rs, peak, pal.disk_read, |v| {
        format!("R {}", format_rate(v))
    });

    c.draw_mono(
        &format!("Peak {}", format_rate(peak)),
        22.0,
        y - wave_h + 8.0,
        9.0,
        false,
        pal.text_secondary,
    );
    let avg_lat = snap
        .disks
        .activity
        .read_latency_ms
        .max(snap.disks.activity.write_latency_ms);
    let iops_str = if avg_lat > 0.05 {
        format!(
            "IOPS R:{:.0} W:{:.0} · {:.1}ms",
            snap.disks.activity.read_iops, snap.disks.activity.write_iops, avg_lat
        )
    } else {
        format!(
            "IOPS R:{:.0} W:{:.0}",
            snap.disks.activity.read_iops, snap.disks.activity.write_iops
        )
    };
    c.draw_text_right(
        &iops_str,
        w - 22.0,
        y - wave_h + 8.0,
        9.0,
        true,
        false,
        pal.text_secondary,
    );
    y -= wave_h + 8.0;

    // 3. SMART Health Card
    if smart_n > 0 {
        c.draw_glass_card(10.0, y - smart_h, w - 20.0, smart_h, 10.0, pal.card_bg, pal.border, pal.specular);
        c.draw_text("DRIVE HEALTH · SMART", 22.0, y - 17.0, 9.5, true, pal.text_muted);
        for (i, d) in snap.disks.smart_drives.iter().take(smart_n).enumerate() {
            let sy = y - 35.0 - i as f64 * 20.0;
            c.draw_text(
                &format!("{} ({})", d.model.chars().take(22).collect::<String>(), d.protocol),
                22.0,
                sy,
                10.2,
                false,
                pal.text_primary,
            );
            c.draw_text_right(&d.status, w - 22.0, sy, 9.8, true, true, pal.good);
        }
        y -= smart_h + 8.0;
    }

    // 4. Processes Card
    let max_d = snap.processes.top_disk.first().map(|p| (p.disk_read_bytes_per_sec + p.disk_write_bytes_per_sec).max(1024.0)).unwrap_or(1024.0);
    let rows: Vec<_> = snap
        .processes
        .top_disk
        .iter()
        .take(proc_n)
        .map(|p| {
            let io = p.disk_read_bytes_per_sec + p.disk_write_bytes_per_sec;
            (p.name.clone(), format_rate(io), io / max_d, pal.disk_read)
        })
        .collect();
    draw_process_card(&c, pal, 10.0, y, w - 20.0, "PROCESSES", &rows);

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts,
        width: w,
        height: h,
    })
}

// ---------------------------------------------------------------------------
// 4. NETWORK PANEL (Screenshot 5 Parity: Centered Mirrored Waveform + Wi-Fi + IP + Ping + Procs!)
// ---------------------------------------------------------------------------
fn render_network_panel(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    db: Option<&HistoryStore>,
    cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = PANEL_WIDTH;
    let wave_h = 138.0;
    let wifi_h = if snap.network.wifi.connected { 46.0 } else { 0.0 };
    let ip_h = 74.0;
    let has_sockets = snap.network.sockets.tcp_established > 0
        || snap.network.sockets.tcp_listen > 0
        || snap.network.sockets.udp_sockets > 0;
    let ping_h = if has_sockets { 52.0 } else { 36.0 };
    let iface_n = snap.network.interfaces.len().min(3);
    let iface_h = 26.0 + iface_n.max(1) as f64 * 20.0 + 6.0;
    let proc_n = snap.network.top_processes.len().min(3);
    let proc_h = if proc_n > 0 { 26.0 + proc_n as f64 * 20.0 + 6.0 } else { 0.0 };

    let h = 12.0
        + wave_h
        + 8.0
        + if wifi_h > 0.0 { wifi_h + 8.0 } else { 0.0 }
        + ip_h
        + 8.0
        + ping_h
        + 8.0
        + iface_h
        + if proc_h > 0.0 { 8.0 + proc_h } else { 0.0 }
        + 12.0
        + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let mut flyouts = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    // 1. Centered Mirrored Bandwidth Waveform Card (Screenshot 5!)
    let net_wave_rect = CGRect::new(10.0, y - wave_h, w - 20.0, wave_h);
    c.draw_glass_card(10.0, y - wave_h, w - 20.0, wave_h, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut flyouts, ui, pal, net_wave_rect, DetailChartKind::NetworkBandwidth);
    let prim_name = snap.network.primary_interface.as_deref().unwrap_or("Automatic");
    c.draw_text(&format!("NETWORK · {prim_name}"), 22.0, y - 18.0, 9.6, true, pal.text_muted);
    draw_range_selector(&c, &mut hits, ui, pal, w - 20.0, y - 22.0);

    c.draw_text_center(
        &format_rate(snap.network.total_tx_bytes_per_sec),
        w * 0.28,
        y - 42.0,
        14.0,
        true,
        true,
        pal.text_primary,
    );
    c.fill_circle(w * 0.28 - 26.0, y - 51.0, 3.2, pal.net_up);
    c.draw_text("Upload", w * 0.28 - 18.0, y - 54.5, 9.8, false, pal.text_secondary);

    c.draw_text_center(
        &format_rate(snap.network.total_rx_bytes_per_sec),
        w * 0.72,
        y - 42.0,
        14.0,
        true,
        true,
        pal.text_primary,
    );
    c.fill_circle(w * 0.72 - 32.0, y - 51.0, 3.2, pal.net_down);
    c.draw_text("Download", w * 0.72 - 24.0, y - 54.5, 9.8, false, pal.text_secondary);

    let series_dn_up: Vec<(f64, f64)> = if ui.history_range == HistoryRange::Live {
        hist.network.iter().copied().collect()
    } else if let Some(store) = db {
        let s = store.query_network_series(ui.history_range, snap.timestamp.timestamp(), 60);
        if s.is_empty() { hist.network.iter().copied().collect() } else { s }
    } else {
        hist.network.iter().copied().collect()
    };
    let series_up_dn: Vec<(f64, f64)> = series_dn_up.iter().map(|&(dn, up)| (up, dn)).collect();
    let peak = series_dn_up.iter().map(|&(a, b)| a.max(b)).fold(1024.0 * 16.0, f64::max);

    let wrect = CGRect::new(20.0, y - wave_h + 24.0, w - 40.0, 50.0);
    c.fill_rounded_rect(wrect.origin.x, wrect.origin.y, wrect.size.width, wrect.size.height, 4.0, pal.well_bg);
    if cfg.centered_waveforms {
        c.draw_centered_mirrored_waveform(wrect, &series_up_dn, peak, 56, pal.net_up, pal.net_down, pal.grid);
    } else {
        let ds: Vec<f64> = series_dn_up.iter().map(|&(a, _)| a).collect();
        let us: Vec<f64> = series_dn_up.iter().map(|&(_, b)| b).collect();
        c.draw_smooth_area_chart(wrect, &ds, peak, pal.net_down, 0.36);
        c.draw_smooth_area_chart(wrect, &us, peak, pal.net_up, 0.30);
    }
    let ds: Vec<f64> = series_dn_up.iter().map(|&(a, _)| a).collect();
    draw_chart_hover_overlay(&c, ui, pal, wrect, &ds, peak, pal.net_down, |v| {
        format!("↓ {}", format_rate(v))
    });

    let primary_totals = snap.network.interfaces.iter().find(|i| i.is_primary);
    c.draw_mono(
        &format!(
            "Up {}",
            primary_totals.map(|i| format_bytes(i.total_tx_bytes)).unwrap_or_else(|| "—".into())
        ),
        22.0,
        y - wave_h + 8.0,
        9.0,
        false,
        pal.text_secondary,
    );
    c.draw_text_right(
        &format!(
            "Down {}",
            primary_totals.map(|i| format_bytes(i.total_rx_bytes)).unwrap_or_else(|| "—".into())
        ),
        w - 22.0,
        y - wave_h + 8.0,
        9.0,
        true,
        false,
        pal.text_secondary,
    );
    y -= wave_h + 8.0;

    // 2. Wi-Fi Card (when connected)
    if snap.network.wifi.connected {
        let wf = &snap.network.wifi;
        c.draw_glass_card(10.0, y - wifi_h, w - 20.0, wifi_h, 10.0, pal.card_bg, pal.border, pal.specular);
        let ssid = wf.ssid.as_deref().unwrap_or("Wi-Fi");
        c.draw_text("WI-FI", 22.0, y - 18.0, 9.5, true, pal.text_muted);
        c.draw_text_right(ssid, w - 52.0, y - 18.0, 10.5, false, true, pal.text_primary);
        let rssi = wf.rssi_dbm.unwrap_or(-65);
        let bars = if rssi >= -55 { 4 } else if rssi >= -67 { 3 } else if rssi >= -78 { 2 } else { 1 };
        for b in 0..4 {
            let bx = w - 42.0 + b as f64 * 5.0;
            let bh = 4.0 + b as f64 * 2.6;
            c.fill_rounded_rect(bx, y - 20.0, 3.2, bh, 1.2, if b < bars { pal.good } else { pal.well_bg });
        }
        let noise = wf.noise_dbm.unwrap_or(-90);
        let snr = rssi - noise;
        c.draw_mono(
            &format!("{} dBm · SNR {} dB · {:.0} Mbps", rssi, snr, wf.tx_rate_mbps.unwrap_or(0.0)),
            22.0,
            y - 36.0,
            9.0,
            false,
            pal.text_secondary,
        );
        y -= wifi_h + 8.0;
    }

    // 3. IP Addresses Card (Public + Private + Click Copy)
    c.draw_glass_card(10.0, y - ip_h, w - 20.0, ip_h, 10.0, pal.card_bg, pal.border, pal.specular);
    let pub_ip = snap.network.public_ip.clone().unwrap_or_else(|| "Detecting…".into());
    let priv_ip = snap.network.interfaces.iter().find(|i| i.is_primary).and_then(|i| i.ipv4.clone()).unwrap_or_else(|| "—".into());

    c.draw_text("PUBLIC IP", 22.0, y - 24.0, 9.5, true, pal.text_muted);
    c.draw_mono(&pub_ip, 108.0, y - 24.0, 10.4, true, pal.text_primary);
    if snap.network.public_ip.is_some() {
        draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 64.0, y - 29.0, 44.0, 18.0), "Copy", false, UiAction::CopyText(pub_ip));
    }

    c.draw_text("PRIVATE IP", 22.0, y - 52.0, 9.5, true, pal.text_muted);
    c.draw_mono(&priv_ip, 108.0, y - 52.0, 10.4, true, pal.text_secondary);
    draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 64.0, y - 57.0, 44.0, 18.0), "Copy", false, UiAction::CopyText(priv_ip));
    if let Some(toast) = &ui.copied_toast {
        c.draw_text(toast, 22.0, y - 68.0, 8.5, true, pal.good);
    }
    y -= ip_h + 8.0;

    // 4. PING + Jitter + Active Sockets Row
    c.draw_glass_card(10.0, y - ping_h, w - 20.0, ping_h, 9.0, pal.card_bg, pal.border, pal.specular);
    let lat_col = match snap.network.ping.latency_ms {
        Some(ms) if ms < 40.0 => pal.good,
        Some(ms) if ms < 120.0 => pal.warn,
        Some(_) => pal.crit,
        None => pal.text_muted,
    };
    c.draw_text("PING", 22.0, y - 22.0, 9.8, true, pal.text_muted);
    c.fill_circle(64.0, y - 18.5, 4.0, lat_col);
    c.draw_mono(&snap.network.ping.host, 75.0, y - 22.0, 10.4, false, pal.text_primary);
    let lat_str = match (snap.network.ping.latency_ms, snap.network.ping.jitter_ms) {
        (Some(m), Some(j)) if j >= 0.1 => format!("{:.1} ms ±{:.1}", m, j),
        (Some(m), _) => format!("{:.1} ms", m),
        _ => "—".into(),
    };
    c.draw_text_right(&lat_str, w - 22.0, y - 22.0, 10.4, true, true, lat_col);
    if has_sockets {
        let sk = &snap.network.sockets;
        c.draw_text("SOCKETS", 22.0, y - 40.0, 8.8, true, pal.text_muted);
        c.draw_text_right(
            &format!("TCP {} est · {} listen · {} UDP", sk.tcp_established, sk.tcp_listen, sk.udp_sockets),
            w - 22.0,
            y - 40.0,
            9.0,
            true,
            false,
            pal.text_secondary,
        );
    }
    y -= ping_h + 8.0;

    // 5. Interfaces Card
    c.draw_glass_card(10.0, y - iface_h, w - 20.0, iface_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("INTERFACES", 22.0, y - 17.0, 9.5, true, pal.text_muted);
    for (i, iface) in snap.network.interfaces.iter().take(iface_n).enumerate() {
        let iy = y - 35.0 - i as f64 * 20.0;
        c.fill_circle(25.0, iy + 3.5, 3.0, if iface.is_primary { pal.good } else { pal.text_muted });
        c.draw_mono(&iface.name, 34.0, iy, 10.2, iface.is_primary, pal.text_primary);
        c.draw_mono(iface.ipv4.as_deref().unwrap_or("—"), 84.0, iy, 9.4, false, pal.text_secondary);
        c.draw_text_right(
            &format!("↑{} ↓{}", format_rate(iface.tx_bytes_per_sec).replace("/s", ""), format_rate(iface.rx_bytes_per_sec).replace("/s", "")),
            w - 22.0,
            iy,
            9.0,
            true,
            false,
            pal.text_secondary,
        );
    }
    y -= iface_h + 8.0;

    // 6. Top Network Processes
    if proc_n > 0 {
        let max_np = snap.network.top_processes.first().map(|p| (p.rx_bytes_per_sec + p.tx_bytes_per_sec).max(1024.0)).unwrap_or(1024.0);
        let rows: Vec<_> = snap
            .network
            .top_processes
            .iter()
            .take(proc_n)
            .map(|p| {
                let tot = p.rx_bytes_per_sec + p.tx_bytes_per_sec;
                (p.name.clone(), format_rate(tot), tot / max_np, pal.net_down)
            })
            .collect();
        draw_process_card(&c, pal, 10.0, y, w - 20.0, "PROCESSES", &rows);
    }

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts,
        width: w,
        height: h,
    })
}

// ---------------------------------------------------------------------------
// 5. SENSORS PANEL (Screenshot 6 Parity: 3 Large Rings CPU | GPU | FANS + Presets!)
// ---------------------------------------------------------------------------
fn render_sensors_panel(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    db: Option<&HistoryStore>,
    cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = PANEL_WIDTH;
    let rings_h = 98.0;
    let fans_h = if !snap.sensors.fans.is_empty() {
        26.0 + snap.sensors.fans.len() as f64 * 26.0 + 30.0
    } else {
        0.0
    };
    let pwr_n = snap.sensors.power_watts.len().min(4);
    let pwr_h = if pwr_n > 0 { 26.0 + pwr_n as f64 * 19.0 + 6.0 } else { 0.0 };
    let temp_n = match ui.sensor_tab {
        0 => snap.sensors.temperatures.len().clamp(1, 12),
        1 => snap.sensors.raw_temperatures.len().clamp(1, 10),
        _ => (snap.sensors.voltages.len() + snap.sensors.currents.len()).clamp(1, 8),
    };
    let temp_h = 26.0 + temp_n as f64 * 19.0 + 8.0;
    let hist_h = 74.0;
    let h = 12.0
        + rings_h
        + 8.0
        + hist_h
        + 8.0
        + if fans_h > 0.0 { fans_h + 8.0 } else { 0.0 }
        + if pwr_h > 0.0 { pwr_h + 8.0 } else { 0.0 }
        + temp_h
        + 12.0
        + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let mut flyouts = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    // 1. 3-Ring Hero Card: CPU ° | GPU ° | FANS % (Screenshot 6!)
    let sens_rings_rect = CGRect::new(10.0, y - rings_h, w - 20.0, rings_h);
    c.draw_glass_card(10.0, y - rings_h, w - 20.0, rings_h, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut flyouts, ui, pal, sens_rings_rect, DetailChartKind::SensorsTemp);
    let cpu_t = snap.sensors.cpu_temp_c.unwrap_or(35.0);
    let gpu_t = snap.sensors.gpu_temp_c.unwrap_or(cpu_t);
    let fan_pct = snap
        .sensors
        .fans
        .first()
        .map(|f| f.speed_pct())
        .unwrap_or(0.0);

    let r_cy = y - rings_h * 0.5;
    let trio = [
        ("CPU", cfg.format_temp_short(cpu_t), (cpu_t / 105.0).clamp(0.0, 1.0), pal.cpu_user),
        ("GPU", cfg.format_temp_short(gpu_t), (gpu_t / 105.0).clamp(0.0, 1.0), pal.cpu_sys),
        ("FANS", format!("{:.0}%", fan_pct.round()), fan_pct / 100.0, pal.accent),
    ];
    let slot = (w - 36.0) / 3.0;
    for (i, (lbl, val, frac, col)) in trio.iter().enumerate() {
        let cx = 18.0 + (i as f64 + 0.5) * slot;
        c.draw_ring_gauge(cx, r_cy, 34.0, 4.4, *frac, pal.well_bg, *col);
        c.draw_text_center(lbl, cx, r_cy + 9.0, 8.6, false, true, pal.text_secondary);
        c.draw_text_center(val, cx, r_cy - 10.0, 15.0, true, true, pal.text_primary);
    }
    draw_pill_button(
        &c,
        &mut hits,
        ui,
        pal,
        CGRect::new(w - 48.0, y - 22.0, 30.0, 16.0),
        if cfg.fahrenheit { "°F" } else { "°C" },
        true,
        UiAction::ToggleTempUnit,
    );
    y -= rings_h + 8.0;

    // 2. Temperature History Sparkline
    let sens_hist_rect = CGRect::new(10.0, y - hist_h, w - 20.0, hist_h);
    c.draw_glass_card(10.0, y - hist_h, w - 20.0, hist_h, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut flyouts, ui, pal, sens_hist_rect, DetailChartKind::SensorsTemp);
    c.draw_text("THERMAL", 22.0, y - 17.0, 9.5, true, pal.text_muted);
    draw_range_selector(&c, &mut hits, ui, pal, w - 20.0, y - 21.0);
    let series: Vec<f64> = if ui.history_range == HistoryRange::Live {
        hist.cpu_temp_c.iter().copied().collect()
    } else if let Some(store) = db {
        let s = store.query_temp_series(ui.history_range, snap.timestamp.timestamp(), 60);
        if s.is_empty() { hist.cpu_temp_c.iter().copied().collect() } else { s }
    } else {
        hist.cpu_temp_c.iter().copied().collect()
    };
    let hrect = CGRect::new(20.0, y - hist_h + 9.0, w - 40.0, 38.0);
    c.fill_rounded_rect(hrect.origin.x, hrect.origin.y, hrect.size.width, hrect.size.height, 4.0, pal.well_bg);
    c.draw_smooth_area_chart(hrect, &series, 105.0, pal.cpu_user, 0.35);
    draw_chart_hover_overlay(&c, ui, pal, hrect, &series, 105.0, pal.cpu_user, |v| cfg.format_temp(v));
    y -= hist_h + 8.0;

    // 3. Fans Card (+ Auto / Med / High / Max Presets!)
    if fans_h > 0.0 {
        c.draw_glass_card(10.0, y - fans_h, w - 20.0, fans_h, 10.0, pal.card_bg, pal.border, pal.specular);
        c.draw_text("FANS", 22.0, y - 17.0, 9.5, true, pal.text_muted);
        if let Some(st) = &ui.fan_status {
            c.draw_text_right(st, w - 22.0, y - 17.0, 8.6, false, true, pal.warn);
        }
        for (i, fan) in snap.sensors.fans.iter().enumerate() {
            let fy = y - 36.0 - i as f64 * 26.0;
            let f_pct = fan.speed_pct();
            c.draw_text(&fan.label, 22.0, fy + 2.0, 10.5, false, pal.text_primary);
            c.draw_text_right(&format!("{:.0} rpm", fan.actual_rpm), w - 42.0, fy + 2.0, 10.2, true, true, pal.text_primary);
            c.draw_ring_gauge(w - 28.0, fy + 5.5, 5.8, 1.8, f_pct / 100.0, pal.well_bg, pal.accent);
            c.draw_segmented_bar(22.0, fy - 8.0, w - 44.0, 5.5, pal.well_bg, &[(f_pct / 100.0, pal.accent)]);
        }
        let py = y - fans_h + 8.0;
        let presets = [("Auto", "auto"), ("Med", "med"), ("High", "high"), ("Max", "max")];
        let pw = (w - 44.0 - 15.0) / 4.0;
        for (pi, (lbl, key)) in presets.iter().enumerate() {
            draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(22.0 + pi as f64 * (pw + 5.0), py, pw, 18.0), lbl, false, UiAction::SetFanPreset(key));
        }
        y -= fans_h + 8.0;
    }

    // 4. Power Consumption Card
    if pwr_h > 0.0 {
        c.draw_glass_card(10.0, y - pwr_h, w - 20.0, pwr_h, 10.0, pal.card_bg, pal.border, pal.specular);
        c.draw_text("POWER", 22.0, y - 17.0, 9.5, true, pal.text_muted);
        for (i, p) in snap.sensors.power_watts.iter().take(pwr_n).enumerate() {
            let py = y - 34.0 - i as f64 * 19.0;
            c.draw_text(&p.label, 22.0, py, 10.4, false, pal.text_secondary);
            c.draw_text_right(&format!("{:.1} W", p.value), w - 22.0, py, 10.2, true, true, pal.text_primary);
        }
        y -= pwr_h + 8.0;
    }

    // 5. Temperatures (Curated Clean Names + Mini Thermal Rings!) / Raw / Voltage-Current Tabs
    c.draw_glass_card(10.0, y - temp_h, w - 20.0, temp_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text(
        match ui.sensor_tab {
            0 => "TEMPERATURE",
            1 => "ALL SENSORS",
            _ => "VOLTAGE & CURRENT",
        },
        22.0,
        y - 17.0,
        9.5,
        true,
        pal.text_muted,
    );
    draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 144.0, y - 22.0, 42.0, 16.5), "Temps", ui.sensor_tab == 0, UiAction::SelectSensorTab(0));
    draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 98.0, y - 22.0, 36.0, 16.5), "All", ui.sensor_tab == 1, UiAction::SelectSensorTab(1));
    draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 58.0, y - 22.0, 38.0, 16.5), "V / A", ui.sensor_tab == 2, UiAction::SelectSensorTab(2));

    if ui.sensor_tab == 2 {
        let mut vi: Vec<(String, String)> = snap.sensors.voltages.iter().map(|v| (v.label.clone(), format!("{:.2} V", v.value))).collect();
        vi.extend(snap.sensors.currents.iter().map(|cu| (cu.label.clone(), format!("{:.2} A", cu.value))));
        if vi.is_empty() {
            c.draw_text("No voltage/current rails exposed on this Mac.", 22.0, y - 38.0, 10.0, false, pal.text_secondary);
        } else {
            for (i, (lbl, val)) in vi.iter().take(temp_n).enumerate() {
                let ty = y - 36.0 - i as f64 * 19.0;
                c.draw_text(&lbl.chars().take(26).collect::<String>(), 22.0, ty, 10.2, false, pal.text_secondary);
                c.draw_text_right(val, w - 22.0, ty, 10.0, true, true, pal.text_primary);
            }
        }
    } else {
        let list = if ui.sensor_tab == 1 && !snap.sensors.raw_temperatures.is_empty() {
            &snap.sensors.raw_temperatures
        } else {
            &snap.sensors.temperatures
        };
        for (i, t) in list.iter().take(temp_n).enumerate() {
            let ty = y - 36.0 - i as f64 * 19.0;
            let disp = if t.label.chars().count() > 27 {
                format!("{}…", t.label.chars().take(26).collect::<String>())
            } else {
                t.label.clone()
            };
            c.draw_text(&disp, 22.0, ty, 10.4, false, pal.text_primary);
            c.draw_text_right(&cfg.format_temp_short(t.value), w - 42.0, ty, 10.2, true, true, pal.text_primary);
            let frac = ((t.value - 20.0) / 80.0).clamp(0.08, 1.0);
            let ring_col = if t.value >= 85.0 {
                pal.crit
            } else if t.value >= 65.0 {
                pal.warn
            } else {
                pal.cpu_user
            };
            c.draw_ring_gauge(w - 28.0, ty + 3.5, 5.8, 1.8, frac, pal.well_bg, ring_col);
        }
    }

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts,
        width: w,
        height: h,
    })
}

// ---------------------------------------------------------------------------
// 6. POWER / BATTERY PANEL (Screenshot 7 Parity: Dual Rings + Bluetooth Bars + Energy Procs!)
// ---------------------------------------------------------------------------
fn render_battery_panel(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    db: Option<&HistoryStore>,
    cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = PANEL_WIDTH;
    let b = &snap.battery;
    let rings_h = 114.0;
    let bt_n = snap.bluetooth.len().min(4);
    let bt_h = if bt_n > 0 { 10.0 + bt_n as f64 * 32.0 + 4.0 } else { 0.0 };
    let hist_h = 78.0;
    let proc_n = snap.processes.top_energy.len().min(cfg.process_count.clamp(2, 5));
    let proc_h = 26.0 + proc_n.max(1) as f64 * 20.0 + 6.0;
    let h = 12.0 + rings_h + 8.0 + if bt_h > 0.0 { bt_h + 8.0 } else { 0.0 } + hist_h + 8.0 + proc_h + 12.0 + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    let mut flyouts = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    // 1. Dual Large Rings: BATTERY % (blue) | HEALTH % (pink) — or AC / WATTS on desktop! (Screenshot 7!)
    c.draw_glass_card(10.0, y - rings_h, w - 20.0, rings_h, 10.0, pal.card_bg, pal.border, pal.specular);
    let r_cy = y - 56.0;
    let (l_val, l_lbl, l_frac) = if b.present {
        (format!("{:.0}%", b.percentage.round()), "BATTERY", b.percentage / 100.0)
    } else {
        ("AC".into(), "POWER", 1.0)
    };
    let (r_val, r_lbl, r_frac) = if b.present {
        let hp = b.health_pct.unwrap_or(100.0);
        (format!("{:.0}%", hp.round()), "HEALTH", hp / 100.0)
    } else {
        let pw = snap.sensors.total_power_watts.unwrap_or(0.0);
        (format!("{:.0}W", pw.round()), "DRAW", (pw / 140.0).clamp(0.05, 1.0))
    };

    c.draw_ring_gauge(w * 0.28, r_cy, 38.0, 5.2, l_frac, pal.well_bg, pal.cpu_user);
    c.draw_text_center(&l_val, w * 0.28, r_cy + 1.0, 16.5, true, true, pal.text_primary);
    c.draw_text_center(l_lbl, w * 0.28, r_cy - 13.5, 8.2, false, true, pal.text_secondary);

    c.draw_ring_gauge(w * 0.72, r_cy, 38.0, 5.2, r_frac, pal.well_bg, pal.cpu_sys);
    c.draw_text_center(&r_val, w * 0.72, r_cy + 1.0, 16.5, true, true, pal.text_primary);
    c.draw_text_center(r_lbl, w * 0.72, r_cy - 13.5, 8.2, false, true, pal.text_secondary);

    // Bottom info line inside hero
    let mode_txt = if b.low_power_mode { "Low Power Mode" } else { "Standard Power" };
    let sub = if b.present {
        format!(
            "{} · {} cycles · {}",
            b.time_remaining_mins.map(format_minutes).unwrap_or_else(|| b.power_source.clone()),
            b.cycle_count.unwrap_or(0),
            mode_txt
        )
    } else {
        format!(
            "Desktop AC · DC In {} · {mode_txt}",
            snap.sensors.power_watts.iter().find(|p| p.key == "PDTR").map(|p| format!("{:.1}W", p.value)).unwrap_or_else(|| "—".into())
        )
    };
    c.draw_text_center(&sub, w * 0.5, y - rings_h + 7.0, 9.0, false, false, pal.text_secondary);
    y -= rings_h + 8.0;

    // 2. Full-Width Bluetooth Peripheral Bars (Screenshot 7: KEYBOARD 100%, TRACKPAD 63%!)
    if bt_h > 0.0 {
        c.draw_glass_card(10.0, y - bt_h, w - 20.0, bt_h, 10.0, pal.card_bg, pal.border, pal.specular);
        for (i, dev) in snap.bluetooth.iter().take(bt_n).enumerate() {
            let dy = y - 18.0 - i as f64 * 32.0;
            c.draw_text(&dev.name.to_uppercase().chars().take(26).collect::<String>(), 22.0, dy, 9.4, true, pal.text_muted);
            c.draw_text_right(&format!("{}%", dev.battery_pct), w - 22.0, dy, 10.2, true, true, pal.text_primary);
            let col = if dev.battery_pct <= 20 { pal.crit } else { pal.cpu_user };
            c.draw_segmented_bar(22.0, dy - 12.0, w - 44.0, 6.5, pal.well_bg, &[(dev.battery_pct as f64 / 100.0, col)]);
        }
        y -= bt_h + 8.0;
    }

    // 3. History Chart
    let bat_hist_rect = CGRect::new(10.0, y - hist_h, w - 20.0, hist_h);
    c.draw_glass_card(10.0, y - hist_h, w - 20.0, hist_h, 10.0, pal.card_bg, pal.border, pal.specular);
    register_chart_card(&c, &mut flyouts, ui, pal, bat_hist_rect, DetailChartKind::BatteryLevel);
    c.draw_text(if b.present { "BATTERY" } else { "POWER" }, 22.0, y - 17.0, 9.5, true, pal.text_muted);
    draw_range_selector(&c, &mut hits, ui, pal, w - 20.0, y - 21.0);
    let series: Vec<f64> = if b.present {
        if ui.history_range == HistoryRange::Live {
            hist.battery_pct.iter().copied().collect()
        } else if let Some(store) = db {
            store.query_battery_series(ui.history_range, snap.timestamp.timestamp(), 60)
        } else {
            hist.battery_pct.iter().copied().collect()
        }
    } else {
        hist.cpu.iter().map(|&(u, s)| u + s).collect()
    };
    let hrect = CGRect::new(20.0, y - hist_h + 9.0, w - 40.0, 40.0);
    c.fill_rounded_rect(hrect.origin.x, hrect.origin.y, hrect.size.width, hrect.size.height, 4.0, pal.well_bg);
    c.draw_smooth_area_chart(hrect, &series, 100.0, pal.cpu_user, 0.35);
    y -= hist_h + 8.0;

    // 4. Using Significant Energy / Processes
    let max_e = snap.processes.top_energy.first().map(|p| p.cpu_pct.max(10.0)).unwrap_or(10.0);
    let rows: Vec<_> = snap
        .processes
        .top_energy
        .iter()
        .take(proc_n)
        .map(|p| (p.name.clone(), format!("{:4.1}% · {:.0}w/s", p.cpu_pct, p.idle_wakeups_per_sec), p.cpu_pct / max_e, pal.good))
        .collect();
    draw_process_card(&c, pal, 10.0, y, w - 20.0, "USING SIGNIFICANT ENERGY", &rows);

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts,
        width: w,
        height: h,
    })
}

// ---------------------------------------------------------------------------
// 7. TIME PANEL (Screenshot 8 Parity: Compact/Monthly Calendar + Events + Large World Clocks!)
// ---------------------------------------------------------------------------
fn render_time_panel(
    _snap: &TelemetrySnapshot,
    cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = PANEL_WIDTH;
    let now = Local::now();
    let cal_h = if cfg.compact_calendar { 82.0 } else { 184.0 };
    let events_h = 34.0;
    let cities: Vec<_> = cfg.world_clocks.iter().filter(|c| c.enabled).take(5).collect();
    let cities_h = 12.0 + cities.len().max(1) as f64 * 42.0;
    let h = 12.0 + cal_h + 8.0 + events_h + 8.0 + cities_h + 12.0 + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    // 1. Calendar Card (Screenshot 8!)
    c.draw_glass_card(10.0, y - cal_h, w - 20.0, cal_h, 10.0, pal.card_bg, pal.border, pal.specular);
    let base_year = now.year();
    let base_month = now.month() as i32 - 1 + ui.calendar_month_offset;
    let disp_year = base_year + base_month.div_euclid(12);
    let disp_month = (base_month.rem_euclid(12) + 1) as u32;
    let first_day = NaiveDate::from_ymd_opt(disp_year, disp_month, 1).unwrap_or_else(|| now.date_naive());
    let today = now.date_naive();

    draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(20.0, y - 24.0, 32.0, 17.0), if cfg.compact_calendar { "Mo" } else { "Wk" }, false, UiAction::ToggleCompactCalendar);
    c.draw_text_center(&first_day.format("%B %Y").to_string().to_uppercase(), w * 0.5, y - 20.0, 10.5, false, true, pal.text_primary);
    draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 72.0, y - 24.0, 22.0, 17.0), "‹", false, UiAction::CalendarPrevMonth);
    draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 46.0, y - 24.0, 22.0, 17.0), "›", false, UiAction::CalendarNextMonth);

    let cell_w = (w - 40.0) / 7.0;
    if cfg.compact_calendar {
        // 7-day rolling strip starting from today (exact Screenshot 8 style!)
        for col in 0..7 {
            let d = today + Duration::days(col as i64);
            let cx = 20.0 + (col as f64 + 0.5) * cell_w;
            c.draw_text_center(&d.format("%a").to_string().to_uppercase(), cx, y - 42.0, 8.8, false, true, pal.text_secondary);
            if col == 0 {
                c.fill_rounded_rect(cx - 16.0, y - 72.0, 32.0, 24.0, 6.0, pal.pill_active);
                c.stroke_rounded_rect(cx - 16.0, y - 72.0, 32.0, 24.0, 6.0, 1.0, pal.accent);
            }
            c.draw_text_center(&d.day().to_string(), cx, y - 64.0, 11.5, true, col == 0, pal.text_primary);
        }
    } else {
        let weekdays = ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"];
        for (i, wd) in weekdays.iter().enumerate() {
            let cx = 20.0 + (i as f64 + 0.5) * cell_w;
            c.draw_text_center(wd, cx, y - 41.0, 8.4, false, true, pal.text_secondary);
        }
        let start_col = first_day.weekday().num_days_from_monday() as i32;
        let grid_start = first_day - Duration::days(start_col as i64);
        for row in 0..6 {
            for col in 0..7 {
                let d = grid_start + Duration::days((row * 7 + col) as i64);
                let cx = 20.0 + (col as f64 + 0.5) * cell_w;
                let cy = y - 61.0 - row as f64 * 20.5;
                let in_month = d.month() == disp_month;
                let is_today = d == today;
                if is_today {
                    c.fill_rounded_rect(cx - 13.0, cy - 4.5, 26.0, 18.0, 5.0, pal.pill_active);
                    c.stroke_rounded_rect(cx - 13.0, cy - 4.5, 26.0, 18.0, 5.0, 1.0, pal.accent);
                }
                let col_txt = if is_today {
                    pal.text_primary
                } else if !in_month {
                    pal.text_muted.with_alpha(0.36)
                } else {
                    pal.text_primary
                };
                c.draw_text_center(&d.day().to_string(), cx, cy, 10.2, true, is_today, col_txt);
            }
        }
    }
    y -= cal_h + 8.0;

    // 2. Events Status Card
    c.draw_glass_card(10.0, y - events_h, w - 20.0, events_h, 9.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("No upcoming events today", 22.0, y - 21.0, 10.5, false, pal.text_secondary);
    c.draw_text_right(&format!("Week {}", now.iso_week().week()), w - 22.0, y - 21.0, 9.5, true, false, pal.text_muted);
    y -= events_h + 8.0;

    // 3. Large Crisp World Clocks (Screenshot 8!)
    c.draw_glass_card(10.0, y - cities_h, w - 20.0, cities_h, 10.0, pal.card_bg, pal.border, pal.specular);
    let utc_now = Utc::now();
    let local_off_mins = now.offset().local_minus_utc() / 60;
    for (i, city) in cities.iter().enumerate() {
        let cy = y - 24.0 - i as f64 * 42.0;
        let offset = FixedOffset::east_opt(city.utc_offset_mins * 60).unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());
        let ct = utc_now.with_timezone(&offset);
        let diff_hrs = (city.utc_offset_mins - local_off_mins) as f64 / 60.0;
        let rel = if diff_hrs.abs() < 0.01 {
            "Same time".to_string()
        } else {
            format!("{:+.0} hours", diff_hrs)
        };
        c.draw_text(&city.name, 22.0, cy + 3.0, 11.5, true, pal.text_primary);
        c.draw_text(&rel, 22.0, cy - 12.0, 9.5, false, pal.text_secondary);
        c.draw_text_right(
            &ct.format("%l:%M %p").to_string().trim(),
            w - 22.0,
            cy - 4.0,
            17.5,
            false,
            false,
            pal.text_primary,
        );
    }

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts: Vec::new(),
        width: w,
        height: h,
    })
}

// ---------------------------------------------------------------------------
// 8. DEDICATED ASTRONOMY PANEL (Screenshot 9 Parity!)
// ---------------------------------------------------------------------------
fn render_astronomy_panel(
    snap: &TelemetrySnapshot,
    _cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = PANEL_WIDTH;
    let ast = &snap.astronomy;
    let tonight_h = 66.0;
    let night_h = 48.0;
    let map_h = 114.0;
    let hourly_h = 56.0;
    let banner_h = 64.0;
    let h = 12.0 + tonight_h + 8.0 + night_h + 8.0 + map_h + 8.0 + hourly_h + 8.0 + banner_h + 12.0 + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    // 1. Tonight Card (Seeing + Transparency + Shaded Moon Disc — Screenshot 9!)
    c.draw_glass_card(10.0, y - tonight_h, w - 20.0, tonight_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.fill_circle(26.0, y - 18.0, 4.5, pal.good);
    c.draw_text_semibold("Tonight", 36.0, y - 22.0, 12.0, pal.text_primary);
    c.draw_text(&format!("Seeing {} / 100", ast.seeing_score), 22.0, y - 40.0, 10.5, false, pal.text_secondary);
    c.draw_text(
        &format!("Transparency {}", ast.transparency_label),
        22.0,
        y - 56.0,
        10.5,
        false,
        pal.text_secondary,
    );
    c.draw_moon_phase(w - 46.0, y - tonight_h * 0.5, 22.0, ast.moon_phase, pal.moon, pal.well_bg);
    y -= tonight_h + 8.0;

    // 2. Night / Darkness Window Card (Screenshot 9!)
    c.draw_glass_card(10.0, y - night_h, w - 20.0, night_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text(
        &format!(
            "Night  {} – {}",
            ast.astro_dusk.as_deref().unwrap_or("—"),
            ast.astro_dawn.as_deref().unwrap_or("—")
        ),
        22.0,
        y - 19.0,
        10.8,
        true,
        pal.text_primary,
    );
    c.draw_text(
        &format!("Darkness  {} · Sunrise {} / Sunset {}", ast.darkness_str, ast.sunrise.as_deref().unwrap_or("—"), ast.sunset.as_deref().unwrap_or("—")),
        22.0,
        y - 37.0,
        9.4,
        false,
        pal.text_secondary,
    );
    y -= night_h + 8.0;

    // 3. Vibrant Blue/Night Sky Altitude Map (Screenshot 9!)
    let mx = 10.0;
    let my = y - map_h;
    let mw = w - 20.0;
    // Daylight sapphire blue backdrop + dark central night band
    c.fill_rounded_rect(mx, my, mw, map_h, 10.0, Rgba(0.32, 0.45, 0.90, 0.92));
    c.fill_rect(mx + mw * 0.34, my + 22.0, mw * 0.28, map_h - 22.0, Rgba(0.08, 0.08, 0.16, 0.88));
    // Bottom info bar tint
    c.fill_rounded_rect(mx, my, mw, 22.0, 6.0, Rgba(0.10, 0.13, 0.24, 0.72));

    // White horizon line & vertical current-time hairline
    let horizon_y = my + 22.0 + (map_h - 22.0) * 0.48;
    c.line(mx, horizon_y, mx + mw, horizon_y, 0.85, Rgba(1.0, 1.0, 1.0, 0.65));
    let now = Local::now();
    let frac_day = (now.hour() as f64 * 60.0 + now.minute() as f64) / 1440.0;
    let cur_x = mx + frac_day * mw;
    c.line(cur_x, my + 22.0, cur_x, my + map_h, 0.85, Rgba(1.0, 1.0, 1.0, 0.65));

    // Sinusoidal lunar altitude curve
    let curve_rect = CGRect::new(mx + 2.0, my + 24.0, mw - 4.0, map_h - 28.0);
    let shifted: Vec<f64> = ast.moon_curve_24h.iter().map(|&d| (d + 55.0).clamp(0.0, 130.0)).collect();
    c.draw_smooth_area_chart(curve_rect, &shifted, 130.0, Rgba(0.92, 0.95, 1.0, 0.88), 0.10);
    // Glowing moon orb on curve
    let orb_y = curve_rect.origin.y + ((ast.moon_altitude_deg + 55.0).clamp(0.0, 130.0) / 130.0) * curve_rect.size.height;
    c.draw_moon_phase(cur_x, orb_y, 6.5, ast.moon_phase, pal.moon, Rgba(0.12, 0.14, 0.22, 0.95));

    c.draw_text(&now.format("%l:%M %p").to_string().trim(), mx + 10.0, my + 6.5, 9.8, true, Rgba(1.0, 1.0, 1.0, 0.95));
    c.draw_text_right(
        &format!("Alt {:.0}°   Az {:.0}°", ast.moon_altitude_deg, ast.moon_azimuth_deg),
        mx + mw - 10.0,
        my + 6.5,
        9.8,
        true,
        true,
        Rgba(1.0, 1.0, 1.0, 0.95),
    );
    c.stroke_rounded_rect(mx, my, mw, map_h, 10.0, 0.8, pal.border);
    y -= map_h + 8.0;

    // 4. Hourly Stargazing Conditions Strip (7PM .. 1AM — Screenshot 9!)
    c.draw_glass_card(10.0, y - hourly_h, w - 20.0, hourly_h, 10.0, pal.card_bg, pal.border, pal.specular);
    let hrs = ["7PM", "8PM", "9PM", "10PM", "11PM", "12AM", "1AM"];
    let hw = (w - 32.0) / hrs.len() as f64;
    for (i, hlbl) in hrs.iter().enumerate() {
        let cx = 16.0 + (i as f64 + 0.5) * hw;
        c.draw_text_center(hlbl, cx, y - 16.0, 8.8, false, true, pal.text_primary);
        let precip = snap.weather.hourly.get(i).map(|x| x.precip_prob).unwrap_or(0);
        let bar_col = if precip >= 50 {
            pal.crit
        } else if precip >= 20 {
            pal.warn
        } else {
            pal.good
        };
        c.fill_rounded_rect(cx - 11.0, y - 27.0, 22.0, 4.0, 2.0, bar_col);
        let code = snap.weather.hourly.get(i).map(|x| x.wmo_code).unwrap_or(0);
        if code <= 1 {
            c.draw_moon_phase(cx, y - 42.0, 5.5, ast.moon_phase, pal.moon, pal.well_bg);
        } else {
            c.draw_weather_icon(cx, y - 42.0, 11.0, code, false, pal.sun, pal.text_primary, pal.accent);
        }
    }
    y -= hourly_h + 8.0;

    // 5. Procedural Deep-Space Nebula Banner (Screenshot 9!)
    c.draw_nebula_banner(
        CGRect::new(10.0, y - banner_h, w - 20.0, banner_h),
        &format!("{} · {:.0}% Illuminated", ast.moon_phase_name, ast.moon_illumination_pct),
    );

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts: Vec::new(),
        width: w,
        height: h,
    })
}

// ---------------------------------------------------------------------------
// 9. WEATHER PANEL
// ---------------------------------------------------------------------------
fn render_weather_panel(
    snap: &TelemetrySnapshot,
    cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = PANEL_WIDTH;
    let wx = &snap.weather;
    let daily_n = wx.daily.len().min(7);
    let daily_h = if daily_n > 0 { 26.0 + daily_n as f64 * 22.0 + 8.0 } else { 44.0 };
    let h = 12.0 + 88.0 + 8.0 + 48.0 + 8.0 + 84.0 + 8.0 + daily_h + 12.0 + 38.0;

    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();
    draw_panel_shell(&c, pal, w, h);
    let mut y = h - 12.0;

    let hero_h = 88.0;
    c.draw_glass_card(10.0, y - hero_h, w - 20.0, hero_h, 10.0, pal.card_bg, pal.border, pal.specular);
    if wx.available {
        c.draw_weather_icon(46.0, y - 44.0, 34.0, wx.wmo_code, wx.is_day, pal.sun, pal.text_primary, pal.accent);
        c.draw_mono(&cfg.format_temp(wx.temp_c), 80.0, y - 38.0, 23.0, true, pal.text_primary);
        c.draw_text(&wx.condition, 80.0, y - 56.0, 11.2, true, pal.text_secondary);
        c.draw_text(&format!("{} · Feels {}", wx.location_name, cfg.format_temp(wx.feels_like_c)), 80.0, y - 73.0, 9.6, false, pal.text_muted);
        c.draw_text_right(&format!("H {}  L {}", cfg.format_temp_short(wx.high_c), cfg.format_temp_short(wx.low_c)), w - 22.0, y - 24.0, 10.2, true, true, pal.text_secondary);
    } else {
        c.draw_text_semibold("Fetching Live Weather…", 22.0, y - 34.0, 13.0, pal.text_primary);
        c.draw_text("Open-Meteo live forecast updates automatically.", 22.0, y - 54.0, 10.0, false, pal.text_muted);
    }
    draw_pill_button(&c, &mut hits, ui, pal, CGRect::new(w - 54.0, y - 74.0, 34.0, 18.0), if cfg.fahrenheit { "°F" } else { "°C" }, true, UiAction::ToggleTempUnit);
    y -= hero_h + 8.0;

    let m_h = 48.0;
    c.draw_glass_card(10.0, y - m_h, w - 20.0, m_h, 10.0, pal.card_bg, pal.border, pal.specular);
    let cols = [
        ("HUMIDITY", format!("{}%", wx.humidity_pct)),
        ("WIND", format!("{:.0} km/h", wx.wind_kmh)),
        ("UV INDEX", format!("{:.1}", wx.uv_index)),
        ("PRESSURE", format!("{:.0} hPa", wx.pressure_hpa)),
    ];
    let cw = (w - 28.0) / 4.0;
    for (i, (lbl, val)) in cols.iter().enumerate() {
        let cx = 14.0 + (i as f64 + 0.5) * cw;
        c.draw_text_center(lbl, cx, y - 17.0, 8.0, false, true, pal.text_muted);
        c.draw_text_center(val, cx, y - 35.0, 10.0, true, true, pal.text_primary);
    }
    y -= m_h + 8.0;

    let hr_h = 84.0;
    c.draw_glass_card(10.0, y - hr_h, w - 20.0, hr_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("HOURLY FORECAST", 22.0, y - 17.0, 9.5, true, pal.text_muted);
    let hrs: Vec<_> = wx.hourly.iter().take(6).collect();
    if !hrs.is_empty() {
        let hw = (w - 32.0) / hrs.len() as f64;
        for (i, hitem) in hrs.iter().enumerate() {
            let cx = 16.0 + (i as f64 + 0.5) * hw;
            c.draw_text_center(&hitem.hour_label, cx, y - 33.0, 8.6, true, false, pal.text_secondary);
            c.draw_weather_icon(cx, y - 48.0, 13.5, hitem.wmo_code, true, pal.sun, pal.text_primary, pal.accent);
            c.draw_text_center(&cfg.format_temp_short(hitem.temp_c), cx, y - 67.0, 10.0, true, true, pal.text_primary);
            if hitem.precip_prob > 0 {
                c.draw_text_center(&format!("{}%", hitem.precip_prob), cx, y - 78.0, 8.0, true, false, pal.accent);
            }
        }
    }
    y -= hr_h + 8.0;

    c.draw_glass_card(10.0, y - daily_h, w - 20.0, daily_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("7-DAY FORECAST", 22.0, y - 17.0, 9.5, true, pal.text_muted);
    let week_min = wx.daily.iter().map(|d| d.temp_min_c).fold(f64::INFINITY, f64::min);
    let week_max = wx.daily.iter().map(|d| d.temp_max_c).fold(f64::NEG_INFINITY, f64::max);
    let span = (week_max - week_min).max(1.0);
    for (i, d) in wx.daily.iter().take(7).enumerate() {
        let dy = y - 37.0 - i as f64 * 22.0;
        c.draw_text(&d.day_label, 22.0, dy, 10.5, i == 0, pal.text_primary);
        c.draw_weather_icon(90.0, dy + 4.0, 12.0, d.wmo_code, true, pal.sun, pal.text_primary, pal.accent);
        if d.precip_prob > 5 {
            c.draw_mono(&format!("{:>2}%", d.precip_prob), 106.0, dy, 8.5, false, pal.accent);
        }
        c.draw_mono(&cfg.format_temp_short(d.temp_min_c), 142.0, dy, 9.5, false, pal.text_secondary);
        let bx = 174.0;
        let bw = 102.0;
        c.fill_rounded_rect(bx, dy + 2.0, bw, 5.5, 3.0, pal.well_bg);
        let lo_f = ((d.temp_min_c - week_min) / span).clamp(0.0, 1.0);
        let hi_f = ((d.temp_max_c - week_min) / span).clamp(lo_f + 0.08, 1.0);
        c.fill_rounded_gradient_h(bx + lo_f * bw, dy + 2.0, ((hi_f - lo_f) * bw).max(6.0), 5.5, 3.0, pal.accent, pal.sun);
        c.draw_text_right(&cfg.format_temp_short(d.temp_max_c), w - 22.0, dy, 9.8, true, true, pal.text_primary);
    }

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts: Vec::new(),
        width: w,
        height: h,
    })
}

// ---------------------------------------------------------------------------
// 10. COMBINED UNIFIED DASHBOARD PANEL (Screenshot 10 Parity!)
// ---------------------------------------------------------------------------
fn render_combined_panel(
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    _db: Option<&HistoryStore>,
    cfg: &AppConfig,
    ui: &PanelUiState,
    pal: &ThemePalette,
) -> Option<RenderedPanel> {
    let w = PANEL_WIDTH;
    let has = |k: &str| cfg.combined_sections.iter().any(|s| s == k);
    let ins = &snap.insights;
    let ins_rows = ins.findings.len().min(2);
    let ins_h = 48.0 + ins_rows as f64 * 17.0;
    let mut total_h = 12.0 + ins_h + 8.0;
    if has("cpu") { total_h += 90.0 + 8.0; }
    if has("memory") { total_h += 102.0 + 8.0; }
    if has("disks") { total_h += 44.0 + 8.0; }
    if has("network") { total_h += 104.0 + 8.0; }
    if has("sensors") { total_h += 88.0 + 8.0; }
    if has("battery") { total_h += 36.0 + 8.0; }
    total_h += 42.0;

    let c = Canvas::new(w, total_h, 2.0)?;
    let mut hits = Vec::new();
    let mut flyouts = Vec::new();
    draw_panel_shell(&c, pal, w, total_h);
    let mut y = total_h - 12.0;

    // 0. SYSTEM HEALTH & INSIGHTS Card
    c.draw_glass_card(10.0, y - ins_h, w - 20.0, ins_h, 10.0, pal.card_bg, pal.border, pal.specular);
    let hcol = if ins.health_score >= 80 {
        pal.good
    } else if ins.health_score >= 58 {
        pal.warn
    } else {
        pal.crit
    };
    let r_cy = y - 24.0;
    c.draw_ring_gauge(34.0, r_cy, 15.0, 3.0, ins.health_score as f64 / 100.0, pal.well_bg, hcol);
    c.draw_text_center(&format!("{}", ins.health_score), 34.0, r_cy - 3.5, 9.6, true, true, pal.text_primary);
    c.draw_text("SYSTEM INSIGHTS", 58.0, y - 18.0, 9.6, true, pal.text_muted);
    c.draw_text_right(&ins.grade, w - 22.0, y - 18.0, 10.2, false, true, hcol);
    c.draw_text(
        &format!("Constraint: {}", ins.bottleneck),
        58.0,
        y - 33.0,
        9.6,
        false,
        pal.text_secondary,
    );
    for (idx, f) in ins.findings.iter().take(2).enumerate() {
        let fy = y - 50.0 - idx as f64 * 17.0;
        let fcol = match f.severity {
            ostat_core::insights::InsightSeverity::Critical => pal.crit,
            ostat_core::insights::InsightSeverity::Warning => pal.warn,
            ostat_core::insights::InsightSeverity::Watch => pal.cpu_user,
            ostat_core::insights::InsightSeverity::Info => pal.good,
        };
        c.fill_circle(24.0, fy + 3.5, 3.0, fcol);
        let line = format!("{} — {}", f.title, f.detail);
        c.draw_text(
            &line.chars().take(50).collect::<String>(),
            33.0,
            fy,
            8.7,
            false,
            pal.text_primary,
        );
    }
    y -= ins_h + 8.0;

    if has("cpu") {
        let ch = 90.0;
        let r = CGRect::new(10.0, y - ch, w - 20.0, ch);
        c.draw_glass_card(10.0, y - ch, w - 20.0, ch, 10.0, pal.card_bg, pal.border, pal.specular);
        register_chart_card(&c, &mut flyouts, ui, pal, r, DetailChartKind::CpuHistory);
        c.draw_text("CPU", 22.0, y - 17.0, 10.0, true, pal.text_muted);
        if let Some(t) = snap.sensors.cpu_temp_c {
            c.draw_text_right(&cfg.format_temp_short(t), w - 22.0, y - 17.0, 10.5, true, true, pal.text_primary);
        }
        let s: Vec<(f64, f64)> = hist.cpu.iter().copied().collect();
        let rect = CGRect::new(20.0, y - ch + 22.0, w - 40.0, 40.0);
        c.fill_rounded_rect(rect.origin.x, rect.origin.y, rect.size.width, rect.size.height, 4.0, pal.well_bg);
        c.draw_stacked_histogram(rect, &s, 56, pal.cpu_user, pal.cpu_sys);
        c.fill_circle(25.0, y - ch + 11.0, 3.2, pal.cpu_user);
        c.draw_text("User", 33.0, y - ch + 7.5, 9.8, false, pal.text_secondary);
        c.draw_mono(&format!("{:.0}%", snap.cpu.user_pct.round()), 130.0, y - ch + 7.5, 9.8, true, pal.text_primary);
        c.fill_circle(176.0, y - ch + 11.0, 3.2, pal.cpu_sys);
        c.draw_text("System", 184.0, y - ch + 7.5, 9.8, false, pal.text_secondary);
        c.draw_text_right(&format!("{:.0}%", snap.cpu.system_pct.round()), w - 22.0, y - ch + 7.5, 9.8, true, true, pal.text_primary);
        y -= ch + 8.0;
    }

    if has("memory") {
        let mh = 102.0;
        let m = &snap.memory;
        let r = CGRect::new(10.0, y - mh, w - 20.0, mh);
        c.draw_glass_card(10.0, y - mh, w - 20.0, mh, 10.0, pal.card_bg, pal.border, pal.specular);
        register_chart_card(&c, &mut flyouts, ui, pal, r, DetailChartKind::MemoryPressure);
        let cy = y - mh * 0.5;
        c.draw_ring_gauge(w * 0.28, cy, 36.0, 4.8, m.pressure_pct / 100.0, pal.well_bg, pal.cpu_user);
        c.draw_text_center(&format!("{:.0}%", m.pressure_pct.round()), w * 0.28, cy + 1.0, 15.0, true, true, pal.text_primary);
        c.draw_text_center("PRESSURE", w * 0.28, cy - 12.5, 7.8, false, true, pal.text_secondary);

        let t = m.total_bytes.max(1) as f64;
        c.draw_multi_segment_ring(
            w * 0.72,
            cy,
            36.0,
            4.8,
            pal.well_bg,
            &[
                (m.app_bytes as f64 / t, pal.mem_app),
                (m.wired_bytes as f64 / t, pal.mem_wired),
                (m.compressed_bytes as f64 / t, pal.mem_comp),
            ],
        );
        c.draw_text_center(&format!("{:.0}%", m.used_pct.round()), w * 0.72, cy + 1.0, 15.0, true, true, pal.text_primary);
        c.draw_text_center("MEMORY", w * 0.72, cy - 12.5, 7.8, false, true, pal.text_secondary);
        y -= mh + 8.0;
    }

    if has("disks") {
        let dh = 44.0;
        c.draw_glass_card(10.0, y - dh, w - 20.0, dh, 10.0, pal.card_bg, pal.border, pal.specular);
        if let Some(v) = snap.disks.volumes.first() {
            let cy = y - dh * 0.5;
            c.draw_ring_gauge(34.0, cy, 12.5, 2.2, v.used_pct / 100.0, pal.well_bg, pal.cpu_user);
            c.draw_text_center(&format!("{:.0}", v.used_pct.round()), 34.0, cy - 3.5, 8.6, true, true, pal.text_primary);
            c.draw_text(&v.name, 54.0, cy + 2.5, 11.0, true, pal.text_primary);
            c.draw_text(&format!("{} available", format_bytes(v.free_bytes)), 54.0, cy - 11.0, 9.4, false, pal.text_secondary);
            c.fill_circle(w - 26.0, cy + 5.0, 3.2, pal.disk_read);
            c.fill_circle(w - 26.0, cy - 5.0, 3.2, pal.disk_write);
        }
        y -= dh + 8.0;
    }

    if has("network") {
        let nh = 104.0;
        let r = CGRect::new(10.0, y - nh, w - 20.0, nh);
        c.draw_glass_card(10.0, y - nh, w - 20.0, nh, 10.0, pal.card_bg, pal.border, pal.specular);
        register_chart_card(&c, &mut flyouts, ui, pal, r, DetailChartKind::NetworkBandwidth);
        c.draw_text_center(&format_rate(snap.network.total_tx_bytes_per_sec), w * 0.28, y - 22.0, 12.5, true, true, pal.text_primary);
        c.draw_text_center("● Upload", w * 0.28, y - 34.0, 9.0, false, false, pal.net_up);
        c.draw_text_center(&format_rate(snap.network.total_rx_bytes_per_sec), w * 0.72, y - 22.0, 12.5, true, true, pal.text_primary);
        c.draw_text_center("● Download", w * 0.72, y - 34.0, 9.0, false, false, pal.net_down);
        let s: Vec<(f64, f64)> = hist.network.iter().map(|&(d, u)| (u, d)).collect();
        let peak = s.iter().map(|&(a, b)| a.max(b)).fold(1024.0 * 16.0, f64::max);
        let rect = CGRect::new(20.0, y - nh + 10.0, w - 40.0, 48.0);
        c.fill_rounded_rect(rect.origin.x, rect.origin.y, rect.size.width, rect.size.height, 4.0, pal.well_bg);
        c.draw_centered_mirrored_waveform(rect, &s, peak, 56, pal.net_up, pal.net_down, pal.grid);
        y -= nh + 8.0;
    }

    if has("sensors") {
        let sh = 88.0;
        let r = CGRect::new(10.0, y - sh, w - 20.0, sh);
        c.draw_glass_card(10.0, y - sh, w - 20.0, sh, 10.0, pal.card_bg, pal.border, pal.specular);
        register_chart_card(&c, &mut flyouts, ui, pal, r, DetailChartKind::SensorsTemp);
        let cpu_t = snap.sensors.cpu_temp_c.unwrap_or(35.0);
        let gpu_t = snap.sensors.gpu_temp_c.unwrap_or(cpu_t);
        let fan_pct = snap.sensors.fans.first().map(|f| f.speed_pct()).unwrap_or(0.0);
        let cy = y - sh * 0.5;
        let slot = (w - 36.0) / 3.0;
        for (i, (lbl, val, frac, col)) in [
            ("CPU", cfg.format_temp_short(cpu_t), cpu_t / 105.0, pal.cpu_user),
            ("GPU", cfg.format_temp_short(gpu_t), gpu_t / 105.0, pal.cpu_sys),
            ("FANS", format!("{:.0}%", fan_pct.round()), fan_pct / 100.0, pal.accent),
        ]
        .iter()
        .enumerate()
        {
            let cx = 18.0 + (i as f64 + 0.5) * slot;
            c.draw_ring_gauge(cx, cy, 30.0, 4.0, *frac, pal.well_bg, *col);
            c.draw_text_center(lbl, cx, cy + 8.0, 8.0, false, true, pal.text_secondary);
            c.draw_text_center(val, cx, cy - 9.0, 13.5, true, true, pal.text_primary);
        }
        y -= sh + 8.0;
    }

    if has("battery") {
        let bh = 36.0;
        c.draw_glass_card(10.0, y - bh, w - 20.0, bh, 9.0, pal.card_bg, pal.border, pal.specular);
        c.draw_text("POWER", 22.0, y - 22.0, 9.8, true, pal.text_muted);
        let p_txt = if snap.battery.present {
            format!("{:.0}% · {}", snap.battery.percentage, snap.battery.time_remaining_mins.map(format_minutes).unwrap_or_else(|| snap.battery.power_source.clone()))
        } else {
            format!("AC · {:.1} W", snap.sensors.total_power_watts.unwrap_or(0.0))
        };
        c.draw_text_right(&p_txt, w - 22.0, y - 22.0, 10.2, true, true, pal.text_primary);
    }

    draw_app_launcher_dock(&c, &mut hits, ui, pal, w);
    Some(RenderedPanel {
        image: c.finish()?,
        hits,
        flyouts,
        width: w,
        height: total_h,
    })
}

// ---------------------------------------------------------------------------
// EXPANDED HOVER DETAIL CHART FLYOUT (Screenshot #2 Parity + Enhanced Telemetry!)
// ---------------------------------------------------------------------------
fn relative_time_label(range: HistoryRange, idx: usize, len: usize) -> String {
    if len <= 1 || idx + 1 >= len {
        return "Now".to_string();
    }
    let back_frac = 1.0 - (idx as f64 / (len - 1) as f64);
    let total_secs = match range {
        HistoryRange::Live => 120.0,
        HistoryRange::OneHour => 3600.0,
        HistoryRange::TwentyFourHours => 86_400.0,
        HistoryRange::SevenDays => 7.0 * 86_400.0,
        HistoryRange::ThirtyDays => 30.0 * 86_400.0,
    };
    let s = (back_frac * total_secs).round() as u64;
    if s < 60 {
        format!("-{}s", s)
    } else if s < 3600 {
        format!("-{}m", s / 60)
    } else if s < 86_400 {
        format!("-{:.1}h", s as f64 / 3600.0)
    } else {
        format!("-{:.1}d", s as f64 / 86_400.0)
    }
}

fn draw_flyout_grid(c: &Canvas, pal: &ThemePalette, rect: CGRect, labels: [&str; 3]) {
    for (i, &lbl) in labels.iter().enumerate() {
        let frac = (i as f64 + 1.0) / 3.0;
        let gy = rect.origin.y + frac * rect.size.height;
        c.line(rect.origin.x + 2.0, gy, rect.origin.x + rect.size.width - 2.0, gy, 0.55, pal.grid);
        c.draw_text_right(lbl, rect.origin.x + rect.size.width - 4.0, gy - 10.0, 7.6, true, false, pal.text_muted.with_alpha(0.75));
    }
}

pub fn render_detail_flyout(
    kind: DetailChartKind,
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    db: Option<&HistoryStore>,
    cfg: &AppConfig,
    range: HistoryRange,
    hover_pos: Option<(f64, f64)>,
) -> Option<RenderedFlyout> {
    let pal = cfg.theme.palette();
    let w = FLYOUT_W;
    let h = FLYOUT_H;
    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();

    c.draw_liquid_glass_shell(w, h, 18.0, pal.window_tint, pal.border, pal.specular, pal.is_light);
    c.draw_glass_card(10.0, 10.0, w - 20.0, h - 20.0, 12.0, pal.card_bg, pal.border, pal.specular);

    let (title, subtitle) = match kind {
        DetailChartKind::CpuHistory => ("CPU", format!("{} · {}", cfg.format_temp_short(snap.sensors.cpu_temp_c.unwrap_or(35.0)), snap.cpu.brand.chars().take(18).collect::<String>())),
        DetailChartKind::CpuCores => ("CPU CORES", format!("{}P + {}E Cores", snap.cpu.performance_cores, snap.cpu.efficiency_cores)),
        DetailChartKind::GpuHistory => ("GPU", snap.gpu.devices.first().map(|g| g.name.clone()).unwrap_or_else(|| "Apple GPU".into())),
        DetailChartKind::MemoryPressure => ("MEMORY PRESSURE", format!("{} / {}", format_bytes(snap.memory.used_bytes), format_bytes(snap.memory.total_bytes))),
        DetailChartKind::DiskActivity => ("DISK ACTIVITY", format!("IOPS R:{:.0} W:{:.0}", snap.disks.activity.read_iops, snap.disks.activity.write_iops)),
        DetailChartKind::NetworkBandwidth => ("NETWORK", snap.network.primary_interface.clone().unwrap_or_else(|| "Primary".into())),
        DetailChartKind::SensorsTemp => ("TEMPERATURE", format!("{} Sensors · {} Fans", snap.sensors.temperatures.len(), snap.sensors.fans.len())),
        DetailChartKind::BatteryLevel => (if snap.battery.present { "BATTERY" } else { "SYSTEM POWER" }, snap.battery.power_source.clone()),
    };

    c.draw_text(title, 22.0, h - 28.0, 11.2, true, pal.text_muted);
    c.draw_text(&subtitle, 22.0, h - 41.0, 9.2, false, pal.text_secondary);

    // Clickable timeframe selector pills right in the flyout header (Live | 1h | 24h | 7d | 30d)!
    if kind != DetailChartKind::CpuCores {
        let ranges = [
            HistoryRange::Live,
            HistoryRange::OneHour,
            HistoryRange::TwentyFourHours,
            HistoryRange::SevenDays,
            HistoryRange::ThirtyDays,
        ];
        let pw = 30.0;
        let ph = 17.5;
        let gap = 3.5;
        let total_w = ranges.len() as f64 * pw + (ranges.len() - 1) as f64 * gap;
        let mut rx = w - 20.0 - total_w;
        let ry = h - 35.0;
        let dummy_ui = PanelUiState {
            hover_pos,
            ..PanelUiState::default()
        };
        for r in ranges {
            draw_pill_button(
                &c,
                &mut hits,
                &dummy_ui,
                &pal,
                CGRect::new(rx, ry, pw, ph),
                r.label(),
                range == r,
                UiAction::FlyoutSelectRange(r),
            );
            rx += pw + gap;
        }
    }

    let chart_rect = CGRect::new(20.0, 44.0, w - 40.0, 128.0);
    c.fill_rounded_rect(chart_rect.origin.x, chart_rect.origin.y, chart_rect.size.width, chart_rect.size.height, 6.0, pal.well_bg);

    let (stat1, stat2, stat3) = match kind {
        DetailChartKind::CpuHistory => {
            let series: Vec<(f64, f64)> = if range == HistoryRange::Live {
                hist.cpu.iter().copied().collect()
            } else if let Some(store) = db {
                let s = store.query_cpu_series(range, snap.timestamp.timestamp(), 96);
                if s.is_empty() { hist.cpu.iter().copied().collect() } else { s }
            } else {
                hist.cpu.iter().copied().collect()
            };
            draw_flyout_grid(&c, &pal, chart_rect, ["33%", "66%", "100%"]);
            c.draw_stacked_histogram(chart_rect, &series, 96, pal.cpu_user, pal.cpu_sys);

            let totals: Vec<f64> = series.iter().map(|&(u, s)| (u + s).min(100.0)).collect();
            let avg = if totals.is_empty() { 0.0 } else { totals.iter().sum::<f64>() / totals.len() as f64 };
            let pk = totals.iter().copied().fold(0.0f64, f64::max);

            if let Some((hx, hy)) = hover_pos {
                if chart_rect.contains(hx, hy) && !series.is_empty() {
                    let frac = ((hx - chart_rect.origin.x) / chart_rect.size.width).clamp(0.0, 1.0);
                    let idx = ((frac * (series.len() - 1) as f64).round() as usize).min(series.len() - 1);
                    let (u, s) = series[idx];
                    let px = chart_rect.origin.x + (idx as f64 / (series.len().max(2) - 1) as f64) * chart_rect.size.width;
                    c.line(px, chart_rect.origin.y + 2.0, px, chart_rect.origin.y + chart_rect.size.height - 2.0, 1.0, pal.accent);
                    let tip = format!("{} · {:.1}% (U {:.1}% / S {:.1}%)", relative_time_label(range, idx, series.len()), (u + s).min(100.0), u, s);
                    let tw = (tip.len() as f64 * 5.7 + 16.0).min(chart_rect.size.width - 8.0);
                    let tx = (px - tw * 0.5).clamp(chart_rect.origin.x + 4.0, chart_rect.origin.x + chart_rect.size.width - tw - 4.0);
                    let ty = chart_rect.origin.y + chart_rect.size.height - 22.0;
                    c.fill_rounded_rect(tx, ty, tw, 18.0, 5.0, Rgba(0.06, 0.08, 0.14, 0.92));
                    c.stroke_rounded_rect(tx, ty, tw, 18.0, 5.0, 0.8, pal.accent);
                    c.draw_text_center(&tip, tx + tw * 0.5, ty + 4.8, 8.8, true, true, pal.text_primary);
                }
            }
            (
                format!("Now {:.1}% (U {:.0}% · S {:.0}%)", snap.cpu.total_pct, snap.cpu.user_pct, snap.cpu.system_pct),
                format!("Avg {:.1}%", avg),
                format!("Peak {:.1}%", pk),
            )
        }
        DetailChartKind::CpuCores => {
            draw_flyout_grid(&c, &pal, chart_rect, ["33%", "66%", "100%"]);
            let mut ordered: Vec<_> = snap.cpu.cores.iter().filter(|co| !co.is_efficiency).collect();
            ordered.extend(snap.cpu.cores.iter().filter(|co| co.is_efficiency));
            let n = ordered.len().max(1);
            let slot_w = (chart_rect.size.width - 12.0) / n as f64;
            let mut hov_core: Option<(usize, f64, f64, bool)> = None;

            for (i, core) in ordered.iter().enumerate() {
                let bx = chart_rect.origin.x + 6.0 + i as f64 * slot_w;
                let bw = (slot_w - 3.5).max(4.0);
                let col = if core.is_efficiency { pal.ecore } else { pal.pcore };
                let u_h = (core.user_pct / 100.0).clamp(0.0, 1.0) * (chart_rect.size.height - 18.0);
                let s_h = (core.system_pct / 100.0).clamp(0.0, 1.0) * (chart_rect.size.height - 18.0);
                let by = chart_rect.origin.y + 14.0;
                c.fill_rounded_rect(bx, by, bw, u_h.max(2.0), 2.5, col);
                if s_h > 0.5 {
                    c.fill_rounded_rect(bx, by + u_h, bw, s_h, 2.0, col.with_alpha(0.55));
                }
                let lbl = if core.is_efficiency {
                    format!("E{}", i.saturating_sub(snap.cpu.performance_cores) + 1)
                } else {
                    format!("P{}", i + 1)
                };
                c.draw_text_center(&lbl, bx + bw * 0.5, chart_rect.origin.y + 3.0, 7.2, true, false, pal.text_secondary);

                if let Some((hx, hy)) = hover_pos {
                    if hy >= chart_rect.origin.y && hy <= chart_rect.origin.y + chart_rect.size.height && hx >= bx && hx <= bx + slot_w {
                        c.stroke_rounded_rect(bx - 1.0, by, bw + 2.0, chart_rect.size.height - 16.0, 3.0, 1.0, pal.specular);
                        hov_core = Some((i, core.user_pct, core.system_pct, core.is_efficiency));
                    }
                }
            }
            if let Some((i, u, s, is_e)) = hov_core {
                let kind_lbl = if is_e { format!("Efficiency Core E{}", i.saturating_sub(snap.cpu.performance_cores) + 1) } else { format!("Performance Core P{}", i + 1) };
                let tip = format!("{kind_lbl}: {:.1}% (U {:.1}% · S {:.1}%)", (u + s).min(100.0), u, s);
                let tw = (tip.len() as f64 * 5.7 + 16.0).min(chart_rect.size.width - 8.0);
                let tx = chart_rect.origin.x + (chart_rect.size.width - tw) * 0.5;
                let ty = chart_rect.origin.y + chart_rect.size.height - 22.0;
                c.fill_rounded_rect(tx, ty, tw, 18.0, 5.0, Rgba(0.06, 0.08, 0.14, 0.92));
                c.stroke_rounded_rect(tx, ty, tw, 18.0, 5.0, 0.8, pal.accent);
                c.draw_text_center(&tip, tx + tw * 0.5, ty + 4.8, 8.8, true, true, pal.text_primary);
            }
            let p_avg = ordered.iter().filter(|co| !co.is_efficiency).map(|co| co.total_pct).sum::<f64>() / snap.cpu.performance_cores.max(1) as f64;
            let e_avg = ordered.iter().filter(|co| co.is_efficiency).map(|co| co.total_pct).sum::<f64>() / snap.cpu.efficiency_cores.max(1) as f64;
            (
                format!("P-Cores {:.0}%", p_avg),
                format!("E-Cores {:.0}%", e_avg),
                format!("Load {:.2}", snap.cpu.load_1m),
            )
        }
        DetailChartKind::GpuHistory => {
            let series: Vec<f64> = hist.gpu.iter().copied().collect();
            draw_flyout_grid(&c, &pal, chart_rect, ["33%", "66%", "100%"]);
            c.draw_smooth_area_chart(chart_rect, &series, 100.0, pal.gpu, 0.36);
            let dummy = PanelUiState { hover_pos, ..PanelUiState::default() };
            draw_chart_hover_overlay(&c, &dummy, &pal, chart_rect, &series, 100.0, pal.gpu, |v| format!("{:.1}% GPU", v));
            let avg = if series.is_empty() { 0.0 } else { series.iter().sum::<f64>() / series.len() as f64 };
            let pk = series.iter().copied().fold(0.0f64, f64::max);
            (
                format!("GPU {:.0}% · {} FPS", snap.gpu.primary_utilization_pct, display_refresh_fps()),
                format!("Avg {:.1}%", avg),
                format!("Peak {:.1}%", pk),
            )
        }
        DetailChartKind::MemoryPressure => {
            let series: Vec<f64> = if range == HistoryRange::Live {
                hist.memory_pressure.iter().copied().collect()
            } else if let Some(store) = db {
                let s = store.query_memory_pressure_series(range, snap.timestamp.timestamp(), 96);
                if s.is_empty() { hist.memory_pressure.iter().copied().collect() } else { s }
            } else {
                hist.memory_pressure.iter().copied().collect()
            };
            draw_flyout_grid(&c, &pal, chart_rect, ["33%", "66%", "100%"]);
            c.draw_smooth_area_chart(chart_rect, &series, 100.0, pal.mem_app, 0.36);
            let dummy = PanelUiState { hover_pos, ..PanelUiState::default() };
            draw_chart_hover_overlay(&c, &dummy, &pal, chart_rect, &series, 100.0, pal.mem_app, |v| format!("{:.0}% Pressure", v));
            let avg = if series.is_empty() { 0.0 } else { series.iter().sum::<f64>() / series.len() as f64 };
            let pk = series.iter().copied().fold(0.0f64, f64::max);
            (
                format!("App {} · Wired {}", format_bytes(snap.memory.app_bytes), format_bytes(snap.memory.wired_bytes)),
                format!("Avg {:.0}%", avg),
                format!("Peak {:.0}%", pk),
            )
        }
        DetailChartKind::DiskActivity => {
            let series: Vec<(f64, f64)> = if range == HistoryRange::Live {
                hist.disk_io.iter().copied().collect()
            } else if let Some(store) = db {
                let s = store.query_disk_series(range, snap.timestamp.timestamp(), 96);
                if s.is_empty() { hist.disk_io.iter().copied().collect() } else { s }
            } else {
                hist.disk_io.iter().copied().collect()
            };
            let pk = series.iter().map(|&(a, b)| a.max(b)).fold(1024.0 * 64.0, f64::max);
            c.draw_centered_mirrored_waveform(chart_rect, &series, pk, 96, pal.disk_read, pal.disk_write, pal.grid);
            if let Some((hx, hy)) = hover_pos {
                if chart_rect.contains(hx, hy) && !series.is_empty() {
                    let frac = ((hx - chart_rect.origin.x) / chart_rect.size.width).clamp(0.0, 1.0);
                    let idx = ((frac * (series.len() - 1) as f64).round() as usize).min(series.len() - 1);
                    let (r, wv) = series[idx];
                    let px = chart_rect.origin.x + (idx as f64 / (series.len().max(2) - 1) as f64) * chart_rect.size.width;
                    c.line(px, chart_rect.origin.y + 2.0, px, chart_rect.origin.y + chart_rect.size.height - 2.0, 1.0, pal.disk_read);
                    let tip = format!("{} · R {} / W {}", relative_time_label(range, idx, series.len()), format_rate(r), format_rate(wv));
                    let tw = (tip.len() as f64 * 5.7 + 16.0).min(chart_rect.size.width - 8.0);
                    let tx = (px - tw * 0.5).clamp(chart_rect.origin.x + 4.0, chart_rect.origin.x + chart_rect.size.width - tw - 4.0);
                    let ty = chart_rect.origin.y + chart_rect.size.height - 22.0;
                    c.fill_rounded_rect(tx, ty, tw, 18.0, 5.0, Rgba(0.06, 0.08, 0.14, 0.92));
                    c.stroke_rounded_rect(tx, ty, tw, 18.0, 5.0, 0.8, pal.disk_read);
                    c.draw_text_center(&tip, tx + tw * 0.5, ty + 4.8, 8.8, true, true, pal.text_primary);
                }
            }
            (
                format!("Read {}", format_rate(snap.disks.activity.read_bytes_per_sec)),
                format!("Write {}", format_rate(snap.disks.activity.write_bytes_per_sec)),
                format!("Peak {}", format_rate(pk)),
            )
        }
        DetailChartKind::NetworkBandwidth => {
            let series_dn_up: Vec<(f64, f64)> = if range == HistoryRange::Live {
                hist.network.iter().copied().collect()
            } else if let Some(store) = db {
                let s = store.query_network_series(range, snap.timestamp.timestamp(), 96);
                if s.is_empty() { hist.network.iter().copied().collect() } else { s }
            } else {
                hist.network.iter().copied().collect()
            };
            let series_up_dn: Vec<(f64, f64)> = series_dn_up.iter().map(|&(d, u)| (u, d)).collect();
            let pk = series_up_dn.iter().map(|&(a, b)| a.max(b)).fold(1024.0 * 16.0, f64::max);
            c.draw_centered_mirrored_waveform(chart_rect, &series_up_dn, pk, 96, pal.net_up, pal.net_down, pal.grid);
            if let Some((hx, hy)) = hover_pos {
                if chart_rect.contains(hx, hy) && !series_up_dn.is_empty() {
                    let frac = ((hx - chart_rect.origin.x) / chart_rect.size.width).clamp(0.0, 1.0);
                    let idx = ((frac * (series_up_dn.len() - 1) as f64).round() as usize).min(series_up_dn.len() - 1);
                    let (up, dn) = series_up_dn[idx];
                    let px = chart_rect.origin.x + (idx as f64 / (series_up_dn.len().max(2) - 1) as f64) * chart_rect.size.width;
                    c.line(px, chart_rect.origin.y + 2.0, px, chart_rect.origin.y + chart_rect.size.height - 2.0, 1.0, pal.net_down);
                    let tip = format!("{} · ↑ {}  ↓ {}", relative_time_label(range, idx, series_up_dn.len()), format_rate(up), format_rate(dn));
                    let tw = (tip.len() as f64 * 5.7 + 16.0).min(chart_rect.size.width - 8.0);
                    let tx = (px - tw * 0.5).clamp(chart_rect.origin.x + 4.0, chart_rect.origin.x + chart_rect.size.width - tw - 4.0);
                    let ty = chart_rect.origin.y + chart_rect.size.height - 22.0;
                    c.fill_rounded_rect(tx, ty, tw, 18.0, 5.0, Rgba(0.06, 0.08, 0.14, 0.92));
                    c.stroke_rounded_rect(tx, ty, tw, 18.0, 5.0, 0.8, pal.net_down);
                    c.draw_text_center(&tip, tx + tw * 0.5, ty + 4.8, 8.8, true, true, pal.text_primary);
                }
            }
            (
                format!("↑ {}", format_rate(snap.network.total_tx_bytes_per_sec)),
                format!("↓ {}", format_rate(snap.network.total_rx_bytes_per_sec)),
                format!("Peak {}", format_rate(pk)),
            )
        }
        DetailChartKind::SensorsTemp => {
            let series: Vec<f64> = if range == HistoryRange::Live {
                hist.cpu_temp_c.iter().copied().collect()
            } else if let Some(store) = db {
                let s = store.query_temp_series(range, snap.timestamp.timestamp(), 96);
                if s.is_empty() { hist.cpu_temp_c.iter().copied().collect() } else { s }
            } else {
                hist.cpu_temp_c.iter().copied().collect()
            };
            draw_flyout_grid(&c, &pal, chart_rect, ["35°C", "70°C", "105°C"]);
            c.draw_smooth_area_chart(chart_rect, &series, 105.0, pal.cpu_sys, 0.36);
            let dummy = PanelUiState { hover_pos, ..PanelUiState::default() };
            draw_chart_hover_overlay(&c, &dummy, &pal, chart_rect, &series, 105.0, pal.cpu_sys, |v| cfg.format_temp(v));
            let min_t = series.iter().copied().fold(f64::INFINITY, f64::min);
            let max_t = series.iter().copied().fold(0.0f64, f64::max);
            (
                format!("CPU {}", cfg.format_temp(snap.sensors.cpu_temp_c.unwrap_or(35.0))),
                format!("Min {}", if min_t.is_finite() { cfg.format_temp(min_t) } else { "—".into() }),
                format!("Max {}", cfg.format_temp(max_t)),
            )
        }
        DetailChartKind::BatteryLevel => {
            let series: Vec<f64> = if snap.battery.present {
                if range == HistoryRange::Live {
                    hist.battery_pct.iter().copied().collect()
                } else if let Some(store) = db {
                    let s = store.query_battery_series(range, snap.timestamp.timestamp(), 96);
                    if s.is_empty() { hist.battery_pct.iter().copied().collect() } else { s }
                } else {
                    hist.battery_pct.iter().copied().collect()
                }
            } else {
                hist.cpu.iter().map(|&(u, s)| u + s).collect()
            };
            draw_flyout_grid(&c, &pal, chart_rect, ["33%", "66%", "100%"]);
            c.draw_smooth_area_chart(chart_rect, &series, 100.0, pal.good, 0.36);
            let dummy = PanelUiState { hover_pos, ..PanelUiState::default() };
            draw_chart_hover_overlay(&c, &dummy, &pal, chart_rect, &series, 100.0, pal.good, |v| format!("{:.0}%", v));
            let pw = snap.sensors.total_power_watts.map(|w| format!("{:.1} W", w)).unwrap_or_else(|| "AC".into());
            (
                if snap.battery.present { format!("Charge {:.0}%", snap.battery.percentage) } else { format!("Power {pw}") },
                format!("Health {:.0}%", snap.battery.health_pct.unwrap_or(100.0)),
                snap.battery.power_source.clone(),
            )
        }
    };

    // Bottom live summary strip inside the flyout
    c.draw_mono(&stat1, 22.0, 21.0, 9.6, true, pal.text_primary);
    c.draw_text_center(&stat2, w * 0.62, 21.0, 9.4, true, false, pal.text_secondary);
    c.draw_text_right(&stat3, w - 22.0, 21.0, 9.6, true, true, pal.accent);

    Some(RenderedFlyout {
        image: c.finish()?,
        hits,
        width: w,
        height: h,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menubar_widgets::*;
    use crate::settings_ui::{render_settings_window, SettingsUiState};
    use ostat_core::TelemetryCollector;

    #[test]
    fn renders_all_10_panels_themes_widgets_and_studio_settings() {
        let mut collector = TelemetryCollector::new(16);
        let snap = collector.sample();
        let ui = PanelUiState::default();
        for &theme in ThemeId::ALL {
            let mut cfg = AppConfig::default();
            cfg.theme = theme;
            let pal = theme.palette();
            assert!(render_cpu_widget(&snap, &collector.history, &cfg, &pal, pal.text_primary).is_some());
            assert!(render_mem_widget(&snap, &collector.history, &cfg, &pal, pal.text_primary).is_some());
            assert!(render_disk_widget(&snap, &collector.history, &cfg, &pal, pal.text_primary).is_some());
            assert!(render_net_widget(&snap, &collector.history, &cfg, &pal, pal.text_primary).is_some());
            assert!(render_sensor_widget(&snap, &collector.history, &cfg, &pal, pal.text_primary).is_some());
            assert!(render_battery_widget(&snap, &collector.history, &cfg, &pal, pal.text_primary).is_some());
            assert!(render_weather_widget(&snap, &collector.history, &cfg, &pal, pal.text_primary).is_some());
            assert!(render_astronomy_widget(&snap, &collector.history, &cfg, &pal, pal.text_primary).is_some());
            assert!(render_clock_widget(&snap, &collector.history, &cfg, &pal, pal.text_primary).is_some());
            assert!(render_combined_widget(&snap, &collector.history, &cfg, &pal, pal.text_primary).is_some());

            for kind in [
                PanelKind::Cpu,
                PanelKind::Memory,
                PanelKind::Disks,
                PanelKind::Network,
                PanelKind::Sensors,
                PanelKind::Battery,
                PanelKind::Time,
                PanelKind::Astronomy,
                PanelKind::Weather,
                PanelKind::Combined,
            ] {
                let p = render_panel(kind, &snap, &collector.history, None, &cfg, &ui)
                    .expect("panel render");
                assert!(!p.hits.is_empty());
            }

            for tab in 0..12 {
                let sui = SettingsUiState {
                    active_tab: tab,
                    hover_pos: None,
                    token_picker_open: tab >= 2,
                    token_picker_scroll: 0.0,
                };
                assert!(render_settings_window(&cfg, Some(&snap), &collector.history, None, &[], &sui).is_some());
            }

            for fk in [
                DetailChartKind::CpuHistory,
                DetailChartKind::CpuCores,
                DetailChartKind::GpuHistory,
                DetailChartKind::MemoryPressure,
                DetailChartKind::DiskActivity,
                DetailChartKind::NetworkBandwidth,
                DetailChartKind::SensorsTemp,
                DetailChartKind::BatteryLevel,
            ] {
                assert!(render_detail_flyout(
                    fk,
                    &snap,
                    &collector.history,
                    None,
                    &cfg,
                    HistoryRange::Live,
                    Some((160.0, 100.0)),
                )
                .is_some());
            }
        }
    }
}
