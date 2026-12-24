pub mod gallery;
pub mod hwt;
mod upload;
pub use gallery::upload_gallery_photo;
pub use upload::upload_watchface;

mod mpris;
pub mod notifications;
use crate::{archive::Record, fitness, hichain, secrets, weather};
use anyhow::{Context, Result, ensure};
use bluer::{
    AdapterEvent, DiscoveryFilter, DiscoveryTransport, Session, gatt::remote::Characteristic,
};
use chrono::Datelike;
use futures_util::Stream;
use futures_util::{StreamExt, pin_mut};
use serde_json::{Value, json};
use std::pin::Pin;
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU8, Ordering},
    },
    time::Duration,
};
use tokio::time::{Instant, timeout, timeout_at};
use zeroize::Zeroizing;

const GATT_BASE: u128 = 0x00000000_0000_1000_8000_00805f9b34fb;
const SVC_WEATHER: u8 = 0x0f;
const SVC_GPS: u8 = 0x18;
const GPS_CMD_CONFIG: u8 = 0x04;
const GPS_CMD_REQUEST: u8 = 0x06;
const GPS_CMD_LOCATION: u8 = 0x07;

fn short_uuid(characteristic: &bluer::Uuid, short: u16) -> bool {
    characteristic.as_u128() == GATT_BASE | (u128::from(short) << 96)
}

fn crc(data: &[u8]) -> u16 {
    let mut crc = 0u16;
    for &byte in data {
        crc ^= u16::from(byte) << 8;
        for _ in 0..8 {
            crc = (crc << 1) ^ if crc & 0x8000 != 0 { 0x1021 } else { 0 };
        }
    }
    crc
}

// Huawei BLE framing and battery command documented by Gadgetbridge (see NOTICE).
fn request(command: u8, tags: &[u8]) -> Vec<u8> {
    let mut payload = Vec::with_capacity(tags.len() * 2);
    for &tag in tags {
        payload.extend_from_slice(&[tag, 0]);
    }
    request_payload(command, &payload)
}

fn request_payload(command: u8, payload: &[u8]) -> Vec<u8> {
    packet(1, command, payload)
}

fn packet(service: u8, command: u8, payload: &[u8]) -> Vec<u8> {
    let length = (3 + payload.len()) as u16;
    let mut frame = vec![0x5a];
    frame.extend_from_slice(&length.to_be_bytes());
    frame.extend_from_slice(&[0, service, command]);
    frame.extend_from_slice(payload);
    frame.extend_from_slice(&crc(&frame).to_be_bytes());
    frame
}

const MAX_PACKET_SIZE: usize = 16 * 1024;

fn encode_frames(packet: Vec<u8>, slice_size: usize) -> Result<Vec<Vec<u8>>> {
    ensure!(
        (9..=512).contains(&slice_size),
        tr!(
            "Invalid Huawei frame size.",
            "Geçersiz Huawei dilim boyutu."
        )
    );
    ensure!(
        (8..=MAX_PACKET_SIZE).contains(&packet.len()),
        tr!(
            "Invalid Huawei packet size.",
            "Geçersiz Huawei paket boyutu."
        )
    );
    if packet.len() <= slice_size {
        return Ok(vec![packet]);
    }
    let body = &packet[4..packet.len() - 2];
    let chunks = body.chunks(slice_size - 7);
    let count = chunks.len();
    let mut frames = Vec::with_capacity(count);
    for (index, chunk) in chunks.enumerate() {
        let kind = if index == 0 {
            1
        } else if index + 1 == count {
            3
        } else {
            2
        };
        let mut frame = vec![0x5a];
        frame.extend_from_slice(&((chunk.len() + 2) as u16).to_be_bytes());
        frame.extend_from_slice(&[kind, index as u8]);
        frame.extend_from_slice(chunk);
        frame.extend_from_slice(&crc(&frame).to_be_bytes());
        frames.push(frame);
    }
    Ok(frames)
}

#[derive(Default)]
struct Notifications {
    pending: Vec<u8>,
    message: Option<(u8, Vec<u8>)>,
}

impl Notifications {
    fn push(&mut self, bytes: &[u8]) -> Vec<Vec<u8>> {
        if self.pending.len().saturating_add(bytes.len()) > MAX_PACKET_SIZE {
            *self = Self::default();
            return Vec::new();
        }
        self.pending.extend_from_slice(bytes);
        let mut ready = Vec::new();
        while self.pending.len() >= 4 {
            let size = usize::from(u16::from_be_bytes([self.pending[1], self.pending[2]])) + 5;
            if self.pending[0] != 0x5a || !(7..=MAX_PACKET_SIZE).contains(&size) {
                *self = Self::default();
                break;
            }
            if self.pending.len() < size {
                break;
            }
            let frame: Vec<_> = self.pending.drain(..size).collect();
            let end = frame.len() - 2;
            if crc(&frame[..end]).to_be_bytes() != frame[end..] {
                self.message = None;
                continue;
            }
            match frame[3] {
                0 => ready.push(frame),
                1 if frame[4] == 0 && end >= 7 => {
                    self.message = Some((1, frame[5..end].to_vec()));
                }
                kind @ (2 | 3) => {
                    if let Some((index, mut body)) = self.message.take()
                        && index == frame[4]
                        && body.len() + end - 5 <= MAX_PACKET_SIZE - 6
                    {
                        body.extend_from_slice(&frame[5..end]);
                        if kind == 3 {
                            ready.push(packet(body[0], body[1], &body[2..]));
                        } else {
                            self.message = Some((index.wrapping_add(1), body));
                        }
                    }
                }
                _ => self.message = None,
            }
        }
        ready
    }
}

fn negotiation_request(
    client_id: &[u8; 16],
    encryption_method: Option<u8>,
    first: bool,
) -> Vec<u8> {
    let mut payload = vec![1, 1, 4, 2, 1, if first { 1 } else { 2 }, 5, 16];
    payload.extend_from_slice(client_id);
    payload.extend_from_slice(&[3, 1, 1, 4, 1, 0, 6, 0, 7, 5]);
    payload.extend_from_slice(b"Linux");
    if encryption_method == Some(1) {
        payload.extend_from_slice(&[13, 1, 1]);
    }
    request_payload(0x33, &payload)
}

fn negotiation_response(frame: &[u8]) -> Option<u32> {
    if let Some([code]) = response(frame, 0x33, 0x7f) {
        return Some(u32::from(*code));
    }
    let mode = response(frame, 0x33, 1);
    if let Some([code]) = response(frame, 0x33, 2) {
        return Some(u32::from(if mode == Some(&[4]) { code ^ 4 } else { *code }));
    }
    (mode == Some(&[1])).then_some(0x0186a0)
}

fn response(frame: &[u8], command: u8, wanted_tag: u8) -> Option<&[u8]> {
    packet_tag(frame, 1, command, wanted_tag)
}

fn packet_tag(frame: &[u8], service: u8, command: u8, wanted_tag: u8) -> Option<&[u8]> {
    if frame.len() < 8
        || frame[0] != 0x5a
        || frame[3..6] != [0, service, command]
        || usize::from(u16::from_be_bytes([frame[1], frame[2]])) + 5 != frame.len()
    {
        return None;
    }
    let checksum = frame.len() - 2;
    if crc(&frame[..checksum]).to_be_bytes() != frame[checksum..] {
        return None;
    }
    let mut data = &frame[6..checksum];
    while let Some((&tag, tail)) = data.split_first() {
        let (length, tail) = tlv_length(tail)?;
        let (value, rest) = tail.split_at_checked(length)?;
        if tag == wanted_tag {
            return Some(value);
        }
        data = rest;
    }
    None
}

pub(crate) fn tlv_length(mut bytes: &[u8]) -> Option<(usize, &[u8])> {
    let mut length = 0usize;
    for _ in 0..3 {
        let (&byte, rest) = bytes.split_first()?;
        length = length * 128 + usize::from(byte & 127);
        if length > MAX_PACKET_SIZE {
            return None;
        }
        if byte & 128 == 0 {
            return Some((length, rest));
        }
        bytes = rest;
    }
    None
}

#[derive(Clone)]
pub struct Band {
    pub name: String,
    pub address: bluer::Address,
    pub paired: bool,
}

pub async fn discover() -> Result<Vec<Band>> {
    let session = Session::new().await.context(tr!(
        "Could not reach BlueZ.",
        "BlueZ hizmetine ulaşılamadı."
    ))?;
    let adapter = session.default_adapter().await.context(tr!(
        "Bluetooth adapter not found.",
        "Bluetooth adaptörü bulunamadı."
    ))?;
    ensure!(
        adapter.is_powered().await?,
        tr!("Bluetooth is off.", "Bluetooth kapalı.")
    );
    adapter
        .set_discovery_filter(DiscoveryFilter {
            transport: DiscoveryTransport::Le,
            ..Default::default()
        })
        .await?;
    let scan = adapter.discover_devices_with_changes().await?;
    pin_mut!(scan);
    let deadline = Instant::now() + Duration::from_secs(6);
    let mut found = BTreeMap::new();
    while let Ok(Some(event)) = timeout_at(deadline, scan.next()).await {
        match event {
            AdapterEvent::DeviceAdded(address) => {
                let device = adapter.device(address)?;
                if let Ok(Some(name)) = timeout_at(deadline, device.name())
                    .await
                    .unwrap_or(Ok(None))
                    && name.to_ascii_lowercase().starts_with("huawei band 10")
                {
                    let paired = timeout_at(deadline, device.is_paired())
                        .await
                        .ok()
                        .and_then(Result::ok)
                        .unwrap_or(false);
                    found.insert(
                        address,
                        Band {
                            name,
                            address,
                            paired,
                        },
                    );
                }
            }
            AdapterEvent::DeviceRemoved(address) => {
                found.remove(&address);
            }
            _ => {}
        }
    }
    Ok(found.into_values().collect())
}

#[derive(Debug)]
pub struct LinkParameters {
    auth_version: u8,
    support_type: Option<u8>,
    auth_algorithm: Option<u8>,
    bond_state: Option<u8>,
    encryption_method: Option<u8>,
    slice_size: Option<u16>,
}

fn link_parameters(frame: &[u8]) -> Option<LinkParameters> {
    let auth_version = *response(frame, 1, 5)?.get(1)?;
    let byte = |tag| match response(frame, 1, tag) {
        Some([value]) => Some(*value),
        _ => None,
    };
    Some(LinkParameters {
        auth_version,
        support_type: byte(7),
        auth_algorithm: byte(8),
        bond_state: byte(9),
        encryption_method: byte(12),
        slice_size: response(frame, 1, 2)
            .and_then(|value| value.try_into().ok())
            .map(u16::from_be_bytes),
    })
}

pub struct Status {
    pub battery: Option<u8>,
    pub firmware: Option<String>,
    pub huawei_message: Option<String>,
    activity: Vec<Record>,
}

#[cfg(test)]
pub async fn inspect(band: Band) -> Result<Status> {
    status_with_task(band, false, SessionTask::Battery).await
}

pub async fn activate_after_reset(
    band: Band,
    fresh: bool,
    accept_agreements: bool,
    locale: Option<&'static str>,
) -> Result<Status> {
    ensure!(
        band.paired,
        tr!(
            "Pair the band in your Linux Bluetooth settings first.",
            "Önce bilekliği Omarchy Bluetooth menüsünden eşleştir."
        )
    );
    status_with_task(
        band,
        true,
        if fresh {
            SessionTask::PairAfterReset {
                accept_agreements,
                locale,
            }
        } else {
            SessionTask::Battery
        },
    )
    .await
}

#[derive(Clone, Copy)]
pub enum SyncKind {
    Activity,
    Sleep,
    TruSleep,
    Stress,
    #[allow(dead_code)]
    Emotions,
    Workouts,
}

impl SyncKind {
    fn hours(self) -> u32 {
        match self {
            Self::Activity => 24,
            Self::Sleep => 48,
            Self::TruSleep | Self::Stress | Self::Emotions => 168,
            Self::Workouts => 720,
        }
    }
}

