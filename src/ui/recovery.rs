use super::*;
use band::{Band, MeasurementSetting::*, MeasurementSupport};
use rusqlite::Connection;
use std::path::Path;

const PURPOSE: &str = "local-band-backup-v1";

#[derive(serde::Serialize, serde::Deserialize, Debug, PartialEq)]
struct Snapshot {
    values: BTreeMap<String, String>,
    alarms: Vec<band::Alarm>,
    face: Option<String>,
}

fn switches(s: &MeasurementSupport) -> [(band::MeasurementSetting, bool); 9] {
    [
        (TruSleep, s.trusleep),
        (AutoHeartRate, s.auto_hr),
        (AutoSpo2, s.auto_spo2),
        (AutoStress, s.auto_stress),
        (ActivityReminder, s.activity_reminder),
        (ActivateOnLift, s.activate_on_lift),
        (RotateWrist, s.rotate_wrist),
        (DisconnectAlert, s.disconnect_alert),
        (DndNotWorn, s.dnd_not_worn),
    ]
}

fn zone_key(b: &Band) -> String {
    format!(
        "heart_rate_zones.{}",
        hex::encode(openssl::sha::sha256(b.address.to_string().as_bytes()))
    )
}

fn capture(db: &Connection, b: &Band, features: &band::DeviceFeatures) -> Result<Snapshot> {
    ensure!(
        features.alarms_read,
        tr!(
            "Could not read alarms. Retry before resetting.",
            "Alarmlar okunamadı. Sıfırlamadan önce yeniden dene."
        )
    );
    let mut values = BTreeMap::new();
    let mut copy = |name: &str, key: String| -> Result<()> {
        if let Some(value) = archive::preference(db, &key)? {
            values.insert(name.to_string(), value);
        }
        Ok(())
    };
    for (setting, _) in switches(&features.measurement_support) {
        let key = measurement_key(b, setting);
        copy(key.rsplit('.').next().unwrap(), key.clone())?;
    }
    for field in ["time", "date", "wrist", "locale"] {
        copy(field, display_key(b, field))?;
    }
    for field in [
        "height_cm",
        "weight_kg",
        "birth_date",
        "gender",
        "step_goal",
    ] {
        copy(field, format!("profile.{field}"))?;
    }
    copy("zones", zone_key(b))?;
    Ok(Snapshot {
        values,
        alarms: features.alarms.clone(),
        face: features
            .watchfaces
            .iter()
            .find(|f| f.current)
            .map(|f| f.file_name.clone()),
    })
}

pub(super) fn local_key(create: bool) -> Result<Key> {
    if let Some(key) = secrets::lookup(PURPOSE)? {
        return Ok(key);
    }
    ensure!(
        create,
        tr!(
            "Backup key unavailable. Unlock this computer's keyring.",
            "Yedek anahtarı yok. Bu bilgisayarın anahtarlığını aç."
        )
    );
    let dir = archive_path()?.parent().unwrap().to_owned();
    for entry in std::fs::read_dir(dir)? {
        let name = entry?.file_name();
        let name = name.to_string_lossy();
        ensure!(
            !(name.starts_with("Band-") && name.ends_with(".bandvault")),
            tr!(
                "Unlock the original backup keyring first.",
                "Önce yedek anahtarının bulunduğu anahtarlığı aç."
            )
        );
    }
    let key = Zeroizing::new(hex::encode(crate::hichain::random::<32>()?));
    secrets::store(PURPOSE, &key)?;
    ensure!(
        secrets::lookup(PURPOSE)?.as_ref() == Some(&key),
        tr!(
            "Could not verify backup key.",
            "Yedek anahtarı doğrulanamadı."
        )
    );
    Ok(key)
}

fn load(path: &Path, key: &str) -> Result<Snapshot> {
    let db = archive::open_backup(path, key)?;
    let data = archive::preference(&db, "band.settings.v1")?.context(tr!(
        "No band settings in this backup.",
        "Yedekte bileklik ayarları yok."
    ))?;
    Ok(serde_json::from_str(&data)?)
}

