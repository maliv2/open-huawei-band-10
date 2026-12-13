use anyhow::{Context, Result, ensure};
use chrono::{DateTime, FixedOffset, Timelike};
use serde::{Deserialize, Serialize};
use std::{fs, io::Read, path::Path, process::Command};

const GEOCODING_URL: &str = "https://geocoding-api.open-meteo.com/v1/search";
const FORECAST_URL: &str = "https://api.open-meteo.com/v1/forecast";
const AIR_QUALITY_URL: &str = "https://air-quality-api.open-meteo.com/v1/air-quality";
const MAX_RESPONSE: usize = 64 * 1024;
// Some firmware acknowledges a new city before replacing the displayed forecast.
pub const CITY_SEND_DELAYS: [u64; 3] = [0, 2, 5];
pub const HOURLY_COUNT: usize = 24;
pub const DAILY_COUNT: usize = 8;

#[derive(Clone, Deserialize, Serialize)]
pub struct Observation {
    pub location: String,
    pub current_c: i8,
    pub low_c: Option<i8>,
    pub high_c: Option<i8>,
    pub condition: Condition,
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
}

#[derive(Clone, Deserialize, Serialize)]
pub struct HourlyForecast {
    pub timestamp: i64,
    pub temperature_c: i8,
    pub condition: Condition,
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
        let mut hourly = Vec::new();
        let mut current_uv = None;
        for (index, ((timestamp, temperature), code)) in self
            .hourly
            .time
            .into_iter()
            .zip(self.hourly.temperature_2m)
            .zip(self.hourly.weather_code)
            .enumerate()
            .filter(|(_, ((timestamp, _), _))| *timestamp >= start_hour)
            .take(HOURLY_COUNT)
        {
            if let Some(temperature) = temperature {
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
                    .map(|v| v.round().clamp(0.0, 20.0) as u8);
                if current_uv.is_none() {
                    current_uv = uv_index;
                }
                hourly.push(HourlyForecast {
                    timestamp,
                    temperature_c: celsius(temperature)?,
                    condition: code.map_or(Condition::Unknown, Condition::from_wmo),
                    precip_pct,
                    uv_index,
                });
            }
        }
        let mut daily = Vec::new();
        let local_seconds = i64::from(observed_at.num_seconds_from_midnight());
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
                // Huawei uses one timestamp inside each forecast day, anchored to the observation time.
                let timestamp = day_start.checked_add(local_seconds).context(tr!(
                    "Invalid forecast time.",
                    "Hava durumu tahmin zamanı geçersiz."
                ))?;
                let sunrise = self
                    .daily
                    .sunrise
                    .get(index)
                    .copied()
                    .flatten()
                    .filter(|&t| t > 0);
                let sunset = self
                    .daily
                    .sunset
                    .get(index)
                    .copied()
                    .flatten()
                    .filter(|&t| t > 0);
                let (moonrise, moonset) =
                    moon_rise_set(day_start, location.latitude, location.longitude);
                let moon_phase = Some(moon_phase_code(day_start + 43_200));
                daily.push(DailyForecast {
                    timestamp,
                    low_c: celsius(low)?,
                    high_c: celsius(high)?,
                    condition: code.map_or(Condition::Unknown, Condition::from_wmo),
                    sunrise,
                    sunset,
                    moonrise,
                    moonset,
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
            current_c: celsius(self.current.temperature_2m)?,
            low_c,
            high_c,
            condition: Condition::from_wmo(self.current.weather_code),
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
    let mut observation = response.observation(location)?;
    let (pm25, aqi) = fetch_air_quality(location);
    observation.pm25 = pm25;
    observation.aqi = aqi;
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
        "65536",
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
            let cached = config.last.filter(|observation| {
                let age = chrono::Utc::now().timestamp() - observation.observed_at.timestamp();
                (0..=3 * 3600).contains(&age)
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

/// Returns Huawei's 1..=8 moon phase code matching Gadgetbridge's `Weather.degreesToMoonPhase`.
fn moon_phase_code(unix_secs: i64) -> u8 {
    const NEW_MOON_EPOCH: f64 = 947_182_440.0; // 2000-01-06 18:14:00 UTC
    const SYNODIC_MONTH_SECS: f64 = 29.530_588_67 * 86_400.0;
    let cycle = ((unix_secs as f64 - NEW_MOON_EPOCH) / SYNODIC_MONTH_SECS).rem_euclid(1.0);
    let deg = (cycle * 360.0).round() as i32;
    const LEEWAY: i32 = 6;
    if deg >= 360 - LEEWAY || deg <= LEEWAY {
        1 // New moon
    } else if deg < 90 - LEEWAY {
        2 // Waxing crescent
    } else if deg <= 90 + LEEWAY {
        3 // First quarter
    } else if deg < 180 - LEEWAY {
        4 // Waxing gibbous
    } else if deg <= 180 + LEEWAY {
        5 // Full moon
    } else if deg < 270 - LEEWAY {
        6 // Waning gibbous
    } else if deg <= 270 + LEEWAY {
        7 // Third quarter
    } else {
        8 // Waning crescent
    }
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

/// Estimates moonrise and moonset Unix timestamps within `[day_start, day_start + 86400)`.
fn moon_rise_set(day_start: i64, lat_deg: f64, lon_deg: f64) -> (Option<i64>, Option<i64>) {
    const STEP: i64 = 900; // 15-minute intervals
    const HORIZON: f64 = 0.125; // apparent lunar center altitude at rise/set (~0.125 deg)
    let mut rise = None;
    let mut set = None;
    let mut prev_t = day_start;
    let mut prev_alt = moon_altitude_deg(prev_t as f64, lat_deg, lon_deg) - HORIZON;
    for k in 1..=96 {
        let t = day_start + k * STEP;
        let alt = moon_altitude_deg(t as f64, lat_deg, lon_deg) - HORIZON;
        if prev_alt < 0.0 && alt >= 0.0 && rise.is_none() {
            let frac = -prev_alt / (alt - prev_alt);
            rise = Some(prev_t + (frac * STEP as f64).round() as i64);
        } else if prev_alt >= 0.0 && alt < 0.0 && set.is_none() {
            let frac = prev_alt / (prev_alt - alt);
            set = Some(prev_t + (frac * STEP as f64).round() as i64);
        }
        prev_t = t;
        prev_alt = alt;
    }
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
        assert_eq!(
            observation.daily[1].timestamp - observation.daily[0].timestamp,
            86400
        );
        assert!(matches!(observation.daily[1].condition, Condition::Rain));
        assert_eq!(observation.daily[0].sunrise, Some(1759982400));
        assert_eq!(observation.daily[0].sunset, Some(1760022000));
        assert!(matches!(observation.daily[0].moon_phase, Some(1..=8)));
        Ok(())
    }

    #[test]
    fn moon_phase_and_rise_set_are_astronomically_plausible() {
        // 2000-01-06 18:14 UTC is a known New Moon (code 1); ~14.77 days later is Full Moon (code 5).
        assert_eq!(moon_phase_code(947_182_440), 1);
        assert_eq!(moon_phase_code(947_182_440 + 1_275_720), 5);
        // Mid-latitude day (Istanbul) should yield valid moonrise/moonset within the 24h window.
        let day_start = 1_765_573_200i64; // 2025-12-13 00:00 +03:00
        let (rise, set) = moon_rise_set(day_start, 41.01, 28.97);
        assert!(rise.is_some() || set.is_some());
        if let Some(r) = rise {
            assert!((day_start..day_start + 86_400).contains(&r));
        }
        if let Some(s) = set {
            assert!((day_start..day_start + 86_400).contains(&s));
        }
    }
}
