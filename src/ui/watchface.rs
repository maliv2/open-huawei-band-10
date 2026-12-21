use super::*;
use band::{
    gallery::{Crop, Photo, SourcePhoto},
    hwt::Package,
};
use std::sync::atomic::AtomicU8;

pub(super) fn add_picker(
    ui: &Rc<Ui>,
    target: &BandSync,
    screen: Option<(u32, u32)>,
    kind: Option<u8>,
    has_list: bool,
) {
    let available = screen == Some(band::hwt::SCREEN) && kind.is_some_and(|v| v != 0) && has_list;
    add_gallery_picker(ui, target, screen, has_list);
    add_store(ui, available.then(|| target.clone()));
    let group = adw::PreferencesGroup::new();
    let button = gtk::Button::with_label(tr!("Choose .hwt…", ".hwt seç…"));
    let detail = if available {
        tr!(
            "Preview a local file before installing. Experimental.",
            "Kurulumdan önce yerel dosyayı önizle. Deneysel."
        )
    } else {
        tr!(
            "Preview only. Sync to check the band’s screen, file format and installed faces.",
            "Yalnızca önizleme. Ekran, dosya biçimi ve yüklü kadranları kontrol etmek için eşitle."
        )
    };
    action_row(
        &group,
        tr!("Install watch face", "Kadran yükle"),
        detail,
        "document-open-symbolic",
        "sleep",
        &button,
    );
    ui.watchfaces.append(&group);
    bind_picker(&button, ui, available.then(|| target.clone()));
}

fn add_gallery_picker(
    ui: &Rc<Ui>,
    target: &BandSync,
    screen: Option<(u32, u32)>,
    has_list: bool,
) {
    let group = adw::PreferencesGroup::new();
    let button = gtk::Button::with_label(tr!("Choose photo…", "Fotoğraf seç…"));
    button.add_css_class("suggested-action");
    let detail = if has_list {
        tr!(
            "Set a custom PNG or JPEG on the band’s built-in Gallery watch face.",
            "Bileklikteki yerleşik Galeri kadranına kendi PNG veya JPEG fotoğrafını yükle."
        )
    } else {
        tr!(
            "Preview only. Sync first to send a custom photo to the Gallery watch face.",
            "Yalnızca önizleme. Galeri kadranına fotoğraf göndermek için önce eşitle."
        )
    };
    action_row(
        &group,
        tr!("Gallery wallpaper", "Galeri duvar kağıdı"),
        detail,
        "image-x-generic-symbolic",
        "steps",
        &button,
    );
    ui.watchfaces.append(&group);
    let target = has_list.then(|| target.clone());
    let dimensions = screen.unwrap_or(band::hwt::SCREEN);
    let weak = Rc::downgrade(ui);
    button.connect_clicked(move |_| {
        let Some(ui) = weak.upgrade() else { return };
        let picker = gtk::FileDialog::new();
        picker.set_title(tr!("Choose a wallpaper photo", "Duvar kağıdı fotoğrafı seç"));
        if let Some(dir) =
            glib::user_special_dir(glib::UserDirectory::Pictures).filter(|p| p.is_dir())
        {
            picker.set_initial_folder(Some(&gio::File::for_path(dir)));
        }
        let filter = gtk::FileFilter::new();
        filter.add_suffix("png");
        filter.add_suffix("jpg");
        filter.add_suffix("jpeg");
        filter.set_name(Some(tr!("Photos (PNG, JPEG)", "Fotoğraflar (PNG, JPEG)")));
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);
        picker.set_filters(Some(&filters));
        let target = target.clone();
        let parent = ui.window.clone();
        picker.open(Some(&parent), gio::Cancellable::NONE, move |selected| {
            if let Ok(file) = selected {
                open_photo(ui, target, file, dimensions);
            }
        });
    });
}

fn open_photo(ui: Rc<Ui>, target: Option<BandSync>, file: gio::File, screen: (u32, u32)) {
    glib::spawn_future_local(async move {
        let result = gio::spawn_blocking(move || {
            let path = file
                .path()
                .context(tr!("Choose a local photo.", "Yerel bir fotoğraf seç."))?;
            SourcePhoto::open(&path)
        })
        .await;
        match result {
            Ok(Ok(source)) => confirm_photo(&ui, target, source, screen),
            Ok(Err(e)) => error(&ui, &format!("{e:#}")),
            Err(_) => error(
                &ui,
                tr!("Photo reader stopped.", "Fotoğraf okuma işlemi durdu."),
            ),
        }
    });
}

