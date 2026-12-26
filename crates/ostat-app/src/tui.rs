//! Pure-Rust, zero-dependency 24-bit TrueColor Unicode Braille terminal UI (`btop`-style)
//! for OStatMenus. Runs natively on macOS, Linux, Windows Terminal, and over SSH.

use std::io::{self, Write};
use std::thread;
use std::time::{Duration, Instant};

use ostat_core::format::{format_bytes as fmt_bytes, format_rate as fmt_rate, format_uptime as fmt_uptime};
use ostat_core::{TelemetryCollector, TelemetryHistory, TelemetrySnapshot};
use ostat_history::{HistoryRange, HistoryStore};

use crate::config::AppConfig;
use crate::theme::{Rgba, ThemeId};

fn fmt_temp(c: f64, fahrenheit: bool) -> String {
    if fahrenheit {
        format!("{:.0}°F", c * 9.0 / 5.0 + 32.0)
    } else {
        format!("{:.0}°C", c)
    }
}

// ---------------------------------------------------------------------------
// 24-bit TrueColor + Double-Buffered Cell Grid + 2x4 Unicode Braille Engine
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    fn from_rgba(c: Rgba) -> Self {
        Self(
            (c.0.clamp(0.0, 1.0) * 255.0) as u8,
            (c.1.clamp(0.0, 1.0) * 255.0) as u8,
            (c.2.clamp(0.0, 1.0) * 255.0) as u8,
        )
    }
    fn blend(self, other: Self, t: f64) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self(
            (self.0 as f64 + (other.0 as f64 - self.0 as f64) * t) as u8,
            (self.1 as f64 + (other.1 as f64 - self.1 as f64) * t) as u8,
            (self.2 as f64 + (other.2 as f64 - self.2 as f64) * t) as u8,
        )
    }
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
struct TuiPalette {
    bg: Rgb,
    panel_bg: Rgb,
    border: Rgb,
    border_hi: Rgb,
    text: Rgb,
    subtext: Rgb,
    muted: Rgb,
    accent: Rgb,
    user: Rgb,
    sys: Rgb,
    good: Rgb,
    warn: Rgb,
    crit: Rgb,
    gold: Rgb,
    sel_bg: Rgb,
}

impl TuiPalette {
    fn from_theme(id: ThemeId) -> Self {
        let p = id.palette();
        match id {
            ThemeId::LiquidGlassLight => Self {
                bg: Rgb(232, 239, 250),
                panel_bg: Rgb(245, 248, 255),
                border: Rgb(175, 192, 222),
                border_hi: Rgb::from_rgba(p.accent),
                text: Rgb(20, 26, 42),
                subtext: Rgb(76, 90, 118),
                muted: Rgb(120, 134, 160),
                accent: Rgb::from_rgba(p.accent),
                user: Rgb::from_rgba(p.cpu_user),
                sys: Rgb::from_rgba(p.cpu_sys),
                good: Rgb::from_rgba(p.good),
                warn: Rgb::from_rgba(p.warn),
                crit: Rgb::from_rgba(p.crit),
                gold: Rgb(218, 134, 18),
                sel_bg: Rgb(214, 228, 252),
            },
            ThemeId::MidnightOled => Self {
                bg: Rgb(4, 5, 10),
                panel_bg: Rgb(10, 13, 21),
                border: Rgb(40, 56, 74),
                border_hi: Rgb::from_rgba(p.accent),
                text: Rgb(246, 250, 255),
                subtext: Rgb(164, 178, 198),
                muted: Rgb(94, 108, 128),
                accent: Rgb::from_rgba(p.accent),
                user: Rgb::from_rgba(p.cpu_user),
                sys: Rgb::from_rgba(p.cpu_sys),
                good: Rgb::from_rgba(p.good),
                warn: Rgb::from_rgba(p.warn),
                crit: Rgb::from_rgba(p.crit),
                gold: Rgb(245, 204, 72),
                sel_bg: Rgb(20, 42, 54),
            },
            ThemeId::NordFrost => Self {
                bg: Rgb(28, 34, 46),
                panel_bg: Rgb(36, 43, 58),
                border: Rgb(76, 92, 116),
                border_hi: Rgb(136, 192, 208),
                text: Rgb(236, 239, 244),
                subtext: Rgb(186, 198, 216),
                muted: Rgb(114, 130, 154),
                accent: Rgb(136, 192, 208),
                user: Rgb(129, 161, 193),
                sys: Rgb(191, 97, 106),
                good: Rgb(163, 190, 140),
                warn: Rgb(235, 203, 139),
                crit: Rgb(191, 97, 106),
                gold: Rgb(235, 203, 139),
                sel_bg: Rgb(56, 70, 92),
            },
            ThemeId::SunsetGlass => Self {
                bg: Rgb(24, 13, 26),
                panel_bg: Rgb(36, 19, 38),
                border: Rgb(96, 56, 86),
                border_hi: Rgb(250, 143, 92),
                text: Rgb(255, 246, 240),
                subtext: Rgb(218, 180, 196),
                muted: Rgb(138, 100, 122),
                accent: Rgb(250, 143, 92),
                user: Rgb(250, 143, 92),
                sys: Rgb(245, 92, 148),
                good: Rgb(92, 218, 156),
                warn: Rgb(250, 198, 76),
                crit: Rgb(248, 86, 110),
                gold: Rgb(250, 198, 76),
                sel_bg: Rgb(72, 34, 62),
            },
            ThemeId::LiquidGlassDark => Self {
                bg: Rgb(12, 16, 29),
                panel_bg: Rgb(18, 24, 42),
                border: Rgb(52, 68, 106),
                border_hi: Rgb(98, 142, 255),
                text: Rgb(244, 248, 255),
                subtext: Rgb(172, 188, 218),
                muted: Rgb(102, 120, 162),
                accent: Rgb(98, 142, 255),
                user: Rgb(86, 139, 255),
                sys: Rgb(242, 92, 147),
                good: Rgb(71, 214, 163),
                warn: Rgb(246, 198, 68),
                crit: Rgb(246, 86, 112),
                gold: Rgb(246, 202, 74),
                sel_bg: Rgb(34, 48, 84),
            },
        }
    }
}

#[derive(Clone, Copy)]
struct Cell {
    ch: char,
    fg: Rgb,
    bg: Rgb,
    bold: bool,
}

struct Grid {
    w: usize,
    h: usize,
    cells: Vec<Cell>,
}

impl Grid {
    fn new(w: usize, h: usize, fg: Rgb, bg: Rgb) -> Self {
        Self {
            w,
            h,
            cells: vec![
                Cell {
                    ch: ' ',
                    fg,
                    bg,
                    bold: false,
                };
                w * h
            ],
        }
    }

    fn set(&mut self, x: usize, y: usize, ch: char, fg: Rgb, bg: Rgb, bold: bool) {
        if x < self.w && y < self.h {
            self.cells[y * self.w + x] = Cell { ch, fg, bg, bold };
        }
    }

    fn fill_rect(&mut self, x: usize, y: usize, w: usize, h: usize, bg: Rgb) {
        for row in y..(y + h).min(self.h) {
            for col in x..(x + w).min(self.w) {
                let idx = row * self.w + col;
                self.cells[idx].ch = ' ';
                self.cells[idx].bg = bg;
                self.cells[idx].bold = false;
            }
        }
    }

    fn put_str(&mut self, x: usize, y: usize, s: &str, fg: Rgb, bg: Rgb, bold: bool, max_w: usize) {
        if y >= self.h || x >= self.w || max_w == 0 {
            return;
        }
        for (i, ch) in s.chars().take(max_w).enumerate() {
            let cx = x + i;
            if cx >= self.w {
                break;
            }
            self.cells[y * self.w + cx] = Cell { ch, fg, bg, bold };
        }
    }

    fn put_str_right(&mut self, x_right: usize, y: usize, s: &str, fg: Rgb, bg: Rgb, bold: bool) {
        let len = s.chars().count();
        if len <= x_right {
            self.put_str(x_right - len, y, s, fg, bg, bold, len);
        }
    }

    fn draw_box(
        &mut self,
        x: usize,
        y: usize,
        w: usize,
        h: usize,
        title: &str,
        right_label: &str,
        pal: &TuiPalette,
    ) {
        if w < 4 || h < 3 {
            return;
        }
        self.fill_rect(x, y, w, h, pal.panel_bg);
        let x2 = x + w - 1;
        let y2 = y + h - 1;
        self.set(x, y, '╭', pal.border, pal.panel_bg, false);
        self.set(x2, y, '╮', pal.border, pal.panel_bg, false);
        self.set(x, y2, '╰', pal.border, pal.panel_bg, false);
        self.set(x2, y2, '╯', pal.border, pal.panel_bg, false);
        for cx in (x + 1)..x2 {
            self.set(cx, y, '─', pal.border, pal.panel_bg, false);
            self.set(cx, y2, '─', pal.border, pal.panel_bg, false);
        }
        for cy in (y + 1)..y2 {
            self.set(x, cy, '│', pal.border, pal.panel_bg, false);
            self.set(x2, cy, '│', pal.border, pal.panel_bg, false);
        }
        if !title.is_empty() && w > 8 {
            let badge = format!(" {title} ");
            self.put_str(x + 2, y, &badge, pal.accent, pal.panel_bg, true, w - 4);
        }
        if !right_label.is_empty() && w > 16 {
            let badge = format!(" {right_label} ");
            let blen = badge.chars().count();
            if blen + 4 < w {
                self.put_str(x2 - blen - 1, y, &badge, pal.text, pal.panel_bg, true, blen);
            }
        }
    }

    fn draw_bar(
        &mut self,
        x: usize,
        y: usize,
        w: usize,
        frac: f64,
        fg_low: Rgb,
        fg_high: Rgb,
        track: Rgb,
        bg: Rgb,
    ) {
        if w == 0 {
            return;
        }
        let filled = (frac.clamp(0.0, 1.0) * w as f64).round() as usize;
        for i in 0..w {
            if i < filled {
                let t = i as f64 / w.max(1) as f64;
                self.set(x + i, y, '█', fg_low.blend(fg_high, t), bg, false);
            } else {
                self.set(x + i, y, '░', track, bg, false);
            }
        }
    }

    /// 2x4 sub-pixel Unicode Braille stacked chart (User lower + System upper, btop style!)
    fn draw_braille_stacked(
        &mut self,
        x: usize,
        y: usize,
        w: usize,
        h: usize,
        series: &[(f64, f64)],
        pal: &TuiPalette,
    ) {
        if w == 0 || h == 0 {
            return;
        }
        const DOTS: [[u8; 4]; 2] = [
            [0x01, 0x02, 0x04, 0x40], // left sub-col rows 0..3
            [0x08, 0x10, 0x20, 0x80], // right sub-col rows 0..3
        ];
        let sub_w = w * 2;
        let sub_h = h * 4;
        let n = series.len();
        let start = n.saturating_sub(sub_w);
        let slice = &series[start..];
        let pad_left = sub_w.saturating_sub(slice.len());

        for cy in 0..h {
            for cx in 0..w {
                let mut mask: u8 = 0;
                let mut sys_hits = 0u32;
                let mut user_hits = 0u32;
                for sx in 0..2 {
                    let gx = cx * 2 + sx;
                    let (u, s) = if gx >= pad_left {
                        slice[gx - pad_left]
                    } else {
                        (0.0, 0.0)
                    };
                    let u_px = ((u.clamp(0.0, 100.0) / 100.0) * sub_h as f64).round() as usize;
                    let tot_px =
                        (((u + s).clamp(0.0, 100.0) / 100.0) * sub_h as f64).round() as usize;
                    for sy in 0..4 {
                        let gy_from_bottom = sub_h - 1 - (cy * 4 + sy);
                        if gy_from_bottom < tot_px {
                            mask |= DOTS[sx][sy];
                            if gy_from_bottom >= u_px {
                                sys_hits += 1;
                            } else {
                                user_hits += 1;
                            }
                        }
                    }
                }
                if mask != 0 {
                    let ch = char::from_u32(0x2800 + mask as u32).unwrap_or('⣿');
                    let color = if sys_hits > user_hits {
                        pal.sys
                    } else if sys_hits > 0 {
                        pal.user.blend(pal.sys, 0.5)
                    } else {
                        pal.user
                    };
                    self.set(x + cx, y + cy, ch, color, pal.panel_bg, false);
                } else {
                    self.set(x + cx, y + cy, ' ', pal.muted, pal.panel_bg, false);
                }
            }
        }
    }