async fn save(b: Band) -> Result<(PathBuf, Snapshot, usize)> {
    let path = archive_path()?;
    let mut db = archive::open(&path)?;
    let key = local_key(true)?;
    let report = band::sync_all(b.clone(), None).await?;
    archive::save_activity(&mut db, &report.records)?;
    let features = match report.features {
        Some(f) if f.alarms_read && !f.watchfaces.is_empty() => f,
        _ => band::read_device_features(b.clone()).await?,
    };
    let snapshot = capture(&db, &b, &features)?;
    let dest = path.with_file_name(format!(
        "Band-{}.bandvault",
        Local::now().format("%Y%m%d-%H%M%S")
    ));
    archive::backup_with_settings(&db, &dest, &key, Some(&serde_json::to_string(&snapshot)?))?;
    ensure!(
        load(&dest, &key)? == snapshot,
        tr!("Settings verification failed.", "Ayarlar doğrulanamadı.")
    );
    Ok((dest, snapshot, report.warnings.len()))
}

fn missing_alarms(saved: &[band::Alarm], current: &[band::Alarm]) -> Vec<band::Alarm> {
    saved
        .iter()
        .filter(|a| {
            !current
                .iter()
                .any(|b| (a.hour, a.minute, a.repeat & 0x7f) == (b.hour, b.minute, b.repeat & 0x7f))
        })
        .cloned()
        .collect()
}

#[derive(Default)]
struct Applied {
    done: usize,
    skipped: Vec<String>,
}

impl Applied {
    fn record(&mut self, label: &str, ok: bool) -> bool {
        if ok {
            self.done += 1;
        } else {
            self.skipped.push(label.to_owned());
        }
        ok
    }
}

