// Native Huawei Gallery (Album) watch face photo upload (0x27/0x08–0x09 + 0x28/0x01–0x07).
use super::*;
use hichain::tlv;
use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
};

const FILE: u8 = 0x28;
const FILE_TYPE_PHOTO: u8 = 3;
const OK: u32 = 100_000;
const WATCHFACE_CMD_GET_PHOTO: u8 = 0x08;
const WATCHFACE_CMD_SET_PHOTO: u8 = 0x09;
const MIB: u64 = 1024 * 1024;
const RLE_MARKER_32: u32 = 0x2345_6789;
const RLE_MARKER_24: u32 = 0x0045_6789;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crop {
    pub zoom: f64,
    pub pan_x: f64,
    pub pan_y: f64,
}

impl Default for Crop {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
        }
    }
}

impl Crop {
    pub fn clamped(self) -> Self {
        Self {
            zoom: self.zoom.clamp(1.0, 4.0),
            pan_x: self.pan_x.clamp(-1.0, 1.0),
            pan_y: self.pan_y.clamp(-1.0, 1.0),
        }
    }
}

#[derive(Clone)]
pub struct SourcePhoto {
    pub title: String,
    pub image: image::RgbaImage,
}

impl SourcePhoto {
    pub fn open(path: &Path) -> Result<Self> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("");
        ensure!(
            ext.eq_ignore_ascii_case("png")
                || ext.eq_ignore_ascii_case("jpg")
                || ext.eq_ignore_ascii_case("jpeg"),
            tr!(
                "Choose a PNG or JPEG photo.",
                "Bir PNG veya JPEG fotoğrafı seç."
            )
        );
        let file = File::open(path)?;
        ensure!(
            file.metadata()?.is_file(),
            tr!("Choose a regular file.", "Normal bir dosya seç.")
        );
        let mut bytes = Vec::new();
        file.take(32 * MIB + 1).read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() as u64 <= 32 * MIB,
            tr!("Photo size limit exceeded.", "Fotoğraf boyutu sınırı aşıldı.")
        );
        let title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .chars()
            .filter(|c| !c.is_control())
            .take(80)
            .collect();
        Self::from_bytes(&bytes, title)
    }

    pub fn from_bytes(bytes: &[u8], title: String) -> Result<Self> {
        let mut reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(8192);
        limits.max_image_height = Some(8192);
        limits.max_alloc = Some(256 * MIB);
        reader.limits(limits);
        let decoded = reader.decode()?;
        // Cap huge camera photos to 2048px on the long edge for fast interactive preview.
        let capped = if decoded.width() > 2048 || decoded.height() > 2048 {
            decoded.resize(2048, 2048, image::imageops::FilterType::Triangle)
        } else {
            decoded
        };
        let mut image = capped.into_rgba8();
        for px in image.pixels_mut() {
            px[3] = 255;
        }
        Ok(Self { title, image })
    }

    pub fn crop_rect(&self, screen: (u32, u32), crop: Crop) -> (f64, f64, f64, f64) {
        let crop = crop.clamped();
        let sw = f64::from(self.image.width().max(1));
        let sh = f64::from(self.image.height().max(1));
        let target_aspect = f64::from(screen.0.max(1)) / f64::from(screen.1.max(1));
        let (base_w, base_h) = if sw / sh > target_aspect {
            (sh * target_aspect, sh)
        } else {
            (sw, sw / target_aspect)
        };
        let crop_w = (base_w / crop.zoom).clamp(1.0, sw);
        let crop_h = (base_h / crop.zoom).clamp(1.0, sh);
        let max_x = ((sw - crop_w) * 0.5).max(0.0);
        let max_y = ((sh - crop_h) * 0.5).max(0.0);
        let src_x = (max_x * (1.0 + crop.pan_x)).clamp(0.0, (sw - crop_w).max(0.0));
        let src_y = (max_y * (1.0 + crop.pan_y)).clamp(0.0, (sh - crop_h).max(0.0));
        (src_x, src_y, crop_w, crop_h)
    }

    pub fn render(&self, screen: (u32, u32), crop: Crop) -> Result<Photo> {
        let (width, height) = screen;
        ensure!(
            width > 0 && height > 0 && width <= 2048 && height <= 2048,
            tr!("Invalid watch face screen size.", "Geçersiz kadran ekran boyutu.")
        );
        let (sx, sy, cw, ch) = self.crop_rect(screen, crop);
        let sw = self.image.width();
        let sh = self.image.height();
        let x = (sx.round() as u32).min(sw.saturating_sub(1));
        let y = (sy.round() as u32).min(sh.saturating_sub(1));
        let w = (cw.round() as u32).clamp(1, sw - x);
        let h = (ch.round() as u32).clamp(1, sh - y);
        let cropped = image::imageops::crop_imm(&self.image, x, y, w, h).to_image();
        let mut rgba = image::imageops::resize(
            &cropped,
            width,
            height,
            image::imageops::FilterType::Lanczos3,
        );
        let mut pixels = Vec::with_capacity((width * height) as usize);
        for px in rgba.pixels_mut() {
            px[3] = 255;
            let [r, g, b, a] = px.0;
            pixels.push(
                (u32::from(a) << 24) | (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b),
            );
        }
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(rgba.clone())
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)?;
        Ok(Photo {
            png,
            pixels,
            width,
            height,
        })
    }
}