    /// 2x4 sub-pixel Unicode Braille centered mirrored chart (Down top + Up bottom)
    fn draw_braille_mirrored(
        &mut self,
        x: usize,
        y: usize,
        w: usize,
        h: usize,
        series: &[(f64, f64)],
        top_col: Rgb,
        bot_col: Rgb,
        pal: &TuiPalette,
    ) {
        if w == 0 || h < 2 {
            return;
        }
        const DOTS: [[u8; 4]; 2] = [
            [0x01, 0x02, 0x04, 0x40],
            [0x08, 0x10, 0x20, 0x80],
        ];
        let sub_w = w * 2;
        let half_h = h / 2;
        let sub_half = half_h * 4;
        let n = series.len();
        let start = n.saturating_sub(sub_w);
        let slice = &series[start..];
        let pad_left = sub_w.saturating_sub(slice.len());
        let peak = slice
            .iter()
            .fold(1024.0f64, |acc, &(a, b)| acc.max(a).max(b));

        // Top half (Download grows upward from mid)
        for cy in 0..half_h {
            for cx in 0..w {
                let mut mask = 0u8;
                for sx in 0..2 {
                    let gx = cx * 2 + sx;
                    let val = if gx >= pad_left {
                        slice[gx - pad_left].0
                    } else {
                        0.0
                    };
                    let px = ((val / peak).clamp(0.0, 1.0) * sub_half as f64).round() as usize;
                    for sy in 0..4 {
                        let from_mid = sub_half - 1 - (cy * 4 + sy);
                        if from_mid < px {
                            mask |= DOTS[sx][sy];
                        }
                    }
                }
                if mask != 0 {
                    let ch = char::from_u32(0x2800 + mask as u32).unwrap_or('⣿');
                    self.set(x + cx, y + cy, ch, top_col, pal.panel_bg, false);
                } else if cy == half_h - 1 {
                    self.set(x + cx, y + cy, '┈', pal.border, pal.panel_bg, false);
                }
            }
        }
        // Bottom half (Upload grows downward from mid)
        for cy in 0..(h - half_h) {
            for cx in 0..w {
                let mut mask = 0u8;
                for sx in 0..2 {
                    let gx = cx * 2 + sx;
                    let val = if gx >= pad_left {
                        slice[gx - pad_left].1
                    } else {
                        0.0
                    };
                    let px = ((val / peak).clamp(0.0, 1.0) * sub_half as f64).round() as usize;
                    for sy in 0..4 {
                        let from_mid = cy * 4 + sy;
                        if from_mid < px {
                            mask |= DOTS[sx][sy];
                        }
                    }
                }
                if mask != 0 {
                    let ch = char::from_u32(0x2800 + mask as u32).unwrap_or('⣿');
                    self.set(x + cx, y + half_h + cy, ch, bot_col, pal.panel_bg, false);
                }
            }
        }
    }

    fn to_ansi(&self) -> String {
        let mut out = String::with_capacity(self.w * self.h * 20);
        out.push_str("\x1b[H");
        let mut cur_fg = Rgb(255, 255, 255);
        let mut cur_bg = Rgb(0, 0, 0);
        let mut cur_bold = false;
        let mut first = true;
        for row in 0..self.h {
            if row > 0 {
                out.push_str("\r\n");
            }
            for col in 0..self.w {
                let c = self.cells[row * self.w + col];
                if first || c.bold != cur_bold {
                    out.push_str(if c.bold { "\x1b[1m" } else { "\x1b[22m" });
                    cur_bold = c.bold;
                }
                if first || c.fg != cur_fg {
                    use std::fmt::Write as _;
                    let _ = write!(out, "\x1b[38;2;{};{};{}m", c.fg.0, c.fg.1, c.fg.2);
                    cur_fg = c.fg;
                }
                if first || c.bg != cur_bg {
                    use std::fmt::Write as _;
                    let _ = write!(out, "\x1b[48;2;{};{};{}m", c.bg.0, c.bg.1, c.bg.2);
                    cur_bg = c.bg;
                }
                first = false;
                out.push(c.ch);
            }
        }
        out.push_str("\x1b[0m");
        out
    }
}

// ---------------------------------------------------------------------------
// State & Dashboard Renderer
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProcSort {
    Cpu,
    Mem,
    Disk,
    Energy,
}

impl ProcSort {
    fn next(self) -> Self {
        match self {
            ProcSort::Cpu => ProcSort::Mem,
            ProcSort::Mem => ProcSort::Disk,
            ProcSort::Disk => ProcSort::Energy,
            ProcSort::Energy => ProcSort::Cpu,
        }
    }
    fn label(self) -> &'static str {
        match self {
            ProcSort::Cpu => "CPU",
            ProcSort::Mem => "SIZE",
            ProcSort::Disk => "DISK",
            ProcSort::Energy => "ENERGY",
        }
    }
}

fn fmt_cpu_time(secs: f64) -> String {
    if secs >= 3600.0 {
        let h = (secs / 3600.0).floor() as u64;
        let m = ((secs % 3600.0) / 60.0).floor() as u64;
        format!("{h}h{m:02}m")
    } else if secs >= 60.0 {
        let m = (secs / 60.0).floor() as u64;
        let s = (secs % 60.0).floor() as u64;
        format!("{m}m{s:02}s")
    } else {
        format!("{secs:.1}s")
    }
}

struct TuiState {
    theme_idx: usize,
    range: HistoryRange,
    sort: ProcSort,
    fahrenheit: bool,
    paused: bool,
    selected_proc: usize,
    show_insights: bool,
    triage_data: Option<ostat_core::triage::FirstFiveMinutesReport>,
    show_disk_bench: bool,
    disk_bench_mode: usize, // 0=Seq 1M, 1=Rand 4K, 2=Mixed 70/30
    disk_bench_vol_idx: usize,
    disk_bench_data: Option<ostat_core::disk_bench::DiskBenchResult>,
    show_inspector: bool,
    inspector_mode: usize, // 0 = Open Ports, 1 = File Locks
    inspector_data: Option<ostat_core::inspector::InspectorSnapshot>,
    show_spacemap: bool,
    spacemap_data: Option<ostat_core::storage_map::SpaceMapSnapshot>,
    show_net_analyzer: bool,
    net_info_data: Option<ostat_core::net_analyzer::NetworkAnalyzerInfo>,
    net_sub_mode: usize, // 0=Traffic Hosts Sankey (Default), 1=LAN, 2=Bonjour, 3=UPnP, 4=Ping/DNS, 5=Ports(65K), 6=Route+GeoIP, 7=IPCalc, 8=Speed
    traffic_host_flows: Vec<ostat_core::inspector::SankeyFlow>,
    ping_proto_idx: usize, // 0=ICMP, 1=TCP, 2=UDP
    lan_scan_data: Option<ostat_core::net_analyzer::LanScanResult>,
    bonjour_data: Option<ostat_core::net_analyzer::BonjourScanResult>,
    upnp_data: Option<ostat_core::net_analyzer::UpnpScanResult>,
    ping_data: Option<ostat_core::net_analyzer::PingToolResult>,
    dns_data: Option<ostat_core::net_analyzer::DnsLookupResult>,
    port_scan_data: Option<ostat_core::net_analyzer::PortScanResult>,
    route_data: Option<ostat_core::net_analyzer::TracerouteResult>,
    public_ip_geo: Option<ostat_core::net_analyzer::IpGeoInfo>,
    ipcalc_data: Option<ostat_core::net_analyzer::IpCalcResult>,
    speed_data: Option<ostat_core::net_analyzer::SpeedTestResult>,
    iperf3_data: Option<ostat_core::iperf3::Iperf3Result>,
    iperf3_server_on: bool,
    inspect_proc: bool,
    filtering: bool,
    filter: String,
}

