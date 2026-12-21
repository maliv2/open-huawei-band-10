use anyhow::{Context, Result, ensure};
use chrono::{DateTime, FixedOffset, Timelike};
use serde::{Deserialize, Serialize};
use std::{fs, io::Read, path::Path, process::Command};

const GEOCODING_URL: &str = "https://geocoding-api.open-meteo.com/v1/search";
const FORECAST_URL: &str = "https://api.open-meteo.com/v1/forecast";
const AIR_QUALITY_URL: &str = "https://air-quality-api.open-meteo.com/v1/air-quality";
const MARINE_URL: &str = "https://marine-api.open-meteo.com/v1/marine";
const MAX_RESPONSE: usize = 128 * 1024;
// Some firmware acknowledges a new city before replacing the displayed forecast.
pub const CITY_SEND_DELAYS: [u64; 3] = [0, 2, 5];
pub const HOURLY_COUNT: usize = 24;
pub const DAILY_COUNT: usize = 8;
pub const MAX_TIDES: usize = 40;

#[derive(Clone, Deserialize, Serialize)]
pub struct Observation {
    pub location: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latitude: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub longitude: Option<f64>,
    pub current_c: i8,
    pub low_c: Option<i8>,
    pub high_c: Option<i8>,
    pub condition: Condition,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather_code: Option<u8>,
    pub observed_at: DateTime<FixedOffset>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feels_like_c: Option<i8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub humidity_pct: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wind_kmh: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wind_deg: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uv_index: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pm25: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aqi: Option<u16>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hourly: Vec<HourlyForecast>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub daily: Vec<DailyForecast>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tides: Vec<TideTurn>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct TideTurn {
    pub timestamp: i64,
    pub high: bool,
    pub height_cm: i16,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct HourlyForecast {
    pub timestamp: i64,
    pub temperature_c: i8,
    pub condition: Condition,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather_code: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub precip_pct: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uv_index: Option<u8>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct DailyForecast {
    pub timestamp: i64,
    pub low_c: i8,
    pub high_c: i8,
    pub condition: Condition,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather_code: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sunrise: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sunset: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moonrise: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moonset: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moon_phase: Option<u8>,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    Clear,
    PartlyCloudy,
    Cloudy,
    Rain,
    Thunderstorm,
    Snow,
    Fog,
    Unknown,
}

impl Condition {
    pub fn label(self) -> &'static str {
        match self {
            Self::Clear => tr!("Clear", "Açık"),
            Self::PartlyCloudy => tr!("Partly cloudy", "Parçalı bulutlu"),
            Self::Cloudy => tr!("Cloudy", "Bulutlu"),
            Self::Rain => tr!("Rain", "Yağmurlu"),
            Self::Thunderstorm => tr!("Thunderstorms", "Gök gürültülü sağanak"),
            Self::Snow => tr!("Snow", "Karlı"),
            Self::Fog => tr!("Fog", "Sisli"),
            Self::Unknown => tr!("Unknown conditions", "Koşul bilinmiyor"),
        }
    }

    fn from_wmo(code: u8) -> Self {
        match code {
            0 => Self::Clear,
            1 | 2 => Self::PartlyCloudy,
            3 => Self::Cloudy,
            45 | 48 => Self::Fog,
            51 | 53 | 55 | 56 | 57 | 61 | 63 | 65 | 66 | 67 | 80..=82 => Self::Rain,
            71 | 73 | 75 | 77 | 85 | 86 => Self::Snow,
            95..=99 => Self::Thunderstorm,
            _ => Self::Unknown,
        }
    }

    pub fn huawei_icon(&self) -> u8 {
        match self {
            Self::Clear => 0x00,
            Self::PartlyCloudy => 0x01,
            Self::Cloudy => 0x02,
            Self::Rain => 0x08,
            Self::Thunderstorm => 0x04,
            Self::Snow => 0x0f,
            Self::Fog => 0x12,
            Self::Unknown => 0x63,
        }
    }
}

/// Maps an Open-Meteo WMO code to Huawei's CN (`0F/06` bit 2) or Global icon table,
/// falling back to the coarse `Condition` enum for legacy cached files without `weather_code`.
pub fn huawei_icon(weather_code: Option<u8>, fallback: Condition, cn: bool) -> u8 {
    match weather_code {
        Some(0) => 0,
        Some(1 | 2) => 1,
        Some(3) => 2,
        Some(45 | 48) => 18,
        Some(51 | 53 | 55 | 61) => 7,
        Some(56 | 57 | 66 | 67) => 19,
        Some(63 | 81) => 8,
        Some(65) => {
            if cn {
                9
            } else {
                8
            }
        }
        Some(71 | 77) => {
            if cn {
                14
            } else {
                13
            }
        }
        Some(73) => 15,
        Some(75) => {
            if cn {
                16
            } else {
                15
            }
        }
        Some(80) => 3,
        Some(82) => {
            if cn {
                10
            } else {
                8
            }
        }
        Some(85 | 86) => 13,
        Some(95) => 4,
        Some(96 | 99) => {
            if cn {
                5
            } else {
                4
            }
        }
        Some(_) => 99,
        None => fallback.huawei_icon(),
    }
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Location {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
    admin1: Option<String>,
    country: Option<String>,
}

impl Location {
    pub fn label(&self) -> String {
        std::iter::once(self.name.as_str())
            .chain(self.admin1.as_deref().filter(|name| *name != self.name))
            .chain(self.country.as_deref())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Default, Deserialize, Serialize)]
pub struct WeatherConfig {
    pub location: Option<Location>,
    pub last: Option<Observation>,
}

impl WeatherConfig {
    pub fn load(directory: &Path) -> Result<Self> {
        let path = directory.join("weather-open-meteo.json");
        match fs::read(path) {
            Ok(data) => serde_json::from_slice(&data).context(tr!(
                "Could not read weather settings.",
                "Hava durumu ayarı okunamadı."
            )),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(err) => Err(err).context(tr!(
                "Could not open weather settings.",
                "Hava durumu ayarı açılamadı."
            )),
        }
    }

    pub fn save(&self, directory: &Path) -> Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(directory)?;
        serde_json::to_writer(file.as_file_mut(), self)?;
        file.as_file().sync_all()?;
        file.persist(directory.join("weather-open-meteo.json"))?;
        Ok(())
    }
}

#[derive(Deserialize)]
struct Locations {
    #[serde(default)]
    results: Vec<Location>,
}

pub fn search(query: &str) -> Result<Vec<Location>> {
    let query = query.trim();
    ensure!(
        query.chars().count() >= 2,
        tr!(
            "Enter at least two characters of the city name.",
            "Şehir adından en az iki karakter gir."
        )
    );
    let locations: Locations = get_json(
        GEOCODING_URL,
        &[
            ("name", query),
            ("count", "8"),
            ("language", tr!("en", "tr")),
        ],
    )?;
    Ok(locations.results)
}

#[derive(Deserialize)]
struct Forecast {
    utc_offset_seconds: i32,
    current: Current,
    #[serde(default)]
    hourly: Hourly,
    daily: Daily,
}

#[derive(Deserialize)]
struct Current {
    time: i64,
    temperature_2m: f64,
    weather_code: u8,
    #[serde(default)]
    apparent_temperature: Option<f64>,
    #[serde(default)]
    relative_humidity_2m: Option<f64>,
    #[serde(default)]
    wind_speed_10m: Option<f64>,
    #[serde(default)]
    wind_direction_10m: Option<f64>,
}

#[derive(Default, Deserialize)]
struct Hourly {
    time: Vec<i64>,
    temperature_2m: Vec<Option<f64>>,
    weather_code: Vec<Option<u8>>,
    #[serde(default)]
    precipitation_probability: Vec<Option<f64>>,
    #[serde(default)]
    uv_index: Vec<Option<f64>>,
}

#[derive(Deserialize)]
struct Daily {
    #[serde(default)]
    time: Vec<i64>,
    temperature_2m_min: Vec<Option<f64>>,
    temperature_2m_max: Vec<Option<f64>>,
    #[serde(default)]
    weather_code: Vec<Option<u8>>,
    #[serde(default)]
    sunrise: Vec<Option<i64>>,
    #[serde(default)]
    sunset: Vec<Option<i64>>,
}

impl Forecast {
    fn observation(self, location: &Location) -> Result<Observation> {
        let offset = FixedOffset::east_opt(self.utc_offset_seconds).context(tr!(
            "Invalid weather time zone.",
            "Hava durumu saat dilimi geçersiz."
        ))?;
        let observed_at = DateTime::from_timestamp(self.current.time, 0)
            .context(tr!(
                "Invalid weather observation time.",
                "Hava durumu gözlem zamanı geçersiz."
            ))?
            .with_timezone(&offset);
        let celsius = |value: f64| {
            let rounded = value.round();
            ensure!(
                rounded.is_finite() && (-128.0..=127.0).contains(&rounded),
                tr!("Invalid temperature.", "Hava durumu sıcaklığı geçersiz.")
            );
            Ok(rounded as i8)
        };
        let (low_c, high_c) = match (
            self.daily.temperature_2m_min.first().copied().flatten(),
            self.daily.temperature_2m_max.first().copied().flatten(),
        ) {
            (Some(low), Some(high)) if low <= high => (Some(celsius(low)?), Some(celsius(high)?)),
            _ => (None, None),
        };
        let start_hour =
            self.current.time - i64::from(observed_at.minute() * 60 + observed_at.second());
        let future_hours: Vec<usize> = self
            .hourly
            .time
            .iter()
            .enumerate()
            .filter_map(|(i, &t)| (t > self.current.time).then_some(i))
            .collect();
        let hour_indices: Vec<usize> = if future_hours.len() >= HOURLY_COUNT {
            future_hours.into_iter().take(HOURLY_COUNT).collect()
        } else {
            self.hourly
                .time
                .iter()
                .enumerate()
                .filter_map(|(i, &t)| (t >= start_hour).then_some(i))
                .take(HOURLY_COUNT)
                .collect()
        };
        let current_uv = self
            .hourly
            .time
            .iter()
            .enumerate()
            .filter(|&(_, &t)| t >= start_hour)
            .take(HOURLY_COUNT)
            .find_map(|(index, _)| {
                self.hourly
                    .uv_index
                    .get(index)
                    .copied()
                    .flatten()
                    .filter(|v| v.is_finite() && *v >= 0.0)
                    .map(|v| v.round().clamp(0.0, 15.0) as u8)
            });
        let mut hourly = Vec::new();
        for index in hour_indices {
            let timestamp = self.hourly.time[index];
            if let Some(temperature) = self.hourly.temperature_2m.get(index).copied().flatten() {
                let code = self.hourly.weather_code.get(index).copied().flatten();
                let precip_pct = self
                    .hourly
                    .precipitation_probability
                    .get(index)
                    .copied()
                    .flatten()
                    .filter(|v| v.is_finite() && *v >= 0.0)
                    .map(|v| v.round().clamp(0.0, 100.0) as u8);
                let uv_index = self
                    .hourly
                    .uv_index
                    .get(index)
                    .copied()
                    .flatten()
                    .filter(|v| v.is_finite() && *v >= 0.0)
                    .map(|v| v.round().clamp(0.0, 15.0) as u8);
                hourly.push(HourlyForecast {
                    timestamp,
                    temperature_c: celsius(temperature)?,
                    condition: code.map_or(Condition::Unknown, Condition::from_wmo),
                    weather_code: code,
                    precip_pct,
                    uv_index,
                });
            }
        }
        let minute_stamp = |t: i64| t.div_euclid(60) * 60;
        let mut daily = Vec::new();
        for (index, (((day_start, low), high), code)) in self
            .daily
            .time
            .into_iter()
            .zip(self.daily.temperature_2m_min)
            .zip(self.daily.temperature_2m_max)
            .zip(self.daily.weather_code)
            .take(DAILY_COUNT)
            .enumerate()
        {
            if let (Some(low), Some(high)) = (low, high)
                && low <= high
            {
                // Huawei Health anchors all eight daily forecast rows to 07:00 local time.
                let timestamp = day_start.checked_add(7 * 3600).context(tr!(
                    "Invalid forecast time.",
                    "Hava durumu tahmin zamanı geçersiz."
                ))?;
                let sunrise = self
                    .daily
                    .sunrise
                    .get(index)
                    .copied()
                    .flatten()
                    .filter(|&t| t > 0)
                    .map(minute_stamp);
                let sunset = self
                    .daily
                    .sunset
                    .get(index)
                    .copied()
                    .flatten()
                    .filter(|&t| t > 0)
                    .map(minute_stamp);
                let (moonrise, moonset) =
                    moon_rise_set(day_start, location.latitude, location.longitude);
                let moon_phase = Some(moon_phase_code(day_start + 43_200));
                daily.push(DailyForecast {
                    timestamp,
                    low_c: celsius(low)?,
                    high_c: celsius(high)?,
                    condition: code.map_or(Condition::Unknown, Condition::from_wmo),
                    weather_code: code,
                    sunrise,
                    sunset,
                    moonrise: moonrise.map(minute_stamp),
                    moonset: moonset.map(minute_stamp),
                    moon_phase,
                });
            }
        }
        let feels_like_c = self
            .current
            .apparent_temperature
            .filter(|v| v.is_finite())
            .and_then(|v| celsius(v).ok());
        let humidity_pct = self
            .current
            .relative_humidity_2m
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map(|v| v.round().clamp(0.0, 100.0) as u8);
        let wind_kmh = self
            .current
            .wind_speed_10m
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map(|v| v.round().clamp(0.0, 500.0) as u16);
        let wind_deg = self
            .current
            .wind_direction_10m
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map(|v| (v.round() as u16).min(360));
        Ok(Observation {
            location: location.name.clone(),
            latitude: Some(location.latitude),
            longitude: Some(location.longitude),
            current_c: celsius(self.current.temperature_2m)?,
            low_c,
            high_c,
            condition: Condition::from_wmo(self.current.weather_code),
            weather_code: Some(self.current.weather_code),
            observed_at,
            feels_like_c,
            humidity_pct,
            wind_kmh,
            wind_deg,
            uv_index: current_uv,
            pm25: None,
            aqi: None,
            hourly,
            daily,
            tides: Vec::new(),
        })
    }
}

#[derive(Deserialize)]
struct AirQuality {
    current: AirQualityCurrent,
}

#[derive(Deserialize)]
struct AirQualityCurrent {
    #[serde(default)]
    pm2_5: Option<f64>,
    #[serde(default)]
    european_aqi: Option<f64>,
}

fn fetch_air_quality(location: &Location) -> (Option<u16>, Option<u16>) {
    let response: Result<AirQuality> = get_json(
        AIR_QUALITY_URL,
        &[
            ("latitude", &location.latitude.to_string()),
            ("longitude", &location.longitude.to_string()),
            ("current", "pm2_5,european_aqi"),
            ("timezone", "auto"),
            ("timeformat", "unixtime"),
        ],
    );
    match response {
        Ok(aq) => {
            let to_u16 = |value: Option<f64>| {
                value
                    .filter(|v| v.is_finite() && *v >= 0.0)
                    .map(|v| v.round().clamp(0.0, 999.0) as u16)
            };
            (to_u16(aq.current.pm2_5), to_u16(aq.current.european_aqi))
        }
        Err(_) => (None, None),
    }
}

#[derive(Deserialize)]
struct MarineResponse {
    latitude: f64,
    longitude: f64,
    hourly: MarineHourly,
}

#[derive(Deserialize)]
struct MarineHourly {
    time: Vec<i64>,
    #[serde(default)]
    sea_level_height_msl: Vec<Option<f64>>,
}

/// Detects coastal high/low tide turning points from hourly sea level samples.
/// Returns empty for inland cities (> 20 km from the nearest marine grid cell).
fn detect_tide_turns(
    marine_lat: f64,
    marine_lon: f64,
    times: &[i64],
    levels: &[Option<f64>],
    location: &Location,
    start: i64,
    days: i64,
) -> Vec<TideTurn> {
    let rad = std::f64::consts::PI / 180.0;
    let dlat = (marine_lat - location.latitude) * rad / 2.0;
    let dlon = (marine_lon - location.longitude) * rad / 2.0;
    let a = dlat.sin().powi(2)
        + (marine_lat * rad).cos() * (location.latitude * rad).cos() * dlon.sin().powi(2);
    if !(0.0..=1.0).contains(&a) || 12_742.0 * a.sqrt().asin() > 20.0 {
        return Vec::new();
    }
    if times.len() != levels.len() || times.len() < 5 {
        return Vec::new();
    }
    let span = days.max(1) * 86_400;
    let mut turns: Vec<TideTurn> = Vec::new();
    for i in 2..(times.len() - 2) {
        let t = times[i];
        if t < start || t >= start + span {
            continue;
        }
        if !(-2..=2isize)
            .all(|offset| times[(i as isize + offset) as usize] == t + offset as i64 * 3600)
        {
            continue;
        }
        let mut h = [0.0f64; 5];
        let mut valid = true;
        for (slot, offset) in h.iter_mut().zip(-2..=2isize) {
            match levels[(i as isize + offset) as usize] {
                Some(v) if v.is_finite() => *slot = v,
                _ => {
                    valid = false;
                    break;
                }
            }
        }
        if !valid {
            continue;
        }
        let max_h = h.into_iter().fold(f64::NEG_INFINITY, f64::max);
        let min_h = h.into_iter().fold(f64::INFINITY, f64::min);
        let high = h[2] > h[1] && h[2] >= h[3] && h[2] == max_h;
        let low = h[2] < h[1] && h[2] <= h[3] && h[2] == min_h;
        if !(high || low) || max_h - min_h < 0.0199 {
            continue;
        }
        let height_cm = (h[2] * 100.0)
            .round()
            .clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16;
        let turn = TideTurn {
            timestamp: t,
            high,
            height_cm,
        };
        if let Some(prev) = turns.last_mut()
            && prev.high == high
        {
            if (high && turn.height_cm > prev.height_cm)
                || (!high && turn.height_cm < prev.height_cm)
            {
                *prev = turn;
            }
        } else {
            turns.push(turn);
        }
    }
    turns.truncate(MAX_TIDES);
    turns
}

fn fetch_tides(location: &Location, tide_start: i64) -> Vec<TideTurn> {
    let response: Result<MarineResponse> = get_json(
        MARINE_URL,
        &[
            ("latitude", &location.latitude.to_string()),
            ("longitude", &location.longitude.to_string()),
            ("hourly", "sea_level_height_msl"),
            ("cell_selection", "sea"),
            ("timeformat", "unixtime"),
            ("timezone", "auto"),
            ("past_days", "1"),
            ("forecast_days", "7"),
        ],
    );
    match response {
        Ok(marine) => detect_tide_turns(
            marine.latitude,
            marine.longitude,
            &marine.hourly.time,
            &marine.hourly.sea_level_height_msl,
            location,
            tide_start,
            8,
        ),
        Err(_) => Vec::new(),
    }
}

pub fn forecast(location: &Location) -> Result<Observation> {
    let response: Forecast = get_json(
        FORECAST_URL,
        &[
            ("latitude", &location.latitude.to_string()),
            ("longitude", &location.longitude.to_string()),
            (
                "current",
                "temperature_2m,weather_code,apparent_temperature,relative_humidity_2m,wind_speed_10m,wind_direction_10m",
            ),
            (
                "hourly",
                "temperature_2m,weather_code,precipitation_probability,uv_index",
            ),
            (
                "daily",
                "temperature_2m_min,temperature_2m_max,weather_code,sunrise,sunset",
            ),
            ("forecast_days", "8"),
            ("timezone", "auto"),
            ("timeformat", "unixtime"),
        ],
    )?;
    let first_day_start = response
        .daily
        .time
        .first()
        .copied()
        .unwrap_or(response.current.time);
    let mut observation = response.observation(location)?;
    let (pm25, aqi) = fetch_air_quality(location);
    observation.pm25 = pm25;
    observation.aqi = aqi;
    // Start yesterday so the band's tide curve spans before and after the current hour.
    observation.tides = fetch_tides(location, first_day_start - 86_400);
    Ok(observation)
}

fn get_json<T: serde::de::DeserializeOwned>(url: &str, params: &[(&str, &str)]) -> Result<T> {
    let mut request = Command::new("curl");
    request.args([
        "--disable",
        "--silent",
        "--fail",
        "--proto",
        "=https",
        "--get",
        "--connect-timeout",
        "4",
        "--max-time",
        "10",
        "--max-filesize",
        "131072",
        "--url",
        url,
    ]);
    for (key, value) in params {
        request
            .arg("--data-urlencode")
            .arg(format!("{key}={value}"));
    }
    let response = request.output().context(tr!(
        "Could not start curl to contact Open-Meteo.",
        "Open-Meteo bağlantısı için curl bulunamadı veya çalıştırılamadı."
    ))?;
    ensure!(
        response.status.success(),
        tr!("Open-Meteo did not respond.", "Open-Meteo yanıt vermedi.")
    );
    ensure!(
        response.stdout.len() <= MAX_RESPONSE,
        tr!(
            "Open-Meteo response too large.",
            "Open-Meteo yanıtı çok büyük."
        )
    );
    serde_json::from_slice(&response.stdout).context(tr!(
        "Could not read the Open-Meteo response.",
        "Open-Meteo yanıtı okunamadı."
    ))
}

pub fn for_sync(
    directory: &Path,
    selection: Option<Location>,
) -> Result<(Option<Observation>, Option<String>)> {
    let mut config = if let Some(location) = selection {
        let config = WeatherConfig {
            location: Some(location),
            last: None,
        };
        config.save(directory)?;
        config
    } else {
        WeatherConfig::load(directory)?
    };
    let Some(location) = config.location.as_ref() else {
        return Ok((load(&directory.join("weather.json"))?, None));
    };
    match forecast(location) {
        Ok(observation) => {
            config.last = Some(observation.clone());
            let warning = config.save(directory).err().map(|err| {
                tr_format!(
                    "Could not cache weather. {err:#}",
                    "Hava durumu önbelleğe yazılamadı. {err:#}"
                )
            });
            Ok((Some(observation), warning))
        }
        Err(err) => {
            let cached = config
                .last
                .filter(|observation| {
                    let age = chrono::Utc::now().timestamp() - observation.observed_at.timestamp();
                    (0..=3 * 3600).contains(&age)
                })
                .map(|mut observation| {
                    if observation.latitude.is_none() || observation.longitude.is_none() {
                        observation.latitude = Some(location.latitude);
                        observation.longitude = Some(location.longitude);
                    }
                    observation
                });
            let warning = if cached.is_some() {
                tr_format!(
                    "Weather refresh failed. Using cached data. {err:#}",
                    "Hava durumu güncellenemedi. Son veri kullanıldı. {err:#}"
                )
            } else {
                tr_format!(
                    "Weather refresh failed. {err:#}",
                    "Hava durumu güncellenemedi. {err:#}"
                )
            };
            Ok((cached, Some(warning)))
        }
    }
}

pub fn load(path: &Path) -> Result<Option<Observation>> {
    const MAX_FILE_SIZE: u64 = 16 * 1024;
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => {
            return Err(err).context(tr!(
                "Could not open weather file.",
                "Hava durumu dosyası açılamadı."
            ));
        }
    };
    ensure!(
        metadata.is_file(),
        tr!(
            "Weather source must be a file.",
            "Hava durumu kaynağı bir dosya olmalı."
        )
    );
    let file = fs::File::open(path).context(tr!(
        "Could not open weather file.",
        "Hava durumu dosyası açılamadı."
    ))?;
    let mut data = Vec::new();
    file.take(MAX_FILE_SIZE + 1).read_to_end(&mut data)?;
    ensure!(
        data.len() as u64 <= MAX_FILE_SIZE,
        tr!("Weather file too large.", "Hava durumu dosyası çok büyük.")
    );
    let mut weather: Observation = serde_json::from_slice(&data).context(tr!(
        "Invalid weather JSON.",
        "Hava durumu dosyasının JSON biçimi geçersiz."
    ))?;
    weather.location = weather.location.trim().to_owned();
    ensure!(
        !weather.location.is_empty() && weather.location.len() <= 127,
        tr!(
            "Weather location must be 1 to 127 bytes.",
            "Hava durumu konum adı 1 ile 127 bayt arasında olmalı."
        )
    );
    ensure!(
        matches!((weather.low_c, weather.high_c), (None, None))
            || matches!((weather.low_c, weather.high_c), (Some(low), Some(high)) if low <= high),
        tr!(
            "Provide both minimum and maximum temperatures in ascending order.",
            "En düşük ve en yüksek sıcaklığı birlikte ve doğru sırayla gir."
        )
    );
    Ok(Some(weather))
}

/// Approximate geocentric lunar elongation in degrees (Meeus, chapters 25 & 47).
fn moon_elongation_deg(unix_secs: f64) -> f64 {
    let d = unix_secs / 86_400.0 - 10_957.5;
    let rad = std::f64::consts::PI / 180.0;
    let sun = (357.5291 + 0.985_600_28 * d) * rad;
    let moon = (134.9634 + 13.064_993 * d) * rad;
    let f = (93.2721 + 13.229_350 * d) * rad;
    let mean = 297.8502 + 12.190_749_12 * d;
    let twice = 2.0 * mean * rad;
    let solar = 1.9146 * sun.sin() + 0.0200 * (2.0 * sun).sin();
    let lunar = 6.289 * moon.sin()
        + 1.274 * (twice - moon).sin()
        + 0.658 * twice.sin()
        + 0.214 * (2.0 * moon).sin()
        - 0.185 * sun.sin()
        - 0.114 * (2.0 * f).sin()
        + 0.059 * (twice - 2.0 * moon).sin()
        + 0.057 * (twice - sun - moon).sin()
        + 0.053 * (twice + moon).sin()
        + 0.046 * (twice - sun).sin();
    (mean + lunar - solar).rem_euclid(360.0)
}

/// Returns `(illumination_pct, lunar_cycle_day)` for local display, matching Open Band 10 iOS.
pub fn moon_details(unix_secs: i64, offset_secs: i32) -> (u8, u8) {
    let now = unix_secs as f64;
    let angle = moon_elongation_deg(now);
    let fraction = (1.0 - (angle * std::f64::consts::PI / 180.0).cos()) / 2.0;
    let mut start = now - angle / 360.0 * 29.530_588_67 * 86_400.0;
    for _ in 0..6 {
        let delta = moon_elongation_deg(start);
        let signed = if delta > 180.0 { delta - 360.0 } else { delta };
        start -= signed * 86_400.0 / 12.19;
    }
    let offset = f64::from(offset_secs);
    let today = ((now + offset) / 86_400.0).floor();
    let first = ((start + offset) / 86_400.0).floor();
    let illumination = (fraction * 100.0).round().clamp(0.0, 100.0) as u8;
    let day = (1.0 + (today - first)).clamp(1.0, 30.0) as u8;
    (illumination, day)
}

/// Returns Huawei's 1..=8 moon phase code matching `mlc.java` and Open Band 10 iOS.
fn moon_phase_code(unix_secs: i64) -> u8 {
    let deg = moon_elongation_deg(unix_secs as f64).round() as i32;
    for (i, &limit) in [6, 83, 96, 173, 186, 263, 276, 353].iter().enumerate() {
        if deg <= limit {
            return (i + 1) as u8;
        }
    }
    1
}

/// Low-precision lunar altitude (degrees) above the horizon at `(lat_deg, lon_deg)`.
fn moon_altitude_deg(unix_secs: f64, lat_deg: f64, lon_deg: f64) -> f64 {
    let d = unix_secs / 86_400.0 - 10_957.5; // days since J2000.0
    let rad = std::f64::consts::PI / 180.0;
    let l = (218.316 + 13.176_396 * d).rem_euclid(360.0) * rad;
    let m = (134.963 + 13.064_993 * d).rem_euclid(360.0) * rad;
    let f = (93.272 + 13.229_350 * d).rem_euclid(360.0) * rad;
    let lon_ecl = l + (6.289 * rad) * m.sin();
    let lat_ecl = (5.128 * rad) * f.sin();
    let eps = (23.4397 - 0.000_000_4 * d) * rad;
    let ra = (lon_ecl.sin() * eps.cos() - lat_ecl.tan() * eps.sin()).atan2(lon_ecl.cos());
    let dec = (lat_ecl.sin() * eps.cos() + lat_ecl.cos() * eps.sin() * lon_ecl.sin()).asin();
    let gmst = (280.460_618_37 + 360.985_647_366_29 * d).rem_euclid(360.0);
    let lst = (gmst + lon_deg).rem_euclid(360.0) * rad;
    let ha = lst - ra;
    let lat = lat_deg * rad;
    let sin_alt = lat.sin() * dec.sin() + lat.cos() * dec.cos() * ha.cos();
    sin_alt.clamp(-1.0, 1.0).asin() / rad
}

/// Estimates moonrise within `[day_start, day_start + 86400)` and its paired following
/// moonset (`0 < set - rise < 86400`), even when moonset falls on the next local date.
fn moon_rise_set(day_start: i64, lat_deg: f64, lon_deg: f64) -> (Option<i64>, Option<i64>) {
    const STEP: i64 = 900; // 15-minute intervals
    const HORIZON: f64 = 0.125; // apparent lunar center altitude at rise/set (~0.125 deg)
    let first_crossing = |start: i64, rising: bool| -> Option<i64> {
        let mut prev_t = start;
        let mut prev_alt = moon_altitude_deg(prev_t as f64, lat_deg, lon_deg) - HORIZON;
        for k in 1..=96 {
            let t = start + k * STEP;
            let alt = moon_altitude_deg(t as f64, lat_deg, lon_deg) - HORIZON;
            if (prev_alt < 0.0) != (alt < 0.0) && (alt >= 0.0) == rising {
                let frac = -prev_alt / (alt - prev_alt);
                return Some(prev_t + (frac * STEP as f64).round() as i64);
            }
            prev_t = t;
            prev_alt = alt;
        }
        None
    };
    let rise = first_crossing(day_start, true);
    let set = first_crossing(rise.unwrap_or(day_start), false);
    (rise, set)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forecast_keeps_local_observation_time_and_daily_range() -> Result<()> {
        let forecast: Forecast = serde_json::from_str(
            r#"{
            "utc_offset_seconds":10800,
            "current":{"time":1760000000,"temperature_2m":-1.6,"weather_code":71},
            "hourly":{
                "time":[1759993200,1759996800,1760000400],
                "temperature_2m":[-5,-2,0.9],
                "weather_code":[71,71,3]
            },
            "daily":{
                "time":[1759957200,1760043600],
                "temperature_2m_min":[-3.4,0.9],
                "temperature_2m_max":[5.6,9],
                "weather_code":[71,61],
                "sunrise":[1759982400,1760068860],
                "sunset":[1760022000,1760108340]
            }
        }"#,
        )?;
        let location = Location {
            name: "Örnek şehir".into(),
            latitude: 0.0,
            longitude: 0.0,
            admin1: None,
            country: None,
        };
        let observation = forecast.observation(&location)?;
        assert_eq!(observation.observed_at.timestamp(), 1760000000);
        assert_eq!(observation.observed_at.offset().local_minus_utc(), 10800);
        assert_eq!(observation.current_c, -2);
        assert_eq!((observation.low_c, observation.high_c), (Some(-3), Some(6)));
        assert!(matches!(observation.condition, Condition::Snow));
        assert_eq!(observation.hourly.len(), 2);
        assert_eq!(observation.hourly[0].timestamp, 1759996800);
        assert_eq!(observation.hourly[1].temperature_c, 1);
        assert_eq!(observation.daily.len(), 2);
        assert_eq!(observation.daily[0].timestamp, 1759957200 + 7 * 3600);
        assert_eq!(
            observation.daily[1].timestamp - observation.daily[0].timestamp,
            86400
        );
        assert_eq!(observation.weather_code, Some(71));
        assert_eq!(observation.daily[1].weather_code, Some(61));
        assert!(matches!(observation.daily[1].condition, Condition::Rain));
        assert_eq!(observation.daily[0].sunrise, Some(1759982400));
        assert_eq!(observation.daily[0].sunset, Some(1760022000));
        assert!(matches!(observation.daily[0].moon_phase, Some(1..=8)));
        Ok(())
    }

