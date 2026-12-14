// Local package reader. Only named members are read, never extracted to disk.
use anyhow::{Context, Result, ensure};
use quick_xml::{Reader, events::Event};
use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
};
use zip::ZipArchive;

const MIB: u64 = 1024 * 1024;
pub const SCREEN: (u32, u32) = (194, 368);

#[derive(Clone)]
pub struct Package {
    pub title: String,
    pub preview: Option<image::RgbaImage>,
    pub(super) data: Vec<u8>,
}

impl Package {
    pub fn size(&self) -> usize {
        self.data.len()
    }

    pub fn open(path: &Path) -> Result<Self> {
        ensure!(
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("hwt")),
            tr!("Choose a .hwt file.", "Bir .hwt dosyası seç.")
        );
        let file = File::open(path)?;
        ensure!(
            file.metadata()?.is_file(),
            tr!("Choose a regular file.", "Normal bir dosya seç.")
        );
        Self::parse(&bounded(file, 32 * MIB)?)
    }

    pub(crate) fn parse(bytes: &[u8]) -> Result<Self> {
        let mut archive = read_archive(bytes)?;
        let xml = member(&mut archive, "description.xml", 128 * 1024)?;
        let title = metadata(&xml)?;
        let payload = member(&mut archive, "com.huawei.watchface", 16 * MIB)?;
        let data = if payload.starts_with(b"PK") {
            member(&mut read_archive(&payload)?, "watchface.bin", 16 * MIB)?
        } else {
            payload
        };
        ensure!(
            data.len() >= 4,
            tr!("Incomplete watch face data.", "Kadran verisi eksik.")
        );
        let preview = [
            "preview/cover.jpg",
            "preview/cover.png",
            "preview/cover.jpeg",
        ]
        .iter()
        .find_map(|name| {
            let cover = member(&mut archive, name, 4 * MIB).ok()?;
            thumbnail(&cover).ok()
        });
        Ok(Self {
            title,
            preview,
            data,
        })
    }
}

fn thumbnail(cover: &[u8]) -> Result<image::RgbaImage> {
    let mut reader = image::ImageReader::new(Cursor::new(cover)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    limits.max_alloc = Some(32 * MIB);
    reader.limits(limits);
    Ok(reader.decode()?.thumbnail(194, 368).into_rgba8())
}

fn bounded(input: impl Read, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    input.take(limit + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= limit,
        tr!(
            "Package size limit exceeded.",
            "Paket boyutu sınırı aşıldı."
        )
    );
    Ok(bytes)
}

type Archive<'a> = ZipArchive<Cursor<&'a [u8]>>;
fn read_archive(bytes: &[u8]) -> Result<Archive<'_>> {
    let archive = ZipArchive::new(Cursor::new(bytes))?;
    ensure!(
        archive.len() <= 512,
        tr!("Too many package entries.", "Pakette çok fazla dosya var.")
    );
    Ok(archive)
}

fn member(zip: &mut Archive<'_>, name: &str, limit: u64) -> Result<Vec<u8>> {
    let file = zip
        .by_name(name)
        .with_context(|| tr_format!("Cannot read {name}.", "{name} okunamadı."))?;
    ensure!(
        file.is_file() && file.size() <= limit,
        tr_format!(
            "Invalid or oversized {name}.",
            "{name} geçersiz veya çok büyük."
        )
    );
    bounded(file, limit)
}