fn render_frame(
    w: usize,
    h: usize,
    snap: &TelemetrySnapshot,
    hist: &TelemetryHistory,
    db: Option<&HistoryStore>,
    st: &TuiState,
) -> Grid {
    let theme = ThemeId::ALL[st.theme_idx % ThemeId::ALL.len()];
    let pal = TuiPalette::from_theme(theme);
    let mut g = Grid::new(w, h, pal.text, pal.bg);

    // -----------------------------------------------------------------------
    // Row 0: Top Liquid Glass Status Strip
    // -----------------------------------------------------------------------
    g.fill_rect(0, 0, w, 1, pal.panel_bg);
    let now_str = chrono::Local::now().format("%H:%M:%S").to_string();
    let range_lbl = match st.range {
        HistoryRange::Live => "Live",
        HistoryRange::OneHour => "1h",
        HistoryRange::TwentyFourHours => "24h",
        HistoryRange::SevenDays => "7d",
        HistoryRange::ThirtyDays => "30d",
    };
    let bat_top = if snap.battery.present {
        format!("BAT {:.0}%", snap.battery.percentage)
    } else {
        "PWR AC".to_string()
    };
    let ins = &snap.insights;
    let health_badge = format!("♥ {} {}", ins.health_score, ins.grade);
    let vpn_top = if snap.network.vpn.active {
        format!("  🔒VPN:{}", snap.network.vpn.interface.as_deref().unwrap_or("ON"))
    } else {
        String::new()
    };
    let left_hdr = format!(
        " ◆ OpenStatMenus  ·  {}  ·  {}  ·  CPU {:>3.0}%  MEM {:>3.0}%  NET ↓{} ↑{}{}  {}{}",
        snap.cpu.brand,
        health_badge,
        snap.cpu.total_pct,
        snap.memory.used_pct,
        fmt_rate(snap.network.total_rx_bytes_per_sec),
        fmt_rate(snap.network.total_tx_bytes_per_sec),
        vpn_top,
        bat_top,
        if snap.weather.available {
            format!("  {} {}", snap.weather.location_name, fmt_temp(snap.weather.temp_c, st.fahrenheit))
        } else {
            String::new()
        }
    );
    let right_hdr = format!(
        "[{}] [{}]{} {} ",
        theme.name(),
        range_lbl,
        if st.paused { " [PAUSED]" } else { "" },
        now_str
    );
    let max_left = w.saturating_sub(right_hdr.chars().count() + 2);
    g.put_str(0, 0, &left_hdr, pal.text, pal.panel_bg, true, max_left);
    g.put_str_right(w, 0, &right_hdr, pal.accent, pal.panel_bg, true);

    if h < 16 || w < 60 {
        g.put_str(2, 2, "Resize terminal to >= 60x16 for full btop layout", pal.warn, pal.bg, true, w.saturating_sub(4));
        return g;
    }

    // Dynamic vertical layout: CPU top (~33%), Mid split Memory/Disk + Net/Sensors (~34%), Processes bottom (~33%)
    let avail_h = h.saturating_sub(2); // row 0 header + row h-1 footer
    let cpu_h = (avail_h * 34 / 100).clamp(8, 14);
    let mid_h = (avail_h * 34 / 100).clamp(8, 14);
    let proc_y = 1 + cpu_h + mid_h;
    let proc_h = avail_h.saturating_sub(cpu_h + mid_h).max(5);

    // -----------------------------------------------------------------------
    // 1. CPU & GPU Box (Full Width)
    // -----------------------------------------------------------------------
    let cpu_temp_str = snap
        .sensors
        .cpu_temp_c
        .map(|c| format!(" · {}", fmt_temp(c, st.fahrenheit)))
        .unwrap_or_default();
    let freq_str = snap
        .cpu
        .frequency_mhz
        .map(|m| format!(" · {:.2}GHz", m / 1000.0))
        .unwrap_or_default();
    let cpu_right = format!(
        "{:.1}% (U {:.1}% · S {:.1}%){}{} · Load {:.2} {:.2} {:.2} · Up {} · {}p/{}t",
        snap.cpu.total_pct,
        snap.cpu.user_pct,
        snap.cpu.system_pct,
        cpu_temp_str,
        freq_str,
        snap.cpu.load_1m,
        snap.cpu.load_5m,
        snap.cpu.load_15m,
        fmt_uptime(snap.cpu.uptime_secs),
        snap.processes.total_processes,
        snap.processes.total_threads
    );
    g.draw_box(0, 1, w, cpu_h, "1 CPU & GPU", &cpu_right, &pal);

    let inner_w = w.saturating_sub(2);
    let graph_w = (inner_w * 62 / 100).max(20);
    let core_x = 1 + graph_w + 1;
    let core_w = w.saturating_sub(core_x + 1);

    // Vertical divider inside CPU box
    for cy in 2..(1 + cpu_h - 1) {
        g.set(1 + graph_w, cy, '│', pal.border, pal.panel_bg, false);
    }

    // Query SQLite range or live ring (seeded with recent SQLite history if live ring is still filling)
    let cpu_series: Vec<(f64, f64)> = if st.range == HistoryRange::Live {
        let mut live: Vec<(f64, f64)> = hist.cpu.iter().copied().collect();
        let want = graph_w * 2;
        if live.len() < want {
            if let Some(store) = db {
                let now_unix = chrono::Utc::now().timestamp();
                let past = store.query_cpu_series(HistoryRange::OneHour, now_unix, (want - live.len()) as i64);
                if !past.is_empty() {
                    let mut combined = past;
                    combined.extend(live);
                    live = combined;
                }
            }
        }
        live
    } else if let Some(store) = db {
        let now_unix = chrono::Utc::now().timestamp();
        let q = store.query_cpu_series(st.range, now_unix, (graph_w * 2) as i64);
        if q.is_empty() {
            hist.cpu.iter().copied().collect()
        } else {
            q
        }
    } else {
        hist.cpu.iter().copied().collect()
    };

    let gh = cpu_h.saturating_sub(3);
    g.draw_braille_stacked(1, 2, graph_w, gh, &cpu_series, &pal);
    let legend_y = 1 + cpu_h - 2;
    g.put_str(
        2,
        legend_y,
        &format!("● User {:>4.1}%", snap.cpu.user_pct),
        pal.user,
        pal.panel_bg,
        true,
        16,
    );
    g.put_str(
        18,
        legend_y,
        &format!("● Sys {:>4.1}%", snap.cpu.system_pct),
        pal.sys,
        pal.panel_bg,
        true,
        16,
    );
    g.put_str(
        34,
        legend_y,
        &format!("● Idle {:>4.1}%", snap.cpu.idle_pct),
        pal.muted,
        pal.panel_bg,
        false,
        16,
    );

    // Right column of CPU box: Per-Core Bars + GPU summary
    let max_core_rows = cpu_h.saturating_sub(4);
    let cols = if core_w >= 38 && snap.cpu.cores.len() > max_core_rows {
        2
    } else {
        1
    };
    let col_w = core_w / cols;
    for (idx, core) in snap.cpu.cores.iter().take(max_core_rows * cols).enumerate() {
        let r = idx % max_core_rows.max(1);
        let c = idx / max_core_rows.max(1);
        let rx = core_x + 1 + c * col_w;
        let ry = 2 + r;
        let prefix = if core.is_efficiency {
            format!("E{:02}", core.index)
        } else {
            format!("P{:02}", core.index)
        };
        let col = if core.is_efficiency { pal.user } else { pal.sys };
        g.put_str(rx, ry, &prefix, col, pal.panel_bg, true, 4);
        let pct_s = format!("{:>3.0}%", core.total_pct);
        let bar_w = col_w.saturating_sub(11);
        if bar_w >= 4 {
            g.draw_bar(rx + 4, ry, bar_w, core.total_pct / 100.0, col, pal.warn, pal.border, pal.panel_bg);
            g.put_str(rx + 5 + bar_w, ry, &pct_s, pal.text, pal.panel_bg, false, 4);
        }
    }
    if let Some(gpu) = snap.gpu.devices.first() {
        let gy = 1 + cpu_h - 2;
        let vram_pct = if gpu.alloc_memory_bytes > 0 {
            gpu.in_use_memory_bytes as f64 / gpu.alloc_memory_bytes as f64 * 100.0
        } else {
            0.0
        };
        let gtxt = format!(
            "GPU {} {:>3.0}% · VRAM {:>3.0}%",
            gpu.name, gpu.device_utilization_pct, vram_pct
        );
        g.put_str(core_x + 1, gy, &gtxt, pal.accent, pal.panel_bg, true, core_w.saturating_sub(2));
    }

    // -----------------------------------------------------------------------
    // 2. Middle Left: MEMORY & DISKS
    // -----------------------------------------------------------------------
    let mid_y = 1 + cpu_h;
    let left_w = w / 2;
    let right_x = left_w;
    let right_w = w - left_w;

    let mem_right = format!(
        "{} / {} ({:.0}%)",
        fmt_bytes(snap.memory.used_bytes),
        fmt_bytes(snap.memory.total_bytes),
        snap.memory.used_pct
    );
    g.draw_box(0, mid_y, left_w, mid_h, "2 MEMORY & DISKS", &mem_right, &pal);

    let mw = left_w.saturating_sub(4);
    let tot_m = snap.memory.total_bytes.max(1) as f64;
    let app_w = ((snap.memory.app_bytes as f64 / tot_m) * mw as f64).round() as usize;
    let wir_w = ((snap.memory.wired_bytes as f64 / tot_m) * mw as f64).round() as usize;
    let cmp_w = ((snap.memory.compressed_bytes as f64 / tot_m) * mw as f64).round() as usize;
    let cch_w = ((snap.memory.cached_files_bytes as f64 / tot_m) * mw as f64).round() as usize;
    for i in 0..mw {
        let (ch, col) = if i < app_w {
            ('█', pal.user)
        } else if i < app_w + wir_w {
            ('█', pal.sys)
        } else if i < app_w + wir_w + cmp_w {
            ('█', pal.gold)
        } else if i < app_w + wir_w + cmp_w + cch_w {
            ('█', pal.good)
        } else {
            ('░', pal.border)
        };
        g.set(2 + i, mid_y + 1, ch, col, pal.panel_bg, false);
    }

    let m_leg = format!(
        "App {}  Wired {}  Comp {}  Swap {}",
        fmt_bytes(snap.memory.app_bytes),
        fmt_bytes(snap.memory.wired_bytes),
        fmt_bytes(snap.memory.compressed_bytes),
        fmt_bytes(snap.memory.swap_used_bytes)
    );
    g.put_str(2, mid_y + 2, &m_leg, pal.subtext, pal.panel_bg, false, mw);

    // Volumes + Disk R/W
    let mut row = mid_y + 4;
    for vol in snap.disks.volumes.iter().take(mid_h.saturating_sub(6)) {
        if row >= mid_y + mid_h - 2 {
            break;
        }
        let vname: String = vol.name.chars().take(12).collect();
        let vbar_w = mw.saturating_sub(34).max(6);
        g.put_str(2, row, &format!("{:<12}", vname), pal.text, pal.panel_bg, true, 12);
        g.draw_bar(15, row, vbar_w, vol.used_pct / 100.0, pal.good, pal.warn, pal.border, pal.panel_bg);
        let vstat = format!(" {:>3.0}% ({} free)", vol.used_pct, fmt_bytes(vol.free_bytes));
        g.put_str(15 + vbar_w, row, &vstat, pal.subtext, pal.panel_bg, false, mw.saturating_sub(13 + vbar_w));
        row += 1;
    }
    let max_lat = snap
        .disks
        .activity
        .read_latency_ms
        .max(snap.disks.activity.write_latency_ms);
    let lat_part = if max_lat > 0.05 {
        format!(" · {:.1}ms", max_lat)
    } else {
        String::new()
    };
    let smart_part = snap
        .disks
        .smart_drives
        .first()
        .and_then(|d| {
            d.health_pct
                .map(|hp| format!(" · SMART {hp:.0}%"))
                .or_else(|| Some(format!(" · {}", d.status)))
        })
        .unwrap_or_default();
    let disk_io = format!(
        "Disk I/O  R {}  W {}  (IOPS R:{:.0} W:{:.0}{}{})",
        fmt_rate(snap.disks.activity.read_bytes_per_sec),
        fmt_rate(snap.disks.activity.write_bytes_per_sec),
        snap.disks.activity.read_iops,
        snap.disks.activity.write_iops,
        lat_part,
        smart_part
    );
    g.put_str(2, mid_y + mid_h - 2, &disk_io, pal.accent, pal.panel_bg, false, mw);

    // -----------------------------------------------------------------------
    // 3. Middle Right: NETWORK, SENSORS & POWER
    // -----------------------------------------------------------------------
    let net_right = format!(
        "↓{}  ↑{}",
        fmt_rate(snap.network.total_rx_bytes_per_sec),
        fmt_rate(snap.network.total_tx_bytes_per_sec)
    );
    g.draw_box(right_x, mid_y, right_w, mid_h, "3 NETWORK · SENSORS · POWER", &net_right, &pal);

    let nw = right_w.saturating_sub(4);
    let wave_h = mid_h.saturating_sub(6).clamp(2, 6);
    let net_series: Vec<(f64, f64)> = {
        let mut live: Vec<(f64, f64)> = hist.network.iter().copied().collect();
        let want = nw * 2;
        if live.len() < want {
            if let Some(store) = db {
                let now_unix = chrono::Utc::now().timestamp();
                let past = store.query_network_series(HistoryRange::OneHour, now_unix, (want - live.len()) as i64);
                if !past.is_empty() {
                    let mut combined = past;
                    combined.extend(live);
                    live = combined;
                }
            }
        }
        live
    };
    g.draw_braille_mirrored(right_x + 2, mid_y + 1, nw, wave_h, &net_series, pal.user, pal.sys, &pal);

    let mut ny = mid_y + 1 + wave_h;
    if ny < mid_y + mid_h - 1 {
        let iface = snap
            .network
            .primary_interface
            .as_deref()
            .unwrap_or("net");
        let ip = snap
            .network
            .interfaces
            .iter()
            .find(|i| i.ipv4.is_some())
            .and_then(|i| i.ipv4.as_deref())
            .unwrap_or("--");
        let ping_s = match (snap.network.ping.latency_ms, snap.network.ping.jitter_ms) {
            (Some(ms), Some(j)) if j >= 0.1 => format!("{ms:.1}ms ±{j:.1}"),
            (Some(ms), _) => format!("{ms:.1}ms"),
            _ => "--".into(),
        };
        let sk = &snap.network.sockets;
        let sock_s = if sk.tcp_established > 0 || sk.tcp_listen > 0 {
            format!("  TCP {}/{}  UDP {}", sk.tcp_established, sk.tcp_listen, sk.udp_sockets)
        } else {
            String::new()
        };
        g.put_str(
            right_x + 2,
            ny,
            &format!("Iface {iface}  IP {ip}  Ping {ping_s}{sock_s}"),
            pal.subtext,
            pal.panel_bg,
            false,
            nw,
        );
        ny += 1;
    }
    if ny < mid_y + mid_h - 1 {
        let fan_s = snap
            .sensors
            .fans
            .first()
            .map(|f| format!("Fan {} RPM", f.actual_rpm as u32))
            .unwrap_or_else(|| "Fan Silent".into());
        let pwr_s = snap
            .sensors
            .total_power_watts
            .map(|w| format!("{w:.1}W"))
            .unwrap_or_else(|| "--".into());
        let t_s = snap
            .sensors
            .cpu_temp_c
            .map(|c| fmt_temp(c, st.fahrenheit))
            .unwrap_or_else(|| "--".into());
        g.put_str(
            right_x + 2,
            ny,
            &format!("Thermal {t_s}  ·  Power {pwr_s}  ·  {fan_s}"),
            pal.warn,
            pal.panel_bg,
            false,
            nw,
        );
        ny += 1;
    }
    if ny < mid_y + mid_h - 1 {
        let bat_s = if snap.battery.present {
            let hlth = snap
                .battery
                .health_pct
                .map(|h| format!(" H:{h:.0}%"))
                .unwrap_or_default();
            let cyc = snap
                .battery
                .cycle_count
                .map(|c| format!(" {c}c"))
                .unwrap_or_default();
            format!(
                "Bat {:.0}% ({}{hlth}{cyc})  ·  Moon: {}  ☀ {}/{}",
                snap.battery.percentage,
                if snap.battery.is_charging { "CHG" } else { "BAT" },
                snap.astronomy.moon_phase_name,
                snap.astronomy.sunrise.as_deref().unwrap_or("--"),
                snap.astronomy.sunset.as_deref().unwrap_or("--")
            )
        } else {
            format!(
                "Power: AC Desktop  ·  Moon: {}  ☀ {}/{}",
                snap.astronomy.moon_phase_name,
                snap.astronomy.sunrise.as_deref().unwrap_or("--"),
                snap.astronomy.sunset.as_deref().unwrap_or("--")
            )
        };
        g.put_str(right_x + 2, ny, &bat_s, pal.good, pal.panel_bg, false, nw);
    }

    // -----------------------------------------------------------------------
    // 4. Bottom Full-Width: PROCESSES (btop++ interactive filterable & inspectable table)
    // -----------------------------------------------------------------------
    let base_procs = match st.sort {
        ProcSort::Cpu => &snap.processes.top_cpu,
        ProcSort::Mem => &snap.processes.top_memory,
        ProcSort::Disk => &snap.processes.top_disk,
        ProcSort::Energy => &snap.processes.top_energy,
    };
    let needle = st.filter.to_lowercase();
    let procs: Vec<_> = base_procs
        .iter()
        .filter(|p| {
            needle.is_empty()
                || p.name.to_lowercase().contains(&needle)
                || p.user.to_lowercase().contains(&needle)
                || p.pid.to_string().contains(&needle)
        })
        .collect();
    let filter_tag = if st.filtering {
        format!("  Filter: /{}█", st.filter)
    } else if !st.filter.is_empty() {
        format!("  Filter: /{}", st.filter)
    } else {
        String::new()
    };
    let proc_right = format!(
        "Sort: {}  ({}/{} shown · {}t){}",
        st.sort.label(),
        procs.len(),
        snap.processes.total_processes,
        snap.processes.total_threads,
        filter_tag
    );
    g.draw_box(0, proc_y, w, proc_h, "4 ACTIVITY MONITOR · PROCESSES", &proc_right, &pal);

    let pw = w.saturating_sub(4);
    let wide = pw >= 96;
    let hdr = if wide {
        format!(
            "{:<7} {:<20} {:<9} {:<3} {:>4} {:>7} {:>10} {:>7} {:>10}  {}",
            "PID", "PROCESS", "USER", "ST", "THR", "CPU %", "SIZE", "TIME", "DISK I/O", "ACTIVITY"
        )
    } else {
        format!(
            "{:<7} {:<18} {:>4} {:>7} {:>10} {:>7} {:>10}",
            "PID", "PROCESS", "THR", "CPU %", "SIZE", "TIME", "DISK I/O"
        )
    };
    g.put_str(2, proc_y + 1, &hdr, pal.muted, pal.panel_bg, true, pw);

    let max_rows = proc_h.saturating_sub(3);
    for (idx, p) in procs.iter().take(max_rows).enumerate() {
        let ry = proc_y + 2 + idx;
        let selected = idx == st.selected_proc;
        let row_bg = if selected { pal.sel_bg } else { pal.panel_bg };
        if selected {
            g.fill_rect(1, ry, w.saturating_sub(2), 1, row_bg);
        }
        let disk_tot = p.disk_read_bytes_per_sec + p.disk_write_bytes_per_sec;
        let st_code = match p.state.as_str() {
            "Running" => "RUN",
            "Sleeping" => "SLP",
            "Waiting" => "WAI",
            "Zombie" => "ZOM",
            "Stopped" => "STP",
            _ => "ACT",
        };
        let time_s = fmt_cpu_time(p.cpu_time_secs);
        let (line, line_w) = if wide {
            let name: String = p.name.chars().take(19).collect();
            let user: String = if p.user.is_empty() { "sys".to_string() } else { p.user.chars().take(8).collect() };
            (
                format!(
                    "{:<7} {:<20} {:<9} {:<3} {:>4} {:>6.1}% {:>10} {:>7} {:>10}",
                    p.pid,
                    name,
                    user,
                    st_code,
                    p.threads,
                    p.cpu_pct,
                    fmt_bytes(p.memory_bytes),
                    time_s,
                    fmt_rate(disk_tot)
                ),
                85usize,
            )
        } else {
            let name: String = p.name.chars().take(17).collect();
            (
                format!(
                    "{:<7} {:<18} {:>4} {:>6.1}% {:>10} {:>7} {:>10}",
                    p.pid,
                    name,
                    p.threads,
                    p.cpu_pct,
                    fmt_bytes(p.memory_bytes),
                    time_s,
                    fmt_rate(disk_tot)
                ),
                69usize,
            )
        };
        let col = if p.cpu_pct >= 50.0 {
            pal.sys
        } else if selected {
            pal.text
        } else {
            pal.subtext
        };
        g.put_str(2, ry, &line, col, row_bg, selected, pw.min(line_w));
        if pw > line_w + 4 {
            let bar_w = (pw - (line_w + 3)).min(24);
            let frac = match st.sort {
                ProcSort::Cpu => (p.cpu_pct / 100.0).clamp(0.0, 1.0),
                ProcSort::Mem => (p.memory_bytes as f64 / snap.memory.total_bytes.max(1) as f64 * 4.0).clamp(0.0, 1.0),
                ProcSort::Disk => (disk_tot / 50_000_000.0).clamp(0.0, 1.0),
                ProcSort::Energy => ((p.cpu_pct + p.idle_wakeups_per_sec * 0.05) / 100.0).clamp(0.0, 1.0),
            };
            g.draw_bar(2 + line_w + 1, ry, bar_w, frac, pal.user, pal.sys, pal.border, row_bg);
        }
    }

    // Optional Interactive Insights & Netflix First-5-Minutes Triage Overlay (`i`)
    if st.show_insights && w >= 66 && h >= 18 {
        let ow = (w * 84 / 100).clamp(62, 110).min(w.saturating_sub(2));
        let oh = (h * 80 / 100).clamp(16, 26).min(h.saturating_sub(3));
        let ox = (w - ow) / 2;
        let oy = (h - oh) / 2;
        let (title, sub, score_val, summary_line) = if let Some(tr) = &st.triage_data {
            (
                "FIRST 5 MINUTES · NETFLIX 10-STEP PLAYBOOK",
                format!("{} {}/100 · [r] Re-run · [i/Esc] Close", tr.overall_status, tr.health_score),
                tr.health_score as usize,
                format!("Bottleneck: {}  —  {}", tr.primary_bottleneck, tr.summary),
            )
        } else {
            (
                "SYSTEM INSIGHTS & FIRST 5 MINUTES TRIAGE",
                format!("Score {}/100 · {} · [r] Run Playbook · [i] Close", ins.health_score, ins.grade),
                ins.health_score as usize,
                format!("Constraint: {}  —  {}", ins.bottleneck, ins.summary),
            )
        };
        g.draw_box(ox, oy, ow, oh, title, &sub, &pal);
        let score_col = if score_val >= 80 { pal.good } else if score_val >= 58 { pal.warn } else { pal.sys };
        g.put_str(ox + 2, oy + 1, &summary_line, score_col, pal.panel_bg, true, ow.saturating_sub(4));
        g.draw_bar(ox + 2, oy + 2, ow.saturating_sub(4), score_val as f64 / 100.0, score_col, pal.accent, pal.border, pal.panel_bg);
        if let Some(tr) = &st.triage_data {
            for (idx, chk) in tr.checks.iter().enumerate() {
                let ry = oy + 4 + idx;
                if ry >= oy + oh - 1 { break; }
                let col = match chk.status.as_str() {
                    "CRIT" => pal.sys,
                    "WARN" => pal.warn,
                    "LIMITED" => pal.muted,
                    _ => pal.good,
                };
                let line = format!("[{:>2}] [{:<7}] {:<17} {}", chk.step, chk.status, chk.command, chk.headline);
                g.put_str(ox + 2, ry, &line, col, pal.panel_bg, chk.status == "CRIT" || chk.status == "WARN", ow.saturating_sub(4));
            }
        } else {
            for (i, f) in ins.findings.iter().take(5).enumerate() {
                let fy = oy + 4 + i * 2;
                if fy + 1 >= oy + oh - 1 { break; }
                let fc = match f.severity {
                    ostat_core::insights::InsightSeverity::Critical => pal.sys,
                    ostat_core::insights::InsightSeverity::Warning => pal.warn,
                    ostat_core::insights::InsightSeverity::Watch => pal.accent,
                    ostat_core::insights::InsightSeverity::Info => pal.good,
                };
                g.put_str(ox + 2, fy, &format!("● [{}] {}", f.category, f.title), fc, pal.panel_bg, true, ow.saturating_sub(4));
                g.put_str(ox + 4, fy + 1, &f.detail, pal.subtext, pal.panel_bg, false, ow.saturating_sub(6));
            }
        }
    } else if st.show_disk_bench && w >= 66 && h >= 18 {
        let ow = (w * 82 / 100).clamp(62, 102).min(w.saturating_sub(2));
        let oh = (h * 76 / 100).clamp(16, 22).min(h.saturating_sub(3));
        let ox = (w - ow) / 2;
        let oy = (h - oh) / 2;
        let mode_lbl = match st.disk_bench_mode { 1 => "Random 4K", 2 => "Mixed 70/30", _ => "Sequential 1M" };
        let vol_lbl = snap.disks.volumes.get(st.disk_bench_vol_idx).map(|v| v.mount_point.as_str()).unwrap_or("/");
        g.draw_box(
            ox, oy, ow, oh,
            "DISK SPEED TEST",
            "[r] Run [m] Mode [v] Vol [z]",
            &pal,
        );
        g.put_str(
            ox + 2, oy + 1,
            &format!("Target: {}  ·  Mode: {}  ·  F_NOCACHE / fsync Direct I/O", vol_lbl, mode_lbl),
            pal.accent, pal.panel_bg, true, ow.saturating_sub(4),
        );
        if let Some(res) = &st.disk_bench_data {
            let max_s = if res.mode == "random" { 400.0 } else { 5000.0 };
            g.put_str(ox + 2, oy + 3, &format!("WRITE : {:>7.1} MB/s  ({:>6.0} IOPS)  avg {:.2} ms", res.write_mb_s, res.write_iops, res.write_latency_ms), pal.warn, pal.panel_bg, true, ow.saturating_sub(4));
            g.draw_bar(ox + 2, oy + 4, ow.saturating_sub(4), (res.write_mb_s / max_s).clamp(0.02, 1.0), pal.warn, pal.sys, pal.border, pal.panel_bg);
            g.put_str(ox + 2, oy + 6, &format!("READ  : {:>7.1} MB/s  ({:>6.0} IOPS)  p95 {:.2} ms  ·  Grade {}", res.read_mb_s, res.read_iops, res.p95_latency_ms, res.grade), pal.good, pal.panel_bg, true, ow.saturating_sub(4));
            g.draw_bar(ox + 2, oy + 7, ow.saturating_sub(4), (res.read_mb_s / max_s).clamp(0.02, 1.0), pal.good, pal.accent, pal.border, pal.panel_bg);
            g.put_str(ox + 2, oy + 9, "WILL IT WORK? · PRO VIDEO FORMATS (WRITE / READ):", pal.subtext, pal.panel_bg, true, ow.saturating_sub(4));
            for (fi, fmt) in res.formats.iter().take(6).enumerate() {
                let fy = oy + 10 + fi;
                if fy >= oy + oh - 1 { break; }
                let row = format!("  {:<24}  W: {:<4}   R: {:<4}   (req {:.0} MB/s)", fmt.label, if fmt.write_ok { "PASS" } else { "SLOW" }, if fmt.read_ok { "PASS" } else { "SLOW" }, fmt.req_mb_s);
                let col = if fmt.write_ok && fmt.read_ok { pal.good } else if fmt.read_ok { pal.warn } else { pal.sys };
                g.put_str(ox + 2, fy, &row, col, pal.panel_bg, false, ow.saturating_sub(4));
            }
        } else {
            g.put_str(ox + 2, oy + 4, "Press [r] to run a 64 MB on-demand Write & Read speed benchmark.", pal.text, pal.panel_bg, true, ow.saturating_sub(4));
            g.put_str(ox + 2, oy + 6, "Press [m] to switch Sequential 1M / Random 4K / Mixed 70/30, [v] to pick volume.", pal.subtext, pal.panel_bg, false, ow.saturating_sub(4));
        }
    } else if st.show_inspector && w >= 66 && h >= 18 {
        let ow = (w * 84 / 100).clamp(62, 112).min(w.saturating_sub(2));
        let oh = (h * 78 / 100).clamp(16, 30).min(h.saturating_sub(3));
        let ox = (w - ow) / 2;
        let oy = (h - oh) / 2;
        let is_ports = st.inspector_mode == 0;
        let title = if is_ports { "OPEN PORTS · SANKEY FLOW (ON-DEMAND)" } else { "LOCKED FILES · SANKEY FLOW (ON-DEMAND)" };
        let subtitle = "[Tab] Ports/Locks · [r] Rescan · [o/Esc] Close";
        g.draw_box(ox, oy, ow, oh, title, subtitle, &pal);
        if let Some(ins) = &st.inspector_data {
            let hdr = if is_ports {
                format!(
                    " {} LISTEN · {} ACTIVE · scanned in {} ms (0% idle) {}",
                    ins.total_listening_ports,
                    ins.total_active_ports,
                    ins.scan_ms,
                    if ins.is_elevated { "[ADMIN]" } else { "" }
                )
            } else {
                format!(
                    " {} LOCKED · {} WRITE FDS · scanned in {} ms (0% idle) {}",
                    ins.total_locked_files,
                    ins.total_open_write_files,
                    ins.scan_ms,
                    if ins.is_elevated { "[ADMIN]" } else { "" }
                )
            };
            g.put_str(ox + 2, oy + 1, &hdr, pal.good, pal.panel_bg, true, ow.saturating_sub(4));

            let flows = if is_ports { &ins.port_flows } else { &ins.file_flows };
            let max_flows = ((oh.saturating_sub(6)) / 2).clamp(4, 10);
            let inner_w = ow.saturating_sub(4);
            let left_w = 18.min(inner_w / 3);
            let right_w = 24.min(inner_w / 2);
            let mid_w = inner_w.saturating_sub(left_w + right_w + 2).max(4);
            for (fi, f) in flows.iter().take(max_flows).enumerate() {
                let ry = oy + 3 + fi;
                if ry >= oy + oh - 3 { break; }
                let col = match f.tag.as_str() {
                    "LISTEN" => pal.good,
                    "ESTABLISHED" => pal.user,
                    "UDP" | "Database" => pal.warn,
                    "LOCK" => pal.sys,
                    _ => pal.accent,
                };
                let src: String = f.source.chars().take(left_w.saturating_sub(1)).collect();
                let tgt: String = f.target.chars().take(right_w.saturating_sub(1)).collect();
                let ribbon_ch = if f.weight >= 4 { '█' } else if f.weight >= 2 { '━' } else { '─' };
                let ribbon: String = std::iter::repeat(ribbon_ch).take(mid_w.saturating_sub(2)).collect();
                g.put_str(ox + 2, ry, &format!("{src:>width$}", width = left_w), pal.text, pal.panel_bg, true, left_w);
                g.put_str(ox + 2 + left_w, ry, &format!(" {ribbon}▶ "), col, pal.panel_bg, true, mid_w + 2);
                g.put_str(ox + 2 + left_w + mid_w + 2, ry, &tgt, col, pal.panel_bg, true, right_w);
            }

            let list_y = oy + 4 + flows.len().min(max_flows);
            if list_y + 1 < oy + oh - 1 {
                g.put_str(
                    ox + 2,
                    list_y,
                    if is_ports { "DETAILS: PORT  PROTO  PROCESS (PID)  STATE" } else { "DETAILS: ACCESS  PROCESS (PID)  FILE" },
                    pal.subtext,
                    pal.panel_bg,
                    true,
                    inner_w,
                );
                let avail_rows = (oy + oh - 1).saturating_sub(list_y + 1);
                if is_ports {
                    for (ri, p) in ins.ports.iter().take(avail_rows).enumerate() {
                        let line = format!(" :{:<5} {:<5} {} ({}) [{}]", p.port, p.protocol, p.process, p.pid, p.state);
                        g.put_str(ox + 2, list_y + 1 + ri, &line, pal.text, pal.panel_bg, false, inner_w);
                    }
                } else {
                    for (ri, f) in ins.files.iter().take(avail_rows).enumerate() {
                        let line = format!(" {:<5} {:<15} ({})  {}", f.access, f.process.chars().take(15).collect::<String>(), f.pid, f.short_name);
                        g.put_str(ox + 2, list_y + 1 + ri, &line, pal.text, pal.panel_bg, false, inner_w);
                    }
                }
            }
        }
    } else if st.show_spacemap && w >= 66 && h >= 18 {
        let ow = (w * 86 / 100).clamp(64, 116).min(w.saturating_sub(2));
        let oh = (h * 80 / 100).clamp(16, 32).min(h.saturating_sub(3));
        let ox = (w - ow) / 2;
        let oy = (h - oh) / 2;
        g.draw_box(ox, oy, ow, oh, "STORAGE SPACE MAP · TREEMAP (ON-DEMAND)", "[r] Rescan · [m/Esc] Close", &pal);
        if let Some(sm) = &st.spacemap_data {
            let hdr = format!(
                " {} · {} scanned ({} files) in {} ms · 0% idle",
                sm.root_path,
                fmt_bytes(sm.total_bytes),
                sm.total_files,
                sm.scan_ms
            );
            g.put_str(ox + 2, oy + 1, &hdr, pal.good, pal.panel_bg, true, ow.saturating_sub(4));
            let map_x = ox + 2;
            let map_y = oy + 3;
            let map_w = ow.saturating_sub(4);
            let map_h = oh.saturating_sub(8).max(6);
            let tile_colors = [
                Rgb(52, 92, 180),
                Rgb(36, 134, 96),
                Rgb(138, 72, 182),
                Rgb(186, 118, 38),
                Rgb(176, 62, 108),
                Rgb(42, 132, 156),
            ];
            for (ti, r) in sm.rects.iter().enumerate() {
                let rx = map_x + ((r.x * map_w as f64).round() as usize).min(map_w.saturating_sub(1));
                let ry = map_y + ((r.y * map_h as f64).round() as usize).min(map_h.saturating_sub(1));
                let rw = ((r.w * map_w as f64).round() as usize).max(1).min(map_x + map_w - rx);
                let rh = ((r.h * map_h as f64).round() as usize).max(1).min(map_y + map_h - ry);
                let bg = tile_colors[ti % tile_colors.len()];
                g.fill_rect(rx, ry, rw, rh, bg);
                if rw >= 6 && rh >= 1 {
                    let lbl = format!(" {} {}", r.name, fmt_bytes(r.bytes));
                    g.put_str(rx, ry, &lbl, Rgb(250, 252, 255), bg, true, rw);
                }
            }
            let leg_y = map_y + map_h + 1;
            if leg_y < oy + oh - 1 {
                let cats: Vec<String> = sm.breakdown.categories.iter().take(5).map(|c| format!("{}: {}", c.label, fmt_bytes(c.bytes))).collect();
                g.put_str(ox + 2, leg_y, &format!("Gross: {}", cats.join(" · ")), pal.subtext, pal.panel_bg, false, map_w);
            }
        }
    } else if st.show_net_analyzer && w >= 66 && h >= 18 {
        let ow = (w * 86 / 100).clamp(64, 114).min(w.saturating_sub(2));
        let oh = (h * 82 / 100).clamp(16, 32).min(h.saturating_sub(3));
        let ox = (w - ow) / 2;
        let oy = (h - oh) / 2;
        g.draw_box(ox, oy, ow, oh, "NETWORK ANALYZER (ON-DEMAND)", "[h]Hosts [l]LAN [b]Bonjour [u]UPnP [d]Ping [a/A]Ports65K [g]RouteGeo [c]IP [x]Speed", &pal);
        if let Some(ni) = &st.net_info_data {
            let iw = ow.saturating_sub(4);
            let dns4 = if ni.connection.dns_servers_v4.is_empty() { "N/A".to_string() } else { ni.connection.dns_servers_v4.join(", ") };
            let vpn_tag = if ni.vpn.active {
                format!("  [🔒 VPN ACTIVE: {} ({}) {}]", ni.vpn.protocol.as_deref().unwrap_or("VPN"), ni.vpn.interface.as_deref().unwrap_or("tun"), ni.vpn.ipv4.as_deref().unwrap_or(""))
            } else {
                String::new()
            };
            g.put_str(ox + 2, oy + 1, &format!("Gateway IPv4: {}   DNS: {}   Proxy: {}{}", ni.connection.default_gateway_v4.as_deref().unwrap_or("N/A"), dns4, ni.connection.http_proxy.as_deref().unwrap_or("N/A"), vpn_tag), if ni.vpn.active { pal.good } else { pal.accent }, pal.panel_bg, true, iw);
            g.put_str(ox + 2, oy + 2, &format!("Wi-Fi ({}) : {} / {}  SSID: {}  BSSID: {} ({})", ni.wifi.interface, ni.wifi.ipv4.as_deref().unwrap_or("N/A"), ni.wifi.subnet_mask.as_deref().unwrap_or("—"), ni.wifi.ssid.as_deref().unwrap_or("N/A"), ni.wifi.bssid.as_deref().unwrap_or("N/A"), ni.wifi.vendor.as_deref().unwrap_or("—")), pal.text, pal.panel_bg, false, iw);
            g.put_str(ox + 2, oy + 3, &format!("Since Boot  : RX {}  ·  TX {}  ·  IPv6: {}", fmt_bytes(ni.wifi.rx_since_boot_bytes), fmt_bytes(ni.wifi.tx_since_boot_bytes), ni.wifi.ipv6_addresses.first().map(|s| s.as_str()).unwrap_or("N/A")), pal.subtext, pal.panel_bg, false, iw);
            let max_h = oh.saturating_sub(8);
            match st.net_sub_mode {
                0 => {
                    g.put_str(ox + 2, oy + 5, "TRAFFIC FLOW SANKEY · APPS → REMOTE HOSTS (DEFAULT):", pal.good, pal.panel_bg, true, iw);
                    let flows = &st.traffic_host_flows;
                    if flows.is_empty() {
                        g.put_str(ox + 2, oy + 6, "Press [r] to refresh live App → Remote Host connections, or [l/b/u/d/a/g/c/x] for tools.", pal.muted, pal.panel_bg, false, iw);
                    } else {
                        let max_w = flows.iter().map(|f| f.weight).max().unwrap_or(1).max(1);
                        for (fi, f) in flows.iter().take(max_h).enumerate() {
                            let bar_n = ((f.weight as usize * 12) / max_w as usize).clamp(1, 12);
                            let ribbon = format!("{}▶", "═".repeat(bar_n));
                            let col = match f.tag.as_str() {
                                "HTTPS" => pal.good,
                                "DNS" => pal.sys,
                                "UDP" | "SSH" => pal.warn,
                                _ => pal.accent,
                            };
                            let line = format!(" {:<16} {:<13} {:<20} [{:<5}] ({})", f.source.chars().take(16).collect::<String>(), ribbon, f.target.chars().take(20).collect::<String>(), f.tag, f.weight);
                            g.put_str(ox + 2, oy + 6 + fi, &line, col, pal.panel_bg, false, iw);
                        }
                    }
                }
                1 => if let Some(lan) = &st.lan_scan_data {
                    g.put_str(ox + 2, oy + 5, &format!("LAN HOSTS ({} · {} found in {} ms):", lan.subnet_cidr, lan.hosts.len(), lan.scan_ms), pal.good, pal.panel_bg, true, iw);
                    for (hi, host) in lan.hosts.iter().take(max_h).enumerate() {
                        let mut badges = Vec::new();
                        if host.is_gateway { badges.push("GW"); }
                        if host.has_web { badges.push("W"); }
                        if host.has_bonjour { badges.push("B"); }
                        if !host.open_ports.is_empty() { badges.push("P"); }
                        let bstr = if badges.is_empty() { String::new() } else { format!("[{}]", badges.join(" ")) };
                        let line = format!(" {:<15} {:<18} {:<17} {:<12} {}", host.ip, host.hostname.as_deref().unwrap_or("—").chars().take(17).collect::<String>(), host.mac.as_deref().unwrap_or("—"), host.vendor.as_deref().unwrap_or("").chars().take(11).collect::<String>(), bstr);
                        g.put_str(ox + 2, oy + 6 + hi, &line, pal.text, pal.panel_bg, false, iw);
                    }
                } else {
                    g.put_str(ox + 2, oy + 5, "Press [l] LAN Scan · [b] Bonjour · [u] UPnP · [d] Ping+DNS · [a/A] Ports 44/65K · [g] Route+GeoIP", pal.muted, pal.panel_bg, false, iw);
                },
                2 => if let Some(bj) = &st.bonjour_data {
                    g.put_str(ox + 2, oy + 5, &format!("BONJOUR / mDNS SERVICES WITH REVERSE LOOKUP ({} types · {} ms):", bj.services.len(), bj.scan_ms), pal.good, pal.panel_bg, true, iw);
                    for (bi, s) in bj.services.iter().take(max_h).enumerate() {
                        let first_host = s.hosts.first().map(|h| format!("{} ({})", h.hostname.as_deref().unwrap_or(&h.ip), h.vendor.as_deref().unwrap_or(&h.ip))).unwrap_or_else(|| s.description.clone());
                        g.put_str(ox + 2, oy + 6 + bi, &format!(" {:<24} ({:>2}) {}", s.service_type.chars().take(24).collect::<String>(), s.hosts.len().max(s.instances.len()).max(s.host_ips.len()), first_host), pal.text, pal.panel_bg, false, iw);
                    }
                },
                3 => if let Some(up) = &st.upnp_data {
                    g.put_str(ox + 2, oy + 5, &format!("UPnP / SSDP DEVICES ({} found · {} ms):", up.devices.len(), up.scan_ms), pal.good, pal.panel_bg, true, iw);
                    for (ui, d) in up.devices.iter().take(max_h).enumerate() {
                        g.put_str(ox + 2, oy + 6 + ui, &format!(" {:<15} {:<24} {}", d.ip, d.friendly_name.chars().take(23).collect::<String>(), d.model_name.as_deref().unwrap_or(d.manufacturer.as_deref().unwrap_or("UPnP"))), pal.text, pal.panel_bg, false, iw);
                    }
                },
                4 => {
                    let proto_lbl = match st.ping_proto_idx { 1 => "TCP", 2 => "UDP", _ => "ICMP" };
                    g.put_str(ox + 2, oy + 5, &format!("PING PRO ({proto_lbl} · [v] switch) & DNS (cloudflare.com):"), pal.good, pal.panel_bg, true, iw);
                    let mut row = oy + 6;
                    if let Some(p) = &st.ping_data {
                        g.put_str(ox + 2, row, &format!(" {} ({}) · Grade {} · {}/{} ({:.0}% loss) · TTL {}", p.host, p.protocol, p.quality_grade, p.received, p.sent, p.loss_pct, p.last_ttl.map(|t| t.to_string()).unwrap_or_else(|| "—".into())), pal.accent, pal.panel_bg, true, iw);
                        row += 1;
                        g.put_str(ox + 2, row, &format!(" Min {:.1} / p50 {:.1} / Avg {:.1} / p95 {:.1} / Max {:.1} ms · Jitter ±{:.1} ms", p.min_ms.unwrap_or(0.0), p.median_ms.unwrap_or(0.0), p.avg_ms.unwrap_or(0.0), p.p95_ms.unwrap_or(0.0), p.max_ms.unwrap_or(0.0), p.jitter_ms.unwrap_or(0.0)), pal.text, pal.panel_bg, false, iw);
                        row += 2;
                    }
                    if let Some(d) = &st.dns_data {
                        for r in d.records.iter().take(max_h.saturating_sub(3)) {
                            g.put_str(ox + 2, row, &format!(" {:<5} {:<36} TTL {}s", r.rtype, r.value, r.ttl), pal.text, pal.panel_bg, false, iw);
                            row += 1;
                        }
                    }
                }
                5 => if let Some(ps) = &st.port_scan_data {
                    g.put_str(ox + 2, oy + 5, &format!("PORT SCANNER {} ({} ports scanned · {} open · {} ms) [a=44 / A=65K]:", ps.host, ps.scanned_count, ps.open_ports.len(), ps.scan_ms), pal.good, pal.panel_bg, true, iw);
                    for (pi, sp) in ps.open_ports.iter().take(max_h).enumerate() {
                        g.put_str(ox + 2, oy + 6 + pi, &format!(" :{:<5} {:<16} {:.1} ms", sp.port, sp.service, sp.latency_ms), pal.accent, pal.panel_bg, false, iw);
                    }
                } else {
                    g.put_str(ox + 2, oy + 5, "Press [a] for Common 44-port scan or [A] for Full 65,535-port scan.", pal.muted, pal.panel_bg, false, iw);
                },
                6 => {
                    g.put_str(ox + 2, oy + 5, "TRACEROUTE + GEOIP GPS & PUBLIC IP LOCATION:", pal.good, pal.panel_bg, true, iw);
                    let mut row = oy + 6;
                    if let Some(geo) = &st.public_ip_geo {
                        let coords = match (geo.lat, geo.lon) { (Some(la), Some(lo)) => format!("({la:.3}°, {lo:.3}°)"), _ => String::new() };
                        g.put_str(ox + 2, row, &format!(" Public IP: {} · {} · {}, {} {} · {}", geo.ip, geo.hostname.as_deref().unwrap_or("—"), geo.city.as_deref().unwrap_or(""), geo.country_code.as_deref().unwrap_or(""), coords, geo.isp.as_deref().unwrap_or("")), pal.accent, pal.panel_bg, true, iw);
                        row += 2;
                    }
                    if let Some(tr) = &st.route_data {
                        for hop in tr.hops.iter().take(max_h.saturating_sub(2)) {
                            let ms = hop.latency_ms.map(|m| format!("{m:.1}ms")).unwrap_or_else(|| "*".into());
                            let geo_s = match (&hop.city, hop.lat, hop.lon) {
                                (Some(c), Some(la), Some(lo)) => format!("{c} ({la:.2},{lo:.2})"),
                                (Some(c), _, _) => c.clone(),
                                _ => String::new(),
                            };
                            g.put_str(ox + 2, row, &format!(" #{:<2} {:<20} {:>7}  {}", hop.hop, hop.hostname.as_deref().unwrap_or(&hop.ip).chars().take(20).collect::<String>(), ms, geo_s), pal.text, pal.panel_bg, false, iw);
                            row += 1;
                        }
                    }
                }
                7 => if let Some(ic) = &st.ipcalc_data {
                    g.put_str(ox + 2, oy + 5, &format!("IP SUBNET CALCULATOR ({}):", ic.network_cidr), pal.good, pal.panel_bg, true, iw);
                    for (ri, line) in [
                        format!(" Mask: {}   Wildcard: {}   Broadcast: {}", ic.subnet_mask, ic.wildcard_mask, ic.broadcast),
                        format!(" Range: {} – {}   Usable: {} / {}", ic.first_host, ic.last_host, ic.usable_hosts, ic.total_addresses),
                        format!(" Type: {} ({})   Class: {}", ic.address_type, ic.registry_block, ic.ip_class),
                        format!(" Hex: {}   Dec: {}   rDNS: {}", ic.hexadecimal, ic.decimal, ic.reverse_dns),
                        format!(" IPv6: {}  ·  6to4: {}  ·  NAT64: {}", ic.ipv4_mapped, ic.six_to_four, ic.nat64),
                    ].iter().enumerate() {
                        if ri < max_h { g.put_str(ox + 2, oy + 6 + ri, line, pal.text, pal.panel_bg, false, iw); }
                    }
                },
                _ => {
                    let use_lan = st.iperf3_data.is_some() && (st.speed_data.is_none() || st.iperf3_server_on);
                    let (hdr, dl_m, ul_m, lat_m, samps, err_s) = if use_lan {
                        let ipr = st.iperf3_data.as_ref().unwrap();
                        (
                            format!("SPEED TEST STUDIO · LAN / IPERF3 ({}:{} · {}P)  [x] Internet  [p] iPerf3  [P] Srv {}", ipr.host, ipr.port, ipr.parallel, if st.iperf3_server_on { "ON" } else { "OFF" }),
                            ipr.download_mbps.unwrap_or(0.0),
                            ipr.upload_mbps.unwrap_or(0.0),
                            ipr.latency_ms,
                            if !ipr.download_samples_mbps.is_empty() { &ipr.download_samples_mbps } else { &ipr.upload_samples_mbps },
                            ipr.error.as_deref(),
                        )
                    } else if let Some(sp) = &st.speed_data {
                        (
                            format!("SPEED TEST STUDIO · INTERNET ({})  [x] Internet  [p] iPerf3  [P] Srv {}", sp.server, if st.iperf3_server_on { "ON" } else { "OFF" }),
                            sp.download_mbps.unwrap_or(0.0),
                            sp.upload_mbps.unwrap_or(0.0),
                            sp.latency_ms,
                            &sp.download_samples_mbps,
                            sp.error.as_deref(),
                        )
                    } else {
                        (
                            format!("SPEED TEST STUDIO  [x] Internet Test  [p] LAN iPerf3 (Both ↓↑)  [P] Peer Server :5201 ({})", if st.iperf3_server_on { "ON" } else { "OFF" }),
                            0.0, 0.0, None, &Vec::new(), None,
                        )
                    };
                    g.put_str(ox + 2, oy + 5, &hdr, pal.accent, pal.panel_bg, true, iw);
                    let max_s = (if use_lan { 1000.0_f64 } else { 500.0_f64 }).max(dl_m.max(ul_m) * 1.15);
                    g.put_str(ox + 2, oy + 6, &format!(" ↓ DOWN : {:>7.1} Mbps   Latency: {}", dl_m, lat_m.map(|l| format!("{l:.1} ms")).unwrap_or_else(|| "—".into())), pal.good, pal.panel_bg, true, iw);
                    g.draw_bar(ox + 2, oy + 7, iw, (dl_m / max_s).clamp(0.02, 1.0), pal.good, pal.accent, pal.border, pal.panel_bg);
                    g.put_str(ox + 2, oy + 8, &format!(" ↑ UP   : {:>7.1} Mbps", ul_m), pal.sys, pal.panel_bg, true, iw);
                    g.draw_bar(ox + 2, oy + 9, iw, (ul_m / max_s).clamp(0.02, 1.0), pal.sys, pal.warn, pal.border, pal.panel_bg);
                    if !samps.is_empty() {
                        const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
                        let pmax = samps.iter().copied().fold(10.0_f64, f64::max);
                        let spark: String = samps.iter().map(|v| BARS[((v / pmax).clamp(0.0, 1.0) * 7.0).round() as usize]).collect();
                        g.put_str(ox + 2, oy + 10, &format!(" Live Graph: {spark}  (peak {pmax:.1} Mbps)"), pal.good, pal.panel_bg, false, iw);
                    } else if let Some(err) = err_s {
                        g.put_str(ox + 2, oy + 10, &format!(" Error: {err}"), pal.sys, pal.panel_bg, false, iw);
                    }
                },
            }
        }
    } else if st.inspect_proc && w >= 60 && h >= 16 {
        if let Some(p) = procs.get(st.selected_proc) {
            let ow = 64.min(w.saturating_sub(4));
            let oh = 11;
            let ox = (w - ow) / 2;
            let oy = (h - oh) / 2;
            g.draw_box(ox, oy, ow, oh, "ACTIVITY MONITOR · PROCESS INSPECTOR", "[Enter/Esc] Close", &pal);
            g.put_str(ox + 2, oy + 1, &format!("Process : {} (PID {} · PPID {})", p.name, p.pid, p.ppid), pal.text, pal.panel_bg, true, ow - 4);
            let usr = if p.user.is_empty() { "system" } else { p.user.as_str() };
            let arch = if p.arch.is_empty() { "native" } else { p.arch.as_str() };
            g.put_str(ox + 2, oy + 2, &format!("User    : {}  ·  State: {}  ·  Kind: {}", usr, p.state, arch), pal.subtext, pal.panel_bg, false, ow - 4);
            g.put_str(ox + 2, oy + 3, &format!("CPU     : {:.1}%  ·  CPU Time: {}  ·  Threads: {}", p.cpu_pct, fmt_cpu_time(p.cpu_time_secs), p.threads), pal.accent, pal.panel_bg, false, ow - 4);
            let virt = if p.virtual_bytes > 0 { fmt_bytes(p.virtual_bytes) } else { "—".to_string() };
            g.put_str(ox + 2, oy + 4, &format!("Memory  : {} Physical  ·  {} Virtual", fmt_bytes(p.memory_bytes), virt), pal.user, pal.panel_bg, false, ow - 4);
            g.put_str(ox + 2, oy + 5, &format!("Disk IO : R {}  ·  W {}", fmt_rate(p.disk_read_bytes_per_sec), fmt_rate(p.disk_write_bytes_per_sec)), pal.good, pal.panel_bg, false, ow - 4);
            g.put_str(ox + 2, oy + 6, &format!("Wakeups : {:.1} /s (Energy Impact)", p.idle_wakeups_per_sec), pal.warn, pal.panel_bg, false, ow - 4);
            g.put_str(ox + 2, oy + 8, "Tip: [s] Sort CPU/SIZE/DISK/ENERGY · [/] Filter by name, user, or PID", pal.muted, pal.panel_bg, false, ow - 4);
        }
    }

    // -----------------------------------------------------------------------
    // Footer Keybind Strip
    // -----------------------------------------------------------------------
    g.fill_rect(0, h - 1, w, 1, pal.panel_bg);
    let keys = " [t] Theme [1-5] Range [s] Sort [/] Filter [i] 5mTriage [z] DiskBench [n] Net [o] Ports [m] Map [q] Quit ";
    g.put_str(0, h - 1, keys, pal.subtext, pal.panel_bg, false, w);

    g
}

