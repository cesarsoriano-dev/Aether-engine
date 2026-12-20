//! Long-TTL (`>= 30 min`) Open-Meteo weather pipeline with IP auto-geolocate fallback,
//! explicit `WeatherFetchState` lifecycle (never hangs in "Loading..."), and zero heavy HTTP crates.

use std::process::Stdio;
use std::time::Duration;

use aether_protocol::{WeatherFetchState, WeatherForecastDay, WeatherLocation, WeatherSnapshot};
use serde_json::Value;
use tokio::process::Command;

/// Minimum cache refresh interval (`30 minutes`) to preserve Zero-Idle efficiency.
pub const WEATHER_CACHE_TTL: Duration = Duration::from_secs(30 * 60);

const GEO_TIMEOUT_SECS: &str = "4";
const FORECAST_TIMEOUT_SECS: &str = "5";
const USER_AGENT: &str = "AetherEngine/2.1";
const MAX_FORECAST_DAYS: usize = 3;

/// Resolved geographic coordinates and display label for an Open-Meteo forecast query.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedCoordinates {
    pub latitude: f64,
    pub longitude: f64,
    pub label: String,
}

/// Fetches the current weather + 3-day forecast using Open-Meteo (zero API keys).
/// Resolves `"auto"` or missing location via IP geolocation (`ipwho.is` -> `ipapi.co`),
/// and always terminates cleanly in `Ready` or `Unavailable` (never stalls in `Loading`).
pub async fn fetch_weather_state(location: Option<&WeatherLocation>) -> WeatherFetchState {
    let coords = match resolve_coordinates(location).await {
        Ok(resolved) => resolved,
        Err(reason) => return WeatherFetchState::Unavailable { reason },
    };

    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.4}&longitude={:.4}&current=temperature_2m,relative_humidity_2m,apparent_temperature,wind_speed_10m,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=4",
        coords.latitude, coords.longitude
    );

    let body = match curl_get_json(&url, FORECAST_TIMEOUT_SECS).await {
        Ok(payload) => payload,
        Err(reason) => return WeatherFetchState::Unavailable { reason },
    };

    match parse_open_meteo_json(&coords.label, &body) {
        Some(snapshot) => WeatherFetchState::Ready { snapshot },
        None => WeatherFetchState::Unavailable {
            reason: "invalid_open_meteo_response".to_owned(),
        },
    }
}

async fn resolve_coordinates(
    location: Option<&WeatherLocation>,
) -> Result<ResolvedCoordinates, String> {
    let explicit = location
        .map(WeatherLocation::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("auto"));

    if let Some(city) = explicit {
        return geocode_city_open_meteo(city).await;
    }

    geolocate_via_ip().await
}

async fn geolocate_via_ip() -> Result<ResolvedCoordinates, String> {
    if let Ok(body) = curl_get_json("https://ipwho.is/", GEO_TIMEOUT_SECS).await
        && let Some(coords) = parse_ipwhois_json(&body)
    {
        return Ok(coords);
    }

    if let Ok(body) = curl_get_json("https://ipapi.co/json/", GEO_TIMEOUT_SECS).await
        && let Some(coords) = parse_ipapi_json(&body)
    {
        return Ok(coords);
    }

    Err("ip_geolocation_unavailable".to_owned())
}

async fn geocode_city_open_meteo(city: &str) -> Result<ResolvedCoordinates, String> {
    let queries = build_geocode_queries(city);
    for query in queries {
        let encoded = encode_query_component(&query);
        let url = format!(
            "https://geocoding-api.open-meteo.com/v1/search?name={encoded}&count=1&language=en&format=json"
        );
        if let Ok(body) = curl_get_json(&url, GEO_TIMEOUT_SECS).await
            && let Some(coords) = parse_open_meteo_geocode_json(city, &body)
        {
            return Ok(coords);
        }
    }

    Err(format!("city_not_found:{city}"))
}

fn build_geocode_queries(city: &str) -> Vec<String> {
    let mut queries = vec![city.trim().to_owned()];
    if let Some((first, _)) = city.split_once(',') {
        let trimmed = first.trim();
        if !trimmed.is_empty() && !queries.iter().any(|q| q == trimmed) {
            queries.push(trimmed.to_owned());
        }
    }
    queries
}

