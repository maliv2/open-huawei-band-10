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
        let connection = if ui.bar.phone_connected.get() || band::connected() {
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    Off,
    Tray,
    Omarchy,
}

pub(super) struct PanelControl {
    initial: Panel,
    switch: gtk::Switch,
    location: gtk::DropDown,
}

impl PanelControl {
    pub(super) fn new(ui: &Ui, parent: &gtk::Box) -> Self {
        let initial = if native(ui) {
            Panel::Omarchy
        } else if ui.settings.borrow().tray == Some(true) {
            Panel::Tray
        } else {
            Panel::Off
        };
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let label = text(tr!("Desktop panel", "Masaüstü paneli"));
        label.set_selectable(false);
        label.set_hexpand(true);
        let switch = gtk::Switch::builder()
            .active(initial != Panel::Off)
            .valign(gtk::Align::Center)
            .build();
        label.set_mnemonic_widget(Some(&switch));
        let location = gtk::DropDown::from_strings(&[
            tr!("Omarchy bar", "Omarchy çubuğu"),
            tr!("System tray", "Sistem tepsisi"),
        ]);
        let selectable = omarchy() || initial == Panel::Omarchy;
        location.set_selected(u32::from(!selectable || initial == Panel::Tray));
        location.set_visible(selectable);
        switch
            .bind_property("active", &location, "sensitive")
            .sync_create()
            .build();
        row.append(&label);
        row.append(&location);
        row.append(&switch);
        row.set_sensitive(!ui.tray.installing.get());
        parent.append(&row);
        Self {
            initial,
            switch,
            location,
        }
    }

    fn selected(&self) -> Panel {
        if !self.switch.is_active() {
            Panel::Off
        } else if self.location.selected() == 0 {
            Panel::Omarchy
        } else {
            Panel::Tray
        }
    }

    pub(super) fn save(&self, ui: &Rc<Ui>, mut updated: settings::AppSettings) -> Result<()> {
        let selected = self.selected();
        if selected == self.initial {
            settings::save(&updated)?;
            ui.settings.replace(updated);
            return Ok(());
        }
        updated.tray = Some(selected == Panel::Tray);
        let previous = ui.settings.borrow().clone();
        let config = glib::user_config_dir().join("omarchy");
        let install_needed = selected == Panel::Omarchy
            && !config
                .join("plugins/mali.band-panel/manifest.json")
                .is_file();
        if install_needed {
            // The installer switches away from the tray only after a successful install.
            updated.tray = previous.tray;
        }
        if !install_needed && (self.initial == Panel::Omarchy || selected == Panel::Omarchy) {
            let file = gio::File::for_path(config.join("shell.json"));
            let (bytes, etag) = file.load_contents(gio::Cancellable::NONE)?;
            let mut layout = serde_json::from_slice(&bytes)?;
            edit_layout(
                &mut layout,
                selected == Panel::Omarchy,
                &mut updated.panel_position,
            )?;
            let contents = serde_json::to_vec_pretty(&layout)?;
            settings::save(&updated)?;
            if let Err(err) = file.replace_contents(
                &contents,
                etag.as_deref(),
                false,
                gio::FileCreateFlags::NONE,
                gio::Cancellable::NONE,
            ) {
                settings::save(&previous)?;
                return Err(err.into());
            }
        } else {
            settings::save(&updated)?;
        }
        ui.settings.replace(updated);
        if self.initial == Panel::Omarchy {
            ui.bar.disable();
        }
        match selected {
            Panel::Off => stop(ui),
            Panel::Tray => start(ui),
            Panel::Omarchy if install_needed => install(ui),
            Panel::Omarchy => {
                stop(ui);
                bar::command(ui, None);
            }
        }
        Ok(())
    }
}

fn edit_layout(
    layout: &mut serde_json::Value,
    enabled: bool,
    position: &mut Option<settings::PanelPosition>,
) -> Result<()> {
    if enabled && has_widget(layout) {
        return Ok(());
    }
    let sections = layout["bar"]["layout"]
        .as_object_mut()
        .context("Omarchy layout")?;
    if enabled {
        let saved = position
            .take()
            .filter(|p| p.widget["id"] == "mali.band-panel");
        let section = saved
            .as_ref()
            .map(|p| p.section.as_str())
            .filter(|key| sections.contains_key(*key))
            .unwrap_or("right");
        let items = sections
            .get_mut(section)
            .and_then(|list| list.as_array_mut())
            .context("Omarchy section")?;
        if let Some(saved) = saved {
            items.insert(saved.index.min(items.len()), saved.widget);
        } else {
            items.push(serde_json::json!({"id":"mali.band-panel"}));
        }
    } else {
        for (section, list) in sections {
            let Some(items) = list.as_array_mut() else {
                continue;
            };
            if let Some(index) = items
                .iter()
                .position(|item| item["id"] == "mali.band-panel")
            {
                *position = Some(settings::PanelPosition {
                    section: section.clone(),
                    index,
                    widget: items[index].clone(),
                });
                items.retain(|item| item["id"] != "mali.band-panel");
            }
        }
    }
    Ok(())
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

fn choose(ui: &Rc<Ui>) {
    let offer = omarchy();
    let (title, body) = if offer {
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
    dialog.add_response("off", tr!("No icon", "Simge gösterme"));
    dialog.add_response("tray", tr!("System tray", "Sistem tepsisi"));
    if offer {
        dialog.add_response("native", tr!("Omarchy bar", "Omarchy çubuğu"));
    }
    let suggested = if offer { "native" } else { "tray" };
    dialog.set_response_appearance(suggested, adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some(suggested));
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
    fn panel_switch_restores_position_and_preserves_other_widgets() -> Result<()> {
        let original = serde_json::json!({"bar":{"layout":{
            "left":[{"id":"first"},{"id":"mali.band-panel","custom":true},{"id":"last"}],
            "right":[{"id":"other"}]
        }},"idle":{"lock":600}});
        let mut layout = original.clone();
        let mut position = None;
        edit_layout(&mut layout, false, &mut position)?;
        assert!(!has_widget(&layout));
        assert_eq!(
            layout["bar"]["layout"]["left"],
            serde_json::json!([{"id":"first"},{"id":"last"}])
        );
        let mut position = serde_json::from_slice(&serde_json::to_vec(&position)?)?;
        edit_layout(&mut layout, true, &mut position)?;
        edit_layout(&mut layout, true, &mut position)?;
        assert_eq!(layout, original);
        Ok(())
    }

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
