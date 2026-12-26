use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HourlyForecast {
    pub hour_label: String,
    pub temp_c: f64,
    pub precip_prob: i32,
    pub wmo_code: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DailyForecast {
    pub day_label: String,
    pub temp_min_c: f64,
    pub temp_max_c: f64,
    pub precip_prob: i32,
    pub wmo_code: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WeatherStats {
    pub available: bool,
    pub location_name: String,
    pub latitude: f64,
    pub longitude: f64,
    pub temp_c: f64,
    pub feels_like_c: f64,
    pub condition: String,
    pub wmo_code: i32,
    pub is_day: bool,
    pub humidity_pct: i32,
    pub wind_kmh: f64,
    pub wind_dir_deg: i32,
    pub uv_index: f64,
    pub pressure_hpa: f64,
    pub high_c: f64,
    pub low_c: f64,
    pub hourly: Vec<HourlyForecast>,
    pub daily: Vec<DailyForecast>,
    pub updated_at: Option<DateTime<Utc>>,
}

pub fn wmo_condition_label(code: i32) -> &'static str {
    match code {
        0 => "Clear Sky",
        1 => "Mainly Clear",
        2 => "Partly Cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51 | 53 | 55 => "Drizzle",
        56 | 57 => "Freezing Drizzle",
        61 | 63 | 65 => "Rain",
        66 | 67 => "Freezing Rain",
        71 | 73 | 75 | 77 => "Snow",
        80 | 81 | 82 => "Rain Showers",
        85 | 86 => "Snow Showers",
        95 => "Thunderstorm",
        96 | 99 => "Thunderstorm + Hail",
        _ => "Cloudy",
    }
}

pub fn wmo_icon_symbol(code: i32, is_day: bool) -> &'static str {
    match code {
        0 | 1 => {
            if is_day {
                "☀"
            } else {
                "☾"
            }
        }
        2 => {
            if is_day {
                "⛅"
            } else {
                "☁"
            }
        }
        3 | 45 | 48 => "☁",
        51..=67 | 80..=82 => "🌧",
        71..=77 | 85..=86 => "❄",
        95..=99 => "⚡",
        _ => "☁",
    }
}

