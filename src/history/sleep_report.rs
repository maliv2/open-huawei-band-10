// Build this from the same normalized snapshot as the graph, on the archive worker.
use super::*;

fn stamp(at: i64) -> String {
    DateTime::from_timestamp(at, 0)
        .map(|d| {
            d.with_timezone(&Local)
                .format("%Y-%m-%d %H:%M:%S %:z")
                .to_string()
        })
        .unwrap_or_default()
}

fn interval(start: i64, end: i64) -> String {
    format!("{} → {}", stamp(start), stamp(end))
}

fn sample(row: &Record) -> Option<String> {
    let n = row.value.parse::<f64>().ok()?;
    if !n.is_finite() || n <= 0. {
        return None;
    }
    let value = row.value.replace('.', tr!(".", ","));
    Some(match (row.kind.as_str(), row.unit.as_str()) {
        ("HKQuantityTypeIdentifierHeartRate", "count/min") if (20.0..=250.0).contains(&n) => {
            tr_format!("HR {value} bpm", "KAH {value} atım/dk")
        }
        ("HKQuantityTypeIdentifierRestingHeartRate", "count/min")
            if (20.0..=250.0).contains(&n) =>
        {
            tr_format!("Resting HR {value} bpm", "Dinlenme KAH {value} atım/dk")
        }
        ("HKQuantityTypeIdentifierHeartRateVariabilitySDNN", "ms") => {
            format!("HRV (SDNN) {value} ms")
        }
        ("HKQuantityTypeIdentifierOxygenSaturation", "%") if n <= 100. => {
            tr_format!("SpO₂ {value}%", "SpO₂ %{value}")
        }
        (BAND_STRESS_KIND, "score") if n <= 100. => tr_format!("Stress {value}", "Stres {value}"),
        (BAND_EMOTION_KIND, _) => tr_format!("Emotion {}", "Duygu {}", emotion_label(&value)),
        ("HKQuantityTypeIdentifierStepCount", "count") => {
            tr_format!("{value} steps", "{value} adım")
        }
        ("HKQuantityTypeIdentifierActiveEnergyBurned", "kcal") => {
            tr_format!("Active energy {value} kcal", "Aktif kalori {value} kcal")
        }
        ("HKQuantityTypeIdentifierDistanceWalkingRunning", "m") => {
            tr_format!("Distance {value} m", "Mesafe {value} m")
        }
        _ => return None,
    })
}

