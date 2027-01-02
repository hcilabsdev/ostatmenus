use ostat_core::alerts::{AlertEvent, AlertMetric};
use ostat_core::{TelemetryHistory, TelemetrySnapshot};
use ostat_history::HistoryStore;

use crate::cg::{CGRect, Canvas, OwnedCgImage};
use crate::config::AppConfig;
use crate::panels::{render_panel, HitRegion, PanelKind, PanelUiState, UiAction};
use crate::theme::{Rgba, ThemeId, ThemePalette};
use crate::tokens::{catalog_for_module, draw_token, token_width, MenubarToken};

pub const SETTINGS_W: f64 = 880.0;
pub const SETTINGS_H: f64 = 620.0;

pub const PICKER_ROW_H: f64 = 25.0;
pub const PICKER_SEC_H: f64 = 24.0;
pub const PICKER_MAX_H: f64 = 476.0;

pub struct SettingsUiState {
    pub active_tab: usize,
    pub hover_pos: Option<(f64, f64)>,
    pub token_picker_open: bool,
    pub token_picker_scroll: f64,
    pub peer_active_pin: Option<String>,
    pub peer_pin_ttl_secs: u64,
    pub peer_host_hint: String,
    pub peer_bound_port: u16,
    pub peer_paired_count: usize,
    pub peer_connected_count: usize,
}

impl Default for SettingsUiState {
    fn default() -> Self {
        Self {
            active_tab: 3, // Opens directly on CPU & GPU Studio preview!
            hover_pos: None,
            token_picker_open: false,
            token_picker_scroll: 0.0,
            peer_active_pin: None,
            peer_pin_ttl_secs: 0,
            peer_host_hint: String::new(),
            peer_bound_port: ostat_core::peer_mesh::DEFAULT_PEER_PORT,
            peer_paired_count: 0,
            peer_connected_count: 0,
        }
    }
}

pub fn active_module_id(tab: usize) -> Option<&'static str> {
    match tab {
        2 => Some("weather"),
        3 => Some("cpu"),
        4 => Some("memory"),
        5 => Some("disks"),
        6 => Some("network"),
        7 => Some("sensors"),
        8 => Some("battery"),
        9 => Some("clock"),
        10 => Some("astronomy"),
        11 => Some("combined"),
        _ => None,
    }
}

fn token_picker_content_height(mod_id: &str) -> f64 {
    let sections = catalog_for_module(mod_id);
    let mut total = 14.0;
    for (si, &(_hdr, toks)) in sections.iter().enumerate() {
        if si > 0 {
            total += 8.0; // section divider gap
        }
        total += PICKER_SEC_H;
        total += toks.len() as f64 * PICKER_ROW_H;
    }
    total
}

pub fn token_picker_max_scroll(mod_id: &str) -> f64 {
    (token_picker_content_height(mod_id) - PICKER_MAX_H).max(0.0)
}

pub struct RenderedSettings {
    pub image: OwnedCgImage,
    pub hits: Vec<HitRegion>,
}

fn is_hov(ui: &SettingsUiState, r: CGRect) -> bool {
    ui.hover_pos.map(|(x, y)| r.contains(x, y)).unwrap_or(false)
}

fn draw_toggle_switch(
    c: &Canvas,
    hits: &mut Vec<HitRegion>,
    pal: &ThemePalette,
    x: f64,
    y: f64,
    on: bool,
    action: UiAction,
) {
    let w = 42.0;
    let h = 22.0;
    let rect = CGRect::new(x, y, w, h);
    let track = if on { pal.accent } else { Rgba(0.45, 0.48, 0.56, 0.45) };
    c.fill_rounded_rect(x, y, w, h, 11.0, track);
    let knob_x = if on { x + w - 11.0 } else { x + 11.0 };
    c.fill_circle(knob_x, y + 11.0, 8.5, Rgba(1.0, 1.0, 1.0, 0.98));
    if on {
        c.draw_text_center("✓", knob_x, y + 7.2, 9.5, false, true, pal.accent);
    }
    hits.push(HitRegion { rect, action });
}

fn draw_pill(
    c: &Canvas,
    hits: &mut Vec<HitRegion>,
    ui: &SettingsUiState,
    pal: &ThemePalette,
    rect: CGRect,
    label: &str,
    active: bool,
    action: UiAction,
) {
    let hov = is_hov(ui, rect);
    let bg = if active {
        pal.accent.with_alpha(0.78)
    } else if hov {
        pal.card_hover
    } else {
        pal.pill_bg
    };
    let fg = if active { Rgba(1.0, 1.0, 1.0, 1.0) } else { pal.text_primary };
    c.fill_rounded_rect(rect.origin.x, rect.origin.y, rect.size.width, rect.size.height, 7.0, bg);
    c.stroke_rounded_rect(
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
        7.0,
        0.9,
        if active { pal.accent } else { pal.border },
    );
    c.draw_text_center(
        label,
        rect.origin.x + rect.size.width * 0.5,
        rect.origin.y + rect.size.height * 0.27,
        10.2,
        false,
        active || hov,
        fg,
    );
    hits.push(HitRegion { rect, action });
}

