#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

#[cfg(any(target_os = "macos", target_os = "windows"))]
use chrono::Local;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use ostat_core::format::{format_bytes, format_rate, format_rate_compact};
#[cfg(any(target_os = "macos", target_os = "windows"))]
use ostat_core::{TelemetryHistory, TelemetrySnapshot};
use serde::{Deserialize, Serialize};

#[cfg(any(target_os = "macos", target_os = "windows"))]
use crate::cg::{CGRect, Canvas, OwnedCgImage};
#[cfg(any(target_os = "macos", target_os = "windows"))]
use crate::config::AppConfig;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use crate::menubar_widgets::display_refresh_fps;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use crate::theme::{Rgba, ThemePalette};

/// Every customizable menubar token for the `+` token context menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MenubarToken {
    // CPU
    CpuLabel,
    CpuIcon,
    CpuHistory,
    CpuCores,
    CpuVertBar,
    CpuPie,
    CpuRing,
    CpuTachometer,
    CpuHorizBar,
    CpuLabelPct,
    CpuPct,
    CpuTempStack,
    // GPU
    GpuLabel,
    GpuIcon,
    GpuHistory,
    GpuVertBar,
    GpuPie,
    GpuRing,
    GpuTachometer,
    GpuHorizBar,
    GpuLabelPct,
    GpuPct,
    // FPS
    FpsLabel,
    FpsVal,
    FpsLabelVal,
    // Load Average
    LoadLabel,
    LoadVal,
    LoadLabelVal,
    // Memory
    MemLabel,
    MemIcon,
    MemVertBar,
    MemPie,
    MemRing,
    MemTachometer,
    MemHorizBar,
    MemLabelPct,
    MemPct,
    MemUsedFree,
    MemPagesDots,
    // Disks
    DiskLabel,
    DiskIcon,
    DiskVertBar,
    DiskPie,
    DiskRing,
    DiskTachometer,
    DiskHorizBar,
    DiskLabelPct,
    DiskPct,
    DiskSpaceUF,
    DiskHistory,
    DiskActivityRW,
    DiskActivityDots,
    // Network
    NetIcon,
    NetLabel,
    NetArrowsIcon,
    NetHistory,
    NetBandwidth,
    NetSpeedStack,
    NetActivityDots,
    NetStatusDot,
    NetStatusPing,
    NetPing,
    NetVpnIcon,
    NetWifiLabel,
    // Sensors
    SensorLabel,
    SensorFanIcon,
    SensorThermIcon,
    SensorTempVal,
    SensorDualTemp,
    SensorCpuLabelTemp,
    SensorPowerWatts,
    SensorFanRpm,
    // Power / Battery
    BatLabel,
    BatIcon,
    BatTachometer,
    BatLabelPct,
    BatPct,
    BatTimeRemaining,
    BatWatts,
    BatBluetoothPct,
    // Time
    TimeShort,
    TimeAmPm,
    TimeSeconds,
    TimeDayTime,
    TimeDateTime,
    TimeIcon,
    // Weather
    WeatherIcon,
    WeatherTemp,
    // Astronomy
    AstroPlanetIcon,
    AstroMoonDisc,
    AstroIllumPct,
    // Shared
    Spacer,
}

impl MenubarToken {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::CpuLabel | Self::GpuLabel | Self::FpsLabel | Self::LoadLabel
            | Self::MemLabel | Self::DiskLabel | Self::NetLabel | Self::SensorLabel
            | Self::BatLabel => "Label",
            Self::CpuIcon | Self::GpuIcon | Self::MemIcon | Self::DiskIcon
            | Self::NetIcon | Self::SensorFanIcon | Self::SensorThermIcon | Self::BatIcon
            | Self::TimeIcon | Self::WeatherIcon | Self::AstroPlanetIcon => "Icon",
            Self::NetArrowsIcon => "Arrows",
            Self::CpuHistory | Self::GpuHistory | Self::DiskHistory | Self::NetHistory => "History",
            Self::CpuCores => "Cores",
            Self::CpuVertBar | Self::GpuVertBar | Self::MemVertBar | Self::DiskVertBar => "Bar Graph",
            Self::CpuPie | Self::GpuPie | Self::MemPie | Self::DiskPie => "Pie Graph",
            Self::CpuRing | Self::GpuRing | Self::MemRing | Self::DiskRing => "Ring Graph",
            Self::CpuTachometer | Self::GpuTachometer | Self::MemTachometer | Self::DiskTachometer | Self::BatTachometer => "Tachometer",
            Self::CpuHorizBar | Self::GpuHorizBar | Self::MemHorizBar | Self::DiskHorizBar => "Mini Bar",
            Self::CpuTempStack => "CPU % + Temp",
            Self::NetSpeedStack => "Compact Speed",
            Self::BatTimeRemaining => "Time Remaining",
            Self::CpuLabelPct => "CPU %",
            Self::GpuLabelPct => "GPU %",
            Self::MemLabelPct => "MEM %",
            Self::DiskLabelPct => "SSD %",
            Self::BatLabelPct => "BAT %",
            Self::CpuPct | Self::GpuPct | Self::MemPct | Self::DiskPct | Self::BatPct => "Percentage",
            Self::FpsVal => "FPS",
            Self::FpsLabelVal => "FPS + Label",
            Self::LoadVal => "Load Average",
            Self::LoadLabelVal => "Load + Label",
            Self::MemUsedFree => "Used / Free",
            Self::MemPagesDots => "Pages",
            Self::DiskSpaceUF => "Space U / F",
            Self::DiskActivityRW => "R / W Speed",
            Self::DiskActivityDots | Self::NetActivityDots => "Activity",
            Self::NetBandwidth => "Bandwidth",
            Self::NetStatusDot => "Network Status",
            Self::NetStatusPing => "Status + Ping",
            Self::NetPing => "Ping",
            Self::NetVpnIcon => "VPN Status",
            Self::NetWifiLabel => "Wi-Fi Network",
            Self::SensorTempVal => "Value",
            Self::SensorDualTemp => "CPU / GPU",
            Self::SensorCpuLabelTemp => "CPU + Temp",
            Self::SensorPowerWatts => "Power (W)",
            Self::SensorFanRpm => "Fan RPM",
            Self::BatWatts => "Power (W)",
            Self::BatBluetoothPct => "Bluetooth %",
            Self::TimeShort => "Time (5:45)",
            Self::TimeAmPm => "Time AM/PM",
            Self::TimeSeconds => "HH:MM:SS",
            Self::TimeDayTime => "Day + Time",
            Self::TimeDateTime => "Date + Time",
            Self::WeatherTemp => "Temperature",
            Self::AstroMoonDisc => "Moon Phase",
            Self::AstroIllumPct => "Illumination %",
            Self::Spacer => "Spacer",
        }
    }
}