fn metadata(xml: &[u8]) -> Result<String> {
    let error = tr!(
        "Invalid Huawei theme metadata.",
        "Huawei tema bilgileri geçersiz."
    );
    let mut reader = Reader::from_reader(xml);
    let mut depth = 0;
    let mut seen = false;
    let mut title = String::new();
    let mut screen = None;
    loop {
        match reader.read_event()? {
            Event::Start(e) if depth == 0 => {
                ensure!(
                    !seen && matches!(e.name().as_ref(), b"HwTheme" | b"HnTheme"),
                    error
                );
                seen = true;
                depth = 1;
            }
            Event::Start(e) if depth == 1 && matches!(e.name().as_ref(), b"title" | b"screen") => {
                let raw = reader.read_text(e.name())?;
                let value = raw.trim();
                let value = value
                    .strip_prefix("<![CDATA[")
                    .and_then(|s| s.strip_suffix("]]>"))
                    .unwrap_or(value)
                    .trim();
                if e.name().as_ref() == b"screen" {
                    ensure!(screen.is_none(), error);
                    screen = Some(value.to_ascii_uppercase());
                } else {
                    title = quick_xml::escape::unescape(value)?
                        .chars()
                        .filter(|c| !c.is_control())
                        .take(80)
                        .collect();
                }
            }
            Event::Start(_) => depth += 1,
            Event::End(_) => depth -= 1,
            Event::DocType(_) => anyhow::bail!(error),
            Event::Eof => break,
            _ => {}
        }
    }
    ensure!(seen && depth == 0, error);
    ensure!(
        matches!(
            screen.as_deref(),
            Some("HWHD07" | "HNHD02" | "368*194" | "194X368" | "194×368")
        ),
        tr!(
            "This package does not declare a Band 10 screen (194 × 368).",
            "Paket Band 10 ekran boyutunu (194 × 368) belirtmiyor."
        )
    );
    Ok(title)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip(files: &[(&str, &[u8])]) -> Result<Vec<u8>> {
        let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for &(name, bytes) in files {
            out.start_file(name, zip::write::SimpleFileOptions::default())?;
            out.write_all(bytes)?;
        }
        Ok(out.finish()?.into_inner())
    }

    #[test]
    fn reads_nested_and_raw_huawei_faces() -> Result<()> {
        let xml =
            b"\xef\xbb\xbf<HwTheme><title>Day &amp; Night</title><screen>HWHD07</screen></HwTheme>";
        let raw = b"\x02\0\x3c\x03";
        let inner = zip(&[("watchface.bin", raw)])?;
        let mut cover = Cursor::new(Vec::new());
        image::RgbaImage::new(8, 12).write_to(&mut cover, image::ImageFormat::Png)?;
        for bytes in [raw.as_slice(), &inner] {
            let pkg = Package::parse(&zip(&[
                ("description.xml", xml),
                ("com.huawei.watchface", bytes),
                ("preview/cover.png", cover.get_ref()),
            ])?)?;
            assert_eq!(pkg.title, "Day & Night");
            assert_eq!(pkg.data, raw);
            assert!(pkg.preview.is_some());
        }
        Ok(())
    }

    #[test]
    fn opens_uppercase_hwt_but_rejects_renamed_zip() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("face.HWT");
        let bytes = zip(&[
            (
                "description.xml",
                b"<HnTheme><screen>HNHD02</screen></HnTheme>",
            ),
            ("com.huawei.watchface", b"face"),
        ])?;
        std::fs::write(&path, bytes)?;
        assert_eq!(Package::open(&path)?.data, b"face");
        let renamed = path.with_extension("zip");
        std::fs::rename(path, &renamed)?;
        assert!(Package::open(&renamed).is_err());
        Ok(())
    }

    #[test]
    fn broken_optional_cover_preserves_valid_face() -> Result<()> {
        let package = Package::parse(&zip(&[
            (
                "description.xml",
                b"<HwTheme><screen>194x368</screen></HwTheme>",
            ),
            ("com.huawei.watchface", b"face"),
            ("preview/cover.png", b"invalid"),
        ])?)?;
        assert!(package.preview.is_none());
        assert_eq!(package.data, b"face");
        Ok(())
    }

    #[test]
    fn rejects_truncated_raw_and_nested_faces() -> Result<()> {
        let short = b"abc";
        let nested = zip(&[("watchface.bin", short)])?;
        for payload in [short.as_slice(), &nested] {
            let bytes = zip(&[
                (
                    "description.xml",
                    b"<HwTheme><screen>HWHD07</screen></HwTheme>",
                ),
                ("com.huawei.watchface", payload),
            ])?;
            assert!(Package::parse(&bytes).is_err());
        }
        Ok(())
    }

    #[test]
    fn rejects_wrong_screen_missing_payload_and_broken_zip() -> Result<()> {
        for screen in ["", "HWHD09", "368*194</screen><screen>HWHD07"] {
            assert!(
                metadata(format!("<HwTheme><screen>{screen}</screen></HwTheme>").as_bytes())
                    .is_err()
            );
        }
        let xml = b"<HwTheme><screen>368*194</screen></HwTheme>";
        assert!(Package::parse(&zip(&[("description.xml", xml)])?).is_err());
        assert!(
            Package::parse(&zip(&[
                ("description.xml", xml),
                ("com.huawei.watchface", b"PKbad")
            ])?)
            .is_err()
        );
        assert!(bounded(&[1, 2, 3][..], 2).is_err());
        Ok(())
    }
}
