use crate::{
    archive::{self, Record},
    fitness::*,
    history::{self, SleepSpan},
};
use anyhow::Result;
use chrono::{DateTime, Datelike, Local, NaiveDate, Timelike};
use rusqlite::Connection;
use std::{collections::BTreeMap, fmt::Write as _, io::Write as _, path::Path};

/// Hard ceiling well below 1 MB (1,000,000 bytes) so AI chat upload limits never reject the file.
pub const MAX_BYTES: usize = 900_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiRange {
    Day1,
    Days7,
    Days30,
    Days90,
    All,
}

impl AiRange {
    pub const ALL: [AiRange; 5] = [
        AiRange::Day1,
        AiRange::Days7,
        AiRange::Days30,
        AiRange::Days90,
        AiRange::All,
    ];

    pub fn days(self) -> Option<i64> {
        match self {
            Self::Day1 => Some(1),
            Self::Days7 => Some(7),
            Self::Days30 => Some(30),
            Self::Days90 => Some(90),
            Self::All => None,
        }
    }

    pub fn suffix(self) -> &'static str {
        match self {
            Self::Day1 => "1d",
            Self::Days7 => "7d",
            Self::Days30 => "30d",
            Self::Days90 => "90d",
            Self::All => "all",
        }
    }

    pub fn label(self, turkish: bool) -> &'static str {
        match (self, turkish) {
            (Self::Day1, false) => "1 day",
            (Self::Day1, true) => "1 gün",
            (Self::Days7, false) => "7 days",
            (Self::Days7, true) => "7 gün",
            (Self::Days30, false) => "30 days",
            (Self::Days30, true) => "30 gün",
            (Self::Days90, false) => "90 days",
            (Self::Days90, true) => "90 gün",
            (Self::All, false) => "All data",
            (Self::All, true) => "Tüm veriler",
        }
    }

    pub fn filename(self) -> String {
        let today = Local::now().format("%Y-%m-%d");
        format!("health-ai-{}-{today}.md", self.suffix())
    }
}

#[derive(Clone, Debug, Default)]
pub struct UserContext {
    pub age_years: Option<u32>,
    pub height_cm: Option<u8>,
    pub weight_kg: Option<u8>,
    pub gender: Option<String>,
    pub step_goal: Option<u32>,
}

impl UserContext {
    pub fn from_db(db: &Connection, today: NaiveDate) -> Result<Self> {
        let age_years = archive::preference(db, "profile.birth_date")?
            .and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok())
            .and_then(|birth| today.years_since(birth))
            .filter(|&a| (5..=120).contains(&a));
        let height_cm = archive::preference(db, "profile.height_cm")?
            .and_then(|s| s.trim().parse::<u8>().ok())
            .filter(|&h| (100..=230).contains(&h));
        let weight_kg = archive::preference(db, "profile.weight_kg")?
            .and_then(|s| s.trim().parse::<u8>().ok())
            .filter(|&w| (30..=200).contains(&w));
        let gender =
            archive::preference(db, "profile.gender")?.filter(|g| g == "male" || g == "female");
        let step_goal = archive::preference(db, "profile.step_goal")?
            .and_then(|s| s.trim().parse::<u32>().ok())
            .filter(|&g| g > 0);
        Ok(Self {
            age_years,
            height_cm,
            weight_kg,
            gender,
            step_goal,
        })
    }

    fn is_empty(&self) -> bool {
        self.age_years.is_none()
            && self.height_cm.is_none()
            && self.weight_kg.is_none()
            && self.gender.is_none()
            && self.step_goal.is_none()
    }
}

#[derive(Clone, Debug)]
pub struct AiExportReport {
    pub markdown: String,
    pub days: usize,
    #[allow(dead_code)]
    pub workouts: usize,
    pub bytes: usize,
    #[allow(dead_code)]
    pub truncated: bool,
}

#[derive(Default)]
struct Stats {
    min: f64,
    max: f64,
    sum: f64,
    count: usize,
}

impl Stats {
    fn add(&mut self, value: f64) {
        if !value.is_finite() {
            return;
        }
        if self.count == 0 {
            self.min = value;
            self.max = value;
        } else {
            self.min = self.min.min(value);
            self.max = self.max.max(value);
        }
        self.sum += value;
        self.count += 1;
    }

    fn avg(&self) -> Option<f64> {
        (self.count > 0).then(|| self.sum / self.count as f64)
    }
}

#[derive(Default)]
struct DayBucket {
    steps: u64,
    has_steps: bool,
    calories: f64,
    has_calories: bool,
    estimated_energy: bool,
    distance_m: f64,
    has_distance: bool,
    hr: Stats,
    resting_hr: Stats,
    spo2: Stats,
    stress: Stats,
    emotions: BTreeMap<String, usize>,
    workouts: usize,
    sleep_seconds: i64,
    stages: [i64; 5],
    sleep_bed: Option<i64>,
    sleep_wake: Option<i64>,
    sleep_score: Option<u64>,
    sleep_efficiency: Option<u64>,
    sleep_latency: Option<u64>,
    sleep_wakes: Option<u64>,
    sleep_hr: Option<u64>,
    sleep_hrv: Option<u64>,
    sleep_hrv_min: Option<u64>,
    sleep_hrv_max: Option<u64>,
    sleep_hrv_change: Option<u64>,
    sleep_spo2: Option<u64>,
    sleep_breath: Option<u64>,
}

impl DayBucket {
    fn has_any(&self) -> bool {
        self.has_steps
            || self.has_calories
            || self.has_distance
            || self.hr.count > 0
            || self.resting_hr.count > 0
            || self.spo2.count > 0
            || self.stress.count > 0
            || !self.emotions.is_empty()
            || self.workouts > 0
            || self.sleep_seconds > 0
            || self.sleep_score.is_some()
            || self.sleep_hrv.is_some()
    }
}

#[derive(Default)]
struct HourBucket {
    steps: u64,
    calories: f64,
    hr: Stats,
    spo2: Stats,
    stress: Stats,
}

impl HourBucket {
    fn has_any(&self) -> bool {
        self.steps > 0
            || self.calories > 0.0
            || self.hr.count > 0
            || self.spo2.count > 0
            || self.stress.count > 0
    }
}

struct WorkoutItem {
    start: i64,
    end: i64,
    summary: String,
    imported: bool,
}

fn pick<'a>(turkish: bool, en: &'a str, tr: &'a str) -> &'a str {
    if turkish { tr } else { en }
}

fn format_duration(seconds: i64, turkish: bool) -> String {
    let mins = (seconds.max(0) + 30) / 60;
    let h = mins / 60;
    let m = mins % 60;
    if turkish {
        if h > 0 {
            format!("{h} sa {m:02} dk")
        } else {
            format!("{m} dk")
        }
    } else if h > 0 {
        format!("{h}h {m:02}m")
    } else {
        format!("{m}m")
    }
}

