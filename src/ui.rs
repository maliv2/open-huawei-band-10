mod bar;
mod chart;
mod dashboard;
mod design;
mod iphone;
mod pairing;
mod recovery;
mod sleep;
mod tray;
mod watchface;
mod workout;
use crate::{ai_export, archive, band, history, secrets, settings, weather};
use adw::prelude::*;
use anyhow::{Context, Result, ensure};
use chrono::{DateTime, Datelike, Local, TimeZone, Timelike};
use gtk::{gio, glib};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    os::unix::fs::DirBuilderExt,
    path::PathBuf,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use zeroize::Zeroizing;

type Key = Zeroizing<String>;

#[derive(Clone)]
struct Archive {
    path: PathBuf,
}

#[derive(Clone)]
struct BandSync {
    supports_notifications: Rc<Cell<bool>>,
    band: band::Band,
    result: gtk::Label,
    features: gtk::Box,
}

#[derive(Clone, Copy)]
enum SyncRequest {
    All,
    Health(band::SyncKind, &'static str),
}

pub(crate) struct Ui {
    bar: bar::Bar,
    tray: tray::Desktop,
    window: adw::ApplicationWindow,
    status: gtk::Label,
    spinner: gtk::Spinner,
    archive: RefCell<Option<Archive>>,
    settings: RefCell<settings::AppSettings>,
    busy: Cell<bool>,
    scan_button: gtk::Button,
    scan_busy: Cell<bool>,
    scan_retry: RefCell<Option<glib::SourceId>>,
    auth_failure: Cell<Option<bluer::Address>>,
    device_busy: Rc<Cell<bool>>,
    sync_button: gtk::Button,
    today_sync_button: gtk::Button,
    phone: RefCell<Option<crate::companion::Session>>,
    waiting_phone: RefCell<Option<crate::companion::Session>>,
    phone_features: gtk::Box,
    sync_target: RefCell<Option<BandSync>>,
    pending_sync: Cell<Option<SyncRequest>>,
    pending_weather_location: RefCell<Option<WeatherSelection>>,
    waiting_for_bluetooth: Cell<bool>,
    devices: gtk::Box,
    watchfaces: gtk::Box,
    stack: adw::ViewStack,
    health: gtk::Box,
    workouts: gtk::Box,
    history: gtk::DropDown,
    today_content: gtk::Box,
    measurement: gtk::Label,
    today_status: gtk::Label,
    battery: gtk::Box,
    find_phone_dialog: RefCell<Option<adw::AlertDialog>>,
}

// An expired HiChain session is renewed on the next request over the existing link.
fn has_band_link() -> bool {
    band::connected() || band::session_expired()
}

impl Ui {
    fn setup_available(&self) -> bool {
        self.phone.borrow().is_none()
            && !self.scan_busy.get()
            && !self.device_busy.get()
            && !has_band_link()
    }

    fn set_sync_sensitive(&self, sensitive: bool) {
        self.sync_button.set_sensitive(sensitive);
        self.today_sync_button.set_sensitive(sensitive);
    }
}

fn section_card() -> gtk::Box {
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 10);
    box_.add_css_class("card");
    box_.add_css_class("section-card");
    box_
}

fn band_group(parent: &gtk::Box, title: &str) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder().title(title).build();
    parent.append(&group);
    group
}

fn action_row(
    group: &adw::PreferencesGroup,
    title: &str,
    subtitle: &str,
    icon: &str,
    tone: &str,
    button: &gtk::Button,
) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .use_markup(false)
        .title(title)
        .subtitle(subtitle)
        .build();
    row.add_prefix(&design::badge(icon, tone));
    button.set_valign(gtk::Align::Center);
    row.add_suffix(button);
    row.set_activatable_widget(Some(button));
    group.add(&row);
    row
}

fn band_details(
    group: &adw::PreferencesGroup,
    title: &str,
    subtitle: &str,
    icon: &str,
    tone: &str,
) -> gtk::Box {
    band_expander(group, title, subtitle, icon, tone).1
}

fn band_expander(
    group: &adw::PreferencesGroup,
    title: &str,
    subtitle: &str,
    icon: &str,
    tone: &str,
) -> (adw::ExpanderRow, gtk::Box) {
    let row = adw::ExpanderRow::builder()
        .use_markup(false)
        .title(title)
        .subtitle(subtitle)
        .build();
    row.add_prefix(&design::badge(icon, tone));
    let inner = gtk::Box::new(gtk::Orientation::Vertical, 10);
    inner.set_margin_top(12);
    inner.set_margin_bottom(12);
    inner.set_margin_start(16);
    inner.set_margin_end(16);
    row.add_row(
        &gtk::ListBoxRow::builder()
            .activatable(false)
            .selectable(false)
            .child(&inner)
            .build(),
    );
    group.add(&row);
    group.set_visible(true);
    (row, inner)
}

fn text(value: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(value)
        .xalign(0.0)
        .wrap(true)
        .selectable(true)
        .build()
}

fn page_clamped(max_width: i32) -> (gtk::ScrolledWindow, gtk::Box) {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 16);
    content.set_margin_top(24);
    content.set_margin_bottom(24);
    content.set_margin_start(20);
    content.set_margin_end(20);
    let clamp = adw::Clamp::builder()
        .maximum_size(max_width)
        .tightening_threshold(500)
        .child(&content)
        .build();
    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&clamp)
        .build();
    (scroller, content)
}

fn clear(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

fn button(parent: &gtk::Box, label: &str, action: impl Fn() + 'static) {
    let widget = gtk::Button::with_label(label);
    widget.set_halign(gtk::Align::Start);
    widget.connect_clicked(move |_| action());
    parent.append(&widget);
}

fn show_settings(ui: &Rc<Ui>) {
    use crate::i18n;
    let current = ui.settings.borrow().clone();
    let dialog = adw::Dialog::new();
    dialog.set_title(tr!("Settings", "Ayarlar"));
    let form = gtk::Box::new(gtk::Orientation::Vertical, 12);
    dialog.set_follows_content_size(true);
    form.add_css_class("settings-form");
    form.set_margin_top(12);
    form.set_margin_bottom(18);
    form.set_margin_start(18);
    form.set_margin_end(18);
    let preferences = section_card();
    let automation = section_card();
    let command = section_card();
    for card in [&preferences, &automation, &command] {
        card.set_spacing(6);
        form.append(card);
    }
    let lang_label = text(tr!(
        "App language (does not change band language)",
        "Uygulama dili (bileklik dilini değiştirmez)"
    ));
    lang_label.add_css_class("heading");
    preferences.append(&lang_label);
    let lang_picker = gtk::DropDown::from_strings(&["English", "Türkçe"]);
    lang_picker.set_selected(u32::from(i18n::turkish()));
    preferences.append(&lang_picker);

    let theme_label = text(tr!("Appearance", "Görünüm"));
    theme_label.add_css_class("heading");
    preferences.append(&theme_label);
    let theme_picker = gtk::DropDown::from_strings(&[
        tr!("System default", "Sistem varsayılanı"),
        tr!("Light", "Açık"),
        tr!("Dark", "Koyu"),
    ]);
    theme_picker.set_selected(current.theme.index());
    preferences.append(&theme_picker);
    let panel = tray::PanelControl::new(ui, &preferences);

    let sync_label = text(tr!(
        "Automatic health sync",
        "Periyodik otomatik sağlık eşitlemesi"
    ));
    sync_label.add_css_class("heading");
    automation.append(&sync_label);
    let sync_picker = gtk::DropDown::from_strings(&[
        tr!("Off", "Kapalı"),
        tr!("Every 15 minutes", "15 dakikada bir"),
        tr!("Every 30 minutes", "30 dakikada bir"),
        tr!("Every 60 minutes", "60 dakikada bir"),
    ]);
    sync_picker.set_selected(current.auto_sync_index());
    automation.append(&sync_picker);
    let pause = gtk::CheckButton::with_label(tr!(
        "Pause automatic Bluetooth reconnection",
        "Otomatik Bluetooth bağlantısını duraklat"
    ));
    pause.set_active(current.pause_reconnect);
    automation.append(&pause);

    let notif_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let notif_label = text(tr!(
        "Forward desktop notifications to the band",
        "Masaüstü bildirimlerini bilekliğe otomatik ilet"
    ));
    notif_label.set_hexpand(true);
    let notif_switch = gtk::Switch::new();
    notif_switch.set_valign(gtk::Align::Center);
    notif_switch.set_active(current.forward_notifications);
    notif_row.append(&notif_label);
    notif_row.append(&notif_switch);
    automation.append(&notif_row);

    let exclude_entry = gtk::Entry::builder()
        .placeholder_text(tr!(
            "Ignored apps, separated by commas",
            "Yoksayılan uygulamalar (virgülle ayır)"
        ))
        .text(&current.excluded_notification_apps)
        .sensitive(current.forward_notifications)
        .build();
    let exclude_ref = exclude_entry.clone();
    notif_switch.connect_active_notify(move |sw| {
        exclude_ref.set_sensitive(sw.is_active());
    });
    automation.append(&exclude_entry);

    let find_cmd_label = text(tr!("Find Phone command", "Telefonu bul komutu"));
    find_cmd_label.add_css_class("heading");
    command.append(&find_cmd_label);
    let find_cmd_entry = gtk::TextView::builder()
        .wrap_mode(gtk::WrapMode::WordChar)
        .accepts_tab(false)
        .left_margin(10)
        .right_margin(10)
        .top_margin(7)
        .bottom_margin(7)
        .build();
    let find_cmd_buffer = find_cmd_entry.buffer();
    find_cmd_buffer.set_text(&current.find_phone_command);
    let hint = text(tr!(
        "Leave empty for the default alert",
        "Varsayılan uyarı için boş bırak"
    ));
    hint.add_css_class("dim-label");
    hint.set_selectable(false);
    hint.set_visible(find_cmd_buffer.char_count() == 0);
    command.append(&find_cmd_entry);
    command.append(&hint);
    find_cmd_buffer.connect_changed(move |buffer| hint.set_visible(buffer.char_count() == 0));

    for title in [
        &lang_label,
        &theme_label,
        &sync_label,
        &find_cmd_label,
        &notif_label,
    ] {
        title.set_selectable(false);
    }
    lang_label.add_css_class("oxygen");
    theme_label.add_css_class("sleep");
    sync_label.add_css_class("steps");
    find_cmd_label.add_css_class("stress");
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_width(true)
        .max_content_width(560)
        .propagate_natural_height(true)
        .child(&form)
        .build();
    let toolbar = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    header.set_show_end_title_buttons(false);
    header.set_show_start_title_buttons(false);
    let cancel = gtk::Button::with_label(tr!("Cancel", "Vazgeç"));
    let save = gtk::Button::with_label(tr!("Save", "Kaydet"));
    save.add_css_class("suggested-action");
    header.pack_start(&cancel);
    header.pack_end(&save);
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&scroll));
    dialog.set_child(Some(&toolbar));
    let close = dialog.downgrade();
    cancel.connect_clicked(move |_| {
        if let Some(dialog) = close.upgrade() {
            dialog.close();
        }
    });
    let close = dialog.downgrade();
    let weak = Rc::downgrade(ui);
    save.connect_clicked(move |_| {
        if let Some(dialog) = close.upgrade() {
            dialog.close();
        }
        let Some(ui) = weak.upgrade() else { return };
        let (start, end) = find_cmd_buffer.bounds();
        let updated = settings::AppSettings {
            pause_reconnect: pause.is_active(),
            tray: ui.settings.borrow().tray,
            panel_position: ui.settings.borrow().panel_position.clone(),
            theme: settings::Theme::from_index(theme_picker.selected()),
            auto_sync_minutes: settings::AppSettings::auto_sync_from_index(sync_picker.selected()),
            forward_notifications: notif_switch.is_active(),
            excluded_notification_apps: exclude_entry.text().trim().to_owned(),
            find_phone_command: find_cmd_buffer.text(&start, &end, true).trim().to_owned(),
        };
        let theme = updated.theme;
        if let Err(e) = panel.save(&ui, updated) {
            ui.status.set_text(&tr_format!(
                "Could not save settings. {e}",
                "Ayarlar kaydedilemedi. {e}"
            ));
            return;
        }
        theme.apply();
        ui.status.set_text(tr!("Settings saved.", "Ayarlar kaydedildi."));

        let turkish = lang_picker.selected() == 1;
        if turkish == i18n::turkish() {
            return;
        }
        if ui.busy.get() || ui.device_busy.get() {
            ui.status.set_text(tr!(
                "Wait for the current operation to finish or stop the music session, then change the language.",
                "İşlemin bitmesini bekle veya müzik oturumunu durdur, ardından dili değiştir."
            ));
            return;
        }
        match i18n::save(turkish) {
            Ok(()) => {
                if let Some(app) = ui.window.application() {
                    crate::RESTART_BAR.store(ui.bar.enabled.get(), Ordering::Relaxed);
                    crate::RESTART.store(true, Ordering::Relaxed);
                    app.quit();
                }
            }
            Err(e) => ui.status.set_text(&tr_format!(
                "Could not save language. {e}",
                "Dil kaydedilemedi. {e}"
            )),
        }
    });
    dialog.present(Some(&ui.window));
}

fn normalize_find_phone_command(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return format!("xdg-open {trimmed}");
    }
    if let Some(rest) = trimmed.strip_prefix("xdg-open ") {
        let arg = rest.trim();
        if !arg.is_empty()
            && !arg.contains("://")
            && !arg.starts_with('/')
            && !arg.starts_with('~')
            && !arg.starts_with('.')
            && !arg.contains(char::is_whitespace)
            && arg.contains('.')
            && !std::path::Path::new(arg).exists()
        {
            return format!("xdg-open https://{arg}");
        }
    }
    trimmed.to_owned()
}

fn find_phone_process(command: &str) -> std::process::Command {
    // A pasted URL is one literal argument, including query parameters.
    if let Some(url) = command.strip_prefix("xdg-open ")
        && (url.trim_start().starts_with("http://") || url.trim_start().starts_with("https://"))
    {
        let mut process = std::process::Command::new("xdg-open");
        process.arg(url.trim());
        return process;
    }
    let mut process = std::process::Command::new("sh");
    process.args(["-c", command]);
    process
}

fn handle_find_phone(ui: &Rc<Ui>, start: bool) {
    if !start {
        if let Some(dialog) = ui.find_phone_dialog.borrow_mut().take() {
            dialog.force_close();
        }
        ui.status.set_text(tr!(
            "Band stopped looking for this computer.",
            "Bileklik bilgisayarı aramayı durdurdu."
        ));
        return;
    }
    let custom_cmd = normalize_find_phone_command(&ui.settings.borrow().find_phone_command);
    if !custom_cmd.is_empty() {
        let message = tr!(
            "Band triggered a custom command.",
            "Bileklik özel komutu çalıştırdı."
        );
        ui.status.set_text(message);
        let status = ui.status.clone();
        glib::spawn_future_local(async move {
            let result = gio::spawn_blocking(move || -> Result<()> {
                band::notifications::send_desktop_alert(
                    tr!("Band shortcut triggered", "Bileklik kısayolu çalıştırıldı"),
                    message,
                );
                let mut child = find_phone_process(&custom_cmd)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()?;
                std::thread::sleep(Duration::from_millis(600));
                if let Some(exit) = child.try_wait()? {
                    anyhow::ensure!(exit.success(), "exit status {exit}");
                } else {
                    std::thread::spawn(move || {
                        let _ = child.wait();
                    });
                }
                Ok(())
            })
            .await;
            if let Ok(Err(err)) = result {
                status.set_text(&tr_format!(
                    "Find Phone command failed: {err:#}",
                    "Telefonu bul komutu başarısız: {err:#}"
                ));
            }
        });
        return;
    }
    if let Some(display) = gtk::gdk::Display::default() {
        display.beep();
    }
    std::thread::spawn(|| {
        band::notifications::send_desktop_alert(
            tr!("Find computer", "Bilgisayarı bul"),
            tr!(
                "Your Huawei Band 10 is ringing this computer.",
                "Huawei Band 10 bu bilgisayarı çaldırıyor."
            ),
        );
    });
    if ui.find_phone_dialog.borrow().is_some() {
        return;
    }
    let dialog = adw::AlertDialog::new(
        Some(tr!(
            "Your band is looking for this computer",
            "Bilekliğin bu bilgisayarı arıyor"
        )),
        Some(tr!(
            "Find Phone was triggered from your Huawei Band 10.",
            "Huawei Band 10 üzerinden Telefonu Bul başlatıldı."
        )),
    );
    dialog.add_response("ok", tr!("Dismiss", "Tamam"));
    dialog.set_default_response(Some("ok"));
    dialog.set_close_response("ok");
    dialog.set_response_appearance("ok", adw::ResponseAppearance::Suggested);
    let weak = Rc::downgrade(ui);
    dialog.connect_response(None, move |_, _| {
        if let Some(ui) = weak.upgrade() {
            ui.find_phone_dialog.take();
        }
    });
    ui.find_phone_dialog.replace(Some(dialog.clone()));
    ui.window.present();
    dialog.present(Some(&ui.window));
}

fn forward_desktop_notifications(
    ui: &Rc<Ui>,
    batch: Vec<band::notifications::DesktopNotification>,
) {
    let settings = ui.settings.borrow().clone();
    if !settings.forward_notifications || ui.device_busy.get() {
        return;
    }
    if !has_band_link() {
        return;
    }
    let Some(target) = ui.sync_target.borrow().clone() else {
        return;
    };
    let filtered: Vec<_> = batch
        .into_iter()
        .filter(|n| band::notifications::should_forward(n, &settings.excluded_notification_apps))
        .take(2)
        .collect();
    if filtered.is_empty() {
        return;
    }
    let band = target.band;
    let status = ui.status.clone();
    glib::spawn_future_local(async move {
        let count = filtered.len();
        let res = gio::spawn_blocking(move || -> Result<()> {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            for notif in filtered {
                rt.block_on(band::send_notification(
                    band.clone(),
                    notif.title,
                    notif.body,
                ))?;
            }
            Ok(())
        })
        .await;
        match res {
            Ok(Ok(())) => status.set_text(&tr_format!(
                "Forwarded {count} desktop notification(s) to the band.",
                "{count} masaüstü bildirimi bilekliğe iletildi."
            )),
            Ok(Err(err)) => status.set_text(&tr_format!(
                "Could not forward desktop notification. {err:#}",
                "Masaüstü bildirimi iletilemedi. {err:#}"
            )),
            Err(_) => {}
        }
    });
}

fn update_status_pill(label: &gtk::Label, text_val: &str, state: u8) {
    if label.text() != text_val {
        label.set_text(text_val);
    }
    label.remove_css_class("status-connected");
    label.remove_css_class("status-warning");
    match state {
        1 => label.add_css_class("status-connected"),
        2 => label.add_css_class("status-warning"),
        _ => {}
    }
}

pub fn activate(ui: &Rc<Ui>, background: bool, metric: Option<&str>) {
    if background {
        tray::stop(ui);
        bar::command(ui, metric);
    }
    if !background || metric == Some("open") {
        ui.window.present();
        tray::startup(ui);
    }
}

pub fn cleanup_bar() {
    bar::cleanup();
}

