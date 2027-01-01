#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};

static REDUCE_TRANSPARENCY: AtomicBool = AtomicBool::new(false);

/// Updates whether the OS has requested reduced transparency (Accessibility -> Reduce Transparency).
pub fn set_reduce_transparency(reduce: bool) {
    REDUCE_TRANSPARENCY.store(reduce, Ordering::Relaxed);
}

/// Returns `true` when the OS requests opaque high-contrast surfaces instead of translucent Liquid Glass.
pub fn reduce_transparency() -> bool {
    REDUCE_TRANSPARENCY.load(Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug)]
pub struct Rgba(pub f64, pub f64, pub f64, pub f64);

impl Rgba {
    pub const fn with_alpha(self, a: f64) -> Self {
        Self(self.0, self.1, self.2, a)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeId {
    LiquidGlassDark,
    LiquidGlassLight,
    MidnightOled,
    NordFrost,
    SunsetGlass,
}

impl Default for ThemeId {
    fn default() -> Self {
        Self::LiquidGlassDark
    }
}

impl ThemeId {
    pub const ALL: &'static [ThemeId] = &[
        ThemeId::LiquidGlassDark,
        ThemeId::LiquidGlassLight,
        ThemeId::MidnightOled,
        ThemeId::NordFrost,
        ThemeId::SunsetGlass,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ThemeId::LiquidGlassDark => "Liquid Glass Dark",
            ThemeId::LiquidGlassLight => "Liquid Glass Light",
            ThemeId::MidnightOled => "Midnight OLED",
            ThemeId::NordFrost => "Nord Frost",
            ThemeId::SunsetGlass => "Sunset Glass",
        }
    }

    pub fn is_light(self) -> bool {
        matches!(self, ThemeId::LiquidGlassLight)
    }

    pub fn palette(self) -> ThemePalette {
        let mut pal = self.raw_palette();
        // On macOS, when OS transparency is allowed (Accessibility -> Reduce Transparency is OFF),
        // let the native NSGlassEffectView / NSVisualEffectView visibly refract & glow through every window.
        // When Reduce Transparency is ON (or on headless opaque surfaces), keep solid high-contrast surfaces.
        #[cfg(target_os = "macos")]
        if !reduce_transparency() {
            if pal.is_light {
                pal.window_tint = pal.window_tint.with_alpha(0.46);
                pal.card_bg = pal.card_bg.with_alpha(0.56);
                pal.card_hover = pal.card_hover.with_alpha(0.72);
                pal.well_bg = pal.well_bg.with_alpha(0.44);
                pal.pill_bg = pal.pill_bg.with_alpha(0.48);
                pal.pill_active = pal.pill_active.with_alpha(0.82);
                pal.border = Rgba(0.0, 0.0, 0.0, 0.11);
                pal.specular = Rgba(1.0, 1.0, 1.0, 0.65);
            } else {
                pal.window_tint = pal.window_tint.with_alpha(0.38);
                pal.card_bg = pal.card_bg.with_alpha(0.44);
                pal.card_hover = pal.card_hover.with_alpha(0.60);
                pal.well_bg = pal.well_bg.with_alpha(0.36);
                pal.pill_bg = pal.pill_bg.with_alpha(0.42);
                pal.pill_active = pal.pill_active.with_alpha(0.74);
                pal.border = Rgba(1.0, 1.0, 1.0, 0.14);
                pal.specular = Rgba(1.0, 1.0, 1.0, 0.24);
            }
        }
        pal
    }

