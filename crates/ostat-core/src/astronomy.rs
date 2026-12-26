use chrono::{DateTime, Datelike, Duration, Local, NaiveTime, TimeZone, Timelike, Utc};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AstronomyInfo {
    pub latitude: f64,
    pub longitude: f64,
    pub sunrise: Option<String>,
    pub sunset: Option<String>,
    pub solar_noon: Option<String>,
    pub civil_dawn: Option<String>,
    pub civil_dusk: Option<String>,
    pub golden_hour_evening: Option<String>,
    pub day_length_str: String,
    pub solar_altitude_deg: f64,
    pub solar_azimuth_deg: f64,
    pub is_daylight: bool,
    /// 24 hourly solar altitude values (degrees) for rendering the Sun altitude curve.
    pub solar_curve_24h: Vec<f64>,
    /// 24 hourly lunar altitude approximation (degrees) for the Astronomy sky chart.
    pub moon_curve_24h: Vec<f64>,
    pub moon_altitude_deg: f64,
    pub moon_azimuth_deg: f64,
    pub astro_dusk: Option<String>,
    pub astro_dawn: Option<String>,
    pub darkness_str: String,
    pub seeing_score: i32,
    pub transparency_label: String,
    /// 0.0 = New Moon, 0.25 = First Quarter, 0.5 = Full Moon, 0.75 = Last Quarter
    pub moon_phase: f64,
    pub moon_illumination_pct: f64,
    pub moon_age_days: f64,
    pub moon_phase_name: String,
}

fn to_julian_day(dt: DateTime<Utc>) -> f64 {
    let unix = dt.timestamp() as f64 + (dt.timestamp_subsec_nanos() as f64 / 1e9);
    unix / 86_400.0 + 2_440_587.5
}

fn sun_declination_and_eot(jd: f64) -> (f64, f64) {
    let n = jd - 2_451_545.0;
    let l = (280.460 + 0.985_647_4 * n).rem_euclid(360.0);
    let g = (357.528 + 0.985_600_3 * n).rem_euclid(360.0).to_radians();
    let lambda = (l + 1.915 * g.sin() + 0.020 * (2.0 * g).sin()).to_radians();
    let epsilon = (23.439 - 0.000_000_4 * n).to_radians();

    let sin_dec = epsilon.sin() * lambda.sin();
    let dec = sin_dec.asin();

    let ra = (epsilon.cos() * lambda.sin()).atan2(lambda.cos()).to_degrees().rem_euclid(360.0);
    let mut diff = l - ra;
    if diff > 180.0 {
        diff -= 360.0;
    } else if diff < -180.0 {
        diff += 360.0;
    }
    // Equation of time in minutes
    let eot_mins = 4.0 * diff;
    (dec, eot_mins)
}

fn solar_altitude_at(dt: DateTime<Utc>, lat_deg: f64, lon_deg: f64) -> f64 {
    let jd = to_julian_day(dt);
    let (dec, eot_mins) = sun_declination_and_eot(jd);
    let utc_mins =
        dt.hour() as f64 * 60.0 + dt.minute() as f64 + dt.second() as f64 / 60.0;
    let true_solar_mins = (utc_mins + eot_mins + 4.0 * lon_deg).rem_euclid(1440.0);
    let ha_deg = true_solar_mins / 4.0 - 180.0;
    let ha = ha_deg.to_radians();
    let lat = lat_deg.to_radians();
    let sin_alt = lat.sin() * dec.sin() + lat.cos() * dec.cos() * ha.cos();
    sin_alt.clamp(-1.0, 1.0).asin().to_degrees()
}

