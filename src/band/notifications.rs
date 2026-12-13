use gtk::{gio, glib, prelude::*};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesktopNotification {
    pub app: String,
    pub title: String,
    pub body: String,
}

static QUEUE: OnceLock<Arc<Mutex<VecDeque<DesktopNotification>>>> = OnceLock::new();
static STARTED: OnceLock<()> = OnceLock::new();

fn queue() -> &'static Arc<Mutex<VecDeque<DesktopNotification>>> {
    QUEUE.get_or_init(|| Arc::new(Mutex::new(VecDeque::new())))
}

fn strip_markup(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn truncate(s: &str, max_chars: usize) -> String {
    let trimmed = s.trim();
    if trimmed.chars().count() <= max_chars {
        trimmed.to_owned()
    } else {
        let mut out: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

pub fn parse_notify_body(body: &glib::Variant) -> Option<DesktopNotification> {
    if body.n_children() < 5 {
        return None;
    }
    let app = body.child_value(0).get::<String>().unwrap_or_default();
    let summary = body.child_value(3).get::<String>().unwrap_or_default();
    let message = body.child_value(4).get::<String>().unwrap_or_default();

    let app_clean = app.trim().to_owned();
    let app_lower = app_clean.to_ascii_lowercase();
    if app_lower == "huawei band 10 linux" || app_lower == "huawei-band-linux" {
        return None;
    }

    let summary_clean = strip_markup(&summary);
    let message_clean = strip_markup(&message);
    if summary_clean.is_empty() && message_clean.is_empty() {
        return None;
    }

    let (title, body_text) = if summary_clean.is_empty() {
        (
            if app_clean.is_empty() {
                tr!("Notification", "Bildirim").to_owned()
            } else {
                app_clean.clone()
            },
            message_clean,
        )
    } else if message_clean.is_empty() {
        (
            if app_clean.is_empty() {
                summary_clean.clone()
            } else {
                app_clean.clone()
            },
            summary_clean,
        )
    } else {
        let title = if app_clean.is_empty()
            || summary_clean
                .to_ascii_lowercase()
                .contains(&app_clean.to_ascii_lowercase())
        {
            summary_clean
        } else {
            format!("{app_clean}: {summary_clean}")
        };
        (title, message_clean)
    };

    Some(DesktopNotification {
        app: app_clean,
        title: truncate(&title, 64),
        body: truncate(&body_text, 180),
    })
}

pub fn should_forward(notification: &DesktopNotification, excluded_apps: &str) -> bool {
    let app_lower = notification.app.trim().to_ascii_lowercase();
    if app_lower.is_empty() {
        return true;
    }
    for entry in excluded_apps.split([',', '\n', ';']) {
        let pattern = entry.trim().to_ascii_lowercase();
        if !pattern.is_empty() && app_lower.contains(&pattern) {
            return false;
        }
    }
    true
}

pub fn start_monitor() {
    STARTED.get_or_init(|| {
        let queue = queue().clone();
        std::thread::Builder::new()
            .name("dbus-notify-monitor".into())
            .spawn(move || {
                let context = glib::MainContext::new();
                let _ = context.with_thread_default(|| {
                    let Ok(address) = gio::dbus_address_get_for_bus_sync(
                        gio::BusType::Session,
                        gio::Cancellable::NONE,
                    ) else {
                        return;
                    };
                    let Ok(conn) = gio::DBusConnection::for_address_sync(
                        address.as_str(),
                        gio::DBusConnectionFlags::AUTHENTICATION_CLIENT
                            | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION,
                        None,
                        gio::Cancellable::NONE,
                    ) else {
                        return;
                    };
                    let rules = vec![
                        "type='method_call',path='/org/freedesktop/Notifications',member='Notify'",
                    ];
                    if conn
                        .call_sync(
                            Some("org.freedesktop.DBus"),
                            "/org/freedesktop/DBus",
                            "org.freedesktop.DBus.Monitoring",
                            "BecomeMonitor",
                            Some(&(rules, 0u32).to_variant()),
                            None,
                            gio::DBusCallFlags::NONE,
                            2000,
                            gio::Cancellable::NONE,
                        )
                        .is_err()
                    {
                        return;
                    }
                    let recent = Arc::new(Mutex::new(HashMap::<(String, String), Instant>::new()));
                    let q = queue.clone();
                    conn.add_filter(move |_conn, msg, incoming| {
                        if incoming
                            && msg.message_type() == gio::DBusMessageType::MethodCall
                            && msg.member().as_deref() == Some("Notify")
                            && (msg.path().as_deref() == Some("/org/freedesktop/Notifications")
                                || msg.interface().as_deref()
                                    == Some("org.freedesktop.Notifications"))
                            && let Some(body) = msg.body()
                            && let Some(notif) = parse_notify_body(&body)
                        {
                            let now = Instant::now();
                            let key = (notif.title.clone(), notif.body.clone());
                            let mut seen = recent.lock().unwrap_or_else(|e| e.into_inner());
                            seen.retain(|_, t| now.duration_since(*t) < Duration::from_secs(5));
                            if let std::collections::hash_map::Entry::Vacant(e) = seen.entry(key) {
                                e.insert(now);
                                let mut lock = q.lock().unwrap_or_else(|e| e.into_inner());
                                if lock.len() >= 16 {
                                    lock.pop_front();
                                }
                                lock.push_back(notif);
                            }
                        }
                        // Drop incoming messages on a monitor connection so GDBus never
                        // attempts to send a MethodError reply, which causes D-Bus to
                        // immediately disconnect the monitor.
                        if incoming { None } else { Some(msg.clone()) }
                    });
                    let main_loop = glib::MainLoop::new(Some(&context), false);
                    main_loop.run();
                });
            })
            .ok();
    });
}

pub fn drain_pending() -> Vec<DesktopNotification> {
    let mut lock = queue().lock().unwrap_or_else(|e| e.into_inner());
    lock.drain(..).collect()
}

pub fn send_desktop_alert(title: &str, body: &str) {
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else {
        return;
    };
    let mut hints = HashMap::<&str, glib::Variant>::new();
    hints.insert("urgency", 2u8.to_variant());
    let actions: Vec<&str> = Vec::new();
    let args = (
        "Huawei Band 10 Linux",
        0u32,
        "bluetooth-symbolic",
        title,
        body,
        actions,
        hints,
        10_000i32,
    )
        .to_variant();
    let _ = bus.call_sync(
        Some("org.freedesktop.Notifications"),
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
        "Notify",
        Some(&args),
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        1500,
        gio::Cancellable::NONE,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_notify_variant_and_strips_markup() {
        let actions: Vec<&str> = Vec::new();
        let hints = HashMap::<&str, glib::Variant>::new();
        let variant = (
            "Signal",
            0u32,
            "",
            "New message",
            "<b>Hello</b> &amp; welcome!",
            actions,
            hints,
            5000i32,
        )
            .to_variant();
        let parsed = parse_notify_body(&variant).expect("notification should parse");
        assert_eq!(parsed.app, "Signal");
        assert_eq!(parsed.title, "Signal: New message");
        assert_eq!(parsed.body, "Hello & welcome!");
    }

    #[test]
    fn skips_own_app_and_respects_excluded_apps() {
        let actions: Vec<&str> = Vec::new();
        let hints = HashMap::<&str, glib::Variant>::new();
        let own = (
            "Huawei Band 10 Linux",
            0u32,
            "",
            "Alert",
            "Band is ringing",
            actions.clone(),
            hints.clone(),
            5000i32,
        )
            .to_variant();
        assert!(parse_notify_body(&own).is_none());

        let notif = DesktopNotification {
            app: "Slack".into(),
            title: "Slack: DM".into(),
            body: "Hi".into(),
        };
        assert!(!should_forward(&notif, "spotify, slack, discord"));
        assert!(should_forward(&notif, "spotify, discord"));
    }
}
