use super::*;
use crate::companion::State;

pub(super) fn route_cleanup(ui: &Rc<Ui>, body: &gtk::Box) {
    let weak = Rc::downgrade(ui);
    button(
        body,
        tr!("Delete GPS history…", "GPS geçmişini sil…"),
        move || {
            let Some(ui) = weak.upgrade() else { return };
            let confirm = adw::AlertDialog::new(
                Some(tr!(
                    "Delete all GPS points on this computer?",
                    "Bilgisayardaki tüm GPS noktaları silinsin mi?"
                )),
                Some(tr!(
                    "Workout summaries will be kept.",
                    "Antrenman özetleri korunur."
                )),
            );
            confirm.add_responses(&[
                ("cancel", tr!("Cancel", "Vazgeç")),
                ("delete", tr!("Delete", "Sil")),
            ]);
            confirm.set_close_response("cancel");
            confirm.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
            let weak = Rc::downgrade(&ui);
            confirm.connect_response(Some("delete"), move |_, _| {
                if let Some(ui) = weak.upgrade() {
                    threaded(&ui, crate::route::clear, |ui, ()| {
                        ui.status
                            .set_text(tr!("GPS history deleted.", "GPS geçmişi silindi."))
                    });
                }
            });
            confirm.present(Some(&ui.window));
        },
    );
}

pub(super) fn auth_message() -> &'static str {
    tr!(
        "Bluetooth authentication failed before HiChain. The PC pairing may be stale after pairing another device. Retries paused. No keys were removed. After checking the Bluetooth pairing, choose Sync to retry.",
        "Bluetooth doğrulaması HiChain öncesinde başarısız oldu. Başka bir cihazla eşleştirme PC kaydını geçersiz kılmış olabilir. Denemeler durdu. Anahtar silinmedi. Bluetooth eşleşmesini kontrol ettikten sonra Eşitle ile tekrar dene."
    )
}

fn is_auth_failure(path: &str, reason: &str, address: bluer::Address) -> bool {
    reason == "org.bluez.Reason.Authentication"
        && path.ends_with(&format!("/dev_{}", address.to_string().replace(':', "_")))
}

pub(super) fn monitor_authentication(ui: &Rc<Ui>) -> Option<gio::SignalSubscription> {
    let bus = gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE).ok()?;
    let weak = Rc::downgrade(ui);
    Some(bus.subscribe_to_signal(
        Some("org.bluez"),
        Some("org.bluez.Device1"),
        Some("Disconnected"),
        None,
        None,
        gio::DBusSignalFlags::NONE,
        move |event| {
            let Some(ui) = weak.upgrade() else { return };
            if ui.phone.borrow().is_some() {
                return;
            }
            let Some(target) = ui.sync_target.borrow().clone() else {
                return;
            };
            let Some((reason, _)) = event.parameters.get::<(String, String)>() else {
                return;
            };
            if is_auth_failure(event.object_path, &reason, target.band.address) {
                ui.auth_failure.set(Some(target.band.address));
                target.result.set_text(auth_message());
                ui.status.set_text(auth_message());
            }
        },
    ))
}

