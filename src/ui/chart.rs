use super::*;
use chrono::NaiveDate;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Metric {
    Steps,
    Calories,
    Distance,
    Pulse,
    Oxygen,
    Stress,
    Sleep,
}

impl Metric {
    pub(super) fn value(self, n: f64) -> String {
        match self {
            Self::Steps => tr_format!("{n:.0} steps", "{n:.0} adım"),
            Self::Calories => format!("{n:.0} kcal"),
            Self::Distance => {
                if n >= 1000.0 {
                    format!("{:.2} km", n / 1000.0)
                } else {
                    format!("{n:.0} m")
                }
            }
            Self::Pulse => tr_format!("{n:.1} bpm", "{n:.1} atım/dk"),
            Self::Oxygen => tr_format!("{n:.1}%", "%{n:.1}"),
            Self::Stress => tr_format!("{n:.1} points", "{n:.1} puan"),
            Self::Sleep => tr_format!(
                "{} h {} min",
                "{} sa {} dk",
                n.round() as u64 / 60,
                n.round() as u64 % 60
            ),
        }
        .replace('.', tr!(".", ","))
    }
    fn axis(self, low: f64, high: f64) -> (f64, f64) {
        let floor = match self {
            Self::Steps | Self::Calories | Self::Distance | Self::Sleep => 0.,
            _ => (low - (high - low).max(4.) * 0.2).floor().max(0.),
        };
        let step = ((high - floor) / 4.).ceil().max(1.);
        let top = floor + 4. * step;
        if self == Self::Oxygen && top > 100. {
            ((100. - 4. * step).max(0.), 100.)
        } else {
            (floor, top)
        }
    }
}

enum Scale {
    Days,
    Hours,
    Minutes(i64),
}

pub(super) type SleepDays = BTreeMap<i32, [i64; 5]>;

// Awake time is reported alongside the bar, outside the sleep total.
const SLEEP_STAGES: [usize; 4] = [0, 1, 2, 4];

pub(super) fn sleep_totals(days: &SleepDays) -> BTreeMap<i32, f64> {
    days.iter()
        .filter_map(|(&day, stages)| {
            let seconds: i64 = SLEEP_STAGES.iter().map(|&i| stages[i]).sum();
            (seconds > 0).then_some((day, seconds as f64 / 60.))
        })
        .collect()
}