#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
fn curl_json(url: &str, timeout_secs: u64) -> Option<serde_json::Value> {
    #[cfg(target_os = "windows")]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new("curl.exe");
        c.creation_flags(0x0800_0000);
        c
    };
    #[cfg(not(target_os = "windows"))]
    let mut cmd = Command::new("/usr/bin/curl");

    let out = cmd
        .args([
            "-fsSL",
            "--max-time",
            &timeout_secs.to_string(),
            "-H",
            "User-Agent: OStatMenus/0.2",
            url,
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    serde_json::from_slice(&out.stdout).ok()
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
fn curl_json(_url: &str, _timeout_secs: u64) -> Option<serde_json::Value> {
    None
}

pub fn detect_location_via_ip() -> Option<(String, f64, f64, String)> {
    // Uses ipwho.is (no key required) to detect city, lat/lon, and public IP
    if let Some(v) = curl_json("https://ipwho.is/", 5) {
        let success = v.get("success").and_then(|x| x.as_bool()).unwrap_or(false);
        if success {
            let city = v
                .get("city")
                .and_then(|x| x.as_str())
                .unwrap_or("Local")
                .to_string();
            let lat = v.get("latitude").and_then(|x| x.as_f64())?;
            let lon = v.get("longitude").and_then(|x| x.as_f64())?;
            let ip = v
                .get("ip")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            return Some((city, lat, lon, ip));
        }
    }
    None
}

pub fn fetch_open_meteo(location_name: &str, lat: f64, lon: f64) -> Option<WeatherStats> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat:.4}&longitude={lon:.4}\
         &current=temperature_2m,relative_humidity_2m,apparent_temperature,is_day,weather_code,pressure_msl,wind_speed_10m,wind_direction_10m\
         &hourly=temperature_2m,precipitation_probability,weather_code\
         &daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,uv_index_max\
         &forecast_days=7&timezone=auto"
    );
    let v = curl_json(&url, 6)?;
    let cur = v.get("current")?;
    let temp_c = cur.get("temperature_2m")?.as_f64()?;
    let feels_like_c = cur
        .get("apparent_temperature")
        .and_then(|x| x.as_f64())
        .unwrap_or(temp_c);
    let humidity_pct = cur
        .get("relative_humidity_2m")
        .and_then(|x| x.as_i64())
        .unwrap_or(0) as i32;
    let is_day = cur.get("is_day").and_then(|x| x.as_i64()).unwrap_or(1) == 1;
    let wmo_code = cur.get("weather_code").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
    let pressure_hpa = cur
        .get("pressure_msl")
        .and_then(|x| x.as_f64())
        .unwrap_or(1013.0);
    let wind_kmh = cur
        .get("wind_speed_10m")
        .and_then(|x| x.as_f64())
        .unwrap_or(0.0);
    let wind_dir_deg = cur
        .get("wind_direction_10m")
        .and_then(|x| x.as_i64())
        .unwrap_or(0) as i32;

    // Parse hourly (next 12 entries from current hour)
    let mut hourly = Vec::new();
    if let (Some(times), Some(temps), Some(probs), Some(codes)) = (
        v.pointer("/hourly/time").and_then(|x| x.as_array()),
        v.pointer("/hourly/temperature_2m").and_then(|x| x.as_array()),
        v.pointer("/hourly/precipitation_probability")
            .and_then(|x| x.as_array()),
        v.pointer("/hourly/weather_code").and_then(|x| x.as_array()),
    ) {
        let cur_time_prefix = cur
            .get("time")
            .and_then(|x| x.as_str())
            .map(|s| &s[..s.len().min(13)])
            .unwrap_or("");
        let start_idx = times
            .iter()
            .position(|t| {
                t.as_str()
                    .map(|s| s.starts_with(cur_time_prefix))
                    .unwrap_or(false)
            })
            .unwrap_or(0);
        for i in start_idx..(start_idx + 12).min(times.len()) {
            let tstr = times[i].as_str().unwrap_or("");
            let hour_label = tstr.get(11..16).unwrap_or(tstr).to_string();
            hourly.push(HourlyForecast {
                hour_label,
                temp_c: temps.get(i).and_then(|x| x.as_f64()).unwrap_or(temp_c),
                precip_prob: probs.get(i).and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                wmo_code: codes.get(i).and_then(|x| x.as_i64()).unwrap_or(0) as i32,
            });
        }
    }

    // Parse daily (7 days)
    let mut daily = Vec::new();
    let mut high_c = temp_c;
    let mut low_c = temp_c;
    let mut uv_index = 0.0;
    if let (Some(times), Some(maxs), Some(mins), Some(probs), Some(codes)) = (
        v.pointer("/daily/time").and_then(|x| x.as_array()),
        v.pointer("/daily/temperature_2m_max")
            .and_then(|x| x.as_array()),
        v.pointer("/daily/temperature_2m_min")
            .and_then(|x| x.as_array()),
        v.pointer("/daily/precipitation_probability_max")
            .and_then(|x| x.as_array()),
        v.pointer("/daily/weather_code").and_then(|x| x.as_array()),
    ) {
        if let Some(uvs) = v
            .pointer("/daily/uv_index_max")
            .and_then(|x| x.as_array())
        {
            uv_index = uvs.first().and_then(|x| x.as_f64()).unwrap_or(0.0);
        }
        high_c = maxs.first().and_then(|x| x.as_f64()).unwrap_or(temp_c);
        low_c = mins.first().and_then(|x| x.as_f64()).unwrap_or(temp_c);

        for i in 0..times.len().min(7) {
            let dstr = times[i].as_str().unwrap_or("");
            let day_label = if i == 0 {
                "Today".to_string()
            } else if let Ok(nd) = chrono::NaiveDate::parse_from_str(dstr, "%Y-%m-%d") {
                nd.format("%a").to_string()
            } else {
                dstr.to_string()
            };
            daily.push(DailyForecast {
                day_label,
                temp_min_c: mins.get(i).and_then(|x| x.as_f64()).unwrap_or(low_c),
                temp_max_c: maxs.get(i).and_then(|x| x.as_f64()).unwrap_or(high_c),
                precip_prob: probs.get(i).and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                wmo_code: codes.get(i).and_then(|x| x.as_i64()).unwrap_or(0) as i32,
            });
        }
    }

    Some(WeatherStats {
        available: true,
        location_name: location_name.to_string(),
        latitude: lat,
        longitude: lon,
        temp_c,
        feels_like_c,
        condition: wmo_condition_label(wmo_code).to_string(),
        wmo_code,
        is_day,
        humidity_pct,
        wind_kmh,
        wind_dir_deg,
        uv_index,
        pressure_hpa,
        high_c,
        low_c,
        hourly,
        daily,
        updated_at: Some(Utc::now()),
    })
}