fn qr_texture(invite: &str) -> Option<gtk::gdk::Texture> {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let mut child = Command::new("qrencode")
        .args(["-t", "PNG", "-s", "5", "-o", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    child.stdin.take()?.write_all(invite.as_bytes()).ok()?;
    let output = child.wait_with_output().ok()?;
    gtk::gdk::Texture::from_bytes(&glib::Bytes::from_owned(output.stdout)).ok()
}

fn revoke(toggle: &gtk::Button, details: &gtk::Label) {
    toggle.set_sensitive(false);
    let toggle = toggle.clone();
    let details = details.clone();
    glib::spawn_future_local(async move {
        let result = gio::spawn_blocking(crate::companion::forget).await;
        if !matches!(result, Ok(Ok(()))) {
            details.set_text(tr!(
                "Could not remove saved pairing from keyring.",
                "Kayıtlı eşleşme anahtarlıktan silinemedi."
            ));
        } else {
            details.set_text(tr!("Pairing removed", "Eşleşme silindi"));
        }
        toggle.set_sensitive(true);
    });
}

pub(super) fn append(ui: &Rc<Ui>, group: &adw::PreferencesGroup) {
    use crate::companion::Session;
    let (row, body) = band_expander(
        group,
        tr!("Phone · Wi-Fi", "Telefon · Wi-Fi"),
        tr!(
            "Sync health and control via phone",
            "Telefon üzerinden eşitleme ve kontrol"
        ),
        "phone-symbolic",
        "oxygen",
    );
    body.append(&text(tr!("Keep the band connected to your phone. In Open Band 10, go to Band → Computer. Scan privately within 3 minutes. This session shares band history both ways. The phone enables controls and copies routes to this PC without disk encryption. Pairing is saved until forgotten.","Bileklik telefona bağlı kalsın. Open Band 10’da Bileklik → Bilgisayar bölümünden 3 dakika içinde kodu okut. Kodu paylaşma. Bileklik geçmişi iki yönde aktarılır. Kontrol açık olur ve kayıtlı rotalar bilgisayara şifresiz kaydedilir. Eşleşme silinene kadar otomatik bağlanır.")));

    let toggle = gtk::Button::with_label(tr!("Start Wi-Fi session", "Wi-Fi oturumu başlat"));
    let qr = gtk::Picture::new();
    qr.set_size_request(220, 220);
    qr.set_visible(false);
    let manual = text("");
    manual.set_wrap_mode(gtk::pango::WrapMode::Char);
    manual.set_visible(false);
    let details = text("");
    body.append(&toggle);
    body.append(&qr);
    let reveal = gtk::Button::with_label(tr!(
        "Show or hide manual code",
        "Elle giriş kodunu göster veya gizle"
    ));
    reveal.set_visible(false);
    let label = manual.clone();
    reveal.connect_clicked(move |_| label.set_visible(!label.is_visible()));
    body.append(&reveal);
    body.append(&manual);
    body.append(&details);
    let weak = Rc::downgrade(ui);

    let msg = details.clone();
    let picture = qr.clone();
    let code = manual.clone();
    toggle.connect_clicked(move |button| {
        let Some(ui) = weak.upgrade() else { return };
        let active = ui.phone.take();
        if let Some(link) = active.or_else(||ui.waiting_phone.take()) {
            let remembered = {
                let mut s = link.state.lock().unwrap();
                s.stopped = true;
                s.remembered || s.client_started()
            };
            drop(link);
            if !ui.devices.get_visible() { end(&ui); }
            if remembered { revoke(button,&msg); }
            picture.set_visible(false);
            code.set_text("");
            msg.set_text("");
            return;
        }
        if ui.device_busy.get() || ui.scan_busy.get() || ui.pending_sync.get().is_some() || ui.pending_weather_location.borrow().is_some() || ui.archive.borrow().is_none() {
            msg.set_text(tr!(
                "Wait for the archive and Bluetooth operation to finish.",
                "Arşivin açılmasını ve Bluetooth işleminin bitmesini bekle."
            ));
            return;
        }
        match archive_path().and_then(Session::start) {
            Ok(link) => {

                let image = qr_texture(&link.invite);
                picture.set_paintable(image.as_ref());
                picture.set_visible(image.is_some());
                code.set_text(&link.invite);
                code.set_visible(image.is_none());
                begin(&ui,link);
                msg.set_text("");
            }
            Err(_) => msg.set_text(tr!(
                "Check Wi-Fi and whether another app is using port 53317.",
                "Wi-Fi ağını ve 53317 portunu başka bir uygulamanın kullanıp kullanmadığını kontrol et."
            )),
        }
    });
    let weak = Rc::downgrade(ui);
    let mut revision = 0;
    let mut previous = None;
    let expanded = Rc::new(RefCell::new(std::collections::HashSet::new()));
    let mut paired = false;
    glib::timeout_add_local(Duration::from_millis(400), move || {
        let Some(ui) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        let stopped = |slot: &RefCell<Option<Session>>| {
            slot.borrow()
                .as_ref()
                .is_some_and(|link| link.state.lock().unwrap().stopped)
        };
        if stopped(&ui.phone) || stopped(&ui.waiting_phone) {
            let active = ui.phone.take();
            let was_active = active.is_some();
            if let Some(link) = active.or_else(|| ui.waiting_phone.take()) {
                let saved = link.state.lock().unwrap().remembered;
                drop(link);
                if saved {
                    revoke(&toggle, &details);
                }
            }
            if was_active {
                end(&ui);
            }
            details.set_text(tr!("Session ended", "Oturum sona erdi"));
        }
        let offline = ui.phone.borrow().as_ref().is_some_and(|link| {
            let s = link.state.lock().unwrap();
            s.remembered && !s.online() && !s.measuring()
        });
        if offline && let Some(mut link) = ui.phone.take() {
            link.set_active(false);
            ui.waiting_phone.replace(Some(link));
            end(&ui);
        }
        let online = ui
            .waiting_phone
            .borrow()
            .as_ref()
            .is_some_and(|link| link.state.lock().unwrap().online());
        if online
            && !ui.device_busy.get()
            && !ui.scan_busy.get()
            && ui.pending_sync.get().is_none()
            && ui.pending_weather_location.borrow().is_none()
            && let Some(link) = ui.waiting_phone.take()
        {
            begin(&ui, link);
        }
        let session = ui.phone.borrow();
        if let Some(link) = session.as_ref() {
            let mut s = link.state.lock().unwrap();
            toggle.set_label(if s.remembered {
                tr!("Forget phone", "Telefonu unut")
            } else {
                tr!("End session", "Oturumu bitir")
            });
            reveal.set_visible(s.seen.is_none());
            if !paired && s.seen.is_some() {
                paired = true;
                qr.set_visible(false);
                qr.set_paintable(None::<&gtk::gdk::Texture>);
                manual.set_text("");
                manual.set_visible(false);
                row.set_expanded(false);
                ui.status.set_text(status(&s));
            }
            row.set_subtitle(status(&s));
            details.set_text(&format!(
                "{} · {}",
                tr!("Added to PC", "PC’ye eklenen"),
                s.added
            ));
            let waiting = s.waiting();
            let ready = s.ready();
            if waiting && s.measuring() {
                if !s.online() {
                    ui.measurement.set_text(tr!(
                        "Waiting for phone. Keep Open Band 10 open.",
                        "Telefon bekleniyor. Open Band 10’u açık tut."
                    ));
                } else if !s.message.is_empty() {
                    ui.measurement.set_text(&s.message);
                }
            }
            ui.bar.phone_connected.set(ready);
            let level = s.battery.filter(|_| ready);
            if ui.bar.battery.replace(level) != level {
                dashboard::update_battery(&ui.battery, level);
            }
            if !waiting && ui.device_busy.replace(false) {
                ui.bar.finish_phone(s.live_reading);
                ui.status.set_text(&s.message);
                ui.measurement.set_text(&s.message);
            }
            ui.set_sync_sensitive(ready && !waiting);
            ui.phone_features.set_visible(ready);
            ui.phone_features.set_sensitive(!waiting);
            let snapshot = (s.settings, s.options.clone());
            if previous.as_ref() != Some(&snapshot) {
                render_features(&ui, &s, &expanded);
                previous = Some(snapshot);
            }
            if revision != s.revision && !ui.busy.get() {
                revision = s.revision;
                drop(s);
                refresh(&ui);
            }
        } else {
            expanded.borrow_mut().clear();
            paired = false;
            previous = None;
            reveal.set_visible(false);
            let waiting_revision = ui
                .waiting_phone
                .borrow()
                .as_ref()
                .map(|link| link.state.lock().unwrap().revision);
            if let Some(current) = waiting_revision {
                if revision != current && !ui.busy.get() {
                    revision = current;
                    refresh(&ui);
                }
                toggle.set_label(tr!("Forget phone", "Telefonu unut"));
                row.set_subtitle(tr!(
                    "Paired · Waiting for phone",
                    "Eşleşti · Telefon bekleniyor"
                ));
            } else {
                revision = 0;
                toggle.set_label(tr!("Start Wi-Fi session", "Wi-Fi oturumu başlat"));
                row.set_subtitle(tr!(
                    "Sync health and control via phone",
                    "Telefon üzerinden eşitleme ve kontrol"
                ));
            }
            qr.set_visible(false);
            qr.set_paintable(None::<&gtk::gdk::Texture>);
            manual.set_text("");
            manual.set_visible(false);
        }
        glib::ControlFlow::Continue
    });
}

pub(super) fn begin(ui: &Ui, mut link: crate::companion::Session) {
    link.set_active(true);
    if !cfg!(test) {
        band::release_to_phone();
    }
    ui.phone.replace(Some(link));
    ui.devices.set_visible(false);
    ui.watchfaces.set_sensitive(false);
    ui.set_sync_sensitive(false);
    ui.bar.clear_requests();
    ui.bar.battery.set(None);
    dashboard::update_battery(&ui.battery, None);
    ui.status
        .set_text(tr!("Waiting for phone…", "Telefon bekleniyor…"));
}

fn end(ui: &Rc<Ui>) {
    ui.device_busy.set(false);
    let interrupted = ui.bar.measuring();
    ui.bar.clear_requests();
    ui.bar.finish(false);
    ui.bar.phone_connected.set(false);
    ui.bar.battery.set(None);
    dashboard::update_battery(&ui.battery, None);
    if interrupted {
        ui.measurement.set_text(tr!(
            "Phone disconnected during measurement.",
            "Ölçüm sırasında telefon bağlantısı kesildi."
        ));
    }
    ui.status.set_text(tr!("Session ended", "Oturum sona erdi"));
    clear(&ui.phone_features);
    ui.devices.set_visible(true);
    ui.watchfaces.set_sensitive(true);
    ui.set_sync_sensitive(ui.sync_target.borrow().is_some());
    if !cfg!(test) && ui.sync_target.borrow().is_none() {
        scan(ui);
    }
}

pub(super) fn status(s: &State) -> &'static str {
    if !s.online() {
        tr!("Waiting for phone…", "Telefon bekleniyor…")
    } else if s.connected {
        tr!(
            "Band connected via phone",
            "Bileklik telefon üzerinden bağlı"
        )
    } else {
        tr!(
            "Phone online · Band offline",
            "Telefon çevrimiçi · Bileklik bağlı değil"
        )
    }
}

pub(super) fn sync_action(request: SyncRequest) -> Option<&'static str> {
    use band::SyncKind::*;
    Some(match request {
        SyncRequest::All => "sync",
        SyncRequest::Health(kind, _) => match kind {
            Activity => "sync:activity",
            Sleep => "sync:sleep",
            TruSleep => "sync:trueSleep",
            Stress => "sync:stress",
            Workouts => "sync:workouts",
            Emotions => return None,
        },
    })
}