pub struct Photo {
    pub png: Vec<u8>,
    pixels: Vec<u32>,
    pub width: u32,
    pub height: u32,
}

impl Photo {
    pub fn encode_bin(&self, option: u8) -> Vec<u8> {
        encode_bin_pixels(self.width as u16, self.height as u16, &self.pixels, option)
    }
}

pub async fn upload_gallery_photo(
    band: Band,
    photo: Photo,
    progress: Arc<AtomicU8>,
) -> Result<()> {
    status_with_task(band, false, SessionTask::UploadGalleryPhoto(photo, progress)).await?;
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct BackgroundEntry {
    index: u8,
    name: String,
    port_position_index: u8,
    portrait_mode: u8,
    time_style_index: u8,
    time_color: String,
    background_color: String,
    time_size_index: u8,
}

impl BackgroundEntry {
    fn new(index: u8, name: String) -> Self {
        Self {
            index,
            name,
            port_position_index: 0xff,
            portrait_mode: 0xff,
            time_style_index: 0xff,
            time_color: String::new(),
            background_color: String::new(),
            time_size_index: 0xff,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AlbumInfo {
    max_images: u8,
    image_type: u8,
    image_option: u8,
    position_index: u8,
    style_index: u8,
    value_type_index: u8,
    wrist_switch: u8,
    style_apply_all: u8,
    backgrounds: Vec<BackgroundEntry>,
    data_list: Vec<(u8, u8)>,
    option_selected: Vec<u8>,
}

fn byte_or(fields: &[(u8, &[u8])], tag: u8, default: u8) -> u8 {
    find_tlv(fields, tag)
        .and_then(|v| v.last().copied())
        .unwrap_or(default)
}

fn str_or(fields: &[(u8, &[u8])], tag: u8) -> String {
    find_tlv(fields, tag)
        .and_then(|v| std::str::from_utf8(v).ok())
        .unwrap_or("")
        .to_owned()
}

fn parse_album_info(plain: &[u8]) -> Result<AlbumInfo> {
    let fields = fitness::fields(plain)?;
    if let Some(code) = find_tlv(&fields, 0x7f).and_then(be_uint) {
        ensure!(
            code == OK || code == 0,
            tr_format!(
                "Band rejected Gallery watch face query ({code}).",
                "Bileklik Galeri kadranı sorgusunu reddetti ({code})."
            )
        );
    }
    let mut backgrounds = Vec::new();
    if let Some(container) = find_tlv(&fields, 0x84) {
        for (_, item) in fitness::fields(container)?
            .into_iter()
            .filter(|(t, _)| *t == 0x85)
        {
            let sub = fitness::fields(item)?;
            let name = str_or(&sub, 7);
            if name.is_empty() {
                continue;
            }
            backgrounds.push(BackgroundEntry {
                index: byte_or(&sub, 6, 0xff),
                name,
                port_position_index: byte_or(&sub, 12, 0xff),
                portrait_mode: byte_or(&sub, 13, 0xff),
                time_style_index: byte_or(&sub, 14, 0xff),
                time_color: str_or(&sub, 15),
                background_color: str_or(&sub, 16),
                time_size_index: byte_or(&sub, 41, 0xff),
            });
        }
    }
    let mut data_list = Vec::new();
    if let Some(container) = find_tlv(&fields, 0x93) {
        for (_, item) in fitness::fields(container)?
            .into_iter()
            .filter(|(t, _)| *t == 0x94)
        {
            let sub = fitness::fields(item)?;
            data_list.push((byte_or(&sub, 21, 0xff), byte_or(&sub, 22, 0xff)));
        }
    }
    let mut option_selected = Vec::new();
    if let Some(container) = find_tlv(&fields, 0x9f) {
        for (_, item) in fitness::fields(container)?
            .into_iter()
            .filter(|(t, _)| *t == 0xa0)
        {
            let sub = fitness::fields(item)?;
            if let Some(val) = find_tlv(&sub, 33).and_then(|v| v.last().copied()) {
                option_selected.push(val);
            }
        }
    }
    Ok(AlbumInfo {
        max_images: byte_or(&fields, 1, 5),
        image_type: byte_or(&fields, 3, 2),
        image_option: byte_or(&fields, 11, 0),
        position_index: byte_or(&fields, 8, 0xff),
        style_index: byte_or(&fields, 9, 0xff),
        value_type_index: byte_or(&fields, 10, 0xff),
        wrist_switch: byte_or(&fields, 17, 0xff),
        style_apply_all: byte_or(&fields, 18, 0xff),
        backgrounds,
        data_list,
        option_selected,
    })
}

fn encode_album_info(info: &AlbumInfo) -> Vec<u8> {
    let mut out = Vec::new();
    if !info.backgrounds.is_empty() {
        tlv(&mut out, 1, &[info.backgrounds.len() as u8]);
        let mut list = Vec::new();
        for bg in &info.backgrounds {
            let mut item = Vec::new();
            tlv(&mut item, 4, &[bg.index]);
            tlv(&mut item, 5, bg.name.as_bytes());
            tlv(&mut item, 10, &[bg.port_position_index]);
            tlv(&mut item, 11, &[bg.portrait_mode]);
            tlv(&mut item, 12, &[bg.time_style_index]);
            tlv(&mut item, 13, bg.time_color.as_bytes());
            tlv(&mut item, 14, bg.background_color.as_bytes());
            tlv(&mut item, 41, &[bg.time_size_index]);
            tlv(&mut list, 0x83, &item);
        }
        tlv(&mut out, 0x82, &list);
    }
    tlv(&mut out, 6, &[info.position_index]);
    tlv(&mut out, 7, &[info.style_index]);
    tlv(&mut out, 9, &[info.value_type_index]);
    tlv(&mut out, 15, &[info.wrist_switch]);
    tlv(&mut out, 16, &[info.style_apply_all]);
    if !info.data_list.is_empty() {
        let mut list = Vec::new();
        for &(container, option) in &info.data_list {
            let mut item = Vec::new();
            tlv(&mut item, 19, &[container]);
            tlv(&mut item, 20, &[option]);
            tlv(&mut list, 0x92, &item);
        }
        tlv(&mut out, 0x91, &list);
    }
    tlv(&mut out, 28, &[0xff]);
    if info.option_selected.len() == 2 {
        let mut list = Vec::new();
        for &opt in &info.option_selected {
            let mut item = Vec::new();
            tlv(&mut item, 31, &[opt]);
            tlv(&mut list, 0x9e, &item);
        }
        tlv(&mut out, 0x9d, &list);
    }
    out
}

pub fn encode_bin_pixels(width: u16, height: u16, pixels: &[u32], option: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + pixels.len() * 2);
    out.extend_from_slice(&0x4523u16.to_be_bytes());
    let format_magic: u16 = match option {
        2 => 0x65f5,
        1 => 0x8808,
        _ => 0x8888,
    };
    out.extend_from_slice(&format_magic.to_be_bytes());
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    match option {
        2 => encode_rle_16(&mut out, pixels),
        1 => encode_rle_24(&mut out, pixels),
        _ => encode_rle_32(&mut out, pixels),
    }
    out
}

fn rgb565(pixel: u32) -> u16 {
    let r = ((pixel >> 19) & 0x1f) as u16;
    let g = ((pixel >> 10) & 0x3f) as u16;
    let b = ((pixel >> 3) & 0x1f) as u16;
    (r << 11) | (g << 5) | b
}

fn encode_rle_16(out: &mut Vec<u8>, pixels: &[u32]) {
    let mut i = 0usize;
    let mut run = 1usize;
    while i < pixels.len() {
        if i + 1 == pixels.len() || pixels[i] != pixels[i + 1] {
            if run == 1 {
                out.extend_from_slice(&rgb565(pixels[i]).to_le_bytes());
                let next = pixels.get(i + 1).copied().unwrap_or(0);
                out.extend_from_slice(&rgb565(next).to_le_bytes());
                i += 1;
            } else if run >= 2 && !run.is_multiple_of(2) {
                emit_rle_16_even(out, pixels[i], run - 1);
                // Re-process pixels[i] as the start of the next pair.
                run = 1;
                continue;
            } else {
                emit_rle_16_even(out, pixels[i], run);
            }
            run = 1;
        } else {
            run += 1;
        }
        i += 1;
    }
}

fn emit_rle_16_even(out: &mut Vec<u8>, pixel: u32, count: usize) {
    let c565 = rgb565(pixel).to_le_bytes();
    if count < 8 {
        for _ in 0..count {
            out.extend_from_slice(&c565);
        }
    } else {
        out.extend_from_slice(&RLE_MARKER_32.to_le_bytes());
        out.extend_from_slice(&c565);
        out.extend_from_slice(&c565);
        out.extend_from_slice(&((count / 2) as u32).to_le_bytes());
    }
}

fn encode_rle_24(out: &mut Vec<u8>, pixels: &[u32]) {
    let mut run = 1usize;
    for i in 0..pixels.len() {
        if i + 1 == pixels.len() || (pixels[i] & 0x00ff_ffff) != (pixels[i + 1] & 0x00ff_ffff) {
            let p = pixels[i] & 0x00ff_ffff;
            if run >= 4 || p == RLE_MARKER_24 {
                write_u24_le(out, RLE_MARKER_24);
                write_u24_le(out, p);
                write_u24_le(out, run as u32);
            } else {
                for _ in 0..run {
                    write_u24_le(out, p);
                }
            }
            run = 1;
        } else {
            run += 1;
        }
    }
}

fn write_u24_le(out: &mut Vec<u8>, value: u32) {
    out.push((value & 0xff) as u8);
    out.push(((value >> 8) & 0xff) as u8);
    out.push(((value >> 16) & 0xff) as u8);
}

fn encode_rle_32(out: &mut Vec<u8>, pixels: &[u32]) {
    let mut run = 1usize;
    for i in 0..pixels.len() {
        if i + 1 == pixels.len() || pixels[i] != pixels[i + 1] {
            if run >= 4 || pixels[i] == RLE_MARKER_32 {
                out.extend_from_slice(&RLE_MARKER_32.to_le_bytes());
                out.extend_from_slice(&pixels[i].to_le_bytes());
                out.extend_from_slice(&(run as u32).to_le_bytes());
            } else {
                for _ in 0..run {
                    out.extend_from_slice(&pixels[i].to_le_bytes());
                }
            }
            run = 1;
        } else {
            run += 1;
        }
    }
}

trait Transport {
    async fn write(&mut self, packet: Vec<u8>) -> Result<()>;
    async fn next_gallery_frame(&mut self) -> Result<Vec<u8>>;
}

impl Transport for Channel {
    async fn write(&mut self, packet: Vec<u8>) -> Result<()> {
        self.send(packet).await
    }
    async fn next_gallery_frame(&mut self) -> Result<Vec<u8>> {
        while let Some(frame) = self.stream.next().await {
            if matches!(
                frame.get(3..6),
                Some([0, FILE, 1..=8] | [0, SVC_WATCHFACE, WATCHFACE_CMD_SET_PHOTO])
            ) {
                return Ok(frame);
            }
            let _ = self.handle_event(&frame).await;
        }
        anyhow::bail!(tr!(
            "Bluetooth disconnected.",
            "Bluetooth bağlantısı kesildi."
        ))
    }
}

fn number(fields: &[(u8, &[u8])], tag: u8) -> Result<u32> {
    find_tlv(fields, tag).and_then(be_uint).context(tr!(
        "Invalid Gallery transfer parameters.",
        "Geçersiz Galeri aktarım parametreleri."
    ))
}

fn check_status(fields: &[(u8, &[u8])], cmd: u8) -> Result<()> {
    if find_tlv(fields, 0x7f).is_some() {
        let code = number(fields, 0x7f)?;
        if code != OK && code != 0 {
            let reason = match code {
                140006 => tr!("Requested photo not found.", "İstenen fotoğraf bulunamadı."),
                140009 => tr!("Not enough space.", "Yeterli alan yok."),
                _ => tr!(
                    "Band rejected the wallpaper upload.",
                    "Bileklik duvar kağıdı yüklemesini reddetti."
                ),
            };
            anyhow::bail!("{reason} ({cmd:02X} · {code})");
        }
    }
    ensure!(
        cmd != 8,
        tr!(
            "Band cancelled the wallpaper upload.",
            "Bileklik duvar kağıdı yüklemesini iptal etti."
        )
    );
    Ok(())
}

pub(super) async fn install(
    channel: &mut Channel,
    key: &[u8],
    photo: &Photo,
    progress: &AtomicU8,
) -> Result<()> {
    let query_plain = exchange_decrypted(
        channel,
        key,
        SVC_WATCHFACE,
        WATCHFACE_CMD_GET_PHOTO,
        &[1, 0, 2, 0, 3, 0, 4, 0, 8, 0, 9, 0],
    )
    .await
    .context(tr!(
        "Band did not respond to Gallery watch face query.",
        "Bileklik Galeri kadranı sorgusuna yanıt vermedi."
    ))?;
    let info = parse_album_info(&query_plain)?;
    let rand = hex::encode(hichain::random::<4>()?);
    let file_name = format!("bg_{rand}.png");
    install_with_info(channel, key, info, &file_name, photo, progress).await
}

async fn install_with_info(
    link: &mut impl Transport,
    key: &[u8],
    mut info: AlbumInfo,
    file_name: &str,
    photo: &Photo,
    progress: &AtomicU8,
) -> Result<()> {
    let base_index = info
        .backgrounds
        .first()
        .map(|b| if b.index == 0 { 0 } else { 1 })
        .unwrap_or(1);
    let mut entry = BackgroundEntry::new(base_index, file_name.to_owned());
    if let Some(first) = info.backgrounds.first() {
        entry.port_position_index = first.port_position_index;
        entry.portrait_mode = first.portrait_mode;
        entry.time_style_index = first.time_style_index;
        entry.time_color = first.time_color.clone();
        entry.background_color = first.background_color.clone();
        entry.time_size_index = first.time_size_index;
    }
    info.backgrounds = vec![entry];
    let set_body = encode_album_info(&info);
    link.write(encrypted_packet(
        key,
        SVC_WATCHFACE,
        WATCHFACE_CMD_SET_PHOTO,
        &set_body,
    )?)
    .await?;

    let mut need_transfer: Option<u32> = None;
    let mut queued_req: Option<Vec<u8>> = None;
    let invalid = tr!(
        "Unexpected Gallery wallpaper response.",
        "Beklenmeyen Galeri duvar kağıdı yanıtı."
    );

    // Wait for 0x27/0x09 response (and buffer 0x28/0x01 if it arrives early).
    while need_transfer.is_none() {
        let frame = timeout(Duration::from_secs(20), link.next_gallery_frame())
            .await
            .context(tr!(
                "Band did not respond to Gallery wallpaper update.",
                "Bileklik Galeri duvar kağıdı güncellemesine yanıt vermedi."
            ))??;
        ensure!(frame.len() >= 8, invalid);
        let (svc, cmd) = (frame[4], frame[5]);
        if svc == SVC_WATCHFACE && cmd == WATCHFACE_CMD_SET_PHOTO {
            let decrypted = decrypt_service_frame(key, &frame, svc, cmd)?;
            let body = decrypted
                .as_deref()
                .map_or(&frame[6..frame.len() - 2], Vec::as_slice);
            let fields = fitness::fields(body)?;
            check_status(&fields, cmd)?;
            let count = find_tlv(&fields, 8).and_then(be_uint).unwrap_or(0);
            need_transfer = Some(count);
        } else if svc == FILE && cmd == 1 {
            queued_req = Some(frame);
        }
    }

    let remaining = need_transfer.unwrap_or(0);
    if remaining == 0 {
        progress.store(100, Ordering::Relaxed);
        return Ok(());
    }

    // Handle device-initiated 0x28/0x01 request(s).
    for _ in 0..remaining {
        let req_frame = if let Some(frame) = queued_req.take() {
            frame
        } else {
            loop {
                let frame = timeout(Duration::from_secs(25), link.next_gallery_frame())
                    .await
                    .context(tr!(
                        "Band did not request the wallpaper image.",
                        "Bileklik duvar kağıdı görselini istemedi."
                    ))??;
                ensure!(frame.len() >= 8, invalid);
                if frame[4] == FILE && frame[5] == 1 {
                    break frame;
                }
            }
        };
        let decrypted = decrypt_service_frame(key, &req_frame, FILE, 1)?;
        let body = decrypted
            .as_deref()
            .map_or(&req_frame[6..req_frame.len() - 2], Vec::as_slice);
        let fields = fitness::fields(body)?;
        let req_name = str_or(&fields, 1);
        ensure!(!req_name.is_empty(), invalid);
        let req_type = byte_or(&fields, 2, FILE_TYPE_PHOTO);
        let req_format = find_tlv(&fields, 5).and_then(|v| v.last().copied());

        // Reply 0x28/0x01 with OK (100000).
        let mut ack = Vec::new();
        tlv(&mut ack, 1, req_name.as_bytes());
        tlv(&mut ack, 2, &[req_type]);
        if let Some(fmt) = req_format {
            tlv(&mut ack, 5, &[fmt]);
        }
        tlv(&mut ack, 0x7f, &OK.to_be_bytes());
        link.write(encrypted_packet(key, FILE, 1, &ack)?).await?;

        // Choose PNG or Huawei RLE .bin payload based on device request & capabilities.
        let use_png = match req_format {
            Some(1) => true,
            Some(_) => false,
            None => info.image_type != 2,
        };
        let payload = if use_png {
            photo.png.clone()
        } else {
            photo.encode_bin(info.image_option)
        };
        transfer_file(link, key, &req_name, req_type, &payload, progress).await?;
    }

    progress.store(100, Ordering::Relaxed);
    Ok(())
}

async fn transfer_file(
    link: &mut impl Transport,
    key: &[u8],
    name: &str,
    file_type: u8,
    data: &[u8],
    progress: &AtomicU8,
) -> Result<()> {
    let mut info = Vec::new();
    tlv(&mut info, 1, name.as_bytes());
    tlv(&mut info, 2, &(data.len() as u32).to_be_bytes());
    tlv(&mut info, 3, &[file_type]);
    link.write(encrypted_packet(key, FILE, 2, &info)?).await?;

    let mut file_id = None;
    let mut unit = 0;
    let mut encrypt = true;
    let mut sent = 0;
    let invalid = tr!(
        "Unexpected wallpaper upload response.",
        "Beklenmeyen duvar kağıdı yükleme yanıtı."
    );
    loop {
        let frame = timeout(Duration::from_secs(30), link.next_gallery_frame())
            .await
            .context(tr!(
                "Band stopped responding during wallpaper upload.",
                "Duvar kağıdı yüklenirken bileklik yanıt vermedi."
            ))??;
        ensure!(frame.len() >= 8, invalid);
        let (svc, cmd) = (frame[4], frame[5]);
        if svc != FILE {
            continue;
        }
        let decrypted = decrypt_service_frame(key, &frame, svc, cmd)?;
        let body = decrypted
            .as_deref()
            .map_or(&frame[6..frame.len() - 2], Vec::as_slice);
        let fields = fitness::fields(body)?;
        check_status(&fields, cmd)?;
        let mut reply = Vec::new();
        if let Some(id) = file_id
            && find_tlv(&fields, 1).is_some()
        {
            ensure!(number(&fields, 1)? == u32::from(id), invalid);
        }
        match cmd {
            2 => {
                ensure!(
                    file_id.is_none() && find_tlv(&fields, 0x7f).is_some(),
                    invalid
                );
                continue;
            }
            3 => {
                ensure!(unit == 0, invalid);
                let id = u8::try_from(number(&fields, 1)?)?;
                file_id = Some(id);
                tlv(&mut reply, 1, &[id]);
                tlv(&mut reply, 3, &openssl::sha::sha256(data));
            }
            4 => {
                let id = file_id.context(invalid)?;
                ensure!(unit == 0, invalid);
                unit = number(&fields, 5)? as usize;
                ensure!((1..=MAX_PACKET_SIZE - 64).contains(&unit), invalid);
                if find_tlv(&fields, 8).is_some() {
                    sent = number(&fields, 8)? as usize;
                    ensure!(sent <= data.len(), invalid);
                }
                encrypt = match find_tlv(&fields, 9) {
                    None | Some([0]) => true,
                    Some([1]) => false,
                    _ => anyhow::bail!(invalid),
                };
                tlv(&mut reply, 0x7f, &OK.to_be_bytes());
                tlv(&mut reply, 1, &[id]);
                if !encrypt {
                    tlv(&mut reply, 9, &[1]);
                }
            }
            5 => {
                let id = file_id.context(invalid)?;
                let offset = number(&fields, 2)? as usize;
                let size = number(&fields, 3)? as usize;
                let end = offset.saturating_add(size).min(data.len());
                ensure!(
                    unit > 0
                        && offset <= sent
                        && offset < end
                        && (end - offset).div_ceil(unit) <= 256,
                    invalid
                );
                for (index, chunk) in data[offset..end].chunks(unit).enumerate() {
                    let start = offset + index * unit;
                    let mut payload = vec![id, index as u8];
                    payload.extend_from_slice(&(start as u32).to_be_bytes());
                    payload.extend_from_slice(chunk);
                    let frame = if encrypt {
                        encrypted_packet(key, FILE, 6, &payload)?
                    } else {
                        packet(FILE, 6, &payload)
                    };
                    link.write(frame).await?;
                    sent = sent.max(start + chunk.len());
                    progress.store((sent * 98 / data.len()) as u8, Ordering::Relaxed);
                }
                continue;
            }
            7 => {
                let id = file_id.context(invalid)?;
                ensure!(sent == data.len(), invalid);
                tlv(&mut reply, 0x7f, &OK.to_be_bytes());
                tlv(&mut reply, 1, &[id]);
                link.write(encrypted_packet(key, FILE, cmd, &reply)?)
                    .await?;
                progress.store(99, Ordering::Relaxed);
                return Ok(());
            }
            _ => anyhow::bail!(invalid),
        }
        link.write(encrypted_packet(key, FILE, cmd, &reply)?)
            .await?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    const KEY: &[u8] = &[42; 32];

    #[derive(Default)]
    struct Mock {
        incoming: VecDeque<Vec<u8>>,
        sent: Vec<Vec<u8>>,
    }

    impl Transport for Mock {
        async fn write(&mut self, frame: Vec<u8>) -> Result<()> {
            self.sent.push(frame);
            Ok(())
        }
        async fn next_gallery_frame(&mut self) -> Result<Vec<u8>> {
            if let Some(frame) = self.incoming.pop_front() {
                return Ok(frame);
            }
            std::future::pending().await
        }
    }

    fn decode_bin_pixels(data: &[u8]) -> (u16, u16, u16, Vec<u32>) {
        assert_eq!(&data[0..2], &0x4523u16.to_be_bytes());
        let format = u16::from_be_bytes([data[2], data[3]]);
        let w = u16::from_le_bytes([data[4], data[5]]);
        let h = u16::from_le_bytes([data[6], data[7]]);
        let total = usize::from(w) * usize::from(h);
        let mut p = 8usize;
        let mut out = Vec::with_capacity(total);
        match format {
            0x8888 => {
                while out.len() < total {
                    let v = u32::from_le_bytes(data[p..p + 4].try_into().unwrap());
                    p += 4;
                    if v == RLE_MARKER_32 {
                        let px = u32::from_le_bytes(data[p..p + 4].try_into().unwrap());
                        let count = u32::from_le_bytes(data[p + 4..p + 8].try_into().unwrap());
                        p += 8;
                        out.extend(std::iter::repeat_n(px, count as usize));
                    } else {
                        out.push(v);
                    }
                }
            }
            0x8808 => {
                let read24 = |buf: &[u8], off: usize| -> u32 {
                    u32::from(buf[off])
                        | (u32::from(buf[off + 1]) << 8)
                        | (u32::from(buf[off + 2]) << 16)
                };
                while out.len() < total {
                    let v = read24(data, p);
                    p += 3;
                    if v == RLE_MARKER_24 {
                        let px = read24(data, p) | 0xff00_0000;
                        let count = read24(data, p + 3);
                        p += 6;
                        out.extend(std::iter::repeat_n(px, count as usize));
                    } else {
                        out.push(v | 0xff00_0000);
                    }
                }
            }
            0x65f5 => {
                while out.len() < total {
                    let word = u32::from_le_bytes(data[p..p + 4].try_into().unwrap());
                    p += 4;
                    if word == RLE_MARKER_32 {
                        let pair = u32::from_le_bytes(data[p..p + 4].try_into().unwrap());
                        let pairs = u32::from_le_bytes(data[p + 4..p + 8].try_into().unwrap());
                        p += 8;
                        let c = (pair & 0xffff) as u16;
                        assert_eq!((pair >> 16) as u16, c);
                        out.extend(std::iter::repeat_n(u32::from(c), (pairs * 2) as usize));
                    } else {
                        out.push(word & 0xffff);
                        if out.len() < total {
                            out.push((word >> 16) & 0xffff);
                        }
                    }
                }
            }
            other => panic!("unexpected format 0x{other:04x}"),
        }
        assert_eq!(p, data.len());
        (format, w, h, out)
    }

    #[test]
    fn bin_rle_roundtrips_all_three_formats() {
        let mut pixels = vec![
            0xff11_2233,
            0xff45_6789, // literal 24-bit marker value
            0xffaa_bbcc,
            0xffaa_bbcc,
            0xffaa_bbcc,
        ];
        pixels.extend(std::iter::repeat_n(0xff00_ff00, 9)); // odd run >= 8
        pixels.extend(std::iter::repeat_n(0xffff_0000, 10)); // even run >= 8
        pixels.push(0xff00_00ff);
        assert_eq!(pixels.len(), 25);

        // 32-bit ARGB8888
        let bin32 = encode_bin_pixels(5, 5, &pixels, 0);
        let (fmt, w, h, decoded) = decode_bin_pixels(&bin32);
        assert_eq!((fmt, w, h), (0x8888, 5, 5));
        assert_eq!(decoded, pixels);

        // 24-bit RGB888
        let bin24 = encode_bin_pixels(5, 5, &pixels, 1);
        let (fmt, w, h, decoded) = decode_bin_pixels(&bin24);
        assert_eq!((fmt, w, h), (0x8808, 5, 5));
        assert_eq!(decoded, pixels);

        // 16-bit RGB565 (even pixel count 4x6 = 24)
        let pixels24 = &pixels[..24];
        let bin16 = encode_bin_pixels(4, 6, pixels24, 2);
        let (fmt, w, h, decoded) = decode_bin_pixels(&bin16);
        assert_eq!((fmt, w, h), (0x65f5, 4, 6));
        let expected16: Vec<u32> = pixels24.iter().map(|&p| u32::from(rgb565(p))).collect();
        assert_eq!(decoded, expected16);
    }

    #[test]
    fn parses_and_encodes_album_info_tlvs() -> Result<()> {
        let mut item = Vec::new();
        tlv(&mut item, 6, &[1]);
        tlv(&mut item, 7, b"old.png");
        tlv(&mut item, 12, &[2]);
        tlv(&mut item, 13, &[0]);
        tlv(&mut item, 14, &[3]);
        tlv(&mut item, 15, b"#ffffff");
        tlv(&mut item, 16, b"");
        tlv(&mut item, 41, &[1]);
        let mut list = Vec::new();
        tlv(&mut list, 0x85, &item);
        let mut raw = Vec::new();
        tlv(&mut raw, 1, &[5]);
        tlv(&mut raw, 3, &[2]);
        tlv(&mut raw, 11, &[1]);
        tlv(&mut raw, 8, &[2]);
        tlv(&mut raw, 9, &[4]);
        tlv(&mut raw, 10, &[1]);
        tlv(&mut raw, 0x84, &list);

        let info = parse_album_info(&raw)?;
        assert_eq!(info.max_images, 5);
        assert_eq!(info.image_type, 2);
        assert_eq!(info.image_option, 1);
        assert_eq!(info.position_index, 2);
        assert_eq!(info.style_index, 4);
        assert_eq!(info.backgrounds.len(), 1);
        assert_eq!(info.backgrounds[0].name, "old.png");
        assert_eq!(info.backgrounds[0].time_color, "#ffffff");

        let encoded = encode_album_info(&info);
        let fields = fitness::fields(&encoded)?;
        assert_eq!(find_tlv(&fields, 1), Some([1].as_slice()));
        assert_eq!(find_tlv(&fields, 6), Some([2].as_slice()));
        assert_eq!(find_tlv(&fields, 7), Some([4].as_slice()));
        assert!(find_tlv(&fields, 0x82).is_some());
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn device_initiated_gallery_transfer_sends_bin_and_completes() -> Result<()> {
        let mut png_bytes = Vec::new();
        image::RgbaImage::from_pixel(4, 4, image::Rgba([0x10, 0x20, 0x30, 0xff]))
            .write_to(&mut Cursor::new(&mut png_bytes), image::ImageFormat::Png)?;
        let photo = SourcePhoto::from_bytes(&png_bytes, "test".into())?
            .render((4, 4), Crop::default())?;
        let expected_bin = photo.encode_bin(1);

        let info = AlbumInfo {
            max_images: 5,
            image_type: 2,
            image_option: 1,
            position_index: 1,
            style_index: 0,
            value_type_index: 0,
            wrist_switch: 0,
            style_apply_all: 0,
            backgrounds: Vec::new(),
            data_list: Vec::new(),
            option_selected: Vec::new(),
        };

        let mut mock = Mock::default();
        // 1. 0x27/0x09 response: OK + need_transfer_num = 1
        let mut set_resp = Vec::new();
        tlv(&mut set_resp, 0x7f, &OK.to_be_bytes());
        tlv(&mut set_resp, 8, &[1]);
        mock.incoming.push_back(encrypted_packet(
            KEY,
            SVC_WATCHFACE,
            WATCHFACE_CMD_SET_PHOTO,
            &set_resp,
        )?);
        // 2. 0x28/0x01 device request: fileName = "bg_test.png", fileType = 3, format = 2 (.bin)
        let mut dev_req = Vec::new();
        tlv(&mut dev_req, 1, b"bg_test.png");
        tlv(&mut dev_req, 2, &[3]);
        tlv(&mut dev_req, 5, &[2]);
        mock.incoming
            .push_back(encrypted_packet(KEY, FILE, 1, &dev_req)?);
        // 3. 0x28/0x02..0x07 handshake
        for (cmd, bytes) in [
            (2, vec![127, 4, 0, 1, 0x86, 0xa0]),
            (3, vec![1, 1, 7]),
            (4, vec![1, 1, 7, 5, 2, 0, 128, 9, 1, 1]),
            (
                5,
                vec![
                    1,
                    1,
                    7,
                    2,
                    1,
                    0,
                    3,
                    1,
                    u8::try_from(expected_bin.len())?,
                ],
            ),
            (7, vec![1, 1, 7, 2, 1, 0]),
        ] {
            mock.incoming
                .push_back(encrypted_packet(KEY, FILE, cmd, &bytes)?);
        }

        let progress = AtomicU8::new(0);
        install_with_info(&mut mock, KEY, info, "bg_test.png", &photo, &progress).await?;
        assert_eq!(progress.load(Ordering::Relaxed), 100);
        let cmds: Vec<(u8, u8)> = mock.sent.iter().map(|p| (p[4], p[5])).collect();
        assert_eq!(
            cmds,
            vec![
                (SVC_WATCHFACE, WATCHFACE_CMD_SET_PHOTO),
                (FILE, 1),
                (FILE, 2),
                (FILE, 3),
                (FILE, 4),
                (FILE, 6),
                (FILE, 7),
            ]
        );
        // Verify 0x28/0x02 sent fileType = 3 and exact bin size
        let file_info = decrypt_service_frame(KEY, &mock.sent[2], FILE, 2)?.unwrap();
        let fields = fitness::fields(&file_info)?;
        assert_eq!(find_tlv(&fields, 1), Some(b"bg_test.png".as_slice()));
        assert_eq!(
            find_tlv(&fields, 2).and_then(be_uint),
            Some(expected_bin.len() as u32)
        );
        assert_eq!(find_tlv(&fields, 3), Some([3].as_slice()));
        // Verify SHA-256 matches encoded .bin
        let hash_pkt = decrypt_service_frame(KEY, &mock.sent[3], FILE, 3)?.unwrap();
        assert_eq!(
            find_tlv(&fitness::fields(&hash_pkt)?, 3),
            Some(openssl::sha::sha256(&expected_bin).as_slice())
        );
        Ok(())
    }

    #[test]
    fn source_photo_crop_pans_and_zooms_accurately() -> Result<()> {
        // Left half red, right half blue (40x20 wide image for a 10x20 portrait screen).
        let mut img = image::RgbaImage::new(40, 20);
        for y in 0..20 {
            for x in 0..40 {
                let color = if x < 20 {
                    image::Rgba([255, 0, 0, 255])
                } else {
                    image::Rgba([0, 0, 255, 255])
                };
                img.put_pixel(x, y, color);
            }
        }
        let source = SourcePhoto {
            title: "split".into(),
            image: img,
        };
        // Pan all the way left -> purely red
        let left = source.render(
            (10, 20),
            Crop {
                zoom: 1.0,
                pan_x: -1.0,
                pan_y: 0.0,
            },
        )?;
        assert_eq!(left.pixels[10 * 10 + 5], 0xffff_0000);
        // Pan all the way right -> purely blue
        let right = source.render(
            (10, 20),
            Crop {
                zoom: 1.0,
                pan_x: 1.0,
                pan_y: 0.0,
            },
        )?;
        assert_eq!(right.pixels[10 * 10 + 5], 0xff00_00ff);
        // Zoomed in 2x -> crop window halves in both dimensions
        let (_, _, cw, ch) = source.crop_rect(
            (10, 20),
            Crop {
                zoom: 2.0,
                pan_x: 0.0,
                pan_y: 0.0,
            },
        );
        assert!((cw - 5.0).abs() < 0.01 && (ch - 10.0).abs() < 0.01);
        Ok(())
    }
}