pub fn build(app: &adw::Application) -> Rc<Ui> {
    let loaded_settings = settings::load();
    loaded_settings.theme.apply();
    design::install();
    if !cfg!(test) {
        band::notifications::start_monitor();
    }

    let stack = adw::ViewStack::new();
    let add = |name, title, icon, width| {
        let (scroller, content) = page_clamped(width);
        stack.add_titled_with_icon(&scroller, Some(name), title, icon);
        content
    };
    let today = add("today", tr!("Today", "Bugün"), "go-home-symbolic", 850);
    today.set_margin_top(12);
    today.set_margin_bottom(10);
    today.set_spacing(9);
    let health_page = add("health", tr!("Health", "Sağlık"), "view-grid-symbolic", 900);
    let workouts_page = add(
        "workouts",
        tr!("Workouts", "Antrenmanlar"),
        "view-list-symbolic",
        780,
    );
    let device = add("device", tr!("Band", "Bileklik"), "bluetooth-symbolic", 760);
    let watch = add(
        "faces",
        tr!("Watch faces", "Kadranlar"),
        "preferences-desktop-wallpaper-symbolic",
        740,
    );
    let tools = add(
        "archive",
        tr!("Archive", "Arşiv"),
        "folder-documents-symbolic",
        740,
    );

    let header = adw::HeaderBar::new();
    let switcher = adw::ViewSwitcher::builder()
        .stack(&stack)
        .policy(adw::ViewSwitcherPolicy::Narrow)
        .build();
    header.set_title_widget(Some(&switcher));
    let layout = gtk::Box::new(gtk::Orientation::Vertical, 0);
    layout.add_css_class("band-shell");
    layout.append(&header);
    stack.set_vexpand(true);
    layout.append(&stack);

    let status_bar = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    status_bar.set_margin_start(20);
    status_bar.set_margin_end(20);
    status_bar.set_margin_top(8);
    status_bar.set_margin_bottom(8);
    let spinner = gtk::Spinner::new();
    spinner.set_visible(false);
    let status = text(tr!("Opening archive…", "Arşiv açılıyor…"));
    status.add_css_class("dim-label");
    status.set_hexpand(true);
    status_bar.append(&spinner);
    status_bar.append(&status);
    layout.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    layout.append(&status_bar);

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Huawei Band 10 Linux")
        .default_width(980)
        .default_height(720)
        .content(&layout)
        .build();

    let today_header = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let today_title_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
    today_title_box.set_hexpand(true);
    let title = text("HUAWEI Band 10");
    title.set_selectable(false);
    title.add_css_class("title-1");
    let today_status = text(tr!(
        "Waiting for a paired band…",
        "Eşleşmiş bileklik bekleniyor…"
    ));
    today_status.add_css_class("status-pill");
    today_status.set_halign(gtk::Align::Start);
    today_status.set_selectable(false);
    today_title_box.append(&title);
    today_title_box.append(&today_status);
    let today_sync_button = gtk::Button::new();
    today_sync_button.set_child(Some(
        &adw::ButtonContent::builder()
            .icon_name("view-refresh-symbolic")
            .label(tr!("Sync all", "Tümünü eşitle"))
            .build(),
    ));
    today_sync_button.add_css_class("suggested-action");
    today_sync_button.add_css_class("pill");
    today_sync_button.set_valign(gtk::Align::Center);
    today_sync_button.set_sensitive(false);
    today_header.append(&today_title_box);
    today_header.append(&today_sync_button);
    today.append(&today_header);

    let measurement = text("");
    measurement.set_visible(false);
    measurement.connect_label_notify(|label| label.set_visible(!label.text().is_empty()));
    today.append(&measurement);
    let today_content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    today_content.append(&text(tr!(
        "Opening local archive…",
        "Yerel arşiv açılıyor…"
    )));
    today.append(&today_content);

    let devices = gtk::Box::new(gtk::Orientation::Vertical, 12);
    let sync_button = gtk::Button::with_label(tr!("Sync all", "Tümünü eşitle"));
    sync_button.add_css_class("suggested-action");
    sync_button.set_halign(gtk::Align::Start);
    sync_button.set_sensitive(false);

    let health_header = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let health_title = design::heading(
        tr!("Health history", "Sağlık geçmişi"),
        "view-grid-symbolic",
        "pulse",
    );
    health_title.set_hexpand(true);
    let history = gtk::DropDown::from_strings(&[
        tr!("Today", "Bugün"),
        tr!("7 days", "7 gün"),
        tr!("30 days", "30 gün"),
        tr!("365 days", "365 gün"),
        tr!("All time", "Tüm geçmiş"),
    ]);
    history.set_selected(1);
    history.set_valign(gtk::Align::Center);
    health_header.append(&health_title);
    health_header.append(&history);
    health_page.append(&health_header);

    let health = gtk::Box::new(gtk::Orientation::Vertical, 12);
    health_page.append(&health);
    let workout_header = design::heading(
        tr!("Workouts", "Antrenmanlar"),
        "view-list-symbolic",
        "calories",
    );
    let range = gtk::DropDown::new(history.model(), None::<gtk::Expression>);
    history
        .bind_property("selected", &range, "selected")
        .bidirectional()
        .sync_create()
        .build();
    range.set_hexpand(true);
    range.set_halign(gtk::Align::End);
    workout_header.append(&range);
    workouts_page.append(&workout_header);
    let workouts = gtk::Box::new(gtk::Orientation::Vertical, 12);
    workouts_page.append(&workouts);

    let ui = Rc::new(Ui {
        bar: bar::Bar::default(),
        tray: tray::Desktop::default(),
        window,
        status,
        spinner,
        archive: RefCell::new(None),
        settings: RefCell::new(loaded_settings),
        busy: Cell::new(false),
        scan_button: gtk::Button::with_label(tr!("Scan", "Ara")),
        scan_busy: Cell::new(false),
        scan_retry: RefCell::new(None),
        auth_failure: Cell::new(None),
        device_busy: Rc::new(Cell::new(false)),
        sync_button,
        today_sync_button,
        phone: RefCell::new(None),
        waiting_phone: RefCell::new(None),
        phone_features: gtk::Box::new(gtk::Orientation::Vertical, 12),
        sync_target: RefCell::new(None),
        pending_sync: Cell::new(None),
        pending_weather_location: RefCell::new(None),
        waiting_for_bluetooth: Cell::new(false),
        devices,
        watchfaces: watch,
        stack,
        health,
        workouts,
        history,
        today_content,
        measurement,
        today_status,
        battery: dashboard::battery(None),
        find_phone_dialog: RefCell::new(None),
    });

    let settings_btn = gtk::Button::builder()
        .icon_name("emblem-system-symbolic")
        .tooltip_text(tr!("Settings", "Ayarlar"))
        .build();
    let weak = Rc::downgrade(&ui);
    settings_btn.connect_clicked(move |_| {
        if let Some(ui) = weak.upgrade() {
            show_settings(&ui);
        }
    });
    header.pack_end(&settings_btn);

    let sync_ui = Rc::downgrade(&ui);
    ui.sync_button.connect_clicked(move |_| {
        if let Some(ui) = sync_ui.upgrade() {
            request_sync(&ui, SyncRequest::All);
        }
    });
    let today_sync_ui = Rc::downgrade(&ui);
    ui.today_sync_button.connect_clicked(move |_| {
        if let Some(ui) = today_sync_ui.upgrade() {
            request_sync(&ui, SyncRequest::All);
        }
    });

    device.append(&design::heading(
        tr!("Band", "Bileklik"),
        "bluetooth-symbolic",
        "oxygen",
    ));
    let connection_group = band_group(&device, tr!("Connection and sync", "Bağlantı ve eşitleme"));
    iphone::append(&ui, &connection_group);
    let app_ui = Rc::downgrade(&ui);
    ui.scan_button.connect_clicked(move |_| {
        if let Some(ui) = app_ui.upgrade()
            && ui.setup_available()
        {
            scan(&ui);
        }
    });
    let connection = action_row(
        &connection_group,
        "Bluetooth",
        tr!("Waiting for the band…", "Bileklik bağlantısı bekleniyor…"),
        "bluetooth-symbolic",
        "oxygen",
        &ui.scan_button,
    );
    action_row(
        &connection_group,
        tr!("Health data", "Sağlık verileri"),
        tr!("Update the local archive", "Yerel arşivi güncelle"),
        "view-refresh-symbolic",
        "steps",
        &ui.sync_button,
    );
    let row = band_details(
        &connection_group,
        tr!("Sync one category", "Tek bir veri türünü eşitle"),
        tr!(
            "Activity, sleep, stress or workouts",
            "Aktivite, uyku, stres veya antrenmanlar"
        ),
        "view-list-symbolic",
        "sleep",
    );

    let categories = [
        (
            band::SyncKind::Activity,
            tr!("Activity · 24 hours", "Aktivite · 24 saat"),
        ),
        (
            band::SyncKind::Sleep,
            tr!("Basic sleep · 48 hours", "Temel uyku · 48 saat"),
        ),
        (
            band::SyncKind::TruSleep,
            tr!("TruSleep · 7 days", "TruSleep · 7 gün"),
        ),
        (
            band::SyncKind::Stress,
            tr!("Stress · 7 days", "Stres · 7 gün"),
        ),
        (
            band::SyncKind::Workouts,
            tr!("Workouts · 30 days", "Antrenmanlar · 30 gün"),
        ),
    ];
    let labels: Vec<_> = categories.iter().map(|(_, label)| *label).collect();
    let picker = gtk::DropDown::from_strings(&labels);
    row.set_orientation(gtk::Orientation::Horizontal);
    picker.set_hexpand(true);
    row.append(&picker);
    let weak = Rc::downgrade(&ui);
    button(&row, tr!("Sync selected", "Seçileni eşitle"), move || {
        let Some(ui) = weak.upgrade() else { return };
        if ui.sync_target.borrow().is_none() && ui.phone.borrow().is_none() {
            ui.status.set_text(tr!(
                "Select a paired band first.",
                "Önce eşleşmiş bir bileklik seç."
            ));
        } else if ui.device_busy.get() || ui.pending_sync.get().is_some() {
            ui.status.set_text(tr!(
                "Try again after the Bluetooth operation finishes.",
                "Bekleyen Bluetooth işlemi tamamlanınca tekrar dene."
            ));
        } else if let Some(&(kind, name)) = categories.get(picker.selected() as usize) {
            request_sync(&ui, SyncRequest::Health(kind, name));
        }
    });
    row.set_sensitive(false);
    device.append(&ui.devices);
    device.append(&ui.phone_features);

    let weak = Rc::downgrade(&ui);
    let auth_monitor = (!cfg!(test)).then(|| iphone::monitor_authentication(&ui));
    let mut retry_at = std::time::Instant::now() + Duration::from_secs(30);
    let mut day = Local::now().date_naive();
    let mut last_auto_sync = std::time::Instant::now();
    glib::timeout_add_local(Duration::from_secs(2), move || {
        let Some(ui) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        let _keep_subscription = &auth_monitor;
        ui.bar.tick(&ui);
        ui.scan_button.set_sensitive(ui.setup_available());
        row.set_sensitive(
            ui.phone.borrow().as_ref().map_or_else(
                || ui.sync_target.borrow().is_some(),
                |link| {
                    let state = link.state.lock().unwrap();
                    state.ready() && state.categories
                },
            ) && !ui.device_busy.get()
                && ui.pending_sync.get().is_none(),
        );
        if !ui.busy.get() && day != Local::now().date_naive() {
            day = Local::now().date_naive();
            refresh(&ui);
        }
        let active_busy = ui.busy.get() || ui.device_busy.get();
        ui.spinner.set_visible(active_busy);
        ui.spinner.set_spinning(active_busy);

        if let Some(start) = band::take_find_phone_event() {
            handle_find_phone(&ui, start);
        }

        if !ui.settings.borrow().forward_notifications {
            let _ = band::notifications::drain_pending();
        } else if !ui.device_busy.get() && has_band_link() {
            let pending_notifs = band::notifications::drain_pending();
            if !pending_notifs.is_empty() {
                forward_desktop_notifications(&ui, pending_notifs);
            }
        }

        let now = std::time::Instant::now();
        connection.set_visible(ui.phone.borrow().is_none());
        let (message, state) = if let Some(link) = ui.phone.borrow().as_ref() {
            let state = link.state.lock().unwrap();
            (iphone::status(&state), if state.ready() { 1 } else { 0 })
        } else if band::session_expired() {
            retry_at = now + Duration::from_secs(12);
            (
                tr!(
                    "Bluetooth connected · HiChain will reconnect on the next request",
                    "Bluetooth bağlı · HiChain oturumu sonraki işlemde yenilenecek"
                ),
                2,
            )
        } else if band::connected() {
            retry_at = now + Duration::from_secs(12);
            let interval_mins = ui.settings.borrow().auto_sync_minutes;
            if interval_mins > 0
                && now.duration_since(last_auto_sync)
                    >= Duration::from_secs(u64::from(interval_mins) * 60)
                && ui.sync_target.borrow().is_some()
                && !ui.busy.get()
                && !ui.device_busy.get()
                && ui.pending_sync.get().is_none()
            {
                last_auto_sync = now;
                request_sync(&ui, SyncRequest::All);
            }
            (
                tr!(
                    "Bluetooth connected · HiChain session active",
                    "Bluetooth bağlı · HiChain oturumu açık"
                ),
                1,
            )
        } else if ui.device_busy.get() {
            (tr!("Connecting to the band…", "Bilekliğe bağlanılıyor…"), 0)
        } else if ui.auth_failure.get().is_some() {
            (
                tr!(
                    "Bluetooth authentication failed · Automatic retries paused",
                    "Bluetooth doğrulaması başarısız · Otomatik denemeler durdu"
                ),
                2,
            )
        } else if ui.settings.borrow().pause_reconnect {
            (
                tr!(
                    "Automatic connection paused · Sync manually",
                    "Otomatik bağlantı durdu · Elle eşitle"
                ),
                0,
            )
        } else if ui.sync_target.borrow().is_some() {
            if now >= retry_at && !ui.busy.get() && ui.pending_sync.get().is_none() {
                retry_at = now + Duration::from_secs(45);
                request_sync(&ui, SyncRequest::All);
            }
            (
                tr!(
                    "Disconnected · Will retry",
                    "Bağlantı yok · Yeniden denenecek"
                ),
                2,
            )
        } else {
            (
                tr!(
                    "Waiting for a paired band…",
                    "Eşleşmiş bileklik bekleniyor…"
                ),
                0,
            )
        };
        connection.set_subtitle(message);
        update_status_pill(&ui.today_status, message, state);
        glib::ControlFlow::Continue
    });

    let archive_title = design::heading(
        tr!("Archive & backups", "Arşiv ve yedekler"),
        "folder-documents-symbolic",
        "stress",
    );
    tools.append(&archive_title);

    let add_archive_group = |title: &str, desc: &str, items: &[(&str, &str, &str, Action)]| {
        let group = adw::PreferencesGroup::builder()
            .title(title)
            .description(desc)
            .build();
        for &(row_title, row_sub, btn_label, action) in items {
            let (icon, tone) = match action {
                Action::Unlock => ("folder-open-symbolic", "stress"),
                Action::Import => ("document-open-symbolic", "steps"),
                Action::Restore | Action::RestoreLocal => ("edit-undo-symbolic", "sleep"),
                Action::Backup | Action::AutoBackup => ("system-lock-screen-symbolic", "oxygen"),
                Action::Csv | Action::Json => ("document-save-symbolic", "steps"),
            };
            let btn = gtk::Button::with_label(btn_label);
            let ui = ui.clone();
            btn.connect_clicked(move |_| run_action(&ui, action));
            action_row(&group, row_title, row_sub, icon, tone, &btn);
        }
        tools.append(&group);
    };

    add_archive_group(
        tr!("Local archive and import", "Yerel arşiv ve içe aktarma"),
        tr!(
            "All health data stays local in SQLite. Apple Health imports add only Huawei records.",
            "Tüm sağlık verileri yerelde SQLite içinde saklanır. Apple Sağlık içe aktarması yalnızca Huawei kayıtlarını alır."
        ),
        &[
            (
                tr!("Open archive", "Arşivi aç"),
                tr!(
                    "Reload the local health database",
                    "Yerel sağlık veritabanını yeniden aç"
                ),
                tr!("Open", "Aç"),
                Action::Unlock,
            ),
            (
                tr!("Import Apple Health XML", "Apple Sağlık XML içe aktar"),
                tr!(
                    "Select export.xml from an Apple Health export",
                    "Apple Sağlık dışa aktarımındaki export.xml dosyasını seç"
                ),
                tr!("Import", "İçe aktar"),
                Action::Import,
            ),
        ],
    );

    add_archive_group(
        tr!("Encrypted backups", "Şifreli yedekler"),
        tr!(
            "Move your health history safely between Linux machines with password-protected archives.",
            "Sağlık geçmişini parolayla şifrelenmiş yedeklerle Linux bilgisayarlar arasında güvenle taşı."
        ),
        &[
            (
                tr!("Create encrypted backup", "Şifreli yedek oluştur"),
                tr!(
                    "Save a password-encrypted copy of all records",
                    "Tüm kayıtların parolayla şifrelenmiş kopyasını kaydet"
                ),
                tr!("Create", "Oluştur"),
                Action::Backup,
            ),
            (
                tr!(
                    "Restore from encrypted backup",
                    "Şifreli yedekten geri yükle"
                ),
                tr!(
                    "Merge records from a portable encrypted backup",
                    "Taşınabilir şifreli yedekteki kayıtları birleştirerek al"
                ),
                tr!("Restore", "Geri yükle"),
                Action::Restore,
            ),
            (
                tr!(
                    "Restore history from local band backup",
                    "Yerel bileklik yedeğinden geçmişi getir"
                ),
                tr!(
                    "Import records from a Band-*.bandvault snapshot",
                    "Band-*.bandvault yerel yedeğinden kayıtları al"
                ),
                tr!("Restore", "Getir"),
                Action::RestoreLocal,
            ),
            (
                tr!("Automatic backup folder", "Otomatik yedek klasörü"),
                tr!(
                    "Keep up to one encrypted backup per day when data changes",
                    "Veri değiştiğinde günde bir kez otomatik şifreli yedek al"
                ),
                tr!("Choose folder", "Klasör seç"),
                Action::AutoBackup,
            ),
        ],
    );

    let ai_group = adw::PreferencesGroup::builder()
        .title(tr!("Export for AI", "Yapay zeka için dışa aktar"))
        .description(tr!(
            "Compact Markdown report with a ready-to-use prompt (< 1 MB) in the app language. Upload the file directly to ChatGPT, Claude, or Gemini.",
            "Uygulama dilinde hazır prompt içeren kompakt Markdown raporu (< 1 MB). Dosyayı doğrudan ChatGPT, Claude veya Gemini'ye yükleyebilirsin."
        ))
        .build();
    let ai_ranges: Vec<&str> = ai_export::AiRange::ALL
        .iter()
        .map(|r| r.label(crate::i18n::turkish()))
        .collect();
    let ai_range_picker = gtk::DropDown::from_strings(&ai_ranges);
    ai_range_picker.set_selected(2); // 30 days default
    let ai_range_row = adw::ActionRow::builder()
        .use_markup(false)
        .title(tr!("Date range", "Tarih aralığı"))
        .subtitle(tr!(
            "30 days is recommended for trend analysis; 1 day adds hourly detail",
            "Eğilim analizi için 30 gün önerilir; 1 gün saatlik dağılım ekler"
        ))
        .build();
    ai_range_row.add_prefix(&design::badge("x-office-calendar-symbolic", "sleep"));
    ai_range_picker.set_valign(gtk::Align::Center);
    ai_range_row.add_suffix(&ai_range_picker);
    ai_group.add(&ai_range_row);
    let ai_buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    ai_buttons.set_valign(gtk::Align::Center);
    let ai_copy_btn = gtk::Button::with_label(tr!("Copy", "Kopyala"));
    let ai_save_btn = gtk::Button::with_label(tr!("Save .md", ".md kaydet"));
    ai_save_btn.add_css_class("suggested-action");
    ai_buttons.append(&ai_copy_btn);
    ai_buttons.append(&ai_save_btn);
    {
        let ui = ui.clone();
        let picker = ai_range_picker.clone();
        ai_save_btn.connect_clicked(move |_| {
            let range = ai_export::AiRange::ALL
                .get(picker.selected() as usize)
                .copied()
                .unwrap_or(ai_export::AiRange::Days30);
            run_ai_save(&ui, range);
        });
    }
    {
        let ui = ui.clone();
        let picker = ai_range_picker.clone();
        let copy_btn = ai_copy_btn.clone();
        ai_copy_btn.connect_clicked(move |_| {
            let range = ai_export::AiRange::ALL
                .get(picker.selected() as usize)
                .copied()
                .unwrap_or(ai_export::AiRange::Days30);
            run_ai_copy(&ui, range, &copy_btn);
        });
    }
    let ai_action_row = adw::ActionRow::builder()
        .use_markup(false)
        .title(tr!("AI health report", "Yapay zeka sağlık raporu"))
        .subtitle(tr!(
            "Includes analysis prompt, daily metrics, sleep details and workouts (unencrypted)",
            "Analiz promptu, günlük metrikler, uyku detayları ve antrenmanları içerir (şifresiz)"
        ))
        .build();
    ai_action_row.add_prefix(&design::badge("document-send-symbolic", "steps"));
    ai_action_row.add_suffix(&ai_buttons);
    ai_group.add(&ai_action_row);
    tools.append(&ai_group);

    add_archive_group(
        tr!("Export data", "Verileri dışa aktar"),
        tr!(
            "Export your local health archive for spreadsheets or custom tools.",
            "Yerel sağlık arşivini tablolar veya kendi araçların için dışa aktar."
        ),
        &[
            (
                tr!("Export CSV", "CSV dışa aktar"),
                tr!("Spreadsheet-friendly table", "E-tablo uyumlu tablo biçimi"),
                tr!("Export CSV", "CSV"),
                Action::Csv,
            ),
            (
                tr!("Export JSON", "JSON dışa aktar"),
                tr!(
                    "Structured machine-readable file",
                    "Yapılandırılmış JSON dosyası"
                ),
                tr!("Export JSON", "JSON"),
                Action::Json,
            ),
        ],
    );

    iphone::route_cleanup(&ui, &tools);
    let change_ui = Rc::downgrade(&ui);
    ui.history.connect_selected_notify(move |_| {
        if let Some(ui) = change_ui.upgrade() {
            refresh(&ui);
        }
    });
    if !cfg!(test) {
        unlock(&ui);
        scan(&ui);
    }
    ui
}

fn threaded<T, F, G>(ui: &Rc<Ui>, job: F, on_success: G)
where
    T: Send + 'static,
    F: FnOnce() -> Result<T> + Send + 'static,
    G: FnOnce(&Rc<Ui>, T) + 'static,
{
    if ui.busy.replace(true) {
        ui.status.set_text(tr!(
            "An archive operation is in progress.",
            "Arşiv işlemi sürüyor."
        ));
        return;
    }
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        let result = gio::spawn_blocking(job).await;
        ui.busy.set(false);
        match result {
            Ok(Ok(value)) => on_success(&ui, value),
            Ok(Err(error)) => ui.status.set_text(&format!("{error}")),
            Err(_) => ui.status.set_text(tr!(
                "Archive operation stopped.",
                "Arşiv işlemi sonlandırıldı."
            )),
        }
        start_pending_sync(&ui);
    });
}

fn archive_path() -> Result<PathBuf> {
    let folder = glib::user_data_dir().join("huawei-band-linux");
    std::fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(&folder)?;
    Ok(folder.join("health.sqlite"))
}

fn unlock(ui: &Rc<Ui>) {
    if ui.archive.borrow().is_some() {
        return;
    }
    threaded(
        ui,
        || {
            let path = archive_path()?;
            let legacy = path.with_file_name("archive.sqlite");
            if !path.try_exists()? && legacy.try_exists()? {
                if let Some(key) = secrets::lookup("archive").ok().flatten()
                    && archive::migrate_local(&legacy, &path, &key).is_ok()
                {
                    return Ok((path, None));
                }
                return Ok((path, Some(legacy)));
            }
            Ok((path, None))
        },
        |ui, (path, legacy)| {
            if let Some(legacy) = legacy {
                ask_password(
                    ui,
                    tr!("Legacy archive password", "Eski arşivin parolası"),
                    move |ui, key| {
                        open_archive(ui, path, Some((legacy, key)));
                    },
                );
            } else {
                open_archive(ui, path, None);
            }
        },
    );
}

fn open_archive(ui: &Rc<Ui>, path: PathBuf, migration: Option<(PathBuf, Key)>) {
    threaded(
        ui,
        move || {
            if let Some((legacy, key)) = migration {
                archive::migrate_local(&legacy, &path, &key)?;
            }
            let db = archive::open(&path)?;
            let message = match auto_backup(&db) {
                Ok(true) => tr!(
                    "Local archive opened and encrypted backup created.",
                    "Yerel arşiv açıldı ve şifreli yedek alındı."
                )
                .to_owned(),
                Ok(false) => tr!("Local archive open.", "Yerel arşiv açık.").to_owned(),
                Err(err) => tr_format!(
                    "Archive open. Automatic backup failed. {err}",
                    "Arşiv açık. Otomatik yedek alınamadı. {err}"
                ),
            };
            let waiting = crate::companion::Session::restore(path.clone()).unwrap_or_default();
            Ok((Archive { path }, message, waiting))
        },
        |ui, (archive, message, waiting)| {
            ui.waiting_phone.replace(waiting);
            ui.archive.replace(Some(archive));
            ui.status.set_text(&message);
            refresh(ui);
        },
    );
}

fn auto_backup(db: &rusqlite::Connection) -> Result<bool> {
    if archive::preference(db, "backup_folder")?.is_none() {
        return Ok(false);
    }
    let key = secrets::lookup("backup")?.context(tr!(
        "Backup password not found in the keyring.",
        "Yedek parolası anahtarlıkta bulunamadı."
    ))?;
    archive::automatic_backup(db, &key)
}

fn ask_password(ui: &Rc<Ui>, title: &str, apply: impl FnOnce(&Rc<Ui>, Key) + 'static) {
    let parent = ui.window.clone();
    let dialog = adw::AlertDialog::new(Some(title), None);
    let entry = gtk::PasswordEntry::builder().show_peek_icon(true).build();
    dialog.set_extra_child(Some(&entry));
    dialog.add_responses(&[
        ("cancel", tr!("Cancel", "Vazgeç")),
        ("ok", tr!("Continue", "Devam")),
    ]);
    dialog.set_default_response(Some("ok"));
    dialog.set_close_response("cancel");
    let ui = ui.clone();
    let apply = RefCell::new(Some(apply));
    dialog.connect_response(None, move |_, response| {
        let password = Key::new(entry.text().to_string());
        entry.set_text("");
        if response == "ok"
            && let Some(apply) = apply.borrow_mut().take()
        {
            apply(&ui, password);
        }
    });
    dialog.present(Some(&parent));
}

fn format_ai_size(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    }
}

fn run_ai_save(ui: &Rc<Ui>, range: ai_export::AiRange) {
    let Some(current) = ui.archive.borrow().clone() else {
        ui.status
            .set_text(tr!("Open the archive first.", "Önce arşivi aç."));
        return;
    };
    let dialog = gtk::FileDialog::new();
    dialog.set_initial_name(Some(&range.filename()));
    let parent = ui.window.clone();
    let ui = ui.clone();
    dialog.save(Some(&parent), gio::Cancellable::NONE, move |result| {
        let Ok(file) = result else { return };
        let Some(path) = file.path() else {
            ui.status.set_text(tr!(
                "Choose a local file or folder.",
                "Yerel bir dosya veya klasör seç."
            ));
            return;
        };
        threaded(
            &ui,
            move || {
                let db = archive::open(&current.path)?;
                ai_export::export_to_path(&db, &path, range)
            },
            move |ui, report| {
                let size = format_ai_size(report.bytes);
                ui.status.set_text(&tr_format!(
                    "AI report saved ({size}, {} days).",
                    "Yapay zeka raporu kaydedildi ({size}, {} gün).",
                    report.days
                ));
            },
        );
    });
}

fn run_ai_copy(ui: &Rc<Ui>, range: ai_export::AiRange, source_widget: &gtk::Button) {
    let Some(current) = ui.archive.borrow().clone() else {
        ui.status
            .set_text(tr!("Open the archive first.", "Önce arşivi aç."));
        return;
    };
    let widget = source_widget.clone();
    threaded(
        ui,
        move || {
            let db = archive::open(&current.path)?;
            ai_export::generate_from_db(&db, range)
        },
        move |ui, report| {
            widget.clipboard().set_text(&report.markdown);
            let size = format_ai_size(report.bytes);
            ui.status.set_text(&tr_format!(
                "AI report copied to clipboard ({size}, {} days).",
                "Yapay zeka raporu panoya kopyalandı ({size}, {} gün).",
                report.days
            ));
        },
    );
}

#[derive(Clone, Copy)]
enum Action {
    Unlock,
    Import,
    Backup,
    Restore,
    RestoreLocal,
    AutoBackup,
    Csv,
    Json,
}

