// Only fetch pinned community packages on explicit request. No device data is used.
use crate::band::hwt::Package;
use anyhow::{Result, ensure};
use std::{fs, io::Write, path::Path, process::Command};

const REVISION: &str = "4433dd2e0d3cba1a62236a106147c98daab1022c";
const MAX_BYTES: u64 = 256 * 1024;
pub struct Face<'a> {
    pub name: &'static str,
    path: &'static str,
    digest: &'a str,
}

pub const FACES: &[Face<'static>] = &[
    Face {
        name: "Terminal",
        path: "band10-terminal.hwt",
        digest: "eadfca81f3bf27895ed4e0131ae31cc7fe841b532a8d48036f195162453f7116",
    },
    Face {
        name: "Sunrise",
        path: "variants/band10-sunrise.hwt",
        digest: "4e2e6a2fabc8a2071cf7e123842216f031e3bf0e1a750b61ee9dfd91489266b2",
    },
    Face {
        name: "Carbon New",
        path: "variants/band10-carbon-new.hwt",
        digest: "6a2427f5c04aab98d5f829d8a495683efaae090873e417d4ebee85c0492312a4",
    },
    Face {
        name: "Neon Mint",
        path: "variants/band10-mint.hwt",
        digest: "4c133dcbcae554beb547a7ec7e3ddc0b64ce55a74435771ca69e385e99b83fff",
    },
    Face {
        name: "Paper Terminal",
        path: "variants/band10-paper.hwt",
        digest: "0675952359bcc6d71a571572f62d859996244a1396a247176157ca2f835a367e",
    },
    Face {
        name: "Lavender",
        path: "variants/band10-vapor.hwt",
        digest: "9f6f32560c8f3533836147a523720fab00309eefcf37bb07b1b2488be568dd1e",
    },
    Face {
        name: "Amber CRT",
        path: "variants/band10-amber.hwt",
        digest: "e95451b78a1dd2d10a8ace43cabec68df5f140dc57976a7b4d4dc472c8fb44b0",
    },
    Face {
        name: "Blueprint",
        path: "variants/band10-blueprint.hwt",
        digest: "4d7ace748984de792536507181241a089012202aafd6a099bf38e2140ede89e2",
    },
    Face {
        name: "Matrix Green",
        path: "variants/band10-matrix.hwt",
        digest: "dff2f259865404748cfb4cb75f0aa10cee87ed4c2c4ffc72bca89f70f01d2e66",
    },
    Face {
        name: "Mono Contrast",
        path: "variants/band10-snow.hwt",
        digest: "e901e64785fda9321f54e45a2e6737a680f4e037be9276b9125e8655725a6196",
    },
    Face {
        name: "Nord Light",
        path: "variants/band10-nord.hwt",
        digest: "da3a7705d739bc7adb6c21f41c11f34731374feeb85df3684d07b8af31b63545",
    },
    Face {
        name: "Carbon",
        path: "variants/band10-carbon.hwt",
        digest: "f11c492a23cb91dcb77ea652938d8245de035daa99daeeec420651618deb4285",
    },
];

impl Face<'_> {
    fn verify(&self, bytes: &[u8]) -> Result<Package> {
        ensure!(
            hex::encode(openssl::sha::sha256(bytes)) == self.digest,
            tr!(
                "Watch face checksum mismatch.",
                "Kadran doğrulama kodu eşleşmedi."
            )
        );
        let mut package = Package::parse(bytes)?;
        package.title = self.name.into();
        Ok(package)
    }

    pub fn load(&self, cache: &Path) -> Result<Package> {
        self.load_with(cache, || {
            let url = format!(
                "https://raw.githubusercontent.com/noname-03/huawei-band10/{REVISION}/dist/{}",
                self.path
            );
            let output = Command::new("curl")
                .args([
                    "-q",
                    "--fail",
                    "--silent",
                    "--max-time",
                    "12",
                    "--max-filesize",
                ])
                .arg(MAX_BYTES.to_string())
                .arg(url)
                .output()?;
            ensure!(
                output.status.success(),
                tr!("GitHub download failed.", "GitHub indirmesi başarısız.")
            );
            Ok(output.stdout)
        })
    }

    fn load_with(&self, cache: &Path, fetch: impl FnOnce() -> Result<Vec<u8>>) -> Result<Package> {
        let path = cache.join(self.digest);
        if fs::symlink_metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= MAX_BYTES)
            && let Ok(bytes) = fs::read(&path)
            && let Ok(package) = self.verify(&bytes)
        {
            return Ok(package);
        }
        let bytes = fetch()?;
        let package = self.verify(&bytes)?;
        // A read-only cache should not prevent a verified preview.
        if fs::create_dir_all(cache).is_ok()
            && let Ok(mut tmp) = tempfile::NamedTempFile::new_in(cache)
            && tmp.write_all(&bytes).is_ok()
        {
            let _ = tmp.persist(path);
        }
        Ok(package)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_entries_are_unique_and_pinned() {
        let mut hashes = std::collections::HashSet::new();
        for face in FACES {
            assert!(hashes.insert(face.digest));
            assert_eq!(hex::decode(face.digest).unwrap().len(), 32);
            assert!(face.path.ends_with(".hwt"));
        }
    }

    #[test]
    fn rejects_tampering_and_reuses_verified_cache() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        zip.start_file("description.xml", zip::write::SimpleFileOptions::default())?;
        zip.write_all(b"<HwTheme><screen>HWHD07</screen></HwTheme>")?;
        zip.start_file(
            "com.huawei.watchface",
            zip::write::SimpleFileOptions::default(),
        )?;
        zip.write_all(b"face")?;
        let bytes = zip.finish()?.into_inner();
        let digest = hex::encode(openssl::sha::sha256(&bytes));
        let face = Face {
            name: "Test",
            path: "test.hwt",
            digest: &digest,
        };
        let path = dir.path().join(face.digest);
        assert!(face.load_with(dir.path(), || Ok(vec![0])).is_err());
        assert!(!path.exists());
        fs::write(&path, b"broken")?;
        face.load_with(dir.path(), || Ok(bytes))?;
        assert_eq!(
            face.load_with(dir.path(), || panic!("unexpected download"))?
                .title,
            "Test"
        );
        Ok(())
    }

    #[test]
    #[ignore = "downloads the community catalog from GitHub"]
    fn all_pinned_faces_have_covers() -> Result<()> {
        let dir = tempfile::tempdir()?;
        for face in FACES {
            assert!(face.load(dir.path())?.preview.is_some(), "{}", face.name);
        }
        Ok(())
    }
}