fn rgba_to_cairo_surface(image: &image::RgbaImage) -> Option<gtk::cairo::ImageSurface> {
    let width = i32::try_from(image.width()).ok()?;
    let height = i32::try_from(image.height()).ok()?;
    let stride = gtk::cairo::Format::ARgb32.stride_for_width(image.width()).ok()?;
    let mut data = vec![0u8; stride as usize * image.height() as usize];
    for (y, row) in image.rows().enumerate() {
        let dst_row = &mut data[y * stride as usize..];
        for (x, px) in row.enumerate() {
            let [r, g, b, a] = px.0;
            let argb =
                (u32::from(a) << 24) | (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b);
            dst_row[x * 4..x * 4 + 4].copy_from_slice(&argb.to_ne_bytes());
        }
    }
    gtk::cairo::ImageSurface::create_for_data(
        data,
        gtk::cairo::Format::ARgb32,
        width,
        height,
        stride,
    )
    .ok()
}

fn rounded_rect_path(cr: &gtk::cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w * 0.5).min(h * 0.5);
    let half_pi = std::f64::consts::FRAC_PI_2;
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -half_pi, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, half_pi);
    cr.arc(x + r, y + h - r, r, half_pi, std::f64::consts::PI);
    cr.arc(x + r, y + r, r, std::f64::consts::PI, 3.0 * half_pi);
    cr.close_path();
}

