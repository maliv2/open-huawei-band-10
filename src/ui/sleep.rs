use super::*;
use dashboard::duration;
use gtk::cairo::Context;
use history::{SleepAverage, SleepSpan};

const INSET: f64 = 5.;
const TONES: [&str; 5] = ["light", "deep", "rem", "awake", "nap"];
const LEVELS: [f64; 5] = [2., 3., 1., 0., 2.];

struct Timeline {
    spans: Vec<SleepSpan>,
    start: i64,
    end: i64,
}

impl Timeline {
    fn new(spans: &[SleepSpan]) -> Option<Self> {
        let start = spans.first()?.start;
        let end = spans.last()?.end;
        (end > start).then(|| Self {
            spans: spans.to_vec(),
            start,
            end,
        })
    }
    // Leading/trailing awake records and separate naps are still visible in the plot.
    fn sleep_bounds(&self) -> (i64, i64) {
        let mut main = self.spans.iter().filter(|s| s.stage < 3);
        if let Some(first) = main.next() {
            (first.start, main.next_back().unwrap_or(first).end)
        } else {
            (self.start, self.end)
        }
    }

    fn x(&self, at: i64, width: f64) -> f64 {
        INSET + (width - 2. * INSET) * (at - self.start) as f64 / (self.end - self.start) as f64
    }
    fn time(&self, x: f64, width: f64) -> i64 {
        let ratio = ((x - INSET) / (width - 2. * INSET).max(1.)).clamp(0., 1.);
        self.start
            + ((ratio * (self.end - self.start) as f64).floor() as i64)
                .min(self.end - self.start - 1)
    }
    fn at(&self, time: i64) -> Option<&SleepSpan> {
        let i = self.spans.partition_point(|s| s.end <= time);
        self.spans.get(i).filter(|s| s.start <= time)
    }
    fn detail(&self, time: i64) -> String {
        let now = format_hhmm(time);
        match self.at(time) {
            Some(s) => format!(
                "{now}   ·   {}   {} – {}   ·   {}",
                history::stage_labels()[s.stage],
                format_hhmm(s.start),
                format_hhmm(s.end),
                duration(s.end - s.start)
            ),
            None => tr_format!("{now}   ·   No recording", "{now}   ·   Kayıt yok"),
        }
    }

    fn draw(
        &self,
        c: &Context,
        width: f64,
        ink: gtk::gdk::RGBA,
        colors: &[gtk::gdk::RGBA; 5],
        cursor: Option<i64>,
    ) -> Result<()> {
        if width < 100. {
            return Ok(());
        }
        let fg = |alpha| {
            c.set_source_rgba(
                ink.red().into(),
                ink.green().into(),
                ink.blue().into(),
                alpha,
            )
        };
        let y = |s: &SleepSpan| 12. + LEVELS[s.stage] * 21.;
        c.set_font_size(12.);
        let label = |t: i64| -> Result<()> {
            let value = format_hhmm(t);
            let w = c.text_extents(&value)?.width();
            c.move_to((self.x(t, width) - w / 2.).clamp(0., width - w), 105.);
            fg(0.82);
            c.show_text(&value)?;
            Ok(())
        };
        label(self.start)?;
        label(self.end)?;
        // Anchor ticks to local clock boundaries, but project elapsed seconds.
        let secs = self.end - self.start;
        let step = [60, 300, 600, 900, 1800, 3600, 7200, 10800, 21600, 43200]
            .into_iter()
            .find(|&step| (width - 2. * INSET) * step as f64 / secs as f64 >= 64.)
            .unwrap_or(86400);
        let offset = i64::from(
            Local
                .timestamp_opt(self.start, 0)
                .single()
                .map_or(0, |d| d.offset().local_minus_utc()),
        );
        let mut tick = self.start + step - (self.start + offset).rem_euclid(step);
        while tick < self.end {
            let x = self.x(tick, width);
            if x > 62. && x < width - 62. {
                fg(0.13);
                c.set_line_width(1.);
                c.move_to(x, 2.);
                c.line_to(x, 86.);
                c.stroke()?;
                label(tick)?;
            }
            tick += step;
        }
        // The connecting stroke only joins contiguous observations.
        for pair in self.spans.windows(2) {
            if pair[0].end == pair[1].start {
                fg(0.26);
                c.set_line_width(2.);
                let x = self.x(pair[1].start, width);
                c.move_to(x, y(&pair[0]));
                c.line_to(x, y(&pair[1]));
                c.stroke()?;
            }
        }
        for s in &self.spans {
            let color = colors[s.stage];
            let x = self.x(s.start, width);
            let w = self.x(s.end, width) - x;
            let top = y(s) - 8.;
            let r = (w * 0.5).min(4.);
            c.set_source_rgb(
                color.red().into(),
                color.green().into(),
                color.blue().into(),
            );
            let quarter = std::f64::consts::FRAC_PI_2;
            c.new_sub_path();
            for (i, (cx, cy)) in [
                (x + w - r, top + r),
                (x + w - r, top + 16. - r),
                (x + r, top + 16. - r),
                (x + r, top + r),
            ]
            .into_iter()
            .enumerate()
            {
                c.arc(cx, cy, r, (i as f64 - 1.) * quarter, i as f64 * quarter);
            }
            c.close_path();
            c.fill()?;
        }
        if let Some(t) = cursor {
            let x = self.x(t, width);
            fg(0.85);
            c.set_line_width(1.5);
            c.move_to(x, 1.);
            c.line_to(x, 86.);
            c.stroke()?;
            if let Some(s) = self.at(t) {
                c.arc(x, y(s), 3.5, 0., std::f64::consts::TAU);
                c.fill()?;
            }
        }
        Ok(())
    }
}

