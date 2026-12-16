use super::*;
use chart::Metric;

pub(super) fn duration(seconds: i64) -> String {
    if seconds > 0 {
        format!("{}:{:02}", seconds / 3600, seconds / 60 % 60)
    } else {
        "–".into()
    }
}

pub(super) fn battery(level: Option<u8>) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.set_halign(gtk::Align::Center);
    update_battery(&row, level);
    row
}
pub(super) fn update_battery(row: &gtk::Box, level: Option<u8>) {
    clear(row);
    row.set_tooltip_text(Some(tr!(
        "Battery at last sync",
        "Son eşitlemedeki pil seviyesi"
    )));
    let icon = gtk::DrawingArea::builder()
        .content_width(30)
        .content_height(16)
        .valign(gtk::Align::Center)
        .build();
    icon.set_draw_func(move |widget, c, _, _| {
        let rounded = |x: f64, y: f64, w: f64, h: f64, radius: f64| {
            let r = radius.min(w / 2.);
            let q = std::f64::consts::FRAC_PI_2;
            c.new_sub_path();
            c.arc(x + w - r, y + r, r, -q, 0.);
            c.arc(x + w - r, y + h - r, r, 0., q);
            c.arc(x + r, y + h - r, r, q, 2. * q);
            c.arc(x + r, y + r, r, 2. * q, 3. * q);
            c.close_path();
        };
        let color = widget.color();
        c.set_source_rgba(
            color.red().into(),
            color.green().into(),
            color.blue().into(),
            0.65,
        );
        c.set_line_width(1.25);
        rounded(1., 1.5, 25., 13., 3.5);
        let _ = c.stroke();
        rounded(27.5, 5.5, 2.5, 5., 1.);
        let _ = c.fill();
        if let Some(p) = level.filter(|p| *p > 0) {
            if p <= 15 {
                c.set_source_rgb(1., 0.46, 0.53);
            } else {
                c.set_source_rgb(0.38, 0.87, 0.75);
            }
            rounded(3., 3.5, 21. * f64::from(p) / 100., 9., 1.5);
            let _ = c.fill();
        }
    });
    row.append(&icon);
    let label = gtk::Label::new(Some(
        &level.map_or_else(|| "–".into(), |p| tr_format!("{p}%", "%{p}")),
    ));
    label.add_css_class("title-3");
    row.append(&label);
}

fn device(ui: &Ui) -> gtk::Button {
    let column = gtk::Box::new(gtk::Orientation::Vertical, 8);
    column.set_valign(gtk::Align::Center);
    let image = design::artwork(176);
    column.append(&image);
    column.append(&ui.battery);
    let button = gtk::Button::builder()
        .child(&column)
        .tooltip_text(tr!("Band settings", "Bileklik ayarları"))
        .build();
    button.add_css_class("flat");
    let stack = ui.stack.downgrade();
    button.connect_clicked(move |_| {
        if let Some(stack) = stack.upgrade() {
            stack.set_visible_child_name("device")
        }
    });
    button
}

fn open_chart(ui: &Ui, metric: Metric) {
    ui.stack.set_visible_child_name("health");
    let Some(scroll) = ui
        .stack
        .visible_child()
        .and_downcast::<gtk::ScrolledWindow>()
    else {
        return;
    };
    let mut child = ui.health.first_child();
    while let Some(card) = child {
        if card.widget_name() == metric.tone() {
            card.grab_focus();
            // The stack allocates the newly visible page after the first frame tick.
            let first = Cell::new(true);
            scroll.add_tick_callback(move |view, _| {
                if first.replace(false) {
                    return glib::ControlFlow::Continue;
                }
                if let Some(bounds) = card.compute_bounds(view) {
                    let adj = view.vadjustment();
                    adj.set_value(adj.value() + f64::from(bounds.y()) - 12.);
                }
                glib::ControlFlow::Break
            });
            return;
        }
        child = card.next_sibling();
    }
    scroll.vadjustment().set_value(0.);
    ui.history.grab_focus();
}

