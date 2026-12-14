use super::*;
use archive::Record;
use chart::Metric;

pub(super) fn is_workout(row: &Record) -> bool {
    row.kind.starts_with("HKWorkoutActivityType") || row.kind == crate::fitness::BAND_WORKOUT_KIND
}

#[derive(Default)]
struct Series {
    minutes: BTreeMap<i32, (f64, usize)>,
    sum: f64,
    count: usize,
    low: f64,
    high: f64,
}

impl Series {
    fn add(&mut self, minute: i32, value: f64) {
        let entry = self.minutes.entry(minute).or_default();
        entry.0 += value;
        entry.1 += 1;
        self.sum += value;
        if self.count == 0 || value < self.low {
            self.low = value;
        }
        self.high = self.high.max(value);
        self.count += 1;
    }

    fn append(&self, parent: &gtk::Box, title: &str, metric: Metric, base: i64, last: i32) {
        if self.count == 0 {
            parent.append(&text(&tr_format!(
                "{title} · No readings during this workout",
                "{title} · Bu antrenmanda ölçüm kaydı yok"
            )));
            return;
        }
        let avg = metric.value(self.sum / self.count as f64);
        let low = metric.value(self.low);
        let high = metric.value(self.high);
        parent.append(&text(&tr_format!(
            "Average {avg} · Min {low} · Max {high}",
            "Ortalama {avg} · En düşük {low} · En yüksek {high}"
        )));
        let values = self
            .minutes
            .iter()
            .map(|(&k, &(sum, n))| (k, sum / n as f64))
            .collect();
        chart::workout(parent, title, metric, values, base, last);
    }
}

pub(super) struct Session {
    start: i64,
    end: i64,
    pulse: Series,
    oxygen: Series,
}

// History is sorted newest first. Limit each search to the session's [start, end).
pub(super) fn sessions(rows: &[Record]) -> Vec<Session> {
    rows.iter()
        .filter(|r| is_workout(r) && DateTime::from_timestamp(r.start, 0).is_some())
        .take(100)
        .map(|workout| {
            let mut session = Session {
                start: workout.start,
                end: workout.end,
                pulse: Series::default(),
                oxygen: Series::default(),
            };
            let first = rows.partition_point(|r| r.start >= workout.end);
            for r in rows[first..]
                .iter()
                .take_while(|r| r.start >= workout.start)
            {
                if r.source != workout.source {
                    continue;
                }
                let Ok(value) = r.value.parse::<f64>() else {
                    continue;
                };
                let minute = (r.start.div_euclid(60) - workout.start.div_euclid(60)) as i32;
                match (r.kind.as_str(), r.unit.as_str()) {
                    ("HKQuantityTypeIdentifierHeartRate", "count/min")
                        if (20.0..=250.0).contains(&value) =>
                    {
                        session.pulse.add(minute, value)
                    }
                    ("HKQuantityTypeIdentifierOxygenSaturation", "%")
                        if (1.0..=100.0).contains(&value) =>
                    {
                        session.oxygen.add(minute, value)
                    }
                    _ => {}
                }
            }
            session
        })
        .collect()
}

impl Session {
    pub(super) fn show(&self, row: &adw::ActionRow, subtitle: &str) {
        let dialog = adw::Dialog::builder()
            .title(tr!("Workout details", "Antrenman ayrıntıları"))
            .content_width(680)
            .content_height(660)
            .build();
        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&adw::HeaderBar::new());
        let (scroll, body) = page_clamped(660);
        let heading = text(subtitle);
        heading.set_selectable(false);
        heading.add_css_class("title-3");
        body.append(&heading);
        let stamp = |t| {
            DateTime::from_timestamp(t, 0)
                .map(|d| {
                    d.with_timezone(&Local)
                        .format("%d.%m.%Y %H:%M:%S")
                        .to_string()
                })
                .unwrap_or_default()
        };
        body.append(&text(&format!(
            "{} → {}",
            stamp(self.start),
            stamp(self.end)
        )));
        let base = self.start.div_euclid(60) * 60;
        let last = ((self.end.saturating_sub(base).saturating_sub(1) / 60).max(0)) as i32;
        if self.pulse.count + self.oxygen.count > 0 {
            let note = text(tr!(
                "Minute averages from synced activity. Gaps indicate missing readings.",
                "Eşitlenen aktivite kayıtlarının dakika ortalamaları. Boşluklar ölçüm olmayan zamanları gösterir."
            ));
            note.add_css_class("dim-label");
            body.append(&note);
        }
        self.pulse
            .append(&body, tr!("Heart rate", "Nabız"), Metric::Pulse, base, last);
        self.oxygen
            .append(&body, "SpO₂", Metric::Oxygen, base, last);
        toolbar.set_content(Some(&scroll));
        dialog.set_child(Some(&toolbar));
        dialog.set_focus(Some(&scroll));
        dialog.present(Some(row));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn workout_uses_only_matching_timed_samples_and_preserves_gaps() {
        let sample = |start, value: &str| Record {
            source: "Test".into(),
            kind: "HKQuantityTypeIdentifierHeartRate".into(),
            unit: "count/min".into(),
            start,
            end: start,
            value: value.into(),
        };
        let rows = [
            sample(300, "180"),
            Record {
                source: "Other".into(),
                ..sample(270, "160")
            },
            Record {
                kind: "HKQuantityTypeIdentifierOxygenSaturation".into(),
                unit: "%".into(),
                ..sample(260, "97")
            },
            sample(240, "120"),
            sample(180, "255"),
            sample(135, "100"),
            sample(120, "80"),
            Record {
                kind: crate::fitness::BAND_WORKOUT_KIND.into(),
                end: 300,
                ..sample(120, "Test")
            },
            sample(119, "70"),
        ];
        let result = sessions(&rows);
        let session = &result[0];
        assert_eq!(session.pulse.count, 3);
        assert_eq!(session.pulse.minutes[&0], (180., 2));
        assert!(!session.pulse.minutes.contains_key(&1));
        assert_eq!((session.pulse.low, session.pulse.high), (80., 120.));
        assert_eq!(session.oxygen.minutes[&2], (97., 1));
    }
}