    #[test]
    fn huawei_icon_maps_full_wmo_cn_and_global_tables() {
        for (wmo, cn, global) in [
            (0, 0, 0),
            (1, 1, 1),
            (2, 1, 1),
            (3, 2, 2),
            (45, 18, 18),
            (48, 18, 18),
            (51, 7, 7),
            (53, 7, 7),
            (55, 7, 7),
            (56, 19, 19),
            (57, 19, 19),
            (61, 7, 7),
            (63, 8, 8),
            (65, 9, 8),
            (66, 19, 19),
            (67, 19, 19),
            (71, 14, 13),
            (73, 15, 15),
            (75, 16, 15),
            (77, 14, 13),
            (80, 3, 3),
            (81, 8, 8),
            (82, 10, 8),
            (85, 13, 13),
            (86, 13, 13),
            (95, 4, 4),
            (96, 5, 4),
            (99, 5, 4),
            (250, 99, 99),
        ] {
            assert_eq!(huawei_icon(Some(wmo), Condition::Unknown, true), cn);
            assert_eq!(huawei_icon(Some(wmo), Condition::Unknown, false), global);
        }
        assert_eq!(huawei_icon(None, Condition::Snow, true), 15);
        assert_eq!(huawei_icon(None, Condition::Rain, false), 8);
    }