fn tile(
    ui: &Rc<Ui>,
    metric: Metric,
    title: &str,
    value: Option<String>,
    note: &str,
) -> gtk::Button {
    let col = gtk::Box::new(gtk::Orientation::Vertical, 2);
    col.set_valign(gtk::Align::Center);
    col.append(&metric.icon(26));
    let reading = gtk::Label::new(Some(value.as_deref().unwrap_or("–")));
    reading.add_css_class("reading");
    col.append(&reading);
    let label = gtk::Label::new(Some(title));
    label.add_css_class("heading");
    col.append(&label);
    let caption = gtk::Label::new(Some(if value.is_some() {
        note
    } else {
        tr!("No reading", "Kayıt yok")
    }));
    caption.add_css_class("dim-label");
    caption.add_css_class("caption");
    col.append(&caption);
    let measurement = match metric {
        Metric::Pulse => Some("heart"),
        Metric::Stress => Some("stress"),
        _ => None,
    };
    let tooltip = if measurement.is_some() {
        tr_format!(
            "Measure {title} · Click again to stop or cancel",
            "{title} ölç · Durdurmak veya iptal etmek için tekrar tıkla"
        )
    } else {
        tr_format!("Health history · {title}", "Sağlık geçmişi · {title}")
    };
    let button = gtk::Button::builder()
        .child(&col)
        .tooltip_text(tooltip)
        .build();
    button.add_css_class("tile");
    button.set_vexpand(true);
    button.add_css_class(metric.tone());
    let weak = Rc::downgrade(ui);
    button.connect_clicked(move |_| {
        if let Some(ui) = weak.upgrade() {
            if measurement.is_some() {
                bar::request(&ui, measurement);
            } else {
                open_chart(&ui, metric)
            }
        }
    });
    button
}

fn sleep(summary: &history::TodaySummary) -> gtk::Box {
    let card = section_card();
    card.set_spacing(6);
    card.add_css_class("sleep-summary");
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    header.append(&Metric::Sleep.icon(24));
    let day = Local::now().date_naive();
    let title = text(tr!("Sleep stages", "Uyku evreleri"));
    title.add_css_class("title-3");
    header.append(&title);
    let date = text(&day.format("%d.%m.%Y").to_string());
    date.add_css_class("dim-label");
    date.set_hexpand(true);
    header.append(&date);
    let copy_label = tr!("Copy sleep summary", "Uyku özetini kopyala");
    let copy = gtk::Button::with_label(copy_label);
    copy.add_css_class("flat");
    copy.set_tooltip_text(Some(tr!(
        "Copy stages, session averages and all recorded readings with timestamps. Clipboard history may retain this health data.",
        "Evreleri, oturum ortalamalarını ve tüm kayıtlı ölçümleri saatleriyle kopyala. Sağlık verileri pano geçmişinde kalabilir."
    )));
    copy.set_sensitive(summary.sleep_seconds > 0);
    header.append(&copy);
    card.append(&header);
    let stages = super::sleep::content(&card, summary);
    let val = duration(summary.sleep_seconds);
    let details = &summary.sleep_details;
    let report = tr_format!(
        "{day} · Total sleep {val} (hours:minutes, excluding awake time)\n{stages}\n\n{details}",
        "{day} · Toplam uyku {val} (saat:dakika, uyanık süre hariç)\n{stages}\n\n{details}"
    );
    let reset = Rc::new(Cell::new(None::<glib::SourceId>));
    copy.connect_clicked(move |button| {
        button.clipboard().set_text(&report);
        button.set_label(tr!("Copied", "Kopyalandı"));
        if let Some(timer) = reset.take() {
            timer.remove();
        }
        let weak = button.downgrade();
        let pending = reset.clone();
        reset.set(Some(glib::timeout_add_local_once(
            Duration::from_secs(3),
            move || {
                pending.take();
                if let Some(button) = weak.upgrade() {
                    button.set_label(copy_label);
                }
            },
        )));
    });
    card
}

