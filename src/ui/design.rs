use super::*;
use chart::Metric;

pub(super) fn install() {
    let provider = gtk::CssProvider::new();
    let update = move |manager: &adw::StyleManager, css: &gtk::CssProvider| {
        let palette = if manager.is_dark() {
            include_str!("dark.css")
        } else {
            include_str!("light.css")
        };
        css.load_from_data(&format!("{palette}\n{}", include_str!("style.css")));
    };
    let manager = adw::StyleManager::default();
    update(&manager, &provider);
    gtk::style_context_add_provider_for_display(
        &gtk::gdk::Display::default().unwrap(),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    manager.connect_dark_notify(move |m| update(m, &provider));
}

pub(super) fn badge(icon: &str, tone: &str) -> gtk::Image {
    let image = gtk::Image::from_icon_name(icon);
    image.set_pixel_size(18);
    image.set_valign(gtk::Align::Center);
    image.add_css_class("badge");
    image.add_css_class(tone);
    image
}

pub(super) fn heading(title: &str, icon: &str, tone: &str) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.append(&badge(icon, tone));
    let label = text(title);
    label.set_selectable(false);
    label.add_css_class("title-1");
    row.append(&label);
    row
}

impl Metric {
    pub(super) fn tone(self) -> &'static str {
        match self {
            Self::Pulse => "pulse",
            Self::Stress => "stress",
            Self::Oxygen => "oxygen",
            Self::Sleep => "sleep",
            Self::Steps => "steps",
            Self::Calories => "calories",
            Self::Distance => "distance",
        }
    }

    pub(super) fn icon(self, size: i32) -> gtk::DrawingArea {
        let area = gtk::DrawingArea::builder()
            .content_width(size)
            .content_height(size)
            .halign(gtk::Align::Center)
            .valign(gtk::Align::Center)
            .build();
        area.add_css_class(self.tone());
        area.set_draw_func(move |widget, c, w, h| {
            c.scale(w as f64 / 32., h as f64 / 32.);
            let color = widget.color();
            c.set_source_rgb(
                color.red().into(),
                color.green().into(),
                color.blue().into(),
            );
            c.set_line_width(2.6);
            c.set_line_cap(gtk::cairo::LineCap::Round);
            c.set_line_join(gtk::cairo::LineJoin::Round);
            self.draw_icon(c);
        });
        area
    }

    fn draw_icon(self, c: &gtk::cairo::Context) {
        use std::f64::consts::TAU;
        match self {
            Self::Pulse => {
                c.move_to(16., 29.);
                c.curve_to(11., 24., 2., 18., 2., 11.);
                c.curve_to(2., 3., 11., 0., 16., 7.);
                c.curve_to(21., 0., 30., 3., 30., 11.);
                c.curve_to(30., 18., 21., 24., 16., 29.);
            }
            Self::Oxygen => {
                c.move_to(16., 2.);
                c.curve_to(13., 7., 6., 14., 6., 20.);
                c.curve_to(6., 33., 26., 33., 26., 20.);
                c.curve_to(26., 14., 19., 7., 16., 2.);
            }
            Self::Stress => {
                for _ in 0..2 {
                    c.move_to(16., 8.);
                    c.curve_to(16., 2., 9., 2., 9., 7.);
                    c.curve_to(5., 6., 3., 10., 5., 14.);
                    c.curve_to(0., 17., 3., 23., 7., 23.);
                    c.curve_to(8., 30., 16., 29., 16., 24.);
                    c.line_to(16., 8.);
                    c.move_to(5., 14.);
                    c.curve_to(9., 13., 10., 16., 10., 17.);
                    c.move_to(16., 13.);
                    c.curve_to(14., 13., 12., 11., 12., 10.);
                    c.move_to(16., 23.);
                    c.curve_to(15., 20., 12., 20., 11., 21.);
                    let _ = c.stroke();
                    c.translate(32., 0.);
                    c.scale(-1., 1.);
                }
            }
            Self::Sleep => {
                c.move_to(10., 4.);
                c.curve_to(-4., 13., 5., 35., 22., 28.);
                c.line_to(27., 24.);
                c.curve_to(16., 24., 8., 15., 10., 4.);
                let _ = c.stroke();
                for (x, y, r) in [(21., 8., 6.), (28., 16., 3.5)] {
                    c.new_sub_path();
                    for i in 0..10 {
                        let a = (i as f64 / 10. - 0.25) * TAU;
                        let radius = if i % 2 == 0 { r } else { r * 0.48 };
                        c.line_to(x + radius * a.cos(), y + radius * a.sin());
                    }
                    c.close_path();
                }
            }
            Self::Steps => {
                for (x, y, r) in [
                    (23., 5., 3.3),
                    (16., 5., 2.3),
                    (11., 7., 1.8),
                    (7.5, 10., 1.4),
                    (6., 14., 1.1),
                ] {
                    c.new_sub_path();
                    c.arc(x, y, r, 0., TAU);
                }
                c.new_sub_path();
                c.move_to(9., 26.);
                c.curve_to(11., 22., 3., 14., 15., 10.);
                c.curve_to(24., 7., 28., 16., 20., 19.);
                c.curve_to(14., 21., 21., 26., 17., 30.);
                c.curve_to(13., 33., 8., 30., 9., 26.);
            }
            Self::Calories => {
                c.move_to(19., 1.);
                c.curve_to(16., 11., 29., 11., 27., 21.);
                c.curve_to(25., 34., 3., 33., 5., 18.);
                c.line_to(8., 12.);
                c.curve_to(8., 18., 10., 19., 12., 19.);
                c.curve_to(9., 12., 14., 5., 19., 1.);
                c.close_path();
                c.move_to(16., 15.);
                c.curve_to(17., 21., 10., 23., 14., 26.);
                c.curve_to(20., 30., 25., 21., 16., 15.);
                c.set_fill_rule(gtk::cairo::FillRule::EvenOdd);
            }
            Self::Distance => {
                c.arc(16., 12., 4., 0., TAU);
                c.new_sub_path();
                c.move_to(16., 30.);
                c.curve_to(-20., -7., 52., -7., 16., 30.);
                let _ = c.stroke();
            }
        }
        let _ = c.fill();
    }
}

pub(super) fn artwork(height: i32) -> gtk::Picture {
    let bytes = glib::Bytes::from_static(include_bytes!("../../omarchy/mali.huawei-band/band.png"));
    let texture = gtk::gdk::Texture::from_bytes(&bytes).expect("embedded band artwork");
    let image = gtk::Picture::for_paintable(&texture);
    image.set_size_request(height * 2 / 3, height);
    image.set_content_fit(gtk::ContentFit::Contain);

    image
}

pub(super) fn empty_state(ui: &Ui, message: &str) -> gtk::Box {
    let card = section_card();
    card.append(
        &adw::Clamp::builder()
            .maximum_size(124)
            .tightening_threshold(90)
            .child(&artwork(180))
            .build(),
    );
    let label = text(message);
    label.set_selectable(false);
    label.set_justify(gtk::Justification::Center);
    label.set_halign(gtk::Align::Center);
    label.add_css_class("heading");
    card.append(&label);
    let open = gtk::Button::with_label(tr!("Go to band", "Bilekliğe git"));
    open.set_halign(gtk::Align::Center);
    open.add_css_class("pill");
    let stack = ui.stack.downgrade();
    open.connect_clicked(move |_| {
        if let Some(stack) = stack.upgrade() {
            stack.set_visible_child_name("device");
        }
    });
    card.append(&open);
    card
}