struct Plot {
    stages: SleepDays,
    values: BTreeMap<i32, f64>,
    metric: Metric,
    first: i32,
    last: i32,
    scale: Scale,
}
const LEFT: f64 = 62.;
const RIGHT: f64 = 36.;
impl Plot {
    fn date(&self, key: i32, long: bool) -> String {
        if let Scale::Minutes(base) = self.scale {
            return DateTime::from_timestamp(base + i64::from(key) * 60, 0)
                .map(|date| date.with_timezone(&Local).format("%H:%M").to_string())
                .unwrap_or_default();
        }
        if let Scale::Hours = self.scale {
            return format!("{key:02}:00");
        }
        NaiveDate::from_num_days_from_ce_opt(key)
            .map(|d| {
                d.format(if long { "%d.%m.%Y" } else { "%d.%m" })
                    .to_string()
            })
            .unwrap_or_default()
    }
    fn description(&self, key: i32) -> String {
        let value = self
            .values
            .get(&key)
            .map(|&v| self.metric.value(v))
            .unwrap_or_else(|| tr!("No reading", "Ölçüm yok").into());
        format!("{}   ·   {value}", self.date(key, true))
    }
    fn listing(&self, key: i32) -> String {
        let mut line = self.description(key);
        if let Some(stages) = self.stages.get(&key) {
            let parts = history::stage_labels()
                .into_iter()
                .zip(stages)
                .filter(|(_, s)| **s > 0)
                .map(|(name, &s)| format!("{name} {}", dashboard::duration(s)))
                .collect::<Vec<_>>();
            line.push_str(&format!("\n    {}", parts.join(" · ")));
        }
        line
    }
    fn slots(&self) -> f64 {
        f64::from(self.last - self.first + 1)
    }
    fn nearest(&self, x: f64, width: f64) -> i32 {
        let fraction = (x - LEFT) / (width - LEFT - RIGHT).max(1.);
        (self.first + (fraction * self.slots()).floor() as i32).clamp(self.first, self.last)
    }
    fn draw(
        &self,
        cx: &gtk::cairo::Context,
        width: f64,
        height: f64,
        selected: i32,
        ink: &gtk::gdk::RGBA,
        palette: (&gtk::gdk::RGBA, Option<[gtk::gdk::RGBA; 5]>),
    ) -> Result<()> {
        let w = width - LEFT - RIGHT;
        let base = height - 32.;
        if w < 50. || base < 55. {
            return Ok(());
        }
        let step = w / self.slots();
        let x = |k: i32| LEFT + (f64::from(k - self.first) + 0.5) * step;
        let low = self.values.values().copied().fold(f64::INFINITY, f64::min);
        let high = self.values.values().copied().fold(0., f64::max);
        let (min, max) = self.metric.axis(low, high);
        let y = |v: f64| base - (v - min) / (max - min) * (base - 25.);
        let foreground =
            |a| cx.set_source_rgba(ink.red().into(), ink.green().into(), ink.blue().into(), a);
        let (color, stage_colors) = palette;
        let (r, g, b) = (
            f64::from(color.red()),
            f64::from(color.green()),
            f64::from(color.blue()),
        );
        cx.set_font_size(13.);
        let label = |s: &str, anchor: f64, top: f64, align: f64| -> Result<()> {
            let width = cx.text_extents(s)?.width();
            cx.move_to(anchor - width * align, top);
            cx.show_text(s)?;
            Ok(())
        };
        for i in 0..=4 {
            let value = min + f64::from(i) * (max - min) / 4.;
            foreground(0.15);
            cx.set_line_width(1.);
            cx.move_to(LEFT, y(value));
            cx.line_to(width - RIGHT, y(value));
            cx.stroke()?;
            foreground(0.86);
            label(&format!("{value:.0}"), LEFT - 10., y(value) + 4., 1.)?;
        }
        let ticks = ((w / 74.).floor() as i32)
            .clamp(2, 10)
            .min(self.last - self.first + 1);
        for i in 0..ticks {
            let k = self.first + (self.last - self.first) * i / (ticks - 1).max(1);
            label(&self.date(k, false), x(k), height - 8., 0.5)?;
        }
        foreground(0.1);
        let highlight = step.clamp(3., 54.);
        cx.rectangle(x(selected) - highlight / 2., 20., highlight, base - 20.);
        cx.fill()?;
        let bars = matches!(self.metric, Metric::Steps | Metric::Sleep);
        let mut prev = None;
        for (&k, &v) in &self.values {
            let (px, py) = (x(k), y(v));
            cx.set_source_rgb(r, g, b);
            if bars {
                let bar = (step * 0.6).clamp(1., 42.);
                if let (Some(stages), Some(colors)) = (self.stages.get(&k), stage_colors.as_ref()) {
                    let mut seconds = 0;
                    for i in SLEEP_STAGES {
                        if stages[i] == 0 {
                            continue;
                        }
                        let bottom = y(seconds as f64 / 60.);
                        seconds += stages[i];
                        let top = y(seconds as f64 / 60.);
                        let c = colors[i];
                        cx.set_source_rgb(c.red().into(), c.green().into(), c.blue().into());
                        cx.rectangle(px - bar / 2., top, bar, bottom - top);
                        cx.fill()?;
                    }
                } else {
                    cx.rectangle(px - bar / 2., py, bar, base - py);
                }
            } else {
                if let Some((last, last_y)) = prev
                    && last + 1 == k
                {
                    cx.set_line_width(2.6);
                    cx.move_to(x(last), last_y);
                    cx.line_to(px, py);
                    cx.stroke()?;
                }
                prev = Some((k, py));
                cx.arc(
                    px,
                    py,
                    if selected == k {
                        6.
                    } else {
                        (step / 5.).clamp(1.5, 4.)
                    },
                    0.,
                    std::f64::consts::TAU,
                );
            }
            cx.fill()?;
            if step >= 64. {
                foreground(1.);
                let s = if bars {
                    format!("{v:.0}")
                } else {
                    format!("{v:.1}").replace('.', tr!(".", ","))
                };
                label(&s, px, py - 10., 0.5)?;
            }
        }
        Ok(())
    }
}