    #[test]
    fn moon_phase_details_and_paired_rise_set_match_astronomy() {
        // 2000-01-06 18:14 UTC is a known New Moon (code 1); ~14.77 days later is Full Moon (code 5).
        assert_eq!(moon_phase_code(947_182_440), 1);
        assert_eq!(moon_phase_code(947_182_440 + 1_275_720), 5);
        // USNO primary phases for December 2026 and lunar cycle day in UTC+3 vs UTC.
        assert!(moon_details(1_796_777_520, 0).0 <= 1);
        assert!((i16::from(moon_details(1_797_486_120, 0).0) - 50).abs() <= 1);
        assert!(moon_details(1_798_075_680, 0).0 >= 99);
        assert!((i16::from(moon_details(1_798_657_140, 0).0) - 50).abs() <= 1);
        assert_eq!(moon_details(1_797_458_400, 10_800).1, 9);
        assert_eq!(moon_details(1_797_458_400, 0).1, 8);
        // Paired moonrise and following moonset must satisfy 0 < set - rise < 86400.
        let day_start = 1_765_573_200i64;
        let (rise, set) = moon_rise_set(day_start, 41.01, 28.97);
        assert!(rise.is_some() && set.is_some());
        if let (Some(r), Some(s)) = (rise, set) {
            assert!((day_start..day_start + 86_400).contains(&r));
            assert!(s > r && s - r < 86_400);
        }
    }

