// Keep readings in GTK. Only static actions and the icon cross the session bus.
use super::*;
use ksni::blocking::TrayMethods;
use tokio::sync::mpsc;

#[derive(Default)]
pub(super) struct Desktop {
    started: Cell<bool>,
    installing: Cell<bool>,
    generation: Cell<u64>,
    handle: RefCell<Option<ksni::blocking::Handle<Indicator>>>,
    popup: RefCell<Option<adw::Window>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Panel,
    Open,
    Sync,
    Quit,
    Online(bool),
}

struct Indicator {
    tx: mpsc::UnboundedSender<Action>,
    icon: ksni::Icon,
}

fn indicator(tx: mpsc::UnboundedSender<Action>) -> Result<Indicator> {
    let stream = gio::MemoryInputStream::from_bytes(&glib::Bytes::from_static(include_bytes!(
        "../../omarchy/mali.band-panel/band.png"
    )));
    let image = gtk::gdk_pixbuf::Pixbuf::from_stream_at_scale(
        &stream,
        48,
        48,
        true,
        gio::Cancellable::NONE,
    )?;
    let mut data = vec![0; 48 * 48 * 4];
    let offset = (48 - image.width() as usize) / 2;
    for (y, row) in image
        .read_pixel_bytes()
        .chunks(image.rowstride() as usize)
        .enumerate()
    {
        for (x, pixel) in row
            .as_chunks::<4>()
            .0
            .iter()
            .take(image.width() as usize)
            .enumerate()
        {
            let pos = (48 * y + offset + x) * 4;
            data[pos..pos + 4].copy_from_slice(&[pixel[3], pixel[0], pixel[1], pixel[2]]);
        }
    }
    Ok(Indicator {
        tx,
        icon: ksni::Icon {
            width: 48,
            height: 48,
            data,
        },
    })
}

impl ksni::Tray for Indicator {
    fn id(&self) -> String {
        env!("CARGO_PKG_NAME").into()
    }
    fn title(&self) -> String {
        "Huawei Band 10".into()
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![self.icon.clone()]
    }
    fn activate(&mut self, _: i32, _: i32) {
        let _ = self.tx.send(Action::Panel);
    }
    fn watcher_offline(&self, _: ksni::OfflineReason) -> bool {
        let _ = self.tx.send(Action::Online(false));
        true
    }
    fn watcher_online(&self) {
        let _ = self.tx.send(Action::Online(true));
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        [
            (tr!("Band panel", "Bileklik paneli"), Action::Panel),
            (tr!("Open app", "Uygulamayı aç"), Action::Open),
            (tr!("Sync all", "Tümünü eşitle"), Action::Sync),
            (tr!("Quit", "Çıkış"), Action::Quit),
        ]
        .into_iter()
        .map(|(label, action)| {
            ksni::menu::StandardItem {
                label: label.into(),
                activate: Box::new(move |item: &mut Self| {
                    let _ = item.tx.send(action);
                }),
                ..Default::default()
            }
            .into()
        })
        .collect()
    }
}

pub(super) fn stop(ui: &Ui) {
    ui.tray.generation.set(ui.tray.generation.get() + 1);
    if let Some(handle) = ui.tray.handle.take() {
        drop(handle.shutdown());
    }
    if let Some(popup) = ui.tray.popup.take() {
        popup.close();
    }
    ui.window.set_hide_on_close(ui.bar.enabled.get());
}

fn online(ui: &Ui, available: bool) {
    ui.window
        .set_hide_on_close(available || ui.bar.enabled.get());
    if !available {
        ui.window.present();
        ui.status.set_text(tr!(
            "System tray unavailable. Enable AppIndicator or StatusNotifierItem support and retry in Settings.",
            "Sistem tepsisi kullanılamıyor. AppIndicator veya StatusNotifierItem desteğini açıp Ayarlar’dan tekrar dene."
        ));
    }
}

