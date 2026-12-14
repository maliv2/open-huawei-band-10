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
    zones: band::HeartRateZonesConfig,
    recovery: Option<u16>,
}

// History is sorted newest first. Limit each search to the session's [start, end).
pub(super) fn sessions(
    rows: &[Record],
    mut read_zones: impl FnMut(&str) -> Option<band::HeartRateZonesConfig>,
) -> Vec<Session> {
    let mut configs = BTreeMap::new();
    rows.iter()
        .filter(|r| is_workout(r) && DateTime::from_timestamp(r.start, 0).is_some())
        .take(100)
        .map(|workout| {
            let mut session = Session {
                start: workout.start,
                end: workout.end,
                pulse: Series::default(),
                oxygen: Series::default(),
                zones: *configs.entry(&workout.source).or_insert_with(|| {
                    read_zones(&workout.source)
                        .filter(|z| z.validate().is_ok())
                        .unwrap_or_default()
                }),
                recovery: crate::fitness::workout_recovery_minutes(&workout.value),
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

fn zone_seconds(pulse: &Series, start: i64, end: i64, limits: [u8; 5]) -> [i64; 5] {
    let mut seconds = [0; 5];
    for (&minute, &(sum, count)) in &pulse.minutes {
        let avg = sum / count as f64;
        if let Some(index) = limits.iter().rposition(|&limit| avg >= f64::from(limit)) {
            let from = start.div_euclid(60) * 60 + i64::from(minute) * 60;
            seconds[index] += ((from + 60).min(end) - from.max(start)).max(0);
        }
    }
    seconds
}

fn recovery_progress(end: i64, minutes: u16, now: i64) -> (i64, i64) {
    let total = i64::from(minutes) * 60;
    let elapsed = now.saturating_sub(end).clamp(0, total);
    (100 * elapsed / total, (total - elapsed + 59) / 60)
}

fn hours(minutes: i64) -> String {
    tr_format!("{} h {} min", "{} sa {} dk", minutes / 60, minutes % 60)
}

impl Session {
    fn append_zones(&self, body: &gtk::Box) {
        let title = text(tr!("Heart rate zones", "Nabız bölgeleri"));
        title.add_css_class("heading");
        body.append(&title);
        if self.pulse.count == 0 {
            body.append(&text(tr!(
                "Sync Activity to see time in each zone.",
                "Bölge sürelerini görmek için Aktivite verilerini eşitle."
            )));
            return;
        }
        let z = self.zones;
        let limits = [z.zone1, z.zone2, z.zone3, z.zone4, z.zone5];
        let durations = zone_seconds(&self.pulse, self.start, self.end, limits);
        let labels = [
            tr!("Warm-up", "Isınma"),
            tr!("Fat burning", "Yağ Yakma"),
            tr!("Aerobic", "Aerobik"),
            tr!("Anaerobic", "Anaerobik"),
            tr!("Extreme", "Ekstrem"),
        ];
        let grid = gtk::Grid::builder()
            .column_spacing(12)
            .row_spacing(8)
            .build();
        for i in (0..5).rev() {
            let row = (4 - i) as i32;
            let seconds = durations[i];
            let bar = gtk::ProgressBar::builder()
                .hexpand(true)
                .valign(gtk::Align::Center)
                .fraction(seconds as f64 / (self.end - self.start).max(1) as f64)
                .build();
            grid.attach(&text(labels[i]), 0, row, 1, 1);
            grid.attach(&bar, 1, row, 1, 1);
            grid.attach(
                &text(&tr_format!(
                    "{} min {:02} s",
                    "{} dk {:02} sn",
                    seconds / 60,
                    seconds % 60
                )),
                2,
                row,
                1,
                1,
            );
        }
        body.append(&grid);
        let threshold = limits[0];
        let note = text(&tr_format!(
            "Estimates use minute averages. Minutes without readings or below {threshold} bpm are excluded.",
            "Süreler dakika ortalamalarından tahmin edilir. Ölçüm olmayan veya nabzın {threshold} atım/dk altında kaldığı dakikalar sayılmaz."
        ));
        note.add_css_class("dim-label");
        body.append(&note);
    }

    fn append_recovery(&self, body: &gtk::Box) {
        let title = text(tr!("Recovery", "Toparlanma"));
        title.add_css_class("heading");
        body.append(&title);
        if let Some(minutes) = self.recovery {
            let label = text("");
            let bar = gtk::ProgressBar::new();
            body.append(&label);
            body.append(&bar);
            let end = self.end;
            let update = move |label: &gtk::Label, bar: &gtk::ProgressBar| {
                let (percent, left) = recovery_progress(end, minutes, Local::now().timestamp());
                let remaining = hours(left);
                let total = hours(i64::from(minutes));
                label.set_text(&tr_format!(
                    "{percent}% elapsed · {remaining} left · Total {total}",
                    "Geçen süre %{percent} · Kalan {remaining} · Toplam {total}"
                ));
                bar.set_fraction(percent as f64 / 100.0);
                left > 0
            };
            if update(&label, &bar) {
                let label = label.downgrade();
                let bar = bar.downgrade();
                glib::timeout_add_seconds_local(60, move || {
                    if let (Some(label), Some(bar)) = (label.upgrade(), bar.upgrade())
                        && update(&label, &bar)
                    {
                        return glib::ControlFlow::Continue;
                    }
                    glib::ControlFlow::Break
                });
            }
        } else {
            body.append(&text(tr!(
                "No recovery time recorded for this workout.",
                "Bu antrenman için toparlanma süresi kaydedilmemiş."
            )));
        }
        let note = text(tr!(
            "The band estimates how long to rest before your next intense workout. The percentage tracks time since this workout ended. It does not measure physical readiness.",
            "Bilekliğin önerdiği dinlenme süresi, bir sonraki yoğun antrenmanı planlamana yardımcı olur. Yüzde, antrenman bitiminden beri geçen süreyi gösterir. Fiziksel hazırlığını ölçmez."
        ));
        note.add_css_class("dim-label");
        body.append(&note);
    }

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
        self.append_zones(&body);
        self.append_recovery(&body);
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
    fn recovery_counts_elapsed_time_and_rounds_remaining_minutes_up() {
        assert_eq!(recovery_progress(100, 120, 90), (0, 120));
        assert_eq!(recovery_progress(100, 120, 3700), (50, 60));
        assert_eq!(recovery_progress(100, 120, 7299), (99, 1));
        assert_eq!(recovery_progress(100, 120, 7400), (100, 0));
    }

    #[test]
    fn zones_clip_edges_and_skip_gaps_and_low_pulse() {
        let mut pulse = Series::default();
        for (minute, value) in [
            (0, 90.),
            (1, 110.),
            (2, 130.),
            (3, 150.),
            (4, 89.),
            (6, 180.),
        ] {
            pulse.add(minute, value);
        }
        assert_eq!(
            zone_seconds(&pulse, 35, 375, [90, 110, 130, 150, 170]),
            [25, 60, 60, 60, 15]
        );
    }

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
        let result = sessions(&rows, |_| None);
        let session = &result[0];
        assert_eq!(session.pulse.count, 3);
        assert_eq!(session.pulse.minutes[&0], (180., 2));
        assert!(!session.pulse.minutes.contains_key(&1));
        assert_eq!((session.pulse.low, session.pulse.high), (80., 120.));
        assert_eq!(session.oxygen.minutes[&2], (97., 1));
    }
}