pub(super) fn details(rows: &[Record], source: &str, spans: &[SleepSpan]) -> String {
    let (Some(first), Some(last)) = (spans.first(), spans.last()) else {
        return String::new();
    };
    let mut sessions = BTreeMap::<(i64, i64), Vec<String>>::new();
    let mut samples = BTreeMap::<(i64, i64), Vec<String>>::new();
    let mut has_hrv = false;
    for row in rows {
        if row.start >= last.end
            || (row.start < first.start && row.end <= first.start)
            || row.source != source
        {
            continue;
        }
        if let Some(label) = trusleep_metric_label(&row.kind) {
            // Session aggregates are never point measurements. Do not repeat them at
            // every minute or associate an unrelated session in a gap with this sleep.
            if !spans
                .iter()
                .any(|s| s.stage != 3 && s.start < row.end && s.end > row.start)
            {
                continue;
            }
            let Ok(n) = row.value.parse::<u64>() else {
                continue;
            };
            let value = match row.unit.as_str() {
                "ms" => format!("{n} ms"),
                "count/min" => tr_format!("{n} bpm", "{n} atım/dk"),
                "%" => tr_format!("{n}%", "%{n}"),
                "breaths/min" => tr_format!("{n} breaths/min", "{n} soluk/dk"),
                "raw" => tr_format!("{n} (raw)", "{n} (ham değer)"),
                _ => n.to_string(),
            };
            sessions
                .entry((row.start, row.end))
                .or_default()
                .push(format!("{label} {value}"));
            continue;
        }
        let i = spans.partition_point(|span| span.end <= row.start);
        if spans.get(i).is_none_or(|span| row.start < span.start) {
            continue;
        }
        if let Some(value) = sample(row) {
            has_hrv |= row.kind == "HKQuantityTypeIdentifierHeartRateVariabilitySDNN";
            samples.entry((row.start, row.end)).or_default().push(value);
        }
    }
    let mut lines = Vec::new();
    if !sessions.is_empty() {
        lines.push(tr!("TruSleep session summaries", "TruSleep oturum özetleri").into());
        for ((start, end), values) in sessions {
            lines.push(interval(start, end));
            lines.push(values.join(" · "));
        }
        lines.push(String::new());
    }
    lines.push(
        tr!(
            "Stages and recorded measurements (local time)",
            "Evreler ve kayıtlı ölçümler (yerel saat)"
        )
        .into(),
    );
    if !has_hrv {
        lines.push(
            tr!(
                "No individual HRV samples recorded.",
                "Zaman damgalı tekil HRV ölçümü yok."
            )
            .into(),
        );
    }
    let mut samples = samples.into_iter().peekable();
    let labels = stage_labels();
    let mut previous = first.start;
    for span in spans {
        lines.push(String::new());
        if previous < span.start {
            lines.push(format!(
                "{} · {}",
                interval(previous, span.start),
                tr!("No stage recorded", "Evre kaydı yok")
            ));
        }
        previous = span.end;
        let length = span.end - span.start;
        lines.push(format!(
            "{} · {} · {}:{:02}:{:02}",
            interval(span.start, span.end),
            labels[span.stage],
            length / 3600,
            length / 60 % 60,
            length % 60
        ));
        while let Some(((start, end), values)) = samples.next_if(|((at, _), _)| *at < span.end) {
            let time = if end > start {
                interval(start, end)
            } else {
                stamp(start)
            };
            lines.push(format!("  {time}  {}", values.join(" · ")));
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    const SOURCE: &str = "HUAWEI Band 10 (test)";
    const HEART: &str = "HKQuantityTypeIdentifierHeartRate";
    fn row(at: i64, kind: &str, unit: &str, value: &str) -> Record {
        Record {
            start: at,
            end: at,
            source: SOURCE.into(),
            kind: kind.into(),
            unit: unit.into(),
            value: value.into(),
        }
    }
    #[test]
    fn matches_exact_stage_boundaries_and_preserves_irregular_samples() {
        let spans = [
            SleepSpan {
                start: 0,
                end: 120,
                stage: 0,
            },
            SleepSpan {
                start: 120,
                end: 150,
                stage: 3,
            },
            SleepSpan {
                start: 150,
                end: 310,
                stage: 1,
            },
            SleepSpan {
                start: 310,
                end: 610,
                stage: 2,
            },
        ];
        let rows = [
            row(610, HEART, "count/min", "111"),
            row(
                598,
                "HKQuantityTypeIdentifierHeartRateVariabilitySDNN",
                "ms",
                "32.5",
            ),
            row(310, "HKQuantityTypeIdentifierOxygenSaturation", "%", "96"),
            row(310, HEART, "count/min", "62"),
            Record {
                end: 201,
                ..row(179, BAND_STRESS_KIND, "score", "27")
            },
            row(120, HEART, "count/min", "70"),
            row(119, HEART, "count/min", "64"),
            Record {
                source: "HUAWEI Band 10 (other)".into(),
                ..row(65, HEART, "count/min", "133")
            },
            row(0, HEART, "count/min", "61"),
            row(-1, HEART, "count/min", "122"),
        ];
        let report = details(&rows, SOURCE, &spans);
        let labels = stage_labels();
        let mut text = report.as_str();
        for item in [
            labels[0],
            &stamp(119),
            labels[3],
            tr!("HR 70 bpm", "KAH 70 atım/dk"),
            labels[1],
            &interval(179, 201),
            labels[2],
            tr!("SpO₂ 96%", "SpO₂ %96"),
            tr!("HRV (SDNN) 32.5 ms", "HRV (SDNN) 32,5 ms"),
        ] {
            text = text.split_once(item).unwrap().1;
        }
        assert!(
            report
                .lines()
                .any(|line| line.contains("SpO₂") && line.contains(tr!("HR 62", "KAH 62")))
        );
        assert_eq!(report.matches(tr!(" bpm", " atım/dk")).count(), 4);
        assert!(!report.contains("HUAWEI"));
        assert!(!report.contains(labels[4]));
    }

    #[test]
    fn session_hrv_is_not_repeated_in_samples_or_assigned_to_a_gap() {
        let spans = [
            SleepSpan {
                start: 10,
                end: 120,
                stage: 0,
            },
            SleepSpan {
                start: 240,
                end: 360,
                stage: 4,
            },
        ];
        let rows = [
            Record {
                end: 130,
                ..row(0, BAND_TRUSLEEP_HRV_KIND, "ms", "44")
            },
            Record {
                end: 200,
                ..row(140, BAND_TRUSLEEP_HRV_KIND, "ms", "57")
            },
            row(140, HEART, "count/min", "91"),
            row(300, HEART, "count/min", "63"),
        ];
        let report = details(&rows, SOURCE, &spans);
        assert_eq!(report.matches("44 ms").count(), 1);
        assert!(!report.contains("57 ms"));
        assert!(report.contains(tr!("No individual HRV", "Zaman damgalı tekil HRV")));
        assert!(report.contains(tr!("No stage recorded", "Evre kaydı yok")));
        assert!(report.contains(stage_labels()[4]));
        assert_eq!(report.matches(tr!(" bpm", " atım/dk")).count(), 1);
        assert!(details(&rows, SOURCE, &[]).is_empty());
    }

    #[test]
    fn clipboard_keeps_every_minute_across_midnight() {
        let midnight = NaiveDate::from_ymd_opt(2026, 1, 15)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap()
            .and_local_timezone(Local)
            .unwrap()
            .timestamp();
        let start = midnight - 3600;
        let spans = [SleepSpan {
            start,
            end: start + 480 * 60,
            stage: 1,
        }];
        let rows = (0..480)
            .rev()
            .map(|i| row(start + i * 60, HEART, "count/min", "59"))
            .collect::<Vec<_>>();
        let report = details(&rows, SOURCE, &spans);
        assert_eq!(
            report.matches(tr!("HR 59 bpm", "KAH 59 atım/dk")).count(),
            480
        );
        assert!(report.contains("2026-01-14 23:00:00"));
        assert!(report.contains("2026-01-15 06:59:00"));
    }
}