fn start(ui: &Rc<Ui>) {
    stop(ui);
    let generation = ui.tray.generation.get();
    let weak = Rc::downgrade(ui);
    glib::spawn_future_local(async move {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let result =
            gio::spawn_blocking(move || -> Result<_> { Ok(indicator(tx)?.spawn()?) }).await;
        let Some(ui) = weak.upgrade() else { return };
        if ui.tray.generation.get() != generation {
            if let Ok(Ok(handle)) = result {
                drop(handle.shutdown());
            }
            return;
        }
        let Ok(Ok(handle)) = result else {
            online(&ui, false);
            return;
        };
        ui.tray.handle.replace(Some(handle));
        online(&ui, true);
        drop(ui);
        while let Some(action) = rx.recv().await {
            let Some(ui) = weak.upgrade() else { return };
            if ui.tray.generation.get() != generation {
                return;
            }
            match action {
                Action::Panel => panel(&ui),
                Action::Open => ui.window.present(),
                Action::Sync => request_sync(&ui, SyncRequest::All),
                Action::Quit => {
                    if let Some(app) = ui.window.application() {
                        app.quit()
                    }
                }
                Action::Online(value) => online(&ui, value),
            }
        }
    });
}

fn panel(ui: &Rc<Ui>) {
    if let Some(window) = ui.tray.popup.borrow().as_ref() {
        window.present();
        return;
    }
    let window = adw::Window::builder()
        .title("Huawei Band 10")
        .default_width(340)
        .resizable(false)
        .build();
    window.set_application(ui.window.application().as_ref());
    let layout = gtk::Box::new(gtk::Orientation::Vertical, 10);
    let header = adw::HeaderBar::new();
    let open = gtk::Button::from_icon_name("window-new-symbolic");
    open.set_tooltip_text(Some(tr!("Open app", "Uygulamayı aç")));
    let main = ui.window.clone();
    open.connect_clicked(move |_| main.present());
    header.pack_start(&open);
    header.set_show_start_title_buttons(false);
    header.set_show_end_title_buttons(false);
    let close = gtk::Button::from_icon_name("window-close-symbolic");
    close.set_tooltip_text(Some(tr!("Close", "Kapat")));
    let weak = window.downgrade();
    close.connect_clicked(move |_| {
        if let Some(window) = weak.upgrade() {
            window.close();
        }
    });
    header.pack_end(&close);
    layout.append(&header);
    let status = gtk::Label::new(None);
    layout.append(&status);
    let grid = gtk::Grid::builder()
        .row_spacing(8)
        .column_spacing(8)
        .column_homogeneous(true)
        .margin_start(12)
        .margin_end(12)
        .margin_bottom(12)
        .build();
    let mut readings = Vec::new();
    for (index, (key, label, unit)) in [
        ("heart", tr!("Heart rate", "Nabız"), " bpm"),
        ("stress", tr!("Stress", "Stres"), ""),
        ("oxygen", "SpO₂", "%"),
        ("sleep", tr!("Sleep", "Uyku"), ""),
        ("steps", tr!("Steps", "Adım"), ""),
        ("calories", tr!("Active energy", "Aktif enerji"), " kcal"),
    ]
    .into_iter()
    .enumerate()
    {
        let reading = gtk::Label::new(None);
        reading.set_justify(gtk::Justification::Center);
        let column = index as i32 % 2;
        let row = index as i32 / 2;
        if matches!(key, "heart" | "stress") {
            let button = gtk::Button::builder().child(&reading).build();
            let weak = Rc::downgrade(ui);
            button.connect_clicked(move |_| {
                if let Some(ui) = weak.upgrade() {
                    bar::request(&ui, Some(key))
                }
            });
            grid.attach(&button, column, row, 1, 1);
        } else {
            grid.attach(&reading, column, row, 1, 1);
        }
        readings.push((reading, key, label, unit));
    }
    layout.append(&grid);
    window.set_content(Some(&layout));
    let weak = Rc::downgrade(ui);
    let refresh = move || {
        let Some(ui) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        let connection = if band::connected() {
            tr!("Connected", "Bağlı")
        } else {
            tr!("Disconnected", "Bağlı değil")
        };
        let battery = ui
            .bar
            .battery
            .get()
            .map(|p| format!(" · {p}%"))
            .unwrap_or_default();
        status.set_text(&format!("{connection}{battery}"));
        let data = ui.bar.readings.borrow();
        for (tile, key, label, unit) in &readings {
            let value = &data[*key];
            let number = value
                .as_u64()
                .or_else(|| value[0].as_u64())
                .or_else(|| value.as_f64().map(|v| v as u64));
            let reading = match number {
                Some(n) if *key == "sleep" => format!("{}:{:02}", n / 60, n % 60),
                Some(n) => format!("{n}{unit}"),
                None => "—".into(),
            };
            let state = ui.bar.action_label(key).unwrap_or(&reading);
            tile.set_text(&format!("{label}\n{state}"));
            tile.set_tooltip_text(value[1].as_str().or(data["day"].as_str()));
        }
        glib::ControlFlow::Continue
    };
    let _ = refresh();
    let timer = Cell::new(Some(glib::timeout_add_local(
        Duration::from_millis(500),
        refresh,
    )));
    let weak = Rc::downgrade(ui);
    window.connect_close_request(move |_| {
        if let Some(timer) = timer.take() {
            timer.remove();
        }
        if let Some(ui) = weak.upgrade() {
            ui.tray.popup.take();
        }
        glib::Propagation::Proceed
    });
    ui.tray.popup.replace(Some(window.clone()));
    window.present();
}