async fn restore(b: Band, path: PathBuf, keep_profile: bool) -> Result<String> {
    let mut snapshot = load(&path, &local_key(false)?)?;
    if keep_profile {
        for key in ["height_cm", "weight_kg", "birth_date", "gender"] {
            snapshot.values.remove(key);
        }
    }
    let db = archive::open(&archive_path()?)?;
    let features = band::read_device_features(b.clone()).await?;
    let s = &features.measurement_support;
    let v = &snapshot.values;
    let get = |key: &str| v.get(key).map(String::as_str);
    let mut report = Applied::default();
    let store = |key: &str, name: &str| archive::set_preference(&db, key, &v[name]);
    if let Some(raw) = get("locale") {
        let (locale, imperial): (String, bool) = serde_json::from_str(raw)?;
        let locale = band::DEVICE_LANGUAGES
            .iter()
            .find(|(_, l)| *l == locale)
            .context(tr!("Unknown language.", "Bilinmeyen dil."))?;
        if report.record(
            tr!("Language", "Dil"),
            s.language
                && band::set_language(b.clone(), locale.1, imperial)
                    .await
                    .is_ok(),
        ) {
            store(&display_key(&b, "locale"), "locale")?;
        }
    }
    if let Some(w) = get("wrist")
        && report.record(
            tr!("Wrist", "Bilek"),
            s.wear_location
                && matches!(w, "left" | "right")
                && band::set_display_choice(
                    b.clone(),
                    band::DisplayChoice::Wrist { left: w == "left" },
                )
                .await
                .is_ok(),
        )
    {
        store(&display_key(&b, "wrist"), "wrist")?;
    }
    if let (Some(date), Some(time)) = (get("date"), get("time")) {
        let date = match date {
            "dmy" => band::DateOrder::DayFirst,
            "mdy" => band::DateOrder::MonthFirst,
            "ymd" => band::DateOrder::YearFirst,
            _ => anyhow::bail!(tr!("Invalid date format.", "Geçersiz tarih biçimi.")),
        };
        if report.record(
            tr!("Date and time", "Tarih ve saat"),
            s.date_format
                && matches!(time, "12h" | "24h")
                && band::set_display_choice(
                    b.clone(),
                    band::DisplayChoice::DateTime {
                        date,
                        hours24: time == "24h",
                    },
                )
                .await
                .is_ok(),
        ) {
            for name in ["time", "date"] {
                store(&display_key(&b, name), name)?;
            }
        }
    }
    let goal = get("step_goal").map(str::parse::<u32>).transpose()?;
    let mut profile = band::UserProfile {
        height_cm: 0,
        weight_kg: 0,
        precision_weight: s.precision_weight,
        birth: chrono::NaiveDate::default(),
        gender: band::Gender::Unknown,
        step_goal: goal.unwrap_or_default(),
    };
    if let (Some(h), Some(w), Some(d), Some(g)) = (
        get("height_cm"),
        get("weight_kg"),
        get("birth_date"),
        get("gender"),
    ) {
        profile.height_cm = h.parse()?;
        profile.weight_kg = w.parse()?;
        profile.birth = d.parse()?;
        profile.gender = match g {
            "male" => band::Gender::Male,
            "female" => band::Gender::Female,
            _ => band::Gender::Unknown,
        };
        let age = Local::now().date_naive().years_since(profile.birth);
        if report.record(
            tr!("Profile", "Profil"),
            s.user_profile
                && matches!(age, Some(5..=120))
                && (100..=230).contains(&profile.height_cm)
                && (30..=200).contains(&profile.weight_kg)
                && band::send_profile(b.clone(), profile, true, false)
                    .await
                    .is_ok(),
        ) {
            for name in ["height_cm", "weight_kg", "birth_date", "gender"] {
                store(&format!("profile.{name}"), name)?;
            }
        }
    }
    if let Some(goal) = goal
        && report.record(
            tr!("Step goal", "Adım hedefi"),
            s.step_goal
                && (1000..=50000).contains(&goal)
                && band::send_profile(b.clone(), profile, false, true)
                    .await
                    .is_ok(),
        )
    {
        store("profile.step_goal", "step_goal")?;
    }
    if let Some(zones) = get("zones")
        && report.record(
            tr!("Heart rate zones", "Nabız bölgeleri"),
            s.hr_zones
                && band::send_heart_rate_zones(
                    b.clone(),
                    serde_json::from_str(zones)?,
                    s.hr_zones_extended,
                )
                .await
                .is_ok(),
        )
    {
        store(&zone_key(&b), "zones")?;
    }
    for (setting, supported) in switches(s) {
        let key = measurement_key(&b, setting);
        let name = key.rsplit('.').next().unwrap();
        if let Some(value) = get(name)
            && report.record(
                name,
                supported
                    && matches!(value, "on" | "off")
                    && band::set_measurement_setting(b.clone(), setting, value == "on")
                        .await
                        .is_ok(),
            )
        {
            store(&key, name)?;
        }
    }
    if features.alarms_read {
        for alarm in missing_alarms(&snapshot.alarms, &features.alarms) {
            let changed = band::change_alarm(
                b.clone(),
                band::AlarmChange {
                    original: None,
                    updated: Some(alarm),
                },
            )
            .await;
            if !report.record(tr!("Alarm", "Alarm"), changed.is_ok_and(|r| r.confirmed)) {
                break;
            }
        }
    } else if !snapshot.alarms.is_empty() {
        report.record(tr!("Alarms", "Alarmlar"), false);
    }
    if let Some(name) = snapshot.face {
        let ok = if let Some(face) = features.watchfaces.iter().find(|f| f.file_name == name) {
            face.current
                || band::activate_watchface(b, name, face.version.clone())
                    .await
                    .is_ok()
        } else {
            false
        };
        report.record(tr!("Watch face", "Kadran"), ok);
    }
    let done = report.done;
    let mut message = tr_format!(
        "Confirmed {done} settings and additions. Existing alarms were kept.",
        "{done} ayar ve ekleme doğrulandı. Mevcut alarmlar korundu."
    );
    if !report.skipped.is_empty() {
        message.push_str(&tr_format!(
            " Skipped or not confirmed · {}",
            " Atlanan veya doğrulanamayan · {}",
            report.skipped.join(", ")
        ));
    }
    Ok(message)
}
pub(super) fn controls(ui: &Rc<Ui>, target: &BandSync) {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let weak = Rc::downgrade(ui);
    let b = target.band.clone();
    let feedback = text("");
    let status = feedback.clone();
    button(
        &row,
        tr!("Save band settings", "Ayarları yedekle"),
        move || {
            if let Some(ui) = weak.upgrade() {
                run(ui, b.clone(), status.clone(), None);
            }
        },
    );
    let weak = Rc::downgrade(ui);
    let b = target.band.clone();
    let status = feedback.clone();
    button(
        &row,
        tr!("Import band settings", "Ayarları içe aktar"),
        move || {
            let Some(ui) = weak.upgrade() else { return };
            let dialog = gtk::FileDialog::new();
            dialog.set_initial_folder(Some(&gio::File::for_path(
                glib::user_data_dir().join("huawei-band-linux"),
            )));
            let window = ui.window.clone();
            let (b, status) = (b.clone(), status.clone());
            dialog.open(Some(&window), gio::Cancellable::NONE, move |file| {
                let Some(path) = file.ok().and_then(|f| f.path()) else {return};
                let description = tr_format!(
                    "Apply supported settings and profile to {}. Missing alarms will be added. Health history will stay on this computer.",
                    "Desteklenen ayarlar ve profil {} cihazına uygulanacak. Eksik alarmlar eklenecek. Sağlık geçmişi bu bilgisayarda kalacak.",
                    b.name
                );
                let confirm = adw::AlertDialog::new(
                    Some(tr!("Apply saved settings?","Kayıtlı ayarlar uygulansın mı?")),
                    Some(&description)
                );
                confirm.add_responses(&[("cancel",tr!("Cancel","Vazgeç")),("apply",tr!("Apply","Uygula"))]);
                confirm.set_default_response(Some("cancel"));
                confirm.set_close_response("cancel");
                let window = ui.window.clone();
                confirm.connect_response(Some("apply"), move |_, _| {
                    run(ui.clone(), b.clone(), status.clone(), Some(path.clone()));
                });
                confirm.present(Some(&window));
            });
        },
    );
    let activate_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let weak = Rc::downgrade(ui);
    let b = target.band.clone();
    let status = feedback.clone();
    button(
        &activate_row,
        tr!(
            "Activate after factory reset",
            "Sıfırlama sonrası etkinleştir"
        ),
        move || {
            if let Some(ui) = weak.upgrade() {
                prompt_activate(ui, b.clone(), status.clone());
            }
        },
    );
    target.features.append(&row);
    ui.scan_button
        .bind_property("sensitive", &activate_row, "sensitive")
        .sync_create()
        .build();
    target.features.append(&activate_row);
    target.features.append(&text(tr!(
        "Includes synced history and last confirmed settings. Encrypted with this computer’s keyring. Use Activate after factory reset when the band is on the QR setup screen.",
        "Eşitlenmiş geçmiş ve son onaylı ayarlar bu bilgisayarın anahtarlığıyla şifrelenir. Bileklik QR kurulum ekranındayken Sıfırlama sonrası etkinleştir düğmesini kullan."
    )));
    target.features.append(&feedback);
}