fn run_action(ui: &Rc<Ui>, action: Action) {
    if matches!(action, Action::Unlock) {
        unlock(ui);
        return;
    }
    let Some(current) = ui.archive.borrow().clone() else {
        ui.status
            .set_text(tr!("Open the archive first.", "Önce arşivi aç."));
        return;
    };
    let dialog = gtk::FileDialog::new();
    if matches!(action, Action::RestoreLocal) {
        dialog.set_initial_folder(Some(&gio::File::for_path(
            glib::user_data_dir().join("huawei-band-linux"),
        )));
    }
    let parent = ui.window.clone();
    let ui = ui.clone();
    let chosen = move |result: Result<gio::File, glib::Error>| {
        let Ok(file) = result else { return };
        let Some(path) = file.path() else {
            ui.status.set_text(tr!(
                "Choose a local file or folder.",
                "Yerel bir dosya veya klasör seç."
            ));
            return;
        };
        let needs_password = matches!(
            action,
            Action::Backup | Action::Restore | Action::AutoBackup
        );
        if needs_password {
            ask_password(
                &ui,
                tr!("Backup password", "Yedek parolası"),
                move |ui, key| archive_action(ui, action, current, path, Some(key)),
            );
        } else {
            archive_action(&ui, action, current, path, None);
        }
    };
    match action {
        Action::Backup | Action::Csv | Action::Json => {
            dialog.set_initial_name(Some(match action {
                Action::Backup => "band10.bandvault",
                Action::Csv => "band10.csv",
                _ => "band10.json",
            }));
            dialog.save(Some(&parent), gio::Cancellable::NONE, chosen);
        }
        Action::AutoBackup => dialog.select_folder(Some(&parent), gio::Cancellable::NONE, chosen),
        _ => dialog.open(Some(&parent), gio::Cancellable::NONE, chosen),
    }
}

fn archive_action(ui: &Rc<Ui>, action: Action, current: Archive, path: PathBuf, key: Option<Key>) {
    threaded(
        ui,
        move || {
            let mut db = archive::open(&current.path)?;
            let key = if matches!(action, Action::RestoreLocal) {
                Some(recovery::local_key(false)?)
            } else {
                key
            };
            let password = key.as_deref().map(String::as_str);
            let msg = match action {
                Action::Import => tr_format!(
                    "Imported {} new Huawei records.",
                    "{} yeni Huawei kaydı aktarıldı.",
                    archive::apple_xml(&mut db, &path)?
                ),
                Action::Restore | Action::RestoreLocal => tr_format!(
                    "Restored {} new records.",
                    "{} yeni kayıt geri yüklendi.",
                    archive::restore(
                        &mut db,
                        &path,
                        password
                            .context(tr!("Backup password missing.", "Yedek parolası eksik."))?
                    )?
                ),
                Action::Backup => {
                    archive::backup(
                        &db,
                        &path,
                        password
                            .context(tr!("Backup password missing.", "Yedek parolası eksik."))?,
                    )?;
                    tr!(
                        "Encrypted backup verified and saved.",
                        "Şifreli yedek doğrulandı ve kaydedildi."
                    )
                    .to_owned()
                }
                Action::AutoBackup => {
                    let password = password
                        .context(tr!("Backup password missing.", "Yedek parolası eksik."))?;
                    ensure!(
                        password.chars().count() >= 12,
                        tr!(
                            "Use at least 12 characters for the backup password.",
                            "Yedek parolası en az 12 karakter olmalı."
                        )
                    );
                    ensure!(
                        path.is_dir(),
                        tr!("Backup folder not found.", "Yedek klasörü bulunamadı.")
                    );
                    let folder = path.to_str().context(tr!(
                        "The backup path must be valid UTF-8.",
                        "Yedek yolu UTF-8 olmalı."
                    ))?;
                    secrets::store("backup", password)?;
                    archive::set_preference(&db, "backup_folder", folder)?;
                    archive::set_preference(&db, "last_backup_day", "")?;
                    archive::set_preference(&db, "last_backup_count", "")?;
                    tr!(
                        "Automatic backups configured.",
                        "Otomatik yedekleme ayarlandı."
                    )
                    .to_owned()
                }
                Action::Csv | Action::Json => {
                    archive::export(&db, &path, matches!(action, Action::Json))?;
                    tr!(
                        "Unencrypted export saved.",
                        "Dışa aktarılan dosya şifresiz olarak kaydedildi."
                    )
                    .to_owned()
                }
                Action::Unlock => unreachable!(),
            };
            Ok(
                if matches!(
                    action,
                    Action::Import | Action::Restore | Action::RestoreLocal | Action::AutoBackup
                ) {
                    match auto_backup(&db) {
                        Ok(true) => tr_format!(
                            "{msg} Automatic backup verified.",
                            "{msg} Otomatik yedek doğrulandı."
                        ),
                        Ok(false) => msg,
                        Err(err) => tr_format!(
                            "{msg} Automatic backup failed. {err}",
                            "{msg} Otomatik yedek alınamadı. {err}"
                        ),
                    }
                } else {
                    msg
                },
            )
        },
        |ui, msg| {
            ui.status.set_text(&msg);
            refresh(ui);
        },
    );
}

fn scan(ui: &Rc<Ui>) {
    if ui.phone.borrow().is_some() {
        return;
    }
    if ui.device_busy.get() {
        ui.status.set_text(tr!(
            "A Bluetooth operation is in progress.",
            "Bluetooth işlemi sürüyor."
        ));
        return;
    }
    if ui.scan_busy.replace(true) {
        return;
    }
    ui.scan_button.set_sensitive(false);
    if let Some(retry) = ui.scan_retry.take() {
        retry.remove();
    }
    ui.bar.reset_target();
    dashboard::update_battery(&ui.battery, None);
    ui.sync_target.replace(None);
    clear(&ui.watchfaces);
    ui.watchfaces.append(&design::heading(
        tr!("Watch faces", "Kadranlar"),
        "preferences-desktop-wallpaper-symbolic",
        "sleep",
    ));
    watchface::add_store(ui, None);
    ui.watchfaces.append(&design::empty_state(
        ui,
        tr!(
            "Installed watch faces will appear here after syncing.",
            "Bileklik eşitlenince yüklü kadranlar burada görünecek."
        ),
    ));
    ui.set_sync_sensitive(false);
    ui.pending_sync.set(None);
    clear(&ui.devices);
    ui.devices
        .append(&text(tr!("Searching for Band 10…", "Band 10 aranıyor…")));
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        let found = gio::spawn_blocking(|| {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?
                .block_on(band::discover())
        })
        .await;
        ui.scan_busy.set(false);
        clear(&ui.devices);
        match found {
            Ok(Ok(found)) if found.is_empty() => {
                ui.devices.append(&text(tr!(
                    "Band 10 not found. It may be hidden while connected to your phone.",
                    "Band 10 bulunamadı. Telefonla bağlıyken bileklik görünmeyebilir."
                )));
                retry_scan(&ui);
            }
            Ok(Ok(found)) => {
                let mut targets = Vec::new();
                for band in found {
                    let row = gtk::Box::new(gtk::Orientation::Vertical, 16);
                    let group = band_group(&row, tr!("Device", "Cihaz"));
                    let result = text("");
                    let connect =
                        gtk::Button::with_label(tr!("Pair via HiChain", "HiChain ile eşleştir"));
                    let device_row = action_row(
                        &group,
                        &band.name,
                        if band.paired {
                            tr!("Paired in Linux", "Linux ile eşleşti")
                        } else {
                            tr!(
                                "Pair in Linux Bluetooth settings first",
                                "Önce Linux Bluetooth ayarlarından eşleştir"
                            )
                        },
                        "preferences-system-devices-symbolic",
                        "oxygen",
                        &connect,
                    );
                    result
                        .bind_property("label", &device_row, "subtitle")
                        .build();
                    if band.paired {
                        ui.scan_button
                            .bind_property("sensitive", &connect, "sensitive")
                            .sync_create()
                            .build();
                        let features_box = gtk::Box::new(gtk::Orientation::Vertical, 16);
                        targets.push(BandSync {
                            supports_notifications: Rc::default(),
                            band: band.clone(),
                            result: result.clone(),
                            features: features_box.clone(),
                        });
                        let pair_ui = Rc::downgrade(&ui);
                        let (band, result) = (band.clone(), result.clone());
                        connect.connect_clicked(move |_| {
                            let Some(ui) = pair_ui.upgrade() else {
                                return;
                            };
                            if !ui.setup_available() {
                                return;
                            }
                            recovery::prompt_activate(ui, band.clone(), result.clone());
                        });
                        row.append(&features_box);
                    } else {
                        connect.set_sensitive(false);
                        connect.set_tooltip_text(Some(tr!(
                            "Pair the band in Linux Bluetooth settings first, then scan again.",
                            "Önce bilekliği Linux Bluetooth ayarlarından eşleştir, sonra tekrar ara."
                        )));
                    }
                    ui.devices.append(&row);
                }
                match targets.as_slice() {
                    [] => {}
                    [target] => select_sync_target(&ui, target.clone()),
                    _ => {
                        let names: Vec<_> = targets
                            .iter()
                            .map(|target| target.band.name.as_str())
                            .collect();
                        let device_picker = gtk::DropDown::from_strings(&names);
                        device_picker.set_selected(gtk::INVALID_LIST_POSITION);
                        let picker_ui = Rc::downgrade(&ui);
                        device_picker.connect_selected_notify(move |picker| {
                            if let Some(ui) = picker_ui.upgrade()
                                && let Some(target) = targets.get(picker.selected() as usize)
                            {
                                select_sync_target(&ui, target.clone());
                            }
                        });
                        ui.devices.prepend(&device_picker);
                        ui.devices.prepend(&text(tr!(
                            "Select the band to sync.",
                            "Eşitlenecek bilekliği seç."
                        )));
                    }
                }
            }
            Ok(Err(err)) => {
                ui.devices.append(&text(&err.to_string()));
                retry_scan(&ui);
            }
            Err(_) => ui.devices.append(&text(tr!(
                "Bluetooth scan stopped.",
                "Bluetooth taraması sonlandırıldı."
            ))),
        }
    });
}

fn retry_scan(ui: &Rc<Ui>) {
    let weak = Rc::downgrade(ui);
    let retry = glib::timeout_add_local_once(Duration::from_secs(30), move || {
        if let Some(ui) = weak.upgrade() {
            ui.scan_retry.take();
            if ui.window.is_visible() {
                scan(&ui);
            }
        }
    });
    ui.scan_retry.replace(Some(retry));
}

fn load_device_features(ui: &Rc<Ui>, target: BandSync) {
    if ui.device_busy.replace(true) {
        return;
    }
    target.result.set_text(tr!(
        "Reading alarms and watch faces…",
        "Alarmlar ve kadranlar okunuyor…"
    ));
    let band = target.band.clone();
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        let response = gio::spawn_blocking(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            runtime.block_on(band::read_device_features(band))
        })
        .await;
        ui.device_busy.set(false);
        let message = match response {
            Ok(Ok(features)) => {
                let message = tr_format!(
                    "Found {} alarms and {} watch faces.",
                    "{} alarm · {} kadran okundu.",
                    features.alarms.len(),
                    features.watchfaces.len()
                );
                if ui
                    .sync_target
                    .borrow()
                    .as_ref()
                    .is_some_and(|selected| selected.band.address == target.band.address)
                {
                    render_device_features(&ui, &target, features);
                }
                message
            }
            Ok(Err(err)) => tr_format!(
                "Could not read band information. {err:#}",
                "Bileklik bilgileri okunamadı. {err:#}"
            ),
            Err(_) => tr!(
                "Bluetooth operation stopped.",
                "Bluetooth işlemi sonlandırıldı."
            )
            .into(),
        };
        target.result.set_text(&message);
        ui.status.set_text(&message);
        start_pending_sync(&ui);
    });
}

fn alarm_days() -> [(&'static str, &'static str); 7] {
    [
        (tr!("Monday", "Pazartesi"), tr!("Mon", "Pzt")),
        (tr!("Tuesday", "Salı"), tr!("Tue", "Sal")),
        (tr!("Wednesday", "Çarşamba"), tr!("Wed", "Çar")),
        (tr!("Thursday", "Perşembe"), tr!("Thu", "Per")),
        (tr!("Friday", "Cuma"), tr!("Fri", "Cum")),
        (tr!("Saturday", "Cumartesi"), tr!("Sat", "Cmt")),
        (tr!("Sunday", "Pazar"), tr!("Sun", "Paz")),
    ]
}