fn omarchy() -> bool {
    std::env::var_os("OMARCHY_PATH").is_some()
        && ["omarchy", "omarchy-shell", "jq"]
            .iter()
            .all(|cmd| glib::find_program_in_path(cmd).is_some())
}

fn has_widget(layout: &serde_json::Value) -> bool {
    layout["bar"]["layout"].as_object().is_some_and(|sections| {
        sections
            .values()
            .filter_map(|list| list.as_array())
            .flatten()
            .any(|item| item["id"] == "mali.band-panel")
    })
}

fn native(ui: &Ui) -> bool {
    ui.bar.enabled.get()
        || (omarchy()
            && std::fs::read(glib::user_config_dir().join("omarchy/shell.json"))
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .is_some_and(|layout| has_widget(&layout)))
}

pub(super) fn startup(ui: &Rc<Ui>) {
    if ui.tray.started.replace(true) {
        return;
    }
    if native(ui) {
        if !ui.bar.enabled.get() {
            bar::command(ui, None);
        }
        return;
    }
    let preference = ui.settings.borrow().tray;
    match preference {
        None => choose(ui),
        Some(true) => start(ui),
        Some(false) => (),
    }
}

fn remember(ui: &Ui, enabled: bool) {
    let mut settings = ui.settings.borrow().clone();
    settings.tray = Some(enabled);
    if settings::save(&settings).is_ok() {
        ui.settings.replace(settings);
    } else {
        ui.status.set_text(tr!(
            "Could not save panel preference.",
            "Panel tercihi kaydedilemedi."
        ));
    }
}

pub(super) fn choose(ui: &Rc<Ui>) {
    if ui.tray.installing.get() {
        return;
    }
    let installed = native(ui);
    let offer = omarchy() && !installed;
    let (title, body) = if installed {
        (
            tr!("Omarchy panel is active", "Omarchy paneli etkin"),
            tr!(
                "Remove the widget in Omarchy bar settings and restart the app to use the system tray instead.",
                "Sistem tepsisine geçmek için Omarchy çubuk ayarlarından bileklik simgesini kaldırıp uygulamayı yeniden başlat."
            ),
        )
    } else if offer {
        (
            tr!(
                "Add the band to the Omarchy bar?",
                "Üst çubuğa bileklik paneli eklensin mi?"
            ),
            tr!(
                "The Omarchy widget starts the app in the background. You can also use a system tray icon while the app is running.",
                "Omarchy paneli uygulamayı arka planda başlatır. İstersen yalnızca uygulama çalışırken görünen sistem tepsisi simgesini seçebilirsin."
            ),
        )
    } else {
        (
            tr!(
                "Show the band in the system tray?",
                "Bileklik sistem tepsisinde görünsün mü?"
            ),
            tr!(
                "Open the compact panel from the icon. Closing the main window keeps the app running. Ctrl+Q quits. Change this in Settings.",
                "Simgeden küçük paneli açabilirsin. Ana pencereyi kapatınca uygulama çalışmaya devam eder. Ctrl+Q ile çıkabilirsin. Tercihini Ayarlar’dan değiştirebilirsin."
            ),
        )
    };
    let dialog = adw::AlertDialog::new(Some(title), Some(body));
    dialog.set_close_response("cancel");
    if installed {
        dialog.add_response("cancel", tr!("OK", "Tamam"));
    } else {
        dialog.add_response("off", tr!("No icon", "Simge gösterme"));
        dialog.add_response("tray", tr!("System tray", "Sistem tepsisi"));
        if offer {
            dialog.add_response("native", tr!("Omarchy bar", "Omarchy çubuğu"));
        }
        let suggested = if offer { "native" } else { "tray" };
        dialog.set_response_appearance(suggested, adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some(suggested));
    }
    let weak = Rc::downgrade(ui);
    dialog.connect_response(None, move |_, response| {
        let Some(ui) = weak.upgrade() else { return };
        match response {
            "native" => install(&ui),
            "tray" if !native(&ui) => {
                remember(&ui, true);
                start(&ui);
            }
            "off" => {
                remember(&ui, false);
                stop(&ui);
            }
            _ => (),
        }
    });
    dialog.present(Some(&ui.window));
}

