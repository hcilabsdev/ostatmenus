pub mod alerts;

/// Build flavor: `"Power"` (full host / sideload / admin escalation) vs `"Store"` (App Store / Play Store compliant).
pub const IS_POWER_EDITION: bool = cfg!(all(feature = "power", not(feature = "store")));
pub const EDITION_NAME: &str = if IS_POWER_EDITION { "Power" } else { "Store" };
pub mod astronomy;
pub mod battery;
pub mod bluetooth;
pub mod cpu;
pub mod devices;
pub mod disk_bench;
pub mod disks;
pub mod format;
pub mod gpu;
pub mod i18n;
pub mod insights;
pub mod inspector;
pub mod iperf3;
pub mod net_analyzer;
pub mod storage_map;
pub mod sys_bench;
pub mod triage;
#[cfg(any(target_os = "linux", target_os = "android"))]
mod linux;
#[cfg(any(target_os = "ios", target_os = "visionos", target_os = "tvos", target_os = "watchos"))]
mod apple_mobile;
#[cfg(target_os = "windows")]
mod windows;
pub mod memory;
pub mod network;
pub mod peer_mesh;
pub mod process_detail;
pub mod processes;
pub mod sensors;
pub mod sys;
pub mod weather;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::time::Instant;

use astronomy::{compute_astronomy, AstronomyInfo};
use battery::{sample_battery, BatteryStats};
use bluetooth::{sample_bluetooth_batteries, BluetoothDeviceBattery};
use cpu::{CpuCollector, CpuStats};
use disks::{DiskCollector, DiskStats};
use gpu::{GpuCollector, GpuStats};
use insights::{analyze_snapshot, SystemInsights};
use memory::{MemoryCollector, MemoryStats};
use network::{NetworkCollector, NetworkStats};
use processes::{ProcessCollector, ProcessStats};
use sensors::{SensorCollector, SensorStats};
use weather::{BackgroundWeatherService, WeatherStats};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetrySnapshot {
    pub timestamp: DateTime<Utc>,
    pub cpu: CpuStats,
    pub gpu: GpuStats,
    pub memory: MemoryStats,
    pub disks: DiskStats,
    pub network: NetworkStats,
    pub sensors: SensorStats,
    pub battery: BatteryStats,
    pub bluetooth: Vec<BluetoothDeviceBattery>,
    pub weather: WeatherStats,
    pub astronomy: AstronomyInfo,
    pub processes: ProcessStats,
    #[serde(default)]
    pub insights: SystemInsights,
}

#[derive(Debug, Clone, Default)]
pub struct TelemetryHistory {
    pub capacity: usize,
    /// (user_pct, system_pct)
    pub cpu: VecDeque<(f64, f64)>,
    pub gpu: VecDeque<f64>,
    pub load_1m: VecDeque<f64>,
    pub memory_pct: VecDeque<f64>,
    pub memory_pressure: VecDeque<f64>,
    pub swap_bytes: VecDeque<f64>,
    /// (rx_bytes_per_sec, tx_bytes_per_sec)
    pub network: VecDeque<(f64, f64)>,
    /// (read_bytes_per_sec, write_bytes_per_sec)
    pub disk_io: VecDeque<(f64, f64)>,
    pub cpu_temp_c: VecDeque<f64>,
    pub battery_pct: VecDeque<f64>,
    /// Per-sensor rolling history keyed by `"fan:<label>"`, `"pwr:<label>"`, `"temp:<label>"`, `"raw:<label>"`, `"volt:<label>"`, `"curr:<label>"`.
    pub sensor_series: BTreeMap<String, VecDeque<f64>>,
}