/// Non-blocking cached background fetcher for Weather + Geolocation + Public IP.
pub struct BackgroundWeatherService {
    state: Arc<Mutex<BgWeatherState>>,
}

struct BgWeatherState {
    weather: WeatherStats,
    public_ip: Option<String>,
    last_refresh: Option<Instant>,
    in_flight: bool,
    custom_location: Option<(String, f64, f64)>,
}

impl BackgroundWeatherService {
    pub fn new(custom_location: Option<(String, f64, f64)>) -> Self {
        Self {
            state: Arc::new(Mutex::new(BgWeatherState {
                weather: WeatherStats::default(),
                public_ip: None,
                last_refresh: None,
                in_flight: false,
                custom_location,
            })),
        }
    }

    pub fn set_location(&self, custom: Option<(String, f64, f64)>) {
        if let Ok(mut g) = self.state.lock() {
            g.custom_location = custom;
            g.last_refresh = None;
        }
    }

    /// Returns cached weather & public IP immediately and spawns a background refresh every 15 minutes.
    pub fn poll(&self) -> (WeatherStats, Option<String>) {
        let should_spawn = {
            let Ok(mut g) = self.state.lock() else {
                return (WeatherStats::default(), None);
            };
            let stale = g
                .last_refresh
                .map(|t| t.elapsed() >= Duration::from_secs(900))
                .unwrap_or(true);
            if stale && !g.in_flight {
                g.in_flight = true;
                true
            } else {
                false
            }
        };

        if should_spawn {
            let st = Arc::clone(&self.state);
            std::thread::spawn(move || {
                let custom = st.lock().ok().and_then(|g| g.custom_location.clone());
                let detected = detect_location_via_ip();
                let (city, lat, lon, pub_ip) = match (custom, detected) {
                    (Some((c, la, lo)), Some((_, _, _, ip))) => (c, la, lo, Some(ip)),
                    (Some((c, la, lo)), None) => (c, la, lo, None),
                    (None, Some((c, la, lo, ip))) => (c, la, lo, Some(ip)),
                    (None, None) => ("Cupertino".to_string(), 37.3230, -122.0322, None),
                };
                let weather = fetch_open_meteo(&city, lat, lon);
                if let Ok(mut g) = st.lock() {
                    if let Some(ip) = pub_ip {
                        if !ip.is_empty() {
                            g.public_ip = Some(ip);
                        }
                    }
                    if let Some(w) = weather {
                        g.weather = w;
                    } else if g.weather.latitude == 0.0 && g.weather.longitude == 0.0 {
                        g.weather.location_name = city;
                        g.weather.latitude = lat;
                        g.weather.longitude = lon;
                    }
                    g.last_refresh = Some(Instant::now());
                    g.in_flight = false;
                }
            });
        }

        if let Ok(g) = self.state.lock() {
            (g.weather.clone(), g.public_ip.clone())
        } else {
            (WeatherStats::default(), None)
        }
    }
}