fn alarm_repeat_label(repeat: u8) -> String {
    match repeat & 0x7f {
        0 => tr!("Once", "Bir kez").into(),
        0x7f => tr!("Every day", "Her gün").into(),
        0x1f => tr!("Weekdays", "Hafta içi").into(),
        0x60 => tr!("Weekends", "Hafta sonu").into(),
        days => alarm_days()
            .iter()
            .enumerate()
            .filter_map(|(index, (_, short))| (days & (1 << index) != 0).then_some(*short))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

struct AlarmPanel {
    band: band::Band,
    result: gtk::Label,
    waiting: Rc<Cell<bool>>,
    list: glib::WeakRef<gtk::Box>,
}

impl AlarmPanel {
    fn render(self: &Rc<Self>, alarms: Vec<band::Alarm>) {
        let Some(list) = self.list.upgrade() else {
            return;
        };
        clear(&list);
        if alarms.is_empty() {
            list.append(&text(tr!(
                "No alarms on this band.",
                "Bileklikte kayıtlı alarm yok."
            )));
        }
        let alarms = Rc::new(alarms);
        for alarm in alarms.iter() {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            let schedule = gtk::Box::new(gtk::Orientation::Vertical, 2);
            schedule.set_hexpand(true);
            schedule.append(&text(&format!(
                "{:02}:{:02} · {}",
                alarm.hour, alarm.minute, alarm.name
            )));
            let repeat = text(&alarm_repeat_label(alarm.repeat));
            repeat.add_css_class("dim-label");
            schedule.append(&repeat);
            row.append(&schedule);
            let edit_panel = self.clone();
            let edit_alarms = alarms.clone();
            let original = alarm.clone();
            button(&row, tr!("Edit", "Düzenle"), move || {
                edit_panel.edit(edit_alarms.clone(), Some(original.clone()));
            });
            let switch = gtk::Switch::builder()
                .active(alarm.enabled)
                .valign(gtk::Align::Center)
                .build();
            switch.set_tooltip_text(Some(tr!("Turn alarm on or off", "Alarmı aç veya kapat")));
            let switch_panel = self.clone();
            let switch_alarms = alarms.clone();
            let original = alarm.clone();
            switch.connect_state_set(move |switch, enabled| {
                if enabled == switch.state() {
                    return glib::Propagation::Stop;
                }
                if !switch_panel.waiting.get() {
                    let mut updated = original.clone();
                    updated.enabled = enabled;
                    switch_panel.save(
                        switch_alarms.clone(),
                        band::AlarmChange {
                            original: Some(original.clone()),
                            updated: Some(updated),
                        },
                    );
                } else {
                    switch.set_active(switch.state());
                }
                glib::Propagation::Stop
            });
            row.append(&switch);
            list.append(&row);
        }
        if alarms.len() < band::MAX_EVENT_ALARMS {
            let panel = self.clone();
            button(&list, tr!("Add alarm", "Alarm ekle"), move || {
                panel.edit(alarms.clone(), None)
            });
        }
    }

    fn edit(self: &Rc<Self>, alarms: Rc<Vec<band::Alarm>>, original: Option<band::Alarm>) {
        if self.waiting.get() {
            return;
        }
        let Some(parent) = self.list.upgrade() else {
            return;
        };
        let heading = if original.is_some() {
            tr!("Edit alarm", "Alarmı düzenle")
        } else {
            tr!("Add alarm", "Alarm ekle")
        };
        let dialog = adw::AlertDialog::new(Some(heading), None);
        let form = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let draft = original.clone().unwrap_or_else(|| band::Alarm {
            index: 0,
            enabled: true,
            hour: 8,
            minute: 0,
            repeat: 0,
            name: "Alarm".into(),
        });
        let name = gtk::Entry::builder()
            .text(&draft.name)
            .placeholder_text(tr!("Alarm name", "Alarm adı"))
            .build();
        form.append(&name);
        let time = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let hour = gtk::SpinButton::with_range(0.0, 23.0, 1.0);
        hour.set_value(f64::from(draft.hour));
        let minute = gtk::SpinButton::with_range(0.0, 59.0, 1.0);
        minute.set_value(f64::from(draft.minute));
        time.append(&text(tr!("Hour", "Saat")));
        time.append(&hour);
        time.append(&text(tr!("Minute", "Dakika")));
        time.append(&minute);
        form.append(&time);

        form.append(&text(tr!("Repeat on", "Tekrar günleri")));
        let grid = gtk::Grid::builder()
            .column_spacing(12)
            .row_spacing(4)
            .build();
        let days: Vec<_> = alarm_days()
            .iter()
            .enumerate()
            .map(|(index, (label, _))| {
                let day = gtk::CheckButton::with_label(label);
                day.set_active(draft.repeat & (1 << index) != 0);
                grid.attach(&day, (index % 2) as i32, (index / 2) as i32, 1, 1);
                day
            })
            .collect();
        form.append(&grid);
        let hint = text(tr!(
            "Leave all days unselected for a one-time alarm.",
            "Gün seçilmezse alarm bir kez çalar."
        ));
        hint.add_css_class("dim-label");
        form.append(&hint);

        dialog.set_extra_child(Some(&form));
        dialog.add_responses(&[
            ("cancel", tr!("Cancel", "Vazgeç")),
            ("save", tr!("Save", "Kaydet")),
        ]);
        if original.is_some() {
            dialog.add_response("delete", tr!("Delete alarm", "Alarmı sil"));
            dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
        }
        dialog.set_close_response("cancel");
        dialog.set_default_response(Some("save"));
        dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
        let name_error = text(tr!(
            "Alarm names cannot exceed 24 bytes.",
            "Alarm adı en fazla 24 bayt olabilir."
        ));
        name_error.add_css_class("error");
        let valid_name =
            |entry: &gtk::Entry| entry.text().trim().len() <= band::MAX_ALARM_NAME_BYTES;
        name_error.set_visible(!valid_name(&name));
        form.append(&name_error);
        dialog.set_response_enabled("save", valid_name(&name));
        let weak_dialog = dialog.downgrade();
        name.connect_changed(move |entry| {
            if let Some(dialog) = weak_dialog.upgrade() {
                let valid = valid_name(entry);
                name_error.set_visible(!valid);
                dialog.set_response_enabled("save", valid);
            }
        });

        let panel = self.clone();
        if let Some(alarm) = original.clone() {
            let remove = panel.clone();
            let previous = alarms.clone();
            dialog.connect_response(Some("delete"), move |_, _| {
                remove.save(
                    previous.clone(),
                    band::AlarmChange {
                        original: Some(alarm.clone()),
                        updated: None,
                    },
                );
            });
        }
        dialog.connect_response(Some("save"), move |_, _| {
            hour.update();
            minute.update();
            let repeat = days
                .iter()
                .enumerate()
                .fold(draft.repeat & !0x7f, |mask, (index, day)| {
                    mask | (u8::from(day.is_active()) << index)
                });
            let name = name.text();
            let name = name.trim();
            let updated = band::Alarm {
                hour: hour.value_as_int() as u8,
                minute: minute.value_as_int() as u8,
                name: if name.is_empty() {
                    "Alarm".into()
                } else {
                    name.into()
                },
                repeat,
                ..draft.clone()
            };
            panel.save(
                alarms.clone(),
                band::AlarmChange {
                    original: original.clone(),
                    updated: Some(updated),
                },
            );
        });
        dialog.present(Some(&parent));
    }

    fn save(self: &Rc<Self>, previous: Rc<Vec<band::Alarm>>, change: band::AlarmChange) {
        let Some(list) = self.list.upgrade() else {
            return;
        };
        if self.waiting.replace(true) {
            return;
        }
        list.set_sensitive(false);
        self.result.set_text(tr!(
            "Saving alarm to the band…",
            "Alarm bilekliğe kaydediliyor…"
        ));
        let panel = self.clone();
        let band = self.band.clone();
        glib::spawn_future_local(async move {
            let response = gio::spawn_blocking(move || {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()?;
                runtime.block_on(band::change_alarm(band, change))
            })
            .await;
            panel.waiting.set(false);
            list.set_sensitive(true);
            match response {
                Ok(Ok(update)) => {
                    panel.render(update.alarms);
                    panel.result.set_text(if update.confirmed {
                        tr!("Alarm updated on the band.", "Alarm bileklikte güncellendi.")
                    } else {
                        tr!("Latest alarms retrieved. The change has not been confirmed yet.", "Bileklikten son alarm listesi alındı. İstenen değişiklik henüz doğrulanamadı.")
                    });
                }
                Ok(Err(err)) => {
                    panel.render(previous.as_ref().clone());
                    panel.result.set_text(&tr_format!(
                        "Could not verify the alarm change. {err:#}",
                        "Alarm değişikliği doğrulanamadı. {err:#}"
                    ));
                }
                Err(_) => {
                    panel.render(previous.as_ref().clone());
                    panel.result.set_text(tr!(
                        "Bluetooth operation stopped.",
                        "Bluetooth işlemi sonlandırıldı."
                    ));
                }
            }
        });
    }
}

fn render_device_features(ui: &Rc<Ui>, target: &BandSync, features: band::DeviceFeatures) {
    let (band, result, waiting, container) = (
        &target.band,
        &target.result,
        &ui.device_busy,
        &target.features,
    );
    clear(container);

    let quick = band_group(container, tr!("Quick actions", "Hızlı işlemler"));
    if features.measurement_support.find_device {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.set_valign(gtk::Align::Center);
        let status = text("");
        let active = Rc::new(RefCell::new(None::<Arc<AtomicBool>>));
        for (label, start) in [(tr!("Find", "Bul"), true), (tr!("Stop", "Durdur"), false)] {
            let (band, waiting, status) = (band.clone(), waiting.clone(), status.clone());
            let active = active.clone();
            button(&row, label, move || {
                if !start && let Some(stop) = active.borrow().as_ref() {
                    stop.store(true, Ordering::Relaxed);
                    status.set_text(tr!("Stopping alert…", "Uyarı kapatılıyor…"));
                    return;
                }
                if waiting.replace(true) {
                    status.set_text(tr!(
                        "A Bluetooth operation is in progress.",
                        "Bluetooth işlemi sürüyor."
                    ));
                    return;
                }
                let active = active.clone();
                let stop = Arc::new(AtomicBool::new(!start));
                active.replace(Some(stop.clone()));
                let current = Arc::downgrade(&stop);
                let notice = status.downgrade();
                glib::timeout_add_local_once(Duration::from_secs(6), move || {
                    if current.upgrade().is_some()
                        && let Some(notice) = notice.upgrade()
                    {
                        notice.set_text(tr!(
                            "Waiting for stop confirmation. If disconnected, stop the alert on the band.",
                            "Durdurma onayı bekleniyor. Bağlantı koptuysa uyarıyı bileklikten kapat."
                        ));
                    }
                });
                status.set_text(if start {
                    tr!("Locating band…", "Bileklik aranıyor…")
                } else {
                    tr!("Stopping alert…", "Uyarı kapatılıyor…")
                });
                let (band, waiting, status) = (band.clone(), waiting.clone(), status.clone());
                glib::spawn_future_local(async move {
                    let response = gio::spawn_blocking(move || {
                        tokio::runtime::Builder::new_current_thread()
                            .enable_all()
                            .build()?
                            .block_on(band::find_device(band, stop))
                    })
                    .await;
                    active.take();
                    waiting.set(false);
                    match response {
                        Ok(Ok(())) => {
                            status.set_text(tr!("Find alert stopped.", "Bulma uyarısı kapatıldı."))
                        }
                        Ok(Err(err)) => status.set_text(&format!("{err:#}")),
                        Err(_) => status.set_text(tr!(
                            "Bluetooth operation stopped.",
                            "Bluetooth işlemi sonlandırıldı."
                        )),
                    }
                });
            });
        }
        let find = adw::ActionRow::builder()
            .title(tr!("Find my band", "Bilekliği bul"))
            .subtitle(tr!("Play an alert for 5 seconds", "5 saniyelik uyarı çal"))
            .use_markup(false)
            .build();
        find.add_prefix(&design::badge("find-location-symbolic", "stress"));
        find.add_suffix(&row);
        quick.add(&find);
        status.bind_property("label", &find, "subtitle").build();
    }
    let view = ui.stack.downgrade();
    let faces = gtk::Button::with_label(tr!("Show", "Göster"));
    faces.connect_clicked(move |_| {
        if let Some(view) = view.upgrade() {
            view.set_visible_child_name("faces");
        }
    });
    action_row(
        &quick,
        tr!("Watch faces", "Kadranlar"),
        tr!("Manage installed watch faces", "Yüklü kadranları yönet"),
        "preferences-desktop-wallpaper-symbolic",
        "sleep",
        &faces,
    );

    ui.bar.calibration.set(
        features
            .live_heart_rate
            .then_some(features.measurement_support.auto_stress),
    );

    if features.measurement_support.weather {
        let (header, weather_card) = band_expander(
            &quick,
            tr!("Weather", "Hava durumu"),
            tr!(
                "Choose a city or refresh the forecast",
                "Şehir seç veya tahmini yenile"
            ),
            "weather-clear-symbolic",
            "stress",
        );
        render_weather(ui, &header, &weather_card);
    }
    let alarm_card = band_details(
        &quick,
        tr!("Alarms", "Alarmlar"),
        tr!(
            "Add, edit or disable alarms",
            "Alarm ekle, düzenle veya kapat"
        ),
        "alarm-symbolic",
        "sleep",
    );
    let alarm_list = gtk::Box::new(gtk::Orientation::Vertical, 8);
    alarm_card.append(&alarm_list);
    let alarm_status = text("");
    alarm_card.append(&alarm_status);
    Rc::new(AlarmPanel {
        band: band.clone(),
        result: alarm_status,
        waiting: waiting.clone(),
        list: alarm_list.downgrade(),
    })
    .render(features.alarms);

    render_watchfaces(
        ui,
        target,
        features.watchface_resolution,
        features.watchfaces,
        features.watchface_file_type,
    );

    let support = &features.measurement_support;
    // The first supported detail row reveals this group.
    let settings = band_group(container, tr!("Band settings", "Bileklik ayarları"));
    settings.set_visible(false);
    render_measurement_settings(band, waiting, &settings, support);
    if support.date_format || support.wear_location || support.language {
        let inner = band_details(
            &settings,
            tr!("Display and language", "Ekran ve dil"),
            tr!(
                "Wrist, date, time and units",
                "Takıldığı bilek, tarih, saat ve birimler"
            ),
            "preferences-desktop-display-symbolic",
            "oxygen",
        );
        render_display_settings(band, waiting, &inner, support);
        if support.language {
            render_language_setting(band, waiting, &inner);
        }
    }
    if support.user_profile || support.step_goal {
        let inner = band_details(
            &settings,
            tr!("Profile and goal", "Profil ve hedef"),
            tr!(
                "Personal details and daily step goal",
                "Kişisel bilgiler ve günlük adım hedefi"
            ),
            "avatar-default-symbolic",
            "steps",
        );
        render_profile_settings(ui, band, waiting, &inner, support);
    }

    if support.hr_zones {
        let inner = band_details(
            &settings,
            tr!("Heart rate zones", "Nabız bölgeleri"),
            tr!(
                "Zone limits and high heart rate alert",
                "Bölge sınırları ve yüksek nabız uyarısı"
            ),
            "preferences-system-symbolic",
            "pulse",
        );
        render_heart_rate_zones(band, waiting, &inner, support);
    }

    let system = band_group(
        container,
        tr!("Computer and backup", "Bilgisayar ve yedekleme"),
    );
    target.supports_notifications.set(support.notifications);
    if support.notifications {
        let inner = band_details(
            &system,
            tr!("Notifications", "Bildirimler"),
            tr!(
                "Desktop forwarding and test messages",
                "Masaüstü bildirimlerini iletme ve deneme mesajı"
            ),
            "preferences-system-notifications-symbolic",
            "oxygen",
        );
        let fwd_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let fwd_hint = text(tr!(
            "Automatic Linux desktop notification forwarding can be configured in Settings.",
            "Linux masaüstü bildirimlerini bilekliğe otomatik iletmeyi Ayarlar'dan açıp kapatabilirsin."
        ));
        fwd_hint.add_css_class("dim-label");
        fwd_hint.set_hexpand(true);
        fwd_row.append(&fwd_hint);
        let weak = Rc::downgrade(ui);
        button(&fwd_row, tr!("Settings", "Ayarlar"), move || {
            if let Some(ui) = weak.upgrade() {
                show_settings(&ui);
            }
        });
        inner.append(&fwd_row);

        let n_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let title_entry = gtk::Entry::builder()
            .placeholder_text(tr!("Title", "Başlık"))
            .text(tr!("Computer", "Bilgisayar"))
            .build();
        let body_entry = gtk::Entry::builder()
            .placeholder_text(tr!("Message", "Mesaj"))
            .hexpand(true)
            .text(tr!("Test notification", "Deneme bildirimi"))
            .build();
        n_row.append(&title_entry);
        n_row.append(&body_entry);
        let n_args = (band.clone(), result.clone(), waiting.clone());
        button(&n_row, tr!("Send", "Gönder"), move || {
            send_band_notification(
                n_args.0.clone(),
                n_args.1.clone(),
                n_args.2.clone(),
                title_entry.text().to_string(),
                body_entry.text().to_string(),
            );
        });
        inner.append(&n_row);
    }

    if support.music_info {
        let inner = band_details(
            &system,
            tr!("Music control", "Müzik kontrolü"),
            tr!("Automatic while connected", "Bağlıyken otomatik çalışır"),
            "folder-music-symbolic",
            "sleep",
        );
        let desc = text(tr!(
            "Music playback (MPRIS) and system volume (PipeWire) work automatically whenever the band is connected — just open the Music screen on your band. Use the optional fields below only to send a sample track test.",
            "Bileklik bağlıyken bilgisayardaki müzik kontrolü (MPRIS) ve ses ayarı (PipeWire) otomatik çalışır — bileklikte Müzik ekranını açman yeterli. Aşağıdaki isteğe bağlı alanlar yalnızca elle deneme parçası göndermek içindir."
        ));
        desc.add_css_class("dim-label");
        inner.append(&desc);
        let result = text("");
        let m_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let artist_entry = gtk::Entry::builder()
            .placeholder_text(tr!("Artist", "Sanatçı"))
            .build();
        let track_entry = gtk::Entry::builder()
            .placeholder_text(tr!("Track", "Şarkı"))
            .hexpand(true)
            .build();
        m_row.append(&artist_entry);
        m_row.append(&track_entry);
        let music_stop: Rc<RefCell<Option<Arc<band::MusicProgress>>>> = Rc::new(RefCell::new(None));
        let start_args = (
            band.clone(),
            result.clone(),
            waiting.clone(),
            music_stop.clone(),
        );
        button(&m_row, tr!("Test", "Dene"), move || {
            start_music_session(
                start_args.0.clone(),
                start_args.1.clone(),
                start_args.2.clone(),
                start_args.3.clone(),
                artist_entry.text().trim().to_owned(),
                track_entry.text().trim().to_owned(),
            );
        });
        let stop_ref = music_stop.clone();
        let stop_label = result.clone();
        button(&m_row, tr!("Stop", "Durdur"), move || {
            if let Some(flag) = stop_ref.borrow_mut().take() {
                flag.stop.store(true, Ordering::Relaxed);
                stop_label.set_text(tr!(
                    "Stopping music session…",
                    "Canlı müzik oturumu durduruluyor…"
                ));
            }
        });
        inner.append(&m_row);
        inner.append(&result);
    }

    let recovery_inner = band_details(
        &system,
        tr!("Band backup", "Bileklik yedeği"),
        tr!(
            "Back up, restore or activate after a reset",
            "Yedekle, geri yükle veya sıfırlama sonrası etkinleştir"
        ),
        "system-lock-screen-symbolic",
        "stress",
    );
    let recovery_target = BandSync {
        supports_notifications: target.supports_notifications.clone(),
        band: target.band.clone(),
        result: target.result.clone(),
        features: recovery_inner,
    };
    recovery::controls(ui, &recovery_target);
}

fn render_watchfaces(
    ui: &Rc<Ui>,
    target: &BandSync,
    resolution: Option<(u32, u32)>,
    faces: Vec<band::Watchface>,
    file_type: Option<u8>,
) {
    let container = &ui.watchfaces;
    clear(container);
    let title = match resolution {
        Some((w, h)) => tr_format!("Watch faces ({w}×{h})", "Kadranlar ({w}×{h})"),
        None => tr!("Watch faces", "Kadranlar").into(),
    };
    let heading = design::heading(&title, "preferences-desktop-wallpaper-symbolic", "sleep");
    container.append(&heading);
    watchface::add_picker(ui, target, resolution, file_type, !faces.is_empty());
    if faces.is_empty() {
        container.append(&text(tr!(
            "Could not read installed watch faces.",
            "Yüklü kadran listesi alınamadı."
        )));
        return;
    }
    let list = gtk::ListBox::new();
    list.add_css_class("boxed-list");
    list.set_selection_mode(gtk::SelectionMode::None);
    for face in faces {
        let subtitle = match (face.current, face.factory) {
            (true, true) => tr!("Active · Built-in", "Etkin · Fabrika"),
            (true, false) => tr!("Active · Custom", "Etkin · Özel"),
            (false, true) => tr!("Built-in", "Fabrika"),
            (false, false) => tr!("Custom", "Özel"),
        };
        let row = adw::ActionRow::builder()
            .use_markup(false)
            .title(&face.display_name)
            .subtitle(subtitle)
            .build();
        row.add_prefix(&design::badge(
            "preferences-desktop-wallpaper-symbolic",
            if face.current { "steps" } else { "sleep" },
        ));
        if face.current {
            let badge = text(tr!("Active", "Etkin"));
            badge.add_css_class("status-pill");
            badge.add_css_class("status-connected");
            badge.set_valign(gtk::Align::Center);
            badge.set_selectable(false);
            row.add_suffix(&badge);
        } else {
            let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            actions.set_valign(gtk::Align::Center);
            let activate_btn = gtk::Button::with_label(tr!("Activate", "Etkinleştir"));
            activate_btn.add_css_class("suggested-action");
            let weak = Rc::downgrade(ui);
            let activation_target = target.clone();
            let file_name = face.file_name.clone();
            let version = face.version.clone();
            activate_btn.connect_clicked(move |_| {
                if let Some(ui) = weak.upgrade() {
                    change_watchface(
                        &ui,
                        activation_target.clone(),
                        file_name.clone(),
                        version.clone(),
                        false,
                    );
                }
            });
            actions.append(&activate_btn);
            if !face.factory {
                let delete_btn = gtk::Button::with_label(tr!("Delete", "Sil"));
                delete_btn.add_css_class("destructive-action");
                let weak = Rc::downgrade(ui);
                let target = target.clone();
                delete_btn.connect_clicked(move |_| {
                    if let Some(ui) = weak.upgrade() {
                        confirm_watchface_delete(&ui, target.clone(), face.clone());
                    }
                });
                actions.append(&delete_btn);
            }
            row.add_suffix(&actions);
        }
        list.append(&row);
    }
    container.append(&list);
}

fn confirm_watchface_delete(ui: &Rc<Ui>, target: BandSync, face: band::Watchface) {
    let dialog = adw::AlertDialog::new(
        Some(tr!("Delete watch face", "Kadranı sil")),
        Some(&tr_format!(
            "Delete {} from the band?",
            "{} bileklikten silinsin mi?",
            face.display_name
        )),
    );
    dialog.add_responses(&[
        ("cancel", tr!("Cancel", "Vazgeç")),
        ("delete", tr!("Delete", "Sil")),
    ]);
    dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    let weak = Rc::downgrade(ui);
    dialog.connect_response(Some("delete"), move |_, _| {
        if let Some(ui) = weak.upgrade() {
            change_watchface(
                &ui,
                target.clone(),
                face.file_name.clone(),
                face.version.clone(),
                true,
            );
        }
    });
    dialog.present(Some(&ui.window));
}

fn format_hhmm(at: i64) -> String {
    Local
        .timestamp_opt(at, 0)
        .single()
        .map(|dt| dt.format("%H:%M").to_string())
        .unwrap_or_else(|| "--:--".into())
}

fn heart_outcome_text(outcome: band::HeartOutcome) -> String {
    match outcome {
        band::HeartOutcome::Measured { bpm, beats, at } => tr_format!(
            "{bpm} bpm · {} ({beats} beats)",
            "{bpm} atım/dk · {} ({beats} atım)",
            format_hhmm(at)
        ),
        band::HeartOutcome::Recorded {
            bpm,
            at,
            band_code: Some(code),
        } => tr_format!(
            "Band ended live measurement (0x{code:08X}). Previous record · {bpm} bpm ({})",
            "Bileklik anlık ölçümü sonlandırdı (0x{code:08X}). Önceki kayıt · {bpm} atım/dk ({})",
            format_hhmm(at)
        ),
        band::HeartOutcome::Recorded {
            bpm,
            at,
            band_code: None,
        } => tr_format!(
            "No new reading. Previous record · {bpm} bpm ({})",
            "Yeni ölçüm alınamadı. Önceki kayıt · {bpm} atım/dk ({})",
            format_hhmm(at)
        ),
        band::HeartOutcome::BandError { code } => tr_format!(
            "Band ended live measurement (0x{code:08X}). No recent reading available.",
            "Bileklik anlık ölçümü sonlandırdı (0x{code:08X}). Son 30 dakikada kayıtlı nabız yok."
        ),
        band::HeartOutcome::NoSignal => tr!(
            "No valid heart rate signal. Move the band slightly above your wrist, tighten it and try again.",
            "Geçerli nabız sinyali alınamadı. Bilekliği bileğinin biraz üstüne sıkıca tak ve tekrar dene."
        )
        .into(),
        band::HeartOutcome::Stopped => tr!("Measurement stopped.", "Ölçüm durduruldu.").into(),
    }
}

fn measure_heart(ui: Rc<Ui>, band: band::Band) {
    ui.device_busy.set(true);
    let readout = ui.measurement.clone();
    ui.bar.start("heart");
    let stop = Arc::new(AtomicBool::new(false));
    let progress = Arc::new(Mutex::new(band::HeartProgress::default()));
    ui.bar.stop.replace(Some(stop.clone()));
    readout.set_text(tr!(
        "Measuring heart rate… 0 sec · 0 valid beats",
        "Nabız ölçülüyor… 0 sn · 0 geçerli atım"
    ));
    let started = std::time::Instant::now();
    let update_readout = readout.clone();
    let update_progress = progress.clone();
    let refresh_timer = glib::timeout_add_local(Duration::from_millis(250), move || {
        let state = *update_progress.lock().unwrap();
        let text = if state.restarting {
            tr!(
                "No signal. Restarting measurement…",
                "Sinyal yok, ölçüm yeniden başlatılıyor…"
            )
            .into()
        } else {
            tr_format!(
                "Measuring heart rate… {} sec · {} valid beats",
                "Nabız ölçülüyor… {} sn · {} geçerli atım",
                started.elapsed().as_secs(),
                state.valid_beats
            )
        };
        if update_readout.text().as_str() != text {
            update_readout.set_text(&text);
        }
        glib::ControlFlow::Continue
    });
    let band_name = band.name.clone();
    glib::spawn_future_local(async move {
        let response = gio::spawn_blocking(move || -> Result<band::HeartOutcome> {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            let outcome = runtime.block_on(band::measure_heart_rate(band, progress, stop))?;
            if let band::HeartOutcome::Measured { bpm, at, .. } = outcome {
                let path = archive_path()?;
                let mut db = archive::open(&path).with_context(|| {
                    tr_format!(
                        "Measured {bpm} bpm but could not open the archive.",
                        "{bpm} atım/dk ölçüldü ancak arşiv açılamadı."
                    )
                })?;
                let record = archive::Record {
                    source: format!("HUAWEI Band 10 ({band_name})"),
                    kind: "HKQuantityTypeIdentifierHeartRate".into(),
                    start: at,
                    end: at,
                    unit: "count/min".into(),
                    value: bpm.to_string(),
                };
                archive::save_activity(&mut db, &[record]).with_context(|| {
                    tr_format!(
                        "Measured {bpm} bpm but could not save the reading.",
                        "{bpm} atım/dk ölçüldü ancak kaydedilemedi."
                    )
                })?;
            }
            Ok(outcome)
        })
        .await;
        ui.bar.finish(matches!(
            &response,
            Ok(Ok(band::HeartOutcome::Measured { .. }))
        ));
        refresh_timer.remove();
        ui.bar.stop.take();
        ui.device_busy.set(false);
        match response {
            Ok(Ok(outcome)) => {
                readout.set_text(&heart_outcome_text(outcome));
                if matches!(outcome, band::HeartOutcome::Measured { .. }) {
                    refresh(&ui);
                }
            }
            Ok(Err(err)) => readout.set_text(&tr_format!(
                "Measurement failed. {err:#}",
                "Ölçüm tamamlanamadı. {err:#}"
            )),
            Err(_) => readout.set_text(tr!(
                "Heart rate measurement stopped.",
                "Nabız ölçümü sonlandırıldı."
            )),
        }
        start_pending_sync(&ui);
    });
}

fn stress_level_label(score: u8) -> &'static str {
    match score {
        0..=29 => tr!("Relaxed", "Rahat"),
        30..=59 => tr!("Normal", "Normal"),
        60..=79 => tr!("Moderate", "Orta"),
        _ => tr!("High", "Yüksek"),
    }
}

fn stress_outcome_text(outcome: band::StressOutcome) -> String {
    match outcome {
        band::StressOutcome::Measured {
            score,
            bpm,
            rmssd_ms,
            beats,
            calibrated,
            ..
        } => {
            let level = stress_level_label(score);
            if calibrated {
                tr_format!(
                    "Stress {score} ({level}) · HRV {rmssd_ms} ms · {bpm} bpm ({beats} beats) · Saved & calibrated",
                    "Stres {score} ({level}) · HRV {rmssd_ms} ms · {bpm} atım/dk ({beats} atım) · Kaydedildi ve kalibre edildi"
                )
            } else {
                tr_format!(
                    "Stress {score} ({level}) · HRV {rmssd_ms} ms · {bpm} bpm ({beats} beats) · Saved",
                    "Stres {score} ({level}) · HRV {rmssd_ms} ms · {bpm} atım/dk ({beats} atım) · Kaydedildi"
                )
            }
        }
        band::StressOutcome::BandError { code } => tr_format!(
            "Band ended stress measurement (0x{code:08X}). Keep the band snug and still.",
            "Bileklik stres ölçümünü sonlandırdı (0x{code:08X}). Bilekliği sıkı ve hareketsiz tut."
        ),
        band::StressOutcome::NoSignal => tr!(
            "Not enough valid HRV signal. Wear the band snugly, keep still, and try again.",
            "Yeterli geçerli HRV sinyali alınamadı. Bilekliği sıkı takıp hareketsiz kalarak tekrar dene."
        )
        .into(),
        band::StressOutcome::Stopped => tr!("Measurement stopped.", "Ölçüm durduruldu.").into(),
    }
}

fn measure_stress(ui: Rc<Ui>, band: band::Band, calibrate: bool) {
    ui.device_busy.set(true);
    let readout = ui.measurement.clone();
    ui.bar.start("stress");
    let stop = Arc::new(AtomicBool::new(false));
    let progress = Arc::new(Mutex::new(band::HeartProgress::default()));
    ui.bar.stop.replace(Some(stop.clone()));
    readout.set_text(tr!(
        "Measuring stress… 0 sec · 0 valid beats",
        "Stres ölçülüyor… 0 sn · 0 geçerli atım"
    ));
    let started = std::time::Instant::now();
    let update_readout = readout.clone();
    let update_progress = progress.clone();
    let refresh_timer = glib::timeout_add_local(Duration::from_millis(250), move || {
        let state = *update_progress.lock().unwrap();
        let text = if state.restarting {
            tr!(
                "No signal. Restarting measurement…",
                "Sinyal yok, ölçüm yeniden başlatılıyor…"
            )
            .into()
        } else {
            tr_format!(
                "Measuring stress… {} sec · {} valid beats",
                "Stres ölçülüyor… {} sn · {} geçerli atım",
                started.elapsed().as_secs(),
                state.valid_beats
            )
        };
        if update_readout.text().as_str() != text {
            update_readout.set_text(&text);
        }
        glib::ControlFlow::Continue
    });
    let band_name = band.name.clone();
    glib::spawn_future_local(async move {
        let response = gio::spawn_blocking(move || -> Result<band::StressOutcome> {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            let outcome =
                runtime.block_on(band::measure_stress(band, calibrate, progress, stop))?;
            if let band::StressOutcome::Measured { score, at, .. } = outcome {
                let path = archive_path()?;
                let mut db = archive::open(&path).with_context(|| {
                    tr_format!(
                        "Measured stress {score} but could not open the archive.",
                        "Stres {score} ölçüldü ancak arşiv açılamadı."
                    )
                })?;
                let record = archive::Record {
                    source: format!("HUAWEI Band 10 ({band_name})"),
                    kind: crate::fitness::BAND_STRESS_KIND.into(),
                    start: at,
                    end: at,
                    unit: "score".into(),
                    value: score.to_string(),
                };
                archive::save_activity(&mut db, &[record]).with_context(|| {
                    tr_format!(
                        "Measured stress {score} but could not save the reading.",
                        "Stres {score} ölçüldü ancak kaydedilemedi."
                    )
                })?;
            }
            Ok(outcome)
        })
        .await;
        ui.bar.finish(matches!(
            &response,
            Ok(Ok(band::StressOutcome::Measured { .. }))
        ));
        refresh_timer.remove();
        ui.bar.stop.take();
        ui.device_busy.set(false);
        match response {
            Ok(Ok(outcome)) => {
                readout.set_text(&stress_outcome_text(outcome));
                if matches!(outcome, band::StressOutcome::Measured { .. }) {
                    refresh(&ui);
                }
            }
            Ok(Err(err)) => readout.set_text(&tr_format!(
                "Measurement failed. {err:#}",
                "Ölçüm tamamlanamadı. {err:#}"
            )),
            Err(_) => readout.set_text(tr!(
                "Stress measurement stopped.",
                "Stres ölçümü sonlandırıldı."
            )),
        }
        start_pending_sync(&ui);
    });
}

fn render_weather(ui: &Rc<Ui>, header: &adw::ExpanderRow, container: &gtk::Box) {
    let details = gtk::Box::new(gtk::Orientation::Vertical, 8);
    container.append(&details);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let feedback = text("");
    feedback.add_css_class("dim-label");
    feedback.connect_label_notify(|label| label.set_visible(!label.label().is_empty()));
    feedback.set_visible(false);
    let refresh = gtk::Button::with_label(tr!("Refresh now", "Şimdi yenile"));
    refresh.set_sensitive(false);
    let panel = Rc::new(WeatherPanel {
        ui: Rc::downgrade(ui),
        header: header.downgrade(),
        details,
        refresh_button: refresh.downgrade(),
        feedback,
    });
    let choose = panel.clone();
    let anchor = row.downgrade();
    button(&row, tr!("Choose city", "Şehir seç"), move || {
        if let Some(row) = anchor.upgrade() {
            choose.select_city(&row);
        }
    });
    let refresh_panel = panel.clone();
    refresh.connect_clicked(move |_| refresh_panel.refresh());
    row.append(&refresh);
    let weak = Rc::downgrade(&panel);
    let mut last_refresh = std::time::Instant::now();
    glib::timeout_add_local(Duration::from_secs(3), move || {
        let Some(panel) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        if panel.details.root().is_none() {
            return glib::ControlFlow::Break;
        }
        let requested = band::take_weather_request();
        if !panel
            .refresh_button
            .upgrade()
            .is_some_and(|button| button.is_sensitive())
        {
            return glib::ControlFlow::Continue;
        }
        if let Some(ui) = panel.ui.upgrade()
            && ui.phone.borrow().is_none()
            && ui.pending_weather_location.borrow().is_none()
            && (last_refresh.elapsed() >= Duration::from_secs(1800)
                || (requested && last_refresh.elapsed() >= Duration::from_secs(30)))
        {
            last_refresh = std::time::Instant::now();
            panel.refresh();
        }
        glib::ControlFlow::Continue
    });
    container.append(&row);
    container.append(&panel.feedback);
    glib::spawn_future_local(async move {
        let result = gio::spawn_blocking(|| -> Result<_> {
            let path = archive_path()?;
            let directory = path.parent().context(tr!(
                "Weather folder not found.",
                "Hava durumu klasörü bulunamadı."
            ))?;
            let config = weather::WeatherConfig::load(directory)?;
            if config.location.is_some() {
                Ok((config.location, config.last))
            } else {
                Ok((None, weather::load(&directory.join("weather.json"))?))
            }
        })
        .await;
        match result {
            Ok(Ok((location, observation))) => {
                panel.show(location.as_ref(), observation.as_ref());
                panel.enable_refresh(location.is_some() || observation.is_some());
            }
            Ok(Err(err)) => panel.feedback.set_text(&tr_format!(
                "Could not read weather. {err:#}",
                "Hava durumu okunamadı. {err:#}"
            )),
            Err(_) => panel
                .feedback
                .set_text(tr!("Could not read weather.", "Hava durumu okunamadı.")),
        }
    });
}

fn weather_fields(o: &weather::Observation) -> Vec<(&'static str, String)> {
    let mut fields = Vec::new();
    if let Some((low, high)) = o.low_c.zip(o.high_c) {
        fields.push((tr!("Today", "Bugün"), format!("{low}–{high} °C")));
    }
    if let Some(feel) = o.feels_like_c {
        fields.push((tr!("Feels like", "Hissedilen"), format!("{feel} °C")));
    }
    if let Some(hum) = o.humidity_pct {
        fields.push((tr!("Humidity", "Nem"), tr_format!("{hum}%", "%{hum}")));
    }
    if let Some(wind) = o.wind_kmh {
        fields.push((
            tr!("Wind", "Rüzgâr"),
            tr_format!("{wind} km/h", "{wind} km/sa"),
        ));
    }
    if let Some(uv) = o.uv_index {
        fields.push((tr!("UV index", "UV indeksi"), uv.to_string()));
    }
    fields
}

fn weather_details(container: &gtk::Box, o: &weather::Observation, online: bool) {
    let grid = gtk::Grid::builder()
        .column_spacing(12)
        .row_spacing(6)
        .build();
    let add = |index: usize, name: &str, value: &str| {
        let x = (index % 2 * 2) as i32;
        let y = (index / 2) as i32;
        let label = text(name);
        label.add_css_class("dim-label");
        let value = text(value);
        value.set_hexpand(true);
        grid.attach(&label, x, y, 1, 1);
        grid.attach(&value, x + 1, y, 1, 1);
    };
    let fields = weather_fields(o);
    for (i, (name, value)) in fields.iter().enumerate() {
        add(i, name, value);
    }
    if let Some(day) = o.daily.first() {
        let mut cursor = fields.len().next_multiple_of(2);
        for (label, time) in [
            (tr!("Sunrise", "Gün doğumu"), day.sunrise),
            (tr!("Sunset", "Gün batımı"), day.sunset),
            (tr!("Moonrise", "Ay doğumu"), day.moonrise),
            (tr!("Moonset", "Ay batımı"), day.moonset),
        ] {
            if let Some(time) = time.and_then(|t| DateTime::from_timestamp(t, 0)) {
                add(
                    cursor,
                    label,
                    &time
                        .with_timezone(o.observed_at.offset())
                        .format("%H:%M")
                        .to_string(),
                );
                cursor += 1;
            }
        }
        if day.moon_phase.is_some() {
            let (illum, lunar_day) = weather::moon_details(
                o.observed_at.timestamp(),
                o.observed_at.offset().local_minus_utc(),
            );
            add(
                cursor,
                tr!("Moon", "Ay"),
                &tr_format!("{illum}% · Day {lunar_day}", "%{illum} · {lunar_day}. gün"),
            );
            cursor += 1;
        }
        let now = o.observed_at.timestamp();
        for (high, label) in [
            (true, tr!("High tide", "Yüksek gelgit")),
            (false, tr!("Low tide", "Alçak gelgit")),
        ] {
            if let Some(turn) = o
                .tides
                .iter()
                .find(|t| t.timestamp >= now && t.high == high)
                && let Some(time) = DateTime::from_timestamp(turn.timestamp, 0)
            {
                let clock = time.with_timezone(o.observed_at.offset()).format("%H:%M");
                let metres = f64::from(turn.height_cm) / 100.0;
                add(cursor, label, &format!("{clock} · {metres:+.2} m"));
                cursor += 1;
            }
        }
    }
    if grid.first_child().is_some() {
        container.append(&grid);
    }
    let source = if online {
        "Open-Meteo"
    } else {
        tr!("Local data", "Yerel veri")
    };
    let caption = text(&format!(
        "{source} · {}",
        o.observed_at.format("%d.%m %H:%M")
    ));
    caption.add_css_class("caption");
    caption.add_css_class("dim-label");
    container.append(&caption);
}

struct WeatherPanel {
    ui: std::rc::Weak<Ui>,
    header: glib::WeakRef<adw::ExpanderRow>,
    details: gtk::Box,
    refresh_button: glib::WeakRef<gtk::Button>,
    feedback: gtk::Label,
}

impl WeatherPanel {
    fn enable_refresh(&self, enabled: bool) {
        if let Some(button) = self.refresh_button.upgrade() {
            button.set_sensitive(enabled);
        }
    }

    fn refresh(self: &Rc<Self>) {
        if let Some(ui) = self.ui.upgrade()
            && ui.phone.borrow().is_none()
            && ui.pending_weather_location.borrow().is_none()
        {
            self.enable_refresh(false);
            self.feedback.set_text(tr!(
                "Weather refresh queued.",
                "Hava durumu yenileme sırasına alındı."
            ));
            ui.pending_weather_location.replace(Some(WeatherSelection {
                location: None,
                panel: self.clone(),
            }));
            schedule_pending_work(&ui);
        }
    }

    fn show(
        &self,
        location: Option<&weather::Location>,
        observation: Option<&weather::Observation>,
    ) {
        let Some(header) = self.header.upgrade() else {
            return;
        };
        clear(&self.details);
        if let Some(observation) = observation {
            header.set_subtitle(&format!(
                "{} · {} °C · {}",
                observation.location,
                observation.current_c,
                observation.condition.label()
            ));
            weather_details(&self.details, observation, location.is_some());
        } else if let Some(location) = location {
            header.set_subtitle(&tr_format!(
                "{} · Waiting for current weather",
                "{} · Güncel hava durumu bekleniyor",
                location.label()
            ));
        } else {
            header.set_subtitle(tr!(
                "Choose a city for automatic weather updates.",
                "Otomatik hava durumu için şehir seç."
            ));
        }
    }

    fn select_city(self: &Rc<Self>, parent: &gtk::Box) {
        let dialog = adw::AlertDialog::new(
            Some(tr!("Weather location", "Hava durumu şehri")),
            Some(tr!(
                "City search and weather data are provided by Open-Meteo.",
                "Şehir araması ve hava verileri Open-Meteo üzerinden alınır."
            )),
        );
        dialog.add_response("close", tr!("Cancel", "Vazgeç"));
        dialog.set_close_response("close");
        let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let search_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let entry = gtk::Entry::builder()
            .placeholder_text(tr!("City name", "Şehir adı"))
            .hexpand(true)
            .build();
        search_row.append(&entry);
        let search_button = gtk::Button::with_label(tr!("Search", "Ara"));
        search_row.append(&search_button);
        body.append(&search_row);
        let results = gtk::Box::new(gtk::Orientation::Vertical, 4);
        body.append(&results);
        dialog.set_extra_child(Some(&body));
        let weak_dialog = dialog.downgrade();
        let panel = self.clone();
        let search_entry = entry.clone();
        search_button.connect_clicked(move |search_button| {
            let query = search_entry.text().to_string();
            let results = results.clone();
            let panel = panel.clone();
            let weak_dialog = weak_dialog.clone();
            let search_button = search_button.clone();
            search_button.set_sensitive(false);
            clear(&results);
            results.append(&text(tr!("Searching for a city…", "Şehir aranıyor…")));
            glib::spawn_future_local(async move {
                let response = gio::spawn_blocking(move || weather::search(&query)).await;
                search_button.set_sensitive(true);
                clear(&results);
                match response {
                    Ok(Ok(locations)) if locations.is_empty() => {
                        results.append(&text(tr!("No cities found.", "Şehir bulunamadı.")))
                    }
                    Ok(Ok(locations)) => {
                        for location in locations {
                            let label = location.label();
                            let panel = panel.clone();
                            let weak_dialog = weak_dialog.clone();
                            button(&results, &label, move || {
                                if let Some(dialog) = weak_dialog.upgrade()
                                    && panel.apply_city(location.clone())
                                {
                                    dialog.close();
                                }
                            });
                        }
                    }
                    Ok(Err(err)) => results.append(&text(&format!("{err:#}"))),
                    Err(_) => results.append(&text(tr!(
                        "City search stopped.",
                        "Şehir araması sonlandırıldı."
                    ))),
                }
            });
        });
        let weak_button = search_button.downgrade();
        entry.connect_activate(move |_| {
            if let Some(button) = weak_button.upgrade()
                && button.is_sensitive()
            {
                button.emit_clicked();
            }
        });
        dialog.present(Some(parent));
    }

    fn apply_city(self: &Rc<Self>, location: weather::Location) -> bool {
        let Some(ui) = self.ui.upgrade() else {
            return false;
        };
        if ui.phone.borrow().is_some() {
            return false;
        }
        self.show(Some(&location), None);
        self.enable_refresh(false);
        self.feedback.set_text(if ui.device_busy.get() {
            tr!(
                "City selected. Weather will be sent after the Bluetooth operation finishes.",
                "Şehir seçildi. Bluetooth işlemi bitince hava durumu gönderilecek."
            )
        } else {
            tr!("Fetching weather…", "Hava durumu alınıyor…")
        });
        ui.pending_weather_location.replace(Some(WeatherSelection {
            location: Some(location),
            panel: self.clone(),
        }));
        schedule_pending_work(&ui);
        true
    }
}

struct WeatherSelection {
    location: Option<weather::Location>,
    panel: Rc<WeatherPanel>,
}

fn start_city_weather_update(ui: &Rc<Ui>, target: BandSync, selection: WeatherSelection) {
    ui.device_busy.set(true);
    selection
        .panel
        .feedback
        .set_text(tr!("Fetching weather…", "Hava durumu alınıyor…"));
    ui.status
        .set_text(tr!("Syncing weather…", "Hava durumu eşitleniyor…"));
    let ui = ui.clone();
    let band = target.band;
    let WeatherSelection { location, panel } = selection;
    let city_changed = location.is_some();
    glib::spawn_future_local(async move {
        let forecast = gio::spawn_blocking(move || -> Result<_> {
            let path = archive_path()?;
            let directory = path.parent().context(tr!(
                "Weather folder not found.",
                "Hava durumu klasörü bulunamadı."
            ))?;
            let (observation, warning) = weather::for_sync(directory, location)?;
            let config = weather::WeatherConfig::load(directory)?;
            Ok((config.location, observation, warning))
        })
        .await;
        let message = match forecast {
            Ok(Ok((location, observation, warning))) => {
                if ui.pending_weather_location.borrow().is_some() {
                    String::new()
                } else if let Some(observation) = observation {
                    panel.show(location.as_ref(), Some(&observation));
                    let mut accepted = 0;
                    let mut last_error = None;
                    let delays: &[u64] = if city_changed {
                        &weather::CITY_SEND_DELAYS
                    } else {
                        &[0]
                    };
                    // The band may acknowledge a city change while showing the old city.
                    // Reuse the same observation without polling Open-Meteo repeatedly.
                    for (i, &seconds) in delays.iter().enumerate() {
                        if seconds > 0 {
                            glib::timeout_future(Duration::from_secs(seconds)).await;
                        }
                        if ui.pending_weather_location.borrow().is_some()
                            || !ui
                                .sync_target
                                .borrow()
                                .as_ref()
                                .is_some_and(|t| t.band.address == band.address)
                        {
                            break;
                        }
                        panel.feedback.set_text(&tr_format!(
                            "Sending forecast to band · {} / {}",
                            "Tahmin bilekliğe aktarılıyor · {} / {}",
                            i + 1,
                            delays.len()
                        ));
                        let band = band.clone();
                        let observation = observation.clone();
                        let sent = gio::spawn_blocking(move || {
                            tokio::runtime::Builder::new_current_thread()
                                .enable_all()
                                .build()?
                                .block_on(band::send_weather(band, observation))
                        })
                        .await;
                        match sent {
                            Ok(Ok(())) => {
                                accepted += 1;
                                last_error = None;
                            }
                            Ok(Err(err)) => {
                                last_error = Some(tr_format!(
                                    "Could not send weather. {err:#}",
                                    "Hava durumu gönderilemedi. {err:#}"
                                ))
                            }
                            Err(_) => {
                                last_error = Some(
                                    tr!(
                                        "Transfer to the band stopped.",
                                        "Bilekliğe gönderim sonlandırıldı."
                                    )
                                    .into(),
                                )
                            }
                        }
                        if ui.pending_weather_location.borrow().is_some() {
                            break;
                        }
                    }
                    let mut message = if accepted > 0 {
                        tr_format!(
                            "Band responded to the forecast · {}",
                            "Bileklik tahmine yanıt verdi · {}",
                            Local::now().format("%H:%M:%S")
                        )
                    } else {
                        String::new()
                    };
                    for note in last_error.into_iter().chain(warning) {
                        if !message.is_empty() {
                            message.push(' ');
                        }
                        message.push_str(&note);
                    }
                    message
                } else {
                    warning.unwrap_or_else(|| {
                        tr!(
                            "Choose a city or add local weather data first.",
                            "Önce bir şehir seç veya yerel hava verisi ekle."
                        )
                        .into()
                    })
                }
            }
            Ok(Err(err)) => tr_format!(
                "Could not configure weather. {err:#}",
                "Hava durumu ayarlanamadı. {err:#}"
            ),
            Err(_) => tr!(
                "Weather sync stopped.",
                "Hava durumu eşitlemesi sonlandırıldı."
            )
            .into(),
        };
        ui.device_busy.set(false);
        if ui.pending_weather_location.borrow().is_none() {
            panel.enable_refresh(true);
            panel.feedback.set_text(&message);
            ui.status.set_text(&message);
        }
        start_pending_sync(&ui);
    });
}

fn render_language_setting(band: &band::Band, waiting: &Rc<Cell<bool>>, container: &gtk::Box) {
    let heading = text(tr!("Band language", "Bileklik dili"));
    heading.add_css_class("title-3");
    container.append(&heading);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let names: Vec<_> = std::iter::once(tr!("Select language", "Dil seç"))
        .chain(band::DEVICE_LANGUAGES.iter().map(|(name, _)| *name))
        .collect();
    let language = gtk::DropDown::from_strings(&names);
    let units = gtk::DropDown::from_strings(&[
        tr!("Metric (km, kg)", "Metrik (km, kg)"),
        tr!("Imperial (mi, lb)", "İngiliz (mil, lb)"),
    ]);
    row.append(&language);
    row.append(&units);
    let status = text("");
    let result = status.clone();
    let band = band.clone();
    let waiting = waiting.clone();
    let controls = row.downgrade();
    button(&row, tr!("Apply", "Uygula"), move || {
        let Some(&(name, locale)) = language
            .selected()
            .checked_sub(1)
            .and_then(|index| band::DEVICE_LANGUAGES.get(index as usize))
        else {
            result.set_text(tr!(
                "Choose a language for the band.",
                "Bileklik için bir dil seç."
            ));
            return;
        };
        if waiting.replace(true) {
            result.set_text(tr!(
                "A Bluetooth operation is in progress.",
                "Bluetooth işlemi sürüyor."
            ));
            return;
        }
        let imperial = units.selected() == 1;
        let controls = controls.clone();
        if let Some(row) = controls.upgrade() {
            row.set_sensitive(false);
        }
        result.set_text(tr!(
            "Sending language setting to band…",
            "Dil ayarı bilekliğe gönderiliyor…"
        ));
        let (band, result, waiting) = (band.clone(), result.clone(), waiting.clone());
        glib::spawn_future_local(async move {
            let response = gio::spawn_blocking(move || {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()?;
                let key = display_key(&band, "locale");
                runtime.block_on(band::set_language(band, locale, imperial))?;
                archive::set_preference(
                    &archive::open(&archive_path()?)?,
                    &key,
                    &serde_json::to_string(&(locale, imperial))?,
                )
            })
            .await;
            waiting.set(false);
            if let Some(row) = controls.upgrade() {
                row.set_sensitive(true);
            }
            match response {
                Ok(Ok(())) => result.set_text(&tr_format!(
                    "Sent {name} language setting to band.",
                    "{name} dil ayarı bilekliğe gönderildi."
                )),
                Ok(Err(err)) => result.set_text(&tr_format!(
                    "Could not send language setting. {err:#}",
                    "Dil ayarı gönderilemedi. {err:#}"
                )),
                Err(_) => result.set_text(tr!(
                    "Bluetooth operation stopped.",
                    "Bluetooth işlemi sonlandırıldı."
                )),
            }
        });
    });
    container.append(&row);
    container.append(&status);
}

fn send_band_notification(
    band: band::Band,
    result: gtk::Label,
    waiting: Rc<Cell<bool>>,
    title: String,
    body: String,
) {
    if waiting.replace(true) {
        return;
    }
    result.set_text(tr!(
        "Sending notification to band…",
        "Bildirim bilekliğe gönderiliyor…"
    ));
    glib::spawn_future_local(async move {
        let response = gio::spawn_blocking(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            runtime.block_on(band::send_notification(band, title, body))
        })
        .await;
        waiting.set(false);
        match response {
            Ok(Ok(())) => result.set_text(tr!(
                "Notification sent to band.",
                "Bildirim bilekliğe gönderildi."
            )),
            Ok(Err(err)) => result.set_text(&tr_format!(
                "Could not send notification. {err:#}",
                "Bildirim gönderilemedi. {err:#}"
            )),
            Err(_) => result.set_text(tr!(
                "Bluetooth operation stopped.",
                "Bluetooth işlemi sonlandırıldı."
            )),
        }
    });
}