fn confirm_photo(ui: &Rc<Ui>, target: Option<BandSync>, source: SourcePhoto, screen: (u32, u32)) {
    let heading = if source.title.is_empty() {
        tr!("Adjust photo", "Fotoğrafı ayarla")
    } else {
        &source.title
    };
    let dialog = adw::Dialog::builder()
        .title(heading)
        .content_width(360)
        .content_height(520)
        .build();
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&adw::HeaderBar::new());

    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(12);
    content.set_margin_bottom(18);
    content.set_margin_start(18);
    content.set_margin_end(18);

    let preview_h = 310i32;
    let preview_w = ((f64::from(preview_h) * f64::from(screen.0) / f64::from(screen.1)).round()
        as i32)
        .clamp(120, 260);
    let source = Rc::new(source);
    let surface = Rc::new(rgba_to_cairo_surface(&source.image));
    let crop = Rc::new(Cell::new(Crop::default()));

    let area = gtk::DrawingArea::new();
    area.set_content_width(preview_w);
    area.set_content_height(preview_h);
    area.set_halign(gtk::Align::Center);
    area.set_focusable(true);
    area.set_cursor_from_name(Some("grab"));

    {
        let source = source.clone();
        let surface = surface.clone();
        let crop = crop.clone();
        area.set_draw_func(move |_, cr, w, h| {
            let w = f64::from(w);
            let h = f64::from(h);
            let pad = 3.0;
            let fw = (w - pad * 2.0).max(1.0);
            let fh = (h - pad * 2.0).max(1.0);
            let radius = 22.0;

            let _ = cr.save();
            rounded_rect_path(cr, pad, pad, fw, fh, radius);
            cr.clip();
            cr.set_source_rgb(0.08, 0.08, 0.09);
            let _ = cr.paint();

            if let Some(ref surf) = *surface {
                let (sx, sy, cw, ch) = source.crop_rect(screen, crop.get());
                let scale_x = fw / cw;
                let scale_y = fh / ch;
                cr.translate(pad - sx * scale_x, pad - sy * scale_y);
                cr.scale(scale_x, scale_y);
                let _ = cr.set_source_surface(surf, 0.0, 0.0);
                let _ = cr.paint();
            }
            let _ = cr.restore();

            // Subtle Band bezel outline
            rounded_rect_path(cr, pad, pad, fw, fh, radius);
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.28);
            cr.set_line_width(1.5);
            let _ = cr.stroke();
        });
    }

    // Drag to pan 1:1 with cursor movement. Claim sequence in Capture phase so
    // window drag handles never steal pointer input from the photo canvas.
    let drag = gtk::GestureDrag::new();
    drag.set_button(1);
    drag.set_propagation_phase(gtk::PropagationPhase::Capture);
    let drag_start = Rc::new(Cell::new(Crop::default()));
    {
        let crop = crop.clone();
        let drag_start = drag_start.clone();
        let area_ref = area.clone();
        drag.connect_drag_begin(move |gesture, _, _| {
            gesture.set_state(gtk::EventSequenceState::Claimed);
            drag_start.set(crop.get());
            area_ref.set_cursor_from_name(Some("grabbing"));
        });
    }
    {
        let source = source.clone();
        let crop = crop.clone();
        let drag_start = drag_start.clone();
        let area_ref = area.clone();
        drag.connect_drag_update(move |gesture, dx, dy| {
            gesture.set_state(gtk::EventSequenceState::Claimed);
            let start = drag_start.get();
            let (_, _, cw, ch) = source.crop_rect(screen, start);
            let sw = f64::from(source.image.width().max(1));
            let sh = f64::from(source.image.height().max(1));
            let fw = f64::from(preview_w - 6).max(1.0);
            let fh = f64::from(preview_h - 6).max(1.0);
            let max_x = ((sw - cw) * 0.5).max(0.0);
            let max_y = ((sh - ch) * 0.5).max(0.0);
            let pan_x = if max_x > 0.5 {
                start.pan_x - (dx * (cw / fw)) / max_x
            } else {
                0.0
            };
            let pan_y = if max_y > 0.5 {
                start.pan_y - (dy * (ch / fh)) / max_y
            } else {
                0.0
            };
            crop.set(
                Crop {
                    zoom: start.zoom,
                    pan_x,
                    pan_y,
                }
                .clamped(),
            );
            area_ref.queue_draw();
        });
    }
    {
        let area_ref = area.clone();
        drag.connect_drag_end(move |_, _, _| {
            area_ref.set_cursor_from_name(Some("grab"));
        });
    }
    area.add_controller(drag);

    // Zoom slider + reset button
    let controls = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    controls.set_halign(gtk::Align::Center);
    let zoom_label = gtk::Label::new(Some(tr!("Zoom", "Yakınlaştır")));
    zoom_label.add_css_class("dim-label");
    let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 1.0, 4.0, 0.05);
    scale.set_value(1.0);
    scale.set_size_request(150, -1);
    scale.set_draw_value(false);
    let reset_btn = gtk::Button::with_label(tr!("Center", "Ortala"));
    reset_btn.add_css_class("flat");
    controls.append(&zoom_label);
    controls.append(&scale);
    controls.append(&reset_btn);

    {
        let crop = crop.clone();
        let area_ref = area.clone();
        scale.connect_value_changed(move |s| {
            let mut c = crop.get();
            c.zoom = s.value();
            crop.set(c.clamped());
            area_ref.queue_draw();
        });
    }
    {
        let crop = crop.clone();
        let area_ref = area.clone();
        let scale_ref = scale.clone();
        reset_btn.connect_clicked(move |_| {
            crop.set(Crop::default());
            scale_ref.set_value(1.0);
            area_ref.queue_draw();
        });
    }

    // Scroll wheel to zoom smoothly
    let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
    {
        let scale_ref = scale.clone();
        scroll.connect_scroll(move |_, _, dy| {
            let next = (scale_ref.value() - dy * 0.15).clamp(1.0, 4.0);
            scale_ref.set_value(next);
            glib::Propagation::Stop
        });
    }
    area.add_controller(scroll);

    content.append(&area);
    content.append(&controls);

    let hint = gtk::Label::new(Some(&format!(
        "{} × {}  ·  {}",
        screen.0,
        screen.1,
        tr!(
            "Drag to pan, scroll or slide to zoom.",
            "Sürükleyerek kaydır, kaydırma tekerleği veya çubukla yakınlaştır."
        )
    )));
    hint.add_css_class("dim-label");
    hint.set_wrap(true);
    hint.set_justify(gtk::Justification::Center);
    content.append(&hint);

    if target.is_none() {
        content.append(&text(tr!(
            "Sync with the band first to upload a Gallery wallpaper.",
            "Galeri duvar kağıdı yüklemek için önce bileklikle eşitle."
        )));
    }

    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_homogeneous(true);
    let cancel_btn = gtk::Button::with_label(tr!("Cancel", "Vazgeç"));
    cancel_btn.add_css_class("pill");
    {
        let dlg = dialog.clone();
        cancel_btn.connect_clicked(move |_| {
            dlg.close();
        });
    }
    buttons.append(&cancel_btn);

    if let Some(target) = target {
        let upload_btn = gtk::Button::with_label(tr!("Upload wallpaper", "Duvar kağıdını yükle"));
        upload_btn.add_css_class("suggested-action");
        upload_btn.add_css_class("pill");
        let weak = Rc::downgrade(ui);
        let dlg = dialog.clone();
        upload_btn.connect_clicked(move |_| {
            dlg.close();
            let Some(ui) = weak.upgrade() else { return };
            let src = (*source).clone();
            let selected_crop = crop.get();
            let target = target.clone();
            glib::spawn_future_local(async move {
                let rendered =
                    gio::spawn_blocking(move || src.render(screen, selected_crop)).await;
                match rendered {
                    Ok(Ok(photo)) => upload_photo(ui, target, photo),
                    Ok(Err(e)) => error(&ui, &format!("{e:#}")),
                    Err(_) => error(
                        &ui,
                        tr!("Could not crop photo.", "Fotoğraf kırpılamadı."),
                    ),
                }
            });
        });
        buttons.append(&upload_btn);
    }
    content.append(&buttons);

    toolbar.set_content(Some(&content));
    dialog.set_child(Some(&toolbar));
    dialog.present(Some(&ui.window));
}