pub(super) fn render(ui: &Rc<Ui>, s: &history::TodaySummary, total: i64) {
    if let Some(parent) = ui.battery.parent().and_downcast::<gtk::Box>() {
        parent.remove(&ui.battery);
    }
    clear(&ui.today_content);
    let grid = gtk::Grid::builder()
        .column_homogeneous(true)
        .column_spacing(12)
        .row_spacing(8)
        .build();
    grid.attach(&device(ui), 0, 0, 1, 2);
    let sample = |v: &Option<(String, String)>| v.as_ref().map(|x| x.0.clone());
    let at = |v: &Option<(String, String)>| v.as_ref().map(|x| x.1.clone()).unwrap_or_default();
    let mut stress = at(&s.stress);
    if let Some(score) = sample(&s.stress).and_then(|v| v.parse().ok()) {
        stress = format!("{} · {stress}", stress_level_label(score));
    }
    let heart = tr_format!("bpm · {}", "atım/dk · {}", at(&s.heart_rate));
    let tiles = [
        tile(
            ui,
            Metric::Pulse,
            tr!("Heart rate", "Nabız"),
            sample(&s.heart_rate),
            &heart,
        ),
        tile(
            ui,
            Metric::Stress,
            tr!("Stress", "Stres"),
            sample(&s.stress),
            &stress,
        ),
        tile(
            ui,
            Metric::Oxygen,
            tr!("Blood oxygen", "Kan oksijeni"),
            sample(&s.spo2).map(|v| tr_format!("{v}%", "%{v}")),
            &at(&s.spo2),
        ),
        tile(
            ui,
            Metric::Sleep,
            tr!("Sleep", "Uyku"),
            (s.sleep_seconds > 0).then(|| duration(s.sleep_seconds)),
            tr!("hours/minutes", "saat/dakika"),
        ),
        tile(
            ui,
            Metric::Steps,
            tr!("Steps", "Adım"),
            s.steps.map(|v| v.to_string()),
            tr!("Today", "Bugün"),
        ),
        tile(
            ui,
            Metric::Calories,
            if s.estimated_energy {
                tr!("Estimated active calories", "Tahmini aktif kalori")
            } else {
                tr!("Active calories", "Aktif kalori")
            },
            s.calories.map(|v| {
                if s.estimated_energy {
                    format!("≈{v:.0}")
                } else {
                    format!("{v:.0}")
                }
            }),
            "kcal",
        ),
    ];
    for (i, button) in tiles.iter().enumerate() {
        grid.attach(button, 1 + i as i32 % 3, i as i32 / 3, 1, 1);
    }
    ui.today_content.append(&grid);
    if s.is_empty() {
        ui.today_content.append(&text(tr!(
            "Connect your band and select Sync all to see today's readings.",
            "Bugünkü ölçümleri görmek için bilekliği bağla ve Tümünü eşitle’yi seç."
        )));
    }
    ui.today_content.append(&sleep(s));
    if let (Some(steps), Some(goal)) = (s.steps, s.step_goal.filter(|v| *v > 0)) {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let fraction = steps as f64 / f64::from(goal);
        let pct = (fraction * 100.).round();
        row.set_vexpand(true);
        row.set_valign(gtk::Align::Center);
        row.append(&Metric::Steps.icon(20));
        row.append(&text(&tr_format!(
            "Step goal · {goal}",
            "Adım hedefi · {goal}"
        )));
        let bar = gtk::ProgressBar::new();
        bar.add_css_class("goal");
        bar.set_hexpand(true);
        bar.set_valign(gtk::Align::Center);
        bar.set_fraction(fraction.min(1.));
        row.append(&bar);
        row.append(&text(&tr_format!("{pct:.0}%", "%{pct:.0}")));
        ui.today_content.append(&row);
    }
    let extras = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    extras.set_homogeneous(true);
    extras.set_vexpand(true);
    extras.set_valign(gtk::Align::Center);
    let add = |metric: Metric, name: &str, value: String| {
        let col = gtk::Box::new(gtk::Orientation::Vertical, 4);
        let label = gtk::Label::new(Some(name));
        label.add_css_class("dim-label");
        col.append(&label);
        let val = gtk::Label::new(Some(&value));
        val.add_css_class("heading");
        col.append(&val);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        row.set_halign(gtk::Align::Center);
        row.append(&metric.icon(22));
        row.append(&col);
        extras.append(&row);
    };
    if let Some(m) = s.distance_m {
        add(
            Metric::Distance,
            tr!("Distance", "Mesafe"),
            Metric::Distance.value(m),
        );
    }
    if let Some((v, t)) = &s.resting_heart_rate {
        add(
            Metric::Pulse,
            tr!("Resting heart rate", "Dinlenme nabzı"),
            tr_format!("{v} bpm · {t}", "{v} atım/dk · {t}"),
        );
    }
    if s.workouts > 0 {
        add(
            Metric::Calories,
            tr!("Workouts", "Antrenmanlar"),
            s.workouts.to_string(),
        );
    }
    if extras.first_child().is_some() {
        ui.today_content.append(&extras);
    }
    let footer = text(&tr_format!(
        "{total} records in the local archive.",
        "Yerel arşivde {total} kayıt var."
    ));
    footer.add_css_class("dim-label");
    footer.add_css_class("caption");
    footer.set_vexpand(true);
    footer.set_xalign(0.5);
    ui.today_content.append(&footer);
}

