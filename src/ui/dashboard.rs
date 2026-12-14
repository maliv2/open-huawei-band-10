use super::*;
use chart::Metric;

fn duration(seconds: i64) -> String {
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
    icon.add_css_class(if level.is_some_and(|p| p <= 15) {
        "pulse"
    } else {
        "steps"
    });
    icon.set_draw_func(move |widget, c, _, _| {
        let color = widget.color();
        c.set_source_rgb(
            color.red().into(),
            color.green().into(),
            color.blue().into(),
        );
        c.set_line_width(1.5);
        c.rectangle(1., 1., 25., 14.);
        let _ = c.stroke();
        c.rectangle(27., 5., 2., 6.);
        c.rectangle(
            3.,
            3.,
            21. * f64::from(level.unwrap_or_default()) / 100.,
            10.,
        );
        let _ = c.fill();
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
    let image = design::artwork(202);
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
    let col = gtk::Box::new(gtk::Orientation::Vertical, 3);
    col.set_valign(gtk::Align::Center);
    col.append(&metric.icon(31));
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
    let button = gtk::Button::builder()
        .child(&col)
        .tooltip_text(tr_format!(
            "Health history · {title}",
            "Sağlık geçmişi · {title}"
        ))
        .build();
    button.add_css_class("tile");
    button.add_css_class(metric.tone());
    let weak = Rc::downgrade(ui);
    button.connect_clicked(move |_| {
        if let Some(ui) = weak.upgrade() {
            open_chart(&ui, metric)
        }
    });
    button
}

fn sleep(summary: &history::TodaySummary) -> gtk::Box {
    let card = section_card();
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
    let copy = gtk::Button::with_label(tr!("Copy sleep summary", "Uyku özetini kopyala"));
    copy.add_css_class("flat");
    copy.set_sensitive(summary.sleep_seconds > 0);
    header.append(&copy);
    card.append(&header);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.set_homogeneous(true);
    let mut stages = Vec::new();
    for ((name, seconds), tone) in history::stage_labels()
        .into_iter()
        .zip(summary.stages)
        .zip(["light", "deep", "rem", "awake", "nap"])
    {
        let col = gtk::Box::new(gtk::Orientation::Vertical, 5);
        let stripe = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        stripe.add_css_class("phase");
        stripe.add_css_class(tone);
        if seconds == 0 {
            stripe.add_css_class("missing");
        }
        col.append(&stripe);
        let label = gtk::Label::new(Some(name));
        label.add_css_class("dim-label");
        col.append(&label);
        let value = duration(seconds);
        stages.push(format!("{name}  {value}"));
        let time = gtk::Label::new(Some(&value));
        time.add_css_class("phase-value");
        col.append(&time);
        row.append(&col);
    }
    card.append(&row);
    let stages = stages.join("\n");
    let val = duration(summary.sleep_seconds);
    let report = tr_format!(
        "{day} · Total sleep {val} (excluding awake time)\n{stages}\nHours:minutes · – no record",
        "{day} · Toplam uyku {val} (uyanık süre hariç)\n{stages}\nSaat:dakika · – kayıt yok"
    );
    copy.connect_clicked(move |button| {
        button.clipboard().set_text(&report);
        button.set_label(tr!("Copied", "Kopyalandı"));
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
        .row_spacing(12)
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
            tr!("Active calories", "Aktif kalori"),
            s.calories.map(|v| format!("{v:.0}")),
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
    footer.set_halign(gtk::Align::Center);
    ui.today_content.append(&footer);
}

#[test]
fn duration_distinguishes_missing_from_short_sleep() {
    assert_eq!(duration(0), "–");
    assert_eq!(duration(30), "0:00");
    assert_eq!(duration(3660), "1:01");
}