fn upload_photo(ui: Rc<Ui>, target: BandSync, photo: Photo) {
    if ui
        .sync_target
        .borrow()
        .as_ref()
        .is_none_or(|selected| selected.band.address != target.band.address)
    {
        error(
            &ui,
            tr!("The selected band changed.", "Seçilen bileklik değişti."),
        );
        return;
    }
    if ui.device_busy.replace(true) {
        error(
            &ui,
            tr!(
                "Wait for the Bluetooth operation to finish.",
                "Bluetooth işleminin bitmesini bekle."
            ),
        );
        return;
    }
    let dialog = adw::AlertDialog::new(
        Some(tr!("Uploading wallpaper", "Duvar kağıdı yükleniyor")),
        Some(tr!("Keep the band nearby.", "Bilekliği yakında tut.")),
    );
    dialog.set_can_close(false);
    let bar = gtk::ProgressBar::new();
    bar.set_show_text(true);
    dialog.set_extra_child(Some(&bar));
    dialog.present(Some(&ui.window));
    let progress = Arc::new(AtomicU8::new(0));
    let value = progress.clone();
    let timer = glib::timeout_add_local(Duration::from_millis(150), move || {
        let percent = value.load(Ordering::Relaxed);
        bar.set_fraction(f64::from(percent) / 100.);
        bar.set_text(match percent {
            0 => Some(tr!("Preparing…", "Hazırlanıyor…")),
            99.. => Some(tr!("Finishing…", "Tamamlanıyor…")),
            _ => None,
        });
        glib::ControlFlow::Continue
    });
    let band = target.band.clone();
    glib::spawn_future_local(async move {
        let result = gio::spawn_blocking(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?
                .block_on(band::upload_gallery_photo(band, photo, progress))
        })
        .await;
        timer.remove();
        ui.device_busy.set(false);
        dialog.set_extra_child(gtk::Widget::NONE);
        dialog.set_can_close(true);
        dialog.add_response("close", tr!("Close", "Kapat"));
        dialog.set_close_response("close");
        let (heading, body) = match result {
            Ok(Ok(())) => (
                tr!("Wallpaper uploaded", "Duvar kağıdı yüklendi"),
                tr!(
                    "Select the Gallery watch face on the band to see your photo.",
                    "Fotoğrafını görmek için bileklikte Galeri kadranını seç."
                )
                .to_owned(),
            ),
            Ok(Err(e)) => (
                tr!("Upload incomplete", "Yükleme tamamlanamadı"),
                format!("{e:#}"),
            ),
            Err(_) => (
                tr!("Upload stopped", "Aktarım durdu"),
                tr!(
                    "Check the band before retrying.",
                    "Tekrar denemeden önce bilekliği kontrol et."
                )
                .to_owned(),
            ),
        };
        dialog.set_heading(Some(heading));
        dialog.set_body(&body);
        if ui
            .sync_target
            .borrow()
            .as_ref()
            .is_some_and(|selected| selected.band.address == target.band.address)
        {
            load_device_features(&ui, target);
        }
    });
}