fn start_music_session(
    band: band::Band,
    result: gtk::Label,
    waiting: Rc<Cell<bool>>,
    stop_slot: Rc<RefCell<Option<Arc<band::MusicProgress>>>>,
    artist: String,
    title: String,
) {
    if waiting.replace(true) {
        result.set_text(tr!(
            "A Bluetooth operation is in progress.",
            "Bluetooth işlemi sürüyor."
        ));
        return;
    }
    let stop = Arc::new(band::MusicProgress::default());
    *stop_slot.borrow_mut() = Some(stop.clone());
    result.set_text(tr!(
        "Checking the player and band connection…",
        "Oynatıcı ve bileklik bağlantısı kontrol ediliyor…"
    ));
    let state = stop.clone();
    let feedback = result.clone();
    let timer = glib::timeout_add_local(Duration::from_millis(400), move || {
        let message = if state.stop.load(Ordering::Relaxed) {
            tr!("Stopping session…", "Oturum durduruluyor…")
        } else if state.waiting_for_screen.load(Ordering::Relaxed) {
            tr!(
                "Session active. Reopen Music on the band to continue.",
                "Oturum açık. Devam etmek için bileklikte Müzik ekranını yeniden aç."
            )
        } else if state.controlled.load(Ordering::Relaxed) {
            tr!(
                "Received a player command from the band.",
                "Bileklikten oynatıcı komutu alındı."
            )
        } else if state.requested.load(Ordering::Relaxed) {
            tr!(
                "The band requested track information. Try the playback controls.",
                "Bileklik müzik bilgisi istedi. Oynatma düğmelerini deneyebilirsin."
            )
        } else if state.accepted.load(Ordering::Relaxed) {
            tr!(
                "Track accepted. Open Music on the band. No screen request received yet.",
                "Parça bilgisi kabul edildi. Bileklikte Müzik ekranını aç. Henüz ekran isteği gelmedi."
            )
        } else {
            tr!("Waiting for the band…", "Bileklik yanıtı bekleniyor…")
        };
        if feedback.text() != message {
            feedback.set_text(message);
        }
        glib::ControlFlow::Continue
    });
    glib::spawn_future_local(async move {
        let response = gio::spawn_blocking(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            runtime.block_on(band::run_music_session(band, artist, title, stop))
        })
        .await;
        waiting.set(false);
        timer.remove();
        *stop_slot.borrow_mut() = None;
        match response {
            Ok(Ok(())) => result.set_text(tr!(
                "Music session ended.",
                "Canlı müzik oturumu sonlandırıldı."
            )),
            Ok(Err(err)) => result.set_text(&tr_format!(
                "Music session error. {err:#}",
                "Müzik oturumu hatası. {err:#}"
            )),
            Err(_) => result.set_text(tr!(
                "Bluetooth operation stopped.",
                "Bluetooth işlemi sonlandırıldı."
            )),
        }
    });
}

fn change_watchface(
    ui: &Rc<Ui>,
    target: BandSync,
    file_name: String,
    version: String,
    delete: bool,
) {
    if ui.device_busy.replace(true) {
        ui.status.set_text(tr!(
            "A Bluetooth operation is in progress.",
            "Bluetooth işlemi sürüyor."
        ));
        return;
    }
    ui.status.set_text(if delete {
        tr!("Deleting watch face…", "Kadran siliniyor…")
    } else {
        tr!("Activating watch face…", "Kadran etkinleştiriliyor…")
    });
    let band = target.band.clone();
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        let response = gio::spawn_blocking(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            runtime.block_on(async {
                if delete {
                    band::delete_watchface(band, file_name, version).await
                } else {
                    band::activate_watchface(band, file_name, version).await
                }
            })
        })
        .await;
        ui.device_busy.set(false);
        match response {
            Ok(Ok(())) => load_device_features(&ui, target),
            Ok(Err(err)) => ui.status.set_text(&tr_format!(
                "Watch face operation failed. {err:#}",
                "Kadran işlemi tamamlanamadı. {err:#}"
            )),
            Err(_) => ui.status.set_text(tr!(
                "Bluetooth operation stopped.",
                "Bluetooth işlemi sonlandırıldı."
            )),
        }
    });
}

fn measurement_key(band: &band::Band, setting: band::MeasurementSetting) -> String {
    use band::MeasurementSetting::*;
    let setting = match setting {
        TruSleep => "trusleep",
        AutoHeartRate => "auto_hr",
        AutoSpo2 => "auto_spo2",
        AutoStress => "auto_stress",
        Emotion => "emotion",
        ActivityReminder => "activity_reminder",
        ActivateOnLift => "activate_on_lift",
        DoNotDisturb => "dnd",
        RotateWrist => "rotate_wrist",
        DisconnectAlert => "disconnect_alert",
        DndNotWorn => "dnd_not_worn",
    };
    let identity = openssl::sha::sha256(band.address.to_string().as_bytes());
    format!("measurement.{}.{setting}", hex::encode(identity))
}

fn measurement_rows(
    container: &adw::PreferencesGroup,
    support: &band::MeasurementSupport,
) -> Vec<(&'static str, band::MeasurementSetting, gtk::Box)> {
    let tracking = [
        (
            tr!("TruSleep sleep tracking", "TruSleep gelişmiş uyku"),
            band::MeasurementSetting::TruSleep,
            support.trusleep,
        ),
        (
            tr!("Automatic heart rate", "Otomatik nabız"),
            band::MeasurementSetting::AutoHeartRate,
            support.auto_hr,
        ),
        (
            tr!("Automatic SpO₂", "Otomatik SpO₂"),
            band::MeasurementSetting::AutoSpo2,
            support.auto_spo2,
        ),
        (
            tr!("Automatic stress monitoring", "Otomatik stres"),
            band::MeasurementSetting::AutoStress,
            support.auto_stress,
        ),
    ];
    let alerts = [
        (
            tr!(
                "Inactivity reminder (08:00–22:00)",
                "Hareketsizlik uyarısı (08:00–22:00)"
            ),
            band::MeasurementSetting::ActivityReminder,
            support.activity_reminder,
        ),
        (
            tr!("Raise to wake", "Bilekliği kaldırınca ekranı uyandır"),
            band::MeasurementSetting::ActivateOnLift,
            support.activate_on_lift,
        ),
        (
            tr!(
                "Rotate wrist to switch screens",
                "Bileği çevirerek ekran değiştir"
            ),
            band::MeasurementSetting::RotateWrist,
            support.rotate_wrist,
        ),
        (
            tr!("Vibrate on disconnect", "Bağlantı kopunca titreşimle uyar"),
            band::MeasurementSetting::DisconnectAlert,
            support.disconnect_alert,
        ),
        (
            tr!(
                "Mute notifications when not worn",
                "Takılı değilken bildirimleri sustur"
            ),
            band::MeasurementSetting::DndNotWorn,
            support.dnd_not_worn,
        ),
        (
            tr!(
                "Do Not Disturb (00:00–23:59)",
                "Rahatsız etme (00:00–23:59)"
            ),
            band::MeasurementSetting::DoNotDisturb,
            support.dnd,
        ),
    ];
    let mut settings = Vec::new();
    for (items, title, subtitle, icon, tone) in [
        (
            tracking.as_slice(),
            tr!("Health tracking", "Sağlık takibi"),
            tr!(
                "Sleep, heart rate, SpO₂ and stress",
                "Uyku, nabız, SpO₂ ve stres"
            ),
            "weather-clear-night-symbolic",
            "sleep",
        ),
        (
            alerts.as_slice(),
            tr!("Gestures and alerts", "Hareketler ve uyarılar"),
            tr!(
                "Wrist gestures, reminders and alerts",
                "Bilek hareketleri, hatırlatmalar ve uyarılar"
            ),
            "preferences-system-symbolic",
            "stress",
        ),
    ] {
        if items.iter().any(|(_, _, supported)| *supported) {
            let rows = band_details(container, title, subtitle, icon, tone);
            for &(label, setting, supported) in items {
                if supported {
                    settings.push((label, setting, rows.clone()));
                }
            }
        }
    }
    settings
}

