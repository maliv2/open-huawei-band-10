use super::*;

fn parse(
    height: &str,
    weight: &str,
    birth: &str,
    gender: u32,
    today: chrono::NaiveDate,
) -> Option<band::UserProfile> {
    let height_cm = height.trim().parse::<u8>().ok()?;
    let weight_kg = weight.trim().parse::<u8>().ok()?;
    let birth = chrono::NaiveDate::parse_from_str(birth.trim(), "%Y-%m-%d").ok()?;
    if !(100..=230).contains(&height_cm)
        || !(30..=200).contains(&weight_kg)
        || !(5..=120).contains(&today.years_since(birth)?)
    {
        return None;
    }
    let gender = match gender {
        1 => band::Gender::Male,
        2 => band::Gender::Female,
        _ => return None,
    };
    Some(band::UserProfile {
        height_cm,
        weight_kg,
        birth,
        gender,
        precision_weight: false,
        step_goal: 0,
    })
}

fn save_local(db: &mut rusqlite::Connection, profile: &band::UserProfile) -> Result<()> {
    let tx = db.transaction()?;
    archive::set_preference(&tx, "profile.height_cm", &profile.height_cm.to_string())?;
    archive::set_preference(&tx, "profile.weight_kg", &profile.weight_kg.to_string())?;
    archive::set_preference(&tx, "profile.birth_date", &profile.birth.to_string())?;
    archive::set_preference(
        &tx,
        "profile.gender",
        match profile.gender {
            band::Gender::Male => "male",
            band::Gender::Female => "female",
            _ => "unknown",
        },
    )?;
    tx.commit()?;
    Ok(())
}

fn load_local(db: &rusqlite::Connection) -> Result<(String, String, String, u32)> {
    let height = archive::preference(db, "profile.height_cm")?.unwrap_or_default();
    let weight = archive::preference(db, "profile.weight_kg")?.unwrap_or_default();
    let birth = archive::preference(db, "profile.birth_date")?.unwrap_or_default();
    let gender = match archive::preference(db, "profile.gender")?.as_deref() {
        Some("male") => 1,
        Some("female") => 2,
        _ => 0,
    };
    Ok((height, weight, birth, gender))
}

pub(super) fn prompt(ui: &Rc<Ui>, submit: impl FnOnce(band::UserProfile) + 'static) {
    let dialog = adw::AlertDialog::new(
        Some(tr!("Personal profile", "Kişisel profil")),
        Some(tr!(
            "Enter your details for calorie estimates. After pairing, the app sends them to the band and saves them locally. Check automatic heart rate afterwards.",
            "Kalori hesabı için bilgilerini gir. Eşleştirme sonrası uygulama bunları bilekliğe gönderir ve bilgisayarda saklar. Ardından otomatik nabzı kontrol et."
        )),
    );
    let form = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let entry = |title: &str| {
        let e = gtk::Entry::new();
        form.append(&text(title));
        form.append(&e);
        e
    };
    let h = entry(tr!("Height (100–230 cm)", "Boy (100–230 cm)"));
    let w = entry(tr!("Weight (30–200 kg)", "Kilo (30–200 kg)"));
    let b = entry(tr!(
        "Birth date (YYYY-MM-DD, ages 5–120)",
        "Doğum tarihi (YYYY-AA-GG, yaş 5–120)"
    ));
    let g = gtk::DropDown::from_strings(&[
        tr!("Choose gender", "Cinsiyet seç"),
        tr!("Male", "Erkek"),
        tr!("Female", "Kadın"),
    ]);
    if let Ok(path) = archive_path()
        && let Ok(db) = archive::open(&path)
        && let Ok((height, weight, birth, gender)) = load_local(&db)
    {
        h.set_text(&height);
        w.set_text(&weight);
        b.set_text(&birth);
        g.set_selected(gender);
    }
    form.append(&g);
    dialog.set_extra_child(Some(&form));
    dialog.add_responses(&[
        ("cancel", tr!("Cancel", "Vazgeç")),
        (
            "pair",
            tr!("Pair and send profile", "Eşleştir ve profili gönder"),
        ),
    ]);
    dialog.set_close_response("cancel");
    dialog.set_response_enabled("pair", false);
    let weak = dialog.downgrade();
    let inputs = (h.downgrade(), w.downgrade(), b.downgrade(), g.downgrade());
    let validate = Rc::new(move || {
        let d = weak.upgrade()?;
        let profile = parse(
            &inputs.0.upgrade()?.text(),
            &inputs.1.upgrade()?.text(),
            &inputs.2.upgrade()?.text(),
            inputs.3.upgrade()?.selected(),
            Local::now().date_naive(),
        );
        d.set_response_enabled("pair", profile.is_some());
        profile
    });
    for entry in [&h, &w, &b] {
        let check = validate.clone();
        entry.connect_changed(move |_| {
            check();
        });
    }
    let check = validate.clone();
    g.connect_selected_notify(move |_| {
        check();
    });
    validate();
    let weak_ui = Rc::downgrade(ui);
    let action = RefCell::new(Some(submit));
    dialog.connect_response(Some("pair"), move |_, _| {
        if weak_ui.upgrade().is_some_and(|ui| ui.setup_available())
            && let Some(profile) = validate()
            && let Some(send) = action.take()
        {
            if let Ok(path) = archive_path()
                && let Ok(mut db) = archive::open(&path)
            {
                let _ = save_local(&mut db, &profile);
            }
            send(profile);
        }
    });
    dialog.present(Some(&ui.window));
}

pub(super) async fn send(b: band::Band, mut profile: band::UserProfile) -> Result<()> {
    let support = band::read_device_features(b.clone())
        .await?
        .measurement_support;
    ensure!(
        support.user_profile,
        tr!("Profile unsupported.", "Profil desteklenmiyor.")
    );
    profile.precision_weight = support.precision_weight;
    band::send_profile(b, profile, true, false).await?;
    let mut db = archive::open(&archive_path()?)?;
    save_local(&mut db, &profile)?;
    Ok(())
}

#[test]
fn pairing_requires_complete_profile() {
    let day = chrono::NaiveDate::from_ymd_opt(2026, 5, 1).unwrap();
    assert!(parse("180", "75", "1990-05-01", 1, day).is_some());
    for (h, w, b, g) in [
        ("", "75", "1990-05-01", 1),
        ("180", "0", "1990-05-01", 1),
        ("180", "75", "2026-05-01", 2),
        ("180", "75", "1990-05-01", 0),
    ] {
        assert!(parse(h, w, b, g, day).is_none());
    }
}

#[test]
fn local_profile_round_trips_for_prefill() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut db = archive::open(&dir.path().join("health.sqlite"))?;
    let day = chrono::NaiveDate::from_ymd_opt(2026, 5, 1).unwrap();
    let profile = parse("180", "75", "1990-05-01", 1, day).unwrap();
    save_local(&mut db, &profile)?;
    let (h, w, b, g) = load_local(&db)?;
    assert_eq!(parse(&h, &w, &b, g, day), Some(profile));
    Ok(())
}