async fn curl_get_json(url: &str, timeout_secs: &str) -> Result<String, String> {
    let output = Command::new("curl")
        .args([
            "-fsS",
            "--connect-timeout",
            timeout_secs,
            "--max-time",
            timeout_secs,
            "-A",
            USER_AGENT,
            url,
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .await
        .map_err(|err| format!("curl_spawn_failed:{err}"))?;

    if !output.status.success() {
        return Err("network_request_failed".to_owned());
    }

    String::from_utf8(output.stdout).map_err(|_| "invalid_utf8_response".to_owned())
}

/// Pure parser for `https://ipwho.is/` geolocation JSON.
#[must_use]
pub fn parse_ipwhois_json(body: &str) -> Option<ResolvedCoordinates> {
    let root: Value = serde_json::from_str(body).ok()?;
    if root.get("success").and_then(Value::as_bool) == Some(false) {
        return None;
    }
    let latitude = root.get("latitude")?.as_f64()?;
    let longitude = root.get("longitude")?.as_f64()?;
    let city = root
        .get("city")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Local");
    let country = root
        .get("country")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let label = match country {
        Some(c) if !city.eq_ignore_ascii_case(c) => format!("{city}, {c}"),
        _ => city.to_owned(),
    };
    Some(ResolvedCoordinates {
        latitude,
        longitude,
        label,
    })
}

/// Pure parser for `https://ipapi.co/json/` fallback geolocation JSON.
#[must_use]
pub fn parse_ipapi_json(body: &str) -> Option<ResolvedCoordinates> {
    let root: Value = serde_json::from_str(body).ok()?;
    let latitude = root.get("latitude")?.as_f64()?;
    let longitude = root.get("longitude")?.as_f64()?;
    let city = root
        .get("city")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Local");
    let country = root
        .get("country_name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let label = match country {
        Some(c) if !city.eq_ignore_ascii_case(c) => format!("{city}, {c}"),
        _ => city.to_owned(),
    };
    Some(ResolvedCoordinates {
        latitude,
        longitude,
        label,
    })
}

/// Pure parser for Open-Meteo geocoding search JSON.
#[must_use]
pub fn parse_open_meteo_geocode_json(
    fallback_label: &str,
    body: &str,
) -> Option<ResolvedCoordinates> {
    let root: Value = serde_json::from_str(body).ok()?;
    let first = root.get("results")?.as_array()?.first()?;
    let latitude = first.get("latitude")?.as_f64()?;
    let longitude = first.get("longitude")?.as_f64()?;
    let name = first
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_label);
    let country = first
        .get("country")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let label = match country {
        Some(c) if !name.eq_ignore_ascii_case(c) => format!("{name}, {c}"),
        _ => name.to_owned(),
    };
    Some(ResolvedCoordinates {
        latitude,
        longitude,
        label,
    })
}

/// Pure parser transforming Open-Meteo forecast JSON into a compact `WeatherSnapshot`.
#[must_use]
pub fn parse_open_meteo_json(location_label: &str, body: &str) -> Option<WeatherSnapshot> {
    let root: Value = serde_json::from_str(body).ok()?;
    let current = root.get("current")?;

    let temp_c = parse_rounded_i16(current.get("temperature_2m")?)?;
    let wmo_code = parse_u16(current.get("weather_code")?).unwrap_or(0);
    let condition = describe_wmo_code(wmo_code).to_owned();
    let humidity_percent = current
        .get("relative_humidity_2m")
        .and_then(parse_u16)
        .and_then(|v| u8::try_from(v.min(100)).ok());
    let wind_kmh = current.get("wind_speed_10m").and_then(parse_u16);
    let apparent_temp_c = current
        .get("apparent_temperature")
        .and_then(parse_rounded_i16);

    let mut forecast = Vec::with_capacity(MAX_FORECAST_DAYS);
    if let Some(daily) = root.get("daily")
        && let (Some(times), Some(mins), Some(maxs)) = (
            daily.get("time").and_then(Value::as_array),
            daily.get("temperature_2m_min").and_then(Value::as_array),
            daily.get("temperature_2m_max").and_then(Value::as_array),
        )
    {
        let codes = daily.get("weather_code").and_then(Value::as_array);
        let skip = usize::from(times.len() > MAX_FORECAST_DAYS);
        for idx in skip..times.len() {
            if forecast.len() >= MAX_FORECAST_DAYS {
                break;
            }
            let Some(date_str) = times.get(idx).and_then(Value::as_str) else {
                continue;
            };
            let Some(min_c) = mins.get(idx).and_then(parse_rounded_i16) else {
                continue;
            };
            let Some(max_c) = maxs.get(idx).and_then(parse_rounded_i16) else {
                continue;
            };
            let day_code = codes
                .and_then(|arr| arr.get(idx))
                .and_then(parse_u16)
                .unwrap_or(wmo_code);
            forecast.push(WeatherForecastDay {
                day_label: date_str.trim().to_owned(),
                min_c,
                max_c,
                condition_code: day_code,
            });
        }
    }

    Some(WeatherSnapshot {
        location: location_label.to_owned(),
        temp_c,
        condition,
        condition_code: wmo_code,
        forecast,
        humidity_percent,
        wind_kmh,
        apparent_temp_c,
    })
}

/// Maps WMO weather interpretation codes (`0..=99`) to concise display labels.
#[must_use]
pub const fn describe_wmo_code(code: u16) -> &'static str {
    match code {
        0 => "Clear",
        1..=3 => "Partly Cloudy",
        45 | 48 => "Fog",
        51..=57 => "Drizzle",
        61..=67 => "Rain",
        71..=77 => "Snow",
        80..=82 => "Showers",
        85 | 86 => "Snow Showers",
        95..=99 => "Thunderstorm",
        _ => "Cloudy",
    }
}