fn bind_picker(button: &gtk::Button, ui: &Rc<Ui>, target: Option<BandSync>) {
    let weak = Rc::downgrade(ui);
    button.connect_clicked(move |_| {
        let Some(ui) = weak.upgrade() else { return };
        let picker = gtk::FileDialog::new();
        picker.set_title(tr!("Choose a Huawei watch face", "Huawei kadranı seç"));
        if let Some(dir) =
            glib::user_special_dir(glib::UserDirectory::Downloads).filter(|p| p.is_dir())
        {
            picker.set_initial_folder(Some(&gio::File::for_path(dir)));
        }
        let filter = gtk::FileFilter::new();
        filter.add_suffix("hwt");
        filter.set_name(Some("Huawei (.hwt)"));
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);
        picker.set_filters(Some(&filters));
        let target = target.clone();
        let parent = ui.window.clone();
        picker.open(Some(&parent), gio::Cancellable::NONE, move |selected| {
            if let Ok(file) = selected {
                open_file(ui, target, file);
            }
        });
    });
}

fn open_file(ui: Rc<Ui>, target: Option<BandSync>, file: gio::File) {
    glib::spawn_future_local(async move {
        let result = gio::spawn_blocking(move || {
            let path = file
                .path()
                .context(tr!("Choose a local file.", "Yerel bir dosya seç."))?;
            Package::open(&path)
        })
        .await;
        match result {
            Ok(Ok(package)) => confirm(&ui, target, package),
            Ok(Err(e)) => error(&ui, &format!("{e:#}")),
            Err(_) => error(
                &ui,
                tr!("File reader stopped.", "Dosya okuma işlemi durdu."),
            ),
        }
    });
}

fn error(ui: &Ui, reason: &str) {
    let dialog = adw::AlertDialog::new(
        Some(tr!("Could not install watch face", "Kadran yüklenemedi")),
        Some(reason),
    );
    dialog.add_response("close", tr!("Close", "Kapat"));
    dialog.present(Some(&ui.window));
}

fn cover(image: image::RgbaImage) -> gtk::Picture {
    let (width, height) = image.dimensions();
    let texture = gtk::gdk::MemoryTexture::new(
        width as i32,
        height as i32,
        gtk::gdk::MemoryFormat::R8g8b8a8,
        &glib::Bytes::from_owned(image.into_raw()),
        width as usize * 4,
    );
    gtk::Picture::for_paintable(&texture)
}

fn preview(package: &mut Package, available: bool) -> adw::AlertDialog {
    let heading = if package.title.is_empty() {
        tr!("Watch face preview", "Kadran önizlemesi")
    } else {
        &package.title
    };
    let dialog = adw::AlertDialog::new(Some(heading), None);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
    if let Some(image) = package.preview.take() {
        let picture = cover(image);
        picture.set_size_request(118, 224);
        picture.set_halign(gtk::Align::Center);
        content.append(&picture);
    } else {
        content.append(&text(tr!(
            "No readable cover image.",
            "Okunabilir kapak görseli yok."
        )));
    }
    let details = gtk::Label::new(Some(&format!(
        "194 × 368  ·  {} KiB",
        package.size().div_ceil(1024)
    )));
    details.add_css_class("dim-label");
    content.append(&details);
    let explanation = if available {
        tr!(
            "Experimental. Install and activate this face? Keep the band nearby. Firmware may reject the file.",
            "Deneysel. Kadran yüklenip etkinleştirilsin mi? Bilekliği yakında tut. Bileklik yazılımı dosyayı reddedebilir."
        )
    } else {
        tr!(
            "Cannot verify band compatibility. Sync and try again.",
            "Bileklik uyumluluğu doğrulanamadı. Eşitleyip tekrar dene."
        )
    };
    content.append(&text(explanation));
    dialog.set_extra_child(Some(&content));
    dialog.add_response("cancel", tr!("Cancel", "Vazgeç"));
    if available {
        dialog.add_response("install", tr!("Install & activate", "Yükle ve etkinleştir"));
        dialog.set_response_appearance("install", adw::ResponseAppearance::Suggested);
    }
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    dialog
}

