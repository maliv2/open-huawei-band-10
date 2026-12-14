use crate::{archive::Record, fitness::*};
use chrono::{DateTime, Local, NaiveDate};
use std::collections::{BTreeMap, BTreeSet};

// Shared order for the health view, today's summary and the bar.
pub fn sleep_stage(row: &Record) -> Option<usize> {
    match (row.kind.as_str(), row.value.as_str()) {
        (BAND_SLEEP_KIND, "6") | (BAND_TRUSLEEP_KIND, "1") => Some(0),
        (BAND_SLEEP_KIND, "7") | (BAND_TRUSLEEP_KIND, "3") => Some(1),
        (BAND_TRUSLEEP_KIND, "2") => Some(2),
        (BAND_TRUSLEEP_KIND, "4") => Some(3),
        (BAND_TRUSLEEP_KIND, "5") => Some(4),
        _ => None,
    }
}

pub fn asleep(row: &Record) -> bool {
    matches!(sleep_stage(row), Some(0..=2 | 4))
}

pub fn stage_labels() -> [&'static str; 5] {
    [
        tr!("Light", "Hafif"),
        tr!("Deep", "Derin"),
        "REM",
        tr!("Awake", "Uyanık"),
        tr!("Nap", "Şekerleme"),
    ]
}

// Only change the display copy. Use the highest-priority active stage between
// consecutive boundaries, preserving basic sleep outside the TruSleep coverage.
pub fn normalize_sleep(rows: &mut Vec<Record>, start: i64, end: i64) {
    let mut sources = BTreeMap::<String, Vec<Record>>::new();
    for row in rows.extract_if(.., |r| {
        matches!(r.kind.as_str(), BAND_SLEEP_KIND | BAND_TRUSLEEP_KIND)
    }) {
        sources.entry(row.source.clone()).or_default().push(row);
    }
    for stages in sources.into_values() {
        let mut events = Vec::new();
        for (index, row) in stages.iter().enumerate() {
            let (a, b) = (row.start.max(start), row.end.min(end));
            if a >= b {
                continue;
            }
            let priority = (row.kind == BAND_TRUSLEEP_KIND, row.start, index);
            events.push((a, true, priority));
            events.push((b, false, priority));
        }
        events.sort_unstable();
        let mut active = BTreeSet::<(bool, i64, usize)>::new();
        let mut previous = start;
        for (at, entering, key) in events {
            if previous < at
                && let Some(&(_, _, index)) = active.last()
            {
                append_days(rows, &stages[index], previous, at);
            }
            if entering {
                active.insert(key);
            } else {
                active.remove(&key);
            }
            previous = at;
        }
    }
    rows.sort_by_key(|r| std::cmp::Reverse(r.start));
}

fn append_days(rows: &mut Vec<Record>, stage: &Record, mut start: i64, end: i64) {
    while start < end {
        let Some(day) =
            DateTime::from_timestamp(start, 0).map(|t| t.with_timezone(&Local).date_naive())
        else {
            break;
        };
        let Some(next) = day.succ_opt().and_then(|d| d.and_hms_opt(0, 0, 0)) else {
            break;
        };
        // Some time zones skip midnight at a daylight-saving transition.
        let boundary = (0..=24)
            .find_map(|h| {
                (next + chrono::Duration::hours(h))
                    .and_local_timezone(Local)
                    .earliest()
            })
            .map_or(end, |t| t.timestamp().min(end));
        if boundary <= start {
            break;
        }
        rows.push(Record {
            start,
            end: boundary,
            ..stage.clone()
        });
        start = boundary;
    }
}

#[derive(Clone, Debug, Default)]
pub struct TodaySummary {
    pub steps: Option<u64>,
    pub step_goal: Option<u32>,
    pub calories: Option<f64>,
    pub distance_m: Option<f64>,
    pub sleep_seconds: i64,
    pub stages: [i64; 5],
    pub workouts: usize,
    pub heart_rate: Option<(String, String)>,
    pub resting_heart_rate: Option<(String, String)>,
    pub spo2: Option<(String, String)>,
    pub stress: Option<(String, String)>,
    pub emotion: Option<(String, String)>,
}