#[test]
fn duration_distinguishes_missing_from_short_sleep() {
    assert_eq!(duration(0), "–");
    assert_eq!(duration(30), "0:00");
    assert_eq!(duration(3660), "1:01");
}

#[test]
#[ignore = "requires a GTK display, synthetic phone only"]
fn native_phone_controls_without_bluetooth_target() {
    adw::init().unwrap();
    let app = adw::Application::builder()
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .application_id("dev.huawei_band_linux.Test")
        .build();
    app.register(gio::Cancellable::NONE).unwrap();
    let ui = build(&app);
    assert!(ui.setup_available());
    iphone::begin(&ui, crate::companion::Session::fixture());
    assert!(!ui.devices.get_visible() && !ui.watchfaces.is_sensitive());
    assert!(!ui.setup_available());
    let tick = || {
        let context = glib::MainContext::default();
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_millis(470) {
            context.iteration(false);
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    tick();
    assert!(ui.phone_features.first_child().is_some());
    let queued = || ui.phone.borrow().as_ref().unwrap().action();
    for (metric, action) in [(Metric::Pulse, "pulse"), (Metric::Stress, "stress")] {
        let card = tile(&ui, metric, "test", None, "");
        card.emit_clicked();
        assert_eq!(queued().as_deref(), Some(action));
        card.emit_clicked();
        assert!(queued().is_none());
        tick();
    }
    fn first_switch(root: &gtk::Widget) -> Option<gtk::Switch> {
        if let Some(toggle) = root.downcast_ref::<gtk::Switch>()
            && toggle.tooltip_text().as_deref()
                == Some(tr!("TruSleep sleep tracking", "TruSleep gelişmiş uyku"))
        {
            return Some(toggle.clone());
        }
        let mut child = root.first_child();
        while let Some(widget) = child {
            if let Some(found) = first_switch(&widget) {
                return Some(found);
            }
            child = widget.next_sibling();
        }
        None
    }
    let toggle = first_switch(ui.phone_features.upcast_ref()).unwrap();
    assert!(toggle.is_active());
    toggle.set_active(false);
    assert_eq!(queued().as_deref(), Some("set:7/22:0"));
    {
        let session = ui.phone.borrow();
        let mut state = session.as_ref().unwrap().state.lock().unwrap();
        state.cancel();
        state.options.insert("7/22".into(), false);
    }
    tick();
    assert!(
        !first_switch(ui.phone_features.upcast_ref())
            .unwrap()
            .is_active()
    );
    ui.today_sync_button.emit_clicked();
    assert_eq!(queued().as_deref(), Some("sync"));
    {
        let slot = ui.phone.borrow();
        let mut state = slot.as_ref().unwrap().state.lock().unwrap();
        state.cancel();
        state.remembered = true;
        state.seen = None;
    }
    tick();
    assert!(ui.setup_available() && ui.devices.get_visible());
    ui.waiting_phone
        .borrow()
        .as_ref()
        .unwrap()
        .state
        .lock()
        .unwrap()
        .seen = Some(std::time::Instant::now());
    tick();
    assert!(!ui.setup_available() && !ui.devices.get_visible());
    assert!(ui.phone_features.first_child().is_some());
    ui.phone
        .borrow()
        .as_ref()
        .unwrap()
        .state
        .lock()
        .unwrap()
        .stopped = true;
    tick();
    assert!(ui.phone.borrow().is_none());
    assert!(ui.setup_available());
    assert!(ui.devices.get_visible() && ui.watchfaces.is_sensitive());
    assert!(!ui.device_busy.get());
}