// ---------------------------------------------------------------------------
// Platform Terminal Size + Raw Mode + Non-blocking Key Input (Zero Crates)
// ---------------------------------------------------------------------------

#[cfg(unix)]
mod term {
    use std::io::{self, Read};
    use std::mem;

    #[repr(C)]
    struct Winsize {
        ws_row: u16,
        ws_col: u16,
        ws_xpixel: u16,
        ws_ypixel: u16,
    }

    #[cfg(target_os = "macos")]
    const TIOCGWINSZ: u64 = 0x4008_7468;
    #[cfg(target_os = "linux")]
    const TIOCGWINSZ: u64 = 0x5413;

    pub fn size() -> (usize, usize) {
        unsafe {
            let mut ws: Winsize = mem::zeroed();
            if libc::ioctl(1, TIOCGWINSZ as _, &mut ws) == 0 && ws.ws_col > 0 && ws.ws_row > 0 {
                return (ws.ws_col as usize, ws.ws_row as usize);
            }
        }
        (120, 36)
    }

    pub struct RawGuard {
        orig: libc::termios,
        active: bool,
    }

    impl RawGuard {
        pub fn enter() -> Self {
            unsafe {
                let mut orig: libc::termios = mem::zeroed();
                if libc::tcgetattr(0, &mut orig) != 0 {
                    return Self { orig, active: false };
                }
                let mut raw = orig;
                raw.c_lflag &= !(libc::ICANON | libc::ECHO);
                raw.c_cc[libc::VMIN] = 0;
                raw.c_cc[libc::VTIME] = 0;
                let ok = libc::tcsetattr(0, libc::TCSANOW, &raw) == 0;
                Self { orig, active: ok }
            }
        }
    }

