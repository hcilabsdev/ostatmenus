mod sqlite_ffi;

use std::collections::HashMap;
use std::path::Path;

use ostat_core::TelemetrySnapshot;
use serde::{Deserialize, Serialize};
use sqlite_ffi::SqliteConn;

/// Multi-table SQLite time-series schema for 30-day telemetry retention and rollups.
const SCHEMA_SQL: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
CREATE TABLE IF NOT EXISTS cpu (time INTEGER, interval INTEGER, user INTEGER, system INTEGER);
CREATE TABLE IF NOT EXISTS load (time INTEGER, interval INTEGER, one DOUBLE, five DOUBLE, fifteen DOUBLE);
CREATE TABLE IF NOT EXISTS memory (time INTEGER, interval INTEGER, pressure INTEGER, wired INTEGER, app INTEGER, compressed INTEGER, total INTEGER);
CREATE TABLE IF NOT EXISTS swap (time INTEGER, interval INTEGER, swap DOUBLE);
CREATE TABLE IF NOT EXISTS sensorsmap (key TEXT);
CREATE TABLE IF NOT EXISTS sensors (time INTEGER, interval INTEGER, key INTEGER, value DOUBLE, peak DOUBLE);
CREATE TABLE IF NOT EXISTS networkmap (key TEXT);
CREATE TABLE IF NOT EXISTS network (time INTEGER, interval INTEGER, key INTEGER, upload INTEGER, download INTEGER, uploadpeak INTEGER, downloadpeak INTEGER);
CREATE TABLE IF NOT EXISTS batterymap (key TEXT);
CREATE TABLE IF NOT EXISTS battery (time INTEGER, interval INTEGER, key INTEGER, percentage DOUBLE, source DOUBLE);
CREATE TABLE IF NOT EXISTS diskactivitymap (key TEXT);
CREATE TABLE IF NOT EXISTS diskactivity (time INTEGER, interval INTEGER, key INTEGER, read INTEGER, write INTEGER, readpeak INTEGER, writepeak INTEGER);
CREATE TABLE IF NOT EXISTS gpumap (key TEXT);
CREATE TABLE IF NOT EXISTS gpu (time INTEGER, interval INTEGER, key INTEGER, processor INTEGER, memory INTEGER);
CREATE INDEX IF NOT EXISTS idx_cpu_time ON cpu(time);
CREATE INDEX IF NOT EXISTS idx_mem_time ON memory(time);
CREATE INDEX IF NOT EXISTS idx_net_time ON network(time);
CREATE INDEX IF NOT EXISTS idx_disk_time ON diskactivity(time);
CREATE INDEX IF NOT EXISTS idx_sens_time ON sensors(time);
CREATE INDEX IF NOT EXISTS idx_bat_time ON battery(time);
CREATE INDEX IF NOT EXISTS idx_gpu_time ON gpu(time);
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HistoryRange {
    Live,
    OneHour,
    TwentyFourHours,
    SevenDays,
    ThirtyDays,
}

