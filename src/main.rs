#[macro_use]
mod i18n;
mod archive;
mod band;
mod fitness;
mod hichain;
mod history;
mod secrets;
mod settings;
mod ui;
mod weather;

use adw::prelude::*;

fn main() -> gtk::glib::ExitCode {
    let _ = gtk::glib::setenv("LANGUAGE", i18n::code(i18n::turkish()), true);
    // Charts and native controls work with Cairo, which avoids loading a GPU driver.
    let _ = gtk::glib::setenv("GSK_RENDERER", "cairo", false);
    let app = adw::Application::builder()
        .application_id("dev.huawei_band_linux.App")
        .build();
    let quit = gtk::gio::SimpleAction::new("quit", None);
    let weak_app = app.downgrade();
    quit.connect_activate(move |_, _| {
        if let Some(app) = weak_app.upgrade() {
            app.quit();
        }
    });
    app.add_action(&quit);
    app.set_accels_for_action("app.quit", &["<Primary>q"]);
    app.connect_startup(|_| band::start_worker());
    app.connect_shutdown(|_| band::stop_worker());
    app.connect_activate(|app| {
        if let Some(window) = app.active_window() {
            window.present();
        } else {
            ui::build(app);
        }
    });
    let result = app.run();
    if RESTART.load(std::sync::atomic::Ordering::Relaxed) {
        use std::os::unix::process::CommandExt;
        let error = std::process::Command::new("/proc/self/exe").exec();
        eprintln!(
            "{} {error}",
            tr!(
                "Restart failed. Open the app again.",
                "Yeniden başlatılamadı. Uygulamayı tekrar aç."
            )
        );
        return gtk::glib::ExitCode::FAILURE;
    }
    result
}

static RESTART: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