fn sun_event_local_mins(
    jd_noon: f64,
    lat_deg: f64,
    lon_deg: f64,
    tz_offset_mins: f64,
    zenith_deg: f64,
    is_sunrise: bool,
) -> Option<f64> {
    let (dec, eot_mins) = sun_declination_and_eot(jd_noon);
    let lat = lat_deg.to_radians();
    let cos_ha = (zenith_deg.to_radians().cos() / (lat.cos() * dec.cos()))
        - (lat.tan() * dec.tan());
    if !(-1.0..=1.0).contains(&cos_ha) {
        return None;
    }
    let ha_deg = cos_ha.acos().to_degrees();
    let solar_noon_mins = 720.0 - 4.0 * lon_deg - eot_mins + tz_offset_mins;
    let event = if is_sunrise {
        solar_noon_mins - 4.0 * ha_deg
    } else {
        solar_noon_mins + 4.0 * ha_deg
    };
    Some(event.rem_euclid(1440.0))
}

fn fmt_mins(mins: f64) -> String {
    let total = mins.round() as i64;
    let h = (total / 60).rem_euclid(24);
    let m = total.rem_euclid(60);
    format!("{h:02}:{m:02}")
}

pub fn compute_astronomy(lat_deg: f64, lon_deg: f64) -> AstronomyInfo {
    let now_local = Local::now();
    let now_utc = now_local.with_timezone(&Utc);
    let tz_offset_mins = now_local.offset().local_minus_utc() as f64 / 60.0;

    // Local noon today in UTC
    let noon_local = Local
        .with_ymd_and_hms(
            now_local.year(),
            now_local.month(),
            now_local.day(),
            12,
            0,
            0,
        )
        .single()
        .unwrap_or(now_local);
    let jd_noon = to_julian_day(noon_local.with_timezone(&Utc));
    let (_, eot_mins) = sun_declination_and_eot(jd_noon);
    let solar_noon_mins = (720.0 - 4.0 * lon_deg - eot_mins + tz_offset_mins).rem_euclid(1440.0);

    let sr = sun_event_local_mins(jd_noon, lat_deg, lon_deg, tz_offset_mins, 90.833, true);
    let ss = sun_event_local_mins(jd_noon, lat_deg, lon_deg, tz_offset_mins, 90.833, false);
    let dawn = sun_event_local_mins(jd_noon, lat_deg, lon_deg, tz_offset_mins, 96.0, true);
    let dusk = sun_event_local_mins(jd_noon, lat_deg, lon_deg, tz_offset_mins, 96.0, false);
    let golden = sun_event_local_mins(jd_noon, lat_deg, lon_deg, tz_offset_mins, 84.0, false);

    let day_length_str = match (sr, ss) {
        (Some(r), Some(s)) => {
            let diff = (s - r).rem_euclid(1440.0).round() as i64;
            format!("{}h {:02}m", diff / 60, diff % 60)
        }
        _ => "—".to_string(),
    };

    let solar_altitude_deg = solar_altitude_at(now_utc, lat_deg, lon_deg);
    let is_daylight = solar_altitude_deg > -0.833;
    let frac_day = (now_local.hour() as f64 * 60.0 + now_local.minute() as f64) / 1440.0;
    let solar_azimuth_deg = (frac_day * 360.0).rem_euclid(360.0);

    let astro_dawn = sun_event_local_mins(jd_noon, lat_deg, lon_deg, tz_offset_mins, 108.0, true);
    let astro_dusk = sun_event_local_mins(jd_noon, lat_deg, lon_deg, tz_offset_mins, 108.0, false);
    let darkness_str = match (astro_dusk, astro_dawn) {
        (Some(dk), Some(dw)) => {
            let mins = ((dw + 1440.0) - dk).rem_euclid(1440.0).round() as i64;
            format!("{} hours, {} minutes", mins / 60, mins % 60)
        }
        _ => "—".to_string(),
    };

    // 24-hour curve starting from local midnight
    let midnight_local = now_local
        .date_naive()
        .and_time(NaiveTime::from_hms_opt(0, 0, 0).unwrap());
    let start_local = Local
        .from_local_datetime(&midnight_local)
        .single()
        .unwrap_or(now_local);
    let mut solar_curve_24h = Vec::with_capacity(25);
    for h in 0..=24 {
        let t = (start_local + Duration::hours(h)).with_timezone(&Utc);
        solar_curve_24h.push(solar_altitude_at(t, lat_deg, lon_deg));
    }

    // Lunar phase using synodic month (29.53058867 days) from reference New Moon JD 2451550.1
    let jd_now = to_julian_day(now_utc);
    let synodic = 29.530_588_67;
    let moon_age_days = (jd_now - 2_451_550.1).rem_euclid(synodic);
    let moon_phase = moon_age_days / synodic;
    let moon_illumination_pct =
        ((1.0 - (2.0 * PI * moon_phase).cos()) * 0.5 * 100.0).clamp(0.0, 100.0);
    let moon_phase_name = match moon_phase {
        p if !(0.03..0.97).contains(&p) => "New Moon",
        p if p < 0.22 => "Waxing Crescent",
        p if p < 0.28 => "First Quarter",
        p if p < 0.47 => "Waxing Gibbous",
        p if p < 0.53 => "Full Moon",
        p if p < 0.72 => "Waning Gibbous",
        p if p < 0.78 => "Last Quarter",
        _ => "Waning Crescent",
    }
    .to_string();

    // Approximate lunar altitude curve shifted by synodic phase relative to the Sun
    let phase_shift_hours = moon_phase * 24.0;
    let mut moon_curve_24h = Vec::with_capacity(25);
    for h in 0..=24 {
        let shifted = (start_local + Duration::minutes(((h as f64 - phase_shift_hours) * 60.0) as i64))
            .with_timezone(&Utc);
        moon_curve_24h.push(solar_altitude_at(shifted, lat_deg, lon_deg) * 0.92);
    }
    let moon_now_utc = (now_local - Duration::minutes((phase_shift_hours * 60.0) as i64))
        .with_timezone(&Utc);
    let moon_altitude_deg = solar_altitude_at(moon_now_utc, lat_deg, lon_deg) * 0.92;
    let moon_azimuth_deg = ((frac_day - moon_phase).rem_euclid(1.0) * 360.0).rem_euclid(360.0);
    // Estimate seeing & transparency from lunar illumination (clear dark sky scores higher)
    let seeing_score = (88.0 - moon_illumination_pct * 0.18).round() as i32;
    let transparency_label = if seeing_score >= 78 {
        "Excellent"
    } else if seeing_score >= 65 {
        "Good"
    } else {
        "Fair"
    }
    .to_string();

    AstronomyInfo {
        latitude: lat_deg,
        longitude: lon_deg,
        sunrise: sr.map(fmt_mins),
        sunset: ss.map(fmt_mins),
        solar_noon: Some(fmt_mins(solar_noon_mins)),
        civil_dawn: dawn.map(fmt_mins),
        civil_dusk: dusk.map(fmt_mins),
        golden_hour_evening: golden.map(fmt_mins),
        day_length_str,
        solar_altitude_deg,
        solar_azimuth_deg,
        is_daylight,
        solar_curve_24h,
        moon_curve_24h,
        moon_altitude_deg,
        moon_azimuth_deg,
        astro_dusk: astro_dusk.map(fmt_mins),
        astro_dawn: astro_dawn.map(fmt_mins),
        darkness_str,
        seeing_score,
        transparency_label,
        moon_phase,
        moon_illumination_pct,
        moon_age_days,
        moon_phase_name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_valid_sun_and_moon() {
        let a = compute_astronomy(37.7749, -122.4194);
        assert!(a.sunrise.is_some());
        assert!(a.sunset.is_some());
        assert_eq!(a.solar_curve_24h.len(), 25);
        assert!((0.0..=100.0).contains(&a.moon_illumination_pct));
        assert!(!a.moon_phase_name.is_empty());
    }
}