    #[test]
    fn detect_tide_turns_finds_coastal_extrema_and_ignores_inland() {
        let coast = Location {
            name: "Brighton".into(),
            latitude: 50.82,
            longitude: -0.14,
            admin1: None,
            country: None,
        };
        let times: Vec<i64> = (0..10).map(|i| i * 3600).collect();
        let levels = vec![
            Some(0.0),
            Some(1.0),
            Some(2.0),
            Some(2.0),
            Some(1.0),
            Some(0.0),
            Some(-1.0),
            Some(0.0),
            Some(1.0),
            Some(2.0),
        ];
        let turns = detect_tide_turns(50.79, -0.12, &times, &levels, &coast, 0, 2);
        assert_eq!(
            turns,
            vec![
                TideTurn {
                    timestamp: 7200,
                    high: true,
                    height_cm: 200,
                },
                TideTurn {
                    timestamp: 21600,
                    high: false,
                    height_cm: -100,
                },
            ]
        );
        let inland = Location {
            name: "Inland".into(),
            latitude: 52.0,
            longitude: 0.0,
            admin1: None,
            country: None,
        };
        assert!(detect_tide_turns(50.79, -0.12, &times, &levels, &inland, 0, 2).is_empty());
        let missing = vec![
            Some(0.0),
            Some(1.0),
            Some(2.0),
            Some(2.0),
            None,
            Some(0.0),
            Some(-1.0),
            Some(0.0),
            Some(1.0),
            Some(2.0),
        ];
        assert!(detect_tide_turns(50.79, -0.12, &times, &missing, &coast, 0, 2).is_empty());
    }
}