fn confirm(ui: &Rc<Ui>, target: Option<BandSync>, mut package: Package) {
    let dialog = preview(&mut package, target.is_some());
    let Some(target) = target else {
        dialog.present(Some(&ui.window));
        return;
    };
    let holder = RefCell::new(Some(package));
    let weak = Rc::downgrade(ui);
    dialog.connect_response(Some("install"), move |_, _| {
        if let (Some(ui), Some(package)) = (weak.upgrade(), holder.take()) {
            upload(ui, target.clone(), package);
        }
    });
    dialog.present(Some(&ui.window));
}

fn upload(ui: Rc<Ui>, target: BandSync, package: Package) {
    if ui
        .sync_target
        .borrow()
        .as_ref()
        .is_none_or(|selected| selected.band.address != target.band.address)
    {
        error(
            &ui,
            tr!("The selected band changed.", "Seçilen bileklik değişti."),
        );
        return;
    }
    if ui.device_busy.replace(true) {
        error(
            &ui,
            tr!(
                "Wait for the Bluetooth operation to finish.",
                "Bluetooth işleminin bitmesini bekle."
            ),
        );
        return;
    }
    let dialog = adw::AlertDialog::new(
        Some(tr!("Installing watch face", "Kadran yükleniyor")),
        Some(tr!("Keep the band nearby.", "Bilekliği yakında tut.")),
    );
    dialog.set_can_close(false);
    let bar = gtk::ProgressBar::new();
    bar.set_show_text(true);
    dialog.set_extra_child(Some(&bar));
    dialog.present(Some(&ui.window));
    let progress = Arc::new(AtomicU8::new(0));
    let value = progress.clone();
    let timer = glib::timeout_add_local(Duration::from_millis(150), move || {
        let percent = value.load(Ordering::Relaxed);
        bar.set_fraction(f64::from(percent) / 100.);
        bar.set_text(match percent {
            0 => Some(tr!("Preparing…", "Hazırlanıyor…")),
            99.. => Some(tr!("Checking installation…", "Kurulum doğrulanıyor…")),
            _ => None,
        });
        glib::ControlFlow::Continue
    });
    let band = target.band.clone();
    glib::spawn_future_local(async move {
        let result = gio::spawn_blocking(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?
                .block_on(band::upload_watchface(band, package, progress))
        })
        .await;
        timer.remove();
        ui.device_busy.set(false);
        dialog.set_extra_child(gtk::Widget::NONE);
        dialog.set_can_close(true);
        dialog.add_response("close", tr!("Close", "Kapat"));
        dialog.set_close_response("close");
        let (heading, body) = match result {
            Ok(Ok(())) => (
                tr!("Watch face installed", "Kadran yüklendi"),
                tr!("The new watch face is active.", "Yeni kadran etkin.").to_owned(),
            ),
            Ok(Err(e)) => (
                tr!("Installation incomplete", "Kurulum tamamlanamadı"),
                format!("{e:#}"),
            ),
            Err(_) => (
                tr!("Upload stopped", "Aktarım durdu"),
                tr!(
                    "Check the band before retrying.",
                    "Tekrar denemeden önce bilekliği kontrol et."
                )
                .to_owned(),
            ),
        };
        dialog.set_heading(Some(heading));
        dialog.set_body(&body);
        if ui
            .sync_target
            .borrow()
            .as_ref()
            .is_some_and(|selected| selected.band.address == target.band.address)
        {
            load_device_features(&ui, target);
        }
    });
}