pub fn catalog_for_module(mod_id: &str) -> &'static [(&'static str, &'static [MenubarToken])] {
    match mod_id {
        "cpu" => &[
            (
                "CPU",
                &[
                    MenubarToken::CpuLabel,
                    MenubarToken::CpuIcon,
                    MenubarToken::CpuHistory,
                    MenubarToken::CpuCores,
                    MenubarToken::CpuVertBar,
                    MenubarToken::CpuPie,
                    MenubarToken::CpuRing,
                    MenubarToken::CpuTachometer,
                    MenubarToken::CpuHorizBar,
                    MenubarToken::CpuLabelPct,
                    MenubarToken::CpuPct,
                    MenubarToken::CpuTempStack,
                ],
            ),
            (
                "GPU",
                &[
                    MenubarToken::GpuLabel,
                    MenubarToken::GpuIcon,
                    MenubarToken::GpuHistory,
                    MenubarToken::GpuVertBar,
                    MenubarToken::GpuPie,
                    MenubarToken::GpuRing,
                    MenubarToken::GpuTachometer,
                    MenubarToken::GpuHorizBar,
                    MenubarToken::GpuLabelPct,
                    MenubarToken::GpuPct,
                ],
            ),
            (
                "Frames Per Second",
                &[
                    MenubarToken::FpsLabel,
                    MenubarToken::FpsVal,
                    MenubarToken::FpsLabelVal,
                ],
            ),
            (
                "Load Average",
                &[
                    MenubarToken::LoadLabel,
                    MenubarToken::LoadVal,
                    MenubarToken::LoadLabelVal,
                ],
            ),
            ("Spacer", &[MenubarToken::Spacer]),
        ],
        "memory" => &[
            (
                "Memory",
                &[
                    MenubarToken::MemLabel,
                    MenubarToken::MemIcon,
                    MenubarToken::MemVertBar,
                    MenubarToken::MemPie,
                    MenubarToken::MemRing,
                    MenubarToken::MemTachometer,
                    MenubarToken::MemHorizBar,
                    MenubarToken::MemLabelPct,
                    MenubarToken::MemPct,
                    MenubarToken::MemUsedFree,
                    MenubarToken::MemPagesDots,
                ],
            ),
            ("Spacer", &[MenubarToken::Spacer]),
        ],
        "disks" => &[
            (
                "Disks",
                &[
                    MenubarToken::DiskLabel,
                    MenubarToken::DiskIcon,
                    MenubarToken::DiskVertBar,
                    MenubarToken::DiskPie,
                    MenubarToken::DiskRing,
                    MenubarToken::DiskTachometer,
                    MenubarToken::DiskHorizBar,
                    MenubarToken::DiskLabelPct,
                    MenubarToken::DiskPct,
                    MenubarToken::DiskSpaceUF,
                ],
            ),
            (
                "Disk Activity",
                &[
                    MenubarToken::DiskHistory,
                    MenubarToken::DiskActivityRW,
                    MenubarToken::DiskActivityDots,
                ],
            ),
            ("Spacer", &[MenubarToken::Spacer]),
        ],
        "network" => &[
            (
                "Network",
                &[
                    MenubarToken::NetIcon,
                    MenubarToken::NetLabel,
                    MenubarToken::NetArrowsIcon,
                    MenubarToken::NetHistory,
                    MenubarToken::NetBandwidth,
                    MenubarToken::NetSpeedStack,
                    MenubarToken::NetActivityDots,
                    MenubarToken::NetStatusDot,
                    MenubarToken::NetStatusPing,
                    MenubarToken::NetPing,
                    MenubarToken::NetVpnIcon,
                    MenubarToken::NetWifiLabel,
                ],
            ),
            ("Spacer", &[MenubarToken::Spacer]),
        ],
        "sensors" => &[
            (
                "Sensors",
                &[
                    MenubarToken::SensorLabel,
                    MenubarToken::SensorFanIcon,
                    MenubarToken::SensorThermIcon,
                    MenubarToken::SensorTempVal,
                    MenubarToken::SensorDualTemp,
                    MenubarToken::SensorCpuLabelTemp,
                    MenubarToken::SensorPowerWatts,
                    MenubarToken::SensorFanRpm,
                ],
            ),
            ("Spacer", &[MenubarToken::Spacer]),
        ],
        "battery" => &[
            (
                "Power & Battery",
                &[
                    MenubarToken::BatLabel,
                    MenubarToken::BatIcon,
                    MenubarToken::BatTachometer,
                    MenubarToken::BatLabelPct,
                    MenubarToken::BatPct,
                    MenubarToken::BatTimeRemaining,
                    MenubarToken::BatWatts,
                    MenubarToken::BatBluetoothPct,
                ],
            ),
            ("Spacer", &[MenubarToken::Spacer]),
        ],
        "clock" => &[
            (
                "Time",
                &[
                    MenubarToken::TimeIcon,
                    MenubarToken::TimeShort,
                    MenubarToken::TimeAmPm,
                    MenubarToken::TimeSeconds,
                    MenubarToken::TimeDayTime,
                    MenubarToken::TimeDateTime,
                ],
            ),
            ("Spacer", &[MenubarToken::Spacer]),
        ],
        "weather" => &[
            ("Weather", &[MenubarToken::WeatherIcon, MenubarToken::WeatherTemp]),
            ("Spacer", &[MenubarToken::Spacer]),
        ],
        "astronomy" => &[
            (
                "Astronomy",
                &[
                    MenubarToken::AstroPlanetIcon,
                    MenubarToken::AstroMoonDisc,
                    MenubarToken::AstroIllumPct,
                ],
            ),
            ("Spacer", &[MenubarToken::Spacer]),
        ],
        _ => &[
            (
                "Combined Tokens",
                &[
                    MenubarToken::CpuLabelPct,
                    MenubarToken::CpuCores,
                    MenubarToken::FpsLabelVal,
                    MenubarToken::GpuHistory,
                    MenubarToken::GpuLabelPct,
                    MenubarToken::MemLabelPct,
                    MenubarToken::MemRing,
                    MenubarToken::MemPagesDots,
                    MenubarToken::DiskLabelPct,
                    MenubarToken::NetBandwidth,
                    MenubarToken::SensorCpuLabelTemp,
                    MenubarToken::BatLabelPct,
                    MenubarToken::Spacer,
                ],
            ),
        ],
    }
}