fn render_measurement_settings(
    band: &band::Band,
    waiting: &Rc<Cell<bool>>,
    container: &adw::PreferencesGroup,
    support: &band::MeasurementSupport,
) {
    let settings = measurement_rows(container, support);
    if settings.is_empty() {
        return;
    }
    let band = band.clone();
    let waiting = waiting.clone();
    let keys: Vec<_> = settings
        .iter()
        .map(|(_, setting, _)| measurement_key(&band, *setting))
        .collect();
    glib::spawn_future_local(async move {
        let response = gio::spawn_blocking(move || -> Result<Vec<Option<bool>>> {
            let db = archive::open(&archive_path()?)?;
            keys.iter()
                .map(|key| {
                    Ok(match archive::preference(&db, key)?.as_deref() {
                        Some("on") => Some(true),
                        Some("off") => Some(false),
                        _ => None,
                    })
                })
                .collect()
        })
        .await;
        let values = response.ok().and_then(Result::ok).unwrap_or_default();
        for (index, (label, setting, rows)) in settings.into_iter().enumerate() {
            let choice = values.get(index).copied().flatten();
            render_measurement_switch(&rows, band.clone(), waiting.clone(), label, setting, choice);
            if setting == band::MeasurementSetting::DisconnectAlert {
                let note = text(tr!(
                    "Disconnection alerts may be silent if you are not wearing the band or Do Not Disturb is on.",
                    "Bileklik takılı değilse veya Rahatsız Etme açıksa kopma uyarısı gelmeyebilir."
                ));
                note.add_css_class("dim-label");
                rows.append(&note);
            }
        }
    });
}

struct MeasurementSwitch {
    band: band::Band,
    waiting: Rc<Cell<bool>>,
    label: &'static str,
    setting: band::MeasurementSetting,
    current: Cell<Option<bool>>,
    feedback: gtk::Label,
    widget: glib::WeakRef<gtk::Switch>,
}

fn render_measurement_switch(
    section: &gtk::Box,
    band: band::Band,
    waiting: Rc<Cell<bool>>,
    label_text: &'static str,
    setting: band::MeasurementSetting,
    current: Option<bool>,
) {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let details = gtk::Box::new(gtk::Orientation::Vertical, 2);
    details.set_hexpand(true);
    details.append(&text(label_text));
    let feedback = text(if current.is_some() {
        tr!("Last confirmed setting", "Son onaylanan ayar")
    } else {
        tr!("Status unknown", "Durum bilinmiyor")
    });
    feedback.add_css_class("dim-label");
    details.append(&feedback);
    line.append(&details);
    let widget = gtk::Switch::builder()
        .active(current.unwrap_or(false))
        .valign(gtk::Align::Center)
        .build();
    widget.set_tooltip_text(Some(label_text));
    let control = Rc::new(MeasurementSwitch {
        band,
        waiting,
        label: label_text,
        setting,
        current: Cell::new(current),
        feedback,
        widget: widget.downgrade(),
    });
    widget.connect_state_set(move |widget, enabled| {
        let current = control.current.get();
        if enabled == current.unwrap_or(false) {
            return glib::Propagation::Stop;
        }
        if control.waiting.get() {
            widget.set_active(current.unwrap_or(false));
            control.feedback.set_text(tr!(
                "A Bluetooth operation is in progress.",
                "Bluetooth işlemi sürüyor."
            ));
        } else if current.is_some() {
            control.apply(enabled);
        } else {
            widget.set_active(false);
            let dialog = adw::AlertDialog::new(
                Some(control.label),
                Some(tr!(
                    "The band does not report this setting. Choose a state to apply.",
                    "Bileklik bu ayarın durumunu bildirmiyor. Uygulamak istediğin durumu seç."
                )),
            );
            dialog.add_responses(&[
                ("cancel", tr!("Cancel", "Vazgeç")),
                ("on", tr!("Enable", "Aç")),
                ("off", tr!("Disable", "Kapat")),
            ]);
            dialog.set_close_response("cancel");
            let choice = control.clone();
            dialog.connect_response(None, move |_, answer| match answer {
                "on" => choice.apply(true),
                "off" => choice.apply(false),
                _ => {}
            });
            dialog.present(Some(widget));
        }
        glib::Propagation::Stop
    });
    line.append(&widget);
    section.append(&line);
}

impl MeasurementSwitch {
    fn apply(self: &Rc<Self>, enabled: bool) {
        let Some(widget) = self.widget.upgrade() else {
            return;
        };
        if self.waiting.replace(true) {
            widget.set_active(self.current.get().unwrap_or(false));
            self.feedback.set_text(tr!(
                "A Bluetooth operation is in progress.",
                "Bluetooth işlemi sürüyor."
            ));
            return;
        }
        widget.set_sensitive(false);
        self.feedback.set_text(if enabled {
            tr!("Enabling…", "Açılıyor…")
        } else {
            tr!("Disabling…", "Kapatılıyor…")
        });
        let control = self.clone();
        let band = self.band.clone();
        let setting = self.setting;
        glib::spawn_future_local(async move {
            let response = gio::spawn_blocking(move || -> Result<bool> {
                let key = measurement_key(&band, setting);
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()?;
                runtime.block_on(band::set_measurement_setting(band, setting, enabled))?;
                let saved = archive_path()
                    .and_then(|path| archive::open(&path))
                    .and_then(|db| {
                        archive::set_preference(&db, &key, if enabled { "on" } else { "off" })
                    })
                    .is_ok();
                Ok(saved)
            })
            .await;
            control.waiting.set(false);
            widget.set_sensitive(true);
            let message = match response {
                Ok(Ok(saved)) => {
                    control.current.set(Some(enabled));
                    widget.set_state(enabled);
                    widget.set_active(enabled);
                    if saved {
                        tr!("Band confirmed the setting.", "Bileklik ayarı onayladı.").into()
                    } else {
                        tr!(
                            "Band confirmed the setting but it could not be saved locally.",
                            "Bileklik ayarı onayladı. Durum yerele kaydedilemedi."
                        )
                        .into()
                    }
                }
                Ok(Err(err)) => {
                    widget.set_active(control.current.get().unwrap_or(false));
                    tr_format!(
                        "Could not change setting. {err:#}",
                        "Ayar değiştirilemedi. {err:#}"
                    )
                }
                Err(_) => {
                    widget.set_active(control.current.get().unwrap_or(false));
                    tr!(
                        "Bluetooth operation stopped.",
                        "Bluetooth işlemi sonlandırıldı."
                    )
                    .into()
                }
            };
            control.feedback.set_text(&message);
        });
    }
}

fn display_key(band: &band::Band, field: &str) -> String {
    let identity = openssl::sha::sha256(band.address.to_string().as_bytes());
    format!("display.{}.{field}", hex::encode(identity))
}

fn display_row(label_text: &str, options: &[&str]) -> (gtk::Box, gtk::DropDown) {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let label = text(label_text);
    label.set_hexpand(true);
    row.append(&label);
    let dropdown = gtk::DropDown::from_strings(options);
    dropdown.set_selected(gtk::INVALID_LIST_POSITION);
    row.append(&dropdown);
    (row, dropdown)
}

fn render_display_settings(
    band: &band::Band,
    waiting: &Rc<Cell<bool>>,
    container: &gtk::Box,
    support: &band::MeasurementSupport,
) {
    if !support.date_format && !support.wear_location {
        return;
    }
    let section = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let wrist_dropdown = if support.wear_location {
        let (row, dropdown) = display_row(
            tr!("Wrist", "Takıldığı bilek"),
            &[
                tr!("Left wrist", "Sol bilek"),
                tr!("Right wrist", "Sağ bilek"),
            ],
        );
        section.append(&row);
        Some(dropdown)
    } else {
        None
    };

    let (time_dropdown, date_dropdown) = if support.date_format {
        let (time_row, time_dd) = display_row(
            tr!("Time format", "Saat biçimi"),
            &[tr!("24 hours", "24 saat"), tr!("12 hours", "12 saat")],
        );
        let (date_row, date_dd) = display_row(
            tr!("Date format", "Tarih biçimi"),
            &[
                tr!("DD.MM.YYYY", "GG.AA.YYYY"),
                tr!("YYYY/MM/DD", "YYYY/AA/GG"),
                tr!("MM/DD/YYYY", "AA/GG/YYYY"),
            ],
        );
        section.append(&time_row);
        section.append(&date_row);
        section.append(&text(tr!("Check the date order on a watch face that shows a numeric date. Some faces use their own format.", "Tarih sırasını, tarihi rakamla gösteren bir kadranda kontrol edebilirsin. Bazı kadranlar kendi biçimini kullanır.")));
        (Some(time_dd), Some(date_dd))
    } else {
        (None, None)
    };

    let feedback = text(tr!("Status unknown", "Durum bilinmiyor"));
    feedback.add_css_class("dim-label");
    section.append(&feedback);
    container.append(&section);

    let guard = Rc::new(Cell::new(false));
    let prev_wrist = Rc::new(Cell::new(gtk::INVALID_LIST_POSITION));
    let prev_time = Rc::new(Cell::new(gtk::INVALID_LIST_POSITION));
    let prev_date = Rc::new(Cell::new(gtk::INVALID_LIST_POSITION));

    let wrist_key = display_key(band, "wrist");
    let time_key = display_key(band, "time");
    let date_key = display_key(band, "date");

    {
        let (wk, tk, dk) = (wrist_key.clone(), time_key.clone(), date_key.clone());
        let (wd, td, dd) = (
            wrist_dropdown.clone(),
            time_dropdown.clone(),
            date_dropdown.clone(),
        );
        let (pw, pt, pd) = (prev_wrist.clone(), prev_time.clone(), prev_date.clone());
        let (guard, feedback) = (guard.clone(), feedback.clone());
        let check_wrist = support.wear_location;
        let check_dt = support.date_format;
        glib::spawn_future_local(async move {
            let loaded = gio::spawn_blocking(
                move || -> Result<(Option<String>, Option<String>, Option<String>)> {
                    let db = archive::open(&archive_path()?)?;
                    Ok((
                        archive::preference(&db, &wk)?,
                        archive::preference(&db, &tk)?,
                        archive::preference(&db, &dk)?,
                    ))
                },
            )
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or_default();

            let w_sel = match loaded.0.as_deref() {
                Some("left") => 0,
                Some("right") => 1,
                _ => gtk::INVALID_LIST_POSITION,
            };
            let t_sel = match loaded.1.as_deref() {
                Some("24h") => 0,
                Some("12h") => 1,
                _ => gtk::INVALID_LIST_POSITION,
            };
            let d_sel = match loaded.2.as_deref() {
                Some("dmy") => 0,
                Some("ymd") => 1,
                Some("mdy") => 2,
                _ => gtk::INVALID_LIST_POSITION,
            };

            guard.set(true);
            if let Some(ref w) = wd {
                w.set_selected(w_sel);
                pw.set(w_sel);
            }
            if let Some(ref t) = td {
                t.set_selected(t_sel);
                pt.set(t_sel);
            }
            if let Some(ref d) = dd {
                d.set_selected(d_sel);
                pd.set(d_sel);
            }
            guard.set(false);

            let all_known = (!check_wrist || w_sel != gtk::INVALID_LIST_POSITION)
                && (!check_dt
                    || (t_sel != gtk::INVALID_LIST_POSITION
                        && d_sel != gtk::INVALID_LIST_POSITION));
            if all_known {
                feedback.set_text(tr!("Last confirmed setting", "Son onaylanan ayar"));
            }
        });
    }

    if let Some(ref wrist_dd) = wrist_dropdown {
        let band = band.clone();
        let waiting = waiting.clone();
        let guard = guard.clone();
        let prev = prev_wrist.clone();
        let feedback = feedback.clone();
        let key = wrist_key;
        let all_widgets: Vec<gtk::DropDown> = [
            wrist_dropdown.clone(),
            time_dropdown.clone(),
            date_dropdown.clone(),
        ]
        .into_iter()
        .flatten()
        .collect();
        wrist_dd.connect_selected_notify(move |dd| {
            if guard.get() {
                return;
            }
            let selected = dd.selected();
            if selected == gtk::INVALID_LIST_POSITION {
                return;
            }
            if waiting.replace(true) {
                guard.set(true);
                dd.set_selected(prev.get());
                guard.set(false);
                feedback.set_text(tr!(
                    "A Bluetooth operation is in progress.",
                    "Bluetooth işlemi sürüyor."
                ));
                return;
            }
            for w in &all_widgets {
                w.set_sensitive(false);
            }
            feedback.set_text(tr!("Sending setting…", "Ayar gönderiliyor…"));
            let left = selected == 0;
            let band = band.clone();
            let key = key.clone();
            let waiting = waiting.clone();
            let guard = guard.clone();
            let prev = prev.clone();
            let feedback = feedback.clone();
            let dd = dd.clone();
            let all_widgets = all_widgets.clone();
            glib::spawn_future_local(async move {
                let res = gio::spawn_blocking(move || -> Result<bool> {
                    let runtime = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()?;
                    runtime.block_on(band::set_display_choice(
                        band,
                        band::DisplayChoice::Wrist { left },
                    ))?;
                    let saved = archive_path()
                        .and_then(|path| archive::open(&path))
                        .and_then(|db| {
                            archive::set_preference(&db, &key, if left { "left" } else { "right" })
                        })
                        .is_ok();
                    Ok(saved)
                })
                .await;
                waiting.set(false);
                for w in &all_widgets {
                    w.set_sensitive(true);
                }
                match res {
                    Ok(Ok(saved)) => {
                        prev.set(selected);
                        feedback.set_text(if saved {
                            tr!("Band confirmed the setting.", "Bileklik ayarı onayladı.")
                        } else {
                            tr!(
                                "Band confirmed the setting but it could not be saved locally.",
                                "Bileklik ayarı onayladı. Durum yerele kaydedilemedi."
                            )
                        });
                    }
                    Ok(Err(err)) => {
                        guard.set(true);
                        dd.set_selected(prev.get());
                        guard.set(false);
                        feedback.set_text(&tr_format!(
                            "Could not change setting. {err:#}",
                            "Ayar değiştirilemedi. {err:#}"
                        ));
                    }
                    Err(_) => {
                        guard.set(true);
                        dd.set_selected(prev.get());
                        guard.set(false);
                        feedback.set_text(tr!(
                            "Bluetooth operation stopped.",
                            "Bluetooth işlemi sonlandırıldı."
                        ));
                    }
                }
            });
        });
    }

    if let (Some(time_dd), Some(date_dd)) = (time_dropdown.clone(), date_dropdown.clone()) {
        let all_widgets: Vec<gtk::DropDown> = [
            wrist_dropdown.clone(),
            Some(time_dd.clone()),
            Some(date_dd.clone()),
        ]
        .into_iter()
        .flatten()
        .collect();
        for (is_time, active_dd) in [(true, &time_dd), (false, &date_dd)] {
            let band = band.clone();
            let waiting = waiting.clone();
            let guard = guard.clone();
            let prev_t = prev_time.clone();
            let prev_d = prev_date.clone();
            let time_dd = time_dd.clone();
            let date_dd = date_dd.clone();
            let feedback = feedback.clone();
            let tk = time_key.clone();
            let dk = date_key.clone();
            let all_widgets = all_widgets.clone();
            active_dd.connect_selected_notify(move |dd| {
                if guard.get() {
                    return;
                }
                let selected = dd.selected();
                if selected == gtk::INVALID_LIST_POSITION {
                    return;
                }
                let prev_cell = if is_time { &prev_t } else { &prev_d };
                if waiting.replace(true) {
                    guard.set(true);
                    dd.set_selected(prev_cell.get());
                    guard.set(false);
                    feedback.set_text(tr!(
                        "A Bluetooth operation is in progress.",
                        "Bluetooth işlemi sürüyor."
                    ));
                    return;
                }
                for w in &all_widgets {
                    w.set_sensitive(false);
                }
                feedback.set_text(tr!("Sending setting…", "Ayar gönderiliyor…"));

                let t_sel = time_dd.selected();
                let d_sel = date_dd.selected();
                let hours24 = t_sel != 1;
                let date_order = match d_sel {
                    1 => band::DateOrder::YearFirst,
                    2 => band::DateOrder::MonthFirst,
                    _ => band::DateOrder::DayFirst,
                };
                let time_val = if hours24 { "24h" } else { "12h" };
                let date_val = match date_order {
                    band::DateOrder::DayFirst => "dmy",
                    band::DateOrder::YearFirst => "ymd",
                    band::DateOrder::MonthFirst => "mdy",
                };

                let band = band.clone();
                let tk = tk.clone();
                let dk = dk.clone();
                let waiting = waiting.clone();
                let guard = guard.clone();
                let prev_t = prev_t.clone();
                let prev_d = prev_d.clone();
                let feedback = feedback.clone();
                let dd = dd.clone();
                let all_widgets = all_widgets.clone();
                glib::spawn_future_local(async move {
                    let res = gio::spawn_blocking(move || -> Result<bool> {
                        let runtime = tokio::runtime::Builder::new_current_thread()
                            .enable_all()
                            .build()?;
                        runtime.block_on(band::set_display_choice(
                            band,
                            band::DisplayChoice::DateTime {
                                date: date_order,
                                hours24,
                            },
                        ))?;
                        let saved = archive_path()
                            .and_then(|path| archive::open(&path))
                            .and_then(|db| {
                                archive::set_preference(&db, &tk, time_val)?;
                                archive::set_preference(&db, &dk, date_val)
                            })
                            .is_ok();
                        Ok(saved)
                    })
                    .await;
                    waiting.set(false);
                    for w in &all_widgets {
                        w.set_sensitive(true);
                    }
                    match res {
                        Ok(Ok(saved)) => {
                            if is_time {
                                prev_t.set(selected);
                            } else {
                                prev_d.set(selected);
                            }
                            feedback.set_text(if saved {
                                tr!("Band confirmed the setting.", "Bileklik ayarı onayladı.")
                            } else {
                                tr!(
                                    "Band confirmed the setting but it could not be saved locally.",
                                    "Bileklik ayarı onayladı. Durum yerele kaydedilemedi."
                                )
                            });
                        }
                        Ok(Err(err)) => {
                            let prev_val = if is_time { prev_t.get() } else { prev_d.get() };
                            guard.set(true);
                            dd.set_selected(prev_val);
                            guard.set(false);
                            feedback.set_text(&tr_format!(
                                "Could not change setting. {err:#}",
                                "Ayar değiştirilemedi. {err:#}"
                            ));
                        }
                        Err(_) => {
                            let prev_val = if is_time { prev_t.get() } else { prev_d.get() };
                            guard.set(true);
                            dd.set_selected(prev_val);
                            guard.set(false);
                            feedback.set_text(tr!(
                                "Bluetooth operation stopped.",
                                "Bluetooth işlemi sonlandırıldı."
                            ));
                        }
                    }
                });
            });
        }
    }
}

fn spin_row(
    label_text: &str,
    min: f64,
    max: f64,
    step: f64,
    default: f64,
) -> (gtk::Box, gtk::SpinButton) {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let label = text(label_text);
    label.set_hexpand(true);
    row.append(&label);
    let spin = gtk::SpinButton::with_range(min, max, step);
    spin.set_value(default);
    row.append(&spin);
    (row, spin)
}

fn zone_key(band: &band::Band) -> String {
    let identity = openssl::sha::sha256(band.address.to_string().as_bytes());
    format!("heart_rate_zones.{}", hex::encode(identity))
}

fn zone_custom_key(band: &band::Band) -> String {
    let identity = openssl::sha::sha256(band.address.to_string().as_bytes());
    format!("heart_rate_zones_custom.{}", hex::encode(identity))
}

fn age_based_zones(db: &rusqlite::Connection) -> band::HeartRateZonesConfig {
    archive::preference(db, "profile.birth")
        .ok()
        .flatten()
        .and_then(|s| chrono::NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok())
        .and_then(|birth| chrono::Local::now().date_naive().years_since(birth))
        .and_then(|years| u8::try_from(years).ok())
        .filter(|&age| (5..=120).contains(&age))
        .map(band::HeartRateZonesConfig::for_age)
        .unwrap_or_default()
}

fn effective_heart_rate_zones(
    db: &rusqlite::Connection,
    band: &band::Band,
) -> band::HeartRateZonesConfig {
    let custom = archive::preference(db, &zone_custom_key(band))
        .ok()
        .flatten()
        .is_some_and(|v| v == "on");
    if custom
        && let Some(saved) = archive::preference(db, &zone_key(band))
            .ok()
            .flatten()
            .and_then(|json| serde_json::from_str::<band::HeartRateZonesConfig>(&json).ok())
        && saved.validate().is_ok()
    {
        return saved;
    }
    age_based_zones(db)
}