fn install(ui: &Rc<Ui>) {
    ui.tray.installing.set(true);
    let weak = Rc::downgrade(ui);
    glib::spawn_future_local(async move {
        let result = gio::spawn_blocking(|| -> Result<()> {
            let dir = tempfile::tempdir()?;
            unpack(dir.path(), &std::env::current_exe()?)?;
            let output = std::process::Command::new("bash")
                .arg(dir.path().join("add-panel.sh"))
                .output()?;
            ensure!(output.status.success(), "Omarchy");
            Ok(())
        })
        .await;
        let Some(ui) = weak.upgrade() else { return };
        ui.tray.installing.set(false);
        if matches!(result, Ok(Ok(()))) {
            stop(&ui);
            bar::command(&ui, None);
            remember(&ui, false);
            ui.status
                .set_text(tr!("Omarchy panel installed.", "Omarchy paneli kuruldu."));
        } else {
            ui.status.set_text(tr!(
                "Could not install the Omarchy panel. Try System tray in Settings.",
                "Omarchy paneli kurulamadı. Ayarlar’dan sistem tepsisini deneyebilirsin."
            ));
        }
    });
}

// Include the plugin in every binary, including the portable release.
fn unpack(root: &std::path::Path, exe: &std::path::Path) -> Result<()> {
    use std::fs;
    let dir = root.join("mali.band-panel");
    fs::create_dir_all(dir.join("i18n"))?;
    fs::write(
        root.join("add-panel.sh"),
        include_bytes!("../../omarchy/add-panel.sh"),
    )?;
    fs::write(
        root.join("update-panel.sh"),
        include_bytes!("../../omarchy/update-panel.sh"),
    )?;
    macro_rules! copy_files {
        ($($path:literal),*) => {
            $(fs::write(
                dir.join($path),
                include_bytes!(concat!("../../omarchy/mali.band-panel/", $path)),
            )?;)*
        }
    }
    copy_files!(
        "manifest.json",
        "BandButton.qml",
        "BandPanel.qml",
        "Model.js",
        "band.png",
        "open.png",
        "i18n/en.json",
        "i18n/tr.json"
    );
    let source = include_str!("../../omarchy/mali.band-panel/BandData.qml");
    let path = serde_json::to_string(exe)?;
    let qml = source.replace(
        r#"Quickshell.env("HOME") + "/.local/bin/huawei-band-linux""#,
        &path,
    );
    ensure!(qml != source, "BandData executable");
    fs::write(dir.join("BandData.qml"), qml)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_existing_panel_in_any_section() {
        assert!(has_widget(
            &serde_json::json!({"bar":{"layout":{"left":[{"id":"mali.band-panel"}]}}})
        ));
        assert!(!has_widget(
            &serde_json::json!({"bar":{"layout":{"right":[{"id":"other"}]}}})
        ));
    }
    #[test]
    fn embedded_plugin_uses_actual_executable() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let exe = std::path::Path::new("/test path/quo\"te/band");
        unpack(dir.path(), exe)?;
        let qml = std::fs::read_to_string(dir.path().join("mali.band-panel/BandData.qml"))?;
        assert!(qml.contains(&serde_json::to_string(exe)?));
        Ok(())
    }
    #[test]
    fn tray_icon_and_activation() -> Result<()> {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut item = indicator(tx)?;
        assert_eq!(item.icon.data.len(), 48 * 48 * 4);
        assert!(item.icon.data.as_chunks::<4>().0.iter().any(|p| p[0] > 0));
        ksni::Tray::activate(&mut item, 0, 0);
        assert_eq!(rx.try_recv()?, Action::Panel);
        assert_eq!(ksni::Tray::menu(&item).len(), 4);
        Ok(())
    }
}