fn draw_color_row(c: &Canvas, pal: &ThemePalette, x: f64, y: f64, w: f64, label: &str, swatch: Rgba) {
    c.draw_glass_card(x, y, w, 24.0, 6.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text(label, x + 10.0, y + 7.5, 10.5, false, pal.text_secondary);
    c.fill_rounded_rect(x + w - 34.0, y + 3.0, 30.0, 18.0, 4.0, swatch);
}

pub fn render_settings_window(
    cfg: &AppConfig,
    snap: Option<&TelemetrySnapshot>,
    hist: &TelemetryHistory,
    db: Option<&HistoryStore>,
    alerts: &[AlertEvent],
    ui: &SettingsUiState,
) -> Option<RenderedSettings> {
    let w = SETTINGS_W;
    let h = SETTINGS_H;
    let pal = cfg.theme.palette();
    let c = Canvas::new(w, h, 2.0)?;
    let mut hits = Vec::new();

    // Base Liquid Glass inspector canvas (translucent on macOS over NSGlassEffectView; opaque Obsidian/Paper on Windows)
    #[cfg(target_os = "windows")]
    let base_tint = if pal.is_light {
        Rgba(0.95, 0.96, 0.98, 1.0)
    } else {
        Rgba(0.055, 0.062, 0.082, 1.0)
    };
    #[cfg(not(target_os = "windows"))]
    let base_tint = if pal.is_light {
        Rgba(0.95, 0.97, 1.00, 0.28)
    } else {
        Rgba(0.05, 0.06, 0.10, 0.34)
    };
    c.fill_rect(0.0, 0.0, w, h, base_tint);
    c.stroke_rounded_rect(0.5, 0.5, w - 1.0, h - 1.0, 16.0, 1.0, pal.border);
    c.line(18.0, h - 1.0, w - 18.0, h - 1.0, 1.0, pal.specular);

    // Pane 1: Left Icon Rail (58pt wide)
    let rail_w = 58.0;
    #[cfg(target_os = "windows")]
    let rail_bg = if pal.is_light {
        Rgba(0.90, 0.92, 0.95, 1.0)
    } else {
        Rgba(0.038, 0.043, 0.058, 1.0)
    };
    #[cfg(not(target_os = "windows"))]
    let rail_bg = if pal.is_light {
        Rgba(0.88, 0.91, 0.97, 0.36)
    } else {
        Rgba(0.03, 0.04, 0.07, 0.44)
    };
    c.fill_rect(0.0, 0.0, rail_w, h, rail_bg);
    c.line(rail_w, 0.0, rail_w, h, 0.8, pal.border);

    let rail_icons = [
        "gear",      // 0: General & Themes
        "bell",      // 1: Alerts
        "weather",   // 2: Weather
        "cpu",       // 3: CPU & GPU
        "memory",    // 4: Memory
        "disks",     // 5: Disks
        "network",   // 6: Network
        "sensors",   // 7: Sensors
        "battery",   // 8: Power / Battery
        "time",      // 9: Time
        "astronomy", // 10: Astronomy
        "combined",  // 11: Combined
    ];

    for (idx, icon) in rail_icons.iter().enumerate() {
        let ry = h - 78.0 - idx as f64 * 39.0;
        let rect = CGRect::new(11.0, ry, 36.0, 32.0);
        let active = ui.active_tab == idx;
        let hov = is_hov(ui, rect);
        if active {
            c.fill_rounded_rect(rect.origin.x, rect.origin.y, rect.size.width, rect.size.height, 8.0, pal.accent);
        } else if hov {
            c.fill_rounded_rect(rect.origin.x, rect.origin.y, rect.size.width, rect.size.height, 8.0, pal.pill_bg);
        }
        let col = if active {
            Rgba(1.0, 1.0, 1.0, 1.0)
        } else {
            Rgba(0.86, 0.90, 0.96, 0.88)
        };
        c.draw_vector_icon(icon, rect.origin.x + 18.0, rect.origin.y + 16.0, 18.0, col);
        hits.push(HitRegion {
            rect,
            action: UiAction::SelectSettingsTab(idx),
        });
    }

    // Bottom Theme Quick-Toggle button (◐) on left icon rail
    let th_rect = CGRect::new(11.0, 16.0, 36.0, 32.0);
    if is_hov(ui, th_rect) {
        c.fill_rounded_rect(th_rect.origin.x, th_rect.origin.y, th_rect.size.width, th_rect.size.height, 8.0, pal.pill_bg);
    }
    c.draw_vector_icon("theme", 29.0, 32.0, 16.0, pal.text_primary);
    hits.push(HitRegion {
        rect: th_rect,
        action: UiAction::CycleTheme,
    });

    // Route content area based on tab
    match ui.active_tab {
        0 => draw_general_and_themes_page(&c, &mut hits, ui, cfg, &pal, rail_w, w, h),
        1 => draw_alerts_page(&c, &mut hits, ui, cfg, alerts, &pal, rail_w, w, h),
        11 => draw_combined_studio_page(&c, &mut hits, ui, cfg, snap, hist, db, &pal, rail_w, w, h),
        module_tab => draw_module_studio_page(&c, &mut hits, ui, cfg, snap, hist, db, &pal, rail_w, w, h, module_tab),
    }

    Some(RenderedSettings {
        image: c.finish()?,
        hits,
    })
}

fn draw_module_studio_page(
    c: &Canvas,
    hits: &mut Vec<HitRegion>,
    ui: &SettingsUiState,
    cfg: &AppConfig,
    snap: Option<&TelemetrySnapshot>,
    hist: &TelemetryHistory,
    db: Option<&HistoryStore>,
    pal: &ThemePalette,
    rail_w: f64,
    w: f64,
    h: f64,
    tab: usize,
) {
    // Pane 2: Center Calm Sapphire Preview Stage
    let stage_w = 378.0;
    let sx = rail_w;
    #[cfg(target_os = "windows")]
    c.fill_rounded_gradient_v(
        sx,
        0.0,
        stage_w,
        h,
        0.0,
        Rgba(0.095, 0.125, 0.205, 1.0),
        Rgba(0.055, 0.072, 0.125, 1.0),
    );
    #[cfg(not(target_os = "windows"))]
    c.fill_rounded_gradient_v(
        sx,
        0.0,
        stage_w,
        h,
        0.0,
        Rgba(0.14, 0.22, 0.48, 0.44),
        Rgba(0.08, 0.12, 0.28, 0.52),
    );
    c.line(sx + stage_w, 0.0, sx + stage_w, h, 0.8, pal.border);

    let (mod_id, title, enabled, style_lbl, has_style): (&'static str, &str, bool, &str, bool) = match tab {
        2 => ("weather", "Weather", cfg.show_weather, "Icon + Temp", false),
        3 => ("cpu", "CPU & GPU", cfg.show_cpu, cfg.cpu_style.label(), true),
        4 => ("memory", "Memory", cfg.show_memory, cfg.mem_style.label(), true),
        5 => ("disks", "Disks", cfg.show_disks, cfg.disk_style.label(), true),
        6 => ("network", "Network", cfg.show_network, cfg.net_style.label(), true),
        7 => ("sensors", "Sensors", cfg.show_sensors, cfg.sensor_style.label(), true),
        8 => ("battery", "Power", cfg.show_battery, cfg.battery_style.label(), true),
        9 => ("clock", "Time", cfg.show_clock, cfg.clock_style.label(), true),
        _ => ("astronomy", "Astronomy", cfg.show_astronomy, "Planet Icon", false),
    };

    // Big Module Toggle + Bold Title
    draw_toggle_switch(c, hits, pal, sx + 26.0, h - 54.0, enabled, UiAction::ToggleModule(mod_id));
    c.draw_text_semibold(title, sx + 78.0, h - 51.0, 22.0, Rgba(1.0, 1.0, 1.0, 1.0));

    // Live Graphical Menubar Builder Bar (Tokens right-aligned next to `+`, click any token to remove!)
    let mb_x = sx + 26.0;
    let mb_y = h - 104.0;
    let mb_w = stage_w - 52.0;
    let plus_rect = draw_menubar_builder_bar(c, hits, ui, cfg, snap, hist, pal, mod_id, mb_x, mb_y, mb_w);

    // Live 1:1 Exact Dropdown Panel Preview inside Center Stage (always 100% synced!)
    let card_x = sx + 26.0;
    let card_w = mb_w;
    let card_h = h - 132.0;
    let card_y = 18.0;
    draw_synced_panel_in_stage(
        c,
        tab_to_panel_kind(tab),
        snap,
        hist,
        db,
        cfg,
        CGRect::new(card_x, card_y, card_w, card_h),
    );

    // Pane 3: Right Inspector Pane
    let ix = sx + stage_w + 22.0;
    let iw = w - ix - 22.0;
    let mut iy = h - 44.0;

    c.draw_text_semibold("Menu Colors", ix, iy, 12.5, pal.text_primary);
    iy -= 30.0;
    draw_color_row(c, pal, ix, iy, iw, "Section Header", pal.text_muted);
    iy -= 30.0;
    draw_color_row(c, pal, ix, iy, iw, "Primary Accent", pal.cpu_user);
    iy -= 30.0;
    draw_color_row(c, pal, ix, iy, iw, "Secondary / System", pal.cpu_sys);
    iy -= 30.0;
    draw_color_row(c, pal, ix, iy, iw, "Highlight / Thermal", pal.mem_comp);
    iy -= 36.0;

    c.draw_text_semibold("Menu Bar Composer", ix, iy, 12.5, pal.text_primary);
    iy -= 18.0;
    c.draw_text("Drag items above to reorder, click to remove, + to add · ⌘+drag in menu bar.", ix, iy, 9.2, false, pal.text_secondary);
    iy -= 34.0;

    let tok_count = cfg.tokens_for(mod_id).len();
    c.draw_text(&format!("Active Items: {tok_count}"), ix, iy + 8.0, 11.0, false, pal.text_secondary);
    draw_pill(
        c,
        hits,
        ui,
        pal,
        CGRect::new(ix + iw - 122.0, iy, 122.0, 26.0),
        "Reset Default",
        false,
        UiAction::ResetMenubarTokens(mod_id),
    );
    iy -= 34.0;

    if has_style {
        c.draw_text("Quick Preset", ix, iy + 8.0, 11.0, false, pal.text_secondary);
        draw_pill(
            c,
            hits,
            ui,
            pal,
            CGRect::new(ix + iw - 148.0, iy, 148.0, 26.0),
            &format!("{style_lbl}  ▾"),
            true,
            UiAction::CycleModuleStyle(mod_id),
        );
        iy -= 34.0;
    }

    c.draw_text("Process Rows", ix, iy + 8.0, 11.0, false, pal.text_secondary);
    draw_pill(
        c,
        hits,
        ui,
        pal,
        CGRect::new(ix + iw - 110.0, iy, 110.0, 26.0),
        &format!("Count: {}  ▾", cfg.process_count),
        false,
        UiAction::CycleProcessCount,
    );
    iy -= 34.0;

    if tab == 5 || tab == 6 {
        c.draw_text("Activity Graph", ix, iy + 8.0, 11.0, false, pal.text_secondary);
        draw_pill(
            c,
            hits,
            ui,
            pal,
            CGRect::new(ix + iw - 148.0, iy, 148.0, 26.0),
            if cfg.centered_waveforms { "Centered  ▾" } else { "Smooth Area  ▾" },
            true,
            UiAction::ToggleCenteredWaveforms,
        );
        iy -= 34.0;
    }

    if tab == 9 {
        c.draw_text("Calendar Layout", ix, iy + 8.0, 11.0, false, pal.text_secondary);
        draw_pill(
            c,
            hits,
            ui,
            pal,
            CGRect::new(ix + iw - 148.0, iy, 148.0, 26.0),
            if cfg.compact_calendar { "Compact Week  ▾" } else { "Monthly Grid  ▾" },
            true,
            UiAction::ToggleCompactCalendar,
        );
        iy -= 36.0;
        c.draw_text_semibold("World Clocks", ix, iy, 12.0, pal.text_primary);
        iy -= 28.0;
        for (ci, city) in cfg.world_clocks.iter().take(5).enumerate() {
            c.draw_text(&city.name, ix, iy + 5.0, 11.0, false, pal.text_primary);
            draw_toggle_switch(c, hits, pal, ix + iw - 44.0, iy, city.enabled, UiAction::ToggleWorldClock(ci));
            iy -= 28.0;
        }
    } else if tab == 2 {
        c.draw_text_semibold("Weather Location", ix, iy, 12.0, pal.text_primary);
        iy -= 30.0;
        let presets: [(&str, Option<(&'static str, f64, f64)>); 5] = [
            ("Auto (IP Geolocation)", None),
            ("Cupertino, CA", Some(("Cupertino", 37.3230, -122.0322))),
            ("New York, NY", Some(("New York", 40.7128, -74.0060))),
            ("London, UK", Some(("London", 51.5074, -0.1278))),
            ("Tokyo, JP", Some(("Tokyo", 35.6762, 139.6503))),
        ];
        for (lbl, preset) in presets {
            let active = match (&cfg.custom_weather_city, preset) {
                (None, None) => true,
                (Some((n, _, _)), Some((pn, _, _))) => n == pn,
                _ => false,
            };
            draw_pill(c, hits, ui, pal, CGRect::new(ix, iy, iw, 25.0), lbl, active, UiAction::SetWeatherPreset(preset));
            iy -= 30.0;
        }
    } else {
        // Temperature unit + Theme switcher at bottom of inspector
        c.draw_text("Temperature Scale", ix, iy + 8.0, 11.0, false, pal.text_secondary);
        draw_pill(c, hits, ui, pal, CGRect::new(ix + iw - 110.0, iy, 52.0, 26.0), "°C", !cfg.fahrenheit, UiAction::ToggleTempUnit);
        draw_pill(c, hits, ui, pal, CGRect::new(ix + iw - 52.0, iy, 52.0, 26.0), "°F", cfg.fahrenheit, UiAction::ToggleTempUnit);
        iy -= 38.0;
        c.draw_text_semibold("Quick Theme", ix, iy, 12.0, pal.text_primary);
        iy -= 28.0;
        for &tid in ThemeId::ALL {
            if iy < 16.0 {
                break;
            }
            draw_pill(c, hits, ui, pal, CGRect::new(ix, iy, iw, 24.0), tid.name(), cfg.theme == tid, UiAction::SetTheme(tid));
            iy -= 28.0;
        }
    }

    // Graphical `+` Token Context Menu Popover
    if ui.token_picker_open {
        draw_token_picker_popover(c, hits, ui, cfg, snap, hist, pal, mod_id, plus_rect, w);
    }
}

/// Draws the black Menubar Builder Bar with live graphical tokens right-aligned next to `+`.
/// Hovering a token reveals a highlight pill + `×` badge; clicking removes that token.
fn draw_menubar_builder_bar(
    c: &Canvas,
    hits: &mut Vec<HitRegion>,
    ui: &SettingsUiState,
    cfg: &AppConfig,
    snap: Option<&TelemetrySnapshot>,
    hist: &TelemetryHistory,
    pal: &ThemePalette,
    mod_id: &'static str,
    mb_x: f64,
    mb_y: f64,
    mb_w: f64,
) -> CGRect {
    c.fill_rounded_rect(mb_x, mb_y, mb_w, 34.0, 9.0, Rgba(0.03, 0.04, 0.07, 0.62));
    c.stroke_rounded_rect(mb_x, mb_y, mb_w, 34.0, 9.0, 0.85, pal.border);
    c.line(mb_x + 9.0, mb_y + 33.2, mb_x + mb_w - 9.0, mb_y + 33.2, 0.7, pal.specular.with_alpha(0.32));

    let plus_rect = CGRect::new(mb_x + mb_w - 30.0, mb_y + 5.0, 24.0, 24.0);
    if is_hov(ui, plus_rect) || ui.token_picker_open {
        c.fill_rounded_rect(plus_rect.origin.x, plus_rect.origin.y, 24.0, 24.0, 6.0, pal.pill_active);
        c.stroke_rounded_rect(plus_rect.origin.x, plus_rect.origin.y, 24.0, 24.0, 6.0, 0.8, pal.accent);
    }
    c.draw_text_center(
        "+",
        plus_rect.origin.x + 12.0,
        plus_rect.origin.y + 5.5,
        16.0,
        false,
        true,
        Rgba(1.0, 1.0, 1.0, 0.96),
    );
    hits.push(HitRegion {
        rect: plus_rect,
        action: UiAction::ToggleTokenPicker,
    });

    if let Some(s) = snap {
        let toks = cfg.tokens_for(mod_id);
        let gap = 5.0;
        let text_col = Rgba(0.97, 0.98, 1.0, 0.98);
        let widths: Vec<f64> = toks.iter().map(|&t| token_width(t, s, cfg)).collect();
        let total_w: f64 = widths.iter().sum::<f64>()
            + (toks.len().saturating_sub(1) as f64) * gap;
        let max_avail = mb_w - 44.0;
        let mut x = (plus_rect.origin.x - 8.0 - total_w).max(mb_x + 8.0);
        let token_y = mb_y + 6.0;

        c.save();
        c.clip_rect(CGRect::new(mb_x + 4.0, mb_y + 1.0, max_avail + 4.0, 32.0));
        for (idx, (&tok, &tw)) in toks.iter().zip(widths.iter()).enumerate() {
            let hit = CGRect::new(x - 2.0, mb_y + 4.0, tw + 4.0, 26.0);
            let hov = !ui.token_picker_open && is_hov(ui, hit);
            if hov {
                c.fill_rounded_rect(hit.origin.x, hit.origin.y, hit.size.width, hit.size.height, 5.0, Rgba(1.0, 0.36, 0.44, 0.24));
                c.stroke_rounded_rect(hit.origin.x, hit.origin.y, hit.size.width, hit.size.height, 5.0, 0.8, Rgba(1.0, 0.45, 0.52, 0.78));
            }
            if tok == MenubarToken::Spacer {
                c.draw_text_center("‹›", x + tw * 0.5, token_y + 6.0, 9.0, false, false, Rgba(0.75, 0.80, 0.90, 0.55));
            } else {
                draw_token(c, x, token_y, tok, s, hist, cfg, pal, text_col);
            }
            if hov {
                let bx = hit.origin.x + hit.size.width - 4.0;
                let by = hit.origin.y + hit.size.height - 4.0;
                c.fill_circle(bx, by, 5.2, Rgba(0.92, 0.25, 0.34, 0.96));
                c.draw_text_center("×", bx, by - 3.6, 8.2, false, true, Rgba(1.0, 1.0, 1.0, 1.0));
            }
            if !ui.token_picker_open && x < plus_rect.origin.x - 4.0 {
                hits.push(HitRegion {
                    rect: hit,
                    action: UiAction::RemoveMenubarToken(mod_id, idx),
                });
            }
            x += tw + gap;
        }
        c.restore();
    }

    plus_rect
}

/// Draws the floating Graphical `+` Token Context Menu matching Screenshots 2–6 1:1!
fn draw_token_picker_popover(
    c: &Canvas,
    hits: &mut Vec<HitRegion>,
    ui: &SettingsUiState,
    cfg: &AppConfig,
    snap: Option<&TelemetrySnapshot>,
    hist: &TelemetryHistory,
    pal: &ThemePalette,
    mod_id: &'static str,
    plus_rect: CGRect,
    win_w: f64,
) {
    let sections = catalog_for_module(mod_id);
    let content_h = token_picker_content_height(mod_id);
    let pw = 226.0;
    let ph = content_h.min(PICKER_MAX_H);
    let px = (plus_rect.origin.x - 14.0).min(win_w - pw - 16.0).max(66.0);
    let py = (plus_rect.origin.y - ph - 8.0).max(16.0);

    // Soft drop shadow + Smoked Liquid Glass context menu with specular rim
    c.fill_rounded_rect(px - 4.0, py - 6.0, pw + 8.0, ph + 8.0, 15.0, Rgba(0.0, 0.0, 0.0, 0.44));
    c.fill_rounded_gradient_v(
        px,
        py,
        pw,
        ph,
        13.0,
        Rgba(0.14, 0.16, 0.24, 0.88),
        Rgba(0.08, 0.09, 0.14, 0.91),
    );
    c.stroke_rounded_rect(px, py, pw, ph, 13.0, 1.0, Rgba(1.0, 1.0, 1.0, 0.30));
    c.line(px + 13.0, py + ph - 0.8, px + pw - 13.0, py + ph - 0.8, 1.0, Rgba(1.0, 1.0, 1.0, 0.50));

    let max_scroll = (content_h - ph).max(0.0);
    let scroll = ui.token_picker_scroll.clamp(0.0, max_scroll);
    let viewport = CGRect::new(px + 2.0, py + 8.0, pw - 4.0, ph - 16.0);
    let text_col = Rgba(0.97, 0.98, 1.0, 0.98);
    let preview_col_w = 76.0;

    c.save();
    c.clip_rect(viewport);

    let mut cur_y = py + ph - 7.0 + scroll;
    for (si, &(sec_name, toks)) in sections.iter().enumerate() {
        if si > 0 {
            let div_y = cur_y - 3.0;
            if div_y >= py + 4.0 && div_y <= py + ph - 4.0 {
                c.line(px + 12.0, div_y, px + pw - 12.0, div_y, 0.65, Rgba(1.0, 1.0, 1.0, 0.14));
            }
            cur_y -= 8.0;
        }
        cur_y -= PICKER_SEC_H;
        if cur_y + PICKER_SEC_H >= py && cur_y <= py + ph {
            c.draw_text(sec_name, px + 14.0, cur_y + 7.0, 10.8, false, Rgba(0.66, 0.70, 0.78, 0.85));
        }

        for &tok in toks {
            cur_y -= PICKER_ROW_H;
            let row_rect = CGRect::new(px + 6.0, cur_y, pw - 12.0, PICKER_ROW_H);
            let visible = cur_y + PICKER_ROW_H > viewport.origin.y && cur_y < viewport.origin.y + viewport.size.height;
            if !visible {
                continue;
            }
            let hov = is_hov(ui, row_rect);
            if hov {
                c.fill_rounded_rect(row_rect.origin.x, row_rect.origin.y + 1.0, row_rect.size.width, row_rect.size.height - 2.0, 6.0, pal.accent.with_alpha(0.36));
            }

            // Left graphical preview column (centered cleanly inside 68pt!)
            if tok == MenubarToken::Spacer {
                c.draw_text_center("<  >", px + 10.0 + preview_col_w * 0.5, cur_y + 6.5, 11.2, false, false, text_col.with_alpha(0.88));
            } else if let Some(s) = snap {
                let tw = token_width(tok, s, cfg);
                let tx = px + 10.0 + ((preview_col_w - tw) * 0.5).max(0.0);
                draw_token(c, tx, cur_y + 1.5, tok, s, hist, cfg, pal, text_col);
            }

            // Right label column
            c.draw_text(tok.display_name(), px + 20.0 + preview_col_w, cur_y + 6.8, 11.6, false, Rgba(0.96, 0.97, 1.0, 0.96));

            // Clip hit region to viewport so offscreen rows don't intercept clicks
            let hit_y0 = row_rect.origin.y.max(viewport.origin.y);
            let hit_y1 = (row_rect.origin.y + row_rect.size.height).min(viewport.origin.y + viewport.size.height);
            if hit_y1 > hit_y0 {
                hits.push(HitRegion {
                    rect: CGRect::new(row_rect.origin.x, hit_y0, row_rect.size.width, hit_y1 - hit_y0),
                    action: UiAction::AddMenubarToken(mod_id, tok),
                });
            }
        }
    }

    c.restore();

    // Sleek translucent scroll indicator when catalog overflows vertically (e.g. CPU & GPU)
    if max_scroll > 0.5 {
        let track_h = ph - 20.0;
        let thumb_h = ((ph / content_h) * track_h).clamp(24.0, track_h);
        let frac = scroll / max_scroll;
        let thumb_y = (py + ph - 10.0 - thumb_h) - frac * (track_h - thumb_h);
        c.fill_rounded_rect(px + pw - 6.0, thumb_y, 3.0, thumb_h, 1.5, Rgba(1.0, 1.0, 1.0, 0.35));
    }
}

fn tab_to_panel_kind(tab: usize) -> PanelKind {
    match tab {
        2 => PanelKind::Weather,
        3 => PanelKind::Cpu,
        4 => PanelKind::Memory,
        5 => PanelKind::Disks,
        6 => PanelKind::Network,
        7 => PanelKind::Sensors,
        8 => PanelKind::Battery,
        9 => PanelKind::Time,
        10 => PanelKind::Astronomy,
        _ => PanelKind::Combined,
    }
}

/// Renders the exact real `render_panel(...)` dropdown 1:1 inside the Studio Preview Stage,
/// scaled smoothly to fit with crisp aspect ratio so Settings and the live popover never diverge!
fn draw_synced_panel_in_stage(
    c: &Canvas,
    kind: PanelKind,
    snap: Option<&TelemetrySnapshot>,
    hist: &TelemetryHistory,
    db: Option<&HistoryStore>,
    cfg: &AppConfig,
    stage: CGRect,
) {
    let Some(s) = snap else {
        return;
    };
    let preview_ui = PanelUiState::default();
    let Some(rendered) = render_panel(kind, s, hist, db, cfg, &preview_ui) else {
        return;
    };

    let scale_w = stage.size.width / rendered.width;
    let scale_h = stage.size.height / rendered.height;
    let scale = scale_w.min(scale_h).min(1.0);
    let draw_w = rendered.width * scale;
    let draw_h = rendered.height * scale;
    let draw_x = stage.origin.x + (stage.size.width - draw_w) * 0.5;
    let draw_y = stage.origin.y + stage.size.height - draw_h;

    // Subtle soft shadow behind the live preview card
    c.fill_rounded_rect(
        draw_x - 2.0,
        draw_y - 4.0,
        draw_w + 4.0,
        draw_h + 4.0,
        (18.0 * scale).max(10.0),
        Rgba(0.0, 0.0, 0.0, 0.34),
    );
    // Frosted dark glass backing behind translucent panel inside stage for contrast
    c.fill_rounded_rect(
        draw_x,
        draw_y,
        draw_w,
        draw_h,
        (18.0 * scale).max(10.0),
        if cfg.theme.is_light() {
            Rgba(0.88, 0.91, 0.96, 0.60)
        } else {
            Rgba(0.04, 0.05, 0.09, 0.56)
        },
    );
    c.draw_image(&rendered.image, CGRect::new(draw_x, draw_y, draw_w, draw_h));
}

fn draw_combined_studio_page(
    c: &Canvas,
    hits: &mut Vec<HitRegion>,
    ui: &SettingsUiState,
    cfg: &AppConfig,
    snap: Option<&TelemetrySnapshot>,
    hist: &TelemetryHistory,
    db: Option<&HistoryStore>,
    pal: &ThemePalette,
    rail_w: f64,
    w: f64,
    h: f64,
) {
    let sx = rail_w;
    c.fill_rounded_gradient_v(sx, 0.0, w - rail_w, h, 0.0, Rgba(0.14, 0.22, 0.48, 0.42), Rgba(0.08, 0.12, 0.28, 0.50));

    draw_toggle_switch(c, hits, pal, sx + 26.0, h - 54.0, cfg.combined_mode, UiAction::ToggleModule("combined"));
    c.draw_text_semibold("Combined", sx + 78.0, h - 51.0, 22.0, Rgba(1.0, 1.0, 1.0, 1.0));

    // Combined Live Graphical Menubar Builder Bar on right header!
    let comb_bar_x = sx + 230.0;
    let comb_bar_w = w - comb_bar_x - 26.0;
    let comb_plus = draw_menubar_builder_bar(c, hits, ui, cfg, snap, hist, pal, "combined", comb_bar_x, h - 62.0, comb_bar_w);
    c.draw_text("Click any item on the left to toggle dropdown sections, or + above to compose the Combined bar.", sx + 26.0, h - 82.0, 10.2, false, pal.text_secondary);

    // Left column: Available Items (Screenshot 10!)
    let lx = sx + 26.0;
    let lw = 340.0;
    let ly = 24.0;
    let lh = h - 118.0;
    c.draw_glass_card(lx, ly, lw, lh, 14.0, Rgba(0.05, 0.06, 0.11, 0.44), pal.border, pal.specular);
    c.draw_text_semibold("Available Items", lx + 16.0, ly + lh - 26.0, 13.0, pal.text_primary);

    let items = [
        ("cpu", "CPU Stacked Histogram + Temp", pal.cpu_user),
        ("memory", "Memory Dual Ring Gauges (Pressure + Multi-Segment)", pal.mem_app),
        ("disks", "Macintosh HD Ring + Activity Indicators", pal.disk_read),
        ("network", "Network Centered Mirrored Waveform", pal.net_up),
        ("sensors", "Sensors Triple Rings (CPU / GPU / Fans)", pal.accent),
        ("battery", "Battery / Desktop AC Power Summary", pal.good),
    ];
    for (i, (id, desc, col)) in items.iter().enumerate() {
        let ry = ly + lh - 84.0 - i as f64 * 66.0;
        let rect = CGRect::new(lx + 14.0, ry, lw - 28.0, 56.0);
        let included = cfg.combined_sections.iter().any(|s| s == id);
        let hov = is_hov(ui, rect);
        c.draw_glass_card(
            rect.origin.x,
            rect.origin.y,
            rect.size.width,
            rect.size.height,
            9.0,
            if included { pal.pill_active } else if hov { pal.card_hover } else { pal.card_bg },
            if included { pal.accent } else { pal.border },
            pal.specular,
        );
        c.fill_circle(rect.origin.x + 16.0, rect.origin.y + 28.0, 4.5, *col);
        c.draw_text(&id.to_uppercase(), rect.origin.x + 28.0, rect.origin.y + 32.0, 11.0, true, pal.text_primary);
        c.draw_text(desc, rect.origin.x + 28.0, rect.origin.y + 15.0, 9.2, false, pal.text_secondary);
        c.draw_text_right(if included { "✓ Added" } else { "+ Add" }, rect.origin.x + rect.size.width - 12.0, rect.origin.y + 24.0, 9.8, false, true, if included { pal.good } else { pal.text_muted });
        hits.push(HitRegion {
            rect,
            action: UiAction::ToggleCombinedSection(id),
        });
    }

    // Right column: Exact 1:1 Live Combined Dropdown Preview (always 100% synced!)
    let rx = lx + lw + 26.0;
    let rw = w - rx - 26.0;
    draw_synced_panel_in_stage(c, PanelKind::Combined, snap, hist, db, cfg, CGRect::new(rx, ly, rw, lh));

    if ui.token_picker_open {
        draw_token_picker_popover(c, hits, ui, cfg, snap, hist, pal, "combined", comb_plus, w);
    }
}

fn draw_general_and_themes_page(
    c: &Canvas,
    hits: &mut Vec<HitRegion>,
    ui: &SettingsUiState,
    cfg: &AppConfig,
    pal: &ThemePalette,
    rail_w: f64,
    w: f64,
    h: f64,
) {
    let cx = rail_w + 28.0;
    let cw = w - cx - 28.0;
    let mut y = h - 46.0;

    c.draw_text_semibold(ostat_core::i18n::t("settings.general_title"), cx, y, 20.0, pal.text_primary);
    c.draw_text(ostat_core::i18n::t("settings.general_subtitle"), cx, y - 18.0, 11.0, false, pal.text_secondary);
    y -= 48.0;

    // Themes Row (5 interactive cards across!)
    c.draw_text_semibold(ostat_core::i18n::t("settings.theme"), cx, y, 12.5, pal.text_primary);
    y -= 66.0;
    let tw = (cw - 32.0) / 5.0;
    for (i, &tid) in ThemeId::ALL.iter().enumerate() {
        let tx = cx + i as f64 * (tw + 8.0);
        let rect = CGRect::new(tx, y, tw, 56.0);
        let tp = tid.palette();
        let active = cfg.theme == tid;
        c.fill_rounded_rect(tx, y, tw, 56.0, 9.0, tp.window_tint.with_alpha(1.0));
        c.stroke_rounded_rect(tx, y, tw, 56.0, 9.0, if active { 1.8 } else { 0.8 }, if active { pal.accent } else { tp.border });
        for (si, col) in [tp.cpu_user, tp.cpu_sys, tp.good, tp.warn].iter().enumerate() {
            c.fill_circle(tx + 16.0 + si as f64 * 14.0, y + 38.0, 4.2, *col);
        }
        let short_name = match tid {
            ThemeId::LiquidGlassDark => "Dark Glass",
            ThemeId::LiquidGlassLight => "Light Glass",
            ThemeId::MidnightOled => "Midnight",
            ThemeId::NordFrost => "Nord Frost",
            ThemeId::SunsetGlass => "Sunset",
        };
        c.draw_text(short_name, tx + 10.0, y + 12.0, 10.0, true, tp.text_primary);
        hits.push(HitRegion { rect, action: UiAction::SetTheme(tid) });
    }
    y -= 24.0;

    // General Settings Cards
    let rh = 40.0;
    c.draw_glass_card(cx, y - rh, cw, rh, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text(ostat_core::i18n::t("settings.update_interval"), cx + 16.0, y - 16.0, 11.4, true, pal.text_primary);
    c.draw_text(ostat_core::i18n::t("settings.update_interval_desc"), cx + 16.0, y - 31.0, 9.4, false, pal.text_secondary);
    for (i, &(secs, lbl)) in [(1u64, "1s Fast"), (2, "2s Normal"), (5, "5s Eco")].iter().enumerate() {
        draw_pill(c, hits, ui, pal, CGRect::new(cx + cw - 226.0 + i as f64 * 72.0, y - 31.0, 66.0, 22.0), lbl, cfg.update_interval_secs == secs, UiAction::SetInterval(secs));
    }
    y -= rh + 6.0;

    c.draw_glass_card(cx, y - rh, cw, rh, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text(ostat_core::i18n::t("settings.ping_host"), cx + 16.0, y - 16.0, 11.4, true, pal.text_primary);
    c.draw_text(ostat_core::i18n::t("settings.ping_host_desc"), cx + 16.0, y - 31.0, 9.4, false, pal.text_secondary);
    for (i, &host) in ["1.1.1.1", "8.8.8.8", "9.9.9.9"].iter().enumerate() {
        draw_pill(c, hits, ui, pal, CGRect::new(cx + cw - 226.0 + i as f64 * 72.0, y - 31.0, 66.0, 22.0), host, cfg.ping_host == host, UiAction::SetPingHost(host));
    }
    y -= rh + 6.0;

    c.draw_glass_card(cx, y - rh, cw, rh, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text(&format!("{} & {}", ostat_core::i18n::t("settings.language"), ostat_core::i18n::t("settings.temp_scale")), cx + 16.0, y - 16.0, 11.4, true, pal.text_primary);
    c.draw_text(ostat_core::i18n::t("settings.language_desc"), cx + 16.0, y - 31.0, 9.4, false, pal.text_secondary);
    let lang_lbl = format!("{}  ▾", ostat_core::i18n::display_label_for_code(&cfg.language));
    draw_pill(c, hits, ui, pal, CGRect::new(cx + cw - 284.0, y - 31.0, 142.0, 22.0), &lang_lbl, true, UiAction::CycleLanguage);
    draw_pill(c, hits, ui, pal, CGRect::new(cx + cw - 134.0, y - 31.0, 56.0, 22.0), "°C", !cfg.fahrenheit, UiAction::ToggleTempUnit);
    draw_pill(c, hits, ui, pal, CGRect::new(cx + cw - 72.0, y - 31.0, 56.0, 22.0), "°F", cfg.fahrenheit, UiAction::ToggleTempUnit);
    y -= rh + 6.0;

    c.draw_glass_card(cx, y - rh, cw, rh, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text(ostat_core::i18n::t("settings.record_history"), cx + 16.0, y - 16.0, 11.4, true, pal.text_primary);
    c.draw_text("~/.config/ostatmenus/history.sqlite", cx + 16.0, y - 31.0, 9.4, false, pal.text_secondary);
    draw_toggle_switch(c, hits, pal, cx + cw - 58.0, y - 30.0, cfg.record_history, UiAction::ToggleRecordHistory);
    y -= rh + 6.0;

    c.draw_glass_card(cx, y - rh, cw, rh, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text(ostat_core::i18n::t("settings.launch_login"), cx + 16.0, y - 16.0, 11.4, true, pal.text_primary);
    c.draw_text(ostat_core::i18n::t("settings.launch_login_desc"), cx + 16.0, y - 31.0, 9.4, false, pal.text_secondary);
    draw_toggle_switch(c, hits, pal, cx + cw - 58.0, y - 30.0, cfg.launch_at_login, UiAction::ToggleLaunchAtLogin);
    y -= rh + 6.0;

    c.draw_glass_card(cx, y - rh, cw, rh, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text(ostat_core::i18n::t("settings.pause_monitoring"), cx + 16.0, y - 16.0, 11.4, true, pal.text_primary);
    c.draw_text(
        if cfg.monitoring_paused { ostat_core::i18n::t("settings.pause_monitoring_active") } else { ostat_core::i18n::t("settings.pause_monitoring_desc") },
        cx + 16.0,
        y - 31.0,
        9.4,
        false,
        if cfg.monitoring_paused { pal.warn } else { pal.text_secondary },
    );
    draw_toggle_switch(c, hits, pal, cx + cw - 58.0, y - 30.0, cfg.monitoring_paused, UiAction::TogglePauseMonitoring);
    y -= rh + 6.0;

    // Peer Sharing (Bonjour / Tailscale Read-Only Telemetry Mesh)
    let peer_h = 48.0;
    c.draw_glass_card(cx, y - peer_h, cw, peer_h, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text("Peer Sharing (Bonjour / Tailscale)", cx + 16.0, y - 17.0, 11.4, true, pal.text_primary);
    let peer_sub = if let Some(pin) = &ui.peer_active_pin {
        format!("PIN: {}  ({}s) · {}:{} · Read-only E2EE", pin, ui.peer_pin_ttl_secs, ui.peer_host_hint, ui.peer_bound_port)
    } else if cfg.peer_mesh.enabled {
        format!("Advertising _ostatmenus._tcp :{} · {} paired · {} live", ui.peer_bound_port, ui.peer_paired_count, ui.peer_connected_count)
    } else {
        "Share read-only live stats with your paired iPhone, iPad, TV & Macs".to_string()
    };
    c.draw_text(
        &peer_sub,
        cx + 16.0,
        y - 34.0,
        9.4,
        ui.peer_active_pin.is_some(),
        if ui.peer_active_pin.is_some() { pal.good } else { pal.text_secondary },
    );
    if cfg.peer_mesh.enabled {
        draw_pill(c, hits, ui, pal, CGRect::new(cx + cw - 252.0, y - 35.0, 96.0, 22.0), "Pair Device", true, UiAction::StartPeerPairing);
        if ui.peer_paired_count > 0 {
            draw_pill(c, hits, ui, pal, CGRect::new(cx + cw - 150.0, y - 35.0, 82.0, 22.0), "Revoke All", false, UiAction::RevokeAllPeers);
        }
    }
    draw_toggle_switch(c, hits, pal, cx + cw - 58.0, y - 34.0, cfg.peer_mesh.enabled, UiAction::TogglePeerSharing);
    y -= peer_h + 6.0;

    c.draw_glass_card(cx, y - rh, cw, rh, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text(ostat_core::i18n::t("settings.backup_updates"), cx + 16.0, y - 16.0, 11.4, true, pal.text_primary);
    c.draw_text(&format!("v{} · Auto-update & SHA256-verified installer.", env!("CARGO_PKG_VERSION")), cx + 16.0, y - 31.0, 9.4, false, pal.text_secondary);
    draw_toggle_switch(c, hits, pal, cx + cw - 330.0, y - 30.0, cfg.auto_update, UiAction::ToggleAutoUpdate);
    draw_pill(c, hits, ui, pal, CGRect::new(cx + cw - 278.0, y - 31.0, 86.0, 22.0), ostat_core::i18n::t("action.export"), false, UiAction::ExportConfig);
    draw_pill(c, hits, ui, pal, CGRect::new(cx + cw - 186.0, y - 31.0, 82.0, 22.0), ostat_core::i18n::t("action.reset"), false, UiAction::ResetAllConfig);
    draw_pill(c, hits, ui, pal, CGRect::new(cx + cw - 98.0, y - 31.0, 86.0, 22.0), "Update", true, UiAction::InstallUpdate);
}

fn draw_alerts_page(
    c: &Canvas,
    hits: &mut Vec<HitRegion>,
    ui: &SettingsUiState,
    cfg: &AppConfig,
    alerts: &[AlertEvent],
    pal: &ThemePalette,
    rail_w: f64,
    w: f64,
    h: f64,
) {
    let cx = rail_w + 28.0;
    let cw = w - cx - 28.0;
    let top_y = h - 46.0;

    c.draw_text_semibold(ostat_core::i18n::t("settings.notifications_title"), cx, top_y, 20.0, pal.text_primary);
    c.draw_text(ostat_core::i18n::t("settings.notifications_subtitle"), cx, top_y - 18.0, 11.0, false, pal.text_secondary);

    c.draw_glass_card(cx, top_y - 84.0, cw, 46.0, 10.0, pal.card_bg, pal.border, pal.specular);
    c.draw_text(ostat_core::i18n::t("settings.enable_notifications"), cx + 16.0, top_y - 65.0, 12.2, true, pal.text_primary);
    draw_pill(c, hits, ui, pal, CGRect::new(cx + cw - 178.0, top_y - 73.0, 106.0, 24.0), ostat_core::i18n::t("action.test_alert"), false, UiAction::TestNotification);
    draw_toggle_switch(c, hits, pal, cx + cw - 58.0, top_y - 71.0, cfg.notifications_enabled, UiAction::ToggleNotifications);

    let mut y = top_y - 98.0;
    let rh = 48.0;
    for (i, rule) in cfg.alert_rules.iter().enumerate() {
        c.draw_glass_card(cx, y - rh, cw, rh, 10.0, pal.card_bg, pal.border, pal.specular);
        let (title, unit, step) = match rule.metric {
            AlertMetric::CpuUsagePct => ("High CPU Usage", "%", 5.0),
            AlertMetric::CpuTempC => ("High CPU Temperature", "°C", 5.0),
            AlertMetric::MemoryPressurePct => ("High Memory Pressure", "%", 5.0),
            AlertMetric::BatteryLowPct => ("Low Battery Warning", "%", 5.0),
            AlertMetric::DiskFreeGb => ("Low Disk Space", "GB", 5.0),
            AlertMetric::PublicIpChanged => ("Public IP Changed", "", 0.0),
        };
        c.draw_text(title, cx + 16.0, y - 28.0, 12.0, true, pal.text_primary);
        if step > 0.0 {
            draw_pill(c, hits, ui, pal, CGRect::new(cx + cw - 196.0, y - 36.0, 26.0, 24.0), "−", false, UiAction::AdjustAlertThreshold(i, -step));
            c.draw_text_center(&format!("{:.0}{unit}", rule.threshold), cx + cw - 140.0, y - 28.0, 11.2, true, true, pal.accent);
            draw_pill(c, hits, ui, pal, CGRect::new(cx + cw - 110.0, y - 36.0, 26.0, 24.0), "+", false, UiAction::AdjustAlertThreshold(i, step));
        }
        draw_toggle_switch(c, hits, pal, cx + cw - 58.0, y - 35.0, rule.enabled, UiAction::ToggleAlertRule(i));
        y -= rh + 9.0;
    }

    if let Some(last) = alerts.last() {
        c.draw_mono(&format!("Last fired: {} — {}", last.title, last.message), cx, 22.0, 9.5, false, pal.warn);
    }
}