fn render_heart_rate_zones(
    band: &band::Band,
    waiting: &Rc<Cell<bool>>,
    container: &gtk::Box,
    support: &band::MeasurementSupport,
) {
    if !support.hr_zones {
        return;
    }
    let pref_key = zone_key(band);
    let custom_key = zone_custom_key(band);
    let (is_custom, saved) = archive_path()
        .ok()
        .and_then(|path| archive::open(&path).ok())
        .map(|db| {
            let custom = archive::preference(&db, &custom_key)
                .ok()
                .flatten()
                .is_some_and(|v| v == "on");
            let cfg = effective_heart_rate_zones(&db, band);
            (custom, cfg)
        })
        .unwrap_or_else(|| (false, band::HeartRateZonesConfig::default()));

    let custom_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let custom_label = text(tr!("Edit manually", "Elle düzenle"));
    custom_label.set_hexpand(true);
    let custom_switch = gtk::Switch::new();
    custom_switch.set_active(is_custom);
    custom_switch.set_valign(gtk::Align::Center);
    custom_row.append(&custom_label);
    custom_row.append(&custom_switch);
    container.append(&custom_row);

    let summary = text(&tr_format!(
        "Automatic from profile age · Warm-up {}–{}, Fat-burning {}–{}, Aerobic {}–{}, Anaerobic {}–{}, Extreme {}–{} bpm (sent on every sync).",
        "Profil yaşına göre otomatik · Isınma {}–{}, Yağ yakımı {}–{}, Aerobik {}–{}, Anaerobik {}–{}, Maksimum {}–{} atım/dk (her eşitlemede gönderilir).",
        saved.zone1,
        saved.zone2.saturating_sub(1),
        saved.zone2,
        saved.zone3.saturating_sub(1),
        saved.zone3,
        saved.zone4.saturating_sub(1),
        saved.zone4,
        saved.zone5.saturating_sub(1),
        saved.zone5,
        saved.max_hr
    ));
    summary.add_css_class("dim-label");
    summary.set_visible(!is_custom);
    container.append(&summary);

    let manual_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    manual_box.set_visible(is_custom);
    container.append(&manual_box);

    let warn_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let warn_label = text(tr!("High heart rate warning", "Yüksek nabız uyarısı"));
    warn_label.set_hexpand(true);
    let warn_switch = gtk::Switch::new();
    warn_switch.set_active(saved.warning_enabled);
    warn_switch.set_valign(gtk::Align::Center);
    warn_row.append(&warn_label);
    warn_row.append(&warn_switch);
    manual_box.append(&warn_row);

    let spin_row = |label: &str, value: u8, min: f64, max: f64| {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let title = text(label);
        title.set_hexpand(true);
        let spin = gtk::SpinButton::with_range(min, max, 1.0);
        spin.set_value(f64::from(value));
        row.append(&title);
        row.append(&spin);
        manual_box.append(&row);
        spin
    };

    let limit_spin = spin_row(
        tr!("Warning threshold (bpm)", "Uyarı eşiği (atım/dk)"),
        saved.warning_limit,
        100.0,
        220.0,
    );
    let z1_spin = spin_row(
        tr!("Zone 1 · Warm-up (bpm)", "Bölge 1 · Isınma (atım/dk)"),
        saved.zone1,
        40.0,
        200.0,
    );
    let z2_spin = spin_row(
        tr!(
            "Zone 2 · Fat-burning (bpm)",
            "Bölge 2 · Yağ yakımı (atım/dk)"
        ),
        saved.zone2,
        45.0,
        205.0,
    );
    let z3_spin = spin_row(
        tr!("Zone 3 · Aerobic (bpm)", "Bölge 3 · Aerobik (atım/dk)"),
        saved.zone3,
        50.0,
        210.0,
    );
    let z4_spin = spin_row(
        tr!("Zone 4 · Anaerobic (bpm)", "Bölge 4 · Anaerobik (atım/dk)"),
        saved.zone4,
        55.0,
        215.0,
    );
    let z5_spin = spin_row(
        tr!("Zone 5 · Extreme (bpm)", "Bölge 5 · Maksimum (atım/dk)"),
        saved.zone5,
        60.0,
        219.0,
    );
    let max_spin = spin_row(
        tr!("Maximum heart rate (bpm)", "Maksimum nabız (atım/dk)"),
        saved.max_hr,
        100.0,
        220.0,
    );

    let feedback = text("");
    feedback.add_css_class("dim-label");
    let actions_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let send = gtk::Button::with_label(tr!(
        "Apply heart rate zones",
        "Nabız bölgelerini bilekliğe gönder"
    ));
    send.add_css_class("suggested-action");
    let reset = gtk::Button::with_label(tr!("Reset to defaults", "Varsayılana sıfırla"));
    {
        let manual_box = manual_box.clone();
        let summary = summary.clone();
        let reset = reset.clone();
        let custom_key = custom_key.clone();
        let warn_switch = warn_switch.clone();
        let limit_spin = limit_spin.clone();
        let z1_spin = z1_spin.clone();
        let z2_spin = z2_spin.clone();
        let z3_spin = z3_spin.clone();
        let z4_spin = z4_spin.clone();
        let z5_spin = z5_spin.clone();
        let max_spin = max_spin.clone();
        custom_switch.connect_active_notify(move |sw| {
            let active = sw.is_active();
            manual_box.set_visible(active);
            reset.set_visible(active);
            summary.set_visible(!active);
            if !active {
                let defaults = archive_path()
                    .ok()
                    .and_then(|path| archive::open(&path).ok())
                    .map(|db| {
                        let _ = archive::set_preference(&db, &custom_key, "off");
                        age_based_zones(&db)
                    })
                    .unwrap_or_default();
                warn_switch.set_active(defaults.warning_enabled);
                limit_spin.set_value(f64::from(defaults.warning_limit));
                z1_spin.set_value(f64::from(defaults.zone1));
                z2_spin.set_value(f64::from(defaults.zone2));
                z3_spin.set_value(f64::from(defaults.zone3));
                z4_spin.set_value(f64::from(defaults.zone4));
                z5_spin.set_value(f64::from(defaults.zone5));
                max_spin.set_value(f64::from(defaults.max_hr));
            }
        });
    }
    reset.set_visible(is_custom);
    {
        let warn_switch = warn_switch.clone();
        let limit_spin = limit_spin.clone();
        let z1_spin = z1_spin.clone();
        let z2_spin = z2_spin.clone();
        let z3_spin = z3_spin.clone();
        let z4_spin = z4_spin.clone();
        let z5_spin = z5_spin.clone();
        let max_spin = max_spin.clone();
        let feedback = feedback.clone();
        reset.connect_clicked(move |_| {
            let defaults = archive_path()
                .ok()
                .and_then(|path| archive::open(&path).ok())
                .map(|db| age_based_zones(&db))
                .unwrap_or_default();
            warn_switch.set_active(defaults.warning_enabled);
            limit_spin.set_value(f64::from(defaults.warning_limit));
            z1_spin.set_value(f64::from(defaults.zone1));
            z2_spin.set_value(f64::from(defaults.zone2));
            z3_spin.set_value(f64::from(defaults.zone3));
            z4_spin.set_value(f64::from(defaults.zone4));
            z5_spin.set_value(f64::from(defaults.zone5));
            max_spin.set_value(f64::from(defaults.max_hr));
            feedback.set_text(tr!(
                "Restored default values. Press Apply to send them to the band.",
                "Varsayılan değerler geri yüklendi. Bilekliğe göndermek için uygula düğmesine bas."
            ));
        });
    }
    let band = band.clone();
    let waiting = waiting.clone();
    let transport = band::HeartRateZonesTransport::from_support(support);
    let feedback_click = feedback.clone();
    send.connect_clicked(move |button| {
        if waiting.replace(true) {
            return;
        }
        let config = band::HeartRateZonesConfig {
            warning_enabled: warn_switch.is_active(),
            warning_limit: limit_spin.value().round() as u8,
            zone1: z1_spin.value().round() as u8,
            zone2: z2_spin.value().round() as u8,
            zone3: z3_spin.value().round() as u8,
            zone4: z4_spin.value().round() as u8,
            zone5: z5_spin.value().round() as u8,
            max_hr: max_spin.value().round() as u8,
        };
        if let Err(err) = config.validate() {
            waiting.set(false);
            feedback_click.set_text(&format!("{err:#}"));
            return;
        }
        button.set_sensitive(false);
        feedback_click.set_text(tr!(
            "Sending heart rate zones…",
            "Nabız bölgeleri gönderiliyor…"
        ));
        let (band, waiting, button, feedback, pref_key, custom_key, is_custom_now) = (
            band.clone(),
            waiting.clone(),
            button.clone(),
            feedback_click.clone(),
            pref_key.clone(),
            custom_key.clone(),
            custom_switch.is_active(),
        );
        glib::spawn_future_local(async move {
            let response = gio::spawn_blocking(move || -> Result<bool> {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()?;
                runtime.block_on(band::send_heart_rate_zones(band, config, transport))?;
                let saved = archive_path()
                    .and_then(|path| archive::open(&path))
                    .and_then(|db| {
                        archive::set_preference(
                            &db,
                            &custom_key,
                            if is_custom_now { "on" } else { "off" },
                        )?;
                        let json = serde_json::to_string(&config)?;
                        archive::set_preference(&db, &pref_key, &json)
                    })
                    .is_ok();
                Ok(saved)
            })
            .await;
            waiting.set(false);
            button.set_sensitive(true);
            match response {
                Ok(Ok(true)) => feedback.set_text(tr!(
                    "Heart rate zones updated on the band.",
                    "Nabız bölgeleri bileklikte güncellendi."
                )),
                Ok(Ok(false)) => feedback.set_text(tr!(
                    "Sent to the band, but could not save locally.",
                    "Bilekliğe gönderildi ancak yerelde kaydedilemedi."
                )),
                Ok(Err(err)) => feedback.set_text(&tr_format!(
                    "Could not update heart rate zones. {err:#}",
                    "Nabız bölgeleri güncellenemedi. {err:#}"
                )),
                Err(_) => feedback.set_text(tr!(
                    "Heart rate zone update stopped.",
                    "Nabız bölgesi güncellemesi sonlandırıldı."
                )),
            }
        });
    });
    actions_row.append(&send);
    actions_row.append(&reset);
    container.append(&actions_row);
    container.append(&feedback);
}

fn render_profile_settings(
    ui: &Rc<Ui>,
    band: &band::Band,
    waiting: &Rc<Cell<bool>>,
    container: &gtk::Box,
    support: &band::MeasurementSupport,
) {
    if !support.user_profile && !support.step_goal {
        return;
    }
    let section = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let current_year = Local::now().year().max(2026);
    let (height_spin, weight_spin, day_spin, month_spin, year_spin, gender_dd) = if support
        .user_profile
    {
        let (h_row, h_spin) = spin_row(tr!("Height (cm)", "Boy (cm)"), 100.0, 230.0, 1.0, 175.0);
        let (w_row, w_spin) = spin_row(tr!("Weight (kg)", "Kilo (kg)"), 30.0, 200.0, 1.0, 70.0);
        let birth_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let birth_label = text(tr!("Date of birth", "Doğum tarihi"));
        birth_label.set_hexpand(true);
        birth_row.append(&birth_label);
        let d_spin = gtk::SpinButton::with_range(1.0, 31.0, 1.0);
        d_spin.set_value(1.0);
        let m_spin = gtk::SpinButton::with_range(1.0, 12.0, 1.0);
        m_spin.set_value(1.0);
        let y_spin = gtk::SpinButton::with_range(1920.0, f64::from(current_year), 1.0);
        y_spin.set_value(1990.0);
        birth_row.append(&d_spin);
        birth_row.append(&m_spin);
        birth_row.append(&y_spin);

        let (g_row, g_dd) = display_row(
            tr!("Gender", "Cinsiyet"),
            &[
                tr!("Male", "Erkek"),
                tr!("Female", "Kadın"),
                tr!("Prefer not to say", "Belirtmek istemiyorum"),
            ],
        );
        g_dd.set_selected(2);

        section.append(&h_row);
        section.append(&w_row);
        section.append(&birth_row);
        section.append(&g_row);
        (
            Some(h_spin),
            Some(w_spin),
            Some(d_spin),
            Some(m_spin),
            Some(y_spin),
            Some(g_dd),
        )
    } else {
        (None, None, None, None, None, None)
    };

    let goal_spin = if support.step_goal {
        let (goal_row, g_spin) = spin_row(
            tr!("Daily step goal", "Günlük adım hedefi"),
            1000.0,
            50000.0,
            500.0,
            10000.0,
        );
        section.append(&goal_row);
        Some(g_spin)
    } else {
        None
    };

    let action_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let feedback = text("");
    feedback.add_css_class("dim-label");
    feedback.set_hexpand(true);
    let scope = gtk::DropDown::from_strings(&[
        tr!("Step goal only", "Yalnızca adım hedefi"),
        tr!("Profile only", "Yalnızca kişisel bilgiler"),
        tr!("Send both", "İkisini de gönder"),
    ]);
    if support.user_profile && support.step_goal {
        action_row.append(&scope);
    }
    let send_btn = gtk::Button::with_label(tr!("Send to band", "Bilekliğe gönder"));
    action_row.append(&feedback);
    action_row.append(&send_btn);
    section.append(&action_row);
    container.append(&section);

    {
        section.set_sensitive(false);
        let section = section.clone();
        #[derive(Default)]
        struct LoadedProfile {
            height: Option<String>,
            weight: Option<String>,
            birth: Option<String>,
            gender: Option<String>,
            goal: Option<String>,
        }
        let (hs, ws, ds, ms, ys, gd, gs) = (
            height_spin.clone(),
            weight_spin.clone(),
            day_spin.clone(),
            month_spin.clone(),
            year_spin.clone(),
            gender_dd.clone(),
            goal_spin.clone(),
        );
        glib::spawn_future_local(async move {
            let loaded = gio::spawn_blocking(move || -> Result<LoadedProfile> {
                let db = archive::open(&archive_path()?)?;
                Ok(LoadedProfile {
                    height: archive::preference(&db, "profile.height_cm")?,
                    weight: archive::preference(&db, "profile.weight_kg")?,
                    birth: archive::preference(&db, "profile.birth_date")?,
                    gender: archive::preference(&db, "profile.gender")?,
                    goal: archive::preference(&db, "profile.step_goal")?,
                })
            })
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or_default();

            section.set_sensitive(true);
            if let (Some(h), Some(val)) = (hs, loaded.height.and_then(|s| s.parse::<f64>().ok())) {
                h.set_value(val);
            }
            if let (Some(w), Some(val)) = (ws, loaded.weight.and_then(|s| s.parse::<f64>().ok())) {
                w.set_value(val);
            }
            if let (Some(ds), Some(ms), Some(ys), Some(date_str)) = (ds, ms, ys, loaded.birth)
                && let Ok(date) = chrono::NaiveDate::parse_from_str(&date_str, "%Y-%m-%d")
            {
                ds.set_value(f64::from(date.day()));
                ms.set_value(f64::from(date.month()));
                ys.set_value(f64::from(date.year()));
            }
            if let Some(gd) = gd {
                let sel = match loaded.gender.as_deref() {
                    Some("male") => 0,
                    Some("female") => 1,
                    _ => 2,
                };
                gd.set_selected(sel);
            }
            if let (Some(gs), Some(val)) = (gs, loaded.goal.and_then(|s| s.parse::<f64>().ok())) {
                gs.set_value(val);
            }
        });
    }

    let band = band.clone();
    let waiting = waiting.clone();
    let can_info = support.user_profile;
    let precision_weight = support.precision_weight;
    let can_goal = support.step_goal;
    let weak = Rc::downgrade(ui);
    send_btn.connect_clicked(move |btn| {
        let send_info = can_info && (!can_goal || scope.selected() != 0);
        let send_goal = can_goal && (!can_info || scope.selected() != 1);
        let weak = weak.clone();
        let today = Local::now().date_naive();
        let (height_cm, weight_kg, birth, gender) = if send_info {
            let h = height_spin.as_ref().map_or(175, |s| s.value_as_int()) as u8;
            let w = weight_spin.as_ref().map_or(70, |s| s.value_as_int()) as u8;
            let d = day_spin.as_ref().map_or(1, |s| s.value_as_int()) as u32;
            let m = month_spin.as_ref().map_or(1, |s| s.value_as_int()) as u32;
            let y = year_spin.as_ref().map_or(1990, |s| s.value_as_int());
            let Some(date) = chrono::NaiveDate::from_ymd_opt(y, m, d) else {
                feedback.set_text(tr!(
                    "Enter a valid date of birth.",
                    "Geçerli bir doğum tarihi gir."
                ));
                return;
            };
            let mut age = today.year() - date.year();
            if (today.month(), today.day()) < (date.month(), date.day()) {
                age -= 1;
            }
            if !(5..=120).contains(&age) {
                feedback.set_text(tr!(
                    "Age must be between 5 and 120 years.",
                    "Doğum tarihi 5–120 yaş aralığında olmalıdır."
                ));
                return;
            }
            let g = match gender_dd.as_ref().map(|dd| dd.selected()) {
                Some(0) => band::Gender::Male,
                Some(1) => band::Gender::Female,
                _ => band::Gender::Unknown,
            };
            (h, w, date, g)
        } else {
            (
                175,
                70,
                chrono::NaiveDate::from_ymd_opt(1990, 1, 1).unwrap(),
                band::Gender::Unknown,
            )
        };
        let step_goal = goal_spin
            .as_ref()
            .map_or(10_000, |s| s.value_as_int().max(1000) as u32);
        let profile = band::UserProfile {
            height_cm,
            weight_kg,
            precision_weight,
            birth,
            gender,
            step_goal,
        };

        if waiting.replace(true) {
            feedback.set_text(tr!(
                "A Bluetooth operation is in progress.",
                "Bluetooth işlemi sürüyor."
            ));
            return;
        }
        btn.set_sensitive(false);
        feedback.set_text(tr!("Sending to band…", "Bilekliğe gönderiliyor…"));

        let band = band.clone();
        let waiting = waiting.clone();
        let feedback = feedback.clone();
        let btn = btn.clone();
        glib::spawn_future_local(async move {
            let res = gio::spawn_blocking(move || -> Result<bool> {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()?;
                runtime.block_on(band::send_profile(band, profile, send_info, send_goal))?;
                let saved = archive_path()
                    .and_then(|path| archive::open(&path))
                    .and_then(|db| {
                        if send_info {
                            archive::set_preference(
                                &db,
                                "profile.height_cm",
                                &profile.height_cm.to_string(),
                            )?;
                            archive::set_preference(
                                &db,
                                "profile.weight_kg",
                                &profile.weight_kg.to_string(),
                            )?;
                            archive::set_preference(
                                &db,
                                "profile.birth_date",
                                &profile.birth.format("%Y-%m-%d").to_string(),
                            )?;
                            let g_str = match profile.gender {
                                band::Gender::Male => "male",
                                band::Gender::Female => "female",
                                band::Gender::Unknown => "unknown",
                            };
                            archive::set_preference(&db, "profile.gender", g_str)?;
                        }
                        if send_goal {
                            archive::set_preference(
                                &db,
                                "profile.step_goal",
                                &profile.step_goal.to_string(),
                            )?;
                        }
                        Ok(())
                    })
                    .is_ok();
                Ok(saved)
            })
            .await;
            waiting.set(false);
            btn.set_sensitive(true);
            match res {
                Ok(Ok(saved)) => {
                    if saved
                        && send_goal
                        && let Some(ui) = weak.upgrade()
                    {
                        refresh(&ui);
                    }
                    feedback.set_text(if saved {
                        match (send_info, send_goal) {
                            (true, true) => tr!(
                                "Band confirmed profile and goal.",
                                "Bileklik kişisel bilgileri ve hedefi onayladı."
                            ),
                            (true, _) => tr!(
                                "Band confirmed profile.",
                                "Bileklik kişisel bilgileri onayladı."
                            ),
                            _ => tr!(
                                "Band confirmed step goal.",
                                "Bileklik adım hedefini onayladı."
                            ),
                        }
                    } else {
                        tr!(
                            "Band confirmed the change but preferences could not be saved locally.",
                            "Bileklik onayladı. Tercihler yerele kaydedilemedi."
                        )
                    });
                }
                Ok(Err(err)) => {
                    feedback.set_text(&tr_format!(
                        "Could not send profile data. {err:#}",
                        "Bilgiler gönderilemedi. {err:#}"
                    ));
                }
                Err(_) => {
                    feedback.set_text(tr!(
                        "Bluetooth operation stopped.",
                        "Bluetooth işlemi sonlandırıldı."
                    ));
                }
            }
        });
    });
}

fn select_sync_target(ui: &Rc<Ui>, target: BandSync) {
    if ui.sync_target.borrow().is_some() {
        ui.bar.reset_target();
        ui.measurement.set_text("");
        dashboard::update_battery(&ui.battery, None);
    }
    if ui.auth_failure.get() != Some(target.band.address) {
        ui.auth_failure.set(None);
    }
    ui.sync_target.replace(Some(target));
    ui.set_sync_sensitive(true);
    if !ui.settings.borrow().pause_reconnect
        && ui.phone.borrow().is_none()
        && ui.auth_failure.get().is_none()
    {
        request_sync(ui, SyncRequest::All);
    }
}

fn request_sync(ui: &Rc<Ui>, request: SyncRequest) {
    if ui.phone.borrow().is_some() {
        if let Some(action) = iphone::sync_action(request) {
            iphone::send(ui, action);
        }
        return;
    }
    ui.auth_failure.set(None);
    ui.pending_sync.set(Some(request));
    schedule_pending_work(ui);
}

fn schedule_pending_work(ui: &Rc<Ui>) {
    if !ui.device_busy.get() {
        start_pending_sync(ui);
        return;
    }
    if ui.waiting_for_bluetooth.replace(true) {
        return;
    }
    let weak = Rc::downgrade(ui);
    glib::timeout_add_local(Duration::from_millis(250), move || {
        let Some(ui) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        if ui.device_busy.get() {
            return glib::ControlFlow::Continue;
        }
        ui.waiting_for_bluetooth.set(false);
        start_pending_sync(&ui);
        glib::ControlFlow::Break
    });
}

fn start_pending_sync(ui: &Rc<Ui>) {
    if ui.phone.borrow().is_some() || ui.device_busy.get() {
        return;
    }
    let Some(target) = ui.sync_target.borrow().clone() else {
        return;
    };
    let selection = ui.pending_weather_location.take();
    if let Some(selection) = selection {
        start_city_weather_update(ui, target, selection);
        return;
    }
    if ui.busy.get() {
        return;
    }
    let Some(current) = ui.archive.borrow().clone() else {
        return;
    };
    let Some(request) = ui.pending_sync.take() else {
        return;
    };
    ui.busy.set(true);
    ui.device_busy.set(true);
    ui.set_sync_sensitive(false);
    let progress = match request {
        SyncRequest::All => {
            tr!(
                "Syncing health records, time, alarms and watch faces…",
                "Bileklik eşitleniyor. Sağlık verileri, saat, alarmlar ve kadranlar okunuyor…"
            )
        }
        SyncRequest::Health(_, label) => label,
    };
    target.result.set_text(progress);
    ui.status.set_text(progress);
    let ui = ui.clone();
    let band = target.band.clone();
    glib::spawn_future_local(async move {
        let response = gio::spawn_blocking(move || -> Result<_> {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            let zones = zone_key(&band);
            let all = match request {
                SyncRequest::All => {
                    let directory = current.path.parent().context(tr!(
                        "Weather folder not found.",
                        "Hava durumu klasörü bulunamadı."
                    ))?;
                    let (weather, weather_error) = weather::for_sync(directory, None)
                        .unwrap_or_else(|err| {
                            (
                                None,
                                Some(tr_format!(
                                    "Could not read weather. {err:#}",
                                    "Hava durumu okunamadı. {err:#}"
                                )),
                            )
                        });
                    let reconnect = !band::connected() || band::session_expired();
                    let mut all = runtime.block_on(band::sync_all(band.clone(), weather))?;
                    all.warnings.extend(weather_error);
                    if let Some(support) = all.features.as_ref().map(|f| &f.measurement_support)
                        && let Ok(db) = archive::open(&current.path)
                    {
                        if support.hr_zones {
                            let config = effective_heart_rate_zones(&db, &band);
                            let transport = band::HeartRateZonesTransport::from_support(support);
                            if let Err(err) = runtime.block_on(band::send_heart_rate_zones(
                                band.clone(),
                                config,
                                transport,
                            )) {
                                all.warnings.push(tr_format!(
                                    "Could not sync heart rate zones. {err:#}",
                                    "Nabız bölgeleri eşitlenemedi. {err:#}"
                                ));
                            }
                        }
                        if reconnect {
                            use band::MeasurementSetting::*;
                            let saved_switches = [
                                (TruSleep, support.trusleep),
                                (AutoHeartRate, support.auto_hr),
                                (AutoSpo2, support.auto_spo2),
                                (AutoStress, support.auto_stress),
                                (ActivityReminder, support.activity_reminder),
                                (ActivateOnLift, support.activate_on_lift),
                                (DoNotDisturb, support.dnd),
                                (RotateWrist, support.rotate_wrist),
                                (DisconnectAlert, support.disconnect_alert),
                                (DndNotWorn, support.dnd_not_worn),
                            ];
                            for (setting, supported) in saved_switches {
                                if !supported {
                                    continue;
                                }
                                let key = measurement_key(&band, setting);
                                if let Ok(Some(value)) = archive::preference(&db, &key)
                                    && matches!(value.as_str(), "on" | "off")
                                    && let Err(err) =
                                        runtime.block_on(band::set_measurement_setting(
                                            band.clone(),
                                            setting,
                                            value == "on",
                                        ))
                                {
                                    all.warnings.push(tr_format!(
                                        "Could not reapply saved band setting. {err:#}",
                                        "Kayıtlı bileklik ayarı yenilenemedi. {err:#}"
                                    ));
                                }
                            }
                        }
                    }
                    all
                }
                SyncRequest::Health(kind, _) => band::SyncAllResult {
                    records: runtime.block_on(band::sync(band, kind))?,
                    ..Default::default()
                },
            };
            let mut db = archive::open(&current.path)?;
            let count = archive::save_activity(&mut db, &all.records)?;
            if let Some(record) = all.records.iter().find(|r| workout::is_workout(r)) {
                archive::set_preference(&db, &format!("workout_zones.{}", record.source), &zones)?;
            }
            let mut message = tr_format!(
                "Read {} health records, added or updated {count}.",
                "{} sağlık kaydı okundu, {count} kayıt eklendi veya güncellendi.",
                all.records.len()
            );
            if let SyncRequest::Health(_, name) = request {
                message = format!("{name} · {message}");
            }
            if let Some(features) = &all.features {
                message.push_str(&tr_format!(
                    " Read {} alarms and {} watch faces.",
                    " {} alarm ve {} kadran okundu.",
                    features.alarms.len(),
                    features.watchfaces.len()
                ));
            }
            if let Some(battery) = all.battery {
                message.push_str(&tr_format!(" Battery {battery}%.", " Pil %{battery}."));
            }
            if let Some(firmware) = all.firmware {
                message.push_str(&tr_format!(" Firmware {firmware}.", " Yazılım {firmware}."));
            }
            if all.weather_synced {
                message.push_str(tr!(" Weather sent.", " Hava durumu gönderildi."));
            }
            for warning in all.warnings {
                message.push(' ');
                message.push_str(&warning);
            }
            match auto_backup(&db) {
                Ok(true) => {
                    message.push_str(tr!(" Encrypted backup created.", " Şifreli yedek alındı."))
                }
                Ok(false) => {}
                Err(error) => message.push_str(&tr_format!(
                    " Automatic backup failed. {error}",
                    " Otomatik yedek alınamadı. {error}"
                )),
            }
            Ok((message, all.features, all.battery))
        })
        .await;
        ui.device_busy.set(false);
        ui.busy.set(false);
        ui.set_sync_sensitive(true);
        ui.bar.finish(matches!(&response, Ok(Ok(_))));
        let message = match response {
            Ok(Ok((message, features, battery))) => {
                if let Some(level) = battery
                    && ui
                        .sync_target
                        .borrow()
                        .as_ref()
                        .is_some_and(|s| s.band.address == target.band.address)
                {
                    ui.bar.battery.set(Some(level));
                    dashboard::update_battery(&ui.battery, Some(level));
                }
                if let Some(features) = features
                    && ui
                        .sync_target
                        .borrow()
                        .as_ref()
                        .is_some_and(|selected| selected.band.address == target.band.address)
                    && ui.phone.borrow().is_none()
                    && ui.pending_weather_location.borrow().is_none()
                {
                    render_device_features(&ui, &target, features);
                }
                message
            }
            Ok(Err(_)) if ui.auth_failure.get() == Some(target.band.address) => {
                iphone::auth_message().into()
            }
            Ok(Err(error)) => tr_format!(
                "Band sync failed. {error:#}",
                "Bileklik eşitlenemedi. {error:#}"
            ),
            Err(_) => tr!("Sync stopped.", "Eşitleme işlemi sonlandırıldı.").into(),
        };
        target.result.set_text(&message);
        ui.status.set_text(&message);
        refresh(&ui);
        start_pending_sync(&ui);
    });
}