    impl Drop for RawGuard {
        fn drop(&mut self) {
            if self.active {
                unsafe {
                    let _ = libc::tcsetattr(0, libc::TCSANOW, &self.orig);
                }
            }
        }
    }

    pub fn poll_key(timeout_ms: i32) -> Option<u8> {
        unsafe {
            let mut pfd = libc::pollfd {
                fd: 0,
                events: libc::POLLIN,
                revents: 0,
            };
            if libc::poll(&mut pfd, 1, timeout_ms) > 0 && (pfd.revents & libc::POLLIN) != 0 {
                let mut buf = [0u8; 4];
                if let Ok(n) = io::stdin().read(&mut buf) {
                    if n == 3 && buf[0] == 0x1b && buf[1] == b'[' {
                        return match buf[2] {
                            b'A' => Some(b'k'), // Up arrow
                            b'B' => Some(b'j'), // Down arrow
                            _ => None,
                        };
                    }
                    if n >= 1 {
                        return Some(buf[0]);
                    }
                }
            }
        }
        None
    }
}

#[cfg(windows)]
mod term {
    use std::ffi::c_void;
    use std::mem;

    type HANDLE = *mut c_void;
    const STD_OUTPUT_HANDLE: u32 = (-11i32) as u32;
    const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;

    #[repr(C)]
    #[derive(Default)]
    struct COORD {
        x: i16,
        y: i16,
    }
    #[repr(C)]
    #[derive(Default)]
    struct SMALL_RECT {
        left: i16,
        top: i16,
        right: i16,
        bottom: i16,
    }
    #[repr(C)]
    #[derive(Default)]
    struct CONSOLE_SCREEN_BUFFER_INFO {
        dw_size: COORD,
        dw_cursor_position: COORD,
        w_attributes: u16,
        sr_window: SMALL_RECT,
        dw_maximum_window_size: COORD,
    }

