use crate::{archive::Record, band::tlv_length};
use anyhow::{Context, Result, ensure};

pub(crate) fn fields(mut data: &[u8]) -> Result<Vec<(u8, &[u8])>> {
    let mut fields = Vec::new();
    while let Some((&tag, remaining)) = data.split_first() {
        let (length, remaining) = tlv_length(remaining).context(tr!(
            "Invalid activity response length.",
            "Aktivite yanıtı uzunluğu geçersiz."
        ))?;
        let (value, tail) = remaining.split_at_checked(length).context(tr!(
            "Incomplete activity response.",
            "Aktivite yanıtı eksik."
        ))?;
        fields.push((tag, value));
        data = tail;
    }
    Ok(fields)
}

fn field(data: &[u8], expected: u8) -> Result<&[u8]> {
    fields(data)?
        .into_iter()
        .find(|(tag, _)| *tag == expected)
        .map(|(_, v)| v)
        .with_context(|| {
            tr_format!(
                "Missing field {expected:02X} in activity response.",
                "Aktivite yanıtında {expected:02X} alanı eksik."
            )
        })
}

pub fn count(data: &[u8]) -> Result<u16> {
    let container = field(data, 0x81).unwrap_or(data);
    Ok(u16::from_be_bytes(
        field(container, 2)?.try_into().context(tr!(
            "Invalid activity packet count.",
            "Aktivite paket sayısı geçersiz."
        ))?,
    ))
}

pub fn records(data: &[u8], index: u16, start: u32, end: u32, source: &str) -> Result<Vec<Record>> {
    let container = field(data, 0x81)?;
    let actual = u16::from_be_bytes(field(container, 2)?.try_into().context(tr!(
        "Invalid activity packet number.",
        "Aktivite paket numarası geçersiz."
    ))?);
    ensure!(
        index == actual,
        tr!(
            "Unexpected activity packet from the band.",
            "Bileklik farklı bir aktivite paketi döndürdü."
        )
    );
    let base = u32::from_be_bytes(field(container, 3)?.try_into().context(tr!(
        "Invalid activity record date.",
        "Aktivite kaydının tarihi geçersiz."
    ))?);
    let mut records = Vec::new();
    for (_, item) in fields(container)?
        .into_iter()
        .filter(|(tag, _)| *tag == 0x84)
    {
        let [offset] = field(item, 5)? else {
            anyhow::bail!(tr!("Invalid activity time.", "Aktivite saati geçersiz."))
        };
        let stamp = base.checked_add(u32::from(*offset) * 60).context(tr!(
            "Activity date out of range.",
            "Aktivite tarihi sınır dışında."
        ))?;
        if stamp >= start && stamp <= end {
            let values = features(field(item, 6)?)?;
            for (kind, unit, value) in values {
                records.push(Record {
                    source: source.to_owned(),
                    kind: kind.to_owned(),
                    start: i64::from(stamp),
                    end: i64::from(stamp)
                        + if matches!(
                            kind,
                            "HKQuantityTypeIdentifierStepCount"
                                | "HKQuantityTypeIdentifierActiveEnergyBurned"
                                | "HKQuantityTypeIdentifierDistanceWalkingRunning"
                        ) {
                            60
                        } else {
                            0
                        },
                    unit: unit.to_owned(),
                    value,
                });
            }
        }
    }
    Ok(records)
}

pub const BAND_SLEEP_KIND: &str = "HuaweiBandSleep";
// Both unavailable Band 10 HRV bounds can arrive as all 32 bits set.
// Scope this to TruSleep, since read_be_uint also decodes unrelated packets.
pub const TRUSLEEP_MISSING: u64 = u32::MAX as u64;
pub const BAND_TRUSLEEP_KIND: &str = "HuaweiBandTruSleep";
pub const BAND_TRUSLEEP_SCORE_KIND: &str = "HuaweiBandTruSleepScore";
pub const BAND_TRUSLEEP_HEART_KIND: &str = "HuaweiBandTruSleepHeartRate";
pub const BAND_TRUSLEEP_OXYGEN_KIND: &str = "HuaweiBandTruSleepOxygen";
pub const BAND_TRUSLEEP_HRV_KIND: &str = "HuaweiBandTruSleepHrv";
pub(crate) const SLEEP_BREATH: &str = "HuaweiBandTruSleepBreathingRate";
pub(crate) const SLEEP_WAKES: &str = "HuaweiBandTruSleepWakeCount";
pub(crate) const SLEEP_EFFICIENCY: &str = "HuaweiBandTruSleepEfficiency";
pub(crate) const SLEEP_LATENCY: &str = "HuaweiBandTruSleepLatency";
pub(crate) const HRV_BASE_LOW: &str = "HuaweiBandTruSleepHrvBaselineMin";
pub(crate) const HRV_BASE_HIGH: &str = "HuaweiBandTruSleepHrvBaselineMax";
pub(crate) const HRV_CHANGE: &str = "HuaweiBandTruSleepHrvDayToBaseline";

pub fn trusleep_metric_label(kind: &str) -> Option<&'static str> {
    Some(match kind {
        BAND_TRUSLEEP_SCORE_KIND => tr!("TruSleep score", "TruSleep uyku puanı"),
        BAND_TRUSLEEP_HRV_KIND => tr!("Average sleep HRV", "Ortalama uyku HRV"),
        BAND_TRUSLEEP_HEART_KIND => tr!("Average sleep heart rate", "Uykuda ortalama KAH"),
        BAND_TRUSLEEP_OXYGEN_KIND => tr!("Average sleep SpO₂", "Uykuda ortalama SpO₂"),
        SLEEP_BREATH => tr!("Average breathing rate", "Ortalama solunum hızı"),
        SLEEP_WAKES => tr!("Awakenings", "Uyanma sayısı"),
        SLEEP_EFFICIENCY => tr!("Sleep efficiency", "Uyku verimliliği"),
        SLEEP_LATENCY => tr!("Sleep latency", "Uykuya dalma süresi"),
        HRV_BASE_LOW => tr!("HRV baseline minimum", "HRV referans alt sınırı"),
        HRV_BASE_HIGH => tr!("HRV baseline maximum", "HRV referans üst sınırı"),
        HRV_CHANGE => tr!("HRV relative to baseline", "Referansa göre HRV"),
        _ => return None,
    })
}