pub(super) fn stage_legend(present: [bool; 5]) -> (gtk::Box, [gtk::Box; 5], [gtk::Label; 5]) {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.set_homogeneous(true);
    let markers = TONES.map(|tone| {
        let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        dot.add_css_class("phase");
        dot.add_css_class(tone);
        dot.set_valign(gtk::Align::Center);
        dot
    });
    let values = std::array::from_fn(|_| gtk::Label::new(None));
    for (((name, present), marker), time) in history::stage_labels()
        .into_iter()
        .zip(present)
        .zip(&markers)
        .zip(&values)
    {
        if !present {
            continue;
        }
        let col = gtk::Box::new(gtk::Orientation::Vertical, 3);
        let caption = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        caption.set_halign(gtk::Align::Center);
        caption.append(marker);
        let label = gtk::Label::new(Some(name));
        label.add_css_class("dim-label");
        caption.append(&label);
        col.append(&caption);
        time.add_css_class("phase-value");
        col.append(time);
        row.append(&col);
    }
    (row, markers, values)
}

fn timeline(card: &gtk::Box, plot: Timeline, markers: [gtk::Box; 5], range: &str) {
    let area = gtk::DrawingArea::builder()
        .content_height(110)
        .hexpand(true)
        .focusable(true)
        .build();
    let info = gtk::Label::new(Some(range));
    info.add_css_class("caption");
    card.append(&area);
    card.append(&info);
    let plot = Rc::new(plot);
    let cursor = Rc::new(Cell::new(None));
    let selected = cursor.clone();
    let graph = plot.clone();
    area.set_draw_func(move |widget, c, w, _| {
        let colors = markers.each_ref().map(|m| m.color());
        let _ = graph.draw(c, w.into(), widget.color(), &colors, selected.get());
    });
    let area_ref = area.downgrade();
    let default = range.to_owned();
    let data = plot.clone();
    let select = Rc::new(move |at: Option<i64>| {
        if cursor.replace(at) != at
            && let Some(area) = area_ref.upgrade()
        {
            info.set_text(&at.map_or_else(|| default.clone(), |t| data.detail(t)));
            area.queue_draw();
        }
    });
    let motion = gtk::EventControllerMotion::new();
    let hover = select.clone();
    let track = plot.clone();
    motion.connect_motion(move |controller, x, _| {
        if let Some(widget) = controller.widget() {
            hover(Some(track.time(x, widget.width().into())));
        }
    });
    let reset = select.clone();
    motion.connect_leave(move |_| reset(None));
    area.add_controller(motion);
    let keys = gtk::EventControllerKey::new();
    let index = Cell::new(None::<usize>);
    keys.connect_key_pressed(move |_, key, _, _| {
        use gtk::gdk::Key;
        let last = plot.spans.len() - 1;
        let i = match key {
            Key::Right => index.get().map_or(0, |i| (i + 1).min(last)),
            Key::Left => index.get().map_or(last, |i| i.saturating_sub(1)),
            Key::Escape => {
                index.set(None);
                select(None);
                return glib::Propagation::Stop;
            }
            _ => return glib::Propagation::Proceed,
        };
        index.set(Some(i));
        select(Some(plot.spans[i].start));
        glib::Propagation::Stop
    });
    area.add_controller(keys);
}

