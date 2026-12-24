#[macro_use]
mod i18n;
mod ai_export;
mod archive;
mod band;
mod companion;
mod fitness;
mod hichain;
mod history;
mod route;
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
        .flags(gtk::gio::ApplicationFlags::HANDLES_COMMAND_LINE)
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
    let ui = std::rc::Rc::new(std::cell::OnceCell::new());
    let activated = ui.clone();
    app.connect_activate(move |app| {
        ui::activate(activated.get_or_init(|| ui::build(app)), false, None);
    });
    app.connect_command_line(move |app, line| {
        let args = line.arguments();
        let bar = args.get(1).is_some_and(|arg| arg == "bar");
        let ui = ui.get_or_init(|| ui::build(app));
        ui::activate(ui, bar, args.get(2).and_then(|arg| arg.to_str()));
        gtk::glib::ExitCode::SUCCESS
    });
    app.connect_shutdown(|_| ui::cleanup_bar());
    let result = app.run();
    if RESTART.load(std::sync::atomic::Ordering::Relaxed) {
        use std::os::unix::process::CommandExt;
        let mut command = std::process::Command::new("/proc/self/exe");
        if RESTART_BAR.load(std::sync::atomic::Ordering::Relaxed) {
            command.args(["bar", "open"]);
        }
        let error = command.exec();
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

static RESTART_BAR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static RESTART: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