pub(super) fn prompt_activate(ui: Rc<Ui>, band: Band, feedback: gtk::Label) {
    if ui.busy.get() || ui.device_busy.get() {
        feedback.set_text(tr!(
            "Wait for the current operation to finish.",
            "Devam eden işlemin bitmesini bekle."
        ));
        return;
    }
    let dialog = adw::AlertDialog::new(
        Some(tr!(
            "Activate band after factory reset",
            "Sıfırlama sonrası bilekliği etkinleştir"
        )),
        Some(tr!(
            "Use this only when the band is on the QR setup screen after a factory reset and already paired in Linux Bluetooth settings. It creates a new HiChain key, sets the clock, sends the account-free declaration (no account switch), and sends a one-time acceptance of Huawei’s three device statements (user license, device information management, and software update service).",
            "Bunu yalnızca fabrika sıfırlaması sonrası bileklik QR kurulum ekranındayken ve Linux Bluetooth ayarlarından eşleştirildikten sonra kullan. Yeni HiChain anahtarı oluşturur, saati ayarlar, hesapsız kurulum bildirimini gönderir (hesap değişikliği yapmaz) ve Huawei’nin üç cihaz beyanının (kullanıcı lisansı, cihaz bilgisi yönetimi ve yazılım güncelleme hizmeti) kabulünü bir kez bildirir."
        )),
    );
    dialog.add_responses(&[
        ("cancel", tr!("Cancel", "Vazgeç")),
        (
            "fresh",
            tr!("Activate from scratch", "Sıfırdan etkinleştir"),
        ),
        (
            "restore",
            tr!(
                "Activate & restore backup…",
                "Etkinleştir ve yedekten geri yükle…"
            ),
        ),
    ]);
    dialog.set_response_appearance("fresh", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    let window = ui.window.clone();
    dialog.connect_response(None, move |_, response| match response {
        "fresh" => run_activate(ui.clone(), band.clone(), feedback.clone(), None),
        "restore" => {
            let picker = gtk::FileDialog::new();
            picker.set_initial_folder(Some(&gio::File::for_path(
                glib::user_data_dir().join("huawei-band-linux"),
            )));
            let parent = ui.window.clone();
            let (ui, band, feedback) = (ui.clone(), band.clone(), feedback.clone());
            picker.open(Some(&parent), gio::Cancellable::NONE, move |file| {
                if let Some(path) = file.ok().and_then(|f| f.path()) {
                    run_activate(ui, band, feedback, Some(path));
                }
            });
        }
        _ => {}
    });
    dialog.present(Some(&window));
}

fn run_activate(ui: Rc<Ui>, b: Band, feedback: gtk::Label, backup: Option<PathBuf>) {
    pairing::prompt(&ui.clone(), move |profile| {
        activate_with_profile(ui, b, feedback, backup, profile)
    });
}
fn activate_with_profile(
    ui: Rc<Ui>,
    b: Band,
    feedback: gtk::Label,
    backup: Option<PathBuf>,
    profile: band::UserProfile,
) {
    if has_band_link() {
        feedback.set_text(tr!(
            "The band is already connected.",
            "Bileklik zaten bağlı."
        ));
        return;
    }
    if ui.busy.get() || ui.device_busy.replace(true) {
        feedback.set_text(tr!(
            "Wait for the current operation to finish.",
            "Devam eden işlemin bitmesini bekle."
        ));
        return;
    }
    let has_backup = backup.is_some();
    feedback.set_text(if has_backup {
        tr!(
            "Activating band and restoring backup… Confirm the prompts on your band.",
            "Bileklik etkinleştiriliyor ve yedek geri yükleniyor… Bileklik ekranındaki onayları kabul et."
        )
    } else {
        tr!(
            "Activating band… Confirm the prompts on your band.",
            "Bileklik etkinleştiriliyor… Bileklik ekranındaki onayları kabul et."
        )
    });
    glib::spawn_future_local(async move {
        let outcome = gio::spawn_blocking(move || -> Result<String> {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            let status =
                runtime.block_on(band::activate_after_reset(b.clone(), true, true, None))?;
            runtime
                .block_on(pairing::send(b.clone(), profile))
                .context(tr!(
                    "Band activated. Retry the profile from settings.",
                    "Bileklik etkinleştirildi. Ayarlardan profili tekrar gönder."
                ))?;
            let battery = status
                .battery
                .map(|v| tr_format!("{v}%", "%{v}"))
                .unwrap_or_else(|| tr!("unavailable", "okunamadı").into());
            let mut summary = tr_format!(
                "Band activated (Battery {battery}).",
                "Bileklik etkinleştirildi (Pil {battery})."
            );
            if let Some(path) = backup {
                let restored = runtime.block_on(restore(b, path, true))?;
                summary.push('\n');
                summary.push_str(&restored);
            }
            Ok(summary)
        })
        .await;
        ui.device_busy.set(false);
        let (ok, message) = match outcome {
            Ok(Ok(msg)) => (true, msg),
            Ok(Err(err)) => (
                false,
                tr_format!(
                    "Activation incomplete. {err:#}",
                    "Etkinleştirme tamamlanamadı. {err:#}"
                ),
            ),
            Err(_) => (
                false,
                tr!("Activation stopped.", "Etkinleştirme durdu.").into(),
            ),
        };
        feedback.set_text(&message);
        ui.status.set_text(&message);
        if ok {
            let dialog = adw::AlertDialog::new(
                Some(tr!("Band activated", "Bileklik etkinleştirildi")),
                Some(&message),
            );
            dialog.add_response("ok", tr!("Close", "Kapat"));
            dialog.present(Some(&ui.window));
            scan(&ui);
        }
        schedule_pending_work(&ui);
    });
}

fn run(ui: Rc<Ui>, b: Band, feedback: gtk::Label, source: Option<PathBuf>) {
    if ui.busy.get() || ui.device_busy.replace(true) {
        feedback.set_text(tr!(
            "Wait for the current operation to finish.",
            "Devam eden işlemin bitmesini bekle."
        ));
        return;
    }
    let restoring = source.is_some();
    feedback.set_text(if restoring {
        tr!("Applying settings…", "Ayarlar uygulanıyor…")
    } else {
        tr!(
            "Syncing and verifying backup…",
            "Eşitleniyor ve yedek doğrulanıyor…"
        )
    });
    glib::spawn_future_local(async move {
        let address = b.address;
        let outcome = gio::spawn_blocking(move || -> Result<String> {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            if let Some(path) = source {
                return runtime.block_on(restore(b, path,false));
            }
            let (path, s, n) = runtime.block_on(save(b))?;
            let mut msg = tr_format!(
                "Verified {} settings and {} alarms. Saved to {}",
                "{} ayar alanı ve {} alarm doğrulandı. Yedek dosyası {}",
                s.values.len(), s.alarms.len(), path.display()
            );
            if n > 0 || s.face.is_none() {
                msg.push_str(tr!(
                    " Some data may be missing. Check sync and the active face before resetting.",
                    " Eksik veri olabilir. Sıfırlamadan önce eşitlemeyi ve etkin kadranı kontrol et."
                ));
            }
            Ok(msg)
        }).await;
        ui.device_busy.set(false);
        let message = match outcome {
            Ok(Ok(msg)) => msg,
            Ok(Err(err)) => tr_format!(
                "Operation incomplete. {err:#}",
                "İşlem tamamlanamadı. {err:#}"
            ),
            Err(_) => tr!("Operation stopped.", "İşlem durdu.").into(),
        };
        feedback.set_text(&message);
        ui.status.set_text(&message);
        if restoring
            && let Some(target) = ui
                .sync_target
                .borrow()
                .clone()
                .filter(|t| t.band.address == address)
        {
            let dialog = adw::AlertDialog::new(
                Some(tr!("Band settings", "Bileklik ayarları")),
                Some(&message),
            );
            dialog.add_response("ok", tr!("Close", "Kapat"));
            dialog.present(Some(&ui.window));
            load_device_features(&ui, target);
        }
        schedule_pending_work(&ui);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn alarm(index: u8, hour: u8) -> band::Alarm {
        band::Alarm {
            index,
            hour,
            minute: 15,
            enabled: true,
            repeat: 31,
            name: "Test".into(),
        }
    }

    #[test]
    fn importing_alarms_twice_preserves_existing_slots() {
        let saved = [alarm(1, 7), alarm(2, 8)];
        let current = [alarm(3, 7), alarm(1, 9)];
        assert_eq!(missing_alarms(&saved, &current), vec![alarm(2, 8)]);
        assert!(missing_alarms(&saved, &saved).is_empty());
    }

    #[test]
    fn encrypted_settings_round_trip_only_includes_selected_band() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let db = archive::open(&dir.path().join("health.sqlite"))?;
        let band = Band {
            name: "Test".into(),
            paired: true,
            address: bluer::Address([1; 6]),
        };
        let other = Band {
            address: bluer::Address([2; 6]),
            ..band.clone()
        };
        archive::set_preference(&db, &measurement_key(&band, TruSleep), "on")?;
        archive::set_preference(&db, &measurement_key(&other, TruSleep), "off")?;
        archive::set_preference(&db, "backup_folder", "private")?;
        archive::set_preference(&db, "profile.step_goal", "9000")?;
        let mut features = band::DeviceFeatures::default();
        assert!(capture(&db, &band, &features).is_err());
        features.alarms_read = true;
        features.alarms.push(alarm(1, 7));
        let original = capture(&db, &band, &features)?;
        assert_eq!(original.values.len(), 2);
        assert_eq!(original.values["trusleep"], "on");
        let path = dir.path().join("local.bandvault");
        let key = "test-only-key-123";
        archive::backup_with_settings(&db, &path, key, Some(&serde_json::to_string(&original)?))?;
        assert_eq!(load(&path, key)?, original);
        assert!(
            archive::preference(&archive::open_backup(&path, key)?, "backup_folder")?.is_none()
        );
        let portable = dir.path().join("health.bandvault");
        archive::backup(&db, &portable, key)?;
        assert!(load(&portable, key).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "syncs the single paired band and creates a verified local backup"]
    fn paired_band_local_backup() -> Result<()> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(async {
                let mut devices = band::discover().await?.into_iter().filter(|b| b.paired);
                let b = devices.next().context("No paired band")?;
                ensure!(devices.next().is_none(), "Multiple bands");
                let (path, s, n) = save(b).await?;
                println!(
                    "Verified {} preferences, {} alarms, face={}, sync warnings={}, file={}",
                    s.values.len(),
                    s.alarms.len(),
                    s.face.is_some(),
                    n,
                    path.display()
                );
                Ok(())
            })
    }
    #[test]
    #[ignore = "verifies a local band backup against the current archive without Bluetooth"]
    fn verify_local_band_backup() -> Result<()> {
        let path =
            PathBuf::from(std::env::var_os("HUAWEI_BAND_BACKUP").context("Missing backup path")?);
        let key = local_key(false)?;
        let _snapshot = load(&path, &key)?;
        let local = archive::open(&archive_path()?)?;
        let backup = archive::open_backup(&path, &key)?;
        let records = archive::records(&local, i64::MIN, i64::MAX)?;
        let saved = archive::records(&backup, i64::MIN, i64::MAX)?;
        ensure!(
            !records.is_empty() && saved.len() == records.len(),
            "Record count mismatch"
        );
        let mut expected = records
            .iter()
            .map(serde_json::to_string)
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let mut received = saved
            .iter()
            .map(serde_json::to_string)
            .collect::<std::result::Result<Vec<_>, _>>()?;
        expected.sort_unstable();
        received.sort_unstable();
        ensure!(expected == received, "Archive content differs");
        Ok(())
    }
}