impl TelemetryHistory {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            cpu: VecDeque::with_capacity(capacity),
            gpu: VecDeque::with_capacity(capacity),
            load_1m: VecDeque::with_capacity(capacity),
            memory_pct: VecDeque::with_capacity(capacity),
            memory_pressure: VecDeque::with_capacity(capacity),
            swap_bytes: VecDeque::with_capacity(capacity),
            network: VecDeque::with_capacity(capacity),
            disk_io: VecDeque::with_capacity(capacity),
            cpu_temp_c: VecDeque::with_capacity(capacity),
            battery_pct: VecDeque::with_capacity(capacity),
            sensor_series: BTreeMap::new(),
        }
    }

    pub fn sensor_values(&self, key: &str) -> Vec<f64> {
        self.sensor_series
            .get(key)
            .map(|q| q.iter().copied().collect())
            .unwrap_or_default()
    }

    fn push_capped<T>(q: &mut VecDeque<T>, cap: usize, val: T) {
        if q.len() >= cap {
            q.pop_front();
        }
        q.push_back(val);
    }

    pub fn record(&mut self, s: &TelemetrySnapshot) {
        let cap = self.capacity;
        Self::push_capped(&mut self.cpu, cap, (s.cpu.user_pct, s.cpu.system_pct));
        Self::push_capped(&mut self.gpu, cap, s.gpu.primary_utilization_pct);
        Self::push_capped(&mut self.load_1m, cap, s.cpu.load_1m);
        Self::push_capped(&mut self.memory_pct, cap, s.memory.used_pct);
        Self::push_capped(&mut self.memory_pressure, cap, s.memory.pressure_pct);
        Self::push_capped(&mut self.swap_bytes, cap, s.memory.swap_used_bytes as f64);
        Self::push_capped(
            &mut self.network,
            cap,
            (
                s.network.total_rx_bytes_per_sec,
                s.network.total_tx_bytes_per_sec,
            ),
        );
        Self::push_capped(
            &mut self.disk_io,
            cap,
            (
                s.disks.activity.read_bytes_per_sec,
                s.disks.activity.write_bytes_per_sec,
            ),
        );
        if let Some(t) = s.sensors.cpu_temp_c {
            Self::push_capped(&mut self.cpu_temp_c, cap, t);
        }
        if s.battery.present {
            Self::push_capped(&mut self.battery_pct, cap, s.battery.percentage);
        }
        // Per-sensor rolling histories (fans, power, temperatures, raw, voltages, currents)
        for fan in &s.sensors.fans {
            let key = format!("fan:{}", fan.label);
            let q = self.sensor_series.entry(key).or_insert_with(|| VecDeque::with_capacity(cap));
            Self::push_capped(q, cap, fan.actual_rpm);
        }
        for p in &s.sensors.power_watts {
            let key = format!("pwr:{}", p.label);
            let q = self.sensor_series.entry(key).or_insert_with(|| VecDeque::with_capacity(cap));
            Self::push_capped(q, cap, p.value);
        }
        for t in &s.sensors.temperatures {
            let key = format!("temp:{}", t.label);
            let q = self.sensor_series.entry(key).or_insert_with(|| VecDeque::with_capacity(cap));
            Self::push_capped(q, cap, t.value);
        }
        for t in &s.sensors.raw_temperatures {
            let key = format!("raw:{}", t.label);
            let q = self.sensor_series.entry(key).or_insert_with(|| VecDeque::with_capacity(cap));
            Self::push_capped(q, cap, t.value);
        }
        for v in &s.sensors.voltages {
            let key = format!("volt:{}", v.label);
            let q = self.sensor_series.entry(key).or_insert_with(|| VecDeque::with_capacity(cap));
            Self::push_capped(q, cap, v.value);
        }
        for cu in &s.sensors.currents {
            let key = format!("curr:{}", cu.label);
            let q = self.sensor_series.entry(key).or_insert_with(|| VecDeque::with_capacity(cap));
            Self::push_capped(q, cap, cu.value);
        }
        // Per-drive rolling activity (read + write bytes/sec)
        for vol in &s.disks.volumes {
            let key = format!("disk_vol:{}", vol.mount_point);
            let q = self.sensor_series.entry(key).or_insert_with(|| VecDeque::with_capacity(cap));
            Self::push_capped(q, cap, vol.read_bytes_per_sec + vol.write_bytes_per_sec);
        }
    }
}

pub struct TelemetryCollector {
    cpu: CpuCollector,
    gpu: GpuCollector,
    memory: MemoryCollector,
    disks: DiskCollector,
    network: NetworkCollector,
    sensors: SensorCollector,
    processes: ProcessCollector,
    weather_svc: BackgroundWeatherService,
    last_sample: Instant,
    pub history: TelemetryHistory,
}

impl TelemetryCollector {
    pub fn new(history_len: usize) -> Self {
        Self::with_options(history_len, None, "1.1.1.1".to_string())
    }

    pub fn with_options(
        history_len: usize,
        custom_location: Option<(String, f64, f64)>,
        ping_host: String,
    ) -> Self {
        let network = NetworkCollector::new();
        network.set_ping_host(ping_host);
        Self {
            cpu: CpuCollector::new(),
            gpu: GpuCollector::new(),
            memory: MemoryCollector::new(),
            disks: DiskCollector::new(),
            network,
            sensors: SensorCollector::new(),
            processes: ProcessCollector::new(),
            weather_svc: BackgroundWeatherService::new(custom_location),
            last_sample: Instant::now(),
            history: TelemetryHistory::new(history_len),
        }
    }

    pub fn set_fan_preset(&self, preset: &str) -> Result<String, String> {
        self.sensors.set_fan_preset(preset)
    }

    pub fn set_ping_host(&self, host: String) {
        self.network.set_ping_host(host);
    }

    pub fn set_weather_location(&self, loc: Option<(String, f64, f64)>) {
        self.weather_svc.set_location(loc);
    }

    pub fn sample(&mut self) -> TelemetrySnapshot {
        let now = Instant::now();
        let dt = now.duration_since(self.last_sample).as_secs_f64();
        self.last_sample = now;

        let (weather, public_ip) = self.weather_svc.poll();
        let (lat, lon) = if weather.latitude != 0.0 || weather.longitude != 0.0 {
            (weather.latitude, weather.longitude)
        } else {
            (37.3230, -122.0322)
        };
        let astronomy = compute_astronomy(lat, lon);

        let mut snap = TelemetrySnapshot {
            timestamp: Utc::now(),
            cpu: self.cpu.sample(),
            gpu: self.gpu.sample(dt),
            memory: self.memory.sample(dt),
            disks: self.disks.sample(dt),
            network: self.network.sample(dt, public_ip),
            sensors: self.sensors.sample(),
            battery: sample_battery(),
            bluetooth: sample_bluetooth_batteries(),
            weather,
            astronomy,
            processes: self.processes.sample(dt, 16),
            insights: SystemInsights::default(),
        };
        snap.insights = analyze_snapshot(&snap);
        self.history.record(&snap);
        snap
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn collects_live_macos_snapshot() {
        let mut collector = TelemetryCollector::new(32);
        thread::sleep(Duration::from_millis(120));
        let snap = collector.sample();
        assert!(snap.cpu.logical_cores >= 1);
        assert!(snap.memory.total_bytes > 0);
        assert!(!snap.disks.volumes.is_empty());
        assert!(snap.processes.total_processes > 0);
        assert!(snap.astronomy.sunrise.is_some());
        assert_eq!(collector.history.cpu.len(), 1);
    }
}