fn averages(card: &gtk::Box, values: [Option<SleepAverage>; 3], report: &mut Vec<String>) {
    if values.iter().all(Option::is_none) {
        return;
    }
    card.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.set_homogeneous(true);
    for (i, avg) in values.into_iter().enumerate() {
        let Some(avg) = avg else { continue };
        let (v, source) = match avg {
            SleepAverage::TruSleep(n) => (
                n,
                tr!("TruSleep session average", "TruSleep oturum ortalaması").to_owned(),
            ),
            SleepAverage::Samples(n, count) => (
                n,
                tr_format!(
                    "Calculated from sleep samples · {count}",
                    "Uyku ölçümlerinden hesaplandı · {count}"
                ),
            ),
        };
        let (title, value, tone) = match i {
            0 => (
                tr!("Avg. heart rate", "Ortalama KAH"),
                tr_format!("{v} bpm", "{v} atım/dk"),
                "pulse",
            ),
            1 => (
                tr!("Avg. sleep HRV", "Ortalama uyku HRV"),
                format!("{v} ms"),
                "sleep",
            ),
            _ => (
                tr!("Avg. SpO₂", "Ortalama SpO₂"),
                tr_format!("{v}%", "%{v}"),
                "oxygen",
            ),
        };
        let col = gtk::Box::new(gtk::Orientation::Vertical, 4);
        col.set_tooltip_text(Some(&source));
        let label = gtk::Label::new(Some(title));
        label.add_css_class("dim-label");
        col.append(&label);
        let val = gtk::Label::new(Some(&value));
        val.add_css_class("phase-value");
        val.add_css_class(tone);
        col.append(&val);
        row.append(&col);
        report.push(format!("{title}  {value} · {source}"));
    }
    card.append(&row);
}

pub(super) fn content(card: &gtk::Box, summary: &history::TodaySummary) -> String {
    let Some(plot) = Timeline::new(&summary.timeline) else {
        let empty = gtk::Label::new(Some(tr!("No sleep recorded yet", "Henüz uyku kaydı yok")));
        empty.set_vexpand(true);
        card.append(&empty);
        return String::new();
    };
    let stamp = |t| {
        Local
            .timestamp_opt(t, 0)
            .single()
            .unwrap()
            .format("%d.%m %H:%M")
            .to_string()
    };
    let (first, last) = plot.sleep_bounds();
    let range = tr_format!(
        "Sleep onset  {}    ·    Sleep end  {}",
        "Uyku başlangıcı  {}    ·    Uyku bitişi  {}",
        stamp(first),
        stamp(last)
    );
    let mut report = vec![range.clone()];
    let (row, markers, values) = stage_legend(summary.stages.map(|s| s > 0));
    for ((name, seconds), time) in history::stage_labels()
        .into_iter()
        .zip(summary.stages)
        .zip(values)
    {
        if seconds > 0 {
            let value = duration(seconds);
            report.push(format!("{name}  {value}"));
            time.set_text(&value);
        }
    }
    timeline(card, plot, markers, &range);
    card.append(&row);
    averages(card, summary.sleep_averages, &mut report);
    report.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sleep_bounds_exclude_awake_edges_and_later_naps() {
        let spans = [3, 0, 2, 3, 4]
            .into_iter()
            .enumerate()
            .map(|(i, stage)| SleepSpan {
                stage,
                start: i as i64 * 60,
                end: (i as i64 + 1) * 60,
            })
            .collect::<Vec<_>>();
        assert_eq!(Timeline::new(&spans).unwrap().sleep_bounds(), (60, 180));
        assert_eq!(
            Timeline::new(&spans[4..]).unwrap().sleep_bounds(),
            (240, 300)
        );
    }
    #[test]
    fn timeline_scales_durations_and_leaves_gaps_unassigned() -> Result<()> {
        let spans = [
            SleepSpan {
                stage: 0,
                start: 0,
                end: 3600,
            },
            SleepSpan {
                stage: 1,
                start: 3600,
                end: 5400,
            },
            SleepSpan {
                stage: 2,
                start: 6300,
                end: 7200,
            },
        ];
        let plot = Timeline::new(&spans).unwrap();
        assert_eq!(plot.x(3600, 610.), 305.);
        assert_eq!(plot.x(5400, 610.), 455.);
        assert_eq!(plot.at(plot.time(305., 610.)), Some(&spans[1]));
        assert!(plot.at(plot.time(470., 610.)).is_none());
        assert_eq!(plot.at(plot.time(610., 610.)), Some(&spans[2]));
        assert!(plot.detail(3650).contains("0:30"));
        assert!(Timeline::new(&[]).is_none());
        let surface = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 610, 110)?;
        let c = Context::new(&surface)?;
        plot.draw(
            &c,
            610.,
            gtk::gdk::RGBA::BLACK,
            &[gtk::gdk::RGBA::BLUE; 5],
            Some(4000),
        )
    }
}