pub const BAND_STRESS_KIND: &str = "HuaweiBandStress";
pub const BAND_EMOTION_KIND: &str = "HuaweiBandEmotion";
pub const BAND_WORKOUT_KIND: &str = "HuaweiBandWorkout";

pub fn sleep_records(
    data: &[u8],
    index: u16,
    start: u32,
    end: u32,
    source: &str,
) -> Result<Vec<Record>> {
    let container = field(data, 0x81)?;
    let actual = u16::from_be_bytes(field(container, 2)?.try_into().context(tr!(
        "Invalid sleep packet number.",
        "Uyku paketi numarası geçersiz."
    ))?);
    ensure!(
        index == actual,
        tr!(
            "Unexpected sleep packet from the band.",
            "Bileklik farklı bir uyku paketi döndürdü."
        )
    );
    let mut records = Vec::new();
    for (_, item) in fields(container)?
        .into_iter()
        .filter(|(tag, _)| *tag == 0x83)
    {
        let [stage] = field(item, 4)? else {
            anyhow::bail!(tr!(
                "Invalid sleep stage field.",
                "Uyku evresi alanı geçersiz."
            ))
        };
        let [a, b, c, d, e, f] = field(item, 5)? else {
            anyhow::bail!(tr!(
                "Invalid sleep time field.",
                "Uyku saati alanı geçersiz."
            ))
        };
        let stamp = u32::from_be_bytes([*a, *b, *c, *d]);
        let duration = u32::from(u16::from_be_bytes([*e, *f])) * 60;
        let finish = stamp.checked_add(duration).context(tr!(
            "Sleep end time out of range.",
            "Uyku bitişi sınır dışında."
        ))?;
        if duration == 0 || stamp >= end || finish <= start {
            continue;
        }
        records.push(Record {
            source: source.into(),
            kind: BAND_SLEEP_KIND.into(),
            start: i64::from(stamp),
            end: i64::from(finish),
            unit: "stage_code".into(),
            value: stage.to_string(),
        });
    }
    Ok(records)
}

pub fn sleep_label(code: &str) -> String {
    match code {
        "6" => tr!("Light sleep", "Hafif uyku").into(),
        "7" => tr!("Deep sleep", "Derin uyku").into(),
        other => tr_format!("Device stage code {other}", "Cihaz evre kodu {other}"),
    }
}

pub fn trusleep_label(code: &str) -> String {
    match code {
        "1" => tr!("Light sleep", "Hafif uyku").into(),
        "2" => tr!("REM sleep", "REM uykusu").into(),
        "3" => tr!("Deep sleep", "Derin uyku").into(),
        "4" => tr!("Awake", "Uyanık").into(),
        "5" => tr!("Nap", "Şekerleme").into(),
        other => tr_format!("TruSleep stage code {other}", "TruSleep evre kodu {other}"),
    }
}

pub fn emotion_label(code: &str) -> String {
    match code {
        "1" => tr!("Unpleasant", "Olumsuz").into(),
        "2" => tr!("Calm", "Sakin").into(),
        "3" => tr!("Pleasant", "Olumlu").into(),
        other => tr_format!("Emotion code {other}", "Duygu kodu {other}"),
    }
}

fn be_u64(bytes: &[u8]) -> Option<u64> {
    if bytes.is_empty() || bytes.len() > 8 {
        return None;
    }
    let mut buf = [0u8; 8];
    buf[8 - bytes.len()..].copy_from_slice(bytes);
    Some(u64::from_be_bytes(buf))
}

fn dict_number(bytes: &[u8]) -> Option<f64> {
    match bytes.len() {
        8 => Some(f64::from_be_bytes(bytes.try_into().ok()?)),
        4 => Some(f64::from(i32::from_be_bytes(bytes.try_into().ok()?))),
        2 => Some(f64::from(i16::from_be_bytes(bytes.try_into().ok()?))),
        1 => Some(f64::from(bytes[0])),
        _ => None,
    }
    .filter(|v| v.is_finite())
}

pub const DICT_CLASS_EMOTION: u32 = 500_031;
const DICT_TYPE_EMOTION_STATE: u64 = 500_031_195;

