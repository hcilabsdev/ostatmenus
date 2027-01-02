#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use ostat_core::alerts::{default_alert_rules, AlertRule};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::theme::ThemeId;
use crate::tokens::{default_tokens_for, MenubarToken};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CpuMenubarStyle {
    GraphAndPct,
    CoreBars,
    PctOnly,
    LoadAvg,
}

impl CpuMenubarStyle {
    pub fn next(self) -> Self {
        match self {
            Self::GraphAndPct => Self::CoreBars,
            Self::CoreBars => Self::PctOnly,
            Self::PctOnly => Self::LoadAvg,
            Self::LoadAvg => Self::GraphAndPct,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::GraphAndPct => "Full Strip",
            Self::CoreBars => "Core Bars",
            Self::PctOnly => "Percent",
            Self::LoadAvg => "Load Avg",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemMenubarStyle {
    BarAndPct,
    RingAndPct,
    UsedGb,
    PressureGraph,
}

impl MemMenubarStyle {
    pub fn next(self) -> Self {
        match self {
            Self::BarAndPct => Self::RingAndPct,
            Self::RingAndPct => Self::UsedGb,
            Self::UsedGb => Self::PressureGraph,
            Self::PressureGraph => Self::BarAndPct,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::BarAndPct => "Bar + %",
            Self::RingAndPct => "Ring + %",
            Self::UsedGb => "Used GB",
            Self::PressureGraph => "Pressure",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiskMenubarStyle {
    DualSpeed,
    Sparkline,
    SpaceBar,
}

impl DiskMenubarStyle {
    pub fn next(self) -> Self {
        match self {
            Self::DualSpeed => Self::Sparkline,
            Self::Sparkline => Self::SpaceBar,
            Self::SpaceBar => Self::DualSpeed,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::DualSpeed => "SSD %",
            Self::Sparkline => "Graph + R/W",
            Self::SpaceBar => "Space U / F",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NetMenubarStyle {
    DualSpeed,
    Sparkline,
    Compact,
}

impl NetMenubarStyle {
    pub fn next(self) -> Self {
        match self {
            Self::DualSpeed => Self::Sparkline,
            Self::Sparkline => Self::Compact,
            Self::Compact => Self::DualSpeed,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::DualSpeed => "▲/▼ Speed",
            Self::Sparkline => "Graph + ▲/▼",
            Self::Compact => "Compact",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SensorMenubarStyle {
    TempDot,
    TempAndFan,
    PowerWatts,
}

impl SensorMenubarStyle {
    pub fn next(self) -> Self {
        match self {
            Self::TempDot => Self::TempAndFan,
            Self::TempAndFan => Self::PowerWatts,
            Self::PowerWatts => Self::TempDot,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::TempDot => "Temp",
            Self::TempAndFan => "Temp + Fan",
            Self::PowerWatts => "Watts",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BatteryMenubarStyle {
    IconAndPct,
    PctOnly,
    Watts,
}

impl BatteryMenubarStyle {
    pub fn next(self) -> Self {
        match self {
            Self::IconAndPct => Self::PctOnly,
            Self::PctOnly => Self::Watts,
            Self::Watts => Self::IconAndPct,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::IconAndPct => "Icon + %",
            Self::PctOnly => "Percent",
            Self::Watts => "Watts",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClockMenubarStyle {
    DayTime,
    TimeSeconds,
    DateAndTime,
}

impl ClockMenubarStyle {
    pub fn next(self) -> Self {
        match self {
            Self::DayTime => Self::TimeSeconds,
            Self::TimeSeconds => Self::DateAndTime,
            Self::DateAndTime => Self::DayTime,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::DayTime => "Day + Time",
            Self::TimeSeconds => "HH:MM:SS",
            Self::DateAndTime => "Date + Time",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldClockCity {
    pub name: String,
    pub utc_offset_mins: i32,
    pub enabled: bool,
}

pub fn default_world_clocks() -> Vec<WorldClockCity> {
    vec![
        WorldClockCity { name: "Cupertino".into(), utc_offset_mins: -480, enabled: true },
        WorldClockCity { name: "New York".into(), utc_offset_mins: -300, enabled: true },
        WorldClockCity { name: "London".into(), utc_offset_mins: 0, enabled: true },
        WorldClockCity { name: "Lisbon".into(), utc_offset_mins: 0, enabled: true },
        WorldClockCity { name: "Tokyo".into(), utc_offset_mins: 540, enabled: true },
        WorldClockCity { name: "Sydney".into(), utc_offset_mins: 660, enabled: false },
    ]
}

fn default_true() -> bool {
    true
}

fn default_language() -> String {
    "auto".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub show_cpu: bool,
    pub show_memory: bool,
    pub show_disks: bool,
    pub show_network: bool,
    pub show_sensors: bool,
    #[serde(default = "default_true")]
    pub show_search: bool,
    pub show_battery: bool,
    pub show_clock: bool,
    pub show_weather: bool,
    pub show_astronomy: bool,
    pub combined_mode: bool,
    /// Ordered sections shown inside the Combined dropdown dashboard.
    pub combined_sections: Vec<String>,
    /// Number of top processes displayed in dropdowns (3, 5, or 8).
    pub process_count: usize,
    /// Graph display style for Disks & Network: true = Centered Mirrored Waveform, false = Smooth Area.
    pub centered_waveforms: bool,
    /// Compact 7-day calendar strip vs full 6-week monthly grid in Time dropdown.
    pub compact_calendar: bool,

    // Composable Menubar Token sequences per module (`+` token builder)
    pub cpu_tokens: Vec<MenubarToken>,
    pub mem_tokens: Vec<MenubarToken>,
    pub disk_tokens: Vec<MenubarToken>,
    pub net_tokens: Vec<MenubarToken>,
    pub sensor_tokens: Vec<MenubarToken>,
    pub battery_tokens: Vec<MenubarToken>,
    pub clock_tokens: Vec<MenubarToken>,
    pub weather_tokens: Vec<MenubarToken>,
    pub astronomy_tokens: Vec<MenubarToken>,
    pub combined_tokens: Vec<MenubarToken>,

    pub cpu_style: CpuMenubarStyle,
    pub mem_style: MemMenubarStyle,
    pub disk_style: DiskMenubarStyle,
    pub net_style: NetMenubarStyle,
    pub sensor_style: SensorMenubarStyle,
    pub battery_style: BatteryMenubarStyle,
    pub clock_style: ClockMenubarStyle,

    pub theme: ThemeId,
    pub fahrenheit: bool,
    pub update_interval_secs: u64,
    pub record_history: bool,
    pub ping_host: String,
    pub world_clocks: Vec<WorldClockCity>,
    pub custom_weather_city: Option<(String, f64, f64)>,
    pub notifications_enabled: bool,
    pub alert_rules: Vec<AlertRule>,
    #[serde(default = "default_true")]
    pub launch_at_login: bool,
    #[serde(default = "default_true")]
    pub auto_update: bool,
    #[serde(default)]
    pub monitoring_paused: bool,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub win_bar_pos: Option<(i32, i32)>,
    #[serde(default)]
    pub peer_mesh: PeerMeshConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerMeshConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_peer_port")]
    pub port: u16,
    #[serde(default)]
    pub device_name: String,
    #[serde(default = "default_true")]
    pub advertise_bonjour: bool,
}

fn default_peer_port() -> u16 {
    ostat_core::peer_mesh::DEFAULT_PEER_PORT
}

impl Default for PeerMeshConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            port: default_peer_port(),
            device_name: String::new(),
            advertise_bonjour: true,
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            show_cpu: true,
            show_memory: true,
            show_disks: true,
            show_network: true,
            show_sensors: true,
            show_search: true,
            show_battery: true,
            show_clock: true,
            show_weather: true,
            show_astronomy: true,
            combined_mode: false,
            combined_sections: vec![
                "cpu".into(),
                "memory".into(),
                "disks".into(),
                "network".into(),
                "sensors".into(),
                "battery".into(),
            ],
            process_count: 5,
            centered_waveforms: true,
            compact_calendar: false,

            cpu_tokens: default_tokens_for("cpu"),
            mem_tokens: default_tokens_for("memory"),
            disk_tokens: default_tokens_for("disks"),
            net_tokens: default_tokens_for("network"),
            sensor_tokens: default_tokens_for("sensors"),
            battery_tokens: default_tokens_for("battery"),
            clock_tokens: default_tokens_for("clock"),
            weather_tokens: default_tokens_for("weather"),
            astronomy_tokens: default_tokens_for("astronomy"),
            combined_tokens: default_tokens_for("combined"),

            cpu_style: CpuMenubarStyle::GraphAndPct,
            mem_style: MemMenubarStyle::RingAndPct,
            disk_style: DiskMenubarStyle::DualSpeed,
            net_style: NetMenubarStyle::DualSpeed,
            sensor_style: SensorMenubarStyle::TempDot,
            battery_style: BatteryMenubarStyle::IconAndPct,
            clock_style: ClockMenubarStyle::DayTime,

            theme: ThemeId::LiquidGlassDark,
            fahrenheit: false,
            update_interval_secs: 2,
            record_history: true,
            ping_host: "1.1.1.1".to_string(),
            world_clocks: default_world_clocks(),
            custom_weather_city: None,
            notifications_enabled: true,
            alert_rules: default_alert_rules(),
            launch_at_login: true,
            auto_update: true,
            monitoring_paused: false,
            language: default_language(),
            win_bar_pos: None,
            peer_mesh: PeerMeshConfig::default(),
        }
    }
}

impl AppConfig {
    pub fn config_dir() -> PathBuf {
        #[cfg(target_os = "windows")]
        {
            if let Ok(appdata) = std::env::var("APPDATA") {
                return PathBuf::from(appdata).join("OStatMenus");
            }
            let home = std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\Windows\\Temp".to_string());
            return PathBuf::from(home).join(".config").join("ostatmenus");
        }
        #[cfg(not(target_os = "windows"))]
        {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
            PathBuf::from(home).join(".config").join("ostatmenus")
        }
    }

    pub fn config_path() -> PathBuf {
        Self::config_dir().join("config.json")
    }

    pub fn history_db_path() -> PathBuf {
        Self::config_dir().join("history.sqlite")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        let cfg = if let Ok(data) = std::fs::read_to_string(&path) {
            serde_json::from_str::<Self>(&data).unwrap_or_default()
        } else {
            Self::default()
        };
        ostat_core::i18n::set_active_language(&cfg.language);
        cfg
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(&path, json);
        }
    }

    pub fn export_to_path(&self, dest: &std::path::Path) -> Result<PathBuf, String> {
        if let Some(p) = dest.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| format!("Serialize error: {e}"))?;
        std::fs::write(dest, json).map_err(|e| format!("Write failed ({}): {e}", dest.display()))?;
        Ok(dest.to_path_buf())
    }

    pub fn import_from_path(src: &std::path::Path) -> Result<Self, String> {
        let data = std::fs::read_to_string(src)
            .map_err(|e| format!("Read failed ({}): {e}", src.display()))?;
        let cfg: Self = serde_json::from_str(&data)
            .map_err(|e| format!("Invalid config JSON ({}): {e}", src.display()))?;
        cfg.save();
        Ok(cfg)
    }

    pub fn default_export_path() -> PathBuf {
        Self::config_dir().join("openstatmenus-export.json")
    }

    pub fn sync_launch_agent(&self) {
        #[cfg(target_os = "linux")]
        {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
            let desktop_path = PathBuf::from(home)
                .join(".config")
                .join("autostart")
                .join("ostatmenus.desktop");
            if self.launch_at_login {
                if let Ok(exe) = std::env::current_exe() {
                    let entry = format!(
                        "[Desktop Entry]\nType=Application\nName=OpenStatMenus\nComment=Pure-Rust System Monitor & Diagnostics\nExec={}\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
                        exe.display()
                    );
                    if let Some(p) = desktop_path.parent() {
                        let _ = std::fs::create_dir_all(p);
                    }
                    let _ = std::fs::write(&desktop_path, entry);
                }
            } else {
                let _ = std::fs::remove_file(&desktop_path);
            }
            return;
        }
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            let key = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";
            if self.launch_at_login {
                if let Ok(exe) = std::env::current_exe() {
                    let val = format!("\"{}\"", exe.display());
                    let _ = std::process::Command::new("reg.exe")
                        .args(["add", key, "/v", "OStatMenus", "/t", "REG_SZ", "/d", &val, "/f"])
                        .creation_flags(0x0800_0000)
                        .output();
                }
            } else {
                let _ = std::process::Command::new("reg.exe")
                    .args(["delete", key, "/v", "OStatMenus", "/f"])
                    .creation_flags(0x0800_0000)
                    .output();
            }
            return;
        }
        #[cfg(target_os = "macos")]
        {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
            let plist_path = PathBuf::from(home)
                .join("Library")
                .join("LaunchAgents")
                .join("org.ostatmenus.app.plist");
            if self.launch_at_login {
                if let Ok(exe) = std::env::current_exe() {
                    let plist = format!(
                        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>org.ostatmenus.app</string>
    <key>ProgramArguments</key>
    <array>
        <string>{}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <false/>
</dict>
</plist>
"#,
                        exe.display()
                    );
                    if let Some(p) = plist_path.parent() {
                        let _ = std::fs::create_dir_all(p);
                    }
                    let _ = std::fs::write(&plist_path, plist);
                }
            } else {
                let _ = std::fs::remove_file(&plist_path);
            }
        }
    }

    pub fn format_temp(&self, celsius: f64) -> String {
        if self.fahrenheit {
            format!("{:.0}°F", celsius * 9.0 / 5.0 + 32.0)
        } else {
            format!("{:.0}°C", celsius)
        }
    }

    pub fn format_temp_short(&self, celsius: f64) -> String {
        if self.fahrenheit {
            format!("{:.0}°", celsius * 9.0 / 5.0 + 32.0)
        } else {
            format!("{:.0}°", celsius)
        }
    }

    pub fn tokens_for(&self, mod_id: &str) -> &[MenubarToken] {
        match mod_id {
            "cpu" => &self.cpu_tokens,
            "memory" => &self.mem_tokens,
            "disks" => &self.disk_tokens,
            "network" => &self.net_tokens,
            "sensors" => &self.sensor_tokens,
            "battery" => &self.battery_tokens,
            "clock" => &self.clock_tokens,
            "weather" => &self.weather_tokens,
            "astronomy" => &self.astronomy_tokens,
            _ => &self.combined_tokens,
        }
    }

    pub fn tokens_for_mut(&mut self, mod_id: &str) -> &mut Vec<MenubarToken> {
        match mod_id {
            "cpu" => &mut self.cpu_tokens,
            "memory" => &mut self.mem_tokens,
            "disks" => &mut self.disk_tokens,
            "network" => &mut self.net_tokens,
            "sensors" => &mut self.sensor_tokens,
            "battery" => &mut self.battery_tokens,
            "clock" => &mut self.clock_tokens,
            "weather" => &mut self.weather_tokens,
            "astronomy" => &mut self.astronomy_tokens,
            _ => &mut self.combined_tokens,
        }
    }
}