fn parse_rounded_i16(value: &Value) -> Option<i16> {
    if let Some(num) = value.as_f64() {
        let rounded = num.round();
        if (f64::from(i16::MIN)..=f64::from(i16::MAX)).contains(&rounded) {
            // Safe bounded conversion via string formatting (zero lossy `as` cast).
            return format!("{rounded:.0}").parse::<i16>().ok();
        }
        return None;
    }
    value.as_str().and_then(|s| s.trim().parse::<i16>().ok())
}

fn parse_u16(value: &Value) -> Option<u16> {
    if let Some(num) = value.as_u64() {
        return u16::try_from(num).ok();
    }
    value.as_str().and_then(|s| s.trim().parse::<u16>().ok())
}

fn encode_query_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else if byte == b' ' {
            out.push('+');
        } else {
            out.push('%');
            out.push(hex_nibble(byte >> 4));
            out.push(hex_nibble(byte & 0x0f));
        }
    }
    out
}

const fn hex_nibble(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'A' + (nibble - 10)) as char,
        _ => '0',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_OPEN_METEO: &str = r#"{
        "current": {
            "temperature_2m": 21.6,
            "weather_code": 2,
            "is_day": 1
        },
        "daily": {
            "time": ["2026-12-05", "2026-12-06", "2026-12-07", "2026-12-08"],
            "weather_code": [2, 61, 0, 3],
            "temperature_2m_max": [24.2, 22.8, 25.1, 23.0],
            "temperature_2m_min": [16.4, 15.9, 17.0, 16.2]
        }
    }"#;

    #[test]
    fn parses_open_meteo_current_temperature_rounded() {
        let parsed = parse_open_meteo_json("Trujillo, Peru", SAMPLE_OPEN_METEO);
        assert_eq!(parsed.map(|s| s.temp_c), Some(22));
    }

    #[test]
    fn parses_open_meteo_three_day_forecast() {
        let parsed = parse_open_meteo_json("Trujillo, Peru", SAMPLE_OPEN_METEO);
        assert_eq!(parsed.map(|s| s.forecast.len()), Some(3));
    }

    #[test]
    fn parses_ipwhois_coordinates_and_label() {
        let sample = r#"{"success":true,"latitude":-8.1116,"longitude":-79.0287,"city":"Trujillo","country":"Peru"}"#;
        let coords = parse_ipwhois_json(sample);
        assert_eq!(coords.map(|c| c.label), Some("Trujillo, Peru".to_owned()));
    }

    #[test]
    fn weather_fetch_state_defaults_to_loading() {
        assert_eq!(WeatherFetchState::default(), WeatherFetchState::Loading);
    }
}