impl TodaySummary {
    pub fn is_empty(&self) -> bool {
        self.steps.is_none()
            && self.calories.is_none()
            && self.distance_m.is_none()
            && self.sleep_seconds == 0
            && self.workouts == 0
            && self.heart_rate.is_none()
            && self.resting_heart_rate.is_none()
            && self.spo2.is_none()
            && self.stress.is_none()
            && self.emotion.is_none()
    }
}

pub fn today_summary(rows: &[Record], day: NaiveDate, goal: Option<u32>) -> TodaySummary {
    let mut out = TodaySummary {
        step_goal: goal.filter(|g| *g > 0),
        ..TodaySummary::default()
    };
    for row in rows {
        if !row.source.starts_with("HUAWEI Band 10 (") {
            continue;
        }
        let Some(time) = DateTime::from_timestamp(row.start, 0).map(|t| t.with_timezone(&Local))
        else {
            continue;
        };
        if time.date_naive() != day {
            continue;
        }
        if let Some(i) = sleep_stage(row) {
            out.stages[i] += row.end - row.start;
        }
        if asleep(row) {
            out.sleep_seconds += row.end - row.start;
        }
        let hhmm = || time.format("%H:%M").to_string();
        match row.kind.as_str() {
            "HKQuantityTypeIdentifierStepCount" if row.unit == "count" => {
                if let Ok(n) = row.value.parse::<u32>() {
                    *out.steps.get_or_insert(0) += u64::from(n);
                }
            }
            "HKQuantityTypeIdentifierActiveEnergyBurned" if row.unit == "kcal" => {
                if let Ok(n) = row.value.parse::<f64>()
                    && n.is_finite()
                    && n >= 0.0
                {
                    *out.calories.get_or_insert(0.0) += n;
                }
            }
            "HKQuantityTypeIdentifierDistanceWalkingRunning" if row.unit == "m" => {
                if let Ok(n) = row.value.parse::<f64>()
                    && n.is_finite()
                    && n >= 0.0
                {
                    *out.distance_m.get_or_insert(0.0) += n;
                }
            }
            BAND_WORKOUT_KIND => out.workouts += 1,
            "HKQuantityTypeIdentifierHeartRate" if out.heart_rate.is_none() => {
                out.heart_rate = Some((row.value.clone(), hhmm()));
            }
            "HKQuantityTypeIdentifierRestingHeartRate" if out.resting_heart_rate.is_none() => {
                out.resting_heart_rate = Some((row.value.clone(), hhmm()));
            }
            "HKQuantityTypeIdentifierOxygenSaturation" if out.spo2.is_none() => {
                out.spo2 = Some((row.value.clone(), hhmm()));
            }
            BAND_STRESS_KIND if out.stress.is_none() => {
                out.stress = Some((row.value.clone(), hhmm()));
            }
            BAND_EMOTION_KIND if out.emotion.is_none() => {
                out.emotion = Some((emotion_label(&row.value), hhmm()));
            }
            _ => {}
        }
    }
    if out.calories.is_some_and(|c| c <= 0.0) {
        out.calories = None;
    }
    if out.distance_m.is_some_and(|d| d <= 0.0) {
        out.distance_m = None;
    }
    out
}