pub(super) fn append(
    parent: &gtk::Box,
    title: &str,
    metric: Metric,
    values: BTreeMap<i32, f64>,
    days: Option<u64>,
    hourly: bool,
    stages: SleepDays,
) {
    let Some((&latest, _)) = values.last_key_value() else {
        return;
    };
    let last = if hourly {
        23
    } else {
        Local::now().date_naive().num_days_from_ce().max(latest)
    };
    let first = if hourly {
        0
    } else {
        days.map_or_else(
            || *values.first_key_value().unwrap().0,
            |n| last - n as i32 + 1,
        )
    };
    append_plot(
        parent,
        title,
        None,
        Plot {
            values,
            metric,
            first,
            last,
            stages,
            scale: if hourly { Scale::Hours } else { Scale::Days },
        },
    );
}

pub(super) fn workout(
    parent: &gtk::Box,
    title: &str,
    metric: Metric,
    values: BTreeMap<i32, f64>,
    base: i64,
    last: i32,
    summary: &str,
) {
    append_plot(
        parent,
        title,
        Some(summary),
        Plot {
            values,
            metric,
            first: 0,
            last,
            stages: SleepDays::new(),
            scale: Scale::Minutes(base),
        },
    );
}

fn append_plot(parent: &gtk::Box, title: &str, summary: Option<&str>, plot: Plot) {
    let Some((&latest, _)) = plot.values.last_key_value() else {
        return;
    };
    let metric = plot.metric;
    let plot = Rc::new(plot);
    let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    body.add_css_class("card");
    body.set_widget_name(metric.tone());
    body.set_focusable(true);
    let inner = gtk::Box::new(gtk::Orientation::Vertical, 8);
    for set in [
        gtk::Box::set_margin_start,
        gtk::Box::set_margin_end,
        gtk::Box::set_margin_top,
        gtk::Box::set_margin_bottom,
    ] {
        set(&inner, 16);
    }
    body.append(&inner);
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let heading = text(title);
    heading.add_css_class("heading");
    heading.set_hexpand(true);
    let icon = metric.icon(25);
    head.append(&icon);
    head.append(&heading);
    let detail = text(&plot.description(latest));
    detail.add_css_class("heading");
    head.append(&detail);
    inner.append(&head);
    if let Some(summary) = summary {
        let stats = text(summary);
        stats.add_css_class("caption");
        inner.append(&stats);
    }
    let selected = Rc::new(Cell::new(latest));
    let legend = (metric == Metric::Sleep).then(|| {
        let present = std::array::from_fn(|i| plot.stages.values().any(|day| day[i] > 0));
        sleep::stage_legend(present)
    });
    let labels = legend.as_ref().map(|(_, _, labels)| labels.clone());
    let active = plot.clone();
    let update = Rc::new(move |key| {
        detail.set_text(&active.description(key));
        if let Some(labels) = &labels {
            let day = active.stages.get(&key).copied().unwrap_or_default();
            for (label, seconds) in labels.iter().zip(day) {
                label.set_text(&dashboard::duration(seconds));
            }
        }
    });
    update(latest);
    if plot.first != plot.last || metric == Metric::Sleep {
        let area = gtk::DrawingArea::builder()
            .content_height(206)
            .hexpand(true)
            .build();
        let draw = plot.clone();
        let key = selected.clone();
        let markers = legend.as_ref().map(|(_, markers, _)| markers.clone());
        area.set_draw_func(move |widget, cx, w, h| {
            let _ = draw.draw(
                cx,
                w.into(),
                h.into(),
                key.get(),
                &widget.color(),
                (
                    &icon.color(),
                    markers
                        .as_ref()
                        .map(|dots| dots.each_ref().map(|d| d.color())),
                ),
            );
        });
        let motion = gtk::EventControllerMotion::new();
        let hover = plot.clone();
        if metric == Metric::Sleep {
            let reset = update.clone();
            let key = selected.clone();
            motion.connect_leave(move |motion| {
                key.set(latest);
                reset(latest);
                if let Some(widget) = motion.widget() {
                    widget.queue_draw();
                }
            });
        }
        motion.connect_motion(move |motion, x, _| {
            if let Some(widget) = motion.widget() {
                let k = hover.nearest(x, widget.width().into());
                if selected.replace(k) != k {
                    update(k);
                    widget.queue_draw();
                }
            }
        });
        area.add_controller(motion);
        inner.append(&area);
    }
    if let Some((row, _, _)) = legend {
        inner.append(&row);
    }
    let summary = plot
        .values
        .iter()
        .rev()
        .map(|(&key, _)| plot.listing(key))
        .collect::<Vec<_>>()
        .join("\n");
    super::details(
        &inner,
        &tr_format!(
            "{} {} · List values",
            "{} {} · Değerleri listele",
            plot.values.len(),
            match plot.scale {
                Scale::Hours => tr!("hours", "saat"),
                Scale::Days => tr!("days", "gün"),
                Scale::Minutes(_) => tr!("minutes", "dakika"),
            }
        ),
        &summary,
    );
    parent.append(&body);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_day_stays_empty_and_pointer_tracks_calendar() {
        let plot = Plot {
            values: BTreeMap::from([(1, 94.), (3, 98.)]),
            metric: Metric::Oxygen,
            first: 1,
            last: 3,
            stages: SleepDays::new(),
            scale: Scale::Days,
        };
        assert_eq!(plot.nearest(LEFT + 150., LEFT + RIGHT + 300.), 2);
        assert!(plot.description(2).contains(tr!("No reading", "Ölçüm yok")));
        assert!(plot.description(3).contains(tr!("98.0%", "%98,0")));
        assert_eq!(Metric::Sleep.value(119.9), tr!("2 h 0 min", "2 sa 0 dk"));
        assert_eq!(Metric::Oxygen.axis(100., 100.), (96., 100.));
    }
}