pub(super) fn send(ui: &Ui, action: &str) -> bool {
    let accepted = !ui.device_busy.get()
        && ui
            .phone
            .borrow()
            .as_ref()
            .is_some_and(|link| link.state.lock().unwrap().queue(action));
    let message = if accepted {
        ui.device_busy.set(true);
        ui.set_sync_sensitive(false);
        ui.phone_features.set_sensitive(false);
        match action {
            "pulse" => tr!("Measuring heart rate…", "Nabız ölçülüyor…"),
            "stress" => tr!("Measuring stress…", "Stres ölçülüyor…"),
            "sync" => tr!("Syncing…", "Eşitleniyor…"),
            _ => tr!("Waiting for phone…", "Telefon bekleniyor…"),
        }
    } else {
        tr!(
            "Check the band connection and keep Open Band 10 open.",
            "Bileklik bağlantısını kontrol et ve Open Band 10’u açık tut."
        )
    };
    ui.status.set_text(message);
    ui.measurement.set_text(message);
    accepted
}

fn setting_id(setting: band::MeasurementSetting) -> Option<&'static str> {
    use band::MeasurementSetting::*;
    Some(match setting {
        TruSleep => "7/22",
        AutoHeartRate => "7/23",
        AutoSpo2 => "7/36",
        AutoStress => "32/9",
        ActivityReminder => "7/7",
        ActivateOnLift => "1/9",
        DisconnectAlert => "11/3",
        DndNotWorn => "2/8",
        _ => return None,
    })
}

