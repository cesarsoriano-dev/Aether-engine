use std::f64::consts::PI;
use std::time::Duration;

use aether_protocol::{DayPhase, SafeRelativePath, ThemeManifest, ThemeMode};
use serde::{Deserialize, Serialize};

pub const SOLAR_ZENITH_OFFICIAL_DEG: f64 = 90.833;
pub const SOLAR_OFFSET_MIN_MINUTES: i16 = -120;
pub const SOLAR_OFFSET_MAX_MINUTES: i16 = 120;
pub const DAY_PHASE_TWILIGHT_HALF_WINDOW_SECS: i64 = 1_800;
const SECONDS_PER_DAY: i64 = 86_400;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SolarCoordinates {
    pub latitude_deg: f64,
    pub longitude_deg: f64,
}

impl Default for SolarCoordinates {
    fn default() -> Self {
        Self {
            latitude_deg: 0.0,
            longitude_deg: 0.0,
        }
    }
}

impl SolarCoordinates {
    #[must_use]
    pub fn new(latitude_deg: f64, longitude_deg: f64) -> Option<Self> {
        if !latitude_deg.is_finite() || !longitude_deg.is_finite() {
            return None;
        }
        if !(-90.0..=90.0).contains(&latitude_deg) || !(-180.0..=180.0).contains(&longitude_deg) {
            return None;
        }
        Some(Self {
            latitude_deg,
            longitude_deg,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct SolarScheduleConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub coordinates: SolarCoordinates,
    #[serde(default)]
    pub offset_minutes: i16,
}

impl SolarScheduleConfig {
    #[must_use]
    pub const fn clamped_offset_secs(self) -> i64 {
        let clamped = if self.offset_minutes < SOLAR_OFFSET_MIN_MINUTES {
            SOLAR_OFFSET_MIN_MINUTES
        } else if self.offset_minutes > SOLAR_OFFSET_MAX_MINUTES {
            SOLAR_OFFSET_MAX_MINUTES
        } else {
            self.offset_minutes
        };
        (clamped as i64) * 60
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SolarDayTimes {
    Regular { sunrise_unix: i64, sunset_unix: i64 },
    PolarDay,
    PolarNight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SolarTransition {
    pub target_mode: ThemeMode,
    pub trigger_unix: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SolarEvaluation {
    pub current_mode: ThemeMode,
    pub next_transition: SolarTransition,
    pub today: SolarDayTimes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayPhaseTransition {
    pub target_phase: DayPhase,
    pub trigger_unix: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayPhaseEvaluation {
    pub current_phase: DayPhase,
    pub next_transition: DayPhaseTransition,
    pub today: SolarDayTimes,
}

#[must_use]
pub fn compute_solar_day_times(coords: SolarCoordinates, utc_day_number: i64) -> SolarDayTimes {
    let (year, day_of_year) = year_and_day_of_year_from_unix_day(utc_day_number);
    let days_in_year = if is_leap_year(year) { 366.0 } else { 365.0 };
    let gamma = (2.0 * PI / days_in_year) * f64::from(day_of_year.saturating_sub(1));

    let eqtime_min = 229.18
        * (0.000_075 + 0.001_868 * gamma.cos()
            - 0.032_077 * gamma.sin()
            - 0.014_615 * (2.0 * gamma).cos()
            - 0.040_849 * (2.0 * gamma).sin());

    let decl_rad = 0.006_918 - 0.399_912 * gamma.cos() + 0.070_257 * gamma.sin()
        - 0.006_758 * (2.0 * gamma).cos()
        + 0.000_907 * (2.0 * gamma).sin()
        - 0.002_697 * (3.0 * gamma).cos()
        + 0.001_480 * (3.0 * gamma).sin();

    let lat_rad = coords.latitude_deg.clamp(-89.999, 89.999).to_radians();
    let zenith_rad = SOLAR_ZENITH_OFFICIAL_DEG.to_radians();
    let cos_ha =
        (zenith_rad.cos() / (lat_rad.cos() * decl_rad.cos())) - (lat_rad.tan() * decl_rad.tan());

    if cos_ha < -1.0 {
        return SolarDayTimes::PolarDay;
    }
    if cos_ha > 1.0 {
        return SolarDayTimes::PolarNight;
    }

    let ha_deg = cos_ha.clamp(-1.0, 1.0).acos().to_degrees();
    let midnight_unix = utc_day_number.saturating_mul(SECONDS_PER_DAY);
    let sunrise_min = 720.0 - 4.0 * (coords.longitude_deg + ha_deg) - eqtime_min;
    let sunset_min = 720.0 - 4.0 * (coords.longitude_deg - ha_deg) - eqtime_min;

    let sunrise_unix = midnight_unix.saturating_add((sunrise_min * 60.0).round() as i64);
    let sunset_unix = midnight_unix.saturating_add((sunset_min * 60.0).round() as i64);

    SolarDayTimes::Regular {
        sunrise_unix,
        sunset_unix,
    }
}

#[must_use]
pub fn evaluate_solar_schedule(config: SolarScheduleConfig, now_unix: i64) -> SolarEvaluation {
    let base_day = now_unix.div_euclid(SECONDS_PER_DAY);
    let offset_secs = config.clamped_offset_secs();
    let today = apply_offset_to_day(
        compute_solar_day_times(config.coordinates, base_day),
        offset_secs,
    );

    let mut events = Vec::with_capacity(8);
    for delta in -1..=2 {
        let day_times = apply_offset_to_day(
            compute_solar_day_times(config.coordinates, base_day.saturating_add(delta)),
            offset_secs,
        );
        if let SolarDayTimes::Regular {
            sunrise_unix,
            sunset_unix,
        } = day_times
        {
            events.push(SolarTransition {
                target_mode: ThemeMode::Light,
                trigger_unix: sunrise_unix,
            });
            events.push(SolarTransition {
                target_mode: ThemeMode::Dark,
                trigger_unix: sunset_unix,
            });
        }
    }
    events.sort_by_key(|ev| ev.trigger_unix);

    let current_mode = events
        .iter()
        .rev()
        .find(|ev| ev.trigger_unix <= now_unix)
        .map_or_else(
            || match today {
                SolarDayTimes::PolarDay => ThemeMode::Light,
                SolarDayTimes::PolarNight | SolarDayTimes::Regular { .. } => ThemeMode::Dark,
            },
            |ev| ev.target_mode,
        );

    let next_transition = events
        .iter()
        .copied()
        .find(|ev| ev.trigger_unix > now_unix)
        .unwrap_or_else(|| {
            let next_midnight = (base_day.saturating_add(1)).saturating_mul(SECONDS_PER_DAY);
            SolarTransition {
                target_mode: current_mode,
                trigger_unix: next_midnight.max(now_unix.saturating_add(60)),
            }
        });

    SolarEvaluation {
        current_mode,
        next_transition,
        today,
    }
}

#[must_use]
pub fn duration_until_next_transition(evaluation: SolarEvaluation, now_unix: i64) -> Duration {
    let delta_secs = evaluation
        .next_transition
        .trigger_unix
        .saturating_sub(now_unix)
        .max(1);
    Duration::from_secs(delta_secs as u64)
}

#[must_use]
pub fn evaluate_day_phase(config: SolarScheduleConfig, now_unix: i64) -> DayPhaseEvaluation {
    let base_day = now_unix.div_euclid(SECONDS_PER_DAY);
    let offset_secs = config.clamped_offset_secs();
    let today = apply_offset_to_day(
        compute_solar_day_times(config.coordinates, base_day),
        offset_secs,
    );

    let mut events = Vec::with_capacity(16);
    for delta in -1..=2 {
        let day_times = apply_offset_to_day(
            compute_solar_day_times(config.coordinates, base_day.saturating_add(delta)),
            offset_secs,
        );
        if let SolarDayTimes::Regular {
            sunrise_unix,
            sunset_unix,
        } = day_times
        {
            let half = DAY_PHASE_TWILIGHT_HALF_WINDOW_SECS;
            let dawn_start = sunrise_unix.saturating_sub(half);
            let day_start = sunrise_unix.saturating_add(half);
            let dusk_start = sunset_unix.saturating_sub(half);
            let night_start = sunset_unix.saturating_add(half);

            events.push(DayPhaseTransition {
                target_phase: DayPhase::Dawn,
                trigger_unix: dawn_start,
            });
            if day_start < dusk_start {
                events.push(DayPhaseTransition {
                    target_phase: DayPhase::Day,
                    trigger_unix: day_start,
                });
            }
            events.push(DayPhaseTransition {
                target_phase: DayPhase::Dusk,
                trigger_unix: dusk_start,
            });
            events.push(DayPhaseTransition {
                target_phase: DayPhase::Night,
                trigger_unix: night_start,
            });
        }
    }
    events.sort_by_key(|ev| ev.trigger_unix);

    let current_phase = events
        .iter()
        .rev()
        .find(|ev| ev.trigger_unix <= now_unix)
        .map_or_else(
            || match today {
                SolarDayTimes::PolarDay => DayPhase::Day,
                SolarDayTimes::PolarNight | SolarDayTimes::Regular { .. } => DayPhase::Night,
            },
            |ev| ev.target_phase,
        );

    let next_transition = events
        .iter()
        .copied()
        .find(|ev| ev.trigger_unix > now_unix)
        .unwrap_or_else(|| {
            let next_midnight = (base_day.saturating_add(1)).saturating_mul(SECONDS_PER_DAY);
            DayPhaseTransition {
                target_phase: current_phase,
                trigger_unix: next_midnight.max(now_unix.saturating_add(60)),
            }
        });

    DayPhaseEvaluation {
        current_phase,
        next_transition,
        today,
    }
}

#[must_use]
pub fn duration_until_next_day_phase(evaluation: DayPhaseEvaluation, now_unix: i64) -> Duration {
    let delta_secs = evaluation
        .next_transition
        .trigger_unix
        .saturating_sub(now_unix)
        .max(1);
    Duration::from_secs(delta_secs as u64)
}

#[must_use]
pub fn select_dynamic_wallpaper_for_phase(
    manifest: &ThemeManifest,
    phase: DayPhase,
) -> SafeRelativePath {
    manifest.resolve_wallpaper_for_phase(phase).clone()
}

const fn apply_offset_to_day(times: SolarDayTimes, offset_secs: i64) -> SolarDayTimes {
    match times {
        SolarDayTimes::Regular {
            sunrise_unix,
            sunset_unix,
        } => SolarDayTimes::Regular {
            sunrise_unix: sunrise_unix.saturating_add(offset_secs),
            sunset_unix: sunset_unix.saturating_add(offset_secs),
        },
        other => other,
    }
}

const fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn year_and_day_of_year_from_unix_day(unix_day: i64) -> (i32, u16) {
    let z = unix_day.saturating_add(719_468);
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let mut year = (yoe as i64 + era * 400) as i32;
    let doy_mar = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy_mar + 2) / 153;
    let day = (doy_mar - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    if month <= 2 {
        year += 1;
    }

    let month_offsets: [u16; 12] = if is_leap_year(year) {
        [0, 31, 60, 91, 121, 152, 182, 213, 244, 274, 305, 335]
    } else {
        [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334]
    };
    let doy = month_offsets[(month.saturating_sub(1) as usize).min(11)] + (day as u16);
    (year, doy)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unix_from_ymd_hms(year: i32, month: u32, day: u32, hour: u32, min: u32) -> i64 {
        let adjusted_year = i64::from(year) - i64::from(month <= 2);
        let era = if adjusted_year >= 0 {
            adjusted_year
        } else {
            adjusted_year - 399
        } / 400;
        let yoe = (adjusted_year - era * 400) as u64;
        let m_adj = if month > 2 { month - 3 } else { month + 9 } as u64;
        let doy = (153 * m_adj + 2) / 5 + u64::from(day) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        let days = era * 146_097 + doe as i64 - 719_468;
        days * SECONDS_PER_DAY + i64::from(hour) * 3600 + i64::from(min) * 60
    }

    #[test]
    fn validates_solar_coordinates_bounds() {
        assert!(SolarCoordinates::new(91.0, 0.0).is_none());
        assert!(SolarCoordinates::new(-91.0, 0.0).is_none());
        assert!(SolarCoordinates::new(0.0, 181.0).is_none());
        assert!(SolarCoordinates::new(f64::NAN, 0.0).is_none());
        assert!(SolarCoordinates::new(-12.0464, -77.0428).is_some());
    }

    #[test]
    fn equinox_equator_sunrise_and_sunset_match_solar_noon() {
        let coords = SolarCoordinates {
            latitude_deg: 0.0,
            longitude_deg: -75.0,
        };
        let day = unix_from_ymd_hms(2026, 3, 21, 0, 0) / SECONDS_PER_DAY;
        let times = compute_solar_day_times(coords, day);
        assert!(matches!(times, SolarDayTimes::Regular { .. }));
        if let SolarDayTimes::Regular {
            sunrise_unix,
            sunset_unix,
        } = times
        {
            let expected_sunrise = unix_from_ymd_hms(2026, 3, 21, 11, 4);
            let expected_sunset = unix_from_ymd_hms(2026, 3, 21, 23, 10);
            assert!((sunrise_unix - expected_sunrise).abs() <= 600);
            assert!((sunset_unix - expected_sunset).abs() <= 600);
        }
    }

    #[test]
    fn london_summer_solstice_has_long_daylight() {
        let coords = SolarCoordinates {
            latitude_deg: 51.5074,
            longitude_deg: -0.1278,
        };
        let day = unix_from_ymd_hms(2026, 6, 21, 0, 0) / SECONDS_PER_DAY;
        let times = compute_solar_day_times(coords, day);
        assert!(matches!(times, SolarDayTimes::Regular { .. }));
        if let SolarDayTimes::Regular {
            sunrise_unix,
            sunset_unix,
        } = times
        {
            let daylight_hours = (sunset_unix - sunrise_unix) as f64 / 3600.0;
            assert!(daylight_hours > 16.0 && daylight_hours < 17.0);
        }
    }

    #[test]
    fn western_and_eastern_hemispheres_handle_utc_midnight_wraparound() {
        let la = SolarScheduleConfig {
            enabled: true,
            coordinates: SolarCoordinates {
                latitude_deg: 34.0522,
                longitude_deg: -118.2437,
            },
            offset_minutes: 0,
        };
        let la_late_afternoon_utc = unix_from_ymd_hms(2026, 6, 21, 1, 30);
        let la_eval = evaluate_solar_schedule(la, la_late_afternoon_utc);
        assert_eq!(la_eval.current_mode, ThemeMode::Light);
        assert_eq!(la_eval.next_transition.target_mode, ThemeMode::Dark);
        assert!(la_eval.next_transition.trigger_unix > la_late_afternoon_utc);
        assert!(duration_until_next_transition(la_eval, la_late_afternoon_utc).as_secs() < 10_800);

        let tokyo = SolarScheduleConfig {
            enabled: true,
            coordinates: SolarCoordinates {
                latitude_deg: 35.6762,
                longitude_deg: 139.6503,
            },
            offset_minutes: 0,
        };
        let tokyo_morning_utc = unix_from_ymd_hms(2026, 6, 21, 22, 0);
        let tokyo_eval = evaluate_solar_schedule(tokyo, tokyo_morning_utc);
        assert_eq!(tokyo_eval.current_mode, ThemeMode::Light);
        assert_eq!(tokyo_eval.next_transition.target_mode, ThemeMode::Dark);
        assert!(tokyo_eval.next_transition.trigger_unix > tokyo_morning_utc);
    }

    #[test]
    fn arctic_circle_detects_polar_day_and_polar_night() {
        let tromso = SolarCoordinates {
            latitude_deg: 69.6492,
            longitude_deg: 18.9553,
        };
        let summer_day = unix_from_ymd_hms(2026, 6, 21, 12, 0);
        let summer_eval = evaluate_solar_schedule(
            SolarScheduleConfig {
                enabled: true,
                coordinates: tromso,
                offset_minutes: 0,
            },
            summer_day,
        );
        assert_eq!(summer_eval.today, SolarDayTimes::PolarDay);
        assert_eq!(summer_eval.current_mode, ThemeMode::Light);

        let winter_day = unix_from_ymd_hms(2026, 12, 21, 12, 0);
        let winter_eval = evaluate_solar_schedule(
            SolarScheduleConfig {
                enabled: true,
                coordinates: tromso,
                offset_minutes: 0,
            },
            winter_day,
        );
        assert_eq!(winter_eval.today, SolarDayTimes::PolarNight);
        assert_eq!(winter_eval.current_mode, ThemeMode::Dark);
    }

    #[test]
    fn day_phase_transitions_cover_dawn_day_dusk_night_and_fallback()
    -> Result<(), aether_protocol::ProtocolError> {
        let cfg = SolarScheduleConfig {
            enabled: true,
            coordinates: SolarCoordinates {
                latitude_deg: 0.0,
                longitude_deg: 0.0,
            },
            offset_minutes: 0,
        };
        let day_num = unix_from_ymd_hms(2026, 3, 21, 0, 0) / SECONDS_PER_DAY;
        let times = compute_solar_day_times(cfg.coordinates, day_num);
        assert!(matches!(times, SolarDayTimes::Regular { .. }));
        if let SolarDayTimes::Regular {
            sunrise_unix,
            sunset_unix,
        } = times
        {
            let dawn = evaluate_day_phase(cfg, sunrise_unix);
            assert_eq!(dawn.current_phase, DayPhase::Dawn);
            assert_eq!(dawn.next_transition.target_phase, DayPhase::Day);

            let midday = evaluate_day_phase(cfg, (sunrise_unix + sunset_unix) / 2);
            assert_eq!(midday.current_phase, DayPhase::Day);
            assert_eq!(midday.next_transition.target_phase, DayPhase::Dusk);

            let dusk = evaluate_day_phase(cfg, sunset_unix);
            assert_eq!(dusk.current_phase, DayPhase::Dusk);
            assert_eq!(dusk.next_transition.target_phase, DayPhase::Night);

            let night =
                evaluate_day_phase(cfg, sunset_unix + DAY_PHASE_TWILIGHT_HALF_WINDOW_SECS + 120);
            assert_eq!(night.current_phase, DayPhase::Night);
            assert_eq!(night.next_transition.target_phase, DayPhase::Dawn);
            assert!(
                duration_until_next_day_phase(
                    night,
                    sunset_unix + DAY_PHASE_TWILIGHT_HALF_WINDOW_SECS + 120
                )
                .as_secs()
                    >= 1
            );
        }

        let legacy_json = r#"{
            "schema_version": 2,
            "id": "legacy-test",
            "name": "Legacy Test",
            "author": "Aether",
            "version": "1.0.0",
            "mode": "dark",
            "color_strategy": "oklch_apca",
            "default_wallpaper": "wallpapers/default.png",
            "geometry": { "rounding": 16, "border_size": 2, "gaps_in": 6, "gaps_out": 12 },
            "physics": { "bezier": [0.05, 0.9, 0.1, 1.05], "duration_ms": 300 },
            "effects": { "blur_enabled": true, "blur_size": 8, "blur_passes": 3 }
        }"#;
        let legacy = ThemeManifest::from_json_str(legacy_json)?;
        assert_eq!(
            select_dynamic_wallpaper_for_phase(&legacy, DayPhase::Dusk).as_str(),
            "wallpapers/default.png"
        );

        let dynamic_json = r#"{
            "schema_version": 2,
            "id": "dynamic-test",
            "name": "Dynamic Test",
            "author": "Aether",
            "version": "1.0.0",
            "mode": "dark",
            "color_strategy": "oklch_apca",
            "default_wallpaper": "wallpapers/default.png",
            "dynamic_wallpapers": {
                "dawn": "wallpapers/dawn.png",
                "night": "wallpapers/night.png"
            },
            "geometry": { "rounding": 16, "border_size": 2, "gaps_in": 6, "gaps_out": 12 },
            "physics": { "bezier": [0.05, 0.9, 0.1, 1.05], "duration_ms": 300 },
            "effects": { "blur_enabled": true, "blur_size": 8, "blur_passes": 3 }
        }"#;
        let dynamic = ThemeManifest::from_json_str(dynamic_json)?;
        assert_eq!(
            select_dynamic_wallpaper_for_phase(&dynamic, DayPhase::Dawn).as_str(),
            "wallpapers/dawn.png"
        );
        assert_eq!(
            select_dynamic_wallpaper_for_phase(&dynamic, DayPhase::Day).as_str(),
            "wallpapers/default.png"
        );
        assert_eq!(
            select_dynamic_wallpaper_for_phase(&dynamic, DayPhase::Night).as_str(),
            "wallpapers/night.png"
        );
        Ok(())
    }
}