#[test]
fn draws_week_with_missing_reading() -> Result<()> {
    use gtk::cairo::{Context, Format, ImageSurface};
    let mut image = ImageSurface::create(Format::ARgb32, 800, 206)?;
    let ctx = Context::new(&image)?;
    ctx.set_source_rgb(1., 1., 1.);
    ctx.paint()?;
    let plot = Plot {
        values: BTreeMap::from([(1, 97.), (2, 96.5), (4, 95.), (5, 96.), (6, 98.), (7, 97.5)]),
        metric: Metric::Oxygen,
        first: 1,
        last: 7,
        stages: SleepDays::new(),
        scale: Scale::Days,
    };
    plot.draw(
        &ctx,
        800.,
        206.,
        7,
        &gtk::gdk::RGBA::BLACK,
        (&gtk::gdk::RGBA::BLUE, None),
    )?;
    drop(ctx);
    let pixels = image.data().unwrap();
    assert!(pixels.iter().any(|&b| b != 255));
    Ok(())
}

#[test]
fn sleep_stacks_exclude_awake_and_keep_naps_and_missing_days() -> Result<()> {
    use gtk::cairo::{Context, Format, ImageSurface};
    let stages = SleepDays::from([(1, [600, 600, 600, 1800, 600]), (2, [0, 0, 0, 60, 0])]);
    let values = sleep_totals(&stages);
    assert_eq!(values, BTreeMap::from([(1, 40.)]));
    let plot = Plot {
        stages,
        values,
        metric: Metric::Sleep,
        first: 1,
        last: 1,
        scale: Scale::Days,
    };
    assert!(plot.listing(1).contains(tr!("Awake 0:30", "Uyanık 0:30")));
    assert!(plot.listing(1).contains("REM 0:10"));
    assert!(plot.listing(3).contains(tr!("No reading", "Ölçüm yok")));
    let mut image = ImageSurface::create(Format::ARgb32, 298, 217)?;
    let cx = Context::new(&image)?;
    let colors = [
        gtk::gdk::RGBA::RED,
        gtk::gdk::RGBA::BLUE,
        gtk::gdk::RGBA::GREEN,
        gtk::gdk::RGBA::BLACK,
        gtk::gdk::RGBA::WHITE,
    ];
    plot.draw(
        &cx,
        298.,
        217.,
        1,
        &gtk::gdk::RGBA::BLACK,
        (&gtk::gdk::RGBA::BLACK, Some(colors)),
    )?;
    drop(cx);
    let data = image.data().unwrap();
    for (y, expected) in [
        (165, 0xffff0000u32),
        (125, 0xff0000ff),
        (85, 0xff00ff00),
        (45, 0xffffffff),
    ] {
        let start = (y * 298 + 162) * 4;
        assert_eq!(&data[start..start + 4], &expected.to_ne_bytes());
    }
    Ok(())
}