pub fn default_tokens_for(mod_id: &str) -> Vec<MenubarToken> {
    match mod_id {
        "cpu" => vec![
            MenubarToken::CpuLabelPct,
            MenubarToken::CpuCores,
            MenubarToken::FpsLabelVal,
            MenubarToken::GpuHistory,
            MenubarToken::GpuLabelPct,
        ],
        "memory" => vec![
            MenubarToken::MemLabelPct,
            MenubarToken::MemRing,
            MenubarToken::MemPagesDots,
        ],
        "disks" => vec![MenubarToken::DiskLabelPct],
        "network" => vec![MenubarToken::NetBandwidth],
        "sensors" => vec![MenubarToken::SensorCpuLabelTemp],
        "battery" => vec![MenubarToken::BatLabelPct],
        "clock" => vec![MenubarToken::TimeShort],
        "weather" => vec![MenubarToken::WeatherIcon, MenubarToken::WeatherTemp],
        "astronomy" => vec![MenubarToken::AstroPlanetIcon],
        _ => vec![
            MenubarToken::CpuLabelPct,
            MenubarToken::CpuCores,
            MenubarToken::MemLabelPct,
            MenubarToken::MemRing,
            MenubarToken::NetBandwidth,
            MenubarToken::SensorCpuLabelTemp,
        ],
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn token_width(token: MenubarToken, _snap: &TelemetrySnapshot, _cfg: &AppConfig) -> f64 {
    match token {
        MenubarToken::CpuLabel
        | MenubarToken::GpuLabel
        | MenubarToken::FpsLabel
        | MenubarToken::LoadLabel
        | MenubarToken::MemLabel
        | MenubarToken::DiskLabel
        | MenubarToken::NetLabel
        | MenubarToken::SensorLabel
        | MenubarToken::BatLabel => 10.0,
        MenubarToken::CpuIcon
        | MenubarToken::GpuIcon
        | MenubarToken::MemIcon
        | MenubarToken::DiskIcon
        | MenubarToken::NetIcon
        | MenubarToken::NetArrowsIcon
        | MenubarToken::NetVpnIcon
        | MenubarToken::SensorFanIcon
        | MenubarToken::SensorThermIcon
        | MenubarToken::TimeIcon
        | MenubarToken::WeatherIcon
        | MenubarToken::AstroPlanetIcon
        | MenubarToken::AstroMoonDisc => 18.0,
        MenubarToken::BatIcon => 24.0,
        MenubarToken::CpuHistory
        | MenubarToken::GpuHistory
        | MenubarToken::DiskHistory
        | MenubarToken::NetHistory => 44.0,
        MenubarToken::CpuCores => 46.0,
        MenubarToken::CpuVertBar
        | MenubarToken::GpuVertBar
        | MenubarToken::MemVertBar
        | MenubarToken::DiskVertBar => 10.0,
        MenubarToken::CpuPie
        | MenubarToken::GpuPie
        | MenubarToken::MemPie
        | MenubarToken::DiskPie
        | MenubarToken::CpuRing
        | MenubarToken::GpuRing
        | MenubarToken::MemRing
        | MenubarToken::DiskRing
        | MenubarToken::CpuTachometer
        | MenubarToken::GpuTachometer
        | MenubarToken::MemTachometer
        | MenubarToken::DiskTachometer
        | MenubarToken::BatTachometer => 18.0,
        MenubarToken::CpuTempStack => 32.0,
        MenubarToken::BatTimeRemaining => 38.0,
        MenubarToken::NetSpeedStack => 46.0,
        MenubarToken::CpuHorizBar
        | MenubarToken::GpuHorizBar
        | MenubarToken::MemHorizBar
        | MenubarToken::DiskHorizBar => 26.0,
        MenubarToken::CpuLabelPct
        | MenubarToken::GpuLabelPct
        | MenubarToken::MemLabelPct
        | MenubarToken::DiskLabelPct
        | MenubarToken::BatLabelPct
        | MenubarToken::BatBluetoothPct
        | MenubarToken::FpsLabelVal
        | MenubarToken::SensorCpuLabelTemp => 28.0,
        MenubarToken::CpuPct
        | MenubarToken::GpuPct
        | MenubarToken::MemPct
        | MenubarToken::DiskPct
        | MenubarToken::BatPct
        | MenubarToken::FpsVal
        | MenubarToken::LoadVal
        | MenubarToken::LoadLabelVal
        | MenubarToken::SensorTempVal
        | MenubarToken::SensorDualTemp
        | MenubarToken::WeatherTemp
        | MenubarToken::AstroIllumPct => 30.0,
        MenubarToken::SensorPowerWatts | MenubarToken::BatWatts => 34.0,
        MenubarToken::SensorFanRpm => 36.0,
        MenubarToken::MemUsedFree | MenubarToken::DiskSpaceUF => 48.0,
        MenubarToken::MemPagesDots
        | MenubarToken::DiskActivityDots
        | MenubarToken::NetActivityDots
        | MenubarToken::NetStatusDot => 11.0,
        MenubarToken::NetStatusPing | MenubarToken::NetPing => 32.0,
        MenubarToken::NetWifiLabel => 46.0,
        MenubarToken::DiskActivityRW | MenubarToken::NetBandwidth => 64.0,
        MenubarToken::TimeShort => 36.0,
        MenubarToken::TimeAmPm => 56.0,
        MenubarToken::TimeSeconds => 58.0,
        MenubarToken::TimeDayTime => 62.0,
        MenubarToken::TimeDateTime => 86.0,
        MenubarToken::Spacer => 10.0,
    }
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn draw_vertical_letters(c: &Canvas, x: f64, y: f64, letters: [&str; 3], col: Rgba) {
    c.draw_text(letters[0], x + 1.5, y + 13.5, 6.2, true, col);
    c.draw_text(letters[1], x + 1.5, y + 8.0, 6.2, true, col);
    c.draw_text(letters[2], x + 1.5, y + 2.5, 6.2, true, col);
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn draw_vert_bar(c: &Canvas, x: f64, y: f64, frac: f64, outline: Rgba, fill: Rgba) {
    c.stroke_rounded_rect(x + 1.0, y + 3.0, 8.0, 16.0, 2.0, 0.85, outline);
    let fh = (frac.clamp(0.0, 1.0) * 13.0).max(1.0);
    c.fill_rounded_rect(x + 2.2, y + 4.2, 5.6, fh, 1.0, fill);
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn draw_horiz_label_bar(c: &Canvas, x: f64, y: f64, lbl: &str, frac: f64, muted: Rgba, outline: Rgba, fill: Rgba) {
    c.draw_text_center(lbl, x + 13.0, y + 12.6, 6.8, false, true, muted);
    c.stroke_rounded_rect(x + 1.0, y + 3.0, 24.0, 7.0, 3.5, 0.85, outline);
    let fw = (frac.clamp(0.0, 1.0) * 21.0).max(2.0);
    c.fill_rounded_rect(x + 2.5, y + 4.5, fw, 4.0, 2.0, fill);
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn draw_tachometer(c: &Canvas, x: f64, y: f64, frac: f64, track: Rgba, fill: Rgba, needle_col: Rgba) {
    let cx = x + 9.0;
    let cy = y + 9.5;
    let r = 7.2;
    let f = frac.clamp(0.0, 1.0);
    // 220° speedometer arc from 200° (bottom-left) clockwise to -20° (bottom-right)
    let start_deg = 200.0_f64;
    let sweep_deg = 220.0_f64;
    let steps = 16;
    for i in 0..steps {
        let t = i as f64 / (steps - 1) as f64;
        let ang = (start_deg - t * sweep_deg).to_radians();
        let px = cx + r * ang.cos();
        let py = cy + r * ang.sin();
        let col = if t <= f { fill } else { track };
        c.fill_circle(px, py, 1.25, col);
    }
    // Needle shaft + hub (works identically on macOS CoreGraphics and Windows Direct2D)
    let n_ang = (start_deg - f * sweep_deg).to_radians();
    for s in 1..=5 {
        let nr = (r - 1.5) * (s as f64 / 5.0);
        c.fill_circle(cx + nr * n_ang.cos(), cy + nr * n_ang.sin(), 0.9, needle_col);
    }
    c.fill_circle(cx, cy, 1.6, needle_col);
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn draw_stacked_dots(c: &Canvas, x: f64, y: f64, top_on: bool, bot_on: bool, top_col: Rgba, bot_col: Rgba, outline: Rgba) {
    let cx = x + 5.5;
    if top_on {
        c.fill_circle(cx, y + 15.2, 3.0, top_col);
    } else {
        c.stroke_circle(cx, y + 15.2, 3.0, 0.85, outline);
    }
    if bot_on {
        c.fill_circle(cx, y + 6.8, 3.0, bot_col);
    } else {
        c.stroke_circle(cx, y + 6.8, 3.0, 0.85, outline);
    }
}

/// Renders one individual `MenubarToken` at `(x, y)` inside a 22pt-tall row.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn draw_token(
    c: &Canvas,
    x: f64,
    y: f64,
    token: MenubarToken,
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    cfg: &AppConfig,
    pal: &ThemePalette,
    text_col: Rgba,
) {
    let muted = text_col.with_alpha(0.72);
    let outline = text_col.with_alpha(0.42);
    let cpu_frac = (snap.cpu.total_pct / 100.0).clamp(0.0, 1.0);
    let gpu_frac = (snap.gpu.primary_utilization_pct / 100.0).clamp(0.0, 1.0);
    let mem_frac = (snap.memory.pressure_pct / 100.0).clamp(0.0, 1.0);
    let disk_pct = snap.disks.volumes.first().map(|v| v.used_pct).unwrap_or(0.0);
    let disk_frac = (disk_pct / 100.0).clamp(0.0, 1.0);

    match token {
        MenubarToken::CpuLabel => draw_vertical_letters(c, x, y, ["C", "P", "U"], muted),
        MenubarToken::GpuLabel => draw_vertical_letters(c, x, y, ["G", "P", "U"], muted),
        MenubarToken::FpsLabel => draw_vertical_letters(c, x, y, ["F", "P", "S"], muted),
        MenubarToken::LoadLabel => draw_vertical_letters(c, x, y, ["L", "O", "A"], muted),
        MenubarToken::MemLabel => draw_vertical_letters(c, x, y, ["M", "E", "M"], muted),
        MenubarToken::DiskLabel => draw_vertical_letters(c, x, y, ["S", "S", "D"], muted),
        MenubarToken::NetLabel => draw_vertical_letters(c, x, y, ["N", "E", "T"], muted),
        MenubarToken::SensorLabel => draw_vertical_letters(c, x, y, ["S", "E", "N"], muted),
        MenubarToken::BatLabel => draw_vertical_letters(c, x, y, ["B", "A", "T"], muted),

        MenubarToken::CpuIcon => c.draw_vector_icon("cpu", x + 9.0, y + 11.0, 15.0, text_col),
        MenubarToken::GpuIcon => {
            c.fill_rounded_rect(x + 2.0, y + 4.0, 14.0, 14.0, 3.0, text_col);
            c.draw_text_center("G", x + 9.0, y + 7.2, 9.5, false, true, Rgba(0.05, 0.06, 0.09, 1.0));
        }
        MenubarToken::MemIcon => c.draw_vector_icon("memory", x + 9.0, y + 11.0, 15.0, text_col),
        MenubarToken::DiskIcon => c.draw_vector_icon("disks", x + 9.0, y + 11.0, 15.0, text_col),
        MenubarToken::NetIcon => {
            c.draw_wifi_icon(x + 9.0, y + 11.5, 9.5, text_col);
            if snap.network.vpn.active {
                c.fill_circle(x + 15.2, y + 16.5, 2.8, pal.good);
            }
        }
        MenubarToken::NetArrowsIcon => {
            c.draw_vector_icon("network", x + 9.0, y + 11.0, 14.0, text_col);
            if snap.network.vpn.active {
                c.fill_circle(x + 15.2, y + 16.5, 2.8, pal.good);
            }
        }
        MenubarToken::NetVpnIcon => {
            let col = if snap.network.vpn.active { pal.good } else { text_col.with_alpha(0.35) };
            c.stroke_circle(x + 9.0, y + 13.5, 3.2, 1.4, col);
            c.fill_rounded_rect(x + 4.5, y + 5.0, 9.0, 7.5, 1.8, col);
        }
        MenubarToken::SensorFanIcon => c.draw_vector_icon("sensors", x + 9.0, y + 11.0, 15.0, text_col),
        MenubarToken::SensorThermIcon => {
            c.stroke_rounded_rect(x + 6.8, y + 7.0, 4.4, 11.0, 2.2, 1.1, text_col);
            c.fill_circle(x + 9.0, y + 6.5, 3.0, text_col);
        }
        MenubarToken::TimeIcon => c.draw_vector_icon("time", x + 9.0, y + 11.0, 15.0, text_col),
        MenubarToken::WeatherIcon => {
            c.draw_weather_icon(
                x + 9.0,
                y + 11.0,
                14.0,
                if snap.weather.available { snap.weather.wmo_code } else { 2 },
                if snap.weather.available { snap.weather.is_day } else { true },
                pal.sun,
                text_col.with_alpha(0.9),
                pal.accent,
            );
        }
        MenubarToken::AstroPlanetIcon => c.draw_planet_icon(x + 9.0, y + 11.0, 6.8, text_col),
        MenubarToken::AstroMoonDisc => {
            c.draw_moon_phase(x + 9.0, y + 11.0, 6.8, snap.astronomy.moon_phase, pal.sun, Rgba(0.2, 0.22, 0.28, 0.7));
        }

        // Graphs & Histograms
        MenubarToken::CpuHistory => {
            let rect = CGRect::new(x + 1.0, y + 3.0, 42.0, 16.0);
            c.stroke_rounded_rect(rect.origin.x, rect.origin.y, rect.size.width, rect.size.height, 3.0, 0.85, outline);
            let s: Vec<(f64, f64)> = hist.cpu.iter().copied().collect();
            c.draw_stacked_histogram(CGRect::new(x + 2.5, y + 4.5, 39.0, 13.0), &s, 18, pal.cpu_user, pal.cpu_sys);
        }
        MenubarToken::CpuCores => {
            // Pink Performance cores on LEFT, Blue Efficiency cores on RIGHT
            let rect = CGRect::new(x + 1.0, y + 3.0, 44.0, 16.0);
            c.stroke_rounded_rect(rect.origin.x, rect.origin.y, rect.size.width, rect.size.height, 3.0, 0.85, outline);
            let mut ordered: Vec<_> = snap.cpu.cores.iter().filter(|co| !co.is_efficiency).collect();
            ordered.extend(snap.cpu.cores.iter().filter(|co| co.is_efficiency));
            let n = ordered.len().clamp(1, 20);
            let bw = 40.0 / n as f64;
            for (i, core) in ordered.iter().take(n).enumerate() {
                let bx = x + 3.0 + i as f64 * bw;
                let bh = ((core.total_pct / 100.0) * 13.0).clamp(1.2, 13.0);
                let col = if core.is_efficiency { pal.ecore } else { pal.pcore };
                c.fill_rect(bx, y + 4.5, (bw - 0.7).max(1.2), bh, col);
            }
        }
        MenubarToken::GpuHistory => {
            let rect = CGRect::new(x + 1.0, y + 3.0, 42.0, 16.0);
            c.stroke_rounded_rect(rect.origin.x, rect.origin.y, rect.size.width, rect.size.height, 3.0, 0.85, outline);
            let gmax = 18usize;
            let bw = 39.0 / gmax as f64;
            let start = hist.gpu.len().saturating_sub(gmax);
            let offset = gmax.saturating_sub(hist.gpu.len());
            for (i, &gv) in hist.gpu.iter().skip(start).enumerate() {
                let bx = x + 2.5 + (offset + i) as f64 * bw;
                let bh = ((gv / 100.0) * 13.0).clamp(1.2, 13.0);
                c.fill_rect(bx, y + 4.5, (bw - 0.6).max(1.2), bh, pal.cpu_user);
            }
        }
        MenubarToken::DiskHistory => {
            let rect = CGRect::new(x + 1.0, y + 3.0, 42.0, 16.0);
            c.stroke_rounded_rect(rect.origin.x, rect.origin.y, rect.size.width, rect.size.height, 3.0, 0.85, outline);
            let s: Vec<(f64, f64)> = hist.disk_io.iter().copied().collect();
            let pk = s.iter().map(|&(a, b)| a.max(b)).fold(1024.0 * 64.0, f64::max);
            c.draw_centered_mirrored_waveform(CGRect::new(x + 2.5, y + 4.5, 39.0, 13.0), &s, pk, 18, pal.disk_read, pal.disk_write, outline);
        }
        MenubarToken::NetHistory => {
            let rect = CGRect::new(x + 1.0, y + 3.0, 42.0, 16.0);
            c.stroke_rounded_rect(rect.origin.x, rect.origin.y, rect.size.width, rect.size.height, 3.0, 0.85, outline);
            let s: Vec<(f64, f64)> = hist.network.iter().map(|&(d, u)| (u, d)).collect();
            let pk = s.iter().map(|&(a, b)| a.max(b)).fold(1024.0 * 16.0, f64::max);
            c.draw_centered_mirrored_waveform(CGRect::new(x + 2.5, y + 4.5, 39.0, 13.0), &s, pk, 18, pal.net_up, pal.net_down, outline);
        }

        // Mini Bars / Pies / Rings
        MenubarToken::CpuVertBar => draw_vert_bar(c, x, y, cpu_frac, outline, pal.cpu_user),
        MenubarToken::GpuVertBar => draw_vert_bar(c, x, y, gpu_frac, outline, pal.gpu),
        MenubarToken::MemVertBar => draw_vert_bar(c, x, y, mem_frac, outline, pal.mem_app),
        MenubarToken::DiskVertBar => draw_vert_bar(c, x, y, disk_frac, outline, pal.disk_write),

        MenubarToken::CpuPie => c.draw_pie_gauge(x + 9.0, y + 11.0, 7.2, cpu_frac, outline, pal.cpu_user),
        MenubarToken::GpuPie => c.draw_pie_gauge(x + 9.0, y + 11.0, 7.2, gpu_frac, outline, pal.gpu),
        MenubarToken::MemPie => c.draw_pie_gauge(x + 9.0, y + 11.0, 7.2, mem_frac, outline, pal.mem_app),
        MenubarToken::DiskPie => c.draw_pie_gauge(x + 9.0, y + 11.0, 7.2, disk_frac, outline, pal.disk_write),

        MenubarToken::CpuRing => c.draw_ring_gauge(x + 9.0, y + 11.0, 7.2, 2.3, cpu_frac.max(0.06), outline, pal.cpu_user),
        MenubarToken::GpuRing => c.draw_ring_gauge(x + 9.0, y + 11.0, 7.2, 2.3, gpu_frac.max(0.06), outline, pal.gpu),
        MenubarToken::MemRing => {
            // Hollow ring outline + blue arc wedge inside
            c.stroke_circle(x + 9.0, y + 11.0, 7.4, 0.9, outline);
            c.draw_ring_gauge(x + 9.0, y + 11.0, 5.6, 2.5, mem_frac.max(0.06), Rgba(0.0, 0.0, 0.0, 0.0), pal.mem_app);
        }
        MenubarToken::DiskRing => c.draw_ring_gauge(x + 9.0, y + 11.0, 7.2, 2.3, disk_frac.max(0.06), outline, pal.disk_write),

        MenubarToken::CpuHorizBar => draw_horiz_label_bar(c, x, y, "CPU", cpu_frac, muted, outline, pal.cpu_user),
        MenubarToken::GpuHorizBar => draw_horiz_label_bar(c, x, y, "GPU", gpu_frac, muted, outline, pal.gpu),
        MenubarToken::MemHorizBar => draw_horiz_label_bar(c, x, y, "MEM", mem_frac, muted, outline, pal.mem_app),
        MenubarToken::DiskHorizBar => draw_horiz_label_bar(c, x, y, "SSD", disk_frac, muted, outline, pal.disk_write),

        // Stacked Label + Value readouts
        MenubarToken::CpuLabelPct => {
            c.draw_text("CPU", x + 1.0, y + 12.8, 7.2, true, muted);
            c.draw_mono(&format!("{:>2.0}%", snap.cpu.total_pct.round()), x, y + 2.8, 10.5, true, text_col);
        }
        MenubarToken::GpuLabelPct => {
            c.draw_text("GPU", x + 1.0, y + 12.8, 7.2, true, muted);
            c.draw_mono(&format!("{:>2.0}%", snap.gpu.primary_utilization_pct.round()), x, y + 2.8, 10.5, true, text_col);
        }
        MenubarToken::MemLabelPct => {
            c.draw_text("MEM", x + 1.0, y + 12.8, 7.2, true, muted);
            c.draw_mono(&format!("{:>2.0}%", snap.memory.pressure_pct.round()), x, y + 2.8, 10.5, true, text_col);
        }
        MenubarToken::DiskLabelPct => {
            c.draw_text("SSD", x + 1.0, y + 12.8, 7.2, true, muted);
            c.draw_mono(&format!("{:>2.0}%", disk_pct.round()), x, y + 2.8, 10.5, true, text_col);
        }
        MenubarToken::FpsLabelVal => {
            c.draw_text("FPS", x + 1.0, y + 12.8, 7.2, true, muted);
            c.draw_mono(&format!("{}", display_refresh_fps()), x, y + 2.8, 10.5, true, text_col);
        }
        MenubarToken::LoadLabelVal => {
            c.draw_text("LOA", x + 1.0, y + 12.8, 7.2, true, muted);
            c.draw_mono(&format!("{:.1}", snap.cpu.load_1m), x, y + 2.8, 10.2, true, text_col);
        }
        MenubarToken::SensorCpuLabelTemp => {
            let t = snap.sensors.cpu_temp_c.map(|v| cfg.format_temp_short(v)).unwrap_or_else(|| "--°".into());
            c.draw_text("CPU", x + 1.0, y + 12.8, 7.2, true, muted);
            c.draw_mono(&t, x, y + 2.8, 10.5, true, text_col);
        }
        MenubarToken::BatLabelPct => {
            let pct = if snap.battery.present {
                format!("{:.0}%", snap.battery.percentage.round())
            } else if let Some(bt) = snap.bluetooth.iter().min_by_key(|d| d.battery_pct) {
                format!("{}%", bt.battery_pct)
            } else {
                "AC".into()
            };
            c.draw_text("BAT", x + 1.0, y + 12.8, 7.2, true, muted);
            c.draw_mono(&pct, x, y + 2.8, 10.5, true, text_col);
        }
        MenubarToken::BatBluetoothPct => {
            let pct = snap
                .bluetooth
                .iter()
                .min_by_key(|d| d.battery_pct)
                .map(|d| format!("{}%", d.battery_pct))
                .unwrap_or_else(|| "—".into());
            c.draw_text("BT", x + 1.0, y + 12.8, 7.2, true, pal.accent);
            c.draw_mono(&pct, x, y + 2.8, 10.5, true, text_col);
        }

        // Single-line percentages & values
        MenubarToken::CpuPct => {
            c.draw_mono(&format!("{:>2.0}%", snap.cpu.total_pct.round()), x + 1.0, y + 6.8, 11.2, true, text_col);
        }
        MenubarToken::GpuPct => {
            c.draw_mono(&format!("{:>2.0}%", snap.gpu.primary_utilization_pct.round()), x + 1.0, y + 6.8, 11.2, true, text_col);
        }
        MenubarToken::MemPct => {
            c.draw_mono(&format!("{:>2.0}%", snap.memory.used_pct.round()), x + 1.0, y + 6.8, 11.2, true, text_col);
        }
        MenubarToken::DiskPct => {
            c.draw_mono(&format!("{:>2.0}%", disk_pct.round()), x + 1.0, y + 6.8, 11.2, true, text_col);
        }
        MenubarToken::BatPct => {
            let pct = if snap.battery.present { format!("{:.0}%", snap.battery.percentage.round()) } else { "AC".into() };
            c.draw_mono(&pct, x + 1.0, y + 6.8, 11.2, true, text_col);
        }
        MenubarToken::FpsVal => {
            c.draw_mono(&format!("{}", display_refresh_fps()), x + 1.0, y + 6.8, 11.2, true, text_col);
        }
        MenubarToken::LoadVal => {
            c.draw_mono(&format!("{:.1}", snap.cpu.load_1m), x + 1.0, y + 6.8, 11.0, true, text_col);
        }
        MenubarToken::SensorTempVal => {
            let t = snap.sensors.cpu_temp_c.map(|v| cfg.format_temp_short(v)).unwrap_or_else(|| "--°".into());
            c.draw_mono(&t, x + 1.0, y + 6.8, 11.2, true, text_col);
        }
        MenubarToken::SensorDualTemp => {
            let ct = snap.sensors.cpu_temp_c.map(|v| cfg.format_temp_short(v)).unwrap_or_else(|| "--°".into());
            let gt = snap.sensors.gpu_temp_c.or(snap.sensors.cpu_temp_c).map(|v| cfg.format_temp_short(v)).unwrap_or_else(|| "--°".into());
            c.draw_mono(&ct, x + 1.0, y + 12.0, 8.8, true, text_col);
            c.draw_mono(&gt, x + 1.0, y + 2.6, 8.8, true, muted);
        }
        MenubarToken::SensorPowerWatts | MenubarToken::BatWatts => {
            let pw = snap.sensors.total_power_watts.map(|w| format!("{:.0}W", w)).unwrap_or_else(|| "--W".into());
            c.draw_text("PWR", x + 1.0, y + 12.8, 7.2, true, muted);
            c.draw_mono(&pw, x, y + 2.8, 10.2, true, text_col);
        }
        MenubarToken::SensorFanRpm => {
            let rpm = snap.sensors.fans.first().map(|f| format!("{:.0}", f.actual_rpm)).unwrap_or_else(|| "0".into());
            c.draw_text("FAN", x + 1.0, y + 12.8, 7.2, true, muted);
            c.draw_mono(&rpm, x, y + 2.8, 9.8, true, text_col);
        }
        MenubarToken::WeatherTemp => {
            let t = if snap.weather.available { cfg.format_temp_short(snap.weather.temp_c) } else { "--°".into() };
            c.draw_mono(&t, x + 1.0, y + 6.8, 11.2, true, text_col);
        }
        MenubarToken::AstroIllumPct => {
            c.draw_mono(&format!("{:.0}%", snap.astronomy.moon_illumination_pct.round()), x + 1.0, y + 6.8, 10.5, true, text_col);
        }

        // Dual-row text tokens
        MenubarToken::MemUsedFree => {
            c.draw_mono(&format!("U {}", format_bytes(snap.memory.used_bytes).replace(" GB", "G").replace(" MB", "M")), x, y + 12.0, 8.2, false, text_col);
            c.draw_mono(&format!("F {}", format_bytes(snap.memory.free_bytes).replace(" GB", "G").replace(" MB", "M")), x, y + 2.8, 8.2, false, muted);
        }
        MenubarToken::DiskSpaceUF => {
            let (u, f) = snap
                .disks
                .volumes
                .first()
                .map(|v| (format_bytes(v.used_bytes), format_bytes(v.free_bytes)))
                .unwrap_or_else(|| ("—".into(), "—".into()));
            c.draw_mono(&format!("U {}", u.replace(" GB", "G").replace(" TB", "T")), x, y + 12.0, 8.2, false, text_col);
            c.draw_mono(&format!("F {}", f.replace(" GB", "G").replace(" TB", "T")), x, y + 2.8, 8.2, false, muted);
        }
        MenubarToken::DiskActivityRW => {
            let r = format_rate_compact(snap.disks.activity.read_bytes_per_sec);
            let wr = format_rate_compact(snap.disks.activity.write_bytes_per_sec);
            c.draw_mono("R", x + 1.0, y + 12.0, 8.2, true, pal.disk_read);
            c.draw_text_right(&r, x + 62.0, y + 12.0, 8.6, false, true, text_col);
            c.draw_mono("W", x + 1.0, y + 2.8, 8.2, true, pal.disk_write);
            c.draw_text_right(&wr, x + 62.0, y + 2.8, 8.6, false, true, text_col);
        }
        MenubarToken::NetBandwidth => {
            let up = format_rate(snap.network.total_tx_bytes_per_sec);
            let dn = format_rate(snap.network.total_rx_bytes_per_sec);
            c.draw_text("↑", x + 1.0, y + 11.8, 9.0, true, text_col);
            c.draw_text_right(&up, x + 62.0, y + 12.0, 8.6, false, true, text_col);
            c.draw_text("↓", x + 1.0, y + 2.6, 9.0, true, text_col);
            c.draw_text_right(&dn, x + 62.0, y + 2.8, 8.6, false, true, text_col);
        }

        // Activity Dots & Network Status
        MenubarToken::MemPagesDots => draw_stacked_dots(
            c,
            x,
            y,
            snap.memory.pageins_per_sec > 5.0,
            snap.memory.pageouts_per_sec > 1.0,
            pal.mem_app,
            pal.mem_wired,
            outline,
        ),
        MenubarToken::DiskActivityDots => draw_stacked_dots(
            c,
            x,
            y,
            snap.disks.activity.read_bytes_per_sec > 1024.0,
            snap.disks.activity.write_bytes_per_sec > 1024.0,
            pal.disk_read,
            pal.disk_write,
            outline,
        ),
        MenubarToken::NetActivityDots => draw_stacked_dots(
            c,
            x,
            y,
            snap.network.total_tx_bytes_per_sec > 512.0,
            snap.network.total_rx_bytes_per_sec > 512.0,
            pal.net_up,
            pal.net_down,
            outline,
        ),
        MenubarToken::NetStatusDot => {
            let col = if snap.network.ping.reachable { pal.good } else { pal.warn };
            c.fill_circle(x + 5.5, y + 11.0, 3.8, col);
        }
        MenubarToken::NetStatusPing => {
            let col = if snap.network.ping.reachable { pal.good } else { pal.warn };
            c.fill_circle(x + 15.0, y + 14.5, 3.4, col);
            let ms = snap.network.ping.latency_ms.map(|m| format!("{:.0}ms", m)).unwrap_or_else(|| "--ms".into());
            c.draw_text_center(&ms, x + 15.0, y + 2.5, 8.0, true, false, text_col);
        }
        MenubarToken::NetPing => {
            let ms = snap.network.ping.latency_ms.map(|m| format!("{:.0}ms", m)).unwrap_or_else(|| "--ms".into());
            c.draw_mono(&ms, x + 1.0, y + 6.8, 10.2, true, text_col);
        }
        MenubarToken::NetWifiLabel => {
            let s = snap.network.wifi.ssid.as_deref().unwrap_or("Wi-Fi");
            let trunc: String = s.chars().take(7).collect();
            c.draw_text(&trunc, x + 2.0, y + 6.8, 10.2, true, text_col);
        }

        MenubarToken::BatIcon => {
            let pct = if snap.battery.present { snap.battery.percentage } else { 100.0 };
            c.stroke_rounded_rect(x + 1.0, y + 6.0, 19.0, 10.0, 2.5, 1.0, text_col);
            c.fill_rounded_rect(x + 20.6, y + 9.0, 2.0, 4.0, 0.8, text_col);
            let fw = ((16.0) * (pct / 100.0).clamp(0.0, 1.0)).max(1.5);
            c.fill_rounded_rect(x + 2.5, y + 7.5, fw, 7.0, 1.2, if snap.battery.is_charging { pal.good } else { text_col });
        }
        MenubarToken::CpuTachometer => draw_tachometer(c, x, y, cpu_frac, outline, pal.cpu_user, text_col),
        MenubarToken::GpuTachometer => draw_tachometer(c, x, y, gpu_frac, outline, pal.accent, text_col),
        MenubarToken::MemTachometer => draw_tachometer(c, x, y, mem_frac, outline, pal.mem_app, text_col),
        MenubarToken::DiskTachometer => draw_tachometer(c, x, y, disk_frac, outline, pal.disk_read, text_col),
        MenubarToken::BatTachometer => {
            let bat_frac = if snap.battery.present { (snap.battery.percentage / 100.0).clamp(0.0, 1.0) } else { 1.0 };
            let bat_col = if bat_frac < 0.2 { pal.crit } else if snap.battery.is_charging { pal.good } else { pal.accent };
            draw_tachometer(c, x, y, bat_frac, outline, bat_col, text_col);
        }
        MenubarToken::CpuTempStack => {
            c.draw_text_center(&format!("{:.0}%", snap.cpu.total_pct), x + 16.0, y + 11.4, 9.2, true, true, text_col);
            let t_str = snap.sensors.cpu_temp_c.map(|t| cfg.format_temp_short(t)).unwrap_or_else(|| "--°".into());
            c.draw_text_center(&t_str, x + 16.0, y + 2.2, 8.2, true, false, muted);
        }
        MenubarToken::NetSpeedStack => {
            let rx = format_rate_compact(snap.network.total_rx_bytes_per_sec);
            let tx = format_rate_compact(snap.network.total_tx_bytes_per_sec);
            c.draw_text_right(&format!("↓{rx}"), x + 45.0, y + 11.4, 8.6, true, true, pal.net_down);
            c.draw_text_right(&format!("↑{tx}"), x + 45.0, y + 2.2, 8.6, true, false, pal.net_up);
        }
        MenubarToken::BatTimeRemaining => {
            let lbl = if !snap.battery.present {
                "AC".to_string()
            } else if let Some(mins) = snap.battery.time_remaining_mins {
                let h = mins / 60;
                let m = mins % 60;
                if h > 0 { format!("{h}h{m:02}m") } else { format!("{m}m") }
            } else if snap.battery.percentage >= 99.0 {
                "Full".to_string()
            } else if snap.battery.is_charging {
                "Chg".to_string()
            } else {
                format!("{:.0}%", snap.battery.percentage)
            };
            c.draw_text_center(&lbl, x + 19.0, y + 6.8, 10.0, true, true, text_col);
        }

        // Time formats
        MenubarToken::TimeShort => {
            let t = Local::now().format("%l:%M").to_string();
            c.draw_text(t.trim(), x + 2.0, y + 6.4, 12.6, true, text_col);
        }
        MenubarToken::TimeAmPm => {
            let t = Local::now().format("%l:%M %p").to_string();
            c.draw_text(t.trim(), x + 2.0, y + 6.4, 12.0, true, text_col);
        }
        MenubarToken::TimeSeconds => {
            let t = Local::now().format("%H:%M:%S").to_string();
            c.draw_mono(&t, x + 1.0, y + 6.8, 11.0, true, text_col);
        }
        MenubarToken::TimeDayTime => {
            let t = Local::now().format("%a %H:%M").to_string();
            c.draw_text(&t, x + 2.0, y + 6.4, 12.2, true, text_col);
        }
        MenubarToken::TimeDateTime => {
            let t = Local::now().format("%b %e %H:%M").to_string();
            c.draw_text(&t, x + 2.0, y + 6.4, 12.0, true, text_col);
        }

        MenubarToken::Spacer => {
            // Invisible breathing room spacer in the menu bar
        }
    }
}

/// Composes any ordered list of `MenubarToken`s into a crisp 22pt Retina menu bar `OwnedCgImage`.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn render_token_bar(
    tokens: &[MenubarToken],
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    cfg: &AppConfig,
    pal: &ThemePalette,
    text_col: Rgba,
) -> Option<OwnedCgImage> {
    if tokens.is_empty() {
        return None;
    }
    let gap = 5.0;
    let total_w: f64 = 4.0
        + tokens
            .iter()
            .map(|&t| token_width(t, snap, cfg))
            .sum::<f64>()
        + (tokens.len().saturating_sub(1) as f64) * gap
        + 4.0;
    let c = Canvas::new(total_w.max(18.0), 22.0, 2.0)?;
    let mut x = 4.0;
    for &t in tokens {
        draw_token(&c, x, 0.0, t, snap, hist, cfg, pal, text_col);
        x += token_width(t, snap, cfg) + gap;
    }
    c.finish()
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use crate::theme::ThemeId;
    use ostat_core::TelemetryCollector;

    #[test]
    fn all_catalog_tokens_render_cleanly() {
        let mut collector = TelemetryCollector::new(10);
        let snap = collector.sample();
        let cfg = AppConfig::default();
        let pal = ThemeId::LiquidGlassDark.palette();
        let text_col = Rgba(1.0, 1.0, 1.0, 1.0);

        for mod_id in [
            "cpu", "memory", "disks", "network", "sensors", "battery", "clock", "weather",
            "astronomy", "combined",
        ] {
            let defaults = default_tokens_for(mod_id);
            assert!(!defaults.is_empty(), "{mod_id} default tokens empty");
            let img = render_token_bar(&defaults, &snap, &collector.history, &cfg, &pal, text_col);
            assert!(img.is_some(), "{mod_id} default bar failed to render");

            for &(_sec, toks) in catalog_for_module(mod_id) {
                for &t in toks {
                    let single = render_token_bar(&[t], &snap, &collector.history, &cfg, &pal, text_col);
                    assert!(single.is_some(), "token {:?} failed to render", t);
                }
            }
        }
    }
}