fn refresh(ui: &Rc<Ui>) {
    let Some(current) = ui.archive.borrow().clone() else {
        return;
    };
    if ui.busy.get() {
        return;
    }
    let days = [1, 7, 30, 365].get(ui.history.selected() as usize).copied();
    let start = days
        .and_then(|days| {
            let day = Local::now()
                .date_naive()
                .checked_sub_days(chrono::Days::new(days - 1))?;
            day.and_hms_opt(0, 0, 0)?
                .and_local_timezone(Local)
                .earliest()
                .map(|date| date.timestamp())
        })
        .unwrap_or(i64::MIN);
    threaded(
        ui,
        move || {
            let db = archive::open(&current.path)?;
            let now = Local::now();
            let end = now.timestamp() + 1;
            let mut rows = archive::display_records(&db, start, end)?;
            crate::history::normalize_sleep(&mut rows, start, end);
            let goal = archive::preference(&db, "profile.step_goal")?.and_then(|s| s.parse().ok());
            let total = archive::record_count(&db)?;
            // The hourly history filter clips yesterday's part of an overnight session.
            let mut recent_rows;
            let samples = if days == Some(1) {
                let recent = end - 8 * 86400;
                recent_rows = archive::display_records(&db, recent, end)?;
                history::normalize_sleep(&mut recent_rows, recent, end);
                &recent_rows
            } else {
                &rows
            };
            let summary = history::dashboard_summary(samples, now.date_naive(), goal);
            let values = bar::readings(samples, now.date_naive(), &summary);
            let sessions = workout::sessions(&rows, |source| {
                let key = archive::preference(&db, &format!("workout_zones.{source}")).ok()??;
                let json = archive::preference(&db, &key).ok()??;
                serde_json::from_str(&json).ok()
            });
            Ok((rows, total, summary, values, sessions))
        },
        move |ui, (rows, total, summary, values, sessions)| {
            ui.bar.update(values);
            let expected = [1, 7, 30, 365].get(ui.history.selected() as usize).copied();
            if expected != days {
                refresh(ui);
                return;
            }
            dashboard::render(ui, &summary, total);
            populate(ui, rows, sessions);
        },
    );
}

fn details(parent: &gtk::Box, title: &str, content: &str) {
    let expander = gtk::Expander::new(Some(title));
    let body = text(content);
    body.set_margin_top(10);

    expander.set_child(Some(&body));
    parent.append(&expander);
}

fn populate(ui: &Ui, rows: Vec<archive::Record>, sessions: Vec<workout::Session>) {
    use chart::Metric;
    let days = [1, 7, 30, 365].get(ui.history.selected() as usize).copied();
    let hourly = days == Some(1);
    clear(&ui.health);
    clear(&ui.workouts);
    let mut health_count = 0;
    let mut sessions = sessions.into_iter();
    let mut workout_count = 0;
    let mut band_steps = BTreeMap::new();
    let mut band_calories = BTreeMap::new();
    let mut estimated = false;
    let mut band_distance = BTreeMap::new();
    let mut imported_steps = BTreeMap::new();
    let mut hr_by_day: BTreeMap<i32, (f64, usize)> = BTreeMap::new();
    let mut stress_by_day: BTreeMap<i32, (f64, usize)> = BTreeMap::new();
    let mut sleep_by_day = chart::SleepDays::new();
    let mut spo2_by_day = BTreeMap::new();
    let mut resting_by_day = BTreeMap::new();
    let mut sleep_lines = Vec::new();
    let mut sleep_count = 0;
    let mut stress_lines = Vec::new();
    let mut stress_scores = Vec::new();
    let mut emotion_lines = Vec::new();
    let mut emotion_counts = [0usize; 4]; // [other, unpleasant, calm, pleasant]
    let mut emotion_total = 0usize;
    let mut sleep_score: Option<String> = None;
    let mut sleep_hrv: Option<String> = None;
    let mut stages = [0i64; 5];
    let mut health_lines = Vec::new();
    let mut workout_lines = Vec::new();
    for row in rows {
        let Some(date) =
            DateTime::from_timestamp(row.start, 0).map(|date| date.with_timezone(&Local))
        else {
            continue;
        };
        let bucket = if hourly {
            date.hour() as i32
        } else {
            date.date_naive().num_days_from_ce()
        };
        let detailed = row.kind == crate::fitness::BAND_TRUSLEEP_KIND;
        if detailed || row.kind == crate::fitness::BAND_SLEEP_KIND {
            sleep_count += 1;
            let seconds = row.end - row.start;
            if let Some(index) = history::sleep_stage(&row) {
                stages[index] += seconds;
                sleep_by_day
                    .entry(date.date_naive().num_days_from_ce())
                    .or_default()[index] += seconds;
            }
            if sleep_lines.len() < 100
                && let Some(end) = DateTime::from_timestamp(row.end, 0)
            {
                let label = if detailed {
                    format!("{} (TruSleep)", crate::fitness::trusleep_label(&row.value))
                } else {
                    crate::fitness::sleep_label(&row.value)
                };
                sleep_lines.push(tr_format!(
                    "{} → {} · {label} · {} min",
                    "{} → {} · {label} · {} dk",
                    date.format("%d.%m %H:%M"),
                    end.with_timezone(&Local).format("%d.%m %H:%M"),
                    seconds / 60
                ));
            }
            continue;
        }
        if row.kind == crate::fitness::BAND_STRESS_KIND {
            if let Ok(score) = row.value.parse::<u32>() {
                stress_scores.push(score);
                let entry = stress_by_day.entry(bucket).or_insert((0.0, 0));
                entry.0 += f64::from(score);
                entry.1 += 1;
            }
            if stress_lines.len() < 100 {
                stress_lines.push(tr_format!(
                    "{} · Stress score · {}",
                    "{} · Stres puanı: {}",
                    date.format("%d.%m %H:%M"),
                    row.value,
                ));
            }
            continue;
        }
        if row.kind == crate::fitness::BAND_EMOTION_KIND {
            emotion_total += 1;
            let idx = match row.value.as_str() {
                "1" => 1,
                "2" => 2,
                "3" => 3,
                _ => 0,
            };
            emotion_counts[idx] += 1;
            if emotion_lines.len() < 100 {
                emotion_lines.push(format!(
                    "{} · {}",
                    date.format("%d.%m %H:%M"),
                    crate::fitness::emotion_label(&row.value)
                ));
            }
            continue;
        }
        if row.kind == crate::fitness::BAND_TRUSLEEP_SCORE_KIND && sleep_score.is_none() {
            sleep_score = Some(row.value.clone());
        }
        if row.kind == crate::fitness::BAND_TRUSLEEP_HRV_KIND && sleep_hrv.is_none() {
            sleep_hrv = Some(row.value.clone());
        }
        if row.kind == "HKQuantityTypeIdentifierStepCount"
            && row.unit == "count"
            && let Ok(value) = row.value.parse::<f64>()
            && value.is_finite()
            && value >= 0.0
        {
            let days = if row.source.starts_with("HUAWEI Band 10 (") {
                &mut band_steps
            } else {
                &mut imported_steps
            };
            *days.entry(bucket).or_insert(0.0) += value;
        }
        if row.source.starts_with("HUAWEI Band 10 (")
            && row.kind == "HKQuantityTypeIdentifierActiveEnergyBurned"
            && row.unit == "kcal"
            && let Ok(value) = row.value.parse::<f64>()
            && value.is_finite()
            && value >= 0.0
        {
            estimated |= row.source.ends_with(" ~");
            *band_calories.entry(bucket).or_insert(0.0) += value;
        }
        if row.source.starts_with("HUAWEI Band 10 (")
            && row.kind == "HKQuantityTypeIdentifierDistanceWalkingRunning"
            && row.unit == "m"
            && let Ok(value) = row.value.parse::<f64>()
            && value.is_finite()
            && value >= 0.0
        {
            *band_distance.entry(bucket).or_insert(0.0) += value;
        }
        let series = match row.kind.as_str() {
            "HKQuantityTypeIdentifierHeartRate" => Some(&mut hr_by_day),
            "HKQuantityTypeIdentifierRestingHeartRate" => Some(&mut resting_by_day),
            "HKQuantityTypeIdentifierOxygenSaturation" if row.unit == "%" => Some(&mut spo2_by_day),
            _ => None,
        };
        if let Some(series) = series
            && let Ok(value) = row.value.parse::<f64>()
            && value.is_finite()
            && value > 0.0
            && (row.unit != "%" || value <= 100.)
        {
            let entry = series.entry(bucket).or_default();
            entry.0 += value;
            entry.1 += 1;
        }
        let (counter, lines) = if workout::is_workout(&row) {
            (&mut workout_count, &mut workout_lines)
        } else {
            (&mut health_count, &mut health_lines)
        };
        *counter += 1;
        if lines.len() < 100 {
            let kind = match row.kind.as_str() {
                "HKQuantityTypeIdentifierStepCount" => tr!("Steps", "Adım"),
                "HKQuantityTypeIdentifierActiveEnergyBurned" if row.source.ends_with(" ~") => {
                    tr!("Estimated energy", "Tahmini kalori")
                }
                "HKQuantityTypeIdentifierActiveEnergyBurned" => {
                    tr!("Active calories", "Aktif kalori")
                }
                "HKQuantityTypeIdentifierDistanceWalkingRunning" => tr!("Distance", "Mesafe"),
                "HKQuantityTypeIdentifierHeartRate" => tr!("Heart rate", "Nabız"),
                "HKQuantityTypeIdentifierRestingHeartRate" => {
                    tr!("Resting heart rate", "Dinlenme nabzı")
                }
                "HKQuantityTypeIdentifierOxygenSaturation" => tr!("Blood oxygen", "Kan oksijeni"),
                "HKQuantityTypeIdentifierHeartRateVariabilitySDNN" => "HRV",
                "HKCategoryTypeIdentifierSleepAnalysis" => tr!("Sleep stage", "Uyku evresi"),
                crate::fitness::BAND_STRESS_KIND => tr!("Stress score", "Stres puanı"),
                crate::fitness::BAND_WORKOUT_KIND => tr!("Workout", "Antrenman"),
                other => crate::fitness::trusleep_metric_label(other).unwrap_or_else(|| {
                    other
                        .trim_start_matches("HKQuantityTypeIdentifier")
                        .trim_start_matches("HKWorkoutActivityType")
                }),
            };
            lines.push(format!(
                "{} · {} · {} {}",
                date.format("%d.%m.%Y %H:%M"),
                kind,
                if row.kind == crate::fitness::BAND_WORKOUT_KIND {
                    crate::fitness::display_workout(&row.value)
                } else {
                    row.value
                },
                match row.unit.as_str() {
                    "count/min" => tr!("bpm", "atım/dk"),
                    "count" | "summary" => "",
                    "breaths/min" => tr!("breaths/min", "soluk/dk"),
                    "raw" => tr!("(raw)", "(ham değer)"),
                    "score" => tr!("points", "puan"),
                    other => other,
                }
            ));
        }
    }
    let daily_avg = |map: BTreeMap<i32, (f64, usize)>| -> BTreeMap<i32, f64> {
        map.into_iter()
            .filter(|(_, (_, count))| *count > 0)
            .map(|(day, (sum, count))| (day, sum / count as f64))
            .collect()
    };
    if health_count + sleep_count + stress_scores.len() > 0 {
        let hint = text(if hourly {
            tr!(
                "Hourly totals and averages · Hover over a chart for details.",
                "Saatlik toplamlar ve ortalamalar · Ayrıntılar için grafiğin üzerinde gezin."
            )
        } else {
            tr!(
                "Daily totals and averages · Hover over a chart for details. Gaps indicate missing readings.",
                "Günlük toplamlar ve ortalamalar · Ayrıntılar için grafiğin üzerinde gezin. Boşluklar ölçüm olmayan günleri gösterir."
            )
        });
        hint.add_css_class("dim-label");
        ui.health.append(&hint);
    }
    for (label, metric, by_day) in [
        (
            tr!("Steps · Band", "Adımlar · Bileklik"),
            Metric::Steps,
            band_steps,
        ),
        (
            if estimated {
                tr!(
                    "Calories incl. estimates (kcal)",
                    "Kalori · Tahminler dahil (kcal)"
                )
            } else {
                tr!("Calories · Band (kcal)", "Kalori · Bileklik (kcal)")
            },
            Metric::Calories,
            band_calories,
        ),
        (
            tr!("Distance · Band", "Mesafe · Bileklik"),
            Metric::Distance,
            band_distance,
        ),
        (
            tr!("Average heart rate · bpm", "Ortalama nabız · atım/dk"),
            Metric::Pulse,
            daily_avg(hr_by_day),
        ),
        (
            tr!(
                "Average resting heart rate · bpm",
                "Dinlenme nabzı · ortalama atım/dk"
            ),
            Metric::Pulse,
            daily_avg(resting_by_day),
        ),
        (
            tr!(
                "Blood oxygen · average SpO₂ (%)",
                "Kan oksijeni · ortalama SpO₂ (%)"
            ),
            Metric::Oxygen,
            daily_avg(spo2_by_day),
        ),
        (
            tr!("Total sleep · minutes", "Toplam uyku · dakika"),
            Metric::Sleep,
            chart::sleep_totals(&sleep_by_day),
        ),
        (
            tr!("Stress · average score", "Stres · ortalama puan"),
            Metric::Stress,
            daily_avg(stress_by_day),
        ),
        (
            tr!("Steps · Apple Health", "Adımlar · Apple Sağlık"),
            Metric::Steps,
            imported_steps,
        ),
    ] {
        chart::append(
            &ui.health,
            label,
            metric,
            by_day,
            days,
            hourly && metric != Metric::Sleep,
            if metric == Metric::Sleep {
                std::mem::take(&mut sleep_by_day)
            } else {
                BTreeMap::new()
            },
        );
    }
    if sleep_count > 0 {
        let heading = text(tr!(
            "Sleep intervals from the band",
            "Bileklikten alınan uyku aralıkları"
        ));
        heading.add_css_class("title-3");
        ui.health.append(&heading);
        let mut summary_parts: Vec<_> = history::stage_labels()
            .into_iter()
            .zip(stages)
            .filter(|(_, seconds)| *seconds > 0)
            .map(|(name, seconds)| tr_format!("{name} {} min", "{name} {} dk", seconds / 60))
            .collect();
        if let Some(score) = sleep_score {
            summary_parts.push(tr_format!("Score {score}", "Puan {score}"));
        }
        if let Some(hrv) = sleep_hrv {
            summary_parts.push(tr_format!("Overnight HRV {hrv} ms", "Gece HRV {hrv} ms"));
        }
        ui.health.append(&text(&summary_parts.join(" · ")));
        details(
            &ui.health,
            tr!("Show sleep stages", "Uyku evrelerini göster"),
            &sleep_lines.join("\n"),
        );
        if sleep_count > sleep_lines.len() {
            ui.health.append(&text(&tr_format!(
                "Showing {} of {sleep_count} sleep intervals.",
                "{} / {sleep_count} uyku aralığı gösteriliyor.",
                sleep_lines.len()
            )));
        }
    }
    if !stress_scores.is_empty() {
        let heading = text(tr!(
            "Stress readings from the band",
            "Bileklikten alınan stres ölçümleri"
        ));
        heading.add_css_class("title-3");
        ui.health.append(&heading);
        let min = stress_scores.iter().copied().min().unwrap_or(0);
        let max = stress_scores.iter().copied().max().unwrap_or(0);
        let avg = stress_scores.iter().sum::<u32>() / stress_scores.len() as u32;
        ui.health.append(&text(&tr_format!(
            "{} readings · Average {avg} · Low {min} · High {max}",
            "{} ölçüm · Ortalama {avg} · En düşük {min} · En yüksek {max}",
            stress_scores.len()
        )));
        details(
            &ui.health,
            tr!("Show stress readings", "Stres ölçümlerini göster"),
            &stress_lines.join("\n"),
        );
    }
    if emotion_total > 0 {
        let heading = text(tr!(
            "Emotion readings from the band",
            "Bileklikten alınan duygu durumu ölçümleri"
        ));
        heading.add_css_class("title-3");
        ui.health.append(&heading);
        let mut parts = Vec::new();
        if emotion_counts[3] > 0 {
            parts.push(tr_format!("Pleasant {}", "Olumlu {}", emotion_counts[3]));
        }
        if emotion_counts[2] > 0 {
            parts.push(tr_format!("Calm {}", "Sakin {}", emotion_counts[2]));
        }
        if emotion_counts[1] > 0 {
            parts.push(tr_format!("Unpleasant {}", "Olumsuz {}", emotion_counts[1]));
        }
        if emotion_counts[0] > 0 {
            parts.push(tr_format!("Other {}", "Diğer {}", emotion_counts[0]));
        }
        ui.health.append(&text(&tr_format!(
            "{emotion_total} readings · {}",
            "{emotion_total} ölçüm · {}",
            parts.join(" · ")
        )));
        details(
            &ui.health,
            tr!("Show emotion readings", "Duygu durumu ölçümlerini göster"),
            &emotion_lines.join("\n"),
        );
    }
    for (page, count, lines) in [
        (&ui.health, health_count, health_lines),
        (&ui.workouts, workout_count, workout_lines),
    ] {
        if count == 0 {
            if !std::ptr::eq(page, &ui.health)
                || (sleep_count == 0 && stress_scores.is_empty() && emotion_total == 0)
            {
                page.append(&design::empty_state(
                    ui,
                    tr!(
                        "No records in this date range.",
                        "Bu tarih aralığında kayıt yok."
                    ),
                ));
            }
        } else if std::ptr::eq(page, &ui.health) {
            details(
                page,
                &tr_format!(
                    "Measurement history · latest {} of {count}",
                    "Ölçüm geçmişi · son {} / {count} kayıt",
                    lines.len()
                ),
                &lines.join("\n"),
            );
        } else {
            let count_label = text(&tr_format!(
                "Showing {} of {count} workouts",
                "{} / {count} antrenman gösteriliyor",
                lines.len()
            ));
            count_label.add_css_class("dim-label");
            page.append(&count_label);
            let list = gtk::ListBox::new();
            list.add_css_class("boxed-list");
            list.set_selection_mode(gtk::SelectionMode::None);
            for (line, session) in lines.iter().zip(&mut sessions) {
                let mut parts = line.splitn(3, " · ");
                let date_part = parts.next().unwrap_or("");
                let kind_part = parts.next().unwrap_or("");
                let detail_part = parts.next().unwrap_or(line).trim();
                let (title, subtitle) = if !detail_part.is_empty() && !date_part.is_empty() {
                    (format!("{date_part} · {kind_part}"), detail_part.to_owned())
                } else {
                    (line.clone(), String::new())
                };
                let row = adw::ActionRow::builder()
                    .use_markup(false)
                    .title(&title)
                    .subtitle(&subtitle)
                    .build();
                row.add_prefix(&chart::Metric::Calories.icon(24));
                row.set_activatable(true);
                row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
                row.connect_activated(move |row| session.show(row, &subtitle));
                list.append(&row);
            }
            page.append(&list);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weather_omits_missing_fields_and_keeps_zero_readings() {
        let mut o: weather::Observation = serde_json::from_str(
            r#"{
            "location":"Test", "current_c":0, "condition":"clear",
            "observed_at":"2026-01-01T12:00:00+03:00"
        }"#,
        )
        .unwrap();
        assert!(weather_fields(&o).is_empty());
        o.low_c = Some(-4);
        o.high_c = Some(2);
        o.feels_like_c = Some(0);
        o.humidity_pct = Some(80);
        o.wind_kmh = Some(0);
        o.uv_index = Some(0);
        let fields = weather_fields(&o);
        let values: Vec<_> = fields.iter().map(|(_, v)| v.as_str()).collect();
        assert_eq!(
            values,
            [
                "-4–2 °C",
                "0 °C",
                tr!("80%", "%80"),
                tr!("0 km/h", "0 km/sa"),
                "0"
            ]
        );
    }

    #[test]
    fn heart_outcome_text_displays_band_error_code() {
        let recorded_with_code = heart_outcome_text(band::HeartOutcome::Recorded {
            bpm: 72,
            at: 1_700_000_000,
            band_code: Some(0x0001_e84a),
        });
        assert!(recorded_with_code.contains("0x0001E84A"));
        assert!(recorded_with_code.contains("72"));

        let recorded_without_code = heart_outcome_text(band::HeartOutcome::Recorded {
            bpm: 72,
            at: 1_700_000_000,
            band_code: None,
        });
        assert!(!recorded_without_code.contains("0x"));
        assert!(recorded_without_code.contains("72"));

        let band_error = heart_outcome_text(band::HeartOutcome::BandError { code: 0x0001_e84a });
        assert!(band_error.contains("0x0001E84A"));
    }

    #[test]
    fn find_phone_passes_web_links_as_one_literal_argument() {
        let url = "https://example.com/a?x=1&y=$HOME;echo";
        for input in [url.to_owned(), format!("xdg-open {url}")] {
            let cmd = find_phone_process(&normalize_find_phone_command(&input));
            assert_eq!(cmd.get_program(), "xdg-open");
            assert_eq!(cmd.get_args().collect::<Vec<_>>(), [url]);
        }
        let shell = find_phone_process("playerctl play-pause");
        assert_eq!(
            shell.get_args().collect::<Vec<_>>(),
            ["-c", "playerctl play-pause"]
        );
    }

    #[test]
    fn normalizes_find_phone_urls_and_commands() {
        assert_eq!(
            normalize_find_phone_command("xdg-open youtube.com"),
            "xdg-open https://youtube.com"
        );
        assert_eq!(
            normalize_find_phone_command("https://youtube.com"),
            "xdg-open https://youtube.com"
        );
        assert_eq!(
            normalize_find_phone_command("xdg-open https://youtube.com"),
            "xdg-open https://youtube.com"
        );
        assert_eq!(normalize_find_phone_command("spotify"), "spotify");
        assert_eq!(normalize_find_phone_command("   "), "");
    }
}
