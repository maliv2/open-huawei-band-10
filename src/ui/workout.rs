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
        let summary = tr_format!(
            "Average {avg} · Min {low} · Max {high}",
            "Ortalama {avg} · En düşük {low} · En yüksek {high}"
        );
        let values = self
            .minutes
            .iter()
            .map(|(&k, &(sum, n))| (k, sum / n as f64))
            .collect();
        chart::workout(parent, title, metric, values, base, last, &summary);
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
    match (minutes / 60, minutes % 60) {
        (0, m) => tr_format!("{m} min", "{m} dk"),
        (h, 0) => tr_format!("{h} h", "{h} sa"),
        (h, m) => tr_format!("{h} h {m} min", "{h} sa {m} dk"),
    }
}

fn caption(value: &str) -> gtk::Label {
    let label = text(value);
    label.add_css_class("caption");
    label.add_css_class("dim-label");
    label
}

fn card(body: &gtk::Box) -> gtk::Box {
    let section = gtk::Box::new(gtk::Orientation::Vertical, 12);
    section.add_css_class("card");
    section.add_css_class("section-card");
    body.append(&section);
    section
}

fn recovery_ring(percent: Rc<Cell<i64>>) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .content_width(94)
        .content_height(94)
        .build();
    area.add_css_class("steps");
    area.set_draw_func(move |widget, cr, w, h| {
        use std::f64::consts::{FRAC_PI_2, TAU};
        let color = widget.color();
        let radius = f64::from(w.min(h)) / 2. - 5.;
        cr.translate(f64::from(w) / 2., f64::from(h) / 2.);
        cr.set_line_width(8.);
        cr.set_line_cap(gtk::cairo::LineCap::Round);
        for (fraction, alpha) in [(1., 0.15), (percent.get() as f64 / 100., 1.)] {
            if fraction > 0. {
                cr.set_source_rgba(
                    color.red().into(),
                    color.green().into(),
                    color.blue().into(),
                    alpha,
                );
                cr.arc(0., 0., radius, -FRAC_PI_2, TAU * fraction - FRAC_PI_2);
                let _ = cr.stroke();
            }
        }
    });
    area
}