    #[link(name = "kernel32", kind = "raw-dylib")]
    extern "system" {
        fn GetStdHandle(nStdHandle: u32) -> HANDLE;
        fn GetConsoleMode(hConsoleHandle: HANDLE, lpMode: *mut u32) -> i32;
        fn SetConsoleMode(hConsoleHandle: HANDLE, dwMode: u32) -> i32;
        fn GetConsoleScreenBufferInfo(h: HANDLE, info: *mut CONSOLE_SCREEN_BUFFER_INFO) -> i32;
    }

    pub fn size() -> (usize, usize) {
        unsafe {
            let h = GetStdHandle(STD_OUTPUT_HANDLE);
            let mut info: CONSOLE_SCREEN_BUFFER_INFO = mem::zeroed();
            if GetConsoleScreenBufferInfo(h, &mut info) != 0 {
                let w = (info.sr_window.right - info.sr_window.left + 1).max(60) as usize;
                let h = (info.sr_window.bottom - info.sr_window.top + 1).max(20) as usize;
                return (w, h);
            }
        }
        (120, 36)
    }

    pub struct RawGuard;
    impl RawGuard {
        pub fn enter() -> Self {
            unsafe {
                let h = GetStdHandle(STD_OUTPUT_HANDLE);
                let mut mode = 0u32;
                if GetConsoleMode(h, &mut mode) != 0 {
                    SetConsoleMode(h, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
                }
            }
            Self
        }
    }