pub(super) fn add_store(ui: &Rc<Ui>, target: Option<BandSync>) {
    let group = adw::PreferencesGroup::new();
    let browse = gtk::Button::with_label(tr!("Browse", "Keşfet"));
    browse.add_css_class("suggested-action");

    action_row(
        &group,
        tr!("Watch face store", "Kadran mağazası"),
        tr!(
            "Explore web catalogs or open a downloaded .hwt file.",
            "Web kataloglarını keşfet veya indirdiğin .hwt dosyasını aç."
        ),
        "view-grid-symbolic",
        "sleep",
        &browse,
    );
    ui.watchfaces.append(&group);
    let weak = Rc::downgrade(ui);
    browse.connect_clicked(move |_| {
        let Some(ui) = weak.upgrade() else { return };
        let import = gtk::Button::with_label(tr!("Open .hwt…", ".hwt aç…"));
        bind_picker(&import, &ui, target.clone());
        let drop = gtk::DropTarget::new(gio::File::static_type(), gtk::gdk::DragAction::COPY);
        let receiver = Rc::downgrade(&ui);
        let destination = target.clone();
        drop.connect_drop(move |_, value, _, _| {
            let (Some(ui), Ok(file)) = (receiver.upgrade(), value.get::<gio::File>()) else {
                return false;
            };
            open_file(ui, destination.clone(), file);
            true
        });
        let dialog = store(&import);
        dialog.add_controller(drop);
        dialog.present(Some(&ui.window));
    });
}

fn web_catalogs(import: &gtk::Button) -> gtk::ScrolledWindow {
    let (scroll, content) = page_clamped(560);
    let band = adw::PreferencesGroup::new();
    band.set_title("Huawei Band 10");
    band.set_description(Some(tr!(
        "Links open in your browser. Some sites require an account or payment.",
        "Bağlantılar tarayıcıda açılır. Bazı siteler üyelik veya ödeme isteyebilir."
    )));
    let older = adw::PreferencesGroup::new();
    older.set_title(tr!("Band 6 archives", "Band 6 arşivleri"));
    older.set_description(Some(tr!(
        "Band 10 compatibility varies by file.",
        "Band 10 uyumluluğu dosyaya göre değişir."
    )));
    for (group, name, url, summary) in [
        (
            &band,
            "4PDA",
            "https://4pda.to/forum/index.php?showtopic=1025248&st=560",
            tr!(
                "Community .hwt files for Band 6–10 · Russian forum",
                "Band 6–10 için topluluk .hwt dosyaları · Rusça forum"
            ),
        ),
        (
            &band,
            "GoTo.WF",
            "https://goto.wf/band6",
            tr!(
                "Designer collections · Install via Huawei Health",
                "Tasarımcı koleksiyonları · Huawei Health ile kurulum"
            ),
        ),
        (
            &older,
            "Amazfit Watch Faces",
            "https://amazfitwatchfaces.com/h-band-6/fresh",
            tr!(
                "Filter by analog, digital, weather or activity",
                "Analog, dijital, hava durumu ve aktivite filtreleri"
            ),
        ),
        (
            &older,
            "HHBand6",
            "https://t.me/s/HHBand6",
            tr!(
                "Preview posts and .hwt files on Telegram",
                "Telegram’da önizlemeler ve .hwt dosyaları"
            ),
        ),
    ] {
        let row = adw::ActionRow::builder()
            .title(name)
            .subtitle(summary)
            .build();
        let link = gtk::LinkButton::with_label(url, tr!("Open", "Aç"));
        link.set_valign(gtk::Align::Center);
        link.set_tooltip_text(Some(url));
        row.add_suffix(&link);
        row.set_activatable_widget(Some(&link));
        group.add(&row);
    }
    content.append(&band);
    content.append(&older);
    let files = adw::PreferencesGroup::new();
    action_row(
        &files,
        tr!("Downloaded a watch face?", "Kadran indirdin mi?"),
        tr!(
            "Drop a trusted 194 × 368 .hwt file here or open it to preview.",
            "Güvendiğin 194 × 368 .hwt dosyasını buraya sürükle veya önizlemek için aç."
        ),
        "folder-download-symbolic",
        "sleep",
        import,
    );
    content.append(&files);
    scroll
}

fn store(import: &gtk::Button) -> adw::Dialog {
    let dialog = adw::Dialog::builder()
        .title(tr!("Watch face store", "Kadran mağazası"))
        .content_width(560)
        .content_height(640)
        .build();
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&adw::HeaderBar::new());
    toolbar.set_content(Some(&web_catalogs(import)));
    dialog.set_child(Some(&toolbar));
    dialog
}
