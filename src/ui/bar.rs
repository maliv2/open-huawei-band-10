// Omarchy reads a small, private snapshot. Only the GTK process talks to BlueZ.
use super::*;
use serde_json::{Value, json};
use std::{io::Write, time::Instant};

#[derive(Default)]
pub(super) struct Bar {
    pub(super) enabled: Cell<bool>,
    pub phone_connected: Cell<bool>,
    pub battery: Cell<Option<u8>>,
    // None until the selected band reports live measurement support.
    pub calibration: Cell<Option<bool>>,
    pub stop: RefCell<Option<Arc<AtomicBool>>>,
    pub(super) readings: RefCell<Value>,
    pending: Cell<Option<(&'static str, Instant)>>,
    active: Cell<Option<&'static str>>,
    result: Cell<Option<(&'static str, bool, Instant)>>,
    previous: RefCell<Value>,
}

fn path() -> PathBuf {
    glib::user_runtime_dir().join("huawei-band-linux-bar.json")
}

pub(super) fn readings(
    rows: &[archive::Record],
    today: chrono::NaiveDate,
    summary: &history::TodaySummary,
) -> Value {
    let mut data = json!({
        "day": today.to_string(), "steps": summary.steps, "goal": summary.step_goal,
        "calories": summary.calories.map(f64::round)
    });

    let mut sleep_day = None;
    // normalize_sleep returns newest first and splits intervals at local midnight.
    for row in rows {
        if !row.source.starts_with("HUAWEI Band 10 (") {
            continue;
        }
        let Some(time) = Local.timestamp_opt(row.start, 0).single() else {
            continue;
        };
        let day = time.date_naive();
        if (today - day).num_days() >= 7 {
            break;
        }
        if day > today {
            continue;
        }
        if sleep_day.is_none() && history::asleep(row) && row.end > row.start {
            sleep_day = Some(day);
        }
        let (key, max) = match row.kind.as_str() {
            "HKQuantityTypeIdentifierHeartRate" => ("heart", 250),
            "HKQuantityTypeIdentifierOxygenSaturation" => ("oxygen", 100),
            crate::fitness::BAND_STRESS_KIND => ("stress", 99),
            _ => continue,
        };
        if data[key].is_null()
            && let Ok(value) = row.value.parse::<u8>()
            && (1..=max).contains(&value)
        {
            data[key] = json!([value, time.format("%Y-%m-%d %H:%M").to_string()]);
        }
    }
    if let Some(day) = sleep_day {
        let fallback;
        let sleep = if day == today {
            summary
        } else {
            fallback = history::dashboard_summary(rows, day, None);
            &fallback
        };
        data["sleep"] = json!([sleep.sleep_seconds / 60, day.to_string()]);
        data["stages"] = json!(
            sleep
                .stages
                .map(|seconds| (seconds > 0).then_some(seconds / 60))
        );
    }
    data
}

impl Bar {
    pub(super) fn action_label(&self, key: &str) -> Option<&'static str> {
        if self.pending.get().is_some_and(|p| p.0 == key) {
            return Some(tr!("Queued", "Sırada"));
        }
        if self.active.get() == Some(key) {
            return Some(tr!("Running…", "İşleniyor…"));
        }
        self.result
            .get()
            .filter(|(k, _, at)| *k == key && at.elapsed() < Duration::from_secs(3))
            .map(|(_, ok, _)| {
                if ok {
                    tr!("Done", "Tamamlandı")
                } else {
                    tr!("Failed", "Başarısız")
                }
            })
    }
    pub fn reset_target(&self) {
        self.battery.take();
        self.calibration.take();
        self.clear_requests();
    }
    pub fn clear_requests(&self) {
        self.pending.take();
        self.result.take();
    }

    pub fn update(&self, data: Value) {
        self.readings.replace(data);
        self.publish();
    }

    pub(super) fn disable(&self) {
        self.enabled.set(false);
        self.previous.take();
        cleanup();
    }

    fn publish(&self) {
        if !self.enabled.get() {
            return;
        }
        let result = self
            .result
            .get()
            .filter(|(_, _, at)| at.elapsed() < Duration::from_secs(8));
        let data = json!({
            "battery": self.battery.get(), "turkish": crate::i18n::turkish(),
            "values": *self.readings.borrow(), "connected": self.phone_connected.get() || band::connected(),
            "waiting": self.pending.get().map(|p| p.0), "active": self.active.get(),
            "success": result.filter(|r| r.1).map(|r| r.0),
            "failed": result.filter(|r| !r.1).map(|r| r.0)
        });
        if *self.previous.borrow() == data {
            return;
        }
        let write = || -> Result<()> {
            let mut file = tempfile::NamedTempFile::new_in(glib::user_runtime_dir())?;
            file.write_all(&serde_json::to_vec(&data)?)?;
            file.persist(path())?;
            Ok(())
        };
        if write().is_ok() {
            self.previous.replace(data);
        }
    }

    pub fn start(&self, key: &'static str) {
        self.active.set(Some(key));
        self.result.set(None);
        self.publish();
    }

    pub fn measuring(&self) -> bool {
        self.active.get().is_some()
    }

    pub fn finish_phone(&self, reading: Option<(i64, u8)>) {
        if let (Some(key), Some((stamp, n))) = (self.active.get(), reading)
            && let Some(time) = Local.timestamp_opt(stamp, 0).single()
        {
            self.readings.borrow_mut()[key] = json!([n, time.format("%Y-%m-%d %H:%M").to_string()]);
        }
        self.finish(reading.is_some());
    }

    pub fn finish(&self, success: bool) {
        if let Some(key) = self.active.take() {
            self.result.set(Some((key, success, Instant::now())));
            self.publish();
        }
    }

    pub fn tick(&self, ui: &Rc<Ui>) {
        self.publish();
        let Some((key, since)) = self.pending.get() else {
            return;
        };
        if since.elapsed() > Duration::from_secs(90) {
            self.pending.take();
            ui.measurement.set_text(tr!(
                "Measurement request expired.",
                "Ölçüm isteğinin süresi doldu."
            ));
            self.result.set(Some((key, false, Instant::now())));
            self.publish();
            return;
        }
        if ui.device_busy.get()
            || ui.busy.get()
            || ui.scan_busy.get()
            || ui.pending_weather_location.borrow().is_some()
            || ui.pending_sync.get().is_some()
        {
            return;
        }
        self.pending.take();
        if ui.phone.borrow().is_some() {
            self.start(key);
            if !iphone::send(ui, if key == "heart" { "pulse" } else { "stress" }) {
                self.finish(false);
            }
            return;
        }
        let band = ui
            .sync_target
            .borrow()
            .as_ref()
            .map(|target| target.band.clone())
            .filter(|_| ui.archive.borrow().is_some());
        match (key, band, self.calibration.get()) {
            ("heart", Some(band), Some(_)) => measure_heart(ui.clone(), band),
            ("stress", Some(band), Some(calibrate)) => measure_stress(ui.clone(), band, calibrate),
            _ => {
                ui.measurement.set_text(tr!(
                    "Live measurement unavailable. Connect the band and sync all.",
                    "Canlı ölçüm kullanılamıyor. Bilekliği bağla ve tümünü eşitle."
                ));
                self.result.set(Some((key, false, Instant::now())));
                self.publish();
            }
        }
    }
}

pub(super) fn command(ui: &Rc<Ui>, key: Option<&str>) {
    let bar = &ui.bar;
    ui.window.set_hide_on_close(true);
    bar.enabled.set(true);
    request(ui, key);
}

pub(super) fn request(ui: &Rc<Ui>, key: Option<&str>) {
    let bar = &ui.bar;
    let keys = ["heart", "stress"];
    if let Some(metric) = keys.into_iter().find(|&k| Some(k) == key) {
        if bar.active.get() == Some(metric) {
            if let Some(link) = ui.phone.borrow().as_ref() {
                link.state.lock().unwrap().cancel();
            } else if let Some(stop) = bar.stop.borrow().as_ref() {
                stop.store(true, Ordering::Relaxed);
            }
        } else if bar.pending.get().is_some_and(|p| p.0 == metric) {
            bar.pending.take();
            ui.measurement.set_text("");
        } else if bar.pending.get().is_none() && bar.active.get() != Some(metric) {
            bar.result.set(None);
            bar.pending.set(Some((metric, Instant::now())));
            ui.measurement.set_text(tr!(
                "Measurement queued. Click again to cancel.",
                "Ölçüm sırada. İptal etmek için tekrar tıkla."
            ));
        }
    }
    bar.tick(ui);
}

pub(super) fn cleanup() {
    let _ = std::fs::remove_file(path());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_band_clears_queued_measurements_and_previous_results() {
        let bar = Bar::default();
        bar.calibration.set(Some(true));
        bar.battery.set(Some(80));
        bar.pending.set(Some(("heart", Instant::now())));
        bar.result.set(Some(("stress", true, Instant::now())));
        bar.reset_target();
        assert_eq!(bar.calibration.get(), None);
        assert_eq!(bar.battery.get(), None);
        assert_eq!(bar.pending.get(), None);
        assert_eq!(bar.result.get(), None);
    }

    #[test]
    fn phone_result_replaces_old_value_before_finishing() {
        let bar = Bar::default();
        bar.start("heart");
        bar.finish_phone(Some((1700000000, 78)));
        assert!(!bar.measuring());
        assert_eq!(bar.readings.borrow()["heart"][0], 78);
        bar.start("heart");
        bar.finish_phone(None);
        assert_eq!(bar.readings.borrow()["heart"][0], 78);
        assert_eq!(bar.action_label("heart"), Some(tr!("Failed", "Başarısız")));
    }

    #[test]
    fn measurement_labels_are_scoped_to_the_metric_and_expire() {
        let bar = Bar::default();
        bar.active.set(Some("heart"));
        assert_eq!(
            bar.action_label("heart"),
            Some(tr!("Running…", "İşleniyor…"))
        );
        assert_eq!(bar.action_label("stress"), None);
        bar.active.take();
        bar.result.set(Some(("heart", false, Instant::now())));
        assert_eq!(bar.action_label("heart"), Some(tr!("Failed", "Başarısız")));
        bar.result.set(Some((
            "heart",
            false,
            Instant::now() - Duration::from_secs(4),
        )));
        assert_eq!(bar.action_label("heart"), None);
    }

    #[test]
    fn show_recent_band_samples_without_carrying_daily_totals_forward() {
        let day = chrono::NaiveDate::from_ymd_opt(2026, 12, 14).unwrap();
        let at = day
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_local_timezone(Local)
            .unwrap()
            .timestamp();
        let row = |kind: &str, value: &str, age: i64| archive::Record {
            source: "HUAWEI Band 10 (fixture)".into(),
            start: at - age,
            end: at - age + 600,
            kind: kind.into(),
            unit: "count".into(),
            value: value.into(),
        };
        let mut rows = vec![
            row("HKQuantityTypeIdentifierHeartRate", "<b>72</b>", 0),
            row("HKQuantityTypeIdentifierHeartRate", "72", 60),
            row("HKQuantityTypeIdentifierHeartRate", "55", 120),
            row("HKQuantityTypeIdentifierStepCount", "2000", 86400),
            row("HKQuantityTypeIdentifierOxygenSaturation", "98", 86400),
            row(crate::fitness::BAND_STRESS_KIND, "24", 8 * 86400),
            row(crate::fitness::BAND_SLEEP_KIND, "6", 86400),
            row(crate::fitness::BAND_TRUSLEEP_KIND, "2", 86400),
        ];
        history::normalize_sleep(&mut rows, at - 10 * 86400, at + 1);
        let values = readings(&rows, day, &history::today_summary(&rows, day, Some(8000)));
        assert_eq!(values["heart"][0], 72);
        assert_eq!(values["oxygen"][0], 98);
        assert_eq!(values["sleep"][0], 10);
        assert_eq!(values["stages"], json!([null, null, 10, null, null]));
        assert_eq!(values["goal"], 8000);
        assert!(values["steps"].is_null() && values["stress"].is_null());
        assert!(!values.to_string().contains("fixture"));
    }
}