    pub fn poll_key(timeout_ms: i32) -> Option<u8> {
        std::thread::sleep(std::time::Duration::from_millis(timeout_ms.max(10) as u64));
        None
    }
}

// ---------------------------------------------------------------------------
// Entry Point (`ostatmenus tui` / `ostatmenus btop` / `ostatmenus top`)
// ---------------------------------------------------------------------------

pub fn run_tui(interval_ms: u64, once: bool, fixed_size: Option<(usize, usize)>, dump_ansi: Option<&str>) {
    let cfg = AppConfig::load();
    let mut collector = TelemetryCollector::with_options(
        120,
        cfg.custom_weather_city.clone(),
        cfg.ping_host.clone(),
    );
    let db = HistoryStore::open(&AppConfig::history_db_path()).ok();

    let theme_idx = ThemeId::ALL
        .iter()
        .position(|&t| t == cfg.theme)
        .unwrap_or(0);
    let mut st = TuiState {
        theme_idx,
        range: HistoryRange::Live,
        sort: ProcSort::Cpu,
        fahrenheit: cfg.fahrenheit,
        paused: false,
        selected_proc: 0,
        show_insights: false,
        triage_data: None,
        show_disk_bench: false,
        disk_bench_mode: 0,
        disk_bench_vol_idx: 0,
        disk_bench_data: None,
        show_inspector: false,
        inspector_mode: 0,
        inspector_data: None,
        show_spacemap: false,
        spacemap_data: None,
        show_net_analyzer: false,
        net_info_data: None,
        net_sub_mode: 0,
        traffic_host_flows: Vec::new(),
        ping_proto_idx: 0,
        lan_scan_data: None,
        bonjour_data: None,
        upnp_data: None,
        ping_data: None,
        dns_data: None,
        port_scan_data: None,
        route_data: None,
        public_ip_geo: None,
        ipcalc_data: None,
        speed_data: None,
        iperf3_data: None,
        iperf3_server_on: false,
        inspect_proc: false,
        filtering: false,
        filter: String::new(),
    };

    // Warm up a few live samples so Braille graphs immediately look rich
    let warmups = if once || dump_ansi.is_some() { 18 } else { 2 };
    for _ in 0..warmups {
        let _ = collector.sample();
        thread::sleep(Duration::from_millis(if once || dump_ansi.is_some() { 120 } else { 80 }));
    }
    let mut snap = collector.sample();

    if once || dump_ansi.is_some() {
        let (w, h) = fixed_size.unwrap_or_else(term::size);
        let grid = render_frame(w, h, &snap, &collector.history, db.as_ref(), &st);
        let ansi = grid.to_ansi();
        if let Some(path) = dump_ansi {
            let _ = std::fs::write(path, &ansi);
            println!("Saved ANSI TUI frame ({w}x{h}) to {path}");
        } else {
            let mut out = io::stdout().lock();
            let _ = out.write_all(ansi.as_bytes());
            let _ = out.write_all(b"\n");
            let _ = out.flush();
        }
        return;
    }

    let _raw = term::RawGuard::enter();
    let mut out = io::stdout();
    let _ = out.write_all(b"\x1b[?1049h\x1b[?25l\x1b[2J");
    let _ = out.flush();

    let mut last_tick = Instant::now() - Duration::from_millis(interval_ms);
    let mut dirty = true;

    loop {
        if !st.paused && last_tick.elapsed() >= Duration::from_millis(interval_ms.max(250)) {
            snap = collector.sample();
            last_tick = Instant::now();
            dirty = true;
        }

        if dirty {
            let (w, h) = fixed_size.unwrap_or_else(term::size);
            let grid = render_frame(w, h, &snap, &collector.history, db.as_ref(), &st);
            let ansi = grid.to_ansi();
            let _ = out.write_all(ansi.as_bytes());
            let _ = out.flush();
            dirty = false;
        }

        if let Some(k) = term::poll_key(80) {
            if st.filtering {
                match k {
                    0x1b => {
                        st.filtering = false;
                        st.filter.clear();
                        st.selected_proc = 0;
                        dirty = true;
                    }
                    b'\r' | b'\n' => {
                        st.filtering = false;
                        dirty = true;
                    }
                    0x7f | 0x08 => {
                        st.filter.pop();
                        st.selected_proc = 0;
                        dirty = true;
                    }
                    b if (0x20..=0x7e).contains(&b) && st.filter.len() < 24 => {
                        st.filter.push(b as char);
                        st.selected_proc = 0;
                        dirty = true;
                    }
                    _ => {}
                }
                continue;
            }
            match k {
                b'q' | b'Q' | 0x03 => break,
                0x1b => {
                    if st.show_insights || st.show_disk_bench || st.show_inspector || st.show_spacemap || st.show_net_analyzer || st.inspect_proc || !st.filter.is_empty() {
                        st.show_insights = false;
                        st.show_disk_bench = false;
                        st.show_inspector = false;
                        st.show_spacemap = false;
                        st.show_net_analyzer = false;
                        st.inspect_proc = false;
                        st.filter.clear();
                        dirty = true;
                    } else {
                        break;
                    }
                }
                b'/' => {
                    st.filtering = true;
                    st.show_insights = false;
                    st.show_disk_bench = false;
                    st.show_inspector = false;
                    st.show_spacemap = false;
                    st.inspect_proc = false;
                    dirty = true;
                }
                b'i' | b'I' => {
                    st.show_insights = !st.show_insights;
                    st.show_disk_bench = false;
                    st.show_inspector = false;
                    st.show_spacemap = false;
                    st.show_net_analyzer = false;
                    st.inspect_proc = false;
                    if st.show_insights && st.triage_data.is_none() {
                        st.triage_data = Some(ostat_core::triage::run_first_five_minutes(&snap));
                    }
                    dirty = true;
                }
                b'z' | b'Z' => {
                    st.show_disk_bench = !st.show_disk_bench;
                    st.show_insights = false;
                    st.show_inspector = false;
                    st.show_spacemap = false;
                    st.show_net_analyzer = false;
                    st.inspect_proc = false;
                    dirty = true;
                }
                b'o' | b'O' => {
                    st.show_inspector = !st.show_inspector;
                    st.show_insights = false;
                    st.show_disk_bench = false;
                    st.show_spacemap = false;
                    st.inspect_proc = false;
                    if st.show_inspector && st.inspector_data.is_none() {
                        st.inspector_data = Some(ostat_core::inspector::sample_ports_and_files());
                    }
                    dirty = true;
                }
                b'm' | b'M' => {
                    if st.show_disk_bench {
                        st.disk_bench_mode = (st.disk_bench_mode + 1) % 3;
                        dirty = true;
                    } else {
                        st.show_spacemap = !st.show_spacemap;
                        st.show_insights = false;
                        st.show_disk_bench = false;
                        st.show_inspector = false;
                        st.show_net_analyzer = false;
                        st.inspect_proc = false;
                        if st.show_spacemap && st.spacemap_data.is_none() {
                            st.spacemap_data = Some(ostat_core::storage_map::scan_space_map(None));
                        }
                        dirty = true;
                    }
                }
                b'n' | b'N' => {
                    st.show_net_analyzer = !st.show_net_analyzer;
                    st.show_insights = false;
                    st.show_disk_bench = false;
                    st.show_inspector = false;
                    st.show_spacemap = false;
                    st.inspect_proc = false;
                    if st.show_net_analyzer {
                        if st.net_info_data.is_none() {
                            st.net_info_data = Some(ostat_core::net_analyzer::collect_network_info());
                        }
                        if st.traffic_host_flows.is_empty() {
                            st.traffic_host_flows = ostat_core::inspector::sample_traffic_host_flows();
                        }
                    }
                    dirty = true;
                }
                b'h' | b'H' => {
                    if st.show_net_analyzer {
                        st.net_sub_mode = 0;
                        st.traffic_host_flows = ostat_core::inspector::sample_traffic_host_flows();
                        dirty = true;
                    }
                }
                b'l' | b'L' => {
                    if st.show_net_analyzer {
                        st.net_sub_mode = 1;
                        st.lan_scan_data = Some(ostat_core::net_analyzer::scan_lan_devices(None));
                        dirty = true;
                    }
                }
                b'b' | b'B' => {
                    if st.show_net_analyzer {
                        st.net_sub_mode = 2;
                        st.bonjour_data = Some(ostat_core::net_analyzer::discover_bonjour_services(1300));
                        dirty = true;
                    }
                }
                b'u' | b'U' => {
                    if st.show_net_analyzer {
                        st.net_sub_mode = 3;
                        st.upnp_data = Some(ostat_core::net_analyzer::discover_upnp_devices(1400));
                        dirty = true;
                    }
                }
                b'v' | b'V' => {
                    if st.show_disk_bench {
                        let cnt = snap.disks.volumes.len().max(1);
                        st.disk_bench_vol_idx = (st.disk_bench_vol_idx + 1) % cnt;
                        dirty = true;
                    } else if st.show_net_analyzer {
                        st.ping_proto_idx = (st.ping_proto_idx + 1) % 3;
                        dirty = true;
                    }
                }
                b'd' | b'D' => {
                    if st.show_net_analyzer {
                        st.net_sub_mode = 4;
                        let proto = match st.ping_proto_idx { 1 => "TCP", 2 => "UDP", _ => "ICMP" };
                        st.ping_data = Some(ostat_core::net_analyzer::run_ping_advanced("1.1.1.1", 6, proto, 250, 56, false, 443));
                        st.dns_data = Some(ostat_core::net_analyzer::run_dns_lookup("cloudflare.com", "ALL", None));
                        dirty = true;
                    }
                }
                b'a' => {
                    if st.show_net_analyzer {
                        st.net_sub_mode = 5;
                        let gw = st.net_info_data.as_ref().and_then(|i| i.connection.default_gateway_v4.clone()).unwrap_or_else(|| "127.0.0.1".into());
                        st.port_scan_data = Some(ostat_core::net_analyzer::run_port_scan_mode(&gw, "common"));
                        dirty = true;
                    }
                }
                b'A' => {
                    if st.show_net_analyzer {
                        st.net_sub_mode = 5;
                        let gw = st.net_info_data.as_ref().and_then(|i| i.connection.default_gateway_v4.clone()).unwrap_or_else(|| "127.0.0.1".into());
                        st.port_scan_data = Some(ostat_core::net_analyzer::run_port_scan_mode(&gw, "all"));
                        dirty = true;
                    }
                }
                b'g' | b'G' => {
                    if st.show_net_analyzer {
                        st.net_sub_mode = 6;
                        st.route_data = Some(ostat_core::net_analyzer::run_traceroute("1.1.1.1"));
                        let ext = ostat_core::net_analyzer::fetch_external_ips();
                        if let Some(ip4) = ext.ipv4 {
                            st.public_ip_geo = Some(ostat_core::net_analyzer::lookup_ip_geo(&ip4));
                        }
                        dirty = true;
                    }
                }
                b'c' | b'C' => {
                    if st.show_net_analyzer {
                        st.net_sub_mode = 7;
                        let ip = st.net_info_data.as_ref().and_then(|i| i.wifi.ipv4.clone()).unwrap_or_else(|| "192.168.1.10".into());
                        st.ipcalc_data = Some(ostat_core::net_analyzer::calculate_ip(&format!("{ip}/24"), Some(25), None, None));
                        dirty = true;
                    }
                }
                b'x' | b'X' => {
                    if st.show_net_analyzer {
                        st.net_sub_mode = 8;
                        st.speed_data = Some(ostat_core::net_analyzer::run_speed_test());
                        dirty = true;
                    }
                }
                b'p' => {
                    if st.show_net_analyzer {
                        st.net_sub_mode = 8;
                        let host = if st.iperf3_server_on {
                            "127.0.0.1".to_string()
                        } else {
                            st.net_info_data.as_ref().and_then(|i| i.connection.default_gateway_v4.clone()).unwrap_or_else(|| "127.0.0.1".into())
                        };
                        st.iperf3_data = Some(ostat_core::iperf3::run_iperf3_client(ostat_core::iperf3::Iperf3Config {
                            host, port: 5201, duration_secs: 3, parallel: 2, reverse: false, mode: "both".into(),
                        }));
                    } else {
                        st.paused = !st.paused;
                    }
                    dirty = true;
                }
                b'P' => {
                    if st.show_net_analyzer {
                        st.net_sub_mode = 8;
                        let srv = if st.iperf3_server_on {
                            ostat_core::iperf3::stop_iperf3_server()
                        } else {
                            ostat_core::iperf3::start_iperf3_server(5201)
                        };
                        st.iperf3_server_on = srv.running;
                    } else {
                        st.paused = !st.paused;
                    }
                    dirty = true;
                }
                b'\t' => {
                    if st.show_inspector {
                        st.inspector_mode = 1 - st.inspector_mode;
                        dirty = true;
                    }
                }
                b'r' | b'R' => {
                    if st.show_insights {
                        st.triage_data = Some(ostat_core::triage::run_first_five_minutes(&snap));
                        dirty = true;
                    } else if st.show_disk_bench {
                        let target_path = snap.disks.volumes.get(st.disk_bench_vol_idx)
                            .map(|v| v.mount_point.clone()).unwrap_or_default();
                        let (mode, block_kb) = match st.disk_bench_mode {
                            1 => ("random".to_string(), 4),
                            2 => ("mixed".to_string(), 64),
                            _ => ("sequential".to_string(), 1024),
                        };
                        st.disk_bench_data = Some(ostat_core::disk_bench::run_disk_bench(ostat_core::disk_bench::DiskBenchConfig {
                            target_path,
                            mode,
                            size_mb: 64,
                            block_kb,
                            direct_io: true,
                        }));
                        dirty = true;
                    } else if st.show_inspector {
                        st.inspector_data = Some(ostat_core::inspector::sample_ports_and_files());
                        dirty = true;
                    } else if st.show_spacemap {
                        st.spacemap_data = Some(ostat_core::storage_map::scan_space_map(None));
                        dirty = true;
                    } else if st.show_net_analyzer {
                        st.net_info_data = Some(ostat_core::net_analyzer::collect_network_info());
                        st.traffic_host_flows = ostat_core::inspector::sample_traffic_host_flows();
                        dirty = true;
                    }
                }
                b'\r' | b'\n' => {
                    st.inspect_proc = !st.inspect_proc;
                    st.show_insights = false;
                    dirty = true;
                }
                b't' | b'T' => {
                    st.theme_idx = (st.theme_idx + 1) % ThemeId::ALL.len();
                    dirty = true;
                }
                b's' | b'S' => {
                    st.sort = st.sort.next();
                    st.selected_proc = 0;
                    dirty = true;
                }
                b'f' | b'F' => {
                    st.fahrenheit = !st.fahrenheit;
                    dirty = true;
                }
                b' ' => {
                    st.paused = !st.paused;
                    dirty = true;
                }
                b'1' => { st.range = HistoryRange::Live; dirty = true; }
                b'2' => { st.range = HistoryRange::OneHour; dirty = true; }
                b'3' => { st.range = HistoryRange::TwentyFourHours; dirty = true; }
                b'4' => { st.range = HistoryRange::SevenDays; dirty = true; }
                b'5' => { st.range = HistoryRange::ThirtyDays; dirty = true; }
                b'j' => {
                    st.selected_proc = (st.selected_proc + 1).min(15);
                    dirty = true;
                }
                b'k' => {
                    st.selected_proc = st.selected_proc.saturating_sub(1);
                    dirty = true;
                }
                _ => {}
            }
        }
    }

    let _ = out.write_all(b"\x1b[0m\x1b[?25h\x1b[?1049l");
    let _ = out.flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_all_tui_overlays_without_panics() {
        let mut collector = TelemetryCollector::with_options(16, None, "1.1.1.1".into());
        let snap = collector.sample();
        let net_info = ostat_core::net_analyzer::collect_network_info();
        let ins = ostat_core::inspector::sample_ports_and_files();
        let host_flows = ostat_core::inspector::sample_traffic_host_flows();
        let ipcalc = ostat_core::net_analyzer::calculate_ip("198.51.100.20/24", Some(25), None, None);

        let mut st = TuiState {
            theme_idx: 0,
            range: HistoryRange::Live,
            sort: ProcSort::Cpu,
            fahrenheit: false,
            paused: false,
            selected_proc: 0,
            show_insights: false,
            triage_data: Some(ostat_core::triage::run_first_five_minutes(&snap)),
            show_disk_bench: false,
            disk_bench_mode: 0,
            disk_bench_vol_idx: 0,
            disk_bench_data: None,
            show_inspector: false,
            inspector_mode: 0,
            inspector_data: Some(ins),
            show_spacemap: false,
            spacemap_data: None,
            show_net_analyzer: false,
            net_info_data: Some(net_info),
            net_sub_mode: 0,
            traffic_host_flows: host_flows,
            ping_proto_idx: 0,
            lan_scan_data: None,
            bonjour_data: None,
            upnp_data: None,
            ping_data: None,
            dns_data: None,
            port_scan_data: None,
            route_data: None,
            public_ip_geo: None,
            ipcalc_data: Some(ipcalc),
            speed_data: None,
            iperf3_data: None,
            iperf3_server_on: false,
            inspect_proc: false,
            filtering: false,
            filter: String::new(),
        };

        for (w, h) in [(66, 18), (120, 36)] {
            // 1. Main btop dashboard
            let g0 = render_frame(w, h, &snap, &collector.history, None, &st);
            assert!(g0.to_ansi().contains("OpenStatMenus"));

            // 2. Insights & Netflix First-5-Minutes Triage overlay
            st.show_insights = true;
            let g_tr = render_frame(w, h, &snap, &collector.history, None, &st);
            assert!(g_tr.to_ansi().contains("uptime"));
            st.show_insights = false;

            // 2b. Disk Speed Test (Blackmagic-style) overlay
            st.show_disk_bench = true;
            let g_db = render_frame(w, h, &snap, &collector.history, None, &st);
            assert!(g_db.to_ansi().contains("DISK SPEED TEST"));
            st.show_disk_bench = false;

            // 3. Open Ports & File Locks Sankey overlays
            st.show_inspector = true;
            for mode in 0..=1 {
                st.inspector_mode = mode;
                let _ = render_frame(w, h, &snap, &collector.history, None, &st);
            }
            st.show_inspector = false;

            // 4. NetAnalyzer all 9 sub-modes (defaulting to 0 = Traffic Hosts Sankey)
            st.show_net_analyzer = true;
            for sub in 0..=8 {
                st.net_sub_mode = sub;
                let g = render_frame(w, h, &snap, &collector.history, None, &st);
                let ansi = g.to_ansi();
                if sub == 0 {
                    assert!(ansi.contains("APPS") || ansi.contains("HOSTS"));
                }
            }
            st.show_net_analyzer = false;
        }
    }
}