#[cfg(test)]
pub fn today(rows: &[Record], day: NaiveDate, goal: Option<u32>) -> String {
    let mut steps = None;
    let mut calories = None;
    let mut distance_m = None;
    let mut sleep = 0;
    let mut workouts = 0;
    let mut latest = BTreeMap::new();
    for row in rows {
        if !row.source.starts_with("HUAWEI Band 10 (") {
            continue;
        }
        let Some(time) = DateTime::from_timestamp(row.start, 0).map(|t| t.with_timezone(&Local))
        else {
            continue;
        };
        if time.date_naive() != day {
            continue;
        }
        if asleep(row) {
            sleep += row.end - row.start;
        }
        match row.kind.as_str() {
            "HKQuantityTypeIdentifierStepCount" if row.unit == "count" => {
                if let Ok(n) = row.value.parse::<u32>() {
                    *steps.get_or_insert(0u64) += u64::from(n);
                }
            }
            "HKQuantityTypeIdentifierActiveEnergyBurned" if row.unit == "kcal" => {
                if let Ok(n) = row.value.parse::<f64>()
                    && n.is_finite()
                    && n >= 0.0
                {
                    *calories.get_or_insert(0.0f64) += n;
                }
            }
            "HKQuantityTypeIdentifierDistanceWalkingRunning" if row.unit == "m" => {
                if let Ok(n) = row.value.parse::<f64>()
                    && n.is_finite()
                    && n >= 0.0
                {
                    *distance_m.get_or_insert(0.0f64) += n;
                }
            }
            BAND_WORKOUT_KIND => workouts += 1,
            kind => {
                let (order, name, unit) = match kind {
                    "HKQuantityTypeIdentifierHeartRate" => {
                        (1, tr!("Heart rate", "Nabız"), tr!("bpm", "atım/dk"))
                    }
                    "HKQuantityTypeIdentifierRestingHeartRate" => (
                        2,
                        tr!("Resting heart rate", "Dinlenme nabzı"),
                        tr!("bpm", "atım/dk"),
                    ),
                    "HKQuantityTypeIdentifierOxygenSaturation" => (3, "SpO₂", "%"),
                    BAND_STRESS_KIND => (4, tr!("Stress", "Stres"), tr!("points", "puan")),
                    BAND_EMOTION_KIND => {
                        latest.entry(5).or_insert_with(|| {
                            tr_format!(
                                "Emotion · {} ({})",
                                "Duygu durumu · {} ({})",
                                emotion_label(&row.value),
                                time.format("%H:%M")
                            )
                        });
                        continue;
                    }
                    _ => continue,
                };
                // The archive and normalized display are newest first.
                latest.entry(order).or_insert_with(|| {
                    format!("{name} · {} {unit} ({})", row.value, time.format("%H:%M"))
                });
            }
        }
    }
    let mut lines = Vec::new();
    if let Some(n) = steps {
        lines.push(match goal.filter(|g| *g > 0) {
            Some(goal) => tr_format!(
                "Steps · {n} / {goal} ({:.0}%)",
                "Adım · {n} / {goal} (%{:.0})",
                n as f64 * 100.0 / f64::from(goal)
            ),
            None => tr_format!("Steps · {n}", "Adım · {n}"),
        });
    }
    if let Some(kcal) = calories.filter(|&c| c > 0.0) {
        lines.push(tr_format!(
            "Calories · {:.0} kcal",
            "Kalori · {:.0} kcal",
            kcal
        ));
    }
    if let Some(m) = distance_m.filter(|&d| d > 0.0) {
        if m >= 1000.0 {
            lines.push(
                tr_format!("Distance · {:.2} km", "Mesafe · {:.2} km", m / 1000.0)
                    .replace('.', tr!(".", ",")),
            );
        } else {
            lines.push(tr_format!("Distance · {:.0} m", "Mesafe · {:.0} m", m));
        }
    }
    lines.extend(latest.into_values());
    if sleep > 0 {
        lines.push(tr_format!(
            "Sleep today · {} h {} min",
            "Bugünkü uyku · {} sa {} dk",
            sleep / 3600,
            sleep / 60 % 60
        ));
    }
    if workouts > 0 {
        lines.push(tr_format!(
            "Workouts · {workouts}",
            "Antrenman · {workouts}"
        ));
    }
    if lines.is_empty() {
        return tr!(
            "No band readings for today.",
            "Bugün için bileklik ölçümü yok."
        )
        .into();
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(kind: &str, value: &str, start: i64, end: i64) -> Record {
        Record {
            source: "HUAWEI Band 10 (test)".into(),
            kind: kind.into(),
            unit: "count".into(),
            value: value.into(),
            start,
            end,
        }
    }
    fn midnight() -> i64 {
        NaiveDate::from_ymd_opt(2026, 1, 15)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap()
            .and_local_timezone(Local)
            .unwrap()
            .timestamp()
    }
    #[test]
    fn daily_stages_include_naps_and_exclude_awake_time_from_sleep() {
        let t = midnight();
        let day = DateTime::from_timestamp(t, 0)
            .unwrap()
            .with_timezone(&Local)
            .date_naive();
        let mut rows = vec![
            sample(BAND_SLEEP_KIND, "6", t, t + 3600),
            sample(BAND_TRUSLEEP_KIND, "3", t + 600, t + 1200),
            sample(BAND_TRUSLEEP_KIND, "2", t + 1200, t + 2100),
            sample(BAND_TRUSLEEP_KIND, "4", t + 2100, t + 2400),
            sample(BAND_TRUSLEEP_KIND, "5", t + 7200, t + 7800),
        ];
        normalize_sleep(&mut rows, t, t + 86400);
        let summary = today_summary(&rows, day, None);
        assert_eq!(summary.stages, [1800, 600, 900, 300, 600]);
        assert_eq!(summary.sleep_seconds, 3900);
    }

    #[test]
    fn sleep_is_clipped_split_and_only_replaced_where_covered() {
        let t = midnight();
        let mut rows = vec![
            sample(BAND_SLEEP_KIND, "6", t - 3600, t + 3600),
            sample(BAND_TRUSLEEP_KIND, "4", t + 600, t + 1200),
            sample(BAND_TRUSLEEP_KIND, "3", t + 1200, t + 1800),
        ];
        normalize_sleep(&mut rows, t - 600, t + 2400);
        assert_eq!(
            rows.iter()
                .filter(|r| asleep(r))
                .map(|r| r.end - r.start)
                .sum::<i64>(),
            2400
        );
        let day = DateTime::from_timestamp(t, 0)
            .unwrap()
            .with_timezone(&Local)
            .date_naive();
        let summary = today_summary(&rows, day, None);
        assert_eq!(summary.stages, [1200, 600, 0, 600, 0]);
        assert_eq!(summary.sleep_seconds, 1800);
        assert_eq!(rows.last().map(|r| (r.start, r.end)), Some((t - 600, t)));
        assert_eq!(rows.first().unwrap().end, t + 2400);
        assert!(!asleep(&sample(BAND_SLEEP_KIND, "99", t, t + 1)));
    }
    #[test]
    fn overview_uses_latest_band_values_and_today_only() {
        let t = midnight();
        let mut rows = vec![
            sample("HKQuantityTypeIdentifierStepCount", "500", t, t + 60),
            sample("HKQuantityTypeIdentifierStepCount", "100", t - 60, t),
            Record {
                unit: "kcal".into(),
                ..sample(
                    "HKQuantityTypeIdentifierActiveEnergyBurned",
                    "18.50",
                    t,
                    t + 60,
                )
            },
            Record {
                unit: "m".into(),
                ..sample(
                    "HKQuantityTypeIdentifierDistanceWalkingRunning",
                    "1250",
                    t,
                    t + 60,
                )
            },
            sample("HKQuantityTypeIdentifierHeartRate", "70", t + 100, t + 100),
            sample("HKQuantityTypeIdentifierHeartRate", "80", t + 60, t + 60),
            sample(BAND_SLEEP_KIND, "7", t - 600, t + 600),
        ];
        let mut apple = rows[0].clone();
        apple.source = "Huawei Health".into();
        rows.push(apple);
        normalize_sleep(&mut rows, t - 3600, t + 3600);
        let summary = today(
            &rows,
            NaiveDate::from_ymd_opt(2026, 1, 15).unwrap(),
            Some(1000),
        );
        assert!(summary.contains(tr!("500 / 1000 (50%)", "500 / 1000 (%50)")));
        assert!(
            summary.contains(tr!("Calories · 18 kcal", "Kalori · 18 kcal"))
                || summary.contains(tr!("Calories · 19 kcal", "Kalori · 19 kcal"))
        );
        assert!(summary.contains(tr!("Distance · 1.25 km", "Mesafe · 1,25 km")));
        assert!(summary.contains(tr!("70 bpm", "70 atım/dk")));
        assert!(!summary.contains(tr!("80 bpm", "80 atım/dk")));
        assert!(summary.contains(tr!("0 h 10 min", "0 sa 10 dk")));

        let structured = today_summary(
            &rows,
            NaiveDate::from_ymd_opt(2026, 1, 15).unwrap(),
            Some(1000),
        );
        assert_eq!(structured.steps, Some(500));
        assert_eq!(structured.step_goal, Some(1000));
        assert_eq!(structured.distance_m, Some(1250.0));
        assert_eq!(structured.sleep_seconds, 600);
        assert_eq!(
            structured.heart_rate.as_ref().map(|(v, _)| v.as_str()),
            Some("70")
        );
    }
}
