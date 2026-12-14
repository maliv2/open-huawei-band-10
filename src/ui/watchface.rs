use super::*;
use band::hwt::Package;
use std::sync::atomic::AtomicU8;

pub(super) fn add_picker(
    ui: &Rc<Ui>,
    target: &BandSync,
    screen: Option<(u32, u32)>,
    kind: Option<u8>,
    has_list: bool,
) {
    let available = screen == Some(band::hwt::SCREEN) && kind.is_some_and(|v| v != 0) && has_list;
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
            "Explore web catalogs or install a featured face.",
            "Web kataloglarını keşfet veya öne çıkan kadranlardan birini yükle."
        ),
        "view-grid-symbolic",
        "sleep",
        &browse,
    );
    ui.watchfaces.append(&group);
    let weak = Rc::downgrade(ui);
    browse.connect_clicked(move |_| {
        let Some(ui) = weak.upgrade() else { return };
        let weak = Rc::downgrade(&ui);
        let target = target.clone();
        let import = gtk::Button::with_label(tr!("Open .hwt…", ".hwt aç…"));
        bind_picker(&import, &ui, target.clone());
        let drop = gtk::DropTarget::new(gio::File::static_type(), gtk::gdk::DragAction::COPY);
        let receiver = weak.clone();
        let destination = target.clone();
        drop.connect_drop(move |_, value, _, _| {
            let (Some(ui), Ok(file)) = (receiver.upgrade(), value.get::<gio::File>()) else {
                return false;
            };
            open_file(ui, destination.clone(), file);
            true
        });
        let dialog = store(&import, move |package| {
            if let Some(ui) = weak.upgrade() {
                confirm(&ui, target.clone(), package);
            }
        });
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

fn store(import: &gtk::Button, select: impl Fn(Package) + 'static) -> adw::Dialog {
    let dialog = adw::Dialog::builder()
        .title(tr!("Watch face store", "Kadran mağazası"))
        .content_width(560)
        .content_height(640)
        .build();
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&adw::HeaderBar::new());
    let pages = gtk::Stack::new();
    pages.add_titled(
        &web_catalogs(import),
        Some("web"),
        tr!("Web catalogs", "Web katalogları"),
    );
    let (scroll, content) = page_clamped(560);
    let count = crate::catalog::FACES.len();
    pages.add_titled(
        &scroll,
        Some("featured"),
        &tr_format!(
            "Featured ({count}) · GitHub",
            "Öne çıkanlar ({count}) · GitHub"
        ),
    );
    let tabs = gtk::StackSwitcher::builder()
        .stack(&pages)
        .halign(gtk::Align::Center)
        .margin_bottom(8)
        .build();
    toolbar.add_top_bar(&tabs);
    let source = gtk::LinkButton::with_label(
        "https://github.com/noname-03/huawei-band10",
        "noname-03 · GitHub",
    );
    source.set_halign(gtk::Align::Center);
    content.append(&source);
    let grid = gtk::FlowBox::builder()
        .homogeneous(true)
        .selection_mode(gtk::SelectionMode::None)
        .min_children_per_line(2)
        .max_children_per_line(3)
        .column_spacing(6)
        .row_spacing(6)
        .build();
    content.append(&grid);
    toolbar.set_content(Some(&pages));
    dialog.set_child(Some(&toolbar));

    let select: Rc<dyn Fn(Package)> = Rc::new(select);
    let weak = dialog.downgrade();
    pages.connect_visible_child_name_notify(move |pages| {
        if pages.visible_child_name().as_deref() == Some("featured")
            && grid.first_child().is_none()
            && let Some(dialog) = weak.upgrade()
        {
            populate(&dialog, &content, &grid, select.clone());
        }
    });
    dialog
}

fn populate(
    dialog: &adw::Dialog,
    content: &gtk::Box,
    grid: &gtk::FlowBox,
    select: Rc<dyn Fn(Package)>,
) {
    use futures_util::{StreamExt, stream};
    let cache = glib::user_cache_dir().join("huawei-band-linux/watchfaces");
    let mut jobs = Vec::new();
    for face in crate::catalog::FACES {
        let card = gtk::Button::new();
        card.add_css_class("card");
        card.set_sensitive(false);
        let stack = gtk::Box::new(gtk::Orientation::Vertical, 8);
        stack.set_margin_top(12);
        stack.set_margin_bottom(12);
        let spinner = gtk::Spinner::new();
        spinner.set_height_request(168);
        spinner.start();
        stack.append(&spinner);
        let label = gtk::Label::new(Some(face.name));
        label.add_css_class("heading");
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        label.set_width_chars(11);
        stack.append(&label);
        card.set_child(Some(&stack));
        grid.insert(&card, -1);
        let select = select.clone();
        let cache = cache.clone();
        jobs.push(async move {
            let result = gio::spawn_blocking(move || face.load(&cache)).await;
            stack.remove(&spinner);
            match result {
                Ok(Ok(package)) => {
                    if let Some(image) = &package.preview {
                        let picture = cover(image::imageops::thumbnail(image, 89, 168));
                        picture.set_size_request(89, 168);
                        picture.set_halign(gtk::Align::Center);
                        stack.prepend(&picture);
                    }
                    card.set_sensitive(true);
                    card.connect_clicked(move |_| select(package.clone()));
                    true
                }
                _ => {
                    let failed = gtk::Label::new(Some(tr!("Unavailable", "Alınamadı")));
                    failed.set_height_request(168);
                    stack.prepend(&failed);
                    false
                }
            }
        });
    }
    let retry = gtk::Button::with_label(tr!(
        "Retry failed downloads",
        "İndirilemeyenleri tekrar dene"
    ));
    retry.set_visible(false);
    retry.set_halign(gtk::Align::Center);
    content.insert_child_after(&retry, content.first_child().as_ref());
    let weak = dialog.downgrade();
    let grid = grid.downgrade();
    let content = content.downgrade();
    retry.connect_clicked(move |retry| {
        if let (Some(dialog), Some(content), Some(grid)) =
            (weak.upgrade(), content.upgrade(), grid.upgrade())
        {
            content.remove(retry);
            while let Some(child) = grid.first_child() {
                grid.remove(&child);
            }
            populate(&dialog, &content, &grid, select.clone());
        }
    });
    let task = glib::spawn_future_local(async move {
        let mut pending = stream::iter(jobs).buffer_unordered(3);
        let mut failed = false;
        while let Some(ok) = pending.next().await {
            failed |= !ok;
        }
        retry.set_visible(failed);
    });
    dialog.connect_closed(move |_| task.abort());
}