/// Parse a Huawei P2P DataDictionarySync (0x34/0x01) payload for Emotion class 500031.
/// Returns `Ok(None)` if the payload belongs to a different dictionary class.
pub fn emotion_records(data: &[u8], source: &str) -> Result<Option<(Vec<Record>, u64)>> {
    if data.len() < 2 || data[0] != 1 {
        return Ok(Some((Vec::new(), 0)));
    }
    let top = fields(&data[1..])?;
    let op = top
        .iter()
        .find(|(t, _)| *t == 0x01)
        .and_then(|(_, v)| be_u64(v));
    let cls = top
        .iter()
        .find(|(t, _)| *t == 0x02)
        .and_then(|(_, v)| be_u64(v));
    if cls != Some(u64::from(DICT_CLASS_EMOTION)) {
        return Ok(None);
    }
    if op != Some(1) {
        return Ok(Some((Vec::new(), 0)));
    }
    let mut records = Vec::new();
    let mut newest_ms = 0u64;
    for (_, block) in top.iter().filter(|(t, _)| *t == 0x83) {
        for (_, entry) in fields(block)?.into_iter().filter(|(t, _)| *t == 0x84) {
            let ef = fields(entry)?;
            let Some(start_ms) = ef
                .iter()
                .find(|(t, _)| *t == 0x05)
                .and_then(|(_, v)| be_u64(v))
            else {
                continue;
            };
            let end_ms = ef
                .iter()
                .find(|(t, _)| *t == 0x06)
                .and_then(|(_, v)| be_u64(v))
                .unwrap_or(start_ms);
            let mod_ms = ef
                .iter()
                .find(|(t, _)| *t == 0x0c)
                .and_then(|(_, v)| be_u64(v))
                .unwrap_or(0);
            newest_ms = newest_ms.max(start_ms).max(end_ms).max(mod_ms);
            let mut state_code = None;
            for (_, vlist) in ef.iter().filter(|(t, _)| *t == 0x87) {
                for (_, item) in fields(vlist)?.into_iter().filter(|(t, _)| *t == 0x88) {
                    let it = fields(item)?;
                    let kind = it
                        .iter()
                        .find(|(t, _)| *t == 0x09)
                        .and_then(|(_, v)| be_u64(v));
                    if kind == Some(DICT_TYPE_EMOTION_STATE) {
                        let raw = it
                            .iter()
                            .find(|(t, _)| *t == 0x0a)
                            .or_else(|| it.iter().find(|(t, _)| *t == 0x0b))
                            .map(|(_, v)| *v);
                        if let Some(code) = raw
                            .and_then(dict_number)
                            .map(|n| n.round() as i64)
                            .filter(|&c| c > 0)
                        {
                            state_code = Some(code);
                        }
                    }
                }
            }
            if let Some(code) = state_code {
                let start = (start_ms / 1000) as i64;
                let end = (end_ms.max(start_ms) / 1000) as i64;
                records.push(Record {
                    source: source.to_owned(),
                    kind: BAND_EMOTION_KIND.to_owned(),
                    start,
                    end,
                    unit: "state_code".to_owned(),
                    value: code.to_string(),
                });
            }
        }
    }
    Ok(Some((records, newest_ms)))
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct TruSleepSummary {
    pub fall_asleep_time: Option<u64>,
    pub bed_time: Option<u64>,
    pub rising_time: Option<u64>,
    pub wakeup_time: Option<u64>,
    pub valid_data: Option<u64>,
    pub sleep_score: Option<u64>,
    pub sleep_efficiency: Option<u64>,
    pub sleep_latency: Option<u64>,
    pub wake_count: Option<u64>,
    pub avg_hrv: Option<u64>,
    pub min_hrv_baseline: Option<u64>,
    pub max_hrv_baseline: Option<u64>,
    pub hrv_day_to_baseline: Option<u64>,
    pub avg_heart_rate: Option<u64>,
    pub avg_oxygen_saturation: Option<u64>,
    pub avg_breath_rate: Option<u64>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct TruSleepStage {
    pub start: i64,
    pub end: i64,
    pub stage: u8,
}

#[derive(Debug, PartialEq, Eq)]
pub struct TruSleepSession {
    pub start_ts: u32,
    pub end_ts: u32,
    pub summary: TruSleepSummary,
    pub stages: Vec<TruSleepStage>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct TruSleepSequence {
    pub dict_id: u32,
    pub file_type: u16,
    pub file_version: u16,
    pub sessions: Vec<TruSleepSession>,
}

fn read_be_uint(bytes: &[u8]) -> Option<u64> {
    if bytes.is_empty() || bytes.len() > 8 || bytes == [0xbf, 0x80, 0x00, 0x00] {
        return None;
    }
    let mut buf = [0u8; 8];
    buf[8 - bytes.len()..].copy_from_slice(bytes);
    Some(u64::from_be_bytes(buf))
}

fn parse_trusleep_summary(summary: &[u8]) -> Result<TruSleepSummary> {
    let mut parsed = TruSleepSummary::default();
    for (_, container) in fields(summary)? {
        for (_, item) in fields(container)? {
            let item_fields = fields(item)?;
            let find = |tag: u8| {
                item_fields
                    .iter()
                    .find(|(t, _)| *t == tag)
                    .map(|(_, v)| *v)
                    .unwrap_or(&[])
            };
            let Some(dict_id) = read_be_uint(find(0x03)) else {
                continue;
            };
            let data_type = read_be_uint(find(0x04)).unwrap_or(0);
            let value = match data_type {
                1..=4 => read_be_uint(find(0x05)),
                _ => None,
            };
            if value == Some(TRUSLEEP_MISSING) {
                continue;
            }
            match dict_id {
                700013686 => parsed.fall_asleep_time = value,
                700013298 => parsed.bed_time = value,
                700013973 => parsed.rising_time = value,
                700013156 => parsed.wakeup_time = value,
                700013786 => parsed.valid_data = value,
                700013245 => parsed.sleep_score = value,
                700013232 => parsed.sleep_efficiency = value,
                700013713 => parsed.sleep_latency = value,
                700013635 => parsed.wake_count = value,
                700013878 => parsed.avg_hrv = value,
                700013305 => parsed.min_hrv_baseline = value,
                700013355 => parsed.max_hrv_baseline = value,
                700013824 => parsed.hrv_day_to_baseline = value,
                700013580 => parsed.avg_heart_rate = value,
                700013468 => parsed.avg_oxygen_saturation = value,
                700013886 => parsed.avg_breath_rate = value,
                _ => {}
            }
        }
    }
    Ok(parsed)
}

fn parse_trusleep_details(details: &[u8], base_time: Option<u64>) -> Vec<TruSleepStage> {
    let Some(base) = base_time.and_then(|t| i64::try_from((t / 60) * 60).ok()) else {
        return Vec::new();
    };
    let mut stages = Vec::new();
    let mut cursor = base;
    for chunk in details.as_chunks::<8>().0 {
        let duration = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let stage = chunk[4];
        if duration == 0 || stage == 0 || !duration.is_multiple_of(60) || duration > 1440 * 60 {
            continue;
        }
        let end = cursor + i64::from(duration);
        stages.push(TruSleepStage {
            start: cursor,
            end,
            stage,
        });
        cursor = end;
    }
    stages
}

pub fn parse_trusleep_sequence(data: &[u8]) -> Result<TruSleepSequence> {
    ensure!(
        data.len() >= 32,
        tr!(
            "TruSleep sequence file too short.",
            "TruSleep dizi dosyası çok kısa."
        )
    );
    let dict_id = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
    let file_type = u16::from_be_bytes([data[8], data[9]]);
    let file_version = u16::from_be_bytes([data[10], data[11]]);
    let mut pos = 32;
    let mut sessions = Vec::new();
    while let Some(header) = data.get(pos..pos + 32) {
        let start_ts = u32::from_be_bytes([header[0], header[1], header[2], header[3]]);
        let end_ts = u32::from_be_bytes([header[4], header[5], header[6], header[7]]);
        let data_version = header[8];
        let summary_type = header[9];
        let summary_len = usize::from(u16::from_be_bytes([header[10], header[11]]));
        let detail_len = usize::try_from(u32::from_be_bytes([
            header[12], header[13], header[14], header[15],
        ]))
        .context(tr!(
            "Invalid TruSleep detail length.",
            "TruSleep ayrıntı uzunluğu geçersiz."
        ))?;
        pos += 32;

        let summary_bytes = if data_version == 1 {
            let slice = data.get(pos..pos + summary_len).context(tr!(
                "Missing TruSleep summary block.",
                "TruSleep özet bloğu eksik."
            ))?;
            pos += summary_len;
            slice
        } else {
            &[]
        };
        let detail_bytes = if detail_len > 0 {
            let slice = data.get(pos..pos + detail_len).context(tr!(
                "Missing TruSleep stage block.",
                "TruSleep evre bloğu eksik."
            ))?;
            pos += detail_len;
            slice
        } else {
            &[]
        };

        let summary = if data_version == 1
            && summary_type == 2
            && file_type != 2
            && !summary_bytes.is_empty()
        {
            parse_trusleep_summary(summary_bytes)?
        } else {
            TruSleepSummary::default()
        };
        let base_time = if summary.valid_data.is_some() {
            summary.bed_time.or(summary.fall_asleep_time)
        } else {
            summary.fall_asleep_time
        }
        .or_else(|| (start_ts > 0).then_some(u64::from(start_ts)));
        let stages = parse_trusleep_details(detail_bytes, base_time);
        sessions.push(TruSleepSession {
            start_ts,
            end_ts,
            summary,
            stages,
        });
    }
    Ok(TruSleepSequence {
        dict_id,
        file_type,
        file_version,
        sessions,
    })
}

pub fn trusleep_records(data: &[u8], start: u32, end: u32, source: &str) -> Result<Vec<Record>> {
    if data.is_empty() {
        return Ok(Vec::new());
    }
    let sequence = parse_trusleep_sequence(data)?;
    let win_start = i64::from(start);
    let win_end = i64::from(end);
    let mut records = Vec::new();
    for session in sequence.sessions {
        let mut s_start = session
            .summary
            .bed_time
            .or(session.summary.fall_asleep_time)
            .and_then(|v| i64::try_from(v).ok())
            .unwrap_or_else(|| i64::from(session.start_ts));
        let mut s_end = session
            .summary
            .rising_time
            .or(session.summary.wakeup_time)
            .and_then(|v| i64::try_from(v).ok())
            .unwrap_or_else(|| i64::from(session.end_ts));
        if let (Some(first), Some(last)) = (session.stages.first(), session.stages.last()) {
            if s_start == 0 {
                s_start = first.start;
            }
            if s_end == 0 {
                s_end = last.end;
            }
        }
        for stage in session.stages {
            if stage.end <= win_start || stage.start >= win_end {
                continue;
            }
            records.push(Record {
                source: source.into(),
                kind: BAND_TRUSLEEP_KIND.into(),
                start: stage.start,
                end: stage.end,
                unit: "stage_code".into(),
                value: stage.stage.to_string(),
            });
        }
        if s_end > win_start && s_start < win_end && s_start > 0 && s_end >= s_start {
            for (kind, unit, value) in [
                (
                    BAND_TRUSLEEP_SCORE_KIND,
                    "score",
                    session.summary.sleep_score.filter(|&n| n > 0),
                ),
                (
                    BAND_TRUSLEEP_HRV_KIND,
                    "ms",
                    session.summary.avg_hrv.filter(|&n| n > 0),
                ),
                (
                    BAND_TRUSLEEP_HEART_KIND,
                    "count/min",
                    session
                        .summary
                        .avg_heart_rate
                        .filter(|n| (20..=250).contains(n)),
                ),
                (
                    BAND_TRUSLEEP_OXYGEN_KIND,
                    "%",
                    session
                        .summary
                        .avg_oxygen_saturation
                        .filter(|n| (1..=100).contains(n)),
                ),
                (
                    SLEEP_BREATH,
                    "breaths/min",
                    session.summary.avg_breath_rate.filter(|&n| n > 0),
                ),
                (SLEEP_WAKES, "count", session.summary.wake_count),
                (
                    SLEEP_EFFICIENCY,
                    "%",
                    session.summary.sleep_efficiency.filter(|&n| n <= 100),
                ),
                (
                    HRV_BASE_LOW,
                    "ms",
                    session.summary.min_hrv_baseline.filter(|&n| n > 0),
                ),
                (
                    HRV_BASE_HIGH,
                    "ms",
                    session.summary.max_hrv_baseline.filter(|&n| n > 0),
                ),
                // Keep the device values without assuming a unit or scale.
                (SLEEP_LATENCY, "raw", session.summary.sleep_latency),
                (HRV_CHANGE, "raw", session.summary.hrv_day_to_baseline),
            ] {
                if let Some(value) = value {
                    records.push(Record {
                        source: source.into(),
                        kind: kind.into(),
                        start: s_start,
                        end: s_end,
                        unit: unit.into(),
                        value: value.to_string(),
                    });
                }
            }
        }
    }
    Ok(records)
}

pub fn stress_records(data: &[u8], start: u32, end: u32, source: &str) -> Result<Vec<Record>> {
    if data.len() < 48 {
        return Ok(Vec::new());
    }
    let version = u16::from_be_bytes([data[10], data[11]]);
    if version != 3 {
        return Ok(Vec::new());
    }
    let win_start = i64::from(start);
    let win_end = i64::from(end);
    let mut records = Vec::new();
    for entry in data[48..].as_chunks::<66>().0 {
        let s_start = i64::from(u32::from_be_bytes([entry[0], entry[1], entry[2], entry[3]]));
        let s_end = i64::from(u32::from_be_bytes([entry[4], entry[5], entry[6], entry[7]]));
        if s_start == 0 || s_end == 0 || s_end <= win_start || s_start >= win_end {
            continue;
        }
        let score = entry[12];
        if !(1..=100).contains(&score) {
            continue;
        }
        records.push(Record {
            source: source.into(),
            kind: BAND_STRESS_KIND.into(),
            start: s_start,
            end: s_end,
            unit: "score".into(),
            value: score.to_string(),
        });
    }
    Ok(records)
}

pub fn workout_numbers(data: &[u8]) -> Result<Vec<u16>> {
    let items = fields(data)?;
    if let Some((_, code)) = items.iter().find(|(t, _)| *t == 0x7f) {
        if *code == [0x00, 0x01, 0x86, 0xa0] {
            return Ok(Vec::new());
        }
        anyhow::bail!(tr_format!(
            "Band rejected the workout count (0x{}).",
            "Bileklik antrenman sayısını reddetti (0x{}).",
            hex::encode_upper(code)
        ));
    }
    if items.is_empty() {
        return Ok(Vec::new());
    }
    let container = match field(data, 0x81) {
        Ok(c) if !c.is_empty() => c,
        _ => return Ok(Vec::new()),
    };
    let count = field(container, 0x02)
        .ok()
        .and_then(read_be_uint)
        .unwrap_or(0) as usize;
    if count == 0 {
        return Ok(Vec::new());
    }
    let mut numbers = Vec::new();
    for (_, sub) in fields(container)?.into_iter().filter(|(t, _)| *t == 0x85) {
        if let Ok(num_bytes) = field(sub, 0x06)
            && let Some(num) = read_be_uint(num_bytes)
            && let Ok(num) = u16::try_from(num)
        {
            numbers.push(num);
        }
    }
    Ok(numbers)
}

// Keep the existing on-disk values stable across imports and language changes.
pub(crate) fn workout_type_label(code: u8) -> &'static str {
    match code {
        1 => "Açık alan koşusu",
        2 => "Yürüyüş",
        3 => "Açık alan bisikleti",
        4 => "Koşu bandı",
        5 => "İç mekan bisikleti",
        6 => "Havuz yüzmesi",
        7 => "Açık su yüzmesi",
        11 => "Doğa yürüyüşü",
        16 => "Serbest antrenman",
        20 => "Eliptik",
        21 => "Kürek",
        _ => "Antrenman",
    }
}

const RECOVERY_PREFIX: &str = " · Toparlanma ";

pub fn workout_recovery_minutes(value: &str) -> Option<u16> {
    let (_, duration) = value.rsplit_once(RECOVERY_PREFIX)?;
    duration
        .strip_suffix(" dk")?
        .parse()
        .ok()
        .filter(|m| (1..=32767).contains(m))
}

pub fn display_workout(value: &str) -> String {
    let value = value
        .rsplit_once(RECOVERY_PREFIX)
        .map_or(value, |(summary, _)| summary);
    if crate::i18n::turkish() {
        return value.to_owned();
    }
    value
        .split(" · ")
        .map(|part| match part {
            "Açık alan koşusu" => "Outdoor run".to_owned(),
            "Yürüyüş" => "Walking".to_owned(),
            "Açık alan bisikleti" => "Outdoor cycling".to_owned(),
            "Koşu bandı" => "Treadmill".to_owned(),
            "İç mekan bisikleti" => "Indoor cycling".to_owned(),
            "Havuz yüzmesi" => "Pool swim".to_owned(),
            "Açık su yüzmesi" => "Open water swim".to_owned(),
            "Doğa yürüyüşü" => "Hiking".to_owned(),
            "Serbest antrenman" => "Free training".to_owned(),
            "Eliptik" => "Elliptical".to_owned(),
            "Kürek" => "Rowing".to_owned(),
            "Antrenman" => "Workout".to_owned(),
            _ => part
                .replace("Nabız ", "Heart rate ")
                .replace("Yük ", "Training load ")
                .replace(" dk", " min"),
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

pub fn workout_total_record(data: &[u8], source: &str) -> Result<Option<Record>> {
    let items = fields(data)?;
    if items.iter().any(|(t, _)| *t == 0x7f) {
        return Ok(None);
    }
    let container = field(data, 0x81)?;
    let inner = fields(container)?;
    let find = |tag: u8| {
        inner
            .iter()
            .find(|(t, _)| *t == tag)
            .and_then(|(_, v)| read_be_uint(v))
    };
    let Some(start) = find(0x04).and_then(|v| i64::try_from(v).ok()) else {
        return Ok(None);
    };
    let end = find(0x05)
        .and_then(|v| i64::try_from(v).ok())
        .unwrap_or(start);
    if start == 0 || end < start {
        return Ok(None);
    }
    let wtype = find(0x14).and_then(|v| u8::try_from(v).ok()).unwrap_or(0);
    let calories = find(0x06);
    let distance = find(0x07);
    let hr_range = inner
        .iter()
        .find(|(t, _)| *t == 0x0c)
        .and_then(|(_, v)| (v.len() >= 2).then_some((v[0], v[1])))
        .filter(|&(min, max)| min > 0 && max >= min);
    let load = find(0x0d).filter(|&l| l > 0);
    let duration_s = find(0x12)
        .or_else(|| find(0x09))
        .unwrap_or_else(|| (end - start) as u64);
    let minutes = (duration_s / 60).max(1);
    let mut summary = vec![
        workout_type_label(wtype).to_owned(),
        format!("{minutes} dk"),
    ];
    if let Some(dist) = distance.filter(|&d| d > 0) {
        summary.push(format!("{dist} m"));
    }
    if let Some(cal) = calories.filter(|&c| c > 0) {
        summary.push(format!("{cal} kcal"));
    }
    if let Some((min_hr, max_hr)) = hr_range {
        summary.push(format!("Nabız {min_hr}-{max_hr}"));
    }
    if let Some(load) = load {
        summary.push(format!("Yük {load}"));
    }
    // Workout totals 0x11 is a signed big-endian duration in minutes.
    if let Some(minutes) = inner
        .iter()
        .find(|(tag, _)| *tag == 0x11)
        .and_then(|(_, bytes)| <[u8; 2]>::try_from(*bytes).ok())
        .map(i16::from_be_bytes)
        .filter(|&minutes| minutes > 0)
    {
        summary.push(format!("Toparlanma {minutes} dk"));
    }
    Ok(Some(Record {
        source: source.into(),
        kind: BAND_WORKOUT_KIND.into(),
        start,
        end,
        unit: "summary".into(),
        value: summary.join(" · "),
    }))
}

fn features(mut data: &[u8]) -> Result<Vec<(&'static str, &'static str, String)>> {
    let (&bitmap, tail) = data.split_first().context(tr!(
        "Missing activity header.",
        "Aktivite ölçüm başlığı eksik."
    ))?;
    data = tail;
    let mut second = 0;
    if bitmap & 128 != 0 {
        let (&more, tail) = data.split_first().context(tr!(
            "Missing extra activity header.",
            "Ek aktivite başlığı eksik."
        ))?;
        second = more;
        data = tail;
    }
    let mut values = Vec::new();
    for bit in 0..7 {
        if bitmap & (1 << bit) == 0 {
            continue;
        }
        let size = if bit >= 5 { 1 } else { 2 };
        let (value, tail) = data.split_at_checked(size).context(tr!(
            "Incomplete activity reading.",
            "Aktivite ölçümü eksik."
        ))?;
        data = tail;
        let value = if size == 1 {
            u16::from(value[0])
        } else {
            u16::from_be_bytes([value[0], value[1]])
        };
        match bit {
            1 if value > 0 => values.push((
                "HKQuantityTypeIdentifierStepCount",
                "count",
                value.to_string(),
            )),
            // Huawei 0x07/0x0B reports per-minute active energy in cal. Keep all three decimal places for archive compatibility.
            2 if value > 0 => values.push((
                "HKQuantityTypeIdentifierActiveEnergyBurned",
                "kcal",
                format!("{:.3}", f64::from(value) / 1000.0),
            )),
            3 if value > 0 => values.push((
                "HKQuantityTypeIdentifierDistanceWalkingRunning",
                "m",
                value.to_string(),
            )),
            6 if (20..=250).contains(&value) => values.push((
                "HKQuantityTypeIdentifierHeartRate",
                "count/min",
                value.to_string(),
            )),
            _ => {}
        }
    }
    for bit in 0..8 {
        if second & (1 << bit) == 0 {
            continue;
        }
        let (&value, tail) = data.split_first().context(tr!(
            "Incomplete extra activity reading.",
            "Ek aktivite ölçümü eksik."
        ))?;
        data = tail;
        if bit == 0 && (1..=100).contains(&value) {
            values.push((
                "HKQuantityTypeIdentifierOxygenSaturation",
                "%",
                value.to_string(),
            ));
        }
        if bit == 1 && (20..=250).contains(&value) {
            values.push((
                "HKQuantityTypeIdentifierRestingHeartRate",
                "count/min",
                value.to_string(),
            ));
        }
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    #[test]
    fn renders_stored_workout_in_app_language() {
        let stored = "Yürüyüş · 20 dk · 500 m · Nabız 70-90 · Yük 4";
        assert_eq!(
            display_workout(stored),
            tr!(
                "Walking · 20 min · 500 m · Heart rate 70-90 · Training load 4",
                "Yürüyüş · 20 dk · 500 m · Nabız 70-90 · Yük 4"
            )
        );
    }

    use super::*;

    #[test]
    fn sleep_intervals_cross_window_boundary_and_keep_unknown_stages() -> Result<()> {
        let mut intervals = vec![2, 2, 0, 1];
        crate::hichain::tlv(&mut intervals, 0x83, &[4, 1, 6, 5, 6, 0, 0, 0, 100, 0, 5]);
        crate::hichain::tlv(&mut intervals, 0x83, &[4, 1, 19, 5, 6, 0, 0, 1, 144, 0, 1]);
        let mut packet = Vec::new();
        crate::hichain::tlv(&mut packet, 0x81, &intervals);
        let rows = sleep_records(&packet, 1, 180, 500, "Test Band")?;
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].start, rows[0].end), (100, 400));
        assert_eq!(
            sleep_label(&rows[0].value),
            tr!("Light sleep", "Hafif uyku")
        );
        assert_eq!(
            sleep_label(&rows[1].value),
            tr!("Device stage code 19", "Cihaz evre kodu 19")
        );
        assert!(sleep_records(&packet, 0, 180, 500, "Test Band").is_err());
        Ok(())
    }

    #[test]
    fn reads_activity_sample_with_two_feature_bitmaps() -> Result<()> {
        let values = features(&[0xc2, 3, 0, 42, 70, 98, 60])?;
        assert_eq!(
            values
                .iter()
                .map(|(_, _, value)| value.as_str())
                .collect::<Vec<_>>(),
            ["42", "70", "98", "60"]
        );
        // bitmap 0x0e = steps (0x02) + calories (0x04) + distance (0x08)
        let active = features(&[0x0e, 0, 100, 1, 88, 0, 61])?;
        assert_eq!(
            active,
            vec![
                ("HKQuantityTypeIdentifierStepCount", "count", "100".into()),
                (
                    "HKQuantityTypeIdentifierActiveEnergyBurned",
                    "kcal",
                    "0.344".into()
                ),
                (
                    "HKQuantityTypeIdentifierDistanceWalkingRunning",
                    "m",
                    "61".into()
                ),
            ]
        );
        assert!(features(&[0xc2, 3, 0, 42, 70, 98]).is_err());
        assert_eq!(count(&[0x81, 4, 2, 2, 0, 3])?, 3);
        Ok(())
    }

    #[test]
    fn parses_p2p_emotion_dictionary_records() -> Result<()> {
        let mut item = Vec::new();
        crate::hichain::tlv(&mut item, 0x09, &DICT_TYPE_EMOTION_STATE.to_be_bytes()[4..]);
        crate::hichain::tlv(&mut item, 0x0a, &3.0f64.to_be_bytes());
        let mut vlist = Vec::new();
        crate::hichain::tlv(&mut vlist, 0x88, &item);
        let mut entry = Vec::new();
        crate::hichain::tlv(&mut entry, 0x05, &1_760_000_000_000u64.to_be_bytes());
        crate::hichain::tlv(&mut entry, 0x06, &1_760_000_300_000u64.to_be_bytes());
        crate::hichain::tlv(&mut entry, 0x87, &vlist);
        let mut block = Vec::new();
        crate::hichain::tlv(&mut block, 0x84, &entry);
        let mut body = Vec::new();
        crate::hichain::tlv(&mut body, 0x01, &[1]);
        crate::hichain::tlv(&mut body, 0x02, &[0x07, 0xa1, 0x3f]);
        crate::hichain::tlv(&mut body, 0x83, &block);
        let mut data = vec![1];
        data.extend_from_slice(&body);
        let (rows, newest) = emotion_records(&data, "Test Band")?.context("class matched")?;
        assert_eq!(newest, 1_760_000_300_000);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].kind, BAND_EMOTION_KIND);
        assert_eq!(rows[0].value, "3");
        assert_eq!(rows[0].start, 1_760_000_000);
        assert_eq!(rows[0].end, 1_760_000_300);
        assert_eq!(emotion_label(&rows[0].value), tr!("Pleasant", "Olumlu"));
        Ok(())
    }

    #[test]
    fn trusleep_skips_missing_bounds_and_keeps_raw_hrv_code() -> Result<()> {
        let mut container = Vec::new();
        for (id, value) in [
            (700013305u32, u32::MAX),
            (700013355, u32::MAX),
            (700013878, 48),
            (700013878, u32::MAX),
            (700013824, 6),
            (700013635, 0),
        ] {
            let mut item = Vec::new();
            crate::hichain::tlv(&mut item, 0x03, &id.to_be_bytes());
            crate::hichain::tlv(&mut item, 0x04, &[2]);
            crate::hichain::tlv(&mut item, 0x05, &value.to_be_bytes());
            crate::hichain::tlv(&mut container, 0x82, &item);
        }
        let mut summary = Vec::new();
        crate::hichain::tlv(&mut summary, 0x81, &container);
        let parsed = parse_trusleep_summary(&summary)?;
        assert_eq!(parsed.min_hrv_baseline, None);
        assert_eq!(parsed.max_hrv_baseline, None);
        assert_eq!(parsed.avg_hrv, Some(48));
        assert_eq!(parsed.hrv_day_to_baseline, Some(6));
        assert_eq!(parsed.wake_count, Some(0));
        assert_eq!(read_be_uint(&[0xff; 4]), Some(u64::from(u32::MAX)));
        Ok(())
    }

    #[test]
    fn parses_trusleep_sequence_summary_and_stages() -> Result<()> {
        let mut item1 = Vec::new();
        crate::hichain::tlv(&mut item1, 0x03, &700013298u32.to_be_bytes());
        crate::hichain::tlv(&mut item1, 0x04, &[2]);
        crate::hichain::tlv(&mut item1, 0x05, &1_700_000_040u32.to_be_bytes());

        let mut item2 = Vec::new();
        crate::hichain::tlv(&mut item2, 0x03, &700013878u32.to_be_bytes());
        crate::hichain::tlv(&mut item2, 0x04, &[1]);
        crate::hichain::tlv(&mut item2, 0x05, &[48]);

        let mut item3 = Vec::new();
        crate::hichain::tlv(&mut item3, 0x03, &700013786u32.to_be_bytes());
        crate::hichain::tlv(&mut item3, 0x04, &[1]);
        crate::hichain::tlv(&mut item3, 0x05, &[1]);

        let mut container = Vec::new();
        crate::hichain::tlv(&mut container, 0x82, &item1);
        crate::hichain::tlv(&mut container, 0x82, &item2);
        crate::hichain::tlv(&mut container, 0x82, &item3);

        for (id, value) in [
            (700013580u32, 61),
            (700013468, 97),
            (700013886, 15),
            (700013635, 0),
            (700013232, 93),
        ] {
            let mut item = Vec::new();
            crate::hichain::tlv(&mut item, 0x03, &id.to_be_bytes());
            crate::hichain::tlv(&mut item, 0x04, &[1]);
            crate::hichain::tlv(&mut item, 0x05, &[value]);
            crate::hichain::tlv(&mut container, 0x82, &item);
        }
        let mut summary = Vec::new();
        crate::hichain::tlv(&mut summary, 0x81, &container);

        let mut details = Vec::new();
        details.extend_from_slice(&600u32.to_le_bytes());
        details.extend_from_slice(&[1, 0, 0, 0]);
        details.extend_from_slice(&300u32.to_le_bytes());
        details.extend_from_slice(&[2, 0, 0, 0]);

        let mut file = Vec::new();
        file.extend_from_slice(&0u32.to_be_bytes());
        file.extend_from_slice(&700013u32.to_be_bytes());
        file.extend_from_slice(&1u16.to_be_bytes());
        file.extend_from_slice(&1u16.to_be_bytes());
        file.extend_from_slice(&[0u8; 20]);

        file.extend_from_slice(&1_700_000_000u32.to_be_bytes());
        file.extend_from_slice(&1_700_000_900u32.to_be_bytes());
        file.push(1);
        file.push(2);
        file.extend_from_slice(&u16::try_from(summary.len())?.to_be_bytes());
        file.extend_from_slice(&u32::try_from(details.len())?.to_be_bytes());
        file.extend_from_slice(&[0u8; 16]);
        file.extend_from_slice(&summary);
        file.extend_from_slice(&details);

        let parsed = parse_trusleep_sequence(&file)?;
        assert_eq!(parsed.dict_id, 700013);
        assert_eq!(parsed.sessions.len(), 1);
        let session = &parsed.sessions[0];
        assert_eq!(session.summary.avg_hrv, Some(48));
        assert_eq!(session.summary.bed_time, Some(1_700_000_040));
        assert_eq!(session.stages.len(), 2);
        assert_eq!(session.stages[0].stage, 1);
        assert_eq!(session.stages[0].start, 1_700_000_040);
        assert_eq!(session.stages[0].end, 1_700_000_640);
        assert_eq!(session.stages[1].stage, 2);
        assert_eq!(
            trusleep_label(&session.stages[1].stage.to_string()),
            tr!("REM sleep", "REM uykusu")
        );

        let rows = trusleep_records(&file, 1_700_000_000, 1_700_001_000, "Test Band")?;
        assert_eq!(rows.len(), 8);
        assert_eq!(rows[0].kind, BAND_TRUSLEEP_KIND);
        assert_eq!(rows[1].kind, BAND_TRUSLEEP_KIND);
        assert_eq!(rows[2].kind, BAND_TRUSLEEP_HRV_KIND);
        assert_eq!(rows[2].value, "48");
        assert_eq!(rows[3].kind, BAND_TRUSLEEP_HEART_KIND);
        assert_eq!(rows[3].value, "61");
        assert_eq!(rows[4].kind, BAND_TRUSLEEP_OXYGEN_KIND);
        assert_eq!(rows[4].value, "97");
        assert_eq!(rows[5].kind, SLEEP_BREATH);
        assert_eq!(rows[6].value, "0");
        assert_eq!(rows[7].kind, SLEEP_EFFICIENCY);
        assert!(trusleep_records(&[], 0, 100, "Test Band")?.is_empty());
        Ok(())
    }

    #[test]
    fn parses_stress_rri_v3_and_workout_totals() -> Result<()> {
        let mut rri = vec![0u8; 48];
        rri[10..12].copy_from_slice(&3u16.to_be_bytes());
        let mut entry = vec![0u8; 66];
        entry[0..4].copy_from_slice(&1_700_000_000u32.to_be_bytes());
        entry[4..8].copy_from_slice(&1_700_000_060u32.to_be_bytes());
        entry[12] = 54;
        rri.extend_from_slice(&entry);
        let stress = stress_records(&rri, 1_700_000_000, 1_700_000_120, "Test Band")?;
        assert_eq!(stress.len(), 1);
        assert_eq!(stress[0].kind, BAND_STRESS_KIND);
        assert_eq!(stress[0].value, "54");

        let mut sub = Vec::new();
        crate::hichain::tlv(&mut sub, 0x06, &7u16.to_be_bytes());
        let mut count_inner = Vec::new();
        crate::hichain::tlv(&mut count_inner, 0x02, &1u16.to_be_bytes());
        crate::hichain::tlv(&mut count_inner, 0x85, &sub);
        let mut count_pkt = Vec::new();
        crate::hichain::tlv(&mut count_pkt, 0x81, &count_inner);
        assert_eq!(workout_numbers(&count_pkt)?, vec![7]);

        let mut totals_inner = Vec::new();
        crate::hichain::tlv(&mut totals_inner, 0x04, &1_700_000_000u32.to_be_bytes());
        crate::hichain::tlv(&mut totals_inner, 0x05, &1_700_001_800u32.to_be_bytes());
        crate::hichain::tlv(&mut totals_inner, 0x06, &210u32.to_be_bytes());
        crate::hichain::tlv(&mut totals_inner, 0x07, &4500u32.to_be_bytes());
        crate::hichain::tlv(&mut totals_inner, 0x12, &1800u32.to_be_bytes());
        crate::hichain::tlv(&mut totals_inner, 0x14, &[1]);
        let mut totals_pkt = Vec::new();
        crate::hichain::tlv(&mut totals_pkt, 0x81, &totals_inner);
        let rec = workout_total_record(&totals_pkt, "Test Band")?.context("missing workout")?;
        assert_eq!(rec.kind, BAND_WORKOUT_KIND);
        assert_eq!(rec.value, "Açık alan koşusu · 30 dk · 4500 m · 210 kcal");
        assert_eq!(workout_recovery_minutes(&rec.value), None);
        for (raw, expected) in [(0u16, None), (65535, None), (750, Some(750))] {
            let mut inner = totals_inner.clone();
            crate::hichain::tlv(&mut inner, 0x11, &raw.to_be_bytes());
            let mut packet = Vec::new();
            crate::hichain::tlv(&mut packet, 0x81, &inner);
            let updated = workout_total_record(&packet, "Test Band")?.unwrap();
            assert_eq!(workout_recovery_minutes(&updated.value), expected);
            assert_eq!(display_workout(&updated.value), display_workout(&rec.value));
        }
        Ok(())
    }
}