    fn raw_palette(self) -> ThemePalette {
        match self {
            ThemeId::LiquidGlassDark => ThemePalette {
                is_light: false,
                window_tint: Rgba(0.039, 0.043, 0.055, 0.94),
                card_bg: Rgba(0.082, 0.090, 0.110, 0.94),
                card_hover: Rgba(0.135, 0.148, 0.180, 0.96),
                well_bg: Rgba(0.118, 0.129, 0.157, 0.92),
                pill_bg: Rgba(0.125, 0.137, 0.165, 0.88),
                pill_active: Rgba(0.220, 0.240, 0.295, 0.96),
                border: Rgba(1.00, 1.00, 1.00, 0.06),
                specular: Rgba(1.00, 1.00, 1.00, 0.08),
                grid: Rgba(1.0, 1.0, 1.0, 0.06),
                text_primary: Rgba(0.961, 0.961, 0.969, 1.0),
                text_secondary: Rgba(0.680, 0.700, 0.745, 1.0),
                text_muted: Rgba(0.557, 0.573, 0.620, 1.0),
                accent: Rgba(0.369, 0.573, 0.953, 1.0),
                cpu_user: Rgba(0.369, 0.573, 0.953, 1.0),
                cpu_sys: Rgba(0.565, 0.612, 0.706, 1.0),
                ecore: Rgba(0.369, 0.573, 0.953, 1.0),
                pcore: Rgba(0.565, 0.612, 0.706, 1.0),
                gpu: Rgba(0.369, 0.573, 0.953, 1.0),
                mem_app: Rgba(0.369, 0.573, 0.953, 1.0),
                mem_wired: Rgba(0.369, 0.573, 0.953, 0.62),
                mem_comp: Rgba(0.369, 0.573, 0.953, 0.34),
                mem_cache: Rgba(0.565, 0.612, 0.706, 0.45),
                disk_read: Rgba(0.369, 0.573, 0.953, 1.0),
                disk_write: Rgba(0.565, 0.612, 0.706, 1.0),
                net_down: Rgba(0.369, 0.573, 0.953, 1.0),
                net_up: Rgba(0.565, 0.612, 0.706, 1.0),
                good: Rgba(0.302, 0.765, 0.541, 1.0),
                warn: Rgba(0.898, 0.663, 0.235, 1.0),
                crit: Rgba(0.898, 0.420, 0.435, 1.0),
                sun: Rgba(0.898, 0.663, 0.235, 1.0),
                moon: Rgba(0.86, 0.88, 0.94, 1.0),
            },
            ThemeId::LiquidGlassLight => ThemePalette {
                is_light: true,
                window_tint: Rgba(0.961, 0.961, 0.969, 0.94),
                card_bg: Rgba(1.00, 1.00, 1.00, 0.98),
                card_hover: Rgba(0.935, 0.940, 0.955, 0.98),
                well_bg: Rgba(0.925, 0.929, 0.945, 0.96),
                pill_bg: Rgba(0.910, 0.918, 0.937, 0.94),
                pill_active: Rgba(1.00, 1.00, 1.00, 1.00),
                border: Rgba(0.00, 0.00, 0.00, 0.06),
                specular: Rgba(1.0, 1.0, 1.0, 0.35),
                grid: Rgba(0.00, 0.00, 0.00, 0.06),
                text_primary: Rgba(0.114, 0.114, 0.122, 1.0),
                text_secondary: Rgba(0.360, 0.365, 0.390, 1.0),
                text_muted: Rgba(0.431, 0.431, 0.451, 1.0),
                accent: Rgba(0.000, 0.400, 0.800, 1.0),
                cpu_user: Rgba(0.000, 0.400, 0.800, 1.0),
                cpu_sys: Rgba(0.451, 0.494, 0.569, 1.0),
                ecore: Rgba(0.000, 0.400, 0.800, 1.0),
                pcore: Rgba(0.451, 0.494, 0.569, 1.0),
                gpu: Rgba(0.000, 0.400, 0.800, 1.0),
                mem_app: Rgba(0.000, 0.400, 0.800, 1.0),
                mem_wired: Rgba(0.000, 0.400, 0.800, 0.58),
                mem_comp: Rgba(0.000, 0.400, 0.800, 0.30),
                mem_cache: Rgba(0.451, 0.494, 0.569, 0.42),
                disk_read: Rgba(0.000, 0.400, 0.800, 1.0),
                disk_write: Rgba(0.451, 0.494, 0.569, 1.0),
                net_down: Rgba(0.000, 0.400, 0.800, 1.0),
                net_up: Rgba(0.451, 0.494, 0.569, 1.0),
                good: Rgba(0.157, 0.569, 0.365, 1.0),
                warn: Rgba(0.749, 0.490, 0.071, 1.0),
                crit: Rgba(0.800, 0.220, 0.267, 1.0),
                sun: Rgba(0.749, 0.490, 0.071, 1.0),
                moon: Rgba(0.36, 0.40, 0.48, 1.0),
            },
            ThemeId::MidnightOled => ThemePalette {
                is_light: false,
                window_tint: Rgba(0.015, 0.020, 0.032, 0.92),
                card_bg: Rgba(0.063, 0.075, 0.110, 0.92),
                card_hover: Rgba(0.110, 0.130, 0.185, 0.96),
                well_bg: Rgba(0.025, 0.032, 0.050, 0.94),
                pill_bg: Rgba(0.110, 0.130, 0.180, 0.86),
                pill_active: Rgba(0.14, 0.56, 0.48, 0.96),
                border: Rgba(0.75, 0.95, 1.0, 0.08),
                specular: Rgba(0.65, 0.95, 1.0, 0.12),
                grid: Rgba(1.0, 1.0, 1.0, 0.06),
                text_primary: Rgba(0.97, 0.98, 1.00, 1.0),
                text_secondary: Rgba(0.74, 0.79, 0.87, 1.0),
                text_muted: Rgba(0.60, 0.66, 0.76, 1.0),
                accent: Rgba(0.32, 0.86, 0.74, 1.0),
                cpu_user: Rgba(0.32, 0.84, 0.92, 1.0),
                cpu_sys: Rgba(0.92, 0.42, 0.58, 1.0),
                ecore: Rgba(0.35, 0.85, 0.64, 1.0),
                pcore: Rgba(0.32, 0.80, 0.94, 1.0),
                gpu: Rgba(0.74, 0.52, 0.96, 1.0),
                mem_app: Rgba(0.32, 0.80, 0.94, 1.0),
                mem_wired: Rgba(0.92, 0.42, 0.58, 1.0),
                mem_comp: Rgba(0.94, 0.76, 0.30, 1.0),
                mem_cache: Rgba(0.35, 0.85, 0.64, 1.0),
                disk_read: Rgba(0.32, 0.84, 0.92, 1.0),
                disk_write: Rgba(0.92, 0.42, 0.58, 1.0),
                net_down: Rgba(0.32, 0.84, 0.92, 1.0),
                net_up: Rgba(0.94, 0.60, 0.30, 1.0),
                good: Rgba(0.35, 0.85, 0.64, 1.0),
                warn: Rgba(0.94, 0.76, 0.30, 1.0),
                crit: Rgba(0.92, 0.40, 0.50, 1.0),
                sun: Rgba(0.96, 0.80, 0.30, 1.0),
                moon: Rgba(0.84, 0.92, 1.00, 1.0),
            },
            ThemeId::NordFrost => ThemePalette {
                is_light: false,
                window_tint: Rgba(0.106, 0.129, 0.173, 0.90),
                card_bg: Rgba(0.155, 0.188, 0.247, 0.92),
                card_hover: Rgba(0.205, 0.245, 0.315, 0.96),
                well_bg: Rgba(0.088, 0.110, 0.152, 0.92),
                pill_bg: Rgba(0.204, 0.243, 0.310, 0.88),
                pill_active: Rgba(0.26, 0.50, 0.60, 0.96),
                border: Rgba(0.88, 0.94, 1.00, 0.08),
                specular: Rgba(0.92, 0.96, 1.00, 0.14),
                grid: Rgba(0.85, 0.91, 0.96, 0.07),
                text_primary: Rgba(0.93, 0.94, 0.96, 1.0),
                text_secondary: Rgba(0.78, 0.83, 0.89, 1.0),
                text_muted: Rgba(0.66, 0.72, 0.81, 1.0),
                accent: Rgba(0.533, 0.753, 0.816, 1.0),
                cpu_user: Rgba(0.533, 0.753, 0.816, 1.0),
                cpu_sys: Rgba(0.816, 0.478, 0.510, 1.0),
                ecore: Rgba(0.64, 0.75, 0.55, 1.0),
                pcore: Rgba(0.51, 0.63, 0.76, 1.0),
                gpu: Rgba(0.71, 0.56, 0.68, 1.0),
                mem_app: Rgba(0.533, 0.753, 0.816, 1.0),
                mem_wired: Rgba(0.816, 0.478, 0.510, 1.0),
                mem_comp: Rgba(0.92, 0.80, 0.55, 1.0),
                mem_cache: Rgba(0.64, 0.75, 0.55, 1.0),
                disk_read: Rgba(0.56, 0.74, 0.73, 1.0),
                disk_write: Rgba(0.82, 0.53, 0.44, 1.0),
                net_down: Rgba(0.533, 0.753, 0.816, 1.0),
                net_up: Rgba(0.82, 0.53, 0.44, 1.0),
                good: Rgba(0.64, 0.75, 0.55, 1.0),
                warn: Rgba(0.92, 0.80, 0.55, 1.0),
                crit: Rgba(0.816, 0.478, 0.510, 1.0),
                sun: Rgba(0.92, 0.80, 0.55, 1.0),
                moon: Rgba(0.85, 0.87, 0.91, 1.0),
            },
            ThemeId::SunsetGlass => ThemePalette {
                is_light: false,
                window_tint: Rgba(0.114, 0.063, 0.106, 0.90),
                card_bg: Rgba(0.165, 0.102, 0.157, 0.92),
                card_hover: Rgba(0.220, 0.140, 0.205, 0.96),
                well_bg: Rgba(0.086, 0.048, 0.082, 0.92),
                pill_bg: Rgba(0.215, 0.135, 0.200, 0.88),
                pill_active: Rgba(0.78, 0.38, 0.20, 0.96),
                border: Rgba(1.0, 0.90, 0.84, 0.08),
                specular: Rgba(1.0, 0.88, 0.78, 0.14),
                grid: Rgba(1.0, 0.90, 0.85, 0.07),
                text_primary: Rgba(0.98, 0.95, 0.94, 1.0),
                text_secondary: Rgba(0.84, 0.75, 0.74, 1.0),
                text_muted: Rgba(0.72, 0.62, 0.64, 1.0),
                accent: Rgba(0.941, 0.588, 0.420, 1.0),
                cpu_user: Rgba(0.941, 0.640, 0.360, 1.0),
                cpu_sys: Rgba(0.902, 0.420, 0.612, 1.0),
                ecore: Rgba(0.94, 0.76, 0.38, 1.0),
                pcore: Rgba(0.941, 0.588, 0.420, 1.0),
                gpu: Rgba(0.84, 0.50, 0.84, 1.0),
                mem_app: Rgba(0.941, 0.640, 0.360, 1.0),
                mem_wired: Rgba(0.902, 0.420, 0.612, 1.0),
                mem_comp: Rgba(0.95, 0.80, 0.38, 1.0),
                mem_cache: Rgba(0.42, 0.82, 0.64, 1.0),
                disk_read: Rgba(0.94, 0.70, 0.38, 1.0),
                disk_write: Rgba(0.902, 0.420, 0.612, 1.0),
                net_down: Rgba(0.94, 0.70, 0.38, 1.0),
                net_up: Rgba(0.902, 0.420, 0.612, 1.0),
                good: Rgba(0.42, 0.82, 0.64, 1.0),
                warn: Rgba(0.95, 0.74, 0.32, 1.0),
                crit: Rgba(0.92, 0.38, 0.48, 1.0),
                sun: Rgba(0.96, 0.80, 0.34, 1.0),
                moon: Rgba(0.95, 0.88, 0.92, 1.0),
            },
        }
    }
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct ThemePalette {
    pub is_light: bool,
    pub window_tint: Rgba,
    pub card_bg: Rgba,
    pub card_hover: Rgba,
    pub well_bg: Rgba,
    pub pill_bg: Rgba,
    pub pill_active: Rgba,
    pub border: Rgba,
    pub specular: Rgba,
    pub grid: Rgba,
    pub text_primary: Rgba,
    pub text_secondary: Rgba,
    pub text_muted: Rgba,
    pub accent: Rgba,
    pub cpu_user: Rgba,
    pub cpu_sys: Rgba,
    pub ecore: Rgba,
    pub pcore: Rgba,
    pub gpu: Rgba,
    pub mem_app: Rgba,
    pub mem_wired: Rgba,
    pub mem_comp: Rgba,
    pub mem_cache: Rgba,
    pub disk_read: Rgba,
    pub disk_write: Rgba,
    pub net_down: Rgba,
    pub net_up: Rgba,
    pub good: Rgba,
    pub warn: Rgba,
    pub crit: Rgba,
    pub sun: Rgba,
    pub moon: Rgba,
}