impl HistoryRange {
    pub fn window_secs(self) -> i64 {
        match self {
            HistoryRange::Live => 120,
            HistoryRange::OneHour => 3_600,
            HistoryRange::TwentyFourHours => 86_400,
            HistoryRange::SevenDays => 7 * 86_400,
            HistoryRange::ThirtyDays => 30 * 86_400,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            HistoryRange::Live => "Live",
            HistoryRange::OneHour => "1h",
            HistoryRange::TwentyFourHours => "24h",
            HistoryRange::SevenDays => "7d",
            HistoryRange::ThirtyDays => "30d",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuHistoryRow {
    pub time: i64,
    pub user: i64,
    pub system: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryHistoryRow {
    pub time: i64,
    pub pressure: i64,
    pub wired: i64,
    pub app: i64,
    pub compressed: i64,
    pub total: i64,
}

pub struct HistoryStore {
    conn: SqliteConn,
    key_cache: HashMap<(String, String), i64>,
}

impl HistoryStore {
    pub fn open(path: &Path) -> Result<Self, String> {
        let conn = SqliteConn::open(path)?;
        conn.exec_batch(SCHEMA_SQL)?;
        Ok(Self {
            conn,
            key_cache: HashMap::new(),
        })
    }

    pub fn open_in_memory() -> Result<Self, String> {
        let conn = SqliteConn::open_in_memory()?;
        conn.exec_batch(SCHEMA_SQL)?;
        Ok(Self {
            conn,
            key_cache: HashMap::new(),
        })
    }

    fn resolve_map_key(&mut self, table: &str, key: &str) -> Result<i64, String> {
        let cache_key = (table.to_string(), key.to_string());
        if let Some(&id) = self.key_cache.get(&cache_key) {
            return Ok(id);
        }

        let sel = format!("SELECT rowid FROM {table} WHERE key = ? LIMIT 1");
        {
            let mut st = self.conn.prepare(&sel)?;
            st.bind_text(1, key)?;
            if st.step_row()? {
                let id = st.col_i64(0);
                self.key_cache.insert(cache_key, id);
                return Ok(id);
            }
        }

        let ins = format!("INSERT INTO {table} (key) VALUES (?)");
        {
            let mut st = self.conn.prepare(&ins)?;
            st.bind_text(1, key)?;
            st.execute()?;
        }
        let id = self.conn.last_insert_rowid();
        self.key_cache.insert(cache_key, id);
        Ok(id)
    }

    pub fn record_snapshot(
        &mut self,
        snap: &TelemetrySnapshot,
        interval_secs: i64,
    ) -> Result<(), String> {
        let ts = snap.timestamp.timestamp();

        {
            let mut st = self
                .conn
                .prepare("INSERT INTO cpu (time, interval, user, system) VALUES (?, ?, ?, ?)")?;
            st.bind_i64(1, ts)?;
            st.bind_i64(2, interval_secs)?;
            st.bind_i64(3, snap.cpu.user_pct.round() as i64)?;
            st.bind_i64(4, snap.cpu.system_pct.round() as i64)?;
            st.execute()?;
        }
        {
            let mut st = self.conn.prepare(
                "INSERT INTO load (time, interval, one, five, fifteen) VALUES (?, ?, ?, ?, ?)",
            )?;
            st.bind_i64(1, ts)?;
            st.bind_i64(2, interval_secs)?;
            st.bind_f64(3, snap.cpu.load_1m)?;
            st.bind_f64(4, snap.cpu.load_5m)?;
            st.bind_f64(5, snap.cpu.load_15m)?;
            st.execute()?;
        }
        {
            let mut st = self.conn.prepare(
                "INSERT INTO memory (time, interval, pressure, wired, app, compressed, total) VALUES (?, ?, ?, ?, ?, ?, ?)",
            )?;
            st.bind_i64(1, ts)?;
            st.bind_i64(2, interval_secs)?;
            st.bind_i64(3, snap.memory.pressure_pct.round() as i64)?;
            st.bind_i64(4, snap.memory.wired_bytes as i64)?;
            st.bind_i64(5, snap.memory.app_bytes as i64)?;
            st.bind_i64(6, snap.memory.compressed_bytes as i64)?;
            st.bind_i64(7, snap.memory.total_bytes as i64)?;
            st.execute()?;
        }
        {
            let mut st = self
                .conn
                .prepare("INSERT INTO swap (time, interval, swap) VALUES (?, ?, ?)")?;
            st.bind_i64(1, ts)?;
            st.bind_i64(2, interval_secs)?;
            st.bind_f64(3, snap.memory.swap_used_bytes as f64)?;
            st.execute()?;
        }
        if let Some(dev) = snap.gpu.devices.first() {
            let key_id = self.resolve_map_key("gpumap", &dev.name)?;
            let mut st = self.conn.prepare(
                "INSERT INTO gpu (time, interval, key, processor, memory) VALUES (?, ?, ?, ?, ?)",
            )?;
            st.bind_i64(1, ts)?;
            st.bind_i64(2, interval_secs)?;
            st.bind_i64(3, key_id)?;
            st.bind_i64(4, dev.device_utilization_pct.round() as i64)?;
            st.bind_i64(5, dev.in_use_memory_bytes as i64)?;
            st.execute()?;
        }
        {
            let net_key = snap.network.primary_interface.as_deref().unwrap_or("all");
            let key_id = self.resolve_map_key("networkmap", net_key)?;
            let up = snap.network.total_tx_bytes_per_sec.round() as i64;
            let down = snap.network.total_rx_bytes_per_sec.round() as i64;
            let mut st = self.conn.prepare(
                "INSERT INTO network (time, interval, key, upload, download, uploadpeak, downloadpeak) VALUES (?, ?, ?, ?, ?, ?, ?)",
            )?;
            st.bind_i64(1, ts)?;
            st.bind_i64(2, interval_secs)?;
            st.bind_i64(3, key_id)?;
            st.bind_i64(4, up)?;
            st.bind_i64(5, down)?;
            st.bind_i64(6, up)?;
            st.bind_i64(7, down)?;
            st.execute()?;
        }
        {
            let key_id = self.resolve_map_key("diskactivitymap", "all")?;
            let r = snap.disks.activity.read_bytes_per_sec.round() as i64;
            let w = snap.disks.activity.write_bytes_per_sec.round() as i64;
            let mut st = self.conn.prepare(
                "INSERT INTO diskactivity (time, interval, key, read, write, readpeak, writepeak) VALUES (?, ?, ?, ?, ?, ?, ?)",
            )?;
            st.bind_i64(1, ts)?;
            st.bind_i64(2, interval_secs)?;
            st.bind_i64(3, key_id)?;
            st.bind_i64(4, r)?;
            st.bind_i64(5, w)?;
            st.bind_i64(6, r)?;
            st.bind_i64(7, w)?;
            st.execute()?;
        }
        if let Some(temp) = snap.sensors.cpu_temp_c {
            let key_id = self.resolve_map_key("sensorsmap", "cpu_temp")?;
            let mut st = self.conn.prepare(
                "INSERT INTO sensors (time, interval, key, value, peak) VALUES (?, ?, ?, ?, ?)",
            )?;
            st.bind_i64(1, ts)?;
            st.bind_i64(2, interval_secs)?;
            st.bind_i64(3, key_id)?;
            st.bind_f64(4, temp)?;
            st.bind_f64(5, temp)?;
            st.execute()?;
        }
        if snap.battery.present {
            let key_id = self.resolve_map_key("batterymap", "internal")?;
            let mut st = self.conn.prepare(
                "INSERT INTO battery (time, interval, key, percentage, source) VALUES (?, ?, ?, ?, ?)",
            )?;
            st.bind_i64(1, ts)?;
            st.bind_i64(2, interval_secs)?;
            st.bind_i64(3, key_id)?;
            st.bind_f64(4, snap.battery.percentage)?;
            st.bind_f64(5, if snap.battery.external_connected { 1.0 } else { 0.0 })?;
            st.execute()?;
        }

        Ok(())
    }

    pub fn recent_cpu(&self, limit: i64) -> Result<Vec<CpuHistoryRow>, String> {
        let mut st = self
            .conn
            .prepare("SELECT time, user, system FROM cpu ORDER BY time DESC LIMIT ?")?;
        st.bind_i64(1, limit)?;
        let mut rows = Vec::new();
        while st.step_row()? {
            rows.push(CpuHistoryRow {
                time: st.col_i64(0),
                user: st.col_i64(1),
                system: st.col_i64(2),
            });
        }
        rows.reverse();
        Ok(rows)
    }

    pub fn query_cpu_series(&self, range: HistoryRange, now_unix: i64, buckets: i64) -> Vec<(f64, f64)> {
        let window = range.window_secs();
        let start = now_unix - window;
        let step = (window / buckets.max(1)).max(1);
        let sql = "SELECT (time / ?) AS b, AVG(user), AVG(system) FROM cpu WHERE time >= ? GROUP BY b ORDER BY b ASC";
        let Ok(mut st) = self.conn.prepare(sql) else {
            return Vec::new();
        };
        if st.bind_i64(1, step).is_err() || st.bind_i64(2, start).is_err() {
            return Vec::new();
        }
        let mut out = Vec::new();
        while let Ok(true) = st.step_row() {
            out.push((st.col_f64(1), st.col_f64(2)));
        }
        out
    }

    pub fn query_memory_pressure_series(&self, range: HistoryRange, now_unix: i64, buckets: i64) -> Vec<f64> {
        let window = range.window_secs();
        let start = now_unix - window;
        let step = (window / buckets.max(1)).max(1);
        let sql = "SELECT (time / ?) AS b, AVG(pressure) FROM memory WHERE time >= ? GROUP BY b ORDER BY b ASC";
        let Ok(mut st) = self.conn.prepare(sql) else {
            return Vec::new();
        };
        if st.bind_i64(1, step).is_err() || st.bind_i64(2, start).is_err() {
            return Vec::new();
        }
        let mut out = Vec::new();
        while let Ok(true) = st.step_row() {
            out.push(st.col_f64(1));
        }
        out
    }

    pub fn query_network_series(&self, range: HistoryRange, now_unix: i64, buckets: i64) -> Vec<(f64, f64)> {
        let window = range.window_secs();
        let start = now_unix - window;
        let step = (window / buckets.max(1)).max(1);
        let sql = "SELECT (time / ?) AS b, AVG(download), AVG(upload) FROM network WHERE time >= ? GROUP BY b ORDER BY b ASC";
        let Ok(mut st) = self.conn.prepare(sql) else {
            return Vec::new();
        };
        if st.bind_i64(1, step).is_err() || st.bind_i64(2, start).is_err() {
            return Vec::new();
        }
        let mut out = Vec::new();
        while let Ok(true) = st.step_row() {
            out.push((st.col_f64(1), st.col_f64(2)));
        }
        out
    }

    pub fn query_disk_series(&self, range: HistoryRange, now_unix: i64, buckets: i64) -> Vec<(f64, f64)> {
        let window = range.window_secs();
        let start = now_unix - window;
        let step = (window / buckets.max(1)).max(1);
        let sql = "SELECT (time / ?) AS b, AVG(read), AVG(write) FROM diskactivity WHERE time >= ? GROUP BY b ORDER BY b ASC";
        let Ok(mut st) = self.conn.prepare(sql) else {
            return Vec::new();
        };
        if st.bind_i64(1, step).is_err() || st.bind_i64(2, start).is_err() {
            return Vec::new();
        }
        let mut out = Vec::new();
        while let Ok(true) = st.step_row() {
            out.push((st.col_f64(1), st.col_f64(2)));
        }
        out
    }

    pub fn query_temp_series(&self, range: HistoryRange, now_unix: i64, buckets: i64) -> Vec<f64> {
        let window = range.window_secs();
        let start = now_unix - window;
        let step = (window / buckets.max(1)).max(1);
        let sql = "SELECT (time / ?) AS b, AVG(value) FROM sensors WHERE time >= ? GROUP BY b ORDER BY b ASC";
        let Ok(mut st) = self.conn.prepare(sql) else {
            return Vec::new();
        };
        if st.bind_i64(1, step).is_err() || st.bind_i64(2, start).is_err() {
            return Vec::new();
        }
        let mut out = Vec::new();
        while let Ok(true) = st.step_row() {
            out.push(st.col_f64(1));
        }
        out
    }

    pub fn query_battery_series(&self, range: HistoryRange, now_unix: i64, buckets: i64) -> Vec<f64> {
        let window = range.window_secs();
        let start = now_unix - window;
        let step = (window / buckets.max(1)).max(1);
        let sql = "SELECT (time / ?) AS b, AVG(percentage) FROM battery WHERE time >= ? GROUP BY b ORDER BY b ASC";
        let Ok(mut st) = self.conn.prepare(sql) else {
            return Vec::new();
        };
        if st.bind_i64(1, step).is_err() || st.bind_i64(2, start).is_err() {
            return Vec::new();
        }
        let mut out = Vec::new();
        while let Ok(true) = st.step_row() {
            out.push(st.col_f64(1));
        }
        out
    }

    pub fn prune_older_than(&self, cutoff_unix: i64) -> Result<(), String> {
        for table in [
            "cpu",
            "load",
            "memory",
            "swap",
            "sensors",
            "network",
            "battery",
            "diskactivity",
            "gpu",
        ] {
            let sql = format!("DELETE FROM {table} WHERE time < ?");
            let mut st = self.conn.prepare(&sql)?;
            st.bind_i64(1, cutoff_unix)?;
            st.execute()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ostat_core::TelemetryCollector;

    #[test]
    fn records_and_queries_multi_range_rollups() {
        let mut store = HistoryStore::open_in_memory().expect("open in-memory db");
        let mut collector = TelemetryCollector::new(8);
        let snap = collector.sample();
        store.record_snapshot(&snap, 2).expect("record snapshot");
        let now = snap.timestamp.timestamp();
        assert_eq!(store.recent_cpu(10).expect("cpu").len(), 1);
        assert_eq!(store.query_cpu_series(HistoryRange::OneHour, now, 60).len(), 1);
        assert_eq!(
            store
                .query_memory_pressure_series(HistoryRange::TwentyFourHours, now, 60)
                .len(),
            1
        );
        assert_eq!(
            store
                .query_network_series(HistoryRange::SevenDays, now, 60)
                .len(),
            1
        );
    }
}