struct SyncWindow {
    kind: SyncKind,
    start: u32,
    end: u32,
    source: String,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Alarm {
    pub index: u8,
    pub enabled: bool,
    pub hour: u8,
    pub minute: u8,
    pub repeat: u8,
    pub name: String,
}

pub const MAX_EVENT_ALARMS: usize = 5;
pub const MAX_ALARM_NAME_BYTES: usize = 24;

pub struct AlarmChange {
    pub original: Option<Alarm>,
    pub updated: Option<Alarm>,
}

pub struct AlarmUpdate {
    pub alarms: Vec<Alarm>,
    pub confirmed: bool,
}

pub const DEVICE_LANGUAGES: &[(&str, &str)] = &[
    ("Türkçe", "tr-TR"),
    ("English", "en-GB"),
    ("Deutsch", "de-DE"),
    ("Français", "fr-FR"),
    ("Español", "es-ES"),
    ("Italiano", "it-IT"),
    ("Português", "pt-PT"),
    ("Русский", "ru-RU"),
    ("العربية", "ar-SA"),
    ("简体中文", "zh-CN"),
    ("日本語", "ja-JP"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Watchface {
    pub file_name: String,
    pub display_name: String,
    pub version: String,
    pub current: bool,
    pub factory: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MeasurementSupport {
    pub language: bool,
    pub trusleep: bool,
    pub auto_hr: bool,
    pub auto_spo2: bool,
    pub auto_stress: bool,
    pub emotion: bool,
    pub activity_reminder: bool,
    pub notifications: bool,
    pub weather: bool,
    pub music_info: bool,
    pub find_device: bool,
    pub smart_alarm: bool,
    pub activate_on_lift: bool,
    pub dnd: bool,
    pub date_format: bool,
    pub wear_location: bool,
    pub rotate_wrist: bool,
    pub disconnect_alert: bool,
    pub dnd_not_worn: bool,
    pub user_profile: bool,
    pub precision_weight: bool,
    pub step_goal: bool,
    pub hr_zones: bool,
    pub hr_zones_extended: bool,
    pub hr_zones_p2p: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HeartRateZonesConfig {
    pub warning_enabled: bool,
    pub warning_limit: u8,
    pub zone1: u8,
    pub zone2: u8,
    pub zone3: u8,
    pub zone4: u8,
    pub zone5: u8,
    pub max_hr: u8,
}

impl Default for HeartRateZonesConfig {
    fn default() -> Self {
        Self {
            warning_enabled: true,
            warning_limit: 180,
            zone1: 95,
            zone2: 114,
            zone3: 133,
            zone4: 152,
            zone5: 171,
            max_hr: 190,
        }
    }
}

impl HeartRateZonesConfig {
    pub fn for_age(age: u8) -> Self {
        let max_hr = 220u8.saturating_sub(age).clamp(100, 220);
        let pct = |p: u16| ((u16::from(max_hr) * p + 50) / 100) as u8;
        Self {
            warning_enabled: true,
            warning_limit: max_hr,
            zone1: pct(50),
            zone2: pct(60),
            zone3: pct(70),
            zone4: pct(80),
            zone5: pct(90),
            max_hr,
        }
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            (100..=220).contains(&self.warning_limit),
            tr!(
                "Warning threshold must be between 100 and 220 bpm.",
                "Uyarı eşiği 100 ile 220 atım/dk arasında olmalı."
            )
        );
        ensure!(
            self.zone1 >= 40
                && self.zone1 < self.zone2
                && self.zone2 < self.zone3
                && self.zone3 < self.zone4
                && self.zone4 < self.zone5
                && self.zone5 < self.max_hr
                && self.max_hr <= 220,
            tr!(
                "Heart rate zones must increase in order (40 ≤ Z1 < Z2 < Z3 < Z4 < Z5 < Max ≤ 220).",
                "Nabız bölgeleri artan sırada olmalı (40 ≤ B1 < B2 < B3 < B4 < B5 < Maks ≤ 220)."
            )
        );
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeartRateZonesTransport {
    P2pTrack,
    Extended,
    Simple,
}

impl HeartRateZonesTransport {
    pub fn from_support(support: &MeasurementSupport) -> Self {
        if support.hr_zones_p2p {
            Self::P2pTrack
        } else if support.hr_zones_extended {
            Self::Extended
        } else {
            Self::Simple
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceFeatures {
    pub alarms_read: bool,
    pub alarms: Vec<Alarm>,
    pub watchface_resolution: Option<(u32, u32)>,
    pub watchfaces: Vec<Watchface>,
    pub watchface_file_type: Option<u8>,
    pub live_heart_rate: bool,
    pub measurement_support: MeasurementSupport,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeasurementSetting {
    TruSleep,
    AutoHeartRate,
    AutoSpo2,
    AutoStress,
    #[allow(dead_code)]
    Emotion,
    ActivityReminder,
    ActivateOnLift,
    DoNotDisturb,
    RotateWrist,
    DisconnectAlert,
    DndNotWorn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)]
pub enum DateOrder {
    YearFirst = 1,
    MonthFirst = 2,
    DayFirst = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayChoice {
    Wrist { left: bool },
    DateTime { date: DateOrder, hours24: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gender {
    Male,
    Female,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UserProfile {
    pub height_cm: u8,
    pub weight_kg: u8,
    pub precision_weight: bool,
    pub birth: chrono::NaiveDate,
    pub gender: Gender,
    pub step_goal: u32,
}

#[derive(Default)]
pub struct SyncAllResult {
    pub records: Vec<Record>,
    pub features: Option<DeviceFeatures>,
    pub battery: Option<u8>,
    pub firmware: Option<String>,
    pub weather_synced: bool,
    pub warnings: Vec<String>,
}

type SyncReportSlot = std::sync::Arc<std::sync::Mutex<Option<SyncAllResult>>>;

enum SessionTask {
    Battery,
    PairAfterReset {
        accept_agreements: bool,
        locale: Option<&'static str>,
    },
    Health(SyncWindow),
    All {
        end: u32,
        source: String,
        weather: Option<weather::Observation>,
        report: SyncReportSlot,
    },
    ReadFeatures(std::sync::Arc<std::sync::Mutex<Option<DeviceFeatures>>>),
    ChangeAlarm(
        AlarmChange,
        std::sync::Arc<std::sync::Mutex<Option<AlarmUpdate>>>,
    ),
    UploadWatchface(Vec<u8>, Arc<AtomicU8>),
    UploadGalleryPhoto(gallery::Photo, Arc<AtomicU8>),
    ActivateWatchface(String, String),
    DeleteWatchface(String, String),
    HeartRateOnce(
        String,
        Arc<Mutex<HeartProgress>>,
        Arc<AtomicBool>,
        Arc<Mutex<Option<HeartOutcome>>>,
    ),
    StressOnce {
        calibrate: bool,
        progress: Arc<Mutex<HeartProgress>>,
        stop: Arc<AtomicBool>,
        slot: Arc<Mutex<Option<StressOutcome>>>,
    },
    SetMeasurement(MeasurementSetting, bool),
    SetDisplayChoice(DisplayChoice),
    SetProfile {
        profile: UserProfile,
        info: bool,
        goal: bool,
    },
    SetHeartRateZones(HeartRateZonesConfig, HeartRateZonesTransport),
    SetLanguage(&'static str, bool),
    SendWeather(weather::Observation),
    FindDevice {
        stop: Arc<AtomicBool>,
        pending: Arc<AtomicBool>,
    },
    StopAlert,
    SendNotification(String, String),
    MusicSession(MusicInfo, MusicSessionEnd),
}

#[derive(Default)]
pub struct MusicProgress {
    pub stop: AtomicBool,
    pub accepted: AtomicBool,
    pub requested: AtomicBool,
    pub controlled: AtomicBool,
    pub waiting_for_screen: AtomicBool,
}

enum MusicSessionEnd {
    User(Arc<MusicProgress>),
    #[cfg(test)]
    FirstAcknowledgement,
}

pub async fn send_notification(band: Band, title: String, body: String) -> Result<()> {
    status_with_task(band, false, SessionTask::SendNotification(title, body)).await?;
    Ok(())
}

pub async fn run_music_session(
    band: Band,
    artist: String,
    title: String,
    stop: Arc<MusicProgress>,
) -> Result<()> {
    let music = if artist.is_empty() && title.is_empty() {
        mpris::active()?
    } else {
        ensure!(
            !title.is_empty(),
            tr!("Enter a track title.", "Şarkı adı gir.")
        );
        MusicInfo {
            player: None,
            artist,
            title,
            state: PlaybackState::Playing,
            volume: 8,
        }
    };
    status_with_task(
        band,
        false,
        SessionTask::MusicSession(music, MusicSessionEnd::User(stop)),
    )
    .await?;
    Ok(())
}

pub async fn sync_all(band: Band, weather: Option<weather::Observation>) -> Result<SyncAllResult> {
    let end = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    let end = u32::try_from(end).context(tr!(
        "System date not supported by the band.",
        "Sistem tarihi bileklik tarafından desteklenmiyor."
    ))?;
    let source = format!("HUAWEI Band 10 ({})", band.name);
    let slot = std::sync::Arc::new(std::sync::Mutex::new(None));
    let status = status_with_task(
        band,
        false,
        SessionTask::All {
            end,
            source,
            weather,
            report: slot.clone(),
        },
    )
    .await;
    let report = slot.lock().unwrap().take();
    finish_sync(report, status)
}

fn finish_sync(report: Option<SyncAllResult>, status: Result<Status>) -> Result<SyncAllResult> {
    let mut result = match report {
        Some(report) => report,
        None => {
            status?;
            anyhow::bail!(tr!(
                "No sync result from the band.",
                "Bileklik eşitleme sonucu alınamadı."
            ));
        }
    };
    match status {
        Ok(status) => {
            result.battery = status.battery;
            result.firmware = status.firmware;
        }
        Err(error) if result.records.is_empty() && result.features.is_none() => return Err(error),
        Err(error) => result.warnings.push(tr_format!(
            "Device query incomplete. {error:#}",
            "Cihaz sorgusu tamamlanamadı. {error:#}"
        )),
    }
    Ok(result)
}

pub async fn set_measurement_setting(
    band: Band,
    setting: MeasurementSetting,
    enabled: bool,
) -> Result<()> {
    status_with_task(band, false, SessionTask::SetMeasurement(setting, enabled)).await?;
    Ok(())
}

pub async fn read_device_features(band: Band) -> Result<DeviceFeatures> {
    let slot = std::sync::Arc::new(std::sync::Mutex::new(None));
    status_with_task(band, false, SessionTask::ReadFeatures(slot.clone())).await?;
    Ok(slot.lock().unwrap().take().unwrap_or_default())
}

pub async fn change_alarm(band: Band, change: AlarmChange) -> Result<AlarmUpdate> {
    let slot = std::sync::Arc::new(std::sync::Mutex::new(None));
    status_with_task(band, false, SessionTask::ChangeAlarm(change, slot.clone())).await?;
    slot.lock().unwrap().take().context(tr!(
        "Could not retrieve current alarms.",
        "Güncel alarm listesi alınamadı."
    ))
}

pub async fn set_language(band: Band, locale: &'static str, imperial: bool) -> Result<()> {
    status_with_task(band, false, SessionTask::SetLanguage(locale, imperial)).await?;
    Ok(())
}

pub async fn send_weather(band: Band, observation: weather::Observation) -> Result<()> {
    status_with_task(band, false, SessionTask::SendWeather(observation)).await?;
    Ok(())
}

pub async fn activate_watchface(band: Band, file_name: String, version: String) -> Result<()> {
    status_with_task(
        band,
        false,
        SessionTask::ActivateWatchface(file_name, version),
    )
    .await?;
    Ok(())
}

pub async fn delete_watchface(band: Band, file_name: String, version: String) -> Result<()> {
    status_with_task(
        band,
        false,
        SessionTask::DeleteWatchface(file_name, version),
    )
    .await?;
    Ok(())
}

pub async fn measure_heart_rate(
    band: Band,
    progress: Arc<Mutex<HeartProgress>>,
    stop: Arc<AtomicBool>,
) -> Result<HeartOutcome> {
    let slot = Arc::new(Mutex::new(None));
    let source = format!("HUAWEI Band 10 ({})", band.name);
    status_with_task(
        band,
        false,
        SessionTask::HeartRateOnce(source, progress, stop, slot.clone()),
    )
    .await?;
    Ok(slot
        .lock()
        .unwrap()
        .take()
        .unwrap_or(HeartOutcome::NoSignal))
}

pub async fn measure_stress(
    band: Band,
    calibrate: bool,
    progress: Arc<Mutex<HeartProgress>>,
    stop: Arc<AtomicBool>,
) -> Result<StressOutcome> {
    let slot = Arc::new(Mutex::new(None));
    status_with_task(
        band,
        false,
        SessionTask::StressOnce {
            calibrate,
            progress,
            stop,
            slot: slot.clone(),
        },
    )
    .await?;
    Ok(slot
        .lock()
        .unwrap()
        .take()
        .unwrap_or(StressOutcome::NoSignal))
}

pub async fn set_display_choice(band: Band, choice: DisplayChoice) -> Result<()> {
    status_with_task(band, false, SessionTask::SetDisplayChoice(choice)).await?;
    Ok(())
}

pub async fn send_profile(band: Band, profile: UserProfile, info: bool, goal: bool) -> Result<()> {
    status_with_task(
        band,
        false,
        SessionTask::SetProfile {
            profile,
            info,
            goal,
        },
    )
    .await?;
    Ok(())
}

pub async fn send_heart_rate_zones(
    band: Band,
    config: HeartRateZonesConfig,
    transport: HeartRateZonesTransport,
) -> Result<()> {
    config.validate()?;
    status_with_task(
        band,
        false,
        SessionTask::SetHeartRateZones(config, transport),
    )
    .await?;
    Ok(())
}

pub async fn sync(band: Band, kind: SyncKind) -> Result<Vec<Record>> {
    let end = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    let end = u32::try_from(end).context(tr!(
        "System date not supported by the band.",
        "Sistem tarihi bileklik tarafından desteklenmiyor."
    ))?;
    let window = SyncWindow {
        kind,
        start: end.saturating_sub(kind.hours() * 3600),
        end,
        source: format!("HUAWEI Band 10 ({})", band.name),
    };
    Ok(status_with_task(band, false, SessionTask::Health(window))
        .await?
        .activity)
}

mod connection;
pub use connection::{connected, release_to_phone, session_expired, start_worker, stop_worker};

async fn status_with_task(band: Band, pair: bool, task: SessionTask) -> Result<Status> {
    if let Some(sender) = connection::WORKER.get() {
        return connection::submit(sender, band, pair, task).await;
    }
    connection::standalone(&band, pair, task).await
}

fn format_connect_or_gatt_error(err: bluer::Error, paired: bool) -> anyhow::Error {
    if !paired {
        return anyhow::anyhow!(tr!(
            "Pair the band in Linux Bluetooth settings first, then scan again.",
            "Önce bilekliği Linux Bluetooth ayarlarından eşleştir, sonra tekrar ara."
        ));
    }
    if err.kind == bluer::ErrorKind::ServicesUnresolved {
        return anyhow::anyhow!(tr!(
            "Bluetooth GATT services could not be resolved. Make sure the band is nearby and paired in Linux Bluetooth settings.",
            "Bluetooth GATT servisleri çözülemedi. Bilekliğin yakında ve Linux Bluetooth ayarlarında eşleşmiş olduğundan emin ol."
        ));
    }
    err.into()
}

async fn run_request(
    band: &Band,
    pair: bool,
    task: SessionTask,
    link: &mut Option<connection::Link>,
) -> Result<Status> {
    ensure!(
        matches!(&task, SessionTask::StopAlert)
            || !crate::companion::ACTIVE.load(std::sync::atomic::Ordering::Acquire),
        tr!(
            "End the iPhone session first.",
            "Önce iPhone oturumunu sonlandırın."
        )
    );
    let duration = match task {
        SessionTask::MusicSession(..) => 86400,
        SessionTask::UploadWatchface(..) | SessionTask::UploadGalleryPhoto(..) => 900,
        _ => 175,
    };
    if let Some(active) = link {
        if !pair
            && !active.expired
            && active.device.address() == band.address
            && active.alive().await
            && !active.session_rejected(Duration::from_secs(6)).await
        {
            return timeout(Duration::from_secs(duration), active.execute(task))
                .await
                .context(tr!(
                    "Band operation timed out.",
                    "Bileklik işlemi zaman aşımına uğradı."
                ))?;
        }
        connection::close(link).await;
    }
    let account = format!("hichain:{}", band.address);
    let stored = if band.paired && !matches!(task, SessionTask::PairAfterReset { .. }) {
        secrets::lookup(&account).ok().flatten()
    } else {
        None
    };
    let authenticate = pair || stored.as_deref().is_some_and(|entry| entry.contains(':'));
    ensure!(
        matches!(task, SessionTask::Battery) || authenticate,
        tr!(
            "Complete HiChain pairing first.",
            "Önce HiChain eşleştirmesini tamamla."
        )
    );
    let session = Session::new().await?;
    let adapter = session.default_adapter().await?;
    let device = adapter.device(band.address)?;
    let was_connected = timeout(Duration::from_secs(3), device.is_connected()).await??;
    let session_timeout = if authenticate { duration } else { 21 };
    let result = timeout(Duration::from_secs(session_timeout), async {
        if !was_connected {
            device
                .connect()
                .await
                .map_err(|err| format_connect_or_gatt_error(err, band.paired))?;
        }
        let mut status = Status {
            battery: None,
            firmware: None,
            huawei_message: None,
            activity: Vec::new(),
        };
        let (mut writer, mut reader) = (None, None);
        for service in device
            .services()
            .await
            .map_err(|err| format_connect_or_gatt_error(err, band.paired))?
        {
            let uuid = service.uuid().await?;
            for ch in service.characteristics().await? {
                let id = ch.uuid().await?;
                match () {
                    _ if short_uuid(&uuid, 0x180f) && short_uuid(&id, 0x2a19) => {
                        if let Ok(value) = ch.read().await {
                            status.battery = value.first().copied().filter(|level| *level <= 100);
                        }
                    }
                    _ if short_uuid(&uuid, 0x180a) && short_uuid(&id, 0x2a26) => {
                        if let Ok(value) = ch.read().await {
                            status.firmware = String::from_utf8(value).ok();
                        }
                    }
                    _ if short_uuid(&uuid, 0xfe86) && short_uuid(&id, 0xfe01) => writer = Some(ch),
                    _ if short_uuid(&uuid, 0xfe86) && short_uuid(&id, 0xfe02) => reader = Some(ch),
                    _ => {}
                }
            }
        }
        if let (Some(writer), Some(reader)) = (writer, reader) {
            if authenticate {
                let (channel,key,client) = authenticate_channel(writer, reader, &account, stored, pair).await?;
                let purpose = format!("local-mode:{}",band.address);
                let fresh = matches!(task, SessionTask::PairAfterReset { .. });
                let offline = fresh || secrets::lookup(&purpose)?.is_some_and(|v|v.as_str()==client);
                let active = link.insert(connection::Link {
                    offline,
                    device: device.clone(), device_name: band.name.clone(), owned: !was_connected,
                    channel, key, firmware: status.firmware, initialized: false,
                    check_at: Some(Instant::now() + Duration::from_secs(35)), expired: false,
                });
                let status=active.execute(task).await?;
                if fresh { secrets::store(&purpose,&client)?; }
                return Ok(status);
            }
            match timeout(Duration::from_secs(12), read_huawei_status(writer, reader, band.paired)).await {
                Ok(Ok((link, battery, auth_type))) => {
                    status.battery = status.battery.or(battery);
                    status.huawei_message = Some(match link {
                        Some(parameters) => {
                            let byte = |value: Option<u8>| value.map_or("—".into(), |n| format!("{n:#04x}"));
                            tr_format!("Huawei protocol responded. HiChain session not established.\nAuthentication version {:#04x} · Device mode {} · Algorithm {} · Bond status {} · Encryption {}", "Huawei protokolü yanıt verdi. HiChain oturumu henüz kurulmadı.\nKimlik doğrulama sürümü {:#04x} · Cihaz modu {} · Algoritma {} · Bağ durumu {} · Şifreleme {}",
                                parameters.auth_version, byte(parameters.support_type),
                                byte(parameters.auth_algorithm), byte(parameters.bond_state),
                                byte(parameters.encryption_method),
                            ) + &match auth_type {
                                Some(code) => tr_format!("\nSecurity negotiation response {code:#04x}", "\nGüvenlik müzakeresi yanıtı {code:#04x}"),
                                None if band.paired && parameters.support_type == Some(4) =>
                                    tr!("\nSecurity negotiation returned no method code.", "\nGüvenlik müzakeresinden yöntem kodu alınamadı.").into(),
                                None => String::new(),
                            }
                        }
                        None => tr!("Huawei service found. No response to the connection parameter query.", "Huawei servisi bulundu. Bağlantı parametreleri sorgusu yanıtsız kaldı.").into(),
                    });
                }
                Ok(Err(_)) => status.huawei_message = Some(tr!("Could not open Huawei GATT notifications or send a write request.", "Huawei GATT bildirim kanalı veya yazma isteği açılamadı.").into()),
                Err(_) => status.huawei_message = Some(tr!("Huawei status query timed out.", "Huawei durum sorgusu zaman aşımına uğradı.").into()),
            }
        } else {
            ensure!(!authenticate, tr!("Huawei GATT channel not found.", "Huawei GATT iletişim kanalı bulunamadı."));
            status.huawei_message = Some(
                if !band.paired {
                    tr!(
                        "Pair the band in Linux Bluetooth settings first, then scan again.",
                        "Önce bilekliği Linux Bluetooth ayarlarından eşleştir, sonra tekrar ara."
                    )
                } else {
                    tr!("Huawei GATT channel not found.", "Huawei GATT iletişim kanalı bulunamadı.")
                }
                .into(),
            );
        }
        Ok(status)
    })
    .await;
    if !was_connected && link.is_none() {
        let _ = timeout(Duration::from_secs(3), device.disconnect()).await;
    }
    result.context(tr!(
        "Band status query timed out.",
        "Bileklik durum sorgusu zaman aşımına uğradı."
    ))?
}

async fn read_huawei_status(
    writer: Characteristic,
    reader: Characteristic,
    paired: bool,
) -> Result<(Option<LinkParameters>, Option<u8>, Option<u32>)> {
    use bluer::gatt::{WriteOp, remote::CharacteristicWriteRequest};

    let mut notifications = Notifications::default();
    let stream = reader
        .notify()
        .await?
        .flat_map(|bytes| futures_util::stream::iter(notifications.push(&bytes)));
    pin_mut!(stream);
    let flags = writer.flags().await?;
    let options = CharacteristicWriteRequest {
        op_type: if flags.write {
            WriteOp::Request
        } else {
            WriteOp::Command
        },
        ..Default::default()
    };
    // Read link parameters first, leaving authentication and bonding untouched.
    writer
        .write_ext(&request(1, &[1, 2, 3, 4]), &options)
        .await?;
    let link = timeout(Duration::from_secs(3), async {
        while let Some(frame) = stream.next().await {
            if let Some(parameters) = link_parameters(&frame) {
                return Some(parameters);
            }
        }
        None
    })
    .await
    .unwrap_or(None);

    writer.write_ext(&request(8, &[1]), &options).await?;
    let battery = timeout(Duration::from_secs(3), async {
        while let Some(frame) = stream.next().await {
            if let Some([level @ 0..=100]) = response(&frame, 8, 1) {
                return Some(*level);
            }
        }
        None
    })
    .await
    .unwrap_or(None);
    // Probe the advertised security method. Stop before requesting a PIN or storing a bond.
    let mut auth_type = None;
    if let Some(parameters) = &link
        && paired
        && parameters.support_type == Some(4)
    {
        let mut random = [0u8; 8];
        getrandom::fill(&mut random).map_err(|_| {
            anyhow::anyhow!(tr!(
                "Could not generate request ID.",
                "Sorgu kimliği üretilemedi."
            ))
        })?;
        let mut client_id = [0u8; 16];
        let hex = b"0123456789abcdef";
        for (output, byte) in client_id.as_chunks_mut::<2>().0.iter_mut().zip(random) {
            output[0] = hex[usize::from(byte >> 4)];
            output[1] = hex[usize::from(byte & 15)];
        }
        let frame = negotiation_request(&client_id, parameters.encryption_method, true);
        let slice_size = usize::from(parameters.slice_size.unwrap_or(20)).clamp(20, 244);
        let mut sent = true;
        for piece in encode_frames(frame, slice_size)? {
            if writer.write_ext(&piece, &options).await.is_err() {
                sent = false;
                break;
            }
        }
        if sent {
            auth_type = timeout(Duration::from_secs(3), async {
                while let Some(frame) = stream.next().await {
                    if let Some(code) = negotiation_response(&frame) {
                        return Some(code);
                    }
                }
                None
            })
            .await
            .unwrap_or(None);
        }
    }
    Ok((link, battery, auth_type))
}

static WEATHER_REQUEST: AtomicBool = AtomicBool::new(false);
pub fn take_weather_request() -> bool {
    WEATHER_REQUEST.swap(false, Ordering::Relaxed)
}

static FIND_PHONE_EVENT: AtomicU8 = AtomicU8::new(0);
pub fn take_find_phone_event() -> Option<bool> {
    match FIND_PHONE_EVENT.swap(0, Ordering::Relaxed) {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

static MUSIC_SCREEN_OPEN: AtomicBool = AtomicBool::new(false);

fn parse_find_phone_event(service: u8, command: u8, data: &[u8]) -> Option<bool> {
    let fields = fitness::fields(data).ok()?;
    match (service, command) {
        (0x0b, 0x01) => match find_tlv(&fields, 0x01) {
            Some([1]) => Some(true),
            Some([0] | [2]) => Some(false),
            _ => None,
        },
        (0x37, 0x01) => {
            let is_find_phone = [0x01u8, 0x02].into_iter().any(|tag| {
                find_tlv(&fields, tag).is_some_and(|v| {
                    std::str::from_utf8(v)
                        .is_ok_and(|s| s.to_ascii_lowercase().contains("findphone"))
                })
            });
            if !is_find_phone {
                return None;
            }
            if let Some(list) = find_tlv(&fields, 0x83)
                && let Ok(list_fields) = fitness::fields(list)
                && let Some(item) = find_tlv(&list_fields, 0x84)
                && let Ok(item_fields) = fitness::fields(item)
                && let Some(&[action]) = find_tlv(&item_fields, 0x06)
            {
                return Some(action == 2);
            }
            Some(true)
        }
        _ => None,
    }
}

// Only respond to requested protocol fields. Never disclose host identifiers.
fn phone_reply(request: &[u8]) -> Result<Vec<u8>> {
    let mut reply = Vec::new();
    for (tag, _) in fitness::fields(request)? {
        let value: &[u8] = match tag {
            2 | 4 | 0x15 => &[],
            8 => b"14",
            0x11 => &1_600_103_320u32.to_be_bytes(),
            0x10 | 0x13 | 0x14 | 0x16 => &[0],
            _ => continue,
        };
        hichain::tlv(&mut reply, tag, value);
    }
    Ok(reply)
}

struct Channel {
    event_key: Option<Zeroizing<Vec<u8>>>,
    writer: Characteristic,
    stream: Pin<Box<dyn Stream<Item = Vec<u8>>>>,
    options: bluer::gatt::remote::CharacteristicWriteRequest,
    slice_size: usize,
    gps_location_supported: bool,
    gps_coords: Option<(f64, f64)>,
}

impl Channel {
    async fn handle_event(&mut self, frame: &[u8]) -> Result<()> {
        let Some(key) = self.event_key.as_ref().map(|k| k.to_vec()) else {
            return Ok(());
        };
        let Some(&[0, service, command]) = frame.get(3..6) else {
            return Ok(());
        };
        if service == MUSIC_SERVICE {
            match parse_music_message(&key, frame)? {
                Some(MusicMessage::StatusRequest) => {
                    MUSIC_SCREEN_OPEN.store(true, Ordering::Relaxed);
                    acknowledge_music(self, &key, MUSIC_STATUS).await?;
                    let info = mpris::active().unwrap_or_else(|_| mpris::idle_info());
                    let _ = send_music_on_channel(self, &key, &info).await;
                }
                Some(MusicMessage::Control { button, volume }) => {
                    MUSIC_SCREEN_OPEN.store(true, Ordering::Relaxed);
                    acknowledge_music(self, &key, MUSIC_CONTROL).await?;
                    let mut info = mpris::active().unwrap_or_else(|_| mpris::idle_info());
                    let _ = mpris::control(&mut info, button, volume);
                    tokio::time::sleep(Duration::from_millis(120)).await;
                    let updated = mpris::active().unwrap_or(info);
                    let _ = send_music_on_channel(self, &key, &updated).await;
                }
                Some(MusicMessage::ScreenClosed | MusicMessage::InfoDeferred) => {
                    MUSIC_SCREEN_OPEN.store(false, Ordering::Relaxed);
                }
                _ => {}
            }
            return Ok(());
        }
        if !matches!(
            (service, command),
            (1, 0x10) | (SVC_WEATHER, 4) | (SVC_GPS, GPS_CMD_REQUEST) | (0x0b, 0x01) | (0x37, 0x01)
        ) {
            return Ok(());
        }
        let decrypted = decrypt_service_frame(&key, frame, service, command)?;
        let raw = frame
            .get(6..frame.len().saturating_sub(2))
            .context(tr!("Incomplete band event.", "Eksik bileklik olayı."))?;
        let data = decrypted.as_deref().map_or(raw, Vec::as_slice);
        if service == 1 {
            let reply = phone_reply(data)?;
            if !reply.is_empty() {
                self.send(encrypted_packet(&key, 1, 0x10, &reply)?).await?;
            }
        } else if service == SVC_WEATHER {
            match parse_weather_event(data)? {
                WeatherEvent::Refresh => {
                    WEATHER_REQUEST.store(true, Ordering::Relaxed);
                    self.send(encrypted_packet(
                        &key,
                        SVC_WEATHER,
                        4,
                        &weather_ok_payload(),
                    )?)
                    .await?;
                }
                WeatherEvent::Acknowledge => {
                    self.send(encrypted_packet(
                        &key,
                        SVC_WEATHER,
                        4,
                        &weather_ok_payload(),
                    )?)
                    .await?;
                }
                WeatherEvent::Ignore => {}
            }
        } else if service == SVC_GPS {
            if find_tlv(&fitness::fields(data)?, 0x01) == Some([2].as_slice()) {
                self.send(encrypted_packet(
                    &key,
                    SVC_GPS,
                    GPS_CMD_REQUEST,
                    &weather_ok_payload(),
                )?)
                .await?;
                if self.gps_location_supported
                    && let Ok(now) = u32::try_from(chrono::Utc::now().timestamp())
                {
                    let (lat, lon) = self.gps_coords.unwrap_or((0.0, 0.0));
                    let _ = self
                        .send(encrypted_packet(
                            &key,
                            SVC_GPS,
                            GPS_CMD_LOCATION,
                            &gps_location_payload(now, lat, lon),
                        )?)
                        .await;
                }
            }
        } else if let Some(start) = parse_find_phone_event(service, command, data) {
            FIND_PHONE_EVENT.store(if start { 1 } else { 2 }, Ordering::Relaxed);
            self.send(encrypted_packet(
                &key,
                service,
                command,
                &weather_ok_payload(),
            )?)
            .await?;
        }
        Ok(())
    }

    async fn send(&mut self, packet: Vec<u8>) -> Result<()> {
        for frame in encode_frames(packet, self.slice_size)? {
            timeout(
                Duration::from_secs(4),
                self.writer.write_ext(&frame, &self.options),
            )
            .await
            .context(tr!(
                "Could not send Huawei command.",
                "Huawei komutu gönderilemedi."
            ))??;
        }
        Ok(())
    }

    async fn recv(&mut self, service: u8, command: u8, wait: u64) -> Result<Zeroizing<Vec<u8>>> {
        timeout(Duration::from_secs(wait), async {
            while let Some(frame) = self.stream.next().await {
                if frame.get(3..6) == Some(&[0, service, command]) {
                    return Ok(Zeroizing::new(frame));
                }
                let _ = self.handle_event(&frame).await;
            }
            anyhow::bail!(tr!(
                "Bluetooth disconnected.",
                "Bluetooth bağlantısı kesildi."
            ))
        })
        .await
        .context(tr!(
            "Band did not respond. Confirm any prompt on the band.",
            "Bileklik yanıt vermedi. Bir onay geldiyse bileklik ekranından kabul et."
        ))?
    }

    async fn exchange(
        &mut self,
        command: u8,
        packet: Vec<u8>,
        wait: u64,
    ) -> Result<Zeroizing<Vec<u8>>> {
        let service = packet[4];
        self.send(packet).await?;
        self.recv(service, command, wait).await
    }

    async fn auth_message(&mut self, message: Vec<u8>, wait: u64) -> Result<Zeroizing<Vec<u8>>> {
        let message = Zeroizing::new(message);
        self.exchange(0x28, request_payload(0x28, &message), wait)
            .await
    }
}

fn reply_summary(frame: &[u8], command: u8) -> String {
    // Record only the public result code and TLV tags, never their values.
    let mut data = frame
        .get(6..frame.len().saturating_sub(2))
        .unwrap_or_default();
    let mut tags = Vec::new();
    while let Some((&tag, rest)) = data.split_first() {
        let Some((length, rest)) = tlv_length(rest) else {
            break;
        };
        let Some((_, rest)) = rest.split_at_checked(length) else {
            break;
        };
        tags.push(format!("{tag:02X}"));
        data = rest;
    }
    let code = response(frame, command, 0x7f)
        .filter(|value| (1..=4).contains(&value.len()))
        .map(|value| tr_format!(" · result 0x{}", " · sonuç 0x{}", hex::encode_upper(value)))
        .unwrap_or_default();
    tr_format!(
        "command {command:02X} · fields [{}]{code}",
        "komut {command:02X} · alanlar [{}]{code}",
        tags.join(", ")
    )
}

fn required(frame: &[u8], command: u8, tag: u8) -> Result<&[u8]> {
    response(frame, command, tag).with_context(|| {
        tr_format!(
            "Band omitted field {tag:02X} ({})",
            "Bileklik {tag:02X} alanını göndermedi ({})",
            reply_summary(frame, command),
        )
    })
}

fn auth_payload(frame: &[u8], step: u8) -> Result<Value> {
    let reply = hichain::parse_payload(required(frame, 0x28, 1)?)
        .with_context(|| reply_summary(frame, 0x28))?;
    ensure!(
        reply["message"]
            .as_u64()
            .is_some_and(|message| message & 15 == u64::from(step)),
        tr!(
            "Unexpected HiChain step from the band.",
            "Bileklik beklenmeyen HiChain adımını döndürdü."
        )
    );
    Ok(reply["payload"].clone())
}

async fn run_hi_chain(
    channel: &mut Channel,
    client: &str,
    secret: &[u8],
    first: bool,
) -> Result<Zeroizing<Vec<u8>>> {
    let exchange = hichain::Exchange::new(client, secret, first)?;
    let reply = channel
        .auth_message(exchange.start()?, if first { 85 } else { 10 })
        .await
        .context(tr!(
            "Could not start HiChain authentication.",
            "HiChain kimlik doğrulaması başlayamadı."
        ))?;
    let peer = auth_payload(&reply, 1).context(tr!(
        "HiChain 1 · Device identity",
        "HiChain 1 · Cihaz kimliği"
    ))?;
    let (proof, keys) = exchange.verify_peer(&peer).context(tr!(
        "HiChain 1 · Device verification",
        "HiChain 1 · Cihaz doğrulaması"
    ))?;
    let reply = channel.auth_message(proof, 10).await?;
    exchange.verify_status(&auth_payload(&reply, 2).context(tr!(
        "HiChain 2 · Mutual authentication",
        "HiChain 2 · Karşılıklı doğrulama"
    ))?)?;
    let token = if first {
        let nonce = hichain::random::<12>()?;
        let challenge = hichain::random::<16>()?;
        let encrypted =
            hichain::encrypt_gcm(&keys.key, &nonce, b"hichain_iso_exchange", &challenge)?;
        let request = exchange.message(
            3,
            json!({"nonce":hex::encode_upper(nonce),"encData":hex::encode_upper(encrypted)}),
        )?;
        let reply = channel.auth_message(request, 14).await?;
        let payload = auth_payload(&reply, 3).context(tr!(
            "HiChain 3 · Session key",
            "HiChain 3 · Oturum anahtarı"
        ))?;
        let nonce = hichain::field(&payload, "nonce")?;
        let encrypted = hichain::field(&payload, "encAuthToken")?;
        let token = hichain::decrypt_gcm(&keys.key, &nonce, &challenge, &encrypted)?;
        ensure!(
            token.len() == 32,
            tr!("Invalid HiChain key.", "HiChain anahtarı geçersiz.")
        );
        token
    } else {
        keys.transaction_key()?
    };
    let reply = channel.auth_message(exchange.finish(&keys)?, 10).await?;
    let confirmation = required(&reply, 0x28, 1)
        .context(tr!("HiChain · Final confirmation", "HiChain · Son onay"))?;
    if confirmation == b"com.huawei.health" {
        ensure!(
            response(&reply, 0x28, 4).is_some_and(|value| value.len() == 1 && value[0] != 0)
                && response(&reply, 0x28, 5) == Some(&[0]),
            tr!(
                "Band did not confirm HiChain pairing.",
                "Bileklik HiChain eşleşmesini onaylamadı."
            )
        );
    } else {
        let confirmation = hichain::parse_payload(confirmation)
            .context(tr!("HiChain · Final confirmation", "HiChain · Son onay"))?;
        let step = confirmation["message"].as_u64().map(|value| value & 15);
        ensure!(
            step == Some(4) || (!first && step == Some(3)),
            tr_format!(
                "Final HiChain confirmation missing ({}).",
                "Bileklik HiChain son onayını vermedi ({}).",
                reply_summary(&reply, 0x28)
            )
        );
    }
    Ok(token)
}

async fn authenticate_channel(
    writer: Characteristic,
    reader: Characteristic,
    account: &str,
    stored: Option<Zeroizing<String>>,
    allow_first: bool,
) -> Result<(Channel, Zeroizing<Vec<u8>>, String)> {
    use bluer::gatt::{WriteOp, remote::CharacteristicWriteRequest};
    let mut notifications = Notifications::default();
    let stream = Box::pin(
        reader
            .notify()
            .await?
            .flat_map(move |bytes| futures_util::stream::iter(notifications.push(&bytes)))
            .fuse(),
    );
    let flags = writer.flags().await?;
    let mut channel = Channel {
        event_key: None,
        writer,
        stream,
        slice_size: 20,
        gps_location_supported: false,
        gps_coords: None,
        options: CharacteristicWriteRequest {
            op_type: if flags.write {
                WriteOp::Request
            } else {
                WriteOp::Command
            },
            ..Default::default()
        },
    };
    let reply = channel
        .exchange(1, request(1, &[1, 2, 3, 4]), 4)
        .await
        .context(tr!(
            "Band did not send connection parameters.",
            "Bileklik bağlantı parametrelerini göndermedi."
        ))?;
    let parameters = link_parameters(&reply).context(tr!(
        "Could not read HiChain connection information.",
        "HiChain bağlantı bilgisi alınamadı."
    ))?;
    ensure!(
        parameters.auth_version == 1 && parameters.support_type == Some(4),
        tr!(
            "Unsupported HiChain version on this band.",
            "Bu bilekliğin HiChain sürümü henüz desteklenmiyor."
        )
    );
    channel.slice_size = usize::from(parameters.slice_size.unwrap_or(20)).clamp(20, 244);

    let (client, cached_token) = match stored.as_deref().and_then(|value| value.split_once(':')) {
        Some((id, token)) => {
            ensure!(
                id.len() == 16 && id.bytes().all(|byte| byte.is_ascii_hexdigit()),
                tr!(
                    "Invalid HiChain identity in keyring.",
                    "Anahtarlıktaki HiChain kimliği geçersiz."
                )
            );
            let token = Zeroizing::new(hex::decode(token).context(tr!(
                "Invalid HiChain key in keyring.",
                "Anahtarlıktaki HiChain anahtarı geçersiz."
            ))?);
            ensure!(
                token.len() == 32,
                tr!(
                    "Invalid HiChain key in keyring.",
                    "Anahtarlıktaki HiChain anahtarı geçersiz."
                )
            );
            (id.to_owned(), Some(token))
        }
        None => {
            ensure!(
                allow_first,
                tr!(
                    "Start HiChain pairing first.",
                    "Önce HiChain eşleştirmesini başlat."
                )
            );
            let id = hex::encode(hichain::random::<8>()?);
            // Verify that the credential store works before requesting the on-band approval.
            // Never overwrite a saved token until the new bind succeeds.
            secrets::verify_writable().context(tr!(
                "Unlock your system keyring for HiChain.",
                "HiChain için sistem anahtarlığını aç."
            ))?;
            (id, None)
        }
    };

    let client_id: &[u8; 16] = client.as_bytes().try_into().context(tr!(
        "Invalid HiChain identity.",
        "HiChain kimliği geçersiz."
    ))?;
    let first = cached_token.is_none();
    let negotiation = negotiation_request(client_id, parameters.encryption_method, first);
    let reply = channel.exchange(0x33, negotiation, 6).await?;
    let method = negotiation_response(&reply).context(tr!(
        "Band did not report the HiChain method.",
        "Bileklik HiChain yöntemini bildirmedi."
    ))?;
    let token = if let Some(token) = cached_token {
        ensure!(
            matches!(method, 6 | 0x0186a0),
            tr!(
                "Band requires HiChain confirmation again.",
                "Bileklik yeniden HiChain onayı istiyor."
            )
        );
        token
    } else {
        ensure!(
            matches!(method, 5 | 0x0186a0),
            tr!(
                "Band declined initial HiChain confirmation.",
                "Bileklik ilk HiChain onayını kabul etmedi."
            )
        );
        let reply = channel
            .exchange(0x2c, request(0x2c, &[1]), 30)
            .await
            .context(tr!(
                "Band did not respond to the PIN request.",
                "Bileklik PIN isteğine yanıt vermedi."
            ))?;
        let pin = hichain::decrypt_pin(
            required(&reply, 0x2c, 1).context(tr!("PIN · Encrypted PIN", "PIN · Şifreli PIN"))?,
            required(&reply, 0x2c, 2)
                .context(tr!("PIN · Initialization vector", "PIN · Başlangıç değeri"))?,
            parameters.encryption_method == Some(1),
        )?;
        let token = run_hi_chain(&mut channel, &client, &pin, true)
            .await
            .context(tr!("Initial pairing", "İlk eşleştirme"))?;
        let encoded = Zeroizing::new(hex::encode(&*token));
        let stored = Zeroizing::new(format!("{client}:{}", *encoded));
        secrets::store(account, &stored).context(tr!(
            "Could not save HiChain key.",
            "HiChain anahtarı kaydedilemedi."
        ))?;
        token
    };
    let key = run_hi_chain(&mut channel, &client, &token, false)
        .await
        .context(tr!("Opening encrypted session", "Şifreli oturumu açma"))?;
    channel.event_key = Some(key.clone());
    Ok((channel, key, client))
}

async fn execute_task(
    channel: &mut Channel,
    key: &[u8],
    task: SessionTask,
) -> Result<(Option<u8>, Option<String>, Vec<Record>)> {
    match task {
        SessionTask::All {
            end,
            source,
            weather,
            report,
        } => {
            let (battery, detail) = read_authenticated_battery(channel, key).await?;
            let mut warnings = Vec::new();
            if let Some(message) = detail {
                warnings.push(message);
            }
            if let Err(err) = set_time_on_channel(channel, key).await {
                if is_session_rejected(&err) {
                    return Err(err);
                }
                warnings.push(tr_format!(
                    "Could not sync time. {err:#}",
                    "Saat eşitlenemedi. {err:#}"
                ));
            }
            let mut weather_synced = false;
            if let Some(weather) = weather {
                match send_weather_on_channel(channel, key, &weather, None).await {
                    Ok(()) => weather_synced = true,
                    Err(err) => {
                        if is_session_rejected(&err) {
                            return Err(err);
                        }
                        warnings.push(tr_format!(
                            "Could not sync weather. {err:#}",
                            "Hava durumu eşitlenemedi. {err:#}"
                        ));
                    }
                }
            }
            // Store each finished group before awaiting the next Bluetooth request.
            *report.lock().unwrap() = Some(SyncAllResult {
                weather_synced,
                warnings,
                ..Default::default()
            });
            download_all(channel, key, end, &source, &report).await;
            let features = read_features_on_channel(channel, key).await;
            {
                let mut slot = report.lock().unwrap();
                let result = slot.as_mut().expect("active sync report");
                match features {
                    Ok(features) => result.features = Some(features),
                    Err(err) => result.warnings.push(tr_format!(
                        "Could not read device features. {err:#}",
                        "Cihaz özellikleri okunamadı. {err:#}"
                    )),
                }
            }
            return Ok((battery, None, Vec::new()));
        }
        SessionTask::FindDevice { stop, pending } => {
            pending.store(true, Ordering::Relaxed);
            let started = run_find_alert(channel, key, &stop).await;
            stop_alert(channel, key).await?;
            pending.store(false, Ordering::Relaxed);
            started?;
            return Ok((None, None, Vec::new()));
        }
        SessionTask::StopAlert => {
            stop_alert(channel, key).await?;
            return Ok((None, None, Vec::new()));
        }
        SessionTask::SendNotification(title, body) => {
            send_notification_on_channel(channel, key, &title, &body).await?;
            return Ok((None, None, Vec::new()));
        }
        SessionTask::MusicSession(music, end) => {
            run_music_on_channel(channel, key, music, end).await?;
            return Ok((None, None, Vec::new()));
        }
        SessionTask::Health(window) => {
            let records = download_window(channel, key, &window).await?;
            return Ok((None, None, records));
        }
        SessionTask::ReadFeatures(slot) => {
            let features = read_features_on_channel(channel, key).await?;
            *slot.lock().unwrap() = Some(features);
            return Ok((None, None, Vec::new()));
        }
        SessionTask::ChangeAlarm(change, slot) => {
            let mut alarms = read_alarms_on_channel(channel, key).await?;
            apply_alarm_change(&mut alarms, change)?;
            save_alarms_on_channel(channel, key, &alarms).await?;
            let fresh = read_alarm_update(channel, key, &alarms).await?;
            *slot.lock().unwrap() = Some(fresh);
            return Ok((None, None, Vec::new()));
        }
        SessionTask::UploadWatchface(data, progress) => {
            upload::install(channel, key, &data, &progress).await?;
            return Ok((None, None, Vec::new()));
        }
        SessionTask::UploadGalleryPhoto(photo, progress) => {
            gallery::install(channel, key, &photo, &progress).await?;
            return Ok((None, None, Vec::new()));
        }
        SessionTask::ActivateWatchface(file_name, version) => {
            watchface_operation(channel, key, &file_name, &version, 1).await?;
            return Ok((None, None, Vec::new()));
        }
        SessionTask::DeleteWatchface(file_name, version) => {
            let plain = exchange_decrypted(
                channel,
                key,
                SVC_WATCHFACE,
                WATCHFACE_CMD_LIST,
                &[1, 0, 6, 1, 3],
            )
            .await?;
            let installed = parse_watchfaces(&plain)?;
            ensure!(
                installed.iter().any(|face| face.file_name == file_name
                    && face.version == version
                    && !face.factory
                    && !face.current),
                tr!(
                    "Only inactive custom watch faces can be deleted.",
                    "Yalnızca etkin olmayan ve sonradan yüklenmiş kadranlar silinebilir."
                )
            );
            watchface_operation(channel, key, &file_name, &version, 2).await?;
            return Ok((None, None, Vec::new()));
        }
        SessionTask::HeartRateOnce(source, progress, stop, slot) => {
            let outcome =
                measure_heart_rate_on_channel(channel, key, &source, &progress, &stop).await?;
            *slot.lock().unwrap() = Some(outcome);
            return Ok((None, None, Vec::new()));
        }
        SessionTask::StressOnce {
            calibrate,
            progress,
            stop,
            slot,
        } => {
            let outcome =
                measure_stress_on_channel(channel, key, calibrate, &progress, &stop).await?;
            *slot.lock().unwrap() = Some(outcome);
            return Ok((None, None, Vec::new()));
        }
        SessionTask::SetMeasurement(setting, enabled) => {
            set_measurement_on_channel(channel, key, setting, enabled).await?;
            return Ok((None, None, Vec::new()));
        }
        SessionTask::SetDisplayChoice(choice) => {
            set_display_choice_on_channel(channel, key, choice).await?;
            return Ok((None, None, Vec::new()));
        }
        SessionTask::SetProfile {
            profile,
            info,
            goal,
        } => {
            send_profile_on_channel(channel, key, &profile, info, goal).await?;
            return Ok((None, None, Vec::new()));
        }
        SessionTask::SetHeartRateZones(config, transport) => {
            send_heart_rate_zones_on_channel(channel, key, &config, transport).await?;
            return Ok((None, None, Vec::new()));
        }
        SessionTask::SetLanguage(locale, imperial) => {
            let payload = language_payload(locale, imperial);
            let reply =
                exchange_decrypted(channel, key, SVC_LOCALE, LOCALE_CMD_SET, &payload).await?;
            if let Some(code) = find_tlv(&fitness::fields(&reply)?, 0x7f).and_then(be_uint) {
                ensure!(
                    code == 0x0001_86a0,
                    tr_format!(
                        "Band rejected language settings (0x{code:08X}).",
                        "Bileklik dil ayarını reddetti (0x{code:08X})."
                    )
                );
            }
            return Ok((None, None, Vec::new()));
        }
        SessionTask::SendWeather(observation) => {
            let _ = set_time_on_channel(channel, key).await;
            let updated_at = chrono::Utc::now().timestamp();
            send_weather_on_channel(channel, key, &observation, Some(updated_at)).await?;
            return Ok((None, None, Vec::new()));
        }
        SessionTask::Battery | SessionTask::PairAfterReset { .. } => {}
    }
    let (battery, detail) = read_authenticated_battery(channel, key).await?;
    Ok((battery, detail, Vec::new()))
}

#[derive(Debug)]
struct SessionRejected;

impl std::fmt::Display for SessionRejected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(tr!(
            "Band rejected the HiChain session (0x000186A4).",
            "Bileklik HiChain oturumunu reddetti (0x000186A4)."
        ))
    }
}

impl std::error::Error for SessionRejected {}

fn is_session_rejected(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| cause.is::<SessionRejected>())
}

fn is_session_rejected_frame(frame: &[u8], service: u8, command: u8) -> bool {
    packet_tag(frame, service, command, 0x7d).is_none()
        && packet_tag(frame, service, command, 0x7f).and_then(be_uint) == Some(0x0001_86a4)
}

async fn read_authenticated_battery(
    channel: &mut Channel,
    key: &[u8],
) -> Result<(Option<u8>, Option<String>)> {
    // Query battery through the authenticated mode-4 channel.
    let packet = encrypted_packet(key, 1, 8, &[1, 0])?;
    let reply = match channel.exchange(8, packet, 5).await {
        Ok(reply) => reply,
        Err(_) => {
            return Ok((
                None,
                Some(tr!("Battery query unanswered.", "Pil sorgusu yanıtlanmadı.").into()),
            ));
        }
    };
    if is_session_rejected_frame(&reply, 1, 8) {
        return Err(SessionRejected.into());
    }
    let level = |data: &[u8]| data.first().copied().filter(|byte| *byte <= 100);
    // Some Huawei firmware replies to battery reads in cleartext even over a verified session.
    if let Some(battery) = response(&reply, 8, 1)
        .or_else(|| response(&reply, 8, 2))
        .and_then(level)
    {
        return Ok((Some(battery), None));
    }
    let (Some(iv), Some(ciphertext)) = (response(&reply, 8, 0x7d), response(&reply, 8, 0x7e))
    else {
        return Ok((
            None,
            Some(tr_format!(
                "No battery reading in response ({}).",
                "Pil yanıtında ölçüm yok ({}).",
                reply_summary(&reply, 8)
            )),
        ));
    };
    let Ok(payload) = hichain::decrypt_gcm(key, iv, &[], ciphertext) else {
        return Ok((
            None,
            Some(
                tr!(
                    "Could not verify encrypted battery data.",
                    "Pil yanıtının şifreli içeriği doğrulanamadı."
                )
                .into(),
            ),
        ));
    };
    let packet = Zeroizing::new(request_payload(8, &payload));
    let battery = response(&packet, 8, 1)
        .or_else(|| response(&packet, 8, 2))
        .and_then(level);
    Ok((
        battery,
        battery.is_none().then(|| {
            tr_format!(
                "No battery reading in response ({}).",
                "Pil yanıtında ölçüm yok ({}).",
                reply_summary(&packet, 8)
            )
        }),
    ))
}

const SVC_FILE_DOWNLOAD: u8 = 0x2c;
const FILE_CMD_INIT: u8 = 0x01;
const FILE_CMD_INFO: u8 = 0x03;
const FILE_CMD_REQUEST_BLOCK: u8 = 0x04;
const FILE_CMD_BLOCK: u8 = 0x05;
const FILE_CMD_COMPLETE: u8 = 0x06;
const FILE_CMD_INCOMING_INIT: u8 = 0x07;
const FILE_TYPE_RRI: u8 = 0x10;
const FILE_TYPE_SEQUENCE_DATA: u8 = 0x16;
const DICT_SLEEP_DETAILS_CLASS: u32 = 700013;
const SVC_WORKOUT: u8 = 0x17;
const WORKOUT_CMD_COUNT: u8 = 0x07;
const WORKOUT_CMD_TOTALS: u8 = 0x08;

fn encrypted_packet(key: &[u8], service: u8, command: u8, data: &[u8]) -> Result<Vec<u8>> {
    let iv = hichain::random::<16>()?;
    let cipher = hichain::encrypt_gcm(key, &iv, &[], data)?;
    let mut wrapped = Vec::new();
    hichain::tlv(&mut wrapped, 0x7c, &[1]);
    hichain::tlv(&mut wrapped, 0x7d, &iv);
    hichain::tlv(&mut wrapped, 0x7e, &cipher);
    Ok(packet(service, command, &wrapped))
}

fn decrypt_service_frame(
    key: &[u8],
    frame: &[u8],
    service: u8,
    command: u8,
) -> Result<Option<Zeroizing<Vec<u8>>>> {
    if let (Some(iv), Some(ciphertext)) = (
        packet_tag(frame, service, command, 0x7d),
        packet_tag(frame, service, command, 0x7e),
    ) {
        return Ok(Some(hichain::decrypt_gcm(key, iv, &[], ciphertext)?));
    }
    Ok(None)
}

async fn fitness_query(
    channel: &mut Channel,
    key: &[u8],
    command: u8,
    data: &[u8],
) -> Result<Zeroizing<Vec<u8>>> {
    let reply = channel
        .exchange(command, encrypted_packet(key, 7, command, data)?, 12)
        .await?;
    if let Some(plain) = decrypt_service_frame(key, &reply, 7, command)? {
        return Ok(plain);
    }
    if is_session_rejected_frame(&reply, 7, command) {
        return Err(SessionRejected.into());
    }
    if let Some(code) =
        packet_tag(&reply, 7, command, 0x7f).filter(|code| (1..=4).contains(&code.len()))
    {
        anyhow::bail!(tr_format!(
            "Band rejected activity request (0x{}).",
            "Bileklik aktivite isteğini reddetti (0x{}).",
            hex::encode_upper(code)
        ));
    }
    // Retain the reply on a verified HiChain and bonded Bluetooth connection.
    Ok(Zeroizing::new(reply[6..reply.len() - 2].to_vec()))
}

fn be_uint(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty() || bytes.len() > 4 {
        return None;
    }
    let mut buf = [0u8; 4];
    buf[4 - bytes.len()..].copy_from_slice(bytes);
    Some(u32::from_be_bytes(buf))
}

fn find_tlv<'a>(fields: &'a [(u8, &'a [u8])], tag: u8) -> Option<&'a [u8]> {
    fields.iter().find(|(t, _)| *t == tag).map(|(_, v)| *v)
}

const SVC_ALARMS: u8 = 0x08;
const ALARM_CMD_SET: u8 = 0x01;
const ALARM_CMD_LIST: u8 = 0x03;
const SVC_LOCALE: u8 = 0x0c;
const LOCALE_CMD_SET: u8 = 0x01;
const SVC_WATCHFACE: u8 = 0x27;
const WATCHFACE_CMD_PARAMS: u8 = 0x01;
const WATCHFACE_CMD_LIST: u8 = 0x02;
const WATCHFACE_CMD_OP: u8 = 0x03;
const WATCHFACE_CMD_NAMES: u8 = 0x06;

fn parse_alarms(plain: &[u8]) -> Result<Vec<Alarm>> {
    let fields = fitness::fields(plain)?;
    let status = find_tlv(&fields, 0x7f).and_then(be_uint);
    if let Some(code) = status {
        ensure!(
            code == 0x0001_86a0,
            tr_format!(
                "Band rejected alarm query (0x{code:08X}).",
                "Bileklik alarm sorgusunu reddetti (0x{code:08X})."
            )
        );
    }
    let Some(container) = find_tlv(&fields, 0x81) else {
        ensure!(
            status.is_some(),
            tr!(
                "Band did not send the alarm list.",
                "Bileklik alarm listesini göndermedi."
            )
        );
        return Ok(Vec::new());
    };
    let mut alarms = Vec::new();
    for (_, item) in fitness::fields(container)?
        .into_iter()
        .filter(|(t, _)| *t == 0x82)
    {
        let sub = fitness::fields(item)?;
        let enabled = find_tlv(&sub, 0x04)
            .and_then(|v| v.first().copied())
            .unwrap_or(0)
            != 0;
        let Some(time) = find_tlv(&sub, 0x05).and_then(be_uint) else {
            ensure!(
                !enabled,
                tr!(
                    "Missing time for an enabled alarm.",
                    "Etkin alarmın saati eksik."
                )
            );
            continue;
        };
        let index = find_tlv(&sub, 0x03)
            .and_then(|v| v.first().copied())
            .filter(|index| *index != 0)
            .context(tr!(
                "Band did not send the alarm number.",
                "Bileklik alarm numarasını göndermedi."
            ))?;
        ensure!(
            !alarms.iter().any(|alarm: &Alarm| alarm.index == index),
            tr!(
                "Duplicate alarm number from the band.",
                "Bileklik aynı numarayla birden çok alarm gönderdi."
            )
        );
        ensure!(
            time <= 0x173b && time & 0xff < 60,
            tr!(
                "Invalid alarm time from the band.",
                "Bileklik geçersiz alarm saati gönderdi."
            )
        );
        let hour = ((time >> 8) & 0xff) as u8;
        let minute = (time & 0xff) as u8;
        let repeat = find_tlv(&sub, 0x06)
            .and_then(|v| v.first().copied())
            .unwrap_or(0);
        let name = find_tlv(&sub, 0x07)
            .and_then(|v| std::str::from_utf8(v).ok())
            .filter(|s| !s.is_empty())
            .unwrap_or("Alarm")
            .to_owned();
        alarms.push(Alarm {
            index,
            enabled,
            hour,
            minute,
            repeat,
            name,
        });
    }
    Ok(alarms)
}

fn parse_watchfaces(plain: &[u8]) -> Result<Vec<Watchface>> {
    let fields = fitness::fields(plain)?;
    let Some(container) = find_tlv(&fields, 0x81) else {
        return Ok(Vec::new());
    };
    let mut faces = Vec::new();
    for (_, item) in fitness::fields(container)?
        .into_iter()
        .filter(|(t, _)| *t == 0x82)
    {
        let sub = fitness::fields(item)?;
        let file_name = find_tlv(&sub, 0x03)
            .and_then(|v| std::str::from_utf8(v).ok())
            .unwrap_or("")
            .to_owned();
        if file_name.is_empty() {
            continue;
        }
        let version = find_tlv(&sub, 0x04)
            .and_then(|v| std::str::from_utf8(v).ok())
            .unwrap_or("")
            .to_owned();
        let type_byte = find_tlv(&sub, 0x05)
            .and_then(|v| v.first().copied())
            .unwrap_or(0);
        faces.push(Watchface {
            display_name: file_name.clone(),
            file_name,
            version,
            current: type_byte & 0x01 != 0,
            factory: type_byte & 0x02 != 0,
        });
    }
    Ok(faces)
}

async fn exchange_decrypted(
    channel: &mut Channel,
    key: &[u8],
    service: u8,
    command: u8,
    data: &[u8],
) -> Result<Zeroizing<Vec<u8>>> {
    let reply = channel
        .exchange(command, encrypted_packet(key, service, command, data)?, 10)
        .await?;
    if let Some(plain) = decrypt_service_frame(key, &reply, service, command)? {
        return Ok(plain);
    }
    if is_session_rejected_frame(&reply, service, command)
        && (service != MUSIC_SERVICE || command != MUSIC_INFO)
    {
        return Err(SessionRejected.into());
    }
    Ok(Zeroizing::new(reply[6..reply.len() - 2].to_vec()))
}

async fn supported_commands(
    channel: &mut Channel,
    key: &[u8],
    service: u8,
    candidates: &[u8],
) -> Vec<u8> {
    let mut inner = Vec::new();
    hichain::tlv(&mut inner, 0x02, &[service]);
    hichain::tlv(&mut inner, 0x03, candidates);
    let mut req = Vec::new();
    hichain::tlv(&mut req, 0x81, &inner);
    let Ok(plain) = exchange_decrypted(channel, key, 1, 0x03, &req).await else {
        return Vec::new();
    };
    let Ok(fields) = fitness::fields(&plain) else {
        return Vec::new();
    };
    let Some(container) = find_tlv(&fields, 0x81) else {
        return Vec::new();
    };
    let Ok(items) = fitness::fields(container) else {
        return Vec::new();
    };
    let mut active_service = None;
    for (tag, val) in items {
        if tag == 0x02 {
            active_service = val.first().copied();
        } else if tag == 0x04 && active_service == Some(service) {
            return candidates
                .iter()
                .zip(val.iter())
                .filter_map(|(&cmd, &flag)| (flag != 0).then_some(cmd))
                .collect();
        }
    }
    Vec::new()
}

fn extended_capability(payload: &[u8], bit: usize) -> bool {
    fitness::fields(payload).is_ok_and(|fields| {
        find_tlv(&fields, 1)
            .and_then(|bits| bits.get(bit / 8))
            .is_some_and(|byte| byte & (1 << (bit % 8)) != 0)
    })
}

fn supports_find_device(payload: &[u8]) -> bool {
    extended_capability(payload, 79) && extended_capability(payload, 83)
}

const FIND_ID: u32 = 900_100_002;

fn find_payload(start: bool) -> Vec<u8> {
    let mut req = Vec::new();
    hichain::tlv(&mut req, 1, b"hw.unitedevice.finddevice");
    hichain::tlv(&mut req, 2, b"findDevice");
    let mut item = Vec::new();
    hichain::tlv(&mut item, 5, &FIND_ID.to_be_bytes());
    hichain::tlv(&mut item, 6, &[if start { 2 } else { 1 }]);
    let mut list = Vec::new();
    hichain::tlv(&mut list, 0x84, &item);
    hichain::tlv(&mut req, 0x83, &list);
    req
}

fn check_find_response(data: &[u8]) -> Result<()> {
    let fields = fitness::fields(data)?;
    if let Some(code) = find_tlv(&fields, 0x7f).and_then(be_uint) {
        ensure!(
            code == 100_000,
            tr_format!(
                "Band rejected find request (0x{code:08X}).",
                "Bileklik bulma isteğini reddetti (0x{code:08X})."
            )
        );
    }
    ensure!(
        find_tlv(&fields, 1) == Some(b"findDevice")
            || find_tlv(&fields, 2) == Some(b"findDevice")
            || find_tlv(&fields, 0x7f).and_then(be_uint) == Some(100_000),
        tr!(
            "Could not verify find response.",
            "Bileklik bulma yanıtı doğrulanamadı."
        )
    );
    Ok(())
}

async fn find_command(channel: &mut Channel, key: &[u8], start: bool) -> Result<()> {
    let data = exchange_decrypted(channel, key, 0x37, 1, &find_payload(start)).await?;
    check_find_response(&data)
}

const FIND_DURATION: Duration = Duration::from_secs(5);

async fn wait_for_stop(stop: &AtomicBool, deadline: Instant) {
    while !stop.load(Ordering::Relaxed) && Instant::now() < deadline {
        tokio::time::sleep_until(deadline.min(Instant::now() + Duration::from_millis(100))).await;
    }
}

async fn within_find_window(
    stop: &AtomicBool,
    operation: impl Future<Output = Result<()>>,
) -> Result<()> {
    tokio::select! {
        biased;
        _ = wait_for_stop(stop, Instant::now() + FIND_DURATION) => Ok(()),
        result = operation => result,
    }
}

async fn run_find_alert(channel: &mut Channel, key: &[u8], stop: &AtomicBool) -> Result<()> {
    // Include acknowledgement latency and keep servicing unsolicited packets.
    within_find_window(stop, async {
        find_command(channel, key, true).await?;
        while let Some(frame) = channel.stream.next().await {
            let _ = channel.handle_event(&frame).await;
        }
        anyhow::bail!(tr!(
            "Bluetooth disconnected.",
            "Bluetooth bağlantısı kesildi."
        ))
    })
    .await
}

async fn stop_alert(channel: &mut Channel, key: &[u8]) -> Result<()> {
    timeout(Duration::from_secs(3), find_command(channel, key, false))
        .await
        .context(tr!(
            "Stop acknowledgement timed out.",
            "Durdurma yanıtı zaman aşımına uğradı."
        ))?
}

pub async fn find_device(band: Band, stop: Arc<AtomicBool>) -> Result<()> {
    let task = if stop.load(Ordering::Relaxed) {
        SessionTask::StopAlert
    } else {
        SessionTask::FindDevice {
            stop,
            pending: Arc::default(),
        }
    };
    status_with_task(band, false, task).await?;
    Ok(())
}

async fn read_features_on_channel(channel: &mut Channel, key: &[u8]) -> Result<DeviceFeatures> {
    let mut features = DeviceFeatures::default();
    let dev_cmds = supported_commands(
        channel,
        key,
        0x01,
        &[0x04, 0x09, 0x0a, 0x0b, 0x0c, 0x1a, 0x1b, 0x37],
    )
    .await;
    let expand = if dev_cmds.contains(&0x37) {
        exchange_decrypted(channel, key, 1, 0x37, &[1, 0])
            .await
            .ok()
    } else {
        None
    };
    let find_device = expand
        .as_deref()
        .is_some_and(|reply| supports_find_device(reply));
    let emotion = expand
        .as_deref()
        .is_some_and(|reply| extended_capability(reply, 83) && extended_capability(reply, 206));
    let alarms = supported_commands(channel, key, 8, &[2, 4]).await;
    let fitness_cmds = supported_commands(
        channel,
        key,
        0x07,
        &[0x01, 0x02, 0x07, 0x13, 0x16, 0x17, 0x21, 0x24],
    )
    .await;
    let stress_cmds = supported_commands(channel, key, 0x20, &[0x09]).await;
    let notify_cmds = supported_commands(channel, key, 0x02, &[0x01, 0x08]).await;
    let disconnect_cmds = supported_commands(channel, key, 0x0b, &[0x03]).await;
    let weather_cmds = supported_commands(channel, key, SVC_WEATHER, &[0x01]).await;
    let music_cmds = supported_commands(channel, key, MUSIC_SERVICE, &[MUSIC_INFO]).await;
    let locale_cmds = supported_commands(channel, key, SVC_LOCALE, &[LOCALE_CMD_SET]).await;
    let heart = supported_commands(channel, key, 0x19, &[0x01]).await;
    features.live_heart_rate = heart.contains(&0x01);
    let hr_zones_p2p = expand
        .as_deref()
        .is_some_and(|reply| extended_capability(reply, 0x36));
    features.measurement_support = MeasurementSupport {
        language: locale_cmds.contains(&LOCALE_CMD_SET),
        trusleep: fitness_cmds.contains(&0x16),
        auto_hr: fitness_cmds.contains(&0x17),
        auto_spo2: fitness_cmds.contains(&0x24),
        auto_stress: stress_cmds.contains(&0x09),
        emotion,
        activity_reminder: fitness_cmds.contains(&0x07),
        notifications: notify_cmds.contains(&0x01),
        weather: weather_cmds.contains(&0x01),
        find_device,
        smart_alarm: alarms.contains(&2) && alarms.contains(&4),
        music_info: music_cmds.contains(&MUSIC_INFO),
        activate_on_lift: dev_cmds.contains(&0x09),
        dnd: dev_cmds.contains(&0x0a) || (dev_cmds.contains(&0x0c) && dev_cmds.contains(&0x0b)),
        date_format: dev_cmds.contains(&0x04),
        wear_location: dev_cmds.contains(&0x1a),
        rotate_wrist: dev_cmds.contains(&0x1b),
        disconnect_alert: disconnect_cmds.contains(&0x03),
        dnd_not_worn: notify_cmds.contains(&0x08),
        user_profile: fitness_cmds.contains(&0x02),
        precision_weight: expand
            .as_deref()
            .is_some_and(|reply| extended_capability(reply, 0xb3)),
        step_goal: fitness_cmds.contains(&0x01),
        hr_zones: hr_zones_p2p || fitness_cmds.contains(&0x21) || fitness_cmds.contains(&0x13),
        hr_zones_extended: fitness_cmds.contains(&0x21),
        hr_zones_p2p,
    };
    if let Ok(alarms) = read_alarms_on_channel(channel, key).await {
        features.alarms_read = true;
        features.alarms = alarms;
    }
    if let Ok((screen, file_type)) = upload::parameters(channel, key).await {
        features.watchface_resolution = Some(screen);
        features.watchface_file_type = file_type;
    }
    if let Ok(plain) = exchange_decrypted(
        channel,
        key,
        SVC_WATCHFACE,
        WATCHFACE_CMD_LIST,
        &[1, 0, 6, 1, 3],
    )
    .await
    {
        features.watchfaces = parse_watchfaces(&plain)?;
    }
    if !features.watchfaces.is_empty() {
        let mut entries = Vec::new();
        for face in &features.watchfaces {
            let mut entry = Vec::new();
            hichain::tlv(&mut entry, 0x04, face.file_name.as_bytes());
            hichain::tlv(&mut entries, 0x83, &entry);
        }
        let mut req = Vec::new();
        hichain::tlv(&mut req, 0x01, &[1]);
        hichain::tlv(&mut req, 0x82, &entries);
        if let Ok(plain) =
            exchange_decrypted(channel, key, SVC_WATCHFACE, WATCHFACE_CMD_NAMES, &req).await
        {
            let fields = fitness::fields(&plain)?;
            if let Some(container) = find_tlv(&fields, 0x82) {
                for (_, item) in fitness::fields(container)?
                    .into_iter()
                    .filter(|(t, _)| *t == 0x83)
                {
                    let sub = fitness::fields(item)?;
                    if let (Some(fname), Some(dname)) = (
                        find_tlv(&sub, 0x04).and_then(|v| std::str::from_utf8(v).ok()),
                        find_tlv(&sub, 0x05).and_then(|v| std::str::from_utf8(v).ok()),
                    ) && !dname.is_empty()
                        && let Some(face) = features
                            .watchfaces
                            .iter_mut()
                            .find(|f| f.file_name == fname)
                    {
                        face.display_name = dname.to_owned();
                    }
                }
            }
        }
    }
    Ok(features)
}

async fn save_alarms_on_channel(channel: &mut Channel, key: &[u8], alarms: &[Alarm]) -> Result<()> {
    let req = alarm_payload(alarms);
    let plain = exchange_decrypted(channel, key, SVC_ALARMS, ALARM_CMD_SET, &req).await?;
    let fields = fitness::fields(&plain)?;
    if let Some(code) = find_tlv(&fields, 0x7f).and_then(be_uint)
        && code != 0x0001_86a0
    {
        anyhow::bail!(tr_format!(
            "Band rejected alarm changes (0x{code:08X}).",
            "Bileklik alarm kaydını reddetti (0x{code:08X})."
        ));
    }
    Ok(())
}

async fn read_alarms_on_channel(channel: &mut Channel, key: &[u8]) -> Result<Vec<Alarm>> {
    let plain = exchange_decrypted(channel, key, SVC_ALARMS, ALARM_CMD_LIST, &[1, 0]).await?;
    parse_alarms(&plain)
}

fn alarm_matches(expected: &Alarm, received: &Alarm) -> bool {
    received.index == expected.index
        && received.enabled == expected.enabled
        && received.hour == expected.hour
        && received.minute == expected.minute
        && received.repeat & 0x7f == expected.repeat & 0x7f
        && received.name.trim() == expected.name.trim()
}

async fn read_alarm_update(
    channel: &mut Channel,
    key: &[u8],
    expected: &[Alarm],
) -> Result<AlarmUpdate> {
    let mut latest = None;
    let mut last_error = None;
    for delay_ms in [0, 300, 600, 1200] {
        tokio::time::sleep(Duration::from_millis(delay_ms)).await;
        match read_alarms_on_channel(channel, key).await {
            Ok(alarms) => {
                if alarms.len() == expected.len()
                    && expected
                        .iter()
                        .all(|item| alarms.iter().any(|alarm| alarm_matches(item, alarm)))
                {
                    return Ok(AlarmUpdate {
                        alarms,
                        confirmed: true,
                    });
                }
                latest = Some(alarms);
            }
            Err(err) => last_error = Some(err),
        }
    }
    if let Some(alarms) = latest {
        return Ok(AlarmUpdate {
            alarms,
            confirmed: false,
        });
    }
    Err(last_error.context(tr!("Could not read alarms.", "Alarm listesi okunamadı."))?).context(
        tr!(
            "Alarm sent, but the updated list could not be read.",
            "Alarm gönderildi ancak bileklikteki liste yeniden okunamadı."
        ),
    )
}

fn language_payload(locale: &str, imperial: bool) -> Vec<u8> {
    let mut payload = Vec::new();
    hichain::tlv(&mut payload, 0x01, locale.as_bytes());
    hichain::tlv(&mut payload, 0x02, &[u8::from(imperial)]);
    payload
}

fn apply_alarm_change(alarms: &mut Vec<Alarm>, change: AlarmChange) -> Result<()> {
    let AlarmChange { original, updated } = change;
    ensure!(
        alarms.len() <= MAX_EVENT_ALARMS,
        tr!(
            "More alarms on the band than expected.",
            "Bileklikteki alarm listesi beklenenden uzun."
        )
    );
    let position = original
        .as_ref()
        .map(|alarm| {
            alarms
                .iter()
                .position(|current| current == alarm)
                .context(tr!(
                    "Alarm changed on the band. Sync all and try again.",
                    "Alarm bileklikte değişmiş. Tümünü eşitle ve tekrar dene."
                ))
        })
        .transpose()?;
    if let Some(mut updated) = updated {
        ensure!(
            updated.hour < 24 && updated.minute < 60,
            tr!("Enter a valid alarm time.", "Geçerli bir alarm saati gir.")
        );
        ensure!(
            updated.name.len() <= MAX_ALARM_NAME_BYTES
                || original
                    .as_ref()
                    .is_some_and(|alarm| alarm.name == updated.name),
            tr_format!(
                "Alarm names cannot exceed {MAX_ALARM_NAME_BYTES} bytes.",
                "Alarm adı en fazla {MAX_ALARM_NAME_BYTES} bayt olabilir."
            )
        );
        if let Some(position) = position {
            updated.index = alarms[position].index;
            alarms[position] = updated;
        } else {
            updated.index = (1..=MAX_EVENT_ALARMS as u8)
                .find(|index| !alarms.iter().any(|alarm| alarm.index == *index))
                .filter(|_| alarms.len() < MAX_EVENT_ALARMS)
                .context(tr!(
                    "No space for a new alarm.",
                    "Yeni alarm için boş yer yok."
                ))?;
            alarms.push(updated);
        }
    } else {
        alarms.remove(position.context(tr!(
            "Alarm to delete not found.",
            "Silinecek alarm bulunamadı."
        ))?);
        alarms.sort_by_key(|alarm| alarm.index);
        for (index, alarm) in alarms.iter_mut().enumerate() {
            alarm.index = (index + 1) as u8;
        }
    }
    alarms.sort_by_key(|alarm| alarm.index);
    Ok(())
}

fn alarm_payload(alarms: &[Alarm]) -> Vec<u8> {
    let mut list = Vec::new();
    if alarms.is_empty() {
        let mut empty = Vec::new();
        hichain::tlv(&mut empty, 0x03, &[1]);
        hichain::tlv(&mut list, 0x82, &empty);
    } else {
        for alarm in alarms {
            let mut item = Vec::new();
            hichain::tlv(&mut item, 0x03, &[alarm.index]);
            hichain::tlv(&mut item, 0x04, &[u8::from(alarm.enabled)]);
            let time = (u16::from(alarm.hour) << 8) | u16::from(alarm.minute);
            hichain::tlv(&mut item, 0x05, &time.to_be_bytes());
            hichain::tlv(&mut item, 0x06, &[alarm.repeat]);
            hichain::tlv(&mut item, 0x07, alarm.name.as_bytes());
            hichain::tlv(&mut list, 0x82, &item);
        }
    }
    let mut req = Vec::new();
    hichain::tlv(&mut req, 0x81, &list);
    req
}

async fn watchface_operation(
    channel: &mut Channel,
    key: &[u8],
    file_name: &str,
    version: &str,
    operation: u8,
) -> Result<()> {
    let (name, ver) = if version.is_empty()
        && let Some((n, v)) = file_name.split_once('_')
    {
        (n, v)
    } else {
        (file_name, version)
    };
    let mut req = Vec::new();
    hichain::tlv(&mut req, 0x01, name.as_bytes());
    hichain::tlv(&mut req, 0x02, ver.as_bytes());
    hichain::tlv(&mut req, 0x03, &[operation]);
    let plain = exchange_decrypted(channel, key, SVC_WATCHFACE, WATCHFACE_CMD_OP, &req).await?;
    let fields = fitness::fields(&plain)?;
    if let Some(code) = find_tlv(&fields, 0x7f).and_then(be_uint)
        && code != 0
        && code != 0x0001_86a0
    {
        anyhow::bail!(tr_format!(
            "Band rejected watch face change (0x{code:08X}).",
            "Bileklik kadran değişikliğini reddetti (0x{code:08X})."
        ));
    }
    Ok(())
}

const SVC_LIVE_HEART: u8 = 0x19;
const LIVE_HEART_CONTROL: u8 = 0x01;
const LIVE_HEART_DATA: u8 = 0x05;

struct HeartBatch {
    valid: Vec<u16>,
    #[cfg_attr(not(test), allow(dead_code))]
    dropped: usize,
    code: Option<u32>,
}

fn heart_batch(payload: &[u8]) -> Result<HeartBatch> {
    let fields = fitness::fields(payload)?;
    let code = find_tlv(&fields, 0x7f).and_then(be_uint);
    let mut valid = Vec::new();
    let mut dropped = 0;
    if let Some(beats) = find_tlv(&fields, 0x82) {
        for (tag, value) in fitness::fields(beats)? {
            if tag != 0x83 {
                continue;
            }
            let beat = fitness::fields(value)?;
            let rr = find_tlv(&beat, 0x04).and_then(be_uint);
            let quality = find_tlv(&beat, 0x05).and_then(be_uint).unwrap_or(0);
            if let Some(rr @ 250..=3000) = rr
                && quality > 0
            {
                valid.push(rr as u16);
            } else {
                dropped += 1;
            }
        }
    }
    Ok(HeartBatch {
        valid,
        dropped,
        code,
    })
}

fn heart_rate_from_intervals(intervals: &[u16]) -> Option<u16> {
    if intervals.len() < 8 {
        return None;
    }
    let mut sorted = intervals.to_vec();
    sorted.sort_unstable();
    let median = u32::from(sorted[sorted.len() / 2]);
    let min_rr = (median * 3).div_ceil(4);
    let max_rr = (median * 5) / 4;
    let kept: Vec<u64> = intervals
        .iter()
        .copied()
        .map(u64::from)
        .filter(|&rr| (u64::from(min_rr)..=u64::from(max_rr)).contains(&rr))
        .collect();
    if kept.len() < 8 {
        return None;
    }
    let sum: u64 = kept.iter().sum();
    let count = kept.len() as u64;
    let bpm = (60_000 * count + sum / 2) / sum;
    u16::try_from(bpm).ok().filter(|&b| (30..=220).contains(&b))
}

fn heart_measurement_complete(intervals: &[u16]) -> bool {
    intervals.len() >= 20 && intervals.iter().map(|&rr| u32::from(rr)).sum::<u32>() >= 12_000
}

fn stress_measurement_complete(intervals: &[u16]) -> bool {
    intervals.len() >= 40 && intervals.iter().map(|&rr| u32::from(rr)).sum::<u32>() >= 35_000
}

fn stress_from_intervals(intervals: &[u16]) -> Option<(u8, u16, u16, [f32; 12])> {
    if intervals.len() < 20 {
        return None;
    }
    let mut sorted = intervals.to_vec();
    sorted.sort_unstable();
    let median = u32::from(sorted[sorted.len() / 2]);
    let min_rr = (median * 3).div_ceil(4);
    let max_rr = (median * 5) / 4;
    let kept: Vec<f64> = intervals
        .iter()
        .copied()
        .filter(|&rr| (min_rr..=max_rr).contains(&u32::from(rr)))
        .map(f64::from)
        .collect();
    if kept.len() < 20 {
        return None;
    }
    let n = kept.len() as f64;
    let mean_rr = kept.iter().sum::<f64>() / n;
    let bpm = (60_000.0 / mean_rr).round() as u16;
    if !(30..=220).contains(&bpm) {
        return None;
    }
    let diffs: Vec<f64> = kept.windows(2).map(|w| w[1] - w[0]).collect();
    let rmssd = (diffs.iter().map(|d| d * d).sum::<f64>() / diffs.len() as f64).sqrt();
    let score = (125.0 - 24.0 * rmssd.max(5.0).ln())
        .round()
        .clamp(1.0, 99.0) as u8;
    let rmssd_ms = rmssd.round().clamp(0.0, 999.0) as u16;
    let mut features = STRESS_BASELINE_FEATURES;
    features[5] = (mean_rr as f32).clamp(300.0, 1500.0);
    Some((score, bpm, rmssd_ms, features))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StressOutcome {
    Measured {
        score: u8,
        bpm: u16,
        rmssd_ms: u16,
        beats: usize,
        at: i64,
        calibrated: bool,
    },
    BandError {
        code: u32,
    },
    NoSignal,
    Stopped,
}

#[derive(Clone, Copy, Default)]
pub struct HeartProgress {
    pub valid_beats: usize,
    pub packets: usize,
    pub restarting: bool,
    #[cfg(test)]
    dropped_beats: usize,
    #[cfg(test)]
    ack_code: Option<u32>,
    #[cfg(test)]
    data_code: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeartOutcome {
    Measured {
        bpm: u16,
        beats: usize,
        at: i64,
    },
    Recorded {
        bpm: u16,
        at: i64,
        band_code: Option<u32>,
    },
    BandError {
        code: u32,
    },
    NoSignal,
    Stopped,
}

fn heart_fallback_outcome(band_code: Option<u32>, recorded: Option<(u16, i64)>) -> HeartOutcome {
    match (recorded, band_code) {
        (Some((bpm, at)), band_code) => HeartOutcome::Recorded { bpm, at, band_code },
        (None, Some(code)) => HeartOutcome::BandError { code },
        (None, None) => HeartOutcome::NoSignal,
    }
}

async fn start_live_heart_rate(channel: &mut Channel, key: &[u8]) -> Result<()> {
    channel
        .send(encrypted_packet(
            key,
            SVC_LIVE_HEART,
            LIVE_HEART_CONTROL,
            &[1, 1, 3],
        )?)
        .await
}

async fn close_live_heart_rate(channel: &mut Channel, key: &[u8]) -> Result<()> {
    channel
        .send(encrypted_packet(
            key,
            SVC_LIVE_HEART,
            LIVE_HEART_CONTROL,
            &[1, 1, 4],
        )?)
        .await?;
    // Let the previous measurement release the sensor before a subsequent start.
    let _ = channel.recv(SVC_LIVE_HEART, LIVE_HEART_CONTROL, 1).await;
    Ok(())
}

async fn measure_stress_on_channel(
    channel: &mut Channel,
    key: &[u8],
    calibrate: bool,
    progress: &Mutex<HeartProgress>,
    stop: &AtomicBool,
) -> Result<StressOutcome> {
    if stop.load(Ordering::Relaxed) {
        return Ok(StressOutcome::Stopped);
    }
    start_live_heart_rate(channel, key).await?;
    let mut measuring = true;
    let mut collected = Vec::new();
    let mut band_code = None;
    let read = async {
        let overall_deadline = Instant::now() + Duration::from_secs(65);
        let mut attempt_started = Instant::now();
        let mut got_data_packet = false;
        let mut restarted = false;
        while !stop.load(Ordering::Relaxed) {
            let now = Instant::now();
            if now >= overall_deadline {
                break;
            }
            if !got_data_packet && now >= attempt_started + Duration::from_secs(15) {
                if !restarted && now + Duration::from_secs(5) < overall_deadline {
                    collected.clear();
                    progress.lock().unwrap().valid_beats = 0;
                    progress.lock().unwrap().restarting = true;
                    close_live_heart_rate(channel, key).await?;
                    measuring = false;
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    if stop.load(Ordering::Relaxed) {
                        return Ok(());
                    }
                    measuring = true;
                    start_live_heart_rate(channel, key).await?;
                    restarted = true;
                    attempt_started = Instant::now();
                    got_data_packet = false;
                } else {
                    break;
                }
            }
            let frame = match timeout(Duration::from_millis(250), channel.stream.next()).await {
                Ok(Some(frame)) => Zeroizing::new(frame),
                Ok(None) => anyhow::bail!(tr!(
                    "Band connection closed.",
                    "Bileklik bağlantısı kapandı."
                )),
                Err(_) => continue,
            };
            let Some(
                &[
                    0,
                    SVC_LIVE_HEART,
                    command @ (LIVE_HEART_CONTROL | LIVE_HEART_DATA),
                ],
            ) = frame.get(3..6)
            else {
                let _ = channel.handle_event(&frame).await;
                continue;
            };
            let payload = match decrypt_service_frame(key, &frame, SVC_LIVE_HEART, command) {
                Ok(Some(payload)) => payload,
                Ok(None) => Zeroizing::new(frame[6..frame.len() - 2].to_vec()),
                Err(_) if command == LIVE_HEART_DATA => continue,
                Err(err) => return Err(err),
            };
            if command == LIVE_HEART_DATA {
                got_data_packet = true;
                let batch = heart_batch(&payload)?;
                collected.extend_from_slice(&batch.valid);
                {
                    let mut state = progress.lock().unwrap();
                    state.packets += 1;
                    state.valid_beats = collected.len();
                    state.restarting = false;
                }
                if let Some(code) = batch.code
                    && code != 0x0001_86a0
                {
                    band_code = Some(code);
                    collected.clear();
                    break;
                }
                if stress_measurement_complete(&collected) {
                    break;
                }
            } else if let Some(code) = find_tlv(&fitness::fields(&payload)?, 0x7f).and_then(be_uint)
            {
                ensure!(
                    code == 0x0001_86a0,
                    tr_format!(
                        "Band rejected stress measurement (0x{code:08X}).",
                        "Bileklik stres ölçümünü reddetti (0x{code:08X})."
                    )
                );
            }
        }
        Ok(())
    }
    .await;
    if measuring {
        let _ = close_live_heart_rate(channel, key).await;
    }
    read?;
    if stop.load(Ordering::Relaxed) {
        return Ok(StressOutcome::Stopped);
    }
    if let Some((score, bpm, rmssd_ms, features)) = stress_from_intervals(&collected) {
        let at = chrono::Utc::now().timestamp();
        let mut calibrated = false;
        if calibrate {
            let req = stress_config_payload_with_seed(score, &features, at.max(0) as u32);
            calibrated = match timeout(
                Duration::from_secs(3),
                exchange_decrypted(channel, key, 0x20, 0x09, &req),
            )
            .await
            {
                Ok(Ok(_)) | Err(_) => true,
                Ok(Err(_)) => false,
            };
        }
        return Ok(StressOutcome::Measured {
            score,
            bpm,
            rmssd_ms,
            beats: collected.len(),
            at,
            calibrated,
        });
    }
    if let Some(code) = band_code {
        return Ok(StressOutcome::BandError { code });
    }
    Ok(StressOutcome::NoSignal)
}

async fn measure_heart_rate_on_channel(
    channel: &mut Channel,
    key: &[u8],
    source: &str,
    progress: &Mutex<HeartProgress>,
    stop: &AtomicBool,
) -> Result<HeartOutcome> {
    if stop.load(Ordering::Relaxed) {
        return Ok(HeartOutcome::Stopped);
    }
    start_live_heart_rate(channel, key).await?;
    let mut measuring = true;
    let mut collected = Vec::new();
    let mut band_code = None;
    let read = async {
        let overall_deadline = Instant::now() + Duration::from_secs(60);
        let mut attempt_started = Instant::now();
        let mut got_data_packet = false;
        let mut restarted = false;
        while !stop.load(Ordering::Relaxed) {
            let now = Instant::now();
            if now >= overall_deadline {
                break;
            }
            if !got_data_packet && now >= attempt_started + Duration::from_secs(15) {
                if !restarted && now + Duration::from_secs(5) < overall_deadline {
                    collected.clear();
                    progress.lock().unwrap().valid_beats = 0;
                    progress.lock().unwrap().restarting = true;
                    close_live_heart_rate(channel, key).await?;
                    measuring = false;
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    if stop.load(Ordering::Relaxed) {
                        return Ok(());
                    }
                    measuring = true;
                    start_live_heart_rate(channel, key).await?;
                    restarted = true;
                    attempt_started = Instant::now();
                    got_data_packet = false;
                } else {
                    break;
                }
            }
            let frame = match timeout(Duration::from_millis(250), channel.stream.next()).await {
                Ok(Some(frame)) => Zeroizing::new(frame),
                Ok(None) => anyhow::bail!(tr!(
                    "Band connection closed.",
                    "Bileklik bağlantısı kapandı."
                )),
                Err(_) => continue,
            };
            let Some(
                &[
                    0,
                    SVC_LIVE_HEART,
                    command @ (LIVE_HEART_CONTROL | LIVE_HEART_DATA),
                ],
            ) = frame.get(3..6)
            else {
                let _ = channel.handle_event(&frame).await;
                continue;
            };
            let payload = match decrypt_service_frame(key, &frame, SVC_LIVE_HEART, command) {
                Ok(Some(payload)) => payload,
                Ok(None) => Zeroizing::new(frame[6..frame.len() - 2].to_vec()),
                Err(_) if command == LIVE_HEART_DATA => continue,
                Err(err) => return Err(err),
            };
            if command == LIVE_HEART_DATA {
                got_data_packet = true;
                let batch = heart_batch(&payload)?;
                collected.extend_from_slice(&batch.valid);
                {
                    let mut state = progress.lock().unwrap();
                    state.packets += 1;
                    state.valid_beats = collected.len();
                    state.restarting = false;
                    #[cfg(test)]
                    {
                        state.dropped_beats += batch.dropped;
                        if batch.code.is_some() {
                            state.data_code = batch.code;
                        }
                    }
                }
                if let Some(code) = batch.code
                    && code != 0x0001_86a0
                {
                    band_code = Some(code);
                    collected.clear();
                    // An explicit failure is terminal. A second automatic start
                    // repeats the same failed measurement on the wrist.
                    break;
                }
                if heart_measurement_complete(&collected) {
                    break;
                }
            } else if let Some(code) = find_tlv(&fitness::fields(&payload)?, 0x7f).and_then(be_uint)
            {
                #[cfg(test)]
                {
                    progress.lock().unwrap().ack_code = Some(code);
                }
                ensure!(
                    code == 0x0001_86a0,
                    tr_format!(
                        "Band rejected heart rate measurement (0x{code:08X}).",
                        "Bileklik nabız ölçümünü reddetti (0x{code:08X})."
                    )
                );
            }
        }
        Ok(())
    }
    .await;
    let closed = if measuring {
        close_live_heart_rate(channel, key).await
    } else {
        Ok(())
    };
    read.and(closed)?;

    if stop.load(Ordering::Relaxed) {
        return Ok(HeartOutcome::Stopped);
    }
    if heart_measurement_complete(&collected)
        && let Some(bpm) = heart_rate_from_intervals(&collected)
    {
        let at = chrono::Utc::now().timestamp();
        return Ok(HeartOutcome::Measured {
            bpm,
            beats: collected.len(),
            at,
        });
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0) as u32;
    let window = SyncWindow {
        kind: SyncKind::Activity,
        start: now.saturating_sub(1800),
        end: now,
        source: source.to_string(),
    };
    let recorded = download_window(channel, key, &window)
        .await
        .ok()
        .and_then(|records| {
            records
                .into_iter()
                .filter(|record| record.kind == "HKQuantityTypeIdentifierHeartRate")
                .filter_map(|record| {
                    record
                        .value
                        .parse::<f64>()
                        .ok()
                        .map(|value| (record.end, value.round() as u16))
                })
                .filter(|&(_, bpm)| (30..=220).contains(&bpm))
                .max_by_key(|&(at, _)| at)
                .map(|(at, bpm)| (bpm, at))
        });
    Ok(heart_fallback_outcome(band_code, recorded))
}

fn date_format_payload(date: DateOrder, hours24: bool) -> Vec<u8> {
    let mut inner = Vec::new();
    hichain::tlv(&mut inner, 0x02, &[date as u8]);
    hichain::tlv(&mut inner, 0x03, &[if hours24 { 2 } else { 1 }]);
    let mut req = Vec::new();
    hichain::tlv(&mut req, 0x81, &inner);
    req
}

fn wear_location_payload(left: bool) -> Vec<u8> {
    vec![0x01, 0x01, u8::from(left)]
}

fn user_info_payload(profile: &UserProfile, today: chrono::NaiveDate) -> Vec<u8> {
    let mut age = today.year() - profile.birth.year();
    if (today.month(), today.day()) < (profile.birth.month(), profile.birth.day()) {
        age -= 1;
    }
    let age = u8::try_from(age.clamp(0, 255)).unwrap_or(0);
    let birthday =
        ((profile.birth.year() as u32) << 16) | (profile.birth.month() << 8) | profile.birth.day();
    let walk_bmi = (0.42_f32 * f32::from(profile.height_cm)).round() as u8;
    let run_bmi = (0.83_f32 * f32::from(profile.height_cm)).round() as u8;
    let mut req = Vec::new();
    hichain::tlv(&mut req, 0x01, &[profile.height_cm]);
    hichain::tlv(&mut req, 0x02, &[profile.weight_kg]);
    hichain::tlv(&mut req, 0x03, &[age]);
    hichain::tlv(&mut req, 0x04, &birthday.to_be_bytes());
    match profile.gender {
        Gender::Male => hichain::tlv(&mut req, 0x05, &[1]),
        Gender::Female => hichain::tlv(&mut req, 0x05, &[2]),
        Gender::Unknown => {}
    }
    hichain::tlv(&mut req, 0x06, &[walk_bmi]);
    hichain::tlv(&mut req, 0x07, &[run_bmi]);
    if profile.precision_weight {
        let hundredths = u32::from(profile.weight_kg) * 100;
        hichain::tlv(&mut req, 0x0b, &hundredths.to_be_bytes());
    }
    req
}

fn step_goal_payload(goal: u32) -> Vec<u8> {
    let mut sub = Vec::new();
    hichain::tlv(&mut sub, 0x03, &[1]);
    hichain::tlv(&mut sub, 0x04, &[0]);
    hichain::tlv(&mut sub, 0x05, &goal.to_be_bytes());
    let mut container = Vec::new();
    hichain::tlv(&mut container, 0x82, &sub);
    let mut req = Vec::new();
    hichain::tlv(&mut req, 0x81, &container);
    req
}

async fn set_display_choice_on_channel(
    channel: &mut Channel,
    key: &[u8],
    choice: DisplayChoice,
) -> Result<()> {
    let (service, command, req) = match choice {
        DisplayChoice::Wrist { left } => (0x01, 0x1a, wear_location_payload(left)),
        DisplayChoice::DateTime { date, hours24 } => {
            (0x01, 0x04, date_format_payload(date, hours24))
        }
    };
    let plain = exchange_decrypted(channel, key, service, command, &req).await?;
    let fields = fitness::fields(&plain)?;
    if let Some(code) = find_tlv(&fields, 0x7f).and_then(be_uint)
        && code != 0x0001_86a0
    {
        anyhow::bail!(tr_format!(
            "Band rejected setting (0x{code:08X}).",
            "Bileklik ayarı reddetti (0x{code:08X})."
        ));
    }
    Ok(())
}

const DEFAULT_REST_HR: u8 = 60;
const P2P_TRACK_MODULE: &str = "hw.unitedevice.track";
const P2P_HEALTH_PACKAGE: &str = "hw.watch.health.p2p";
const P2P_TRACK_HEADER_LEN: usize = 36;

fn hrr_thresholds(max_hr: u8, rest_hr: u8) -> (u8, [u8; 5]) {
    let rest = rest_hr.min(max_hr.saturating_sub(10));
    let reserve = u16::from(max_hr.saturating_sub(rest));
    let pct = |p: u16| (u16::from(rest) + (reserve * p + 50) / 100).min(219) as u8;
    (rest, [pct(59), pct(74), pct(84), pct(88), pct(95)])
}

fn lthr_thresholds(max_hr: u8, rest_hr: u8) -> (u8, [u8; 5]) {
    let rest = rest_hr.min(max_hr.saturating_sub(10));
    let reserve = u16::from(max_hr.saturating_sub(rest));
    let lthr = (u16::from(rest) + (reserve * 85 + 50) / 100).min(219) as u8;
    let pct = |p: u16| ((u16::from(lthr) * p + 50) / 100).min(219) as u8;
    (lthr, [pct(102), pct(97), pct(89), pct(80), pct(67)])
}

fn sport_shifted_zones(config: &HeartRateZonesConfig, correction: u8) -> [u8; 6] {
    let z1 = config.zone1.saturating_sub(correction).max(40);
    let z2 = config.zone2.saturating_sub(correction).max(z1 + 1);
    let z3 = config.zone3.saturating_sub(correction).max(z2 + 1);
    let z4 = config.zone4.saturating_sub(correction).max(z3 + 1);
    let z5 = config.zone5.saturating_sub(correction).max(z4 + 1);
    let max_hr = config
        .max_hr
        .saturating_sub(correction)
        .max(z5 + 1)
        .min(220);
    [z1, z2, z3, z4, z5, max_hr]
}

fn heart_rate_zones_payload(config: &HeartRateZonesConfig, extended: bool) -> Result<Vec<u8>> {
    config.validate()?;
    let mut inner = Vec::new();
    hichain::tlv(&mut inner, 0x08, &[u8::from(config.warning_enabled)]);
    hichain::tlv(&mut inner, 0x09, &[config.warning_limit]);
    hichain::tlv(&mut inner, 0x02, &[config.zone1]);
    hichain::tlv(&mut inner, 0x03, &[config.zone2]);
    hichain::tlv(&mut inner, 0x04, &[config.zone3]);
    hichain::tlv(&mut inner, 0x05, &[config.zone4]);
    hichain::tlv(&mut inner, 0x06, &[config.zone5]);
    hichain::tlv(&mut inner, 0x07, &[config.max_hr]);
    hichain::tlv(&mut inner, 0x0b, &[config.max_hr]);
    if extended {
        let (rest, hrr) = hrr_thresholds(config.max_hr, DEFAULT_REST_HR);
        for (i, &val) in hrr.iter().enumerate() {
            hichain::tlv(&mut inner, 0x0d + i as u8, &[val]);
        }
        // 0 = MHR calculation method
        hichain::tlv(&mut inner, 0x0a, &[0]);
        hichain::tlv(&mut inner, 0x0c, &[rest]);
    }
    let mut req = Vec::new();
    hichain::tlv(&mut req, 0x81, &inner);
    Ok(req)
}

fn heart_rate_zones_p2p_data(config: &HeartRateZonesConfig, message_id: u32) -> Result<Vec<u8>> {
    config.validate()?;
    let mut tlv = Vec::new();
    let warn_en = u8::from(config.warning_enabled);
    let warn_limit = config.warning_limit;

    // Upright (running / walking) MHR, HRR and LTHR
    hichain::tlv(&mut tlv, 0x02, &[config.zone1]);
    hichain::tlv(&mut tlv, 0x03, &[config.zone2]);
    hichain::tlv(&mut tlv, 0x04, &[config.zone3]);
    hichain::tlv(&mut tlv, 0x05, &[config.zone4]);
    hichain::tlv(&mut tlv, 0x06, &[config.zone5]);
    hichain::tlv(&mut tlv, 0x07, &[config.max_hr]);
    hichain::tlv(&mut tlv, 0x08, &[warn_en]);
    hichain::tlv(&mut tlv, 0x09, &[warn_limit]);
    hichain::tlv(&mut tlv, 0x0a, &[0]); // MHR calculation method
    hichain::tlv(&mut tlv, 0x0b, &[config.max_hr]);
    let (rest, hrr) = hrr_thresholds(config.max_hr, DEFAULT_REST_HR);
    hichain::tlv(&mut tlv, 0x0c, &[rest]);
    for (i, &val) in hrr.iter().enumerate() {
        hichain::tlv(&mut tlv, 0x0d + i as u8, &[val]);
    }
    let (lthr, lthr_zones) = lthr_thresholds(config.max_hr, DEFAULT_REST_HR);
    hichain::tlv(&mut tlv, 0x3f, &[lthr]);
    for (i, &val) in lthr_zones.iter().enumerate() {
        hichain::tlv(&mut tlv, 0x40 + i as u8, &[val]);
    }

    // Sitting (cycling, -6), Swimming (-10), Other (-5)
    for (correction, base_tag) in [(6u8, 0x12u8), (10u8, 0x21u8), (5u8, 0x30u8)] {
        let zones = sport_shifted_zones(config, correction);
        let (s_rest, s_hrr) = hrr_thresholds(zones[5], DEFAULT_REST_HR);
        hichain::tlv(&mut tlv, base_tag, &[warn_en]);
        hichain::tlv(&mut tlv, base_tag + 1, &[0]); // MHR method
        hichain::tlv(&mut tlv, base_tag + 2, &[warn_limit]);
        for (i, &val) in zones.iter().enumerate() {
            hichain::tlv(&mut tlv, base_tag + 3 + i as u8, &[val]);
        }
        hichain::tlv(&mut tlv, base_tag + 9, &[s_rest]);
        for (i, &val) in s_hrr.iter().enumerate() {
            hichain::tlv(&mut tlv, base_tag + 10 + i as u8, &[val]);
        }
    }

    let total_len = (P2P_TRACK_HEADER_LEN + tlv.len()) as u32;
    let mut packet = Vec::with_capacity(total_len as usize);
    packet.extend_from_slice(&2u32.to_le_bytes()); // session / type
    packet.extend_from_slice(&1u32.to_le_bytes()); // version
    packet.extend_from_slice(&total_len.to_le_bytes());
    packet.extend_from_slice(&0u32.to_le_bytes());
    packet.extend_from_slice(&message_id.to_le_bytes());
    packet.extend_from_slice(&[0u8; 16]);
    packet.extend_from_slice(&tlv);
    Ok(packet)
}

fn heart_rate_zones_p2p_payload(config: &HeartRateZonesConfig, seq: u16) -> Result<Vec<u8>> {
    let data = heart_rate_zones_p2p_data(config, u32::from(seq))?;
    Ok(p2p_command_payload(
        2,
        seq,
        P2P_TRACK_MODULE,
        P2P_HEALTH_PACKAGE,
        Some("UniteDeviceManagement"),
        Some("SystemApp"),
        Some(&data),
        None,
    ))
}

async fn send_heart_rate_zones_on_channel(
    channel: &mut Channel,
    key: &[u8],
    config: &HeartRateZonesConfig,
    transport: HeartRateZonesTransport,
) -> Result<()> {
    if transport == HeartRateZonesTransport::P2pTrack {
        let seq = 1u16;
        let req = heart_rate_zones_p2p_payload(config, seq)?;
        channel
            .send(encrypted_packet(key, SVC_P2P, P2P_CMD, &req)?)
            .await?;
        let deadline = Instant::now() + Duration::from_secs(4);
        while Instant::now() < deadline {
            let rem = deadline.saturating_duration_since(Instant::now());
            let Some(msg) = recv_p2p(channel, key, rem).await? else {
                break;
            };
            if msg.seq == seq && msg.cmd == 3 {
                let code = msg.code & 0xff;
                ensure!(
                    code == 0xca,
                    tr_format!(
                        "Band rejected heart rate zone settings (P2P 0x{code:02X}).",
                        "Bileklik nabız bölgesi ayarlarını reddetti (P2P 0x{code:02X})."
                    )
                );
                return Ok(());
            }
        }
        return Ok(());
    }
    let extended = transport == HeartRateZonesTransport::Extended;
    let command = if extended { 0x21 } else { 0x13 };
    let req = heart_rate_zones_payload(config, extended)?;
    let plain = exchange_decrypted(channel, key, 0x07, command, &req).await?;
    if let Some(code) = find_tlv(&fitness::fields(&plain)?, 0x7f).and_then(be_uint)
        && code != 0x0001_86a0
    {
        anyhow::bail!(tr_format!(
            "Band rejected heart rate zone settings (0x{code:08X}).",
            "Bileklik nabız bölgesi ayarlarını reddetti (0x{code:08X})."
        ));
    }
    Ok(())
}

async fn send_profile_on_channel(
    channel: &mut Channel,
    key: &[u8],
    profile: &UserProfile,
    info: bool,
    goal: bool,
) -> Result<()> {
    if info {
        let today = chrono::Local::now().date_naive();
        let req = user_info_payload(profile, today);
        let plain = exchange_decrypted(channel, key, 0x07, 0x02, &req).await?;
        let fields = fitness::fields(&plain)?;
        if let Some(code) = find_tlv(&fields, 0x7f).and_then(be_uint)
            && code != 0x0001_86a0
        {
            anyhow::bail!(tr_format!(
                "Band rejected profile (0x{code:08X}).",
                "Bileklik kişisel bilgileri reddetti (0x{code:08X})."
            ));
        }
    }
    if goal {
        let req = step_goal_payload(profile.step_goal);
        let plain = exchange_decrypted(channel, key, 0x07, 0x01, &req).await?;
        let fields = fitness::fields(&plain)?;
        if let Some(code) = find_tlv(&fields, 0x7f).and_then(be_uint)
            && code != 0x0001_86a0
        {
            anyhow::bail!(tr_format!(
                "Band rejected step goal (0x{code:08X}).",
                "Bileklik adım hedefini reddetti (0x{code:08X})."
            ));
        }
    }
    Ok(())
}

// HRV feature baseline expected by Huawei's 0x20/0x09 stress model.
// Indices 0..=4 and 6..=9 use Huawei's population means; index 5 (mean/mode RR in ms,
// valid 300..=1500, dominant weight -0.8153, std 130.6149) uses a resting 70 bpm (857.1 ms)
// baseline rather than the 677.911 ms (88.5 bpm) training mean so resting/sleep readings
// around 53-60 bpm do not clamp to TruRelax's floor of 15. Indices 10..=11 are reserved 0.
const STRESS_BASELINE_FEATURES: [f32; 12] = [
    19.381, 5.5442, 184.1779, 33.4873, 32.975, 857.1, 0.4318, 147.9991, 208.3242, 37.636, 0.0, 0.0,
];

fn stress_config_payload_with_seed(score: u8, features: &[f32; 12], timestamp: u32) -> Vec<u8> {
    let mut req = Vec::new();
    hichain::tlv(&mut req, 0x01, &[0x01]);
    hichain::tlv(&mut req, 0x02, &[score.clamp(1, 99)]);
    let mut bytes = Vec::with_capacity(48);
    for value in features {
        bytes.extend_from_slice(&value.to_be_bytes());
    }
    hichain::tlv(&mut req, 0x03, &bytes);
    hichain::tlv(&mut req, 0x04, &timestamp.to_be_bytes());
    req
}

fn stress_config_payload(enabled: bool, timestamp: u32) -> Vec<u8> {
    if !enabled {
        let mut req = Vec::new();
        hichain::tlv(&mut req, 0x01, &[0x02]);
        return req;
    }
    stress_config_payload_with_seed(45, &STRESS_BASELINE_FEATURES, timestamp)
}

async fn set_measurement_on_channel(
    channel: &mut Channel,
    key: &[u8],
    setting: MeasurementSetting,
    enabled: bool,
) -> Result<()> {
    let (service, command, req) = match setting {
        MeasurementSetting::TruSleep => (0x07, 0x16, vec![0x01, 0x01, u8::from(enabled)]),
        MeasurementSetting::AutoHeartRate => (0x07, 0x17, vec![0x01, 0x01, u8::from(enabled)]),
        MeasurementSetting::AutoSpo2 => (0x07, 0x24, vec![0x01, 0x01, u8::from(enabled)]),
        MeasurementSetting::AutoStress => (
            0x20,
            0x09,
            stress_config_payload(enabled, chrono::Utc::now().timestamp().max(0) as u32),
        ),
        MeasurementSetting::Emotion => (0x37, 0x01, emotion_config_payload(enabled)),
        MeasurementSetting::ActivityReminder => {
            let mut inner = Vec::new();
            hichain::tlv(&mut inner, 0x02, &[u8::from(enabled)]);
            hichain::tlv(&mut inner, 0x03, &[60]);
            hichain::tlv(&mut inner, 0x04, &[8, 0]);
            hichain::tlv(&mut inner, 0x05, &[22, 0]);
            hichain::tlv(&mut inner, 0x06, &[0x7f]);
            let mut req = Vec::new();
            hichain::tlv(&mut req, 0x81, &inner);
            (0x07, 0x07, req)
        }
        MeasurementSetting::ActivateOnLift => (0x01, 0x09, vec![0x01, 0x01, u8::from(enabled)]),
        MeasurementSetting::RotateWrist => (0x01, 0x1b, vec![0x01, 0x01, u8::from(enabled)]),
        MeasurementSetting::DisconnectAlert => (0x0b, 0x03, vec![0x01, 0x01, u8::from(enabled)]),
        MeasurementSetting::DndNotWorn => (0x02, 0x08, vec![0x01, 0x01, u8::from(!enabled)]),
        MeasurementSetting::DoNotDisturb => {
            if enabled {
                let mut inner = Vec::new();
                hichain::tlv(&mut inner, 0x02, &[1]);
                hichain::tlv(&mut inner, 0x03, &[1]);
                hichain::tlv(&mut inner, 0x04, &[0]);
                hichain::tlv(&mut inner, 0x05, &[0, 0]);
                hichain::tlv(&mut inner, 0x06, &[23, 59]);
                hichain::tlv(&mut inner, 0x07, &[0x7f]);
                let mut req = Vec::new();
                hichain::tlv(&mut req, 0x81, &inner);
                (0x01, 0x0c, req)
            } else {
                let mut inner = Vec::new();
                hichain::tlv(&mut inner, 0x02, &[1]);
                let mut req = Vec::new();
                hichain::tlv(&mut req, 0x81, &inner);
                (0x01, 0x0b, req)
            }
        }
    };
    let plain = if setting == MeasurementSetting::AutoStress {
        match timeout(
            Duration::from_secs(3),
            exchange_decrypted(channel, key, service, command, &req),
        )
        .await
        {
            Ok(result) => result?,
            Err(_) => return Ok(()),
        }
    } else {
        exchange_decrypted(channel, key, service, command, &req).await?
    };
    let fields = fitness::fields(&plain)?;
    if let Some(code) = find_tlv(&fields, 0x7f).and_then(be_uint)
        && code != 0x0001_86a0
    {
        anyhow::bail!(tr_format!(
            "Band rejected setting (0x{code:08X}).",
            "Bileklik ayarı reddetti (0x{code:08X})."
        ));
    }
    Ok(())
}

async fn send_notification_on_channel(
    channel: &mut Channel,
    key: &[u8],
    title: &str,
    body: &str,
) -> Result<()> {
    let title = title.trim();
    let body = body.trim();
    ensure!(
        !title.is_empty() || !body.is_empty(),
        tr!(
            "Enter a notification title or message.",
            "Bildirim başlığı veya mesajı gir."
        )
    );
    static NEXT_NOTIFICATION: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(1);
    let id = NEXT_NOTIFICATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let req = notification_payload(id, title, body);
    let plain = exchange_decrypted(channel, key, 0x02, 0x01, &req).await?;
    let fields = fitness::fields(&plain)?;
    if let Some(code) = find_tlv(&fields, 0x7f).and_then(be_uint)
        && code != 0x0001_86a0
    {
        anyhow::bail!(tr_format!(
            "Band rejected notification (0x{code:08X}).",
            "Bileklik bildirimi reddetti (0x{code:08X})."
        ));
    }
    Ok(())
}

fn notification_payload(id: u16, title: &str, body: &str) -> Vec<u8> {
    let mut text_list = Vec::new();
    // Huawei text types are 0x03 for title and 0x01 for body. 0x02 is sender.
    for (text_type, val) in [(0x03, title), (0x01, body)] {
        if val.is_empty() {
            continue;
        }
        let mut el = Vec::new();
        hichain::tlv(&mut el, 0x0e, &[text_type]);
        hichain::tlv(&mut el, 0x0f, &[0x02]);
        hichain::tlv(&mut el, 0x10, val.as_bytes());
        hichain::tlv(&mut text_list, 0x8d, &el);
    }
    let mut list_wrap = Vec::new();
    hichain::tlv(&mut list_wrap, 0x8c, &text_list);
    let mut req = Vec::new();
    hichain::tlv(&mut req, 0x01, &id.to_be_bytes());
    hichain::tlv(&mut req, 0x02, &[0x7f]);
    hichain::tlv(&mut req, 0x03, &[1]);
    hichain::tlv(&mut req, 0x84, &list_wrap);
    hichain::tlv(&mut req, 0x11, b"huawei-band-linux");
    req
}

#[derive(PartialEq, Eq, Clone)]
struct MusicInfo {
    player: Option<String>,
    artist: String,
    title: String,
    state: PlaybackState,
    volume: u8,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PlaybackState {
    Unknown = 0,
    Stopped = 1,
    Paused = 2,
    Playing = 3,
}

const MUSIC_SERVICE: u8 = 0x25;
const MUSIC_STATUS: u8 = 0x01;
const MUSIC_INFO: u8 = 0x02;
const MUSIC_CONTROL: u8 = 0x03;
const MUSIC_SUCCESS: u32 = 0x0001_86a0;
const MUSIC_MAX_VOLUME: u8 = 15;

async fn acknowledge_music(channel: &mut Channel, key: &[u8], command: u8) -> Result<()> {
    let mut payload = Vec::new();
    hichain::tlv(&mut payload, 0x7f, &MUSIC_SUCCESS.to_be_bytes());
    channel
        .send(encrypted_packet(key, MUSIC_SERVICE, command, &payload)?)
        .await
}

async fn send_music_on_channel(channel: &mut Channel, key: &[u8], music: &MusicInfo) -> Result<()> {
    let mut req = Vec::new();
    hichain::tlv(&mut req, 0x01, music.artist.as_bytes());
    hichain::tlv(&mut req, 0x02, music.title.as_bytes());
    hichain::tlv(&mut req, 0x03, &[music.state as u8]);
    hichain::tlv(&mut req, 0x04, &[MUSIC_MAX_VOLUME]);
    hichain::tlv(&mut req, 0x05, &[music.volume]);
    channel
        .send(encrypted_packet(key, MUSIC_SERVICE, MUSIC_INFO, &req)?)
        .await
}

#[derive(Debug, PartialEq, Eq)]
enum MusicMessage {
    StatusRequest,
    InfoAccepted,
    ScreenClosed,
    InfoDeferred,
    Control {
        button: Option<u8>,
        volume: Option<u8>,
    },
}

fn parse_music_message(key: &[u8], frame: &[u8]) -> Result<Option<MusicMessage>> {
    let Some(
        &[
            0,
            MUSIC_SERVICE,
            command @ (MUSIC_STATUS | MUSIC_INFO | MUSIC_CONTROL),
        ],
    ) = frame.get(3..6)
    else {
        return Ok(None);
    };
    let payload = decrypt_service_frame(key, frame, MUSIC_SERVICE, command)?;
    let raw = frame
        .get(6..frame.len().saturating_sub(2))
        .context(tr!("Incomplete music packet.", "Müzik paketi eksik."))?;
    let plain = payload.as_deref().map_or(raw, Vec::as_slice);
    let fields = fitness::fields(plain)?;
    let code = find_tlv(&fields, 0x7f).and_then(be_uint);
    Ok(match command {
        MUSIC_STATUS if code.is_none() || code == Some(MUSIC_SUCCESS) => {
            Some(MusicMessage::StatusRequest)
        }
        MUSIC_INFO if code == Some(0x0001_86a4) => Some(MusicMessage::InfoDeferred),
        MUSIC_INFO => {
            let code = code.context(tr!(
                "No response code for track information.",
                "Bileklik müzik bilgisinin sonucunu bildirmedi."
            ))?;
            ensure!(
                code == MUSIC_SUCCESS,
                tr_format!(
                    "Band rejected track information (0x{code:08X}).",
                    "Bileklik müzik bilgisini reddetti (0x{code:08X})."
                )
            );
            Some(MusicMessage::InfoAccepted)
        }
        MUSIC_CONTROL => {
            let last_byte = |tag| find_tlv(&fields, tag).and_then(|v| v.last().copied());
            if last_byte(0x01) == Some(100) {
                return Ok(Some(MusicMessage::ScreenClosed));
            }
            let button = last_byte(0x01).filter(|value| (1..=6).contains(value));
            let volume = last_byte(0x02).filter(|&value| value <= MUSIC_MAX_VOLUME);
            (button.is_some() || volume.is_some())
                .then_some(MusicMessage::Control { button, volume })
        }
        _ => None,
    })
}

#[derive(Default)]
struct MusicDelivery {
    pending: Option<Instant>,
    resume_at: Option<Instant>,
    paused: bool,
    retries: u8,
}

impl MusicDelivery {
    fn screen_closed(&mut self) {
        self.pending = None;
        self.resume_at = None;
        self.paused = true;
    }
    fn screen_open(&mut self, now: Instant) {
        self.paused = false;
        self.pending = None;
        self.retries = 0;
        // Allow the band to finish switching screens and coalesce duplicate requests.
        self.resume_at = Some(now + Duration::from_millis(400));
    }
    fn defer(&mut self, now: Instant) {
        self.pending = None;
        if self.paused || self.retries >= 2 {
            self.screen_closed();
            return;
        }
        self.retries += 1;
        self.resume_at = Some(now + Duration::from_secs(self.retries.into()));
    }
    fn ready(&self, now: Instant, changed: bool) -> bool {
        !self.paused && self.pending.is_none() && self.resume_at.map_or(changed, |at| now >= at)
    }
}

async fn run_music_on_channel(
    channel: &mut Channel,
    key: &[u8],
    mut current: MusicInfo,
    end: MusicSessionEnd,
) -> Result<()> {
    use std::sync::atomic::Ordering;
    channel
        .send(encrypted_packet(key, 1, 0x35, &[1, 1, 1])?)
        .await
        .context(tr!(
            "Could not send connection status for music.",
            "Müzik oturumu için bağlantı durumu gönderilemedi."
        ))?;
    let mut delivery = MusicDelivery::default();
    let mut update_needed = true;
    let mut last_keepalive = Instant::now();
    let mut last_poll = Instant::now();
    let progress = match &end {
        MusicSessionEnd::User(state) => Some(state),
        #[cfg(test)]
        MusicSessionEnd::FirstAcknowledgement => None,
    };
    while !matches!(&end, MusicSessionEnd::User(progress) if progress.stop.load(Ordering::Relaxed))
    {
        // Process replies and unsolicited requests on the same stream.
        if let Some(state) = progress {
            state
                .waiting_for_screen
                .store(delivery.paused, Ordering::Relaxed);
        }
        if delivery.ready(Instant::now(), update_needed) {
            send_music_on_channel(channel, key, &current).await?;
            delivery.pending = Some(Instant::now());
            delivery.resume_at = None;
            update_needed = false;
        }
        match timeout(Duration::from_millis(400), channel.stream.next()).await {
            Ok(Some(frame)) => match parse_music_message(key, &frame)? {
                Some(MusicMessage::StatusRequest) => {
                    if let Some(state) = progress {
                        state.requested.store(true, Ordering::Relaxed);
                    }
                    acknowledge_music(channel, key, MUSIC_STATUS).await?;
                    delivery.screen_open(Instant::now());
                    last_poll = Instant::now() - Duration::from_secs(2);
                }
                Some(MusicMessage::ScreenClosed) => {
                    delivery.screen_closed();
                    if let Some(state) = progress {
                        state.controlled.store(false, Ordering::Relaxed);
                        state.requested.store(false, Ordering::Relaxed);
                        state.accepted.store(false, Ordering::Relaxed);
                    }
                }
                Some(MusicMessage::InfoDeferred) => {
                    if delivery.pending.is_some() {
                        delivery.defer(Instant::now());
                        #[cfg(test)]
                        if progress.is_none() && delivery.paused {
                            anyhow::bail!(tr!(
                                "Track information rejected.",
                                "Parça bilgisi kabul edilmedi."
                            ));
                        }
                    }
                }
                Some(MusicMessage::InfoAccepted) if delivery.pending.is_some() => {
                    if let Some(state) = progress {
                        state.accepted.store(true, Ordering::Relaxed);
                    }
                    #[cfg(test)]
                    if matches!(end, MusicSessionEnd::FirstAcknowledgement) {
                        return Ok(());
                    }
                    delivery.pending = None;
                    delivery.retries = 0;
                }
                Some(MusicMessage::InfoAccepted) => {}
                Some(MusicMessage::Control { button, volume }) => {
                    if let Some(state) = progress {
                        state.controlled.store(true, Ordering::Relaxed);
                    }
                    if delivery.paused {
                        delivery.screen_open(Instant::now());
                    }
                    acknowledge_music(channel, key, MUSIC_CONTROL).await?;
                    let _ = mpris::control(&mut current, button, volume);
                    last_poll = Instant::now() - Duration::from_secs(2);
                    update_needed = true;
                }
                None => {
                    let _ = channel.handle_event(&frame).await;
                }
            },
            Ok(None) => anyhow::bail!(tr!(
                "Bluetooth disconnected.",
                "Bluetooth bağlantısı kesildi."
            )),
            Err(_) => {}
        }
        if delivery
            .pending
            .is_some_and(|sent| sent.elapsed() >= Duration::from_secs(10))
        {
            ensure!(
                progress.is_some(),
                tr!(
                    "No response to track information.",
                    "Bileklik müzik bilgisine yanıt vermedi."
                )
            );
            delivery.defer(Instant::now());
        }
        if last_poll.elapsed() >= Duration::from_secs(2) {
            last_poll = Instant::now();
            if let Some(name) = current.player.as_deref()
                && let Ok(next) = mpris::read(name)
                && next != current
            {
                current = next;
                update_needed = true;
            }
        }
        if last_keepalive.elapsed() >= Duration::from_secs(25) {
            last_keepalive = Instant::now();
            channel.send(encrypted_packet(key, 1, 8, &[1, 0])?).await?;
        }
    }
    Ok(())
}

async fn set_time_on_channel(channel: &mut Channel, key: &[u8]) -> Result<()> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    let now = u32::try_from(now).context(tr!(
        "System date not supported by the band.",
        "Sistem tarihi bileklik tarafından desteklenmiyor."
    ))?;
    let offset = chrono::Local::now().offset().local_minus_utc();
    let hour = if offset < 0 {
        ((-offset / 3600) + 128) as u8
    } else {
        (offset / 3600) as u8
    };
    let minute = ((offset.abs() / 60) % 60) as u8;
    let mut req = Vec::new();
    hichain::tlv(&mut req, 0x01, &now.to_be_bytes());
    hichain::tlv(&mut req, 0x02, &[hour, minute]);
    let plain = exchange_decrypted(channel, key, 1, 0x05, &req).await?;
    let fields = fitness::fields(&plain)?;
    if let Some(code) = find_tlv(&fields, 0x7f).and_then(be_uint)
        && code != 0x0001_86a0
    {
        anyhow::bail!(tr_format!(
            "Band rejected time sync (0x{code:08X}).",
            "Bileklik saat eşitlemeyi reddetti (0x{code:08X})."
        ));
    }
    Ok(())
}

fn wind_beaufort(kmh: u16) -> u8 {
    const LIMITS: [u16; 12] = [1, 6, 12, 20, 29, 39, 50, 62, 75, 89, 103, 118];
    LIMITS
        .iter()
        .position(|&limit| kmh < limit)
        .map_or(12, |idx| idx as u8)
}

fn wind_direction_code(degrees: u16) -> u8 {
    if degrees > 360 {
        return 0;
    }
    let val = ((f64::from(degrees) / 45.0 + 0.5) as u8) % 8;
    if val == 0 { 8 } else { val }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WeatherEvent {
    Refresh,
    Acknowledge,
    Ignore,
}

fn weather_ok_payload() -> Vec<u8> {
    let mut ack = Vec::new();
    hichain::tlv(&mut ack, 0x7f, &100_000u32.to_be_bytes());
    ack
}

fn parse_weather_event(data: &[u8]) -> Result<WeatherEvent> {
    let fields = fitness::fields(data)?;
    if find_tlv(&fields, 0x7f).and_then(be_uint) == Some(0x0001_86aa) {
        return Ok(WeatherEvent::Refresh);
    }
    if matches!(find_tlv(&fields, 0x01), Some([1] | [2])) {
        return Ok(WeatherEvent::Refresh);
    }
    if find_tlv(&fields, 0x01).and_then(be_uint) == Some(100_000)
        || find_tlv(&fields, 0x7f).and_then(be_uint) == Some(100_000)
    {
        return Ok(WeatherEvent::Ignore);
    }
    Ok(WeatherEvent::Acknowledge)
}

fn gps_config_payload() -> Vec<u8> {
    let mut payload = Vec::new();
    hichain::tlv(&mut payload, 0x01, &[1; 8]);
    hichain::tlv(&mut payload, 0x02, &[1]);
    payload
}

/// Verified 18/07 location TLV: 01:4 BE Unix time, 02:8 LE IEEE-754 f64 lat, 03:8 LE IEEE-754 f64 lon.
fn gps_location_payload(unix_secs: u32, latitude: f64, longitude: f64) -> Vec<u8> {
    let lat = if latitude.is_finite() && (-90.0..=90.0).contains(&latitude) {
        latitude
    } else {
        0.0
    };
    let lon = if longitude.is_finite() && (-180.0..=180.0).contains(&longitude) {
        longitude
    } else {
        0.0
    };
    let mut payload = Vec::new();
    hichain::tlv(&mut payload, 0x01, &unix_secs.to_be_bytes());
    hichain::tlv(&mut payload, 0x02, &lat.to_le_bytes());
    hichain::tlv(&mut payload, 0x03, &lon.to_le_bytes());
    payload
}

async fn setup_gps_on_channel(channel: &mut Channel, key: &[u8]) {
    let cmds = supported_commands(
        channel,
        key,
        SVC_GPS,
        &[GPS_CMD_CONFIG, GPS_CMD_REQUEST, GPS_CMD_LOCATION],
    )
    .await;
    if cmds.contains(&GPS_CMD_CONFIG)
        && let Ok(reply) =
            exchange_decrypted(channel, key, SVC_GPS, GPS_CMD_CONFIG, &gps_config_payload()).await
        && fitness::fields(&reply)
            .ok()
            .and_then(|fields| find_tlv(&fields, 0x7f).and_then(be_uint))
            == Some(0x0001_86a0)
        && cmds.contains(&GPS_CMD_LOCATION)
    {
        channel.gps_location_supported = true;
        if let Ok(now) = u32::try_from(chrono::Utc::now().timestamp()) {
            let (lat, lon) = channel.gps_coords.unwrap_or((0.0, 0.0));
            if let Ok(packet) = encrypted_packet(
                key,
                SVC_GPS,
                GPS_CMD_LOCATION,
                &gps_location_payload(now, lat, lon),
            ) {
                let _ = channel.send(packet).await;
            }
        }
    }
}

fn truncate_utf8(text: &str, max_bytes: usize) -> &str {
    if text.len() <= max_bytes {
        return text;
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// Verified 0F/0B coastal tide TLV (`docs/weather-protocol.md`):
/// `81 -> 82 -> 84 (N x 85 { 06:4 BE Unix, 07:1 (1=low,2=high), 08:2 BE Int16 cm }) + 03 (<= 60B UTF-8 station)`.
/// Inland / empty returns `[0x81, 0x00]`.
fn weather_tide_payload(station: &str, tides: &[weather::TideTurn]) -> Vec<u8> {
    let name = truncate_utf8(station.trim(), 60);
    if tides.is_empty() || name.is_empty() {
        return vec![0x81, 0x00];
    }
    let mut entries = Vec::new();
    for turn in tides.iter().take(weather::MAX_TIDES) {
        let Ok(stamp) = u32::try_from(turn.timestamp) else {
            continue;
        };
        let mut item = Vec::new();
        hichain::tlv(&mut item, 0x06, &stamp.to_be_bytes());
        hichain::tlv(&mut item, 0x07, &[if turn.high { 2 } else { 1 }]);
        hichain::tlv(&mut item, 0x08, &turn.height_cm.to_be_bytes());
        hichain::tlv(&mut entries, 0x85, &item);
    }
    if entries.is_empty() {
        return vec![0x81, 0x00];
    }
    // CRITICAL: 0x84 (tides) MUST appear BEFORE 0x03 (station name) inside 0x82.
    let mut group = Vec::new();
    hichain::tlv(&mut group, 0x84, &entries);
    hichain::tlv(&mut group, 0x03, name.as_bytes());
    let mut station_list = Vec::new();
    hichain::tlv(&mut station_list, 0x82, &group);
    let mut payload = Vec::new();
    hichain::tlv(&mut payload, 0x81, &station_list);
    payload
}

fn weather_payload(
    weather: &weather::Observation,
    basic: u32,
    extended: u32,
    uv_supported: bool,
    updated_at: Option<i64>,
) -> Result<Vec<u8>> {
    let use_cn = extended & 0x04 != 0;
    let mut payload = Vec::new();
    let mut conditions = Vec::new();
    if basic & 0x01 != 0 {
        let icon = weather::huawei_icon(weather.weather_code, weather.condition, use_cn);
        hichain::tlv(&mut conditions, 0x02, &[icon]);
    }
    if basic & 0x02 != 0 && (weather.wind_kmh.is_some() || weather.wind_deg.is_some()) {
        let speed = weather.wind_kmh.map_or(0, wind_beaufort);
        let dir = weather.wind_deg.map_or(0, wind_direction_code);
        let wind = (u16::from(dir) << 8) | u16::from(speed);
        hichain::tlv(&mut conditions, 0x03, &wind.to_be_bytes());
    }
    if !conditions.is_empty() {
        hichain::tlv(&mut payload, 0x81, &conditions);
    }
    if basic & 0x08 != 0
        && let (Some(low), Some(high)) = (weather.low_c, weather.high_c)
    {
        // Clamp daily [low, high] around current temp (mkv.java:337-342).
        let clamped_low = low.min(weather.current_c);
        let clamped_high = high.max(weather.current_c);
        let mut range = Vec::new();
        hichain::tlv(&mut range, 0x06, &clamped_low.to_be_bytes());
        hichain::tlv(&mut range, 0x07, &clamped_high.to_be_bytes());
        hichain::tlv(&mut payload, 0x85, &range);
    }
    // Match iPhone's verified Band 10 schema: wind stays inside 0x81 only;
    // air quality, humidity, and feels-like remain available in the desktop UI.
    if basic & 0x10 != 0 {
        hichain::tlv(&mut payload, 0x08, weather.location.as_bytes());
    }
    if basic & 0x20 != 0 {
        hichain::tlv(&mut payload, 0x09, &weather.current_c.to_be_bytes());
    }
    if basic & 0x40 != 0 {
        hichain::tlv(&mut payload, 0x0a, &[0]);
    }
    if extended & 0x01 != 0 {
        let timestamp = u32::try_from(
            updated_at.unwrap_or_else(|| weather.observed_at.timestamp()),
        )
        .context(tr!(
            "Weather observation date not supported by the band.",
            "Hava durumu gözlem tarihi bileklik tarafından desteklenmiyor."
        ))?;
        hichain::tlv(&mut payload, 0x0c, &timestamp.to_be_bytes());
        hichain::tlv(&mut payload, 0x0d, &[0, 0, 0, 0]);
    }
    if uv_supported && let Some(uv) = weather.uv_index {
        hichain::tlv(&mut payload, 0x0f, &[uv.min(15)]);
    }
    Ok(payload)
}

fn weather_forecast_payload(
    weather: &weather::Observation,
    basic: u32,
    extended: u32,
    sun_rise_set: bool,
    moon_phase: bool,
    extended_hourly: bool,
) -> Result<Vec<u8>> {
    let use_cn = extended & 0x04 != 0;
    let include_icons = basic & 0x01 != 0 || use_cn;
    let timestamp = |epoch: i64| {
        u32::try_from(epoch).map(u32::to_be_bytes).context(tr!(
            "Forecast time not supported by the band.",
            "Hava durumu tahmin zamanı bileklik tarafından desteklenmiyor."
        ))
    };
    let minute_timestamp = |epoch: i64| timestamp(epoch.div_euclid(60) * 60);
    let mut hours = Vec::new();
    for forecast in weather.hourly.iter().take(weather::HOURLY_COUNT) {
        let mut item = Vec::new();
        hichain::tlv(&mut item, 0x03, &timestamp(forecast.timestamp)?);
        if include_icons {
            let icon = weather::huawei_icon(forecast.weather_code, forecast.condition, use_cn);
            hichain::tlv(&mut item, 0x04, &[icon]);
        }
        if basic & 0x28 != 0 {
            hichain::tlv(&mut item, 0x05, &forecast.temperature_c.to_be_bytes());
        }
        if extended_hourly {
            if let Some(pop) = forecast.precip_pct {
                hichain::tlv(&mut item, 0x06, &[pop]);
            }
            if let Some(uv) = forecast.uv_index {
                hichain::tlv(&mut item, 0x07, &[uv.min(15)]);
            }
        }
        hichain::tlv(&mut hours, 0x82, &item);
    }
    let mut days = Vec::new();
    for forecast in weather.daily.iter().take(weather::DAILY_COUNT) {
        let mut item = Vec::new();
        hichain::tlv(&mut item, 0x12, &timestamp(forecast.timestamp)?);
        if include_icons {
            let icon = weather::huawei_icon(forecast.weather_code, forecast.condition, use_cn);
            hichain::tlv(&mut item, 0x13, &[icon]);
        }
        if basic & 0x08 != 0 {
            hichain::tlv(&mut item, 0x14, &forecast.high_c.to_be_bytes());
            hichain::tlv(&mut item, 0x15, &forecast.low_c.to_be_bytes());
        }
        if sun_rise_set {
            if let Some(sunrise) = forecast.sunrise {
                hichain::tlv(&mut item, 0x16, &minute_timestamp(sunrise)?);
            }
            if let Some(sunset) = forecast.sunset {
                hichain::tlv(&mut item, 0x17, &minute_timestamp(sunset)?);
            }
            if let Some(moonrise) = forecast.moonrise {
                hichain::tlv(&mut item, 0x1a, &minute_timestamp(moonrise)?);
            }
            if let Some(moonset) = forecast.moonset {
                hichain::tlv(&mut item, 0x1b, &minute_timestamp(moonset)?);
            }
        }
        if moon_phase && let Some(phase @ 1..=8) = forecast.moon_phase {
            hichain::tlv(&mut item, 0x1e, &[phase]);
        }
        hichain::tlv(&mut days, 0x91, &item);
    }
    let mut payload = Vec::new();
    if !hours.is_empty() {
        hichain::tlv(&mut payload, 0x81, &hours);
    }
    if !days.is_empty() {
        hichain::tlv(&mut payload, 0x90, &days);
    }
    Ok(payload)
}

async fn send_weather_on_channel(
    channel: &mut Channel,
    key: &[u8],
    weather: &weather::Observation,
    updated_at: Option<i64>,
) -> Result<()> {
    let commands = supported_commands(
        channel,
        key,
        SVC_WEATHER,
        &[0x02, 0x05, 0x06, 0x08, 0x09, 0x0a, 0x0b],
    )
    .await;
    // Huawei Health enables weather push (0F/09 = 3) unconditionally on connect.
    let _ = exchange_weather(channel, key, 0x09, &[1, 1, 3]).await;
    if commands.contains(&0x05) {
        let _ = exchange_weather(channel, key, 0x05, &[1, 1, 0]).await;
    }
    let reply = exchange_weather(channel, key, 0x02, &[1, 0]).await?;
    let basic = find_tlv(&fitness::fields(&reply)?, 0x01)
        .and_then(be_uint)
        .context(tr!(
            "Band did not report supported weather fields.",
            "Bileklik kullanılabilir hava durumu alanlarını bildirmedi."
        ))?;
    let extended = if commands.contains(&0x06) {
        let reply = exchange_weather(channel, key, 0x06, &[1, 0]).await?;
        find_tlv(&fitness::fields(&reply)?, 0x01)
            .and_then(be_uint)
            .unwrap_or(0)
    } else {
        0
    };
    let sun_moon_bitmap = if commands.contains(&0x0a) {
        exchange_weather(channel, key, 0x0a, &[1, 0])
            .await
            .ok()
            .and_then(|reply| {
                fitness::fields(&reply)
                    .ok()
                    .and_then(|fields| find_tlv(&fields, 0x01).and_then(be_uint))
            })
            .unwrap_or(0)
    } else {
        0
    };
    let sun_rise_set = sun_moon_bitmap & 0x01 != 0;
    let moon_phase = sun_moon_bitmap & 0x02 != 0;
    let expand = exchange_decrypted(channel, key, 1, 0x37, &[1, 0])
        .await
        .ok();
    let uv_supported = expand
        .as_deref()
        .is_some_and(|reply| extended_capability(reply, 0x2f));
    let extended_hourly = expand
        .as_deref()
        .is_some_and(|reply| extended_capability(reply, 0xc0));
    let payload = weather_payload(weather, basic, extended, uv_supported, updated_at)?;
    ensure!(
        !payload.is_empty(),
        tr!(
            "No supported weather fields on the band.",
            "Bileklik gönderilebilecek hava durumu alanı bildirmedi."
        )
    );
    let reply = exchange_weather(channel, key, 0x01, &payload).await?;
    if let Some(code) = find_tlv(&fitness::fields(&reply)?, 0x7f).and_then(be_uint) {
        ensure!(
            code == 0x0001_86a0,
            tr_format!(
                "Band rejected weather (0x{code:08X}).",
                "Bileklik hava durumunu reddetti (0x{code:08X})."
            )
        );
    }
    // Match iPhone's verified sequence: send 18/07 coordinates fire-and-forget right after 0F/01
    // so Band 10 updates moon illumination % and lunar cycle day.
    if let (Some(lat), Some(lon)) = (weather.latitude, weather.longitude)
        && lat.is_finite()
        && lon.is_finite()
        && (-90.0..=90.0).contains(&lat)
        && (-180.0..=180.0).contains(&lon)
    {
        channel.gps_coords = Some((lat, lon));
        if channel.gps_location_supported
            && let Ok(now) = u32::try_from(chrono::Utc::now().timestamp())
            && let Ok(packet) = encrypted_packet(
                key,
                SVC_GPS,
                GPS_CMD_LOCATION,
                &gps_location_payload(now, lat, lon),
            )
        {
            let _ = channel.send(packet).await;
        }
    }
    if !weather.hourly.is_empty() || !weather.daily.is_empty() {
        ensure!(
            commands.contains(&0x08),
            tr!(
                "Band does not advertise hourly and daily forecast support.",
                "Bileklik saatlik ve günlük tahmin komutunu bildirmedi."
            )
        );
        let forecast = weather_forecast_payload(
            weather,
            basic,
            extended,
            sun_rise_set,
            moon_phase,
            extended_hourly,
        )?;
        let reply = exchange_weather(channel, key, 0x08, &forecast)
            .await
            .context(tr!(
                "Band did not respond to hourly and daily forecasts.",
                "Bileklik saatlik ve günlük tahmin paketine yanıt vermedi."
            ))?;
        if let Some(code) = find_tlv(&fitness::fields(&reply)?, 0x7f).and_then(be_uint) {
            ensure!(
                code == 0x0001_86a0,
                tr_format!(
                    "Band rejected the forecast (0x{code:08X}).",
                    "Bileklik hava tahminini reddetti (0x{code:08X})."
                )
            );
        }
    }
    if commands.contains(&0x0b) {
        let tides = weather_tide_payload(&weather.location, &weather.tides);
        let _ = exchange_weather(channel, key, 0x0b, &tides).await;
    }
    Ok(())
}

async fn exchange_weather(
    channel: &mut Channel,
    key: &[u8],
    command: u8,
    payload: &[u8],
) -> Result<Zeroizing<Vec<u8>>> {
    channel
        .send(encrypted_packet(key, SVC_WEATHER, command, payload)?)
        .await?;
    timeout(Duration::from_secs(10), async {
        while let Some(frame) = channel.stream.next().await {
            let Some(&[0, SVC_WEATHER, received]) = frame.get(3..6) else {
                let _ = channel.handle_event(&frame).await;
                continue;
            };
            if received != command && received != 0x04 {
                continue;
            }
            if received == command && is_session_rejected_frame(&frame, SVC_WEATHER, command) {
                return Err(SessionRejected.into());
            }
            let plain = decrypt_service_frame(key, &frame, SVC_WEATHER, received)?
                .unwrap_or_else(|| Zeroizing::new(frame[6..frame.len() - 2].to_vec()));
            if received == command {
                return Ok(plain);
            }
            match parse_weather_event(&plain)? {
                WeatherEvent::Refresh => {
                    WEATHER_REQUEST.store(true, Ordering::Relaxed);
                    channel
                        .send(encrypted_packet(
                            key,
                            SVC_WEATHER,
                            0x04,
                            &weather_ok_payload(),
                        )?)
                        .await?;
                }
                WeatherEvent::Acknowledge => {
                    channel
                        .send(encrypted_packet(
                            key,
                            SVC_WEATHER,
                            0x04,
                            &weather_ok_payload(),
                        )?)
                        .await?;
                }
                WeatherEvent::Ignore => {}
            }
        }
        anyhow::bail!(tr!(
            "Band connection closed.",
            "Bileklik bağlantısı kapandı."
        ))
    })
    .await
    .context(tr!(
        "Band did not respond to the weather command.",
        "Bileklik hava durumu komutuna yanıt vermedi."
    ))?
}

async fn download_all(
    channel: &mut Channel,
    key: &[u8],
    end: u32,
    source: &str,
    report: &SyncReportSlot,
) {
    for (kind, name) in [
        (SyncKind::Activity, tr!("Activity", "Aktivite")),
        (SyncKind::Sleep, tr!("Sleep", "Uyku")),
        (SyncKind::TruSleep, "TruSleep"),
        (SyncKind::Stress, tr!("Stress", "Stres")),
        (SyncKind::Workouts, tr!("Workouts", "Antrenmanlar")),
    ] {
        let window = SyncWindow {
            kind,
            start: end.saturating_sub(kind.hours() * 3600),
            end,
            source: source.to_owned(),
        };
        let group = download_window(channel, key, &window).await;
        let mut slot = report.lock().unwrap();
        let result = slot.as_mut().expect("active sync report");
        match group {
            Ok(group) => result.records.extend(group),
            Err(err) => result.warnings.push(tr_format!(
                "Could not read {name}. {err:#}",
                "{name} okunamadı. {err:#}"
            )),
        }
    }
}

async fn download_window(
    channel: &mut Channel,
    key: &[u8],
    window: &SyncWindow,
) -> Result<Vec<Record>> {
    match window.kind {
        SyncKind::Activity | SyncKind::Sleep => download_health(channel, key, window).await,
        SyncKind::TruSleep => download_trusleep(channel, key, window).await,
        SyncKind::Stress => download_stress(channel, key, window).await,
        SyncKind::Emotions => download_emotions(channel, key, window).await,
        SyncKind::Workouts => download_workouts(channel, key, window).await,
    }
}

const SVC_P2P: u8 = 0x34;
const P2P_CMD: u8 = 0x01;
const P2P_FILESYNC: &str = "hw.watch.health.filesync";
const P2P_DICT_MODULE: &str = "hw.unitedevice.datadictionarysync";
const EMOTION_CONFIG_ID: u32 = 900_500_028;

fn emotion_config_payload(enabled: bool) -> Vec<u8> {
    let mut req = Vec::new();
    hichain::tlv(&mut req, 1, b"hw.health.emotion");
    hichain::tlv(&mut req, 2, b"hw.watch.health.emotion");
    let mut item = Vec::new();
    hichain::tlv(&mut item, 5, &EMOTION_CONFIG_ID.to_be_bytes());
    hichain::tlv(&mut item, 6, &[1]);
    hichain::tlv(&mut item, 7, &[1, 1, u8::from(enabled)]);
    let mut list = Vec::new();
    hichain::tlv(&mut list, 0x84, &item);
    hichain::tlv(&mut req, 0x83, &list);
    req
}

#[allow(clippy::too_many_arguments)]
fn p2p_command_payload(
    cmd: u8,
    seq: u16,
    src: &str,
    dst: &str,
    src_fp: Option<&str>,
    dst_fp: Option<&str>,
    data: Option<&[u8]>,
    code: Option<u32>,
) -> Vec<u8> {
    let mut req = Vec::new();
    hichain::tlv(&mut req, 0x01, &[cmd]);
    hichain::tlv(&mut req, 0x02, &seq.to_be_bytes());
    hichain::tlv(&mut req, 0x03, src.as_bytes());
    hichain::tlv(&mut req, 0x04, dst.as_bytes());
    if cmd == 2 {
        if let Some(fp) = src_fp {
            hichain::tlv(&mut req, 0x05, fp.as_bytes());
        }
        if let Some(fp) = dst_fp {
            hichain::tlv(&mut req, 0x06, fp.as_bytes());
        }
    }
    if let Some(bytes) = data
        && !bytes.is_empty()
    {
        hichain::tlv(&mut req, 0x07, bytes);
    }
    if cmd == 3
        && let Some(code) = code
    {
        hichain::tlv(&mut req, 0x08, &code.to_be_bytes());
    }
    req
}

struct P2pMessage {
    cmd: u8,
    seq: u16,
    src: String,
    dst: String,
    data: Vec<u8>,
    code: u32,
}

fn parse_p2p_response(plain: &[u8]) -> Result<P2pMessage> {
    let fields = fitness::fields(plain)?;
    let cmd = find_tlv(&fields, 0x01)
        .and_then(|v| v.first().copied())
        .context("Missing P2P cmd")?;
    let seq = find_tlv(&fields, 0x02)
        .and_then(be_uint)
        .and_then(|v| u16::try_from(v).ok())
        .context("Missing P2P seq")?;
    let src = find_tlv(&fields, 0x03)
        .map(|v| String::from_utf8_lossy(v).into_owned())
        .unwrap_or_default();
    let dst = find_tlv(&fields, 0x04)
        .map(|v| String::from_utf8_lossy(v).into_owned())
        .unwrap_or_default();
    let data = find_tlv(&fields, 0x07).unwrap_or_default().to_vec();
    let code = find_tlv(&fields, 0x08).and_then(be_uint).unwrap_or(0);
    Ok(P2pMessage {
        cmd,
        seq,
        src,
        dst,
        data,
        code,
    })
}

fn dict_class_bytes(class: u32) -> Vec<u8> {
    let bytes = class.to_be_bytes();
    let first = bytes.iter().position(|&b| b != 0).unwrap_or(3);
    bytes[first..].to_vec()
}

async fn recv_p2p(channel: &mut Channel, key: &[u8], wait: Duration) -> Result<Option<P2pMessage>> {
    let deadline = Instant::now() + wait;
    while Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let Ok(Some(frame)) = timeout(remaining, channel.stream.next()).await else {
            return Ok(None);
        };
        if frame.get(3..6) != Some(&[0, SVC_P2P, P2P_CMD]) {
            let _ = channel.handle_event(&frame).await;
            continue;
        }
        let plain = decrypt_service_frame(key, &frame, SVC_P2P, P2P_CMD)?
            .unwrap_or_else(|| Zeroizing::new(frame[6..frame.len().saturating_sub(2)].to_vec()));
        if let Ok(msg) = parse_p2p_response(&plain) {
            return Ok(Some(msg));
        }
    }
    Ok(None)
}

async fn download_emotions(
    channel: &mut Channel,
    key: &[u8],
    window: &SyncWindow,
) -> Result<Vec<Record>> {
    let mut seq = 1u16;
    let ping = p2p_command_payload(
        1,
        seq,
        "com.huawei.health",
        P2P_FILESYNC,
        None,
        None,
        None,
        None,
    );
    channel
        .send(encrypted_packet(key, SVC_P2P, P2P_CMD, &ping)?)
        .await?;
    let mut ping_ok = false;
    let ping_deadline = Instant::now() + Duration::from_secs(4);
    while Instant::now() < ping_deadline {
        let rem = ping_deadline.saturating_duration_since(Instant::now());
        let Some(msg) = recv_p2p(channel, key, rem).await? else {
            break;
        };
        if msg.seq == seq {
            ping_ok = (msg.code & 0xff) == 0xca;
            break;
        }
    }
    ensure!(
        ping_ok,
        tr!(
            "Emotion dictionary service is unavailable on this band.",
            "Bu bileklikte duygu durumu sözlük servisi yanıt vermedi."
        )
    );

    let mut all = Vec::new();
    let mut start_ms = u64::from(window.start) * 1000;
    let end_ms = u64::from(window.end) * 1000;
    for _ in 0..20 {
        seq = seq.wrapping_add(1).max(1);
        let mut tlv = Vec::new();
        hichain::tlv(&mut tlv, 0x01, &[1]);
        hichain::tlv(
            &mut tlv,
            0x02,
            &dict_class_bytes(fitness::DICT_CLASS_EMOTION),
        );
        hichain::tlv(&mut tlv, 0x05, &start_ms.to_be_bytes());
        hichain::tlv(&mut tlv, 0x06, &end_ms.to_be_bytes());
        hichain::tlv(&mut tlv, 0x0d, &[1]);
        let mut data = vec![1];
        data.extend_from_slice(&tlv);
        let req = p2p_command_payload(
            2,
            seq,
            P2P_DICT_MODULE,
            P2P_FILESYNC,
            Some("UniteDeviceManagement"),
            Some("SystemApp"),
            Some(&data),
            None,
        );
        channel
            .send(encrypted_packet(key, SVC_P2P, P2P_CMD, &req)?)
            .await?;
        let page_deadline = Instant::now() + Duration::from_secs(8);
        let mut got_page = None;
        while Instant::now() < page_deadline {
            let rem = page_deadline.saturating_duration_since(Instant::now());
            let Some(msg) = recv_p2p(channel, key, rem).await? else {
                break;
            };
            if msg.cmd == 3 {
                continue;
            }
            if msg.cmd == 2 && msg.src == P2P_FILESYNC {
                let ack = p2p_command_payload(
                    3,
                    msg.seq,
                    &msg.dst,
                    &msg.src,
                    None,
                    None,
                    None,
                    Some(0xcf),
                );
                let _ = channel
                    .send(encrypted_packet(key, SVC_P2P, P2P_CMD, &ack)?)
                    .await;
                if let Some(parsed) = fitness::emotion_records(&msg.data, &window.source)? {
                    got_page = Some(parsed);
                    break;
                }
            }
        }
        let Some((rows, newest_ms)) = got_page else {
            break;
        };
        if rows.is_empty() {
            break;
        }
        all.extend(rows);
        if newest_ms <= start_ms {
            break;
        }
        start_ms = newest_ms + 1000;
    }
    Ok(all)
}

async fn download_trusleep(
    channel: &mut Channel,
    key: &[u8],
    window: &SyncWindow,
) -> Result<Vec<Record>> {
    let sr_reply = channel
        .exchange(
            0x31,
            encrypted_packet(key, 1, 0x31, &[1, 0, 2, 0, 3, 0, 4, 0, 5, 0, 6, 0])?,
            8,
        )
        .await?;
    let sr_plain = decrypt_service_frame(key, &sr_reply, 1, 0x31)?
        .unwrap_or_else(|| Zeroizing::new(sr_reply[6..sr_reply.len() - 2].to_vec()));
    let sr_fields = fitness::fields(&sr_plain)?;
    let file_flags = find_tlv(&sr_fields, 0x02)
        .and_then(|v| v.first().copied())
        .unwrap_or(0);
    ensure!(
        file_flags & 0x02 != 0,
        tr!(
            "TruSleep file sync is unavailable on this band.",
            "Bu bileklikte TruSleep dosya eşitlemesi desteklenmiyor."
        )
    );
    let _ = channel
        .exchange(0x35, encrypted_packet(key, 1, 0x35, &[1, 1, 1])?, 8)
        .await?;
    let raw = download_file_2c(
        channel,
        key,
        "sequence_data",
        FILE_TYPE_SEQUENCE_DATA,
        window.start,
        window.end,
        DICT_SLEEP_DETAILS_CLASS,
    )
    .await?;
    fitness::trusleep_records(&raw, window.start, window.end, &window.source)
}

async fn download_stress(
    channel: &mut Channel,
    key: &[u8],
    window: &SyncWindow,
) -> Result<Vec<Record>> {
    let _ = channel
        .exchange(0x35, encrypted_packet(key, 1, 0x35, &[1, 1, 1])?, 8)
        .await?;
    let raw = download_file_2c(
        channel,
        key,
        "rrisqi_data.bin",
        FILE_TYPE_RRI,
        window.start,
        window.end,
        0,
    )
    .await?;
    fitness::stress_records(&raw, window.start, window.end, &window.source)
}

async fn download_workouts(
    channel: &mut Channel,
    key: &[u8],
    window: &SyncWindow,
) -> Result<Vec<Record>> {
    let mut inner = Vec::new();
    hichain::tlv(&mut inner, 0x03, &window.start.to_be_bytes());
    hichain::tlv(&mut inner, 0x04, &window.end.to_be_bytes());
    let mut query = Vec::new();
    hichain::tlv(&mut query, 0x81, &inner);
    let reply = channel
        .exchange(
            WORKOUT_CMD_COUNT,
            encrypted_packet(key, SVC_WORKOUT, WORKOUT_CMD_COUNT, &query)?,
            12,
        )
        .await?;
    let plain = decrypt_service_frame(key, &reply, SVC_WORKOUT, WORKOUT_CMD_COUNT)?
        .unwrap_or_else(|| Zeroizing::new(reply[6..reply.len() - 2].to_vec()));
    let numbers = fitness::workout_numbers(&plain)?;
    let mut records = Vec::new();
    for number in numbers {
        let mut num_tlv = Vec::new();
        hichain::tlv(&mut num_tlv, 0x02, &number.to_be_bytes());
        let mut req = Vec::new();
        hichain::tlv(&mut req, 0x81, &num_tlv);
        let reply = channel
            .exchange(
                WORKOUT_CMD_TOTALS,
                encrypted_packet(key, SVC_WORKOUT, WORKOUT_CMD_TOTALS, &req)?,
                12,
            )
            .await?;
        let plain = decrypt_service_frame(key, &reply, SVC_WORKOUT, WORKOUT_CMD_TOTALS)?
            .unwrap_or_else(|| Zeroizing::new(reply[6..reply.len() - 2].to_vec()));
        if let Some(rec) = fitness::workout_total_record(&plain, &window.source)? {
            records.push(rec);
        }
    }
    Ok(records)
}

async fn download_file_2c(
    channel: &mut Channel,
    key: &[u8],
    filename: &str,
    file_type: u8,
    start_ts: u32,
    end_ts: u32,
    dict_id: u32,
) -> Result<Vec<u8>> {
    let mut init_tlv = Vec::new();
    hichain::tlv(&mut init_tlv, 0x01, filename.as_bytes());
    hichain::tlv(&mut init_tlv, 0x02, &[file_type]);
    hichain::tlv(&mut init_tlv, 0x05, &start_ts.to_be_bytes());
    hichain::tlv(&mut init_tlv, 0x06, &end_ts.to_be_bytes());
    if dict_id != 0 && file_type == FILE_TYPE_SEQUENCE_DATA {
        hichain::tlv(&mut init_tlv, 0x0c, &dict_id.to_be_bytes());
    }
    let reply = channel
        .exchange(
            FILE_CMD_INIT,
            encrypted_packet(key, SVC_FILE_DOWNLOAD, FILE_CMD_INIT, &init_tlv)?,
            12,
        )
        .await?;
    let plain = decrypt_service_frame(key, &reply, SVC_FILE_DOWNLOAD, FILE_CMD_INIT)?
        .unwrap_or_else(|| Zeroizing::new(reply[6..reply.len() - 2].to_vec()));
    let init_fields = fitness::fields(&plain)?;
    let status = find_tlv(&init_fields, 0x7f).and_then(be_uint);
    if status == Some(0x0002_3281) {
        return Ok(Vec::new());
    }
    if let Some(code) = status
        && code != 0x0001_86a0
    {
        anyhow::bail!(tr_format!(
            "Band rejected file request (0x{code:08X}).",
            "Bileklik dosya isteğini reddetti (0x{code:08X})."
        ));
    }

    let (file_id, file_size) = if let (Some(id), Some(size)) = (
        find_tlv(&init_fields, 0x03).and_then(|v| v.first().copied()),
        find_tlv(&init_fields, 0x04).and_then(be_uint),
    ) {
        (id, size as usize)
    } else if status == Some(0x0001_86a0) {
        let incoming = channel
            .recv(SVC_FILE_DOWNLOAD, FILE_CMD_INCOMING_INIT, 30)
            .await?;
        let incoming_plain =
            decrypt_service_frame(key, &incoming, SVC_FILE_DOWNLOAD, FILE_CMD_INCOMING_INIT)?
                .unwrap_or_else(|| Zeroizing::new(incoming[6..incoming.len() - 2].to_vec()));
        let incoming_fields = fitness::fields(&incoming_plain)?;
        let resp_name = find_tlv(&incoming_fields, 0x01).unwrap_or(filename.as_bytes());
        let resp_type = find_tlv(&incoming_fields, 0x02)
            .and_then(|v| v.first().copied())
            .unwrap_or(file_type);
        let file_id = find_tlv(&incoming_fields, 0x03)
            .and_then(|v| v.first().copied())
            .context(tr!(
                "Missing file ID on incoming transfer.",
                "Gelen dosya başlatmada file_id eksik."
            ))?;
        let file_size = find_tlv(&incoming_fields, 0x04)
            .and_then(be_uint)
            .context(tr!(
                "Missing size on incoming transfer.",
                "Gelen dosya başlatmada boyut eksik."
            ))? as usize;

        let mut ack = Vec::new();
        hichain::tlv(&mut ack, 0x01, resp_name);
        hichain::tlv(&mut ack, 0x02, &[resp_type]);
        hichain::tlv(&mut ack, 0x03, &[file_id]);
        hichain::tlv(&mut ack, 0x04, &(file_size as u32).to_be_bytes());
        for tag in [0x08u8, 0x09, 0x0a, 0x0b] {
            if let Some(val) = find_tlv(&incoming_fields, tag) {
                hichain::tlv(&mut ack, tag, val);
            }
        }
        hichain::tlv(&mut ack, 0x0d, &[0]);
        channel
            .send(encrypted_packet(
                key,
                SVC_FILE_DOWNLOAD,
                FILE_CMD_INCOMING_INIT,
                &ack,
            )?)
            .await?;
        (file_id, file_size)
    } else {
        anyhow::bail!(tr!(
            "Missing metadata in file transfer response.",
            "Dosya başlatma yanıtında üstveri eksik."
        ));
    };

    if file_size == 0 {
        let mut complete = Vec::new();
        hichain::tlv(&mut complete, 0x01, &[file_id]);
        hichain::tlv(&mut complete, 0x02, &[1]);
        channel
            .send(encrypted_packet(
                key,
                SVC_FILE_DOWNLOAD,
                FILE_CMD_COMPLETE,
                &complete,
            )?)
            .await?;
        return Ok(Vec::new());
    }

    let mut info_req = Vec::new();
    hichain::tlv(&mut info_req, 0x01, &[file_id]);
    hichain::tlv(&mut info_req, 0x02, &[]);
    hichain::tlv(&mut info_req, 0x03, &[]);
    hichain::tlv(&mut info_req, 0x04, &[]);
    hichain::tlv(&mut info_req, 0x05, &[]);
    let info_reply = channel
        .exchange(
            FILE_CMD_INFO,
            encrypted_packet(key, SVC_FILE_DOWNLOAD, FILE_CMD_INFO, &info_req)?,
            12,
        )
        .await?;
    let info_plain = decrypt_service_frame(key, &info_reply, SVC_FILE_DOWNLOAD, FILE_CMD_INFO)?
        .unwrap_or_else(|| Zeroizing::new(info_reply[6..info_reply.len() - 2].to_vec()));
    let info_fields = fitness::fields(&info_plain)?;
    if let Some(code) = find_tlv(&info_fields, 0x7f).and_then(be_uint)
        && code != 0x0001_86a0
    {
        anyhow::bail!(tr_format!(
            "File information rejected (0x{code:08X}).",
            "Dosya bilgisi reddedildi (0x{code:08X})."
        ));
    }
    let timeout_s = u64::from(
        find_tlv(&info_fields, 0x02)
            .and_then(|v| v.first().copied())
            .unwrap_or(10)
            .max(8),
    );
    let max_block = find_tlv(&info_fields, 0x04)
        .and_then(be_uint)
        .unwrap_or(4096)
        .max(1) as usize;
    let no_encrypt = find_tlv(&info_fields, 0x05)
        .and_then(|v| v.first().copied())
        .unwrap_or(0)
        != 0;

    let mut out = vec![0u8; file_size];
    let mut offset = 0usize;
    while offset < file_size {
        let block_size = (file_size - offset).min(max_block);
        let mut req = Vec::new();
        hichain::tlv(&mut req, 0x01, &[file_id]);
        hichain::tlv(&mut req, 0x02, &(offset as u32).to_be_bytes());
        hichain::tlv(&mut req, 0x03, &(block_size as u32).to_be_bytes());
        if dict_id != 0
            && (file_id == FILE_TYPE_SEQUENCE_DATA || file_type == FILE_TYPE_SEQUENCE_DATA)
        {
            hichain::tlv(&mut req, 0x04, &dict_id.to_be_bytes());
        }
        let pkt = if no_encrypt {
            packet(SVC_FILE_DOWNLOAD, FILE_CMD_REQUEST_BLOCK, &req)
        } else {
            encrypted_packet(key, SVC_FILE_DOWNLOAD, FILE_CMD_REQUEST_BLOCK, &req)?
        };
        channel.send(pkt).await?;

        let mut received = 0usize;
        while received < block_size {
            let block_frame = channel
                .recv(SVC_FILE_DOWNLOAD, FILE_CMD_BLOCK, timeout_s)
                .await?;
            let block_plain =
                decrypt_service_frame(key, &block_frame, SVC_FILE_DOWNLOAD, FILE_CMD_BLOCK)?
                    .unwrap_or_else(|| {
                        Zeroizing::new(block_frame[6..block_frame.len() - 2].to_vec())
                    });
            ensure!(
                block_plain.len() >= 6,
                tr!("File block too short.", "Dosya bloğu çok kısa.")
            );
            if block_plain[0] != file_id {
                continue;
            }
            let pos = u32::from_be_bytes([
                block_plain[1],
                block_plain[2],
                block_plain[3],
                block_plain[4],
            ]) as usize;
            let chunk = &block_plain[6..];
            ensure!(
                pos < file_size,
                tr!(
                    "File block offset out of range.",
                    "Dosya bloğu konumu sınır dışında."
                )
            );
            let end = (pos + chunk.len()).min(file_size);
            let len = end - pos;
            out[pos..end].copy_from_slice(&chunk[..len]);
            received += len;
        }
        offset += block_size;
    }

    let mut complete = Vec::new();
    hichain::tlv(&mut complete, 0x01, &[file_id]);
    hichain::tlv(&mut complete, 0x02, &[1]);
    channel
        .send(encrypted_packet(
            key,
            SVC_FILE_DOWNLOAD,
            FILE_CMD_COMPLETE,
            &complete,
        )?)
        .await?;
    Ok(out)
}

async fn download_health(
    channel: &mut Channel,
    key: &[u8],
    window: &SyncWindow,
) -> Result<Vec<Record>> {
    let (count_command, data_command, label) = match window.kind {
        SyncKind::Activity => (0x0a, 0x0b, tr!("Activity", "Aktivite")),
        SyncKind::Sleep => (0x0c, 0x0d, tr!("Sleep", "Uyku")),
        SyncKind::TruSleep | SyncKind::Stress | SyncKind::Emotions | SyncKind::Workouts => {
            unreachable!("handled by dedicated sync function")
        }
    };
    let mut query = Vec::new();
    hichain::tlv(&mut query, 0x81, &[]);
    hichain::tlv(&mut query, 3, &window.start.to_be_bytes());
    hichain::tlv(&mut query, 4, &window.end.to_be_bytes());
    let reply = fitness_query(channel, key, count_command, &query)
        .await
        .with_context(|| {
            tr_format!(
                "Could not read record count for {label}.",
                "{label} kayıt sayısı okunamadı."
            )
        })?;
    let count = fitness::count(&reply)?;
    ensure!(
        count <= 144,
        tr_format!(
            "Band reported more packets than expected for {label}.",
            "Bileklik beklenenden fazla {label} paketi bildirdi."
        )
    );
    let mut records = Vec::new();
    for index in 0..count {
        let mut query = Vec::new();
        hichain::tlv(&mut query, 0x81, &[2, 2, (index >> 8) as u8, index as u8]);
        let reply = fitness_query(channel, key, data_command, &query)
            .await
            .with_context(|| {
                tr_format!(
                    "Could not read {label} packet {} of {count}.",
                    "{label} paketi {} / {count} okunamadı.",
                    index + 1
                )
            })?;
        match window.kind {
            SyncKind::Activity => records.extend(fitness::records(
                &reply,
                index,
                window.start,
                window.end,
                &window.source,
            )?),
            SyncKind::Sleep => records.extend(fitness::sleep_records(
                &reply,
                index,
                window.start,
                window.end,
                &window.source,
            )?),
            SyncKind::TruSleep | SyncKind::Stress | SyncKind::Emotions | SyncKind::Workouts => {
                unreachable!("handled by dedicated sync function")
            }
        }
    }
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn band_10_phone_info_preserves_field_order_and_skips_reserved_tag() -> Result<()> {
        let request = [
            2, 0, 4, 0, 8, 0, 0xf, 0, 0x10, 0, 0x11, 0, 0x13, 0, 0x14, 0, 0x15, 0, 0x16, 0,
        ];
        let reply = phone_reply(&request)?;
        let fields = fitness::fields(&reply)?;
        assert_eq!(
            fields.iter().map(|(tag, _)| *tag).collect::<Vec<_>>(),
            [2, 4, 8, 0x10, 0x11, 0x13, 0x14, 0x15, 0x16]
        );
        assert_eq!(
            find_tlv(&fields, 0x11).and_then(be_uint),
            Some(1_600_103_320)
        );
        Ok(())
    }

    #[test]
    fn phone_reply_never_echoes_identifiers_or_acknowledgements() -> Result<()> {
        assert!(phone_reply(&[0x7f, 4, 0, 1, 0x86, 0xa0])?.is_empty());
        assert_eq!(
            phone_reply(&[2, 1, 42, 4, 0, 0x16, 0, 0x55, 0])?,
            [2, 0, 4, 0, 0x16, 1, 0]
        );
        Ok(())
    }

    #[test]
    fn preserves_download_after_late_session_failure() -> Result<()> {
        let report = SyncAllResult {
            records: vec![Record {
                source: "test".into(),
                kind: "steps".into(),
                start: 1,
                end: 2,
                unit: "count".into(),
                value: "3".into(),
            }],
            ..Default::default()
        };
        let result = finish_sync(Some(report), Err(anyhow::anyhow!("timeout")))?;
        assert_eq!(result.records.len(), 1);
        assert_eq!(result.warnings.len(), 1);
        assert!(result.features.is_none());
        assert!(finish_sync(None, Err(anyhow::anyhow!("connection"))).is_err());
        Ok(())
    }

    #[test]
    fn locale_command_carries_language_and_measurement_units() -> Result<()> {
        let payload = language_payload("tr-TR", false);
        let fields = fitness::fields(&payload)?;
        assert_eq!(find_tlv(&fields, 1), Some(b"tr-TR".as_slice()));
        assert_eq!(find_tlv(&fields, 2), Some([0].as_slice()));
        let payload = language_payload("en-GB", true);
        assert_eq!(
            find_tlv(&fitness::fields(&payload)?, 2),
            Some([1].as_slice())
        );
        Ok(())
    }

    #[test]
    fn alarm_edit_preserves_other_alarms_and_round_trips_weekdays() -> Result<()> {
        let original = Alarm {
            index: 1,
            enabled: false,
            hour: 7,
            minute: 30,
            repeat: 0,
            name: "Alarm".into(),
        };
        let other = Alarm {
            index: 2,
            ..original.clone()
        };
        let mut alarms = vec![original.clone(), other.clone()];
        let edited = Alarm {
            hour: 6,
            minute: 15,
            repeat: 0x05,
            name: "Erken kalkış".into(),
            ..original.clone()
        };
        apply_alarm_change(
            &mut alarms,
            AlarmChange {
                original: Some(original.clone()),
                updated: Some(edited.clone()),
            },
        )?;
        let echoed = Alarm {
            repeat: edited.repeat | 0x80,
            ..edited.clone()
        };
        assert!(alarm_matches(&edited, &echoed));
        assert!(!alarm_matches(&edited, &original));
        assert_eq!(
            parse_alarms(&alarm_payload(&alarms))?,
            [edited.clone(), other.clone()]
        );
        assert!(
            apply_alarm_change(
                &mut alarms,
                AlarmChange {
                    original: Some(original.clone()),
                    updated: Some(original),
                }
            )
            .is_err()
        );
        assert_eq!(alarms, [edited.clone(), other.clone()]);
        apply_alarm_change(
            &mut alarms,
            AlarmChange {
                original: Some(edited),
                updated: None,
            },
        )?;
        assert_eq!(
            parse_alarms(&alarm_payload(&alarms))?,
            [Alarm { index: 1, ..other }]
        );
        Ok(())
    }

    #[test]
    fn heart_batch_keeps_only_signal_quality_beats() -> Result<()> {
        let mut beat_valid = Vec::new();
        hichain::tlv(&mut beat_valid, 0x04, &800u16.to_be_bytes());
        hichain::tlv(&mut beat_valid, 0x05, &[1]);

        let mut beat_zero_sqi = Vec::new();
        hichain::tlv(&mut beat_zero_sqi, 0x04, &600u16.to_be_bytes());
        hichain::tlv(&mut beat_zero_sqi, 0x05, &[0]);

        let mut beat_out_of_range = Vec::new();
        hichain::tlv(&mut beat_out_of_range, 0x04, &200u16.to_be_bytes());
        hichain::tlv(&mut beat_out_of_range, 0x05, &[1]);

        let mut beats = Vec::new();
        hichain::tlv(&mut beats, 0x83, &beat_valid);
        hichain::tlv(&mut beats, 0x83, &beat_zero_sqi);
        hichain::tlv(&mut beats, 0x83, &beat_out_of_range);

        let mut payload = Vec::new();
        hichain::tlv(&mut payload, 0x82, &beats);

        let batch = heart_batch(&payload)?;
        assert_eq!(batch.valid, vec![800]);
        assert_eq!(batch.dropped, 2);
        assert_eq!(batch.code, None);
        assert_eq!(heart_batch(&[])?.valid, Vec::<u16>::new());
        Ok(())
    }

    #[test]
    fn heart_batch_reports_band_error_code() -> Result<()> {
        let mut payload = Vec::new();
        hichain::tlv(&mut payload, 0x7f, &0x0001_86a9u32.to_be_bytes());
        let batch = heart_batch(&payload)?;
        assert_eq!(batch.code, Some(0x0001_86a9));
        assert!(batch.valid.is_empty());
        Ok(())
    }

    #[test]
    fn heart_rate_uses_median_and_ignores_outliers() {
        let intervals = [800, 800, 800, 800, 800, 800, 800, 800, 300, 1800];
        assert_eq!(heart_rate_from_intervals(&intervals), Some(75));
    }

    #[test]
    fn heart_rate_needs_enough_beats() {
        assert_eq!(heart_rate_from_intervals(&[800; 7]), None);
        assert_eq!(
            heart_rate_from_intervals(&[800, 800, 800, 800, 800, 800, 800, 300]),
            None
        );
    }

    #[test]
    fn heart_measurement_completes_after_enough_beats() {
        assert!(!heart_measurement_complete(&[800; 19]));
        assert!(!heart_measurement_complete(&[500; 20]));
        assert!(heart_measurement_complete(&[800; 20]));
    }

    #[test]
    fn session_rejected_frame_detects_cleartext_186a4_only() {
        let rejected = packet(1, 8, &[0x7f, 4, 0, 1, 0x86, 0xa4]);
        assert!(is_session_rejected_frame(&rejected, 1, 8));
        assert!(!is_session_rejected_frame(&rejected, 1, 5));

        let ok_code = packet(1, 8, &[0x7f, 4, 0, 1, 0x86, 0xa0]);
        assert!(!is_session_rejected_frame(&ok_code, 1, 8));

        let battery = packet(1, 8, &[1, 1, 85]);
        assert!(!is_session_rejected_frame(&battery, 1, 8));

        let encrypted = packet(1, 8, &[0x7d, 4, 1, 2, 3, 4, 0x7f, 4, 0, 1, 0x86, 0xa4]);
        assert!(!is_session_rejected_frame(&encrypted, 1, 8));
    }

    #[test]
    fn heart_fallback_preserves_band_error_code() {
        assert_eq!(
            heart_fallback_outcome(Some(0x0001_e84a), Some((72, 1_700_000_000))),
            HeartOutcome::Recorded {
                bpm: 72,
                at: 1_700_000_000,
                band_code: Some(0x0001_e84a),
            }
        );
        assert_eq!(
            heart_fallback_outcome(None, Some((72, 1_700_000_000))),
            HeartOutcome::Recorded {
                bpm: 72,
                at: 1_700_000_000,
                band_code: None,
            }
        );
        assert_eq!(
            heart_fallback_outcome(Some(0x0001_e84a), None),
            HeartOutcome::BandError { code: 0x0001_e84a }
        );
        assert_eq!(heart_fallback_outcome(None, None), HeartOutcome::NoSignal);
    }

    #[test]
    fn display_and_profile_payloads_match_protocol() {
        assert_eq!(
            step_goal_payload(10_000),
            vec![
                0x81, 0x0E, 0x82, 0x0C, 0x03, 0x01, 0x01, 0x04, 0x01, 0x00, 0x05, 0x04, 0x00, 0x00,
                0x27, 0x10
            ]
        );
        assert_eq!(
            date_format_payload(DateOrder::DayFirst, true),
            vec![0x81, 0x06, 0x02, 0x01, 0x03, 0x03, 0x01, 0x02]
        );
        assert_eq!(wear_location_payload(true), vec![1, 1, 1]);
        assert_eq!(wear_location_payload(false), vec![1, 1, 0]);

        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 12).unwrap();
        let birth = chrono::NaiveDate::from_ymd_opt(1990, 5, 15).unwrap();
        let profile = UserProfile {
            height_cm: 180,
            weight_kg: 75,
            precision_weight: false,
            birth,
            gender: Gender::Male,
            step_goal: 10_000,
        };
        assert_eq!(
            user_info_payload(&profile, today),
            vec![
                1, 1, 0xB4, 2, 1, 0x4B, 3, 1, 0x24, 4, 4, 0x07, 0xC6, 0x05, 0x0F, 5, 1, 1, 6, 1,
                0x4C, 7, 1, 0x95
            ]
        );
        let precise = UserProfile {
            precision_weight: true,
            ..profile
        };
        let mut expected = user_info_payload(&profile, today);
        expected.extend_from_slice(&[0x0b, 4, 0, 0, 0x1d, 0x4c]);
        assert_eq!(user_info_payload(&precise, today), expected);
        let unknown = UserProfile {
            gender: Gender::Unknown,
            ..profile
        };
        assert_eq!(
            user_info_payload(&unknown, today),
            vec![
                1, 1, 0xB4, 2, 1, 0x4B, 3, 1, 0x24, 4, 4, 0x07, 0xC6, 0x05, 0x0F, 6, 1, 0x4C, 7, 1,
                0x95
            ]
        );
    }

    #[test]
    fn notification_encodes_title_and_body_as_separate_text_types() -> Result<()> {
        let payload = notification_payload(47, "Başlık", "Alt metin");
        let fields = fitness::fields(&payload)?;
        assert_eq!(find_tlv(&fields, 0x01), Some([0, 47].as_slice()));
        let text = fitness::fields(find_tlv(&fields, 0x84).context("Metin paketi eksik.")?)?;
        let items = fitness::fields(find_tlv(&text, 0x8c).context("Metin listesi eksik.")?)?;
        assert_eq!(items.len(), 2);
        for ((tag, item), (kind, expected)) in
            items.into_iter().zip([(3, "Başlık"), (1, "Alt metin")])
        {
            assert_eq!(tag, 0x8d);
            let item = fitness::fields(item)?;
            assert_eq!(find_tlv(&item, 0x0e), Some([kind].as_slice()));
            assert_eq!(find_tlv(&item, 0x0f), Some([2].as_slice()));
            assert_eq!(find_tlv(&item, 0x10), Some(expected.as_bytes()));
        }
        Ok(())
    }

    #[test]
    fn weather_uses_advertised_fields_and_signed_celsius() -> Result<()> {
        let weather: weather::Observation = serde_json::from_str(
            r#"{
            "location":"Deneme", "current_c":-2, "low_c":-4, "high_c":5,
            "condition":"snow", "observed_at":"2026-12-12T10:00:00+03:00"
        }"#,
        )?;
        let payload = weather_payload(&weather, 0x79, 0x05, false, None)?;
        let fields = fitness::fields(&payload)?;
        assert_eq!(find_tlv(&fields, 0x09), Some([254].as_slice()));
        assert_eq!(
            find_tlv(&fields, 0x85),
            Some([6, 1, 252, 7, 1, 5].as_slice())
        );
        assert_eq!(find_tlv(&fields, 0x81), Some([2, 1, 15].as_slice()));
        assert_eq!(find_tlv(&fields, 0x08), Some(b"Deneme".as_slice()));
        assert_eq!(find_tlv(&fields, 0x0a), Some([0].as_slice()));
        assert_eq!(
            find_tlv(&fields, 0x0c).and_then(be_uint),
            Some(weather.observed_at.timestamp() as u32)
        );
        assert_eq!(find_tlv(&fields, 0x0d), Some([0, 0, 0, 0].as_slice()));
        assert_eq!(
            weather_payload(&weather, 0x20, 0, false, None)?,
            [9, 1, 254]
        );
        let update = weather.observed_at.timestamp() + 10;
        let payload = weather_payload(&weather, 0x79, 0x05, false, Some(update))?;
        assert_eq!(
            find_tlv(&fitness::fields(&payload)?, 0x0c).and_then(be_uint),
            Some(update as u32)
        );
        let rich: weather::Observation = serde_json::from_str(
            r#"{
            "location":"Deneme", "current_c":18, "low_c":12, "high_c":22,
            "condition":"clear", "weather_code":65, "observed_at":"2026-12-12T10:00:00+03:00",
            "wind_kmh":20, "wind_deg":90, "pm25":14, "aqi":32, "uv_index":18
        }"#,
        )?;
        let rich_payload = weather_payload(&rich, 0xff, 0x0f, true, None)?;
        let rich_fields = fitness::fields(&rich_payload)?;
        let cond = fitness::fields(find_tlv(&rich_fields, 0x81).context("missing 0x81")?)?;
        assert_eq!(find_tlv(&cond, 0x02), Some([9].as_slice()));
        assert_eq!(find_tlv(&cond, 0x03).and_then(be_uint), Some(0x0204));
        assert_eq!(find_tlv(&rich_fields, 0x03), None);
        assert_eq!(find_tlv(&rich_fields, 0x04), None);
        assert_eq!(find_tlv(&rich_fields, 0x0b), None);
        assert_eq!(find_tlv(&rich_fields, 0x0f), Some([15].as_slice()));
        // Verify basic & 1 gates tag 02 with global fallback when extended == 0,
        // and daily [low, high] clamps around current_c.
        let clamped: weather::Observation = serde_json::from_str(
            r#"{
            "location":"Deneme", "current_c":12, "low_c":15, "high_c":10,
            "condition":"rain", "weather_code":65, "observed_at":"2026-12-12T10:00:00+03:00"
        }"#,
        )?;
        let clamped_payload = weather_payload(&clamped, 0x39, 0x00, false, None)?;
        let clamped_fields = fitness::fields(&clamped_payload)?;
        let clamped_cond =
            fitness::fields(find_tlv(&clamped_fields, 0x81).context("missing 0x81")?)?;
        assert_eq!(find_tlv(&clamped_cond, 0x02), Some([8].as_slice()));
        assert_eq!(
            find_tlv(&clamped_fields, 0x85),
            Some([6, 1, 12, 7, 1, 12].as_slice())
        );
        Ok(())
    }

    #[test]
    fn weather_tide_payload_orders_tides_before_station_and_clips_utf8() -> Result<()> {
        assert_eq!(weather_tide_payload("Inland", &[]), [0x81, 0x00]);
        let turns = vec![
            weather::TideTurn {
                timestamp: 7200,
                high: true,
                height_cm: 200,
            },
            weather::TideTurn {
                timestamp: 21600,
                high: false,
                height_cm: -100,
            },
        ];
        let payload = weather_tide_payload("Brighton", &turns);
        let outer = fitness::fields(&payload)?;
        let group = fitness::fields(find_tlv(&outer, 0x81).context("missing 0x81")?)?;
        let station_children = fitness::fields(find_tlv(&group, 0x82).context("missing 0x82")?)?;
        // CRITICAL: 0x84 (tides) MUST precede 0x03 (station name).
        let tags: Vec<u8> = station_children.iter().map(|(tag, _)| *tag).collect();
        assert_eq!(tags, [0x84, 0x03]);
        assert_eq!(
            find_tlv(&station_children, 0x03),
            Some(b"Brighton".as_slice())
        );
        let entries = fitness::fields(find_tlv(&station_children, 0x84).context("missing 0x84")?)?;
        assert_eq!(entries.len(), 2);
        let first = fitness::fields(entries[0].1)?;
        let second = fitness::fields(entries[1].1)?;
        assert_eq!(find_tlv(&first, 0x06).and_then(be_uint), Some(7200));
        assert_eq!(find_tlv(&first, 0x07), Some([2].as_slice()));
        assert_eq!(find_tlv(&first, 0x08), Some([0x00, 0xC8].as_slice()));
        assert_eq!(find_tlv(&second, 0x06).and_then(be_uint), Some(21600));
        assert_eq!(find_tlv(&second, 0x07), Some([1].as_slice()));
        assert_eq!(find_tlv(&second, 0x08), Some([0xFF, 0x9C].as_slice()));

        // Multi-byte UTF-8 station name clips cleanly at <= 60 bytes on char boundary.
        let long_name = "ğ".repeat(40);
        let clipped = weather_tide_payload(&long_name, &turns);
        let c_outer = fitness::fields(&clipped)?;
        let c_group = fitness::fields(find_tlv(&c_outer, 0x81).context("missing 0x81")?)?;
        let c_station = fitness::fields(find_tlv(&c_group, 0x82).context("missing 0x82")?)?;
        let name_bytes = find_tlv(&c_station, 0x03).context("missing 0x03")?;
        assert_eq!(name_bytes.len(), 60);
        assert!(std::str::from_utf8(name_bytes).is_ok());
        Ok(())
    }

    #[test]
    fn gps_payloads_and_weather_events_match_verified_protocol() -> Result<()> {
        assert_eq!(
            gps_config_payload(),
            [1, 8, 1, 1, 1, 1, 1, 1, 1, 1, 2, 1, 1]
        );
        let loc = gps_location_payload(1_797_480_000, 48.65, -2.02);
        let fields = fitness::fields(&loc)?;
        assert_eq!(
            find_tlv(&fields, 0x01).and_then(be_uint),
            Some(1_797_480_000)
        );
        let lat_bytes: [u8; 8] = find_tlv(&fields, 0x02).context("missing lat")?.try_into()?;
        let lon_bytes: [u8; 8] = find_tlv(&fields, 0x03).context("missing lon")?.try_into()?;
        assert!((f64::from_le_bytes(lat_bytes) - 48.65).abs() < 1e-9);
        assert!((f64::from_le_bytes(lon_bytes) - (-2.02)).abs() < 1e-9);

        let mut req_code = Vec::new();
        hichain::tlv(&mut req_code, 0x7f, &0x0001_86aau32.to_be_bytes());
        assert_eq!(parse_weather_event(&req_code)?, WeatherEvent::Refresh);
        assert_eq!(parse_weather_event(&[1, 1, 1])?, WeatherEvent::Refresh);
        assert_eq!(parse_weather_event(&[1, 1, 2])?, WeatherEvent::Refresh);
        assert_eq!(
            parse_weather_event(&weather_ok_payload())?,
            WeatherEvent::Ignore
        );
        assert_eq!(parse_weather_event(&[])?, WeatherEvent::Acknowledge);
        Ok(())
    }

    #[test]
    fn stress_config_payload_encodes_enable_seed_and_disable_flag() -> Result<()> {
        let disable = stress_config_payload(false, 1_700_000_000);
        assert_eq!(disable, [0x01, 0x01, 0x02]);

        let enable = stress_config_payload(true, 1_700_000_000);
        let fields = fitness::fields(&enable)?;
        assert_eq!(find_tlv(&fields, 0x01), Some([0x01].as_slice()));
        assert_eq!(find_tlv(&fields, 0x02), Some([45].as_slice()));
        let raw_features = find_tlv(&fields, 0x03).context("missing 0x03")?;
        assert_eq!(raw_features.len(), 48);
        let features: Vec<f32> = raw_features
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&c| f32::from_be_bytes(c))
            .collect();
        assert!((0.0..=600.0).contains(&features[0]));
        assert!((0.0..=20.0).contains(&features[1]));
        assert!((0.0..=1000.0).contains(&features[2]));
        assert!((0.0..=100.0).contains(&features[3]));
        assert!((0.0..=200.0).contains(&features[4]));
        assert!((800.0..=1000.0).contains(&features[5]));
        assert!((0.0..=2.0).contains(&features[6]));
        assert_eq!(features[10], 0.0);
        assert_eq!(features[11], 0.0);
        // Verify TruRelax mode-0 score stays above the 15 floor at resting/sleep HR (53-60 bpm).
        let base_s0 = (45.0_f64 - 1.0) * 7.0 / 98.0;
        for resting_rr in [1000.0_f64, 1034.5, 1132.1] {
            let s0 = (base_s0 + ((resting_rr - f64::from(features[5])) / 130.6149) * -0.8153)
                .clamp(0.0, 7.0);
            let score = (s0 * 98.0 / 7.0 + 1.0).round();
            assert!(
                score > 15.0,
                "resting RR {resting_rr} ms would clamp to 15 (raw={score})"
            );
        }
        assert_eq!(
            find_tlv(&fields, 0x04).and_then(be_uint),
            Some(1_700_000_000)
        );
        Ok(())
    }

    #[test]
    fn stress_from_intervals_computes_score_and_filters_outliers() {
        let relaxed: Vec<u16> = (0..40)
            .map(|i| if i % 2 == 0 { 820 } else { 880 })
            .collect();
        let (relaxed_score, relaxed_bpm, relaxed_rmssd, relaxed_features) =
            stress_from_intervals(&relaxed).expect("valid relaxed series");
        assert!((1..=35).contains(&relaxed_score));
        assert!((65..=76).contains(&relaxed_bpm));
        assert!(relaxed_rmssd >= 50);
        assert!((relaxed_features[5] - 850.0).abs() < 0.01);
        assert!((0.0..=600.0).contains(&relaxed_features[0]));
        assert!((0.0..=20.0).contains(&relaxed_features[1]));

        let stressed: Vec<u16> = (0..40)
            .map(|i| if i % 2 == 0 { 660 } else { 668 })
            .collect();
        let (stressed_score, _, stressed_rmssd, stressed_features) =
            stress_from_intervals(&stressed).expect("valid stressed series");
        assert!(stressed_score > relaxed_score + 20);
        assert!(stressed_rmssd <= 12);
        assert!((stressed_features[5] - 664.0).abs() < 0.01);

        assert!(stress_from_intervals(&[800; 10]).is_none());
    }

    #[test]
    fn heart_rate_zones_payload_validates_and_encodes_tlvs() -> Result<()> {
        let config = HeartRateZonesConfig::default();
        let payload = heart_rate_zones_payload(&config, true)?;
        let outer = fitness::fields(&payload)?;
        let inner = fitness::fields(find_tlv(&outer, 0x81).context("missing 0x81")?)?;
        assert_eq!(find_tlv(&inner, 0x08), Some([1].as_slice()));
        assert_eq!(find_tlv(&inner, 0x09), Some([180].as_slice()));
        assert_eq!(find_tlv(&inner, 0x02), Some([95].as_slice()));
        assert_eq!(find_tlv(&inner, 0x06), Some([171].as_slice()));
        assert_eq!(find_tlv(&inner, 0x07), Some([190].as_slice()));
        assert_eq!(find_tlv(&inner, 0x0a), Some([0].as_slice()));
        assert_eq!(find_tlv(&inner, 0x0c), Some([60].as_slice()));
        assert_eq!(find_tlv(&inner, 0x0d), Some([137].as_slice()));
        assert_eq!(find_tlv(&inner, 0x11), Some([184].as_slice()));

        let age30 = HeartRateZonesConfig::for_age(30);
        assert_eq!(age30.max_hr, 190);
        assert_eq!(age30.zone1, 95);
        assert_eq!(age30.zone5, 171);

        let p2p = heart_rate_zones_p2p_payload(&age30, 1)?;
        let p2p_fields = fitness::fields(&p2p)?;
        assert_eq!(find_tlv(&p2p_fields, 0x01), Some([2].as_slice()));
        assert_eq!(find_tlv(&p2p_fields, 0x02), Some([0, 1].as_slice()));
        assert_eq!(
            find_tlv(&p2p_fields, 0x03),
            Some(b"hw.unitedevice.track".as_slice())
        );
        assert_eq!(
            find_tlv(&p2p_fields, 0x04),
            Some(b"hw.watch.health.p2p".as_slice())
        );
        assert_eq!(
            find_tlv(&p2p_fields, 0x05),
            Some(b"UniteDeviceManagement".as_slice())
        );
        assert_eq!(find_tlv(&p2p_fields, 0x06), Some(b"SystemApp".as_slice()));
        let track_data = find_tlv(&p2p_fields, 0x07).context("missing P2P data")?;
        assert!(track_data.len() > P2P_TRACK_HEADER_LEN);
        assert_eq!(&track_data[0..4], &2u32.to_le_bytes());
        assert_eq!(&track_data[4..8], &1u32.to_le_bytes());
        assert_eq!(&track_data[8..12], &(track_data.len() as u32).to_le_bytes());
        let zones_tlv = fitness::fields(&track_data[P2P_TRACK_HEADER_LEN..])?;
        assert_eq!(find_tlv(&zones_tlv, 0x02), Some([95].as_slice()));
        assert_eq!(find_tlv(&zones_tlv, 0x07), Some([190].as_slice()));
        assert_eq!(find_tlv(&zones_tlv, 0x0c), Some([60].as_slice()));
        assert_eq!(find_tlv(&zones_tlv, 0x1a), Some([184].as_slice())); // sitting max - 6
        assert_eq!(find_tlv(&zones_tlv, 0x29), Some([180].as_slice())); // swimming max - 10
        assert_eq!(find_tlv(&zones_tlv, 0x38), Some([185].as_slice())); // other max - 5
        assert!(find_tlv(&zones_tlv, 0x3f).is_some()); // LTHR threshold

        let invalid = HeartRateZonesConfig {
            zone3: 160,
            zone4: 150,
            ..config
        };
        assert!(heart_rate_zones_payload(&invalid, false).is_err());
        assert!(heart_rate_zones_p2p_payload(&invalid, 1).is_err());
        Ok(())
    }

    #[test]
    fn emotion_config_and_p2p_payloads_match_protocol() -> Result<()> {
        let cfg = emotion_config_payload(true);
        let fields = fitness::fields(&cfg)?;
        assert_eq!(find_tlv(&fields, 1), Some(b"hw.health.emotion".as_slice()));
        assert_eq!(
            find_tlv(&fields, 2),
            Some(b"hw.watch.health.emotion".as_slice())
        );
        let list = fitness::fields(find_tlv(&fields, 0x83).context("missing 0x83")?)?;
        let item = fitness::fields(find_tlv(&list, 0x84).context("missing 0x84")?)?;
        assert_eq!(
            find_tlv(&item, 5).and_then(be_uint),
            Some(EMOTION_CONFIG_ID)
        );
        assert_eq!(find_tlv(&item, 6), Some([1].as_slice()));
        assert_eq!(find_tlv(&item, 7), Some([1, 1, 1].as_slice()));

        let ping = p2p_command_payload(
            1,
            7,
            "com.huawei.health",
            P2P_FILESYNC,
            None,
            None,
            None,
            None,
        );
        let parsed = parse_p2p_response(&ping)?;
        assert_eq!((parsed.cmd, parsed.seq), (1, 7));
        assert_eq!(parsed.src, "com.huawei.health");
        assert_eq!(parsed.dst, P2P_FILESYNC);
        assert_eq!(
            dict_class_bytes(fitness::DICT_CLASS_EMOTION),
            [0x07, 0xa1, 0x3f]
        );
        Ok(())
    }

    #[test]
    fn weather_forecast_encodes_hourly_and_daily_entries_separately() -> Result<()> {
        let weather: weather::Observation = serde_json::from_str(
            r#"{
            "location":"Deneme", "current_c":2, "condition":"snow",
            "observed_at":"2026-12-12T10:00:00+03:00",
            "hourly":[{"timestamp":1760000400,"temperature_c":-2,"condition":"snow","precip_pct":45,"uv_index":3}],
            "daily":[{"timestamp":1760083200,"low_c":-4,"high_c":5,"condition":"cloudy","sunrise":1760068800,"sunset":1760108400,"moonrise":1760050000,"moonset":1760090000,"moon_phase":5}]
        }"#,
        )?;
        let payload = weather_forecast_payload(&weather, 0x28, 0x04, true, true, true)?;
        let fields = fitness::fields(&payload)?;
        let hours = fitness::fields(find_tlv(&fields, 0x81).context("Saat listesi eksik.")?)?;
        let hour = fitness::fields(find_tlv(&hours, 0x82).context("Saat tahmini eksik.")?)?;
        assert_eq!(find_tlv(&hour, 0x03).and_then(be_uint), Some(1760000400));
        assert_eq!(find_tlv(&hour, 0x04), Some([0x0f].as_slice()));
        assert_eq!(find_tlv(&hour, 0x05), Some([254].as_slice()));
        assert_eq!(find_tlv(&hour, 0x06), Some([45].as_slice()));
        assert_eq!(find_tlv(&hour, 0x07), Some([3].as_slice()));
        let days = fitness::fields(find_tlv(&fields, 0x90).context("Gün listesi eksik.")?)?;
        let day = fitness::fields(find_tlv(&days, 0x91).context("Gün tahmini eksik.")?)?;
        assert_eq!(find_tlv(&day, 0x12).and_then(be_uint), Some(1760083200));
        assert_eq!(find_tlv(&day, 0x13), Some([0x02].as_slice()));
        assert_eq!(find_tlv(&day, 0x14), Some([5].as_slice()));
        assert_eq!(find_tlv(&day, 0x15), Some([252].as_slice()));
        assert_eq!(find_tlv(&day, 0x16).and_then(be_uint), Some(1760068800));
        assert_eq!(find_tlv(&day, 0x17).and_then(be_uint), Some(1760108400));
        // Sun/moon timestamps are aligned to exact minutes (docs/weather-protocol.md).
        assert_eq!(find_tlv(&day, 0x1a).and_then(be_uint), Some(1760049960));
        assert_eq!(find_tlv(&day, 0x1b).and_then(be_uint), Some(1760089980));
        assert_eq!(find_tlv(&day, 0x1e), Some([5].as_slice()));
        Ok(())
    }

    #[test]
    fn music_survives_screen_exit_and_limits_retries() -> Result<()> {
        let key = [42; 32];
        let reply = encrypted_packet(
            &key,
            MUSIC_SERVICE,
            MUSIC_INFO,
            &[0x7f, 4, 0, 1, 0x86, 0xa4],
        )?;
        assert_eq!(
            parse_music_message(&key, &reply)?,
            Some(MusicMessage::InfoDeferred)
        );
        let now = Instant::now();
        let mut delivery = MusicDelivery {
            pending: Some(now),
            ..Default::default()
        };
        delivery.screen_closed();
        assert!(!delivery.ready(now + Duration::from_secs(100), true));
        delivery.screen_open(now);
        assert!(!delivery.ready(now, true));
        assert!(delivery.ready(now + Duration::from_secs(1), false));
        for seconds in [1, 2] {
            delivery.defer(now);
            assert!(!delivery.ready(now, true));
            assert!(delivery.ready(now + Duration::from_secs(seconds), false));
        }
        delivery.defer(now);
        assert!(!delivery.ready(now + Duration::from_secs(60), true));
        delivery.screen_open(now);
        assert!(delivery.ready(now + Duration::from_secs(1), false));
        Ok(())
    }

    #[test]
    fn distinguishes_music_status_requests_from_metadata_replies_and_controls() -> Result<()> {
        let key = [0x42; 32];
        let status_request = packet(MUSIC_SERVICE, MUSIC_STATUS, &[]);
        let mut success = Vec::new();
        hichain::tlv(&mut success, 0x7f, &MUSIC_SUCCESS.to_be_bytes());
        let info_reply = encrypted_packet(&key, MUSIC_SERVICE, MUSIC_INFO, &success)?;
        let control = packet(MUSIC_SERVICE, MUSIC_CONTROL, &[1, 2, 0, 4, 2, 1, 12]);
        assert_eq!(
            parse_music_message(&key, &status_request)?,
            Some(MusicMessage::StatusRequest)
        );
        assert_eq!(
            parse_music_message(&key, &info_reply)?,
            Some(MusicMessage::InfoAccepted)
        );
        assert_eq!(
            parse_music_message(&key, &control)?,
            Some(MusicMessage::Control {
                button: Some(4),
                volume: Some(12)
            })
        );
        assert_eq!(
            parse_music_message(&key, &packet(MUSIC_SERVICE, MUSIC_CONTROL, &[1, 1, 100]))?,
            Some(MusicMessage::ScreenClosed)
        );
        assert!(parse_music_message(&key, &packet(MUSIC_SERVICE, MUSIC_INFO, &[])).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "requires a Band 10 with a saved HiChain key"]
    fn paired_band_music_info() -> Result<()> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(async {
                let mut paired = discover().await?.into_iter().filter(|band| band.paired);
                let band = paired.next().context("Eşleşmiş Band 10 görünmüyor.")?;
                ensure!(
                    paired.next().is_none(),
                    "Birden fazla eşleşmiş Band 10 bulundu."
                );
                let music = MusicInfo {
                    player: None,
                    artist: "Deneme".into(),
                    title: "Müzik testi".into(),
                    state: PlaybackState::Playing,
                    volume: 8,
                };
                status_with_task(
                    band,
                    false,
                    SessionTask::MusicSession(music, MusicSessionEnd::FirstAcknowledgement),
                )
                .await?;
                Ok(())
            })
    }

    #[test]
    fn parses_alarms_and_watchfaces_tlvs() -> Result<()> {
        let mut alarm_item = Vec::new();
        hichain::tlv(&mut alarm_item, 0x03, &[1]);
        hichain::tlv(&mut alarm_item, 0x04, &[1]);
        hichain::tlv(&mut alarm_item, 0x05, &((7u16 << 8) | 30).to_be_bytes());
        hichain::tlv(&mut alarm_item, 0x06, &[0x1f]);
        hichain::tlv(&mut alarm_item, 0x07, b"Sabah");
        let mut alarm_container = Vec::new();
        hichain::tlv(&mut alarm_container, 0x82, &alarm_item);
        let mut alarm_pkt = Vec::new();
        hichain::tlv(&mut alarm_pkt, 0x81, &alarm_container);
        let alarms = parse_alarms(&alarm_pkt)?;
        assert_eq!(alarms.len(), 1);
        assert_eq!(alarms[0].hour, 7);
        assert_eq!(alarms[0].minute, 30);
        assert!(alarms[0].enabled);
        assert_eq!(alarms[0].name, "Sabah");

        let mut wf_item = Vec::new();
        hichain::tlv(&mut wf_item, 0x03, b"face1");
        hichain::tlv(&mut wf_item, 0x04, b"1.0");
        hichain::tlv(&mut wf_item, 0x05, &[0x03]);
        let mut wf_container = Vec::new();
        hichain::tlv(&mut wf_container, 0x82, &wf_item);
        let mut wf_pkt = Vec::new();
        hichain::tlv(&mut wf_pkt, 0x81, &wf_container);
        let faces = parse_watchfaces(&wf_pkt)?;
        assert_eq!(faces.len(), 1);
        assert!(faces[0].current);
        assert!(faces[0].factory);
        Ok(())
    }

    #[test]
    #[ignore = "requires a Band 10 with a saved HiChain key"]
    fn paired_band_sync_all() -> Result<()> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(async {
                let mut paired = discover().await?.into_iter().filter(|band| band.paired);
                let band = paired.next().context("Eşleşmiş Band 10 görünmüyor.")?;
                ensure!(
                    paired.next().is_none(),
                    "Birden fazla eşleşmiş Band 10 bulundu."
                );
                let all = sync_all(band, None).await?;
                ensure!(all.warnings.is_empty(), "{}", all.warnings.join(" "));
                let features = all.features.context("Cihaz özellikleri eksik.")?;
                let db_dir = tempfile::tempdir()?;
                let mut db = crate::archive::open(&db_dir.path().join("all.sqlite"))?;
                crate::archive::save_activity(&mut db, &all.records)?;
                assert_eq!(crate::archive::save_activity(&mut db, &all.records)?, 0);
                println!(
                    "Toplam okunan kayıt: {} · Alarmlar: {} · Kadranlar: {} · Hava durumu desteği: {}",
                    all.records.len(),
                    features.alarms.len(),
                    features.watchfaces.len(),
                    features.measurement_support.weather,
                );
                Ok(())
            })
    }

    #[tokio::test(start_paused = true)]
    async fn find_window_includes_delayed_or_missing_ack() -> Result<()> {
        for ack_delay in [2, 10] {
            let start = Instant::now();
            within_find_window(&AtomicBool::new(false), async {
                tokio::time::sleep(Duration::from_secs(ack_delay)).await;
                std::future::pending().await
            })
            .await?;
            assert_eq!(start.elapsed(), Duration::from_secs(5));
        }
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn find_cancel_interrupts_pending_start_and_prevents_restart() -> Result<()> {
        let stop = AtomicBool::new(false);
        let start = Instant::now();
        within_find_window(&stop, async {
            tokio::time::sleep(Duration::from_millis(550)).await;
            stop.store(true, Ordering::Relaxed);
            std::future::pending().await
        })
        .await?;
        assert!(start.elapsed() <= Duration::from_millis(650));
        within_find_window(&stop, async {
            panic!("cancelled request restarted the alert")
        })
        .await
    }

    #[tokio::test(start_paused = true)]
    async fn find_disconnect_exits_window_immediately() {
        let start = Instant::now();
        let result = within_find_window(&AtomicBool::new(false), async {
            tokio::time::sleep(Duration::from_secs(1)).await;
            anyhow::bail!("disconnected")
        })
        .await;
        assert!(result.is_err());
        assert_eq!(start.elapsed(), Duration::from_secs(1));
    }

    #[test]
    fn find_device_checks_capabilities_actions_and_errors() -> Result<()> {
        let mut bits = vec![1, 11];
        bits.extend([0; 9]);
        bits.extend([0x80, 0x08]);
        assert!(supports_find_device(&bits));
        bits[12] = 0;
        assert!(!supports_find_device(&bits));
        assert!(!supports_find_device(&[]));
        for (start, action) in [(true, 2), (false, 1)] {
            let req = find_payload(start);
            let outer = fitness::fields(&req)?;
            let list = fitness::fields(find_tlv(&outer, 0x83).unwrap())?;
            let item = fitness::fields(find_tlv(&list, 0x84).unwrap())?;
            assert_eq!(find_tlv(&item, 5).and_then(be_uint), Some(FIND_ID));
            assert_eq!(find_tlv(&item, 6).and_then(be_uint), Some(action));
        }
        assert!(check_find_response(&[0x7f, 4, 0, 1, 0x86, 0xa0]).is_ok());
        assert!(check_find_response(&[0x7f, 4, 0, 1, 0x86, 0xa1]).is_err());
        assert!(check_find_response(&[]).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "runs a five-second find alert on a paired Band 10"]
    fn paired_band_find_device() -> Result<()> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(async {
                let mut paired = discover().await?.into_iter().filter(|band| band.paired);
                let band = paired.next().context("Eşleşmiş Band 10 görünmüyor.")?;
                ensure!(
                    paired.next().is_none(),
                    "Birden fazla eşleşmiş Band 10 bulundu."
                );
                ensure!(
                    read_device_features(band.clone())
                        .await?
                        .measurement_support
                        .find_device,
                    "Bileklik bulma desteklenmiyor."
                );
                find_device(band, Arc::new(AtomicBool::new(false))).await
            })
    }

    #[test]
    #[ignore = "sends a visible test notification to a paired Band 10"]
    fn paired_band_notification_body() -> Result<()> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(async {
                let mut paired = discover().await?.into_iter().filter(|band| band.paired);
                let band = paired.next().context("Eşleşmiş Band 10 görünmüyor.")?;
                ensure!(
                    paired.next().is_none(),
                    "Birden fazla eşleşmiş Band 10 bulundu."
                );
                send_notification(band, "Başlık".into(), "Alt metin".into()).await
            })
    }

    #[test]
    #[ignore = "sends current weather from an explicitly selected local configuration"]
    fn paired_band_weather() -> Result<()> {
        let directory = std::env::var_os("HUAWEI_WEATHER_TEST_DATA")
            .map(std::path::PathBuf::from)
            .context("Hava durumu ayar klasörünü HUAWEI_WEATHER_TEST_DATA ile belirt.")?;
        let (observation, warning) = weather::for_sync(&directory, None)?;
        ensure!(warning.is_none(), "{}", warning.unwrap_or_default());
        let observation = observation.context("Gönderilecek güncel hava durumu bulunamadı.")?;
        ensure!(
            !observation.hourly.is_empty() && !observation.daily.is_empty(),
            "Saatlik ve günlük tahmin verisi bulunamadı."
        );
        let (hourly, daily) = (observation.hourly.len(), observation.daily.len());
        let replacement = if let Some(query) = std::env::var_os("HUAWEI_WEATHER_TEST_CITY") {
            let query = query.to_str().context("Deneme şehri UTF-8 olmalı.")?;
            let city = weather::search(query)?
                .into_iter()
                .next()
                .context("Deneme şehri bulunamadı.")?;
            ensure!(
                city.name != observation.location,
                "Test için mevcut konumdan farklı bir şehir seç."
            );
            let directory = tempfile::tempdir()?;
            let (replacement, warning) = weather::for_sync(directory.path(), Some(city))?;
            ensure!(warning.is_none(), "{}", warning.unwrap_or_default());
            Some(replacement.context("Deneme şehri için tahmin alınamadı.")?)
        } else {
            None
        };
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(async {
                let mut paired = discover().await?.into_iter().filter(|band| band.paired);
                let band = paired.next().context("Eşleşmiş Band 10 görünmüyor.")?;
                ensure!(
                    paired.next().is_none(),
                    "Birden fazla eşleşmiş Band 10 bulundu."
                );
                let mut link = None;
                let mut send = async |forecast: &weather::Observation| -> Result<()> {
                    for delay in weather::CITY_SEND_DELAYS {
                        tokio::time::sleep(Duration::from_secs(delay)).await;
                        run_request(
                            &band,
                            false,
                            SessionTask::SendWeather(forecast.clone()),
                            &mut link,
                        )
                        .await?;
                    }
                    Ok(())
                };
                let city_result = if let Some(ref replacement) = replacement {
                    send(replacement).await
                } else {
                    Ok(())
                };
                let restore = send(&observation).await;
                connection::close(&mut link).await;
                restore.context("Seçili şehrin tahmini gönderilemedi.")?;
                city_result?;
                println!(
                    "Bileklik tahmin paketine yanıt verdi: {hourly} saatlik, {daily} günlük kayıt."
                );
                Ok(())
            })
    }

    #[test]
    #[ignore = "starts a one-shot heart measurement on a worn and paired Band 10"]
    fn paired_band_heart_rate_once() -> Result<()> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(async {
                let mut paired = discover().await?.into_iter().filter(|band| band.paired);
                let band = paired.next().context("Eşleşmiş Band 10 görünmüyor.")?;
                ensure!(
                    paired.next().is_none(),
                    "Birden fazla eşleşmiş Band 10 bulundu."
                );
                let progress = Arc::new(Mutex::new(HeartProgress::default()));
                let stop = Arc::new(AtomicBool::new(false));
                let mut link = None;
                let test = async {
                    let before = run_request(&band, false, SessionTask::Battery, &mut link).await?;
                    ensure!(before.battery.is_some(), "Initial battery read failed");
                    let active = link.as_mut().context("No authenticated session")?;
                    let slot = Arc::new(Mutex::new(None));
                    println!("Initial battery read OK. Waiting for initialization events.");
                    let _ = timeout(Duration::from_secs(8), async {
                        while let Some(frame) = active.channel.stream.next().await {
                            let _ = active.channel.handle_event(&frame).await;
                        }
                    })
                    .await;
                    println!("Starting measurement.");
                    let started = Instant::now();
                    let result = active
                        .execute(SessionTask::HeartRateOnce(
                            "Test Band".into(),
                            progress.clone(),
                            stop,
                            slot.clone(),
                        ))
                        .await;
                    let state = *progress.lock().unwrap();
                    println!(
                        "Elapsed: {} s, start status: {:X?}, data status: {:X?}, link up: {}",
                        started.elapsed().as_secs(),
                        state.ack_code,
                        state.data_code,
                        active.alive().await
                    );
                    let after = active.execute(SessionTask::Battery).await;
                    ensure!(after?.battery.is_some(), "Second battery read failed");
                    println!("Second battery read OK on original session.");
                    result?;
                    slot.lock().unwrap().take().context("No outcome")
                }
                .await;
                connection::close(&mut link).await;
                let outcome = test?;
                match outcome {
                    HeartOutcome::Measured { bpm, .. } => {
                        ensure!(
                            (30..=220).contains(&bpm),
                            "Ölçülen nabız geçerli aralık dışında."
                        );
                        Ok(())
                    }
                    HeartOutcome::Recorded { band_code, .. } => {
                        if let Some(code) = band_code {
                            println!(
                                "Bileklik anlık ölçümü sonlandırdı (0x{code:08X}); yalnızca kayıtlı değer bulundu."
                            );
                        } else {
                            println!("Anlık ölçüm alınamadı; yalnızca kayıtlı değer bulundu.");
                        }
                        anyhow::bail!("yalnızca kayıtlı değer");
                    }
                    HeartOutcome::BandError { code } => {
                        anyhow::bail!("Bileklik anlık ölçümü sonlandırdı (0x{code:08X}).");
                    }
                    HeartOutcome::NoSignal => {
                        anyhow::bail!("Bileklik geçerli nabız sinyali göndermedi.");
                    }
                    HeartOutcome::Stopped => {
                        anyhow::bail!("Nabız ölçümü beklenmedik şekilde durduruldu.");
                    }
                }
            })
    }

    #[test]
    #[ignore = "requires a Band 10 with a saved HiChain key"]
    fn paired_band_device_features() -> Result<()> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(async {
                let mut paired = discover().await?.into_iter().filter(|band| band.paired);
                let band = paired.next().context("Eşleşmiş Band 10 görünmüyor.")?;
                ensure!(
                    paired.next().is_none(),
                    "Birden fazla eşleşmiş Band 10 bulundu."
                );
                let features = read_device_features(band).await?;
                println!(
                    "Alarmlar: {:?} · Kadran çözünürlüğü: {:?} · Kadranlar: {} · Ölçüm desteği: {:?} · HWT: {:?} · Canlı nabız: {}",
                    features
                        .alarms
                        .iter()
                        .map(|a| (a.index, a.enabled, a.repeat))
                        .collect::<Vec<_>>(),
                    features.watchface_resolution,
                    features.watchfaces.len(),
                    features.measurement_support,
                    features.watchface_file_type,
                    features.live_heart_rate
                );
                Ok(())
            })
    }

    #[test]
    #[ignore = "requires a Band 10 with a saved HiChain key"]
    fn paired_band_emotions() -> Result<()> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(async {
                let mut paired = discover().await?.into_iter().filter(|band| band.paired);
                let band = paired.next().context("Eşleşmiş Band 10 görünmüyor.")?;
                ensure!(
                    paired.next().is_none(),
                    "Birden fazla eşleşmiş Band 10 bulundu."
                );
                let records = sync(band, SyncKind::Emotions).await?;
                println!("Okunan duygu durumu kaydı sayısı: {}", records.len());
                Ok(())
            })
    }

    #[test]
    #[ignore = "requires a Band 10 with a saved HiChain key"]
    fn paired_band_stress() -> Result<()> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(async {
                let mut paired = discover().await?.into_iter().filter(|band| band.paired);
                let band = paired.next().context("Eşleşmiş Band 10 görünmüyor.")?;
                ensure!(
                    paired.next().is_none(),
                    "Birden fazla eşleşmiş Band 10 bulundu."
                );
                let records = sync(band, SyncKind::Stress).await?;
                let db_dir = tempfile::tempdir()?;
                let mut db = crate::archive::open(&db_dir.path().join("stress.sqlite"))?;
                crate::archive::save_activity(&mut db, &records)?;
                assert_eq!(crate::archive::save_activity(&mut db, &records)?, 0);
                println!("Okunan stres kaydı sayısı: {}", records.len());
                Ok(())
            })
    }

    #[test]
    #[ignore = "requires a Band 10 with a saved HiChain key"]
    fn paired_band_workouts() -> Result<()> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(async {
                let mut paired = discover().await?.into_iter().filter(|band| band.paired);
                let band = paired.next().context("Eşleşmiş Band 10 görünmüyor.")?;
                ensure!(
                    paired.next().is_none(),
                    "Birden fazla eşleşmiş Band 10 bulundu."
                );
                let records = sync(band, SyncKind::Workouts).await?;
                let db_dir = tempfile::tempdir()?;
                let mut db = crate::archive::open(&db_dir.path().join("workouts.sqlite"))?;
                crate::archive::save_activity(&mut db, &records)?;
                assert_eq!(crate::archive::save_activity(&mut db, &records)?, 0);
                println!("Okunan antrenman sayısı: {}", records.len());
                Ok(())
            })
    }

    #[test]
    #[ignore = "requires a Band 10 with a saved HiChain key"]
    fn paired_band_trusleep() -> Result<()> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(async {
                let mut paired = discover().await?.into_iter().filter(|band| band.paired);
                let band = paired.next().context("Eşleşmiş Band 10 görünmüyor.")?;
                ensure!(
                    paired.next().is_none(),
                    "Birden fazla eşleşmiş Band 10 bulundu."
                );
                let records = sync(band, SyncKind::TruSleep).await?;
                let db_dir = tempfile::tempdir()?;
                let mut db = crate::archive::open(&db_dir.path().join("trusleep.sqlite"))?;
                crate::archive::save_activity(&mut db, &records)?;
                assert_eq!(crate::archive::save_activity(&mut db, &records)?, 0);
                println!("Okunan TruSleep kaydı sayısı: {}", records.len());
                Ok(())
            })
    }

    #[test]
    #[ignore = "requires a Band 10 with a saved HiChain key"]
    fn paired_band_sleep() -> Result<()> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(async {
                let mut paired = discover().await?.into_iter().filter(|band| band.paired);
                let band = paired.next().context("Eşleşmiş Band 10 görünmüyor.")?;
                ensure!(
                    paired.next().is_none(),
                    "Birden fazla eşleşmiş Band 10 bulundu."
                );
                let records = sync(band, SyncKind::Sleep).await?;
                let db_dir = tempfile::tempdir()?;
                let mut db = crate::archive::open(&db_dir.path().join("sleep.sqlite"))?;
                crate::archive::save_activity(&mut db, &records)?;
                assert_eq!(crate::archive::save_activity(&mut db, &records)?, 0);
                println!("Okunan uyku aralığı sayısı: {}", records.len());
                Ok(())
            })
    }

    #[test]
    #[ignore = "requires a Band 10 with a saved HiChain key"]
    fn paired_band_activity() -> Result<()> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(async {
                let mut paired = discover().await?.into_iter().filter(|band| band.paired);
                let band = paired.next().context("Eşleşmiş Band 10 görünmüyor.")?;
                ensure!(
                    paired.next().is_none(),
                    "Birden fazla eşleşmiş Band 10 bulundu."
                );
                let records = sync(band, SyncKind::Activity).await?;
                ensure!(
                    !records.is_empty(),
                    "Bileklik son 24 saat için ölçüm göndermedi."
                );
                let temp = tempfile::tempdir()?;
                let path = temp.path().join("activity.sqlite");
                let mut archive = crate::archive::open(&path)?;
                crate::archive::save_activity(&mut archive, &records)?;
                ensure!(
                    crate::archive::save_activity(&mut archive, &records)? == 0,
                    "Aynı ölçümler tekrar yazıldı."
                );
                ensure!(
                    std::fs::read(&path)?.starts_with(b"SQLite format 3"),
                    "Yerel arşiv SQLite olarak açılamadı."
                );
                println!(
                    "Okunan ve geçici yerel arşivde doğrulanan ölçüm sayısı: {}",
                    records.len()
                );
                Ok(())
            })
    }

    #[test]
    #[ignore = "requires a single Band 10 already paired in BlueZ"]
    fn paired_band_status() -> Result<()> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(async {
                let mut paired = discover().await?.into_iter().filter(|band| band.paired);
                let band = paired
                    .next()
                    .context("BlueZ ile eşleşmiş Band 10 görünmüyor.")?;
                ensure!(
                    paired.next().is_none(),
                    "Birden fazla eşleşmiş Band 10 bulundu."
                );
                let status = inspect(band).await?;
                println!("Yazılım: {:?}; pil: {:?}", status.firmware, status.battery);
                let message = status.huawei_message.context("Huawei durum iletisi yok.")?;
                println!("{message}");
                ensure!(
                    message.starts_with("Huawei protokolü yanıt verdi.")
                        || message.starts_with("HiChain oturumu doğrulandı."),
                    "Bağlantı parametreleri okunamadı."
                );
                Ok(())
            })
    }

    #[test]
    fn reassembles_split_notifications_and_checks_slice_order() -> Result<()> {
        let packet = request_payload(0x28, &[42; 180]);
        let frames = encode_frames(packet.clone(), 40)?;
        let bytes = frames.concat();
        let mut assembler = Notifications::default();
        let rebuilt: Vec<_> = bytes
            .chunks(17)
            .flat_map(|part| assembler.push(part))
            .collect();
        assert_eq!(rebuilt, vec![packet]);
        let mut assembler = Notifications::default();
        assert!(assembler.push(&frames[0]).is_empty());
        for frame in &frames[2..] {
            assert!(assembler.push(frame).is_empty());
        }
        Ok(())
    }

    #[test]
    fn diagnostics_report_status_without_sensitive_values() {
        let packet = request_payload(0x2c, &[1, 3, 7, 8, 9, 0x7f, 4, 0, 2, 0x32, 0x81]);
        let message = required(&packet, 0x2c, 2).unwrap_err().to_string();
        assert!(message.contains(tr!("command 2C", "komut 2C")));
        assert!(message.contains("01, 7F"));
        assert!(message.contains("0x00023281"));
        assert!(!message.contains("070809"));
    }

    #[test]
    fn parses_mode_four_negotiation_response() {
        let frame = request_payload(0x33, &[1, 1, 4, 2, 1, 1]);
        assert_eq!(negotiation_response(&frame), Some(5));
        let frame = request_payload(0x33, &[1, 1, 4, 2, 1, 1, 0x7f, 1, 0x11]);
        assert_eq!(negotiation_response(&frame), Some(0x11));
        assert_eq!(negotiation_response(&frame[..9]), None);
    }

    #[test]
    fn battery_frame_validates_checksum_and_range() {
        assert_eq!(crc(b"123456789"), 0x31c3);
        let mut frame = vec![0x5a, 0, 6, 0, 1, 8, 1, 1, 72];
        frame.extend(crc(&frame).to_be_bytes());
        assert_eq!(response(&frame, 8, 1), Some(&[72][..]));
        assert_eq!(response(&frame[..8], 8, 1), None);
        frame[8] = 73;
        assert_eq!(response(&frame, 8, 1), None);
    }

    #[test]
    fn parses_find_phone_events_for_legacy_and_datasync() {
        assert_eq!(parse_find_phone_event(0x0b, 0x01, &[1, 1, 1]), Some(true));
        assert_eq!(parse_find_phone_event(0x0b, 0x01, &[1, 1, 0]), Some(false));
        assert_eq!(parse_find_phone_event(0x0b, 0x01, &[1, 1, 2]), Some(false));
        assert_eq!(parse_find_phone_event(0x0b, 0x01, &[2, 1, 1]), None);

        let mut start = Vec::new();
        hichain::tlv(&mut start, 1, b"hw.unitedevice.findphone");
        hichain::tlv(&mut start, 2, b"findPhone");
        let mut item = Vec::new();
        hichain::tlv(&mut item, 6, &[2]);
        let mut list = Vec::new();
        hichain::tlv(&mut list, 0x84, &item);
        hichain::tlv(&mut start, 0x83, &list);
        assert_eq!(parse_find_phone_event(0x37, 0x01, &start), Some(true));

        let mut stop = Vec::new();
        hichain::tlv(&mut stop, 2, b"findPhone");
        let mut item = Vec::new();
        hichain::tlv(&mut item, 6, &[1]);
        let mut list = Vec::new();
        hichain::tlv(&mut list, 0x84, &item);
        hichain::tlv(&mut stop, 0x83, &list);
        assert_eq!(parse_find_phone_event(0x37, 0x01, &stop), Some(false));

        let mut unrelated = Vec::new();
        hichain::tlv(&mut unrelated, 1, b"hw.unitedevice.other");
        assert_eq!(parse_find_phone_event(0x37, 0x01, &unrelated), None);
    }

    #[test]
    fn unpaired_connect_and_gatt_errors_guide_bluetooth_pairing() {
        let unresolved = bluer::Error {
            kind: bluer::ErrorKind::ServicesUnresolved,
            message: "GATT services have not been resolved for that Bluetooth device".into(),
        };
        let unpaired = format_connect_or_gatt_error(unresolved.clone(), false).to_string();
        assert_eq!(
            unpaired,
            tr!(
                "Pair the band in Linux Bluetooth settings first, then scan again.",
                "Önce bilekliği Linux Bluetooth ayarlarından eşleştir, sonra tekrar ara."
            )
        );
        let paired = format_connect_or_gatt_error(unresolved, true).to_string();
        assert_eq!(
            paired,
            tr!(
                "Bluetooth GATT services could not be resolved. Make sure the band is nearby and paired in Linux Bluetooth settings.",
                "Bluetooth GATT servisleri çözülemedi. Bilekliğin yakında ve Linux Bluetooth ayarlarında eşleşmiş olduğundan emin ol."
            )
        );
    }
}