fn emotion_text(code: &str, turkish: bool) -> String {
    match code {
        "1" => pick(turkish, "Unpleasant", "Olumsuz").into(),
        "2" => pick(turkish, "Calm", "Sakin").into(),
        "3" => pick(turkish, "Pleasant", "Olumlu").into(),
        other => format!("#{other}"),
    }
}

fn local_day(ts: i64) -> Option<NaiveDate> {
    DateTime::from_timestamp(ts, 0).map(|t| t.with_timezone(&Local).date_naive())
}

fn day_start_ts(day: NaiveDate) -> Option<i64> {
    let dt = day.and_hms_opt(0, 0, 0)?;
    (0..=24)
        .find_map(|h| {
            (dt + chrono::Duration::hours(h))
                .and_local_timezone(Local)
                .earliest()
        })
        .map(|t| t.timestamp())
}

fn format_hhmm(ts: i64) -> String {
    DateTime::from_timestamp(ts, 0)
        .map(|t| t.with_timezone(&Local).format("%H:%M").to_string())
        .unwrap_or_default()
}

fn format_datetime(ts: i64) -> String {
    DateTime::from_timestamp(ts, 0)
        .map(|t| t.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default()
}

fn latest_record_timestamp(db: &Connection) -> Result<Option<i64>> {
    Ok(db.query_row(
        "SELECT MAX(start) FROM records WHERE NOT (value=?1 AND kind GLOB ?2)",
        rusqlite::params![
            TRUSLEEP_MISSING.to_string(),
            format!("{BAND_TRUSLEEP_KIND}*")
        ],
        |row| row.get(0),
    )?)
}

pub fn generate_from_db(db: &Connection, range: AiRange) -> Result<AiExportReport> {
    generate_from_db_lang(db, range, crate::i18n::turkish())
}

pub fn generate_from_db_lang(
    db: &Connection,
    range: AiRange,
    turkish: bool,
) -> Result<AiExportReport> {
    let today = Local::now().date_naive();
    let context = UserContext::from_db(db, today)?;
    let Some(latest_ts) = latest_record_timestamp(db)? else {
        return Ok(build_report(&[], range, &context, today, turkish));
    };
    let latest_day = local_day(latest_ts).unwrap_or(today);
    let anchor = latest_day.min(today);
    let (fetch_start, fetch_end) = match range.days() {
        Some(n) => {
            let start_day = anchor - chrono::Duration::days(n - 1);
            // Look back 1 extra day so midnight-crossing sleep on start_day is preserved.
            let query_start =
                day_start_ts(start_day - chrono::Duration::days(1)).unwrap_or(i64::MIN);
            let query_end = day_start_ts(anchor + chrono::Duration::days(1)).unwrap_or(i64::MAX);
            (query_start, query_end)
        }
        None => (i64::MIN, i64::MAX),
    };
    let mut rows = archive::display_records(db, fetch_start, fetch_end)?;
    if let (Some(first), Some(last)) = (
        rows.iter().map(|r| r.start).min(),
        rows.iter().map(|r| r.end.max(r.start)).max(),
    ) {
        let norm_start = if fetch_start == i64::MIN {
            first
        } else {
            fetch_start.max(first)
        };
        let norm_end = if fetch_end == i64::MAX {
            last.saturating_add(1)
        } else {
            fetch_end.min(last.saturating_add(1))
        };
        if norm_start < norm_end {
            history::normalize_sleep(&mut rows, norm_start, norm_end);
        }
    }
    Ok(build_report(&rows, range, &context, today, turkish))
}

pub fn export_to_path(db: &Connection, path: &Path, range: AiRange) -> Result<AiExportReport> {
    let report = generate_from_db(db, range)?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.as_file_mut().write_all(report.markdown.as_bytes())?;
    temp.as_file().sync_all()?;
    temp.persist_noclobber(path)?;
    Ok(report)
}

fn compute_sleep_spans(rows: &[Record], day: NaiveDate) -> (Vec<SleepSpan>, Option<String>) {
    // Prefer native HUAWEI Band 10 source; fall back to any source with sleep on this day.
    let source = rows
        .iter()
        .find(|r| {
            r.source.starts_with("HUAWEI Band 10 (")
                && history::asleep(r)
                && local_day(r.start) == Some(day)
        })
        .or_else(|| {
            rows.iter()
                .find(|r| history::asleep(r) && local_day(r.start) == Some(day))
        })
        .map(|r| r.source.clone());
    let Some(source) = source else {
        return (Vec::new(), None);
    };
    let mut spans = Vec::<SleepSpan>::new();
    for row in rows.iter().filter(|r| r.source == source) {
        let Some(stage) = history::sleep_stage(row) else {
            continue;
        };
        if row.end <= row.start {
            continue;
        }
        let Some(date) = local_day(row.start) else {
            continue;
        };
        if date > day {
            continue;
        }
        if date < day
            && (day.pred_opt() != Some(date)
                || spans.last().is_none_or(|last| last.start != row.end))
        {
            break;
        }
        if let Some(last) = spans.last_mut()
            && last.start == row.end
            && last.stage == stage
        {
            last.start = row.start;
        } else {
            spans.push(SleepSpan {
                stage,
                start: row.start,
                end: row.end,
            });
        }
    }
    spans.reverse();
    let mut previous_end = None;
    spans.retain(|span| {
        if span.stage == 3 && previous_end != Some(span.start) {
            return false;
        }
        previous_end = Some(span.end);
        true
    });
    (spans, Some(source))
}

/// Build a compact, self-contained Markdown report with an embedded AI prompt.
/// Expects `rows` to be sorted newest-first (as returned by `archive::display_records` / `normalize_sleep`).
pub fn build_report(
    rows: &[Record],
    range: AiRange,
    context: &UserContext,
    today: NaiveDate,
    turkish: bool,
) -> AiExportReport {
    let mut sorted: Vec<Record> = rows.to_vec();
    sorted.sort_by_key(|r| std::cmp::Reverse(r.start));

    let latest_day = sorted
        .iter()
        .filter_map(|r| local_day(r.start))
        .max()
        .unwrap_or(today);
    let anchor = latest_day.min(today);
    let start_bound = range.days().map(|n| anchor - chrono::Duration::days(n - 1));
    let in_range = |day: NaiveDate| -> bool {
        if let Some(s) = start_bound {
            day >= s && day <= anchor
        } else {
            true
        }
    };

    // Track which days have native band data so imported copies don't double-count.
    let mut native_days = std::collections::BTreeSet::<NaiveDate>::new();
    for row in &sorted {
        if row.source.starts_with("HUAWEI Band 10 (")
            && let Some(d) = local_day(row.start)
            && in_range(d)
        {
            native_days.insert(d);
        }
    }

    let mut days = BTreeMap::<NaiveDate, DayBucket>::new();
    let mut workouts = Vec::<WorkoutItem>::new();
    let mut hourly: [HourBucket; 24] = std::array::from_fn(|_| HourBucket::default());

    for row in &sorted {
        let Some(dt) = DateTime::from_timestamp(row.start, 0).map(|t| t.with_timezone(&Local))
        else {
            continue;
        };
        let day = dt.date_naive();
        if !in_range(day) {
            continue;
        }
        let is_native = row.source.starts_with("HUAWEI Band 10 (");
        if !is_native && native_days.contains(&day) {
            continue;
        }
        let bucket = days.entry(day).or_default();
        let hour = dt.hour() as usize;
        let is_single_day_target = range == AiRange::Day1 && day == anchor;

        match row.kind.as_str() {
            "HKQuantityTypeIdentifierStepCount" if row.unit == "count" => {
                if let Ok(n) = row.value.parse::<u32>() {
                    bucket.steps += u64::from(n);
                    bucket.has_steps = true;
                    if is_single_day_target {
                        hourly[hour].steps += u64::from(n);
                    }
                }
            }
            "HKQuantityTypeIdentifierActiveEnergyBurned" if row.unit == "kcal" => {
                if let Ok(n) = row.value.parse::<f64>()
                    && n.is_finite()
                    && n >= 0.0
                {
                    bucket.calories += n;
                    bucket.has_calories = true;
                    bucket.estimated_energy |= row.source.ends_with(" ~");
                    if is_single_day_target {
                        hourly[hour].calories += n;
                    }
                }
            }
            "HKQuantityTypeIdentifierDistanceWalkingRunning" if row.unit == "m" => {
                if let Ok(n) = row.value.parse::<f64>()
                    && n.is_finite()
                    && n >= 0.0
                {
                    bucket.distance_m += n;
                    bucket.has_distance = true;
                }
            }
            "HKQuantityTypeIdentifierHeartRate" if row.unit == "count/min" => {
                if let Ok(n) = row.value.parse::<f64>()
                    && (20.0..=250.0).contains(&n)
                {
                    bucket.hr.add(n);
                    if is_single_day_target {
                        hourly[hour].hr.add(n);
                    }
                }
            }
            "HKQuantityTypeIdentifierRestingHeartRate" if row.unit == "count/min" => {
                if let Ok(n) = row.value.parse::<f64>()
                    && (20.0..=250.0).contains(&n)
                {
                    bucket.resting_hr.add(n);
                }
            }
            "HKQuantityTypeIdentifierOxygenSaturation" if row.unit == "%" => {
                if let Ok(n) = row.value.parse::<f64>()
                    && (1.0..=100.0).contains(&n)
                {
                    bucket.spo2.add(n);
                    if is_single_day_target {
                        hourly[hour].spo2.add(n);
                    }
                }
            }
            BAND_STRESS_KIND => {
                if let Ok(n) = row.value.parse::<f64>()
                    && (1.0..=100.0).contains(&n)
                {
                    bucket.stress.add(n);
                    if is_single_day_target {
                        hourly[hour].stress.add(n);
                    }
                }
            }
            BAND_EMOTION_KIND => {
                let label = emotion_text(&row.value, turkish);
                *bucket.emotions.entry(label).or_insert(0) += 1;
            }
            BAND_TRUSLEEP_SCORE_KIND => {
                if let Ok(n) = row.value.parse::<u64>()
                    && (1..=100).contains(&n)
                    && bucket.sleep_score.is_none()
                {
                    bucket.sleep_score = Some(n);
                }
            }
            SLEEP_EFFICIENCY => {
                if let Ok(n) = row.value.parse::<u64>()
                    && n <= 100
                    && bucket.sleep_efficiency.is_none()
                {
                    bucket.sleep_efficiency = Some(n);
                }
            }
            SLEEP_LATENCY => {
                if let Ok(n) = row.value.parse::<u64>()
                    && bucket.sleep_latency.is_none()
                {
                    bucket.sleep_latency = Some(n);
                }
            }
            SLEEP_WAKES => {
                if let Ok(n) = row.value.parse::<u64>()
                    && bucket.sleep_wakes.is_none()
                {
                    bucket.sleep_wakes = Some(n);
                }
            }
            BAND_TRUSLEEP_HEART_KIND => {
                if let Ok(n) = row.value.parse::<u64>()
                    && (20..=250).contains(&n)
                    && bucket.sleep_hr.is_none()
                {
                    bucket.sleep_hr = Some(n);
                }
            }
            BAND_TRUSLEEP_HRV_KIND => {
                if let Ok(n) = row.value.parse::<u64>()
                    && n > 0
                    && bucket.sleep_hrv.is_none()
                {
                    bucket.sleep_hrv = Some(n);
                }
            }
            HRV_BASE_LOW => {
                if let Ok(n) = row.value.parse::<u64>()
                    && n > 0
                    && bucket.sleep_hrv_min.is_none()
                {
                    bucket.sleep_hrv_min = Some(n);
                }
            }
            HRV_BASE_HIGH => {
                if let Ok(n) = row.value.parse::<u64>()
                    && n > 0
                    && bucket.sleep_hrv_max.is_none()
                {
                    bucket.sleep_hrv_max = Some(n);
                }
            }
            HRV_CHANGE => {
                if let Ok(n) = row.value.parse::<u64>()
                    && bucket.sleep_hrv_change.is_none()
                {
                    bucket.sleep_hrv_change = Some(n);
                }
            }
            BAND_TRUSLEEP_OXYGEN_KIND => {
                if let Ok(n) = row.value.parse::<u64>()
                    && (1..=100).contains(&n)
                    && bucket.sleep_spo2.is_none()
                {
                    bucket.sleep_spo2 = Some(n);
                }
            }
            SLEEP_BREATH => {
                if let Ok(n) = row.value.parse::<u64>()
                    && n > 0
                    && bucket.sleep_breath.is_none()
                {
                    bucket.sleep_breath = Some(n);
                }
            }
            BAND_WORKOUT_KIND => {
                bucket.workouts += 1;
                workouts.push(WorkoutItem {
                    start: row.start,
                    end: row.end,
                    summary: row.value.clone(),
                    imported: !is_native,
                });
            }
            kind if kind.starts_with("HKWorkoutActivityType") => {
                bucket.workouts += 1;
                let name = kind.trim_start_matches("HKWorkoutActivityType");
                let summary = if row.unit.is_empty() {
                    format!("{name} · {}", row.value)
                } else {
                    format!("{name} · {} {}", row.value, row.unit)
                };
                workouts.push(WorkoutItem {
                    start: row.start,
                    end: row.end,
                    summary,
                    imported: true,
                });
            }
            _ => {}
        }
    }

    // Compute continuous-night sleep spans for each day in range.
    let mut candidate_days: Vec<NaiveDate> = days.keys().copied().collect();
    for row in &sorted {
        if history::asleep(row)
            && let Some(d) = local_day(row.start)
            && in_range(d)
            && !days.contains_key(&d)
        {
            candidate_days.push(d);
        }
    }
    candidate_days.sort_unstable();
    candidate_days.dedup();
    for day in candidate_days {
        let (spans, _) = compute_sleep_spans(&sorted, day);
        if spans.is_empty() {
            continue;
        }
        let bucket = days.entry(day).or_default();
        bucket.stages = [0; 5];
        for span in &spans {
            bucket.stages[span.stage] += span.end - span.start;
        }
        bucket.sleep_seconds = bucket.stages.iter().sum::<i64>() - bucket.stages[3];
        bucket.sleep_bed = spans.first().map(|s| s.start);
        bucket.sleep_wake = spans.last().map(|s| s.end);
    }

    days.retain(|_, b| b.has_any());
    workouts.sort_by_key(|w| w.start);

    // Build header + prompt + overview.
    let mut header = String::new();
    append_prompt(&mut header, turkish);

    let period_str = match (days.keys().next(), days.keys().next_back()) {
        (Some(a), Some(b)) if a == b => a.to_string(),
        (Some(a), Some(b)) => format!("{a} – {b}"),
        _ => pick(turkish, "No records", "Kayıt yok").into(),
    };

    let _ = writeln!(
        header,
        "\n## {}\n",
        pick(turkish, "Report Overview", "Rapor Özeti")
    );
    let _ = writeln!(
        header,
        "- **{}**: {} ({})",
        pick(turkish, "Range", "Aralık"),
        range.label(turkish),
        period_str
    );
    let _ = writeln!(
        header,
        "- **{}**: {}",
        pick(turkish, "Days with data", "Veri bulunan gün"),
        days.len()
    );
    let _ = writeln!(
        header,
        "- **{}**: {}",
        pick(turkish, "Workouts", "Antrenman"),
        workouts.len()
    );
    let _ = writeln!(
        header,
        "- **{}**: HUAWEI Band 10",
        pick(turkish, "Device", "Cihaz")
    );

    if !context.is_empty() {
        let mut parts = Vec::new();
        if let Some(age) = context.age_years {
            parts.push(if turkish {
                format!("Yaş: {age}")
            } else {
                format!("Age: {age}")
            });
        }
        if let Some(h) = context.height_cm {
            parts.push(if turkish {
                format!("Boy: {h} cm")
            } else {
                format!("Height: {h} cm")
            });
        }
        if let Some(w) = context.weight_kg {
            parts.push(if turkish {
                format!("Kilo: {w} kg")
            } else {
                format!("Weight: {w} kg")
            });
        }
        if let Some(g) = &context.gender {
            let g_label = match (g.as_str(), turkish) {
                ("male", false) => "Male",
                ("male", true) => "Erkek",
                ("female", false) => "Female",
                ("female", true) => "Kadın",
                _ => g.as_str(),
            };
            parts.push(if turkish {
                format!("Cinsiyet: {g_label}")
            } else {
                format!("Sex: {g_label}")
            });
        }
        if let Some(goal) = context.step_goal {
            parts.push(if turkish {
                format!("Adım hedefi: {goal}")
            } else {
                format!("Step goal: {goal}")
            });
        }
        let _ = writeln!(
            header,
            "- **{}**: {}",
            pick(turkish, "Profile", "Profil"),
            parts.join(" · ")
        );
    }

    if days.is_empty() {
        let _ = writeln!(
            header,
            "\n{}",
            pick(
                turkish,
                "No health records were found for this range.",
                "Bu aralıkta sağlık kaydı bulunamadı."
            )
        );
        let bytes = header.len();
        return AiExportReport {
            markdown: header,
            days: 0,
            workouts: 0,
            bytes,
            truncated: false,
        };
    }

    // Period averages.
    append_period_averages(&mut header, &days, context.step_goal, turkish);

    // Monthly summary if > 60 days.
    let monthly_section = if days.len() > 60 {
        build_monthly_section(&days, turkish)
    } else {
        String::new()
    };

    // Daily table header + rows (chronological).
    let daily_header = format!(
        "\n## {}\n\n{}\n{}\n",
        pick(turkish, "Daily Summary", "Günlük Özet"),
        pick(
            turkish,
            "| Date | Steps | kcal | km | Sleep (Deep/REM/Light/Awake/Nap) | Score/Eff | Sleep HR/HRV/SpO₂ | Rest HR | HR min–avg–max | SpO₂ min–avg | Stress avg/max | Workouts |",
            "| Tarih | Adım | kcal | km | Uyku (Derin/REM/Hafif/Uyanık/Şek.) | Puan/Ver. | Uyku KAH/HRV/SpO₂ | Dinl. KAH | Nabız min–ort–maks | SpO₂ min–ort | Stres ort/maks | Antr. |"
        ),
        "|---|---:|---:|---:|---|---|---|---|---|---|---|---:|"
    );

    let daily_rows: Vec<String> = days
        .iter()
        .map(|(date, b)| format_daily_row(*date, b, turkish))
        .collect();

    // Recent sleep details (last 7 nights with sleep).
    let sleep_section = build_sleep_details_section(&days, turkish);

    // Workouts section.
    let workout_rows: Vec<String> = workouts
        .iter()
        .map(|w| format_workout_row(w, turkish))
        .collect();
    let workout_header = format!("\n## {}\n\n", pick(turkish, "Workouts", "Antrenmanlar"));

    // Hourly breakdown for 1-day export.
    let hourly_section = if range == AiRange::Day1 {
        build_hourly_section(&hourly, turkish)
    } else {
        String::new()
    };

    // Assemble within MAX_BYTES budget.
    let (markdown, truncated) = assemble_within_limit(
        &header,
        &monthly_section,
        &daily_header,
        &daily_rows,
        &sleep_section,
        &workout_header,
        &workout_rows,
        &hourly_section,
        turkish,
    );

    let bytes = markdown.len();
    AiExportReport {
        markdown,
        days: days.len(),
        workouts: workouts.len(),
        bytes,
        truncated,
    }
}

fn append_prompt(out: &mut String, turkish: bool) {
    if turkish {
        out.push_str(
            "# Yapay Zeka Analizi İçin Sağlık Verisi Raporu\n\n\
## Yapay Zeka İçin Talimat\n\
Sen yardımcı bir sağlık, uyku ve fitness veri analistisin. Aşağıdaki giyilebilir cihaz sağlık verilerini (HUAWEI Band 10 ile kaydedilmiş) incele ve kullanıcı başka bir dil istemedikçe Türkçe olarak anlaşılır, yapılandırılmış ve uygulanabilir bir rapor hazırla:\n\n\
1. **Genel Özet**: Bu dönemdeki öne çıkan bulgular, güçlü yönler ve dikkat edilmesi gereken noktalar.\n\
2. **Uyku ve Toparlanma**: Uyku süresi, düzenliliği, uyku evreleri (Derin, REM, Hafif, Uyanık, Şekerleme), TruSleep puanı, uyku verimliliği ile varsa uykuda nabız, HRV, SpO₂ ve solunum hızını değerlendir.\n\
3. **Nabız, SpO₂ ve Stres**: Dinlenme nabzı eğilimleri, günlük nabız aralığı, kandaki oksijen dengesi, stres düzeyi ve duygu durumu örüntülerini yorumla.\n\
4. **Aktivite ve Antrenmanlar**: Günlük adım sayısı, adım hedefi durumu, aktif kalori, mesafe, antrenman sıklığı, yoğunluk ve toparlanma süresini incele.\n\
5. **Uygulanabilir Öneriler**: Doğrudan aşağıdaki verilere dayanarak uyku, hareket, toparlanma ve stres yönetimi için 3–5 somut ve gerçekçi öneri sun.\n\
6. **Eksik Veriler ve Uyarı**: Eksik günleri, yarım kayıtları veya tahmini kalori değerlerini tahmin yürütmeden kısaca belirt. Giyilebilir cihaz verilerinin bilgilendirme amaçlı olduğunu, tıbbi tanı yerine geçmediğini ve sürekli anormal değerlerde doktora danışılması gerektiğini hatırlat.\n",
        );
    } else {
        out.push_str(
            "# Health Data Report for AI Analysis\n\n\
## Instructions for AI\n\
You are a helpful health, sleep, and fitness data analyst. Analyze the wearable health data below (recorded by a HUAWEI Band 10) and provide a clear, structured, actionable report in English (unless the user asks for another language):\n\n\
1. **Overall Summary**: Key highlights, strengths, and areas that need attention during this period.\n\
2. **Sleep & Recovery**: Evaluate sleep duration, regularity, sleep stages (Deep, REM, Light, Awake, Nap), TruSleep score, efficiency, overnight heart rate, HRV, SpO₂, and breathing rate if present.\n\
3. **Heart Rate, SpO₂ & Stress**: Comment on resting heart rate trends, daily heart rate range, blood oxygen stability, stress levels, and emotional state patterns.\n\
4. **Activity & Workouts**: Assess daily steps, step goal progress, active calories, distance, workout frequency, intensity, and recovery time.\n\
5. **Actionable Recommendations**: Give 3–5 concrete, realistic suggestions for sleep, activity, recovery, and stress management based specifically on the numbers below.\n\
6. **Data Gaps & Caveats**: Briefly note missing days, partial recordings, or estimated calorie values instead of guessing. Remind the user that wearable metrics are informational and not a medical diagnosis; suggest consulting a doctor for persistent abnormal readings.\n",
        );
    }
}

fn append_period_averages(
    out: &mut String,
    days: &BTreeMap<NaiveDate, DayBucket>,
    step_goal: Option<u32>,
    turkish: bool,
) {
    let mut steps = Stats::default();
    let mut goal_days = 0usize;
    let mut calories = Stats::default();
    let mut distance = Stats::default();
    let mut sleep = Stats::default();
    let mut deep = Stats::default();
    let mut rem = Stats::default();
    let mut sleep_score = Stats::default();
    let mut sleep_hrv = Stats::default();
    let mut resting_hr = Stats::default();
    let mut hr = Stats::default();
    let mut spo2 = Stats::default();
    let mut stress = Stats::default();
    let mut any_estimated = false;

    for b in days.values() {
        if b.has_steps {
            steps.add(b.steps as f64);
            if step_goal.is_some_and(|g| b.steps >= u64::from(g)) {
                goal_days += 1;
            }
        }
        if b.has_calories {
            calories.add(b.calories);
            any_estimated |= b.estimated_energy;
        }
        if b.has_distance {
            distance.add(b.distance_m / 1000.0);
        }
        if b.sleep_seconds > 0 {
            sleep.add(b.sleep_seconds as f64);
            if b.stages[1] > 0 {
                deep.add(b.stages[1] as f64);
            }
            if b.stages[2] > 0 {
                rem.add(b.stages[2] as f64);
            }
        }
        if let Some(v) = b.sleep_score {
            sleep_score.add(v as f64);
        }
        if let Some(v) = b.sleep_hrv {
            sleep_hrv.add(v as f64);
        }
        if let Some(v) = b.resting_hr.avg() {
            resting_hr.add(v);
        }
        if let Some(v) = b.hr.avg() {
            hr.add(v);
        }
        if let Some(v) = b.spo2.avg() {
            spo2.add(v);
        }
        if let Some(v) = b.stress.avg() {
            stress.add(v);
        }
    }

    let _ = writeln!(
        out,
        "\n## {}\n",
        pick(turkish, "Period Averages", "Dönem Ortalamaları")
    );
    if let Some(avg) = steps.avg() {
        let mut line = format!(
            "- **{}**: {:.0} / {} ({}: {:.0}, {}: {:.0})",
            pick(turkish, "Steps", "Adım"),
            avg,
            pick(turkish, "day", "gün"),
            pick(turkish, "min", "min"),
            steps.min,
            pick(turkish, "max", "maks"),
            steps.max
        );
        if let Some(goal) = step_goal {
            let _ = write!(
                line,
                " · {}: {goal_days}/{} ({goal})",
                pick(turkish, "Goal met", "Hedef tutan gün"),
                steps.count
            );
        }
        let _ = writeln!(out, "{line}");
    }
    if let Some(avg) = calories.avg() {
        let est = if any_estimated {
            pick(
                turkish,
                " (includes estimated values)",
                " (tahmini değerler içerir)",
            )
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "- **{}**: {:.0} kcal / {}{}",
            pick(turkish, "Active calories", "Aktif kalori"),
            avg,
            pick(turkish, "day", "gün"),
            est
        );
    }
    if let Some(avg) = distance.avg() {
        let _ = writeln!(
            out,
            "- **{}**: {:.2} km / {}",
            pick(turkish, "Distance", "Mesafe"),
            avg,
            pick(turkish, "day", "gün")
        );
    }
    if let Some(avg) = sleep.avg() {
        let mut line = format!(
            "- **{}**: {} ({}: {}, {}: {})",
            pick(turkish, "Sleep", "Uyku"),
            format_duration(avg.round() as i64, turkish),
            pick(turkish, "min", "min"),
            format_duration(sleep.min.round() as i64, turkish),
            pick(turkish, "max", "maks"),
            format_duration(sleep.max.round() as i64, turkish)
        );
        if let Some(d) = deep.avg() {
            let _ = write!(
                line,
                " · {}: {}",
                pick(turkish, "Deep", "Derin"),
                format_duration(d.round() as i64, turkish)
            );
        }
        if let Some(r) = rem.avg() {
            let _ = write!(
                line,
                " · REM: {}",
                format_duration(r.round() as i64, turkish)
            );
        }
        if let Some(sc) = sleep_score.avg() {
            let _ = write!(line, " · {}: {:.0}", pick(turkish, "Score", "Puan"), sc);
        }
        if let Some(hrv) = sleep_hrv.avg() {
            let _ = write!(line, " · HRV: {:.0} ms", hrv);
        }
        let _ = writeln!(out, "{line}");
    }
    if let Some(avg) = resting_hr.avg() {
        let _ = writeln!(
            out,
            "- **{}**: {:.0} {} ({:.0}–{:.0})",
            pick(turkish, "Resting heart rate", "Dinlenme nabzı"),
            avg,
            pick(turkish, "bpm", "atım/dk"),
            resting_hr.min,
            resting_hr.max
        );
    }
    if let Some(avg) = hr.avg() {
        let _ = writeln!(
            out,
            "- **{}**: {:.0} {} ({}: {:.0}–{:.0})",
            pick(turkish, "Daily average heart rate", "Günlük ortalama nabız"),
            avg,
            pick(turkish, "bpm", "atım/dk"),
            pick(turkish, "daily avg range", "günlük ort. aralığı"),
            hr.min,
            hr.max
        );
    }
    if let Some(avg) = spo2.avg() {
        let _ = writeln!(
            out,
            "- **SpO₂**: {:.1}% ({:.0}–{:.0}%)",
            avg, spo2.min, spo2.max
        );
    }
    if let Some(avg) = stress.avg() {
        let _ = writeln!(
            out,
            "- **{}**: {:.0}/100 ({:.0}–{:.0})",
            pick(turkish, "Stress", "Stres"),
            avg,
            stress.min,
            stress.max
        );
    }
}

fn build_monthly_section(days: &BTreeMap<NaiveDate, DayBucket>, turkish: bool) -> String {
    #[derive(Default)]
    struct MonthAgg {
        days: usize,
        steps: Stats,
        sleep: Stats,
        resting_hr: Stats,
        hrv: Stats,
        stress: Stats,
        workouts: usize,
    }
    let mut months = BTreeMap::<(i32, u32), MonthAgg>::new();
    for (date, b) in days {
        let m = months.entry((date.year(), date.month())).or_default();
        m.days += 1;
        if b.has_steps {
            m.steps.add(b.steps as f64);
        }
        if b.sleep_seconds > 0 {
            m.sleep.add(b.sleep_seconds as f64);
        }
        if let Some(v) = b.resting_hr.avg() {
            m.resting_hr.add(v);
        }
        if let Some(v) = b.sleep_hrv {
            m.hrv.add(v as f64);
        }
        if let Some(v) = b.stress.avg() {
            m.stress.add(v);
        }
        m.workouts += b.workouts;
    }
    let mut out = String::new();
    let _ = writeln!(
        out,
        "\n## {}\n",
        pick(turkish, "Monthly Overview", "Aylık Özet")
    );
    let _ = writeln!(
        out,
        "{}",
        pick(
            turkish,
            "| Month | Days | Avg Steps | Avg Sleep | Avg Rest HR | Avg HRV | Avg Stress | Workouts |",
            "| Ay | Gün | Ort. Adım | Ort. Uyku | Ort. Dinl. KAH | Ort. HRV | Ort. Stres | Antr. |"
        )
    );
    let _ = writeln!(out, "|---|---:|---:|---|---:|---:|---:|---:|");
    for ((y, mo), m) in months {
        let st = m.steps.avg().map_or("-".into(), |v| format!("{v:.0}"));
        let sl = m
            .sleep
            .avg()
            .map_or("-".into(), |v| format_duration(v.round() as i64, turkish));
        let rhr = m.resting_hr.avg().map_or("-".into(), |v| format!("{v:.0}"));
        let hrv = m.hrv.avg().map_or("-".into(), |v| format!("{v:.0} ms"));
        let str_v = m.stress.avg().map_or("-".into(), |v| format!("{v:.0}"));
        let _ = writeln!(
            out,
            "| {y}-{mo:02} | {} | {st} | {sl} | {rhr} | {hrv} | {str_v} | {} |",
            m.days, m.workouts
        );
    }
    out
}

fn format_daily_row(date: NaiveDate, b: &DayBucket, turkish: bool) -> String {
    let steps = if b.has_steps {
        b.steps.to_string()
    } else {
        "-".into()
    };
    let kcal = if b.has_calories {
        if b.estimated_energy {
            format!("~{:.0}", b.calories)
        } else {
            format!("{:.0}", b.calories)
        }
    } else {
        "-".into()
    };
    let km = if b.has_distance {
        format!("{:.2}", b.distance_m / 1000.0)
    } else {
        "-".into()
    };
    let sleep = if b.sleep_seconds > 0 {
        let total = format_duration(b.sleep_seconds, turkish);
        let d = (b.stages[1] + 30) / 60;
        let r = (b.stages[2] + 30) / 60;
        let l = (b.stages[0] + 30) / 60;
        let w = (b.stages[3] + 30) / 60;
        let n = (b.stages[4] + 30) / 60;
        if d > 0 || r > 0 || w > 0 || n > 0 {
            format!("{total} ({d}/{r}/{l}/{w}/{n}m)")
        } else {
            total
        }
    } else {
        "-".into()
    };
    let score_eff = match (b.sleep_score, b.sleep_efficiency) {
        (Some(s), Some(e)) => format!("{s}/{e}%"),
        (Some(s), None) => format!("{s}/-"),
        (None, Some(e)) => format!("-/{e}%"),
        (None, None) => "-".into(),
    };
    let sleep_bio = if b.sleep_hr.is_some() || b.sleep_hrv.is_some() || b.sleep_spo2.is_some() {
        format!(
            "{}/{}/{}",
            b.sleep_hr.map_or("-".into(), |v| v.to_string()),
            b.sleep_hrv.map_or("-".into(), |v| format!("{v}ms")),
            b.sleep_spo2.map_or("-".into(), |v| format!("{v}%"))
        )
    } else {
        "-".into()
    };
    let rest_hr = b.resting_hr.avg().map_or("-".into(), |v| format!("{v:.0}"));
    let hr = if b.hr.count > 0 {
        format!(
            "{:.0}–{:.0}–{:.0}",
            b.hr.min,
            b.hr.avg().unwrap_or(0.0),
            b.hr.max
        )
    } else {
        "-".into()
    };
    let spo2 = if b.spo2.count > 0 {
        format!("{:.0}–{:.0}%", b.spo2.min, b.spo2.avg().unwrap_or(0.0))
    } else {
        "-".into()
    };
    let stress = if b.stress.count > 0 {
        format!("{:.0}/{:.0}", b.stress.avg().unwrap_or(0.0), b.stress.max)
    } else {
        "-".into()
    };
    let workouts = if b.workouts > 0 {
        b.workouts.to_string()
    } else {
        "-".into()
    };
    format!(
        "| {date} | {steps} | {kcal} | {km} | {sleep} | {score_eff} | {sleep_bio} | {rest_hr} | {hr} | {spo2} | {stress} | {workouts} |\n"
    )
}

fn build_sleep_details_section(days: &BTreeMap<NaiveDate, DayBucket>, turkish: bool) -> String {
    let nights: Vec<_> = days
        .iter()
        .rev()
        .filter(|(_, b)| b.sleep_seconds > 0 || b.sleep_score.is_some())
        .take(7)
        .collect();
    if nights.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    let _ = writeln!(
        out,
        "\n## {}\n",
        pick(turkish, "Recent Sleep Details", "Son Uyku Detayları")
    );
    for (date, b) in nights.into_iter().rev() {
        let mut parts = Vec::new();
        if let (Some(bed), Some(wake)) = (b.sleep_bed, b.sleep_wake) {
            parts.push(format!("{}–{}", format_hhmm(bed), format_hhmm(wake)));
        }
        if b.sleep_seconds > 0 {
            parts.push(format_duration(b.sleep_seconds, turkish));
            let total_f = b.sleep_seconds as f64;
            let deep_pct = (b.stages[1] as f64 / total_f * 100.0).round();
            let rem_pct = (b.stages[2] as f64 / total_f * 100.0).round();
            let light_pct = (b.stages[0] as f64 / total_f * 100.0).round();
            parts.push(if turkish {
                format!("Derin %{deep_pct:.0} / REM %{rem_pct:.0} / Hafif %{light_pct:.0}")
            } else {
                format!("Deep {deep_pct:.0}% / REM {rem_pct:.0}% / Light {light_pct:.0}%")
            });
            if b.stages[3] > 0 {
                parts.push(format!(
                    "{}: {}",
                    pick(turkish, "Awake", "Uyanık"),
                    format_duration(b.stages[3], turkish)
                ));
            }
            if b.stages[4] > 0 {
                parts.push(format!(
                    "{}: {}",
                    pick(turkish, "Nap", "Şekerleme"),
                    format_duration(b.stages[4], turkish)
                ));
            }
        }
        if let Some(s) = b.sleep_score {
            parts.push(format!("{}: {s}", pick(turkish, "Score", "Puan")));
        }
        if let Some(e) = b.sleep_efficiency {
            parts.push(format!(
                "{}: {e}%",
                pick(turkish, "Efficiency", "Verimlilik")
            ));
        }
        if let Some(lat) = b.sleep_latency {
            parts.push(format!(
                "{}: {lat} {}",
                pick(turkish, "Latency", "Uykuya dalma"),
                pick(turkish, "min", "dk")
            ));
        }
        if let Some(w) = b.sleep_wakes {
            parts.push(format!("{}: {w}", pick(turkish, "Wakes", "Uyanma")));
        }
        if let Some(hr) = b.sleep_hr {
            parts.push(format!(
                "{}: {hr} {}",
                pick(turkish, "Sleep HR", "Uyku KAH"),
                pick(turkish, "bpm", "atım/dk")
            ));
        }
        if let Some(hrv) = b.sleep_hrv {
            let mut s = format!("HRV: {hrv} ms");
            if let (Some(lo), Some(hi)) = (b.sleep_hrv_min, b.sleep_hrv_max) {
                let _ = write!(
                    s,
                    " ({}: {lo}–{hi} ms)",
                    pick(turkish, "baseline", "referans")
                );
            }
            parts.push(s);
        }
        if let Some(o2) = b.sleep_spo2 {
            parts.push(format!("SpO₂: {o2}%"));
        }
        if let Some(br) = b.sleep_breath {
            parts.push(format!(
                "{}: {br}/{}",
                pick(turkish, "Breathing", "Solunum"),
                pick(turkish, "min", "dk")
            ));
        }
        if !b.emotions.is_empty() {
            let em: Vec<String> = b
                .emotions
                .iter()
                .map(|(k, c)| {
                    if *c > 1 {
                        format!("{k}×{c}")
                    } else {
                        k.clone()
                    }
                })
                .collect();
            parts.push(format!(
                "{}: {}",
                pick(turkish, "Emotion", "Duygu"),
                em.join(", ")
            ));
        }
        let _ = writeln!(out, "- **{date}**: {}", parts.join(" · "));
    }
    out
}

fn format_workout_row(w: &WorkoutItem, turkish: bool) -> String {
    let dur = if w.end > w.start {
        format!(" ({})", format_duration(w.end - w.start, turkish))
    } else {
        String::new()
    };
    let src = if w.imported { " [Apple Health]" } else { "" };
    format!(
        "- **{}**{}: {}{}\n",
        format_datetime(w.start),
        dur,
        w.summary,
        src
    )
}

fn build_hourly_section(hourly: &[HourBucket; 24], turkish: bool) -> String {
    if !hourly.iter().any(HourBucket::has_any) {
        return String::new();
    }
    let mut out = String::new();
    let _ = writeln!(
        out,
        "\n## {}\n",
        pick(turkish, "Hourly Breakdown", "Saatlik Dağılım")
    );
    let _ = writeln!(
        out,
        "{}",
        pick(
            turkish,
            "| Hour | Steps | kcal | HR min–avg–max | SpO₂ min–avg | Stress avg |",
            "| Saat | Adım | kcal | Nabız min–ort–maks | SpO₂ min–ort | Stres ort |"
        )
    );
    let _ = writeln!(out, "|---|---:|---:|---|---|---:|");
    for (h, b) in hourly.iter().enumerate() {
        if !b.has_any() {
            continue;
        }
        let st = if b.steps > 0 {
            b.steps.to_string()
        } else {
            "-".into()
        };
        let kc = if b.calories > 0.0 {
            format!("{:.0}", b.calories)
        } else {
            "-".into()
        };
        let hr = if b.hr.count > 0 {
            format!(
                "{:.0}–{:.0}–{:.0}",
                b.hr.min,
                b.hr.avg().unwrap_or(0.0),
                b.hr.max
            )
        } else {
            "-".into()
        };
        let o2 = if b.spo2.count > 0 {
            format!("{:.0}–{:.0}%", b.spo2.min, b.spo2.avg().unwrap_or(0.0))
        } else {
            "-".into()
        };
        let str_v = b.stress.avg().map_or("-".into(), |v| format!("{v:.0}"));
        let _ = writeln!(out, "| {h:02}:00 | {st} | {kc} | {hr} | {o2} | {str_v} |");
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn assemble_within_limit(
    header: &str,
    monthly: &str,
    daily_header: &str,
    daily_rows: &[String],
    sleep_section: &str,
    workout_header: &str,
    workout_rows: &[String],
    hourly_section: &str,
    turkish: bool,
) -> (String, bool) {
    let build = |include_details: bool,
                 daily_slice: &[String],
                 workout_slice: &[String],
                 note: Option<String>|
     -> String {
        let mut s = String::with_capacity(header.len() + daily_slice.len() * 120);
        s.push_str(header);
        s.push_str(monthly);
        if let Some(n) = note {
            let _ = writeln!(s, "\n> {n}");
        }
        if !daily_slice.is_empty() {
            s.push_str(daily_header);
            for row in daily_slice {
                s.push_str(row);
            }
        }
        if include_details {
            s.push_str(sleep_section);
            s.push_str(hourly_section);
        }
        if !workout_slice.is_empty() {
            s.push_str(workout_header);
            for row in workout_slice {
                s.push_str(row);
            }
        }
        s
    };

    let full = build(true, daily_rows, workout_rows, None);
    if full.len() <= MAX_BYTES {
        return (full, false);
    }

    // Step 1: Drop optional details (hourly + recent sleep bullets), cap workouts to latest 100.
    let w_cap = workout_rows.len().saturating_sub(100);
    let w_slice = &workout_rows[w_cap..];
    let step1_note = if turkish {
        "Not: 1 MB yapay zeka yükleme sınırının altında kalmak için bazı eski antrenmanlar ve ek detaylar kısaltıldı.".to_owned()
    } else {
        "Note: Some older workouts and extra details were omitted to stay under the 1 MB AI upload limit.".to_owned()
    };
    let step1 = build(false, daily_rows, w_slice, Some(step1_note));
    if step1.len() <= MAX_BYTES {
        return (step1, true);
    }

    // Step 2: Keep as many of the most recent daily rows as fit under MAX_BYTES.
    let reserve = header.len() + monthly.len() + daily_header.len() + 300;
    let budget = MAX_BYTES.saturating_sub(reserve);
    let mut kept_bytes = 0usize;
    let mut keep_count = 0usize;
    for row in daily_rows.iter().rev() {
        if kept_bytes + row.len() > budget {
            break;
        }
        kept_bytes += row.len();
        keep_count += 1;
    }
    let omitted = daily_rows.len().saturating_sub(keep_count);
    let note = if turkish {
        format!(
            "Not: 1 MB yapay zeka yükleme sınırının altında kalmak için en eski {omitted} günlük satır ve bazı detaylar kısaltıldı."
        )
    } else {
        format!(
            "Note: {omitted} oldest daily rows and some details were omitted to stay under the 1 MB AI upload limit."
        )
    };
    let mut out = build(false, &daily_rows[omitted..], &[], Some(note));
    if out.len() > MAX_BYTES {
        let mut end = MAX_BYTES;
        while !out.is_char_boundary(end) {
            end -= 1;
        }
        out.truncate(end);
    }
    (out, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(start: i64, end: i64, kind: &str, unit: &str, value: &str) -> Record {
        Record {
            source: "HUAWEI Band 10 (AA:BB:CC:DD:EE:FF)".into(),
            kind: kind.into(),
            start,
            end,
            unit: unit.into(),
            value: value.into(),
        }
    }

    #[test]
    fn generates_english_and_turkish_reports_with_prompt_and_no_mac() {
        let day = NaiveDate::from_ymd_opt(2026, 6, 15).unwrap();
        let noon = day
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_local_timezone(Local)
            .unwrap()
            .timestamp();
        let bed = day
            .pred_opt()
            .unwrap()
            .and_hms_opt(23, 0, 0)
            .unwrap()
            .and_local_timezone(Local)
            .unwrap()
            .timestamp();
        let mut rows = vec![
            rec(
                noon,
                noon + 60,
                "HKQuantityTypeIdentifierStepCount",
                "count",
                "6420",
            ),
            rec(
                noon,
                noon + 60,
                "HKQuantityTypeIdentifierActiveEnergyBurned",
                "kcal",
                "285.500",
            ),
            rec(
                noon,
                noon + 60,
                "HKQuantityTypeIdentifierDistanceWalkingRunning",
                "m",
                "4800",
            ),
            rec(
                noon,
                noon,
                "HKQuantityTypeIdentifierHeartRate",
                "count/min",
                "72",
            ),
            rec(
                noon + 60,
                noon + 60,
                "HKQuantityTypeIdentifierHeartRate",
                "count/min",
                "94",
            ),
            rec(
                noon,
                noon,
                "HKQuantityTypeIdentifierRestingHeartRate",
                "count/min",
                "58",
            ),
            rec(
                noon,
                noon,
                "HKQuantityTypeIdentifierOxygenSaturation",
                "%",
                "98",
            ),
            rec(noon, noon + 60, BAND_STRESS_KIND, "score", "34"),
            rec(noon, noon, BAND_EMOTION_KIND, "state", "3"),
            rec(bed, bed + 7200, BAND_TRUSLEEP_KIND, "stage_code", "3"), // Deep 2h
            rec(
                bed + 7200,
                bed + 14400,
                BAND_TRUSLEEP_KIND,
                "stage_code",
                "2",
            ), // REM 2h
            rec(
                bed + 14400,
                bed + 25200,
                BAND_TRUSLEEP_KIND,
                "stage_code",
                "1",
            ), // Light 3h
            rec(
                bed + 25200,
                bed + 25200,
                BAND_TRUSLEEP_SCORE_KIND,
                "score",
                "84",
            ),
            rec(bed + 25200, bed + 25200, BAND_TRUSLEEP_HRV_KIND, "ms", "52"),
            rec(
                bed + 25200,
                bed + 25200,
                BAND_TRUSLEEP_HEART_KIND,
                "count/min",
                "56",
            ),
            rec(
                bed + 25200,
                bed + 25200,
                BAND_TRUSLEEP_OXYGEN_KIND,
                "%",
                "97",
            ),
            rec(
                noon + 3600,
                noon + 5400,
                BAND_WORKOUT_KIND,
                "summary",
                "Outdoor run · 30 min · 5000 m · 310 kcal",
            ),
        ];
        history::normalize_sleep(&mut rows, bed - 3600, noon + 86400);
        let ctx = UserContext {
            age_years: Some(32),
            height_cm: Some(178),
            weight_kg: Some(74),
            gender: Some("male".into()),
            step_goal: Some(8000),
        };

        let en = build_report(&rows, AiRange::Day1, &ctx, day, false);
        assert!(en.markdown.contains("## Instructions for AI"));
        assert!(en.markdown.contains("Hourly Breakdown"));
        assert!(en.markdown.contains("6420"));
        assert!(en.markdown.contains("52ms"));
        assert!(en.markdown.contains("Outdoor run"));
        assert!(!en.markdown.contains("AA:BB:CC:DD:EE:FF"));
        assert!(en.bytes < MAX_BYTES);
        assert!(!en.truncated);

        let tr = build_report(&rows, AiRange::Day1, &ctx, day, true);
        assert!(tr.markdown.contains("## Yapay Zeka İçin Talimat"));
        assert!(tr.markdown.contains("Saatlik Dağılım"));
        assert!(tr.markdown.contains("Yaş: 32"));
        assert!(!tr.markdown.contains("AA:BB:CC:DD:EE:FF"));
        assert!(tr.bytes < MAX_BYTES);
    }

    #[test]
    fn enforces_hard_size_cap_under_one_megabyte() {
        let today = NaiveDate::from_ymd_opt(2026, 6, 15).unwrap();
        let mut rows = Vec::new();
        // Create 12,000 days (~32 years!) of data + workouts to force truncation.
        for d in 0..12_000 {
            let date = today - chrono::Duration::days(d);
            let ts = date
                .and_hms_opt(12, 0, 0)
                .unwrap()
                .and_local_timezone(Local)
                .earliest()
                .unwrap()
                .timestamp();
            rows.push(rec(
                ts,
                ts + 60,
                "HKQuantityTypeIdentifierStepCount",
                "count",
                "8500",
            ));
            rows.push(rec(
                ts,
                ts + 60,
                "HKQuantityTypeIdentifierHeartRate",
                "count/min",
                "70",
            ));
            rows.push(rec(
                ts,
                ts + 1800,
                BAND_WORKOUT_KIND,
                "summary",
                "Run · 30 min · 5000 m · 300 kcal",
            ));
        }
        let report = build_report(&rows, AiRange::All, &UserContext::default(), today, false);
        assert!(report.truncated);
        assert!(report.bytes <= MAX_BYTES);
        assert!(report.markdown.contains("1 MB AI upload limit"));
    }
}