impl Session {
    fn append_zones(&self, body: &gtk::Box) {
        let section = card(body);
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 9);
        head.append(&Metric::Pulse.icon(23));
        let title = text(tr!("Heart rate zones", "Nabız bölgeleri"));
        title.add_css_class("heading");
        title.set_hexpand(true);
        head.append(&title);
        section.append(&head);
        if self.pulse.count == 0 {
            section.append(&caption(tr!(
                "Sync Activity to see time in each zone.",
                "Bölge sürelerini görmek için Aktivite verilerini eşitle."
            )));
            return;
        }
        head.append(&caption(tr!("min:sec", "dk:sn")));
        let z = self.zones;
        let limits = [z.zone1, z.zone2, z.zone3, z.zone4, z.zone5];
        let durations = zone_seconds(&self.pulse, self.start, self.end, limits);
        let labels = [
            (tr!("Warm-up", "Isınma"), "oxygen"),
            (tr!("Fat burning", "Yağ Yakma"), "steps"),
            (tr!("Aerobic", "Aerobik"), "stress"),
            (tr!("Anaerobic", "Anaerobik"), "calories"),
            (tr!("Extreme", "Ekstrem"), "pulse"),
        ];
        let grid = gtk::Grid::builder()
            .column_spacing(12)
            .row_spacing(9)
            .build();
        for i in (0..5).rev() {
            let row = (4 - i) as i32;
            let seconds = durations[i];
            let (name, tone) = labels[i];
            let bar = gtk::ProgressBar::builder()
                .hexpand(true)
                .valign(gtk::Align::Center)
                .fraction(seconds as f64 / (self.end - self.start).max(1) as f64)
                .build();
            bar.add_css_class("zone");
            bar.add_css_class(tone);
            let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            dot.set_valign(gtk::Align::Center);
            dot.add_css_class("phase");
            dot.add_css_class(tone);
            let time = text(&format!("{:02}:{:02}", seconds / 60, seconds % 60));
            time.add_css_class("workout-time");
            time.set_xalign(1.);
            let range = match limits.get(i + 1) {
                Some(max) => format!("{}–{}", limits[i], max - 1),
                None => format!("{}+", limits[i]),
            };
            grid.attach(&dot, 0, row, 1, 1);
            grid.attach(&text(name), 1, row, 1, 1);
            grid.attach(&caption(&range), 2, row, 1, 1);
            grid.attach(&bar, 3, row, 1, 1);
            grid.attach(&time, 4, row, 1, 1);
        }
        section.append(&grid);
        let threshold = limits[0];
        section.append(&caption(&tr_format!(
            "Estimated from minute averages. Missing readings and rates below {threshold} bpm are excluded.",
            "Dakikalık ortalamalara göre tahmin edilir. Eksik ölçümler ve {threshold} atım/dk altı hariçtir."
        )));
    }

    fn append_recovery(&self, body: &gtk::Box) {
        let section = card(body);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 20);
        let info = gtk::Box::new(gtk::Orientation::Vertical, 5);
        info.set_valign(gtk::Align::Center);
        let title = text(tr!("Recovery", "Toparlanma"));
        title.add_css_class("heading");
        info.append(&title);
        if let Some(minutes) = self.recovery {
            let percent = Rc::new(Cell::new(0));
            let ring = recovery_ring(percent.clone());
            let overlay = gtk::Overlay::new();
            overlay.set_valign(gtk::Align::Center);
            overlay.set_child(Some(&ring));
            let label = text("");
            label.set_halign(gtk::Align::Center);
            label.add_css_class("steps");
            label.add_css_class("phase-value");
            overlay.add_overlay(&label);
            row.append(&overlay);
            let duration = text("");
            duration.add_css_class("phase-value");
            info.append(&duration);
            let end = self.end;
            let total = hours(i64::from(minutes));
            let update =
                move |label: &gtk::Label, duration: &gtk::Label, ring: &gtk::DrawingArea| {
                    let (value, left) = recovery_progress(end, minutes, Local::now().timestamp());
                    label.set_text(&tr_format!("{value}%", "%{value}"));
                    percent.set(value);
                    ring.queue_draw();
                    let remaining = if left == 0 {
                        tr!("Complete", "Tamamlandı").to_owned()
                    } else {
                        tr_format!("{} left", "{} kaldı", hours(left))
                    };
                    duration.set_text(&tr_format!(
                        "{remaining} · {total} total",
                        "{remaining} · Toplam {total}"
                    ));
                    left > 0
                };
            if update(&label, &duration, &ring) {
                let label = label.downgrade();
                let duration = duration.downgrade();
                let ring = ring.downgrade();
                glib::timeout_add_seconds_local(60, move || {
                    if let (Some(label), Some(duration), Some(ring)) =
                        (label.upgrade(), duration.upgrade(), ring.upgrade())
                        && update(&label, &duration, &ring)
                    {
                        return glib::ControlFlow::Continue;
                    }
                    glib::ControlFlow::Break
                });
            }
            info.append(&caption(tr!(
                "Use the estimated rest time to plan your next intense workout. The ring shows time elapsed, not physical readiness.",
                "Halka, bir sonraki yoğun antrenmana kadar önerilen dinlenme süresinin ne kadarının geçtiğini gösterir."
            )));
        } else {
            info.append(&caption(tr!(
                "The band did not report a rest time before your next intense workout.",
                "Bileklik bu antrenman için önerilen dinlenme süresini bildirmedi."
            )));
        }
        row.append(&info);
        section.append(&row);
    }

    pub(super) fn show(&self, row: &adw::ActionRow, subtitle: &str) {
        let dialog = adw::Dialog::builder()
            .title(tr!("Workout details", "Antrenman ayrıntıları"))
            .content_width(680)
            .content_height(740)
            .build();
        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&adw::HeaderBar::new());
        let (scroll, body) = page_clamped(660);
        body.set_margin_top(12);
        body.set_spacing(14);
        let summary = gtk::Box::new(gtk::Orientation::Vertical, 5);
        let (name, details) = subtitle.split_once(" · ").unwrap_or((subtitle, ""));
        let heading = text(name);
        heading.add_css_class("title-2");
        summary.append(&heading);
        if !details.is_empty() {
            summary.append(&text(details));
        }
        if let (Some(start), Some(end)) = (
            DateTime::from_timestamp(self.start, 0),
            DateTime::from_timestamp(self.end, 0),
        ) {
            let start = start.with_timezone(&Local);
            let end = end.with_timezone(&Local);
            let format = if start.date_naive() == end.date_naive() {
                "%H:%M:%S"
            } else {
                "%d.%m.%Y  %H:%M:%S"
            };
            summary.append(&caption(&format!(
                "{} – {}",
                start.format("%d.%m.%Y   ·   %H:%M:%S"),
                end.format(format)
            )));
        }
        body.append(&summary);
        append_route(&body, self.start, self.end);
        self.append_zones(&body);
        self.append_recovery(&body);
        let base = self.start.div_euclid(60) * 60;
        let last = ((self.end.saturating_sub(base).saturating_sub(1) / 60).max(0)) as i32;
        if self.pulse.count + self.oxygen.count > 0 {
            let note = caption(tr!(
                "Charts show minute averages. Gaps indicate missing readings.",
                "Grafiklerdeki boşluklar ölçüm yapılmayan dakikaları gösterir."
            ));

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

fn append_route(body: &gtk::Box, start: i64, end: i64) {
    let slot = gtk::Box::new(gtk::Orientation::Vertical, 6);
    slot.set_visible(false);
    body.append(&slot);
    glib::spawn_future_local(async move {
        let Ok(Ok(points)) = gio::spawn_blocking(move || crate::route::load(start, end)).await
        else {
            slot.append(&caption(tr!(
                "Could not load GPS data.",
                "GPS verileri yüklenemedi."
            )));
            slot.set_visible(true);
            return;
        };
        if points.len() < 2 {
            return;
        }
        let distance = points
            .windows(2)
            .filter_map(|w| w[1].step(w[0]))
            .sum::<f64>();
        if distance <= 0. {
            return;
        }
        let section = card(&slot);
        section.append(&text(&tr_format!(
            "Phone GPS · {:.2} km",
            "Telefon GPS · {:.2} km",
            distance / 1000.
        )));
        let area = gtk::DrawingArea::builder()
            .content_height(185)
            .hexpand(true)
            .build();
        let origin = points[0];
        let coords = points.iter().map(|p| p.offset(origin)).collect::<Vec<_>>();
        let (mut left, mut right, mut top, mut bottom) = (0f64, 0f64, 0f64, 0f64);
        for &(x, y) in &coords {
            left = left.min(x);
            right = right.max(x);
            top = top.min(y);
            bottom = bottom.max(y);
        }
        area.set_draw_func(move |_, cr, w, h| {
            let (w, h) = (f64::from(w), f64::from(h));
            let scale =
                ((w - 24.) / (right - left).max(1.)).min((h - 24.) / (bottom - top).max(1.));
            cr.set_line_width(3.);
            cr.set_line_join(gtk::cairo::LineJoin::Round);
            cr.set_source_rgb(0.12, 0.62, 0.77);
            for (i, &(x, y)) in coords.iter().enumerate() {
                let x = w / 2. + (x - (left + right) / 2.) * scale;
                let y = h / 2. + (y - (top + bottom) / 2.) * scale;
                if i == 0 || points[i].step(points[i - 1]).is_none() {
                    cr.move_to(x, y)
                } else {
                    cr.line_to(x, y)
                }
            }
            let _ = cr.stroke();
            for (i, color) in [
                (0, (0.2, 0.73, 0.42)),
                (coords.len() - 1, (0.93, 0.35, 0.21)),
            ] {
                let (x, y) = coords[i];
                cr.set_source_rgb(color.0, color.1, color.2);
                cr.arc(
                    w / 2. + (x - (left + right) / 2.) * scale,
                    h / 2. + (y - (top + bottom) / 2.) * scale,
                    5.,
                    0.,
                    std::f64::consts::TAU,
                );
                let _ = cr.fill();
            }
        });
        section.append(&area);
        section.append(&caption(tr!(
            "Green start · Red finish · Estimated distance from recorded points only",
            "Yeşil başlangıç · Kırmızı bitiş · Mesafe kayıtlı noktalardan tahmin edilir"
        )));
        slot.set_visible(true);
    });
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