type Expanded = Rc<RefCell<std::collections::HashSet<glib::GString>>>;
fn render_features(ui: &Rc<Ui>, state: &State, expanded: &Expanded) {
    let container = &ui.phone_features;
    clear(container);
    let quick = band_group(container, tr!("Quick actions", "Hızlı işlemler"));
    for (action, title, subtitle, icon, tone, caption) in [
        (
            "find",
            tr!("Find my band", "Bilekliği bul"),
            tr!("Play an alert for 5 seconds", "5 saniyelik uyarı çal"),
            "find-location-symbolic",
            "stress",
            tr!("Find", "Bul"),
        ),
        (
            "weather",
            tr!("Weather", "Hava durumu"),
            tr!(
                "Use the location selected on phone",
                "Telefonda seçilen konumu kullan"
            ),
            "weather-clear-symbolic",
            "stress",
            tr!("Refresh now", "Şimdi yenile"),
        ),
        (
            "clock",
            tr!("Band clock", "Bileklik saati"),
            tr!("Use phone time", "Telefon saatini kullan"),
            "alarm-symbolic",
            "sleep",
            tr!("Sync", "Eşitle"),
        ),
    ] {
        let button = gtk::Button::with_label(caption);
        let weak = Rc::downgrade(ui);
        button.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                send(&ui, action);
            }
        });
        action_row(&quick, title, subtitle, icon, tone, &button);
    }
    if !state.settings {
        return;
    }
    let settings = band_group(container, tr!("Band settings", "Bileklik ayarları"));
    settings.set_description(Some(tr!(
        "Last choices saved on phone. A dash means unknown.",
        "Telefonda kaydedilen son seçimler. Çizgi, durumun bilinmediğini gösterir."
    )));
    let support = band::MeasurementSupport {
        trusleep: true,
        auto_hr: true,
        auto_spo2: true,
        auto_stress: true,
        activity_reminder: true,
        activate_on_lift: true,
        disconnect_alert: true,
        dnd_not_worn: true,
        ..Default::default()
    };
    for (label, setting, rows) in measurement_rows(&settings, &support) {
        let Some(id) = setting_id(setting) else {
            continue;
        };
        if rows.first_child().is_none()
            && let Some(header) = rows
                .ancestor(adw::ExpanderRow::static_type())
                .and_downcast::<adw::ExpanderRow>()
        {
            header.set_expanded(expanded.borrow().contains(&header.title()));
            let active = expanded.clone();
            header.connect_expanded_notify(move |row| {
                if row.is_expanded() {
                    active.borrow_mut().insert(row.title());
                } else {
                    active.borrow_mut().remove(&row.title());
                }
            });
        }
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let title = text(label);
        title.set_hexpand(true);
        line.append(&title);
        let current = state.options.get(id).copied();
        let weak = Rc::downgrade(ui);
        if let Some(value) = current {
            let switch = gtk::Switch::builder()
                .active(value)
                .valign(gtk::Align::Center)
                .build();
            switch.set_tooltip_text(Some(label));
            switch.connect_state_set(move |toggle, enabled| {
                if enabled != value {
                    toggle.set_active(value);
                    if let Some(ui) = weak.upgrade() {
                        send(&ui, &format!("set:{id}:{}", u8::from(enabled)));
                    }
                }
                glib::Propagation::Stop
            });
            line.append(&switch);
        } else {
            let choice =
                gtk::DropDown::from_strings(&["—", tr!("Off", "Kapalı"), tr!("On", "Açık")]);
            choice.connect_selected_notify(move |choice| {
                let selected = choice.selected();
                if matches!(selected, 1 | 2) {
                    choice.set_selected(0);
                    if let Some(ui) = weak.upgrade() {
                        send(&ui, &format!("set:{id}:{}", selected - 1));
                    }
                }
            });
            line.append(&choice);
        }
        rows.append(&line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_categories_use_distinct_phone_commands() {
        use band::SyncKind::*;
        assert_eq!(sync_action(SyncRequest::All), Some("sync"));
        for (kind, action) in [
            (Activity, "sync:activity"),
            (TruSleep, "sync:trueSleep"),
            (Sleep, "sync:sleep"),
            (Stress, "sync:stress"),
            (Workouts, "sync:workouts"),
        ] {
            assert_eq!(sync_action(SyncRequest::Health(kind, "")), Some(action));
        }
        assert_eq!(sync_action(SyncRequest::Health(Emotions, "")), None);
    }
    #[test]
    fn authentication_pause_is_specific_to_selected_band() {
        let address = "AA:BB:CC:DD:EE:FF".parse().unwrap();
        let path = "/org/bluez/hci0/dev_AA_BB_CC_DD_EE_FF";
        let reason = "org.bluez.Reason.Authentication";
        assert!(is_auth_failure(path, reason, address));
        assert!(!is_auth_failure(path, "org.bluez.Reason.Timeout", address));
        assert!(!is_auth_failure(
            path,
            reason,
            "AA:BB:CC:DD:EE:01".parse().unwrap()
        ));
    }
}
