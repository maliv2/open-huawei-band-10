// Both format strings are checked by the Rust compiler, including named captures.
macro_rules! tr {
    ($en:literal, $tr:literal $(,)?) => {
        if $crate::i18n::turkish() { $tr } else { $en }
    };
}
macro_rules! tr_format {
    ($en:literal, $tr:literal $(, $($args:tt)*)?) => {
        if $crate::i18n::turkish() {
            format!($tr $(, $($args)*)?)
        } else {
            format!($en $(, $($args)*)?)
        }
    };
}

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::OnceLock,
};

static TURKISH: OnceLock<bool> = OnceLock::new();

fn path() -> PathBuf {
    gtk::glib::user_config_dir().join("huawei-band-linux/language")
}

fn read(path: &Path) -> bool {
    fs::read_to_string(path).is_ok_and(|s| s.trim() == "tr")
}

pub fn turkish() -> bool {
    *TURKISH.get_or_init(|| read(&path()))
}

pub fn code(tr: bool) -> &'static str {
    if tr { "tr" } else { "en" }
}

fn save_to(path: &Path, tr: bool) -> anyhow::Result<()> {
    let dir = path.parent().expect("language file has a parent directory");
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    writeln!(file, "{}", code(tr))?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

pub fn save(tr: bool) -> anyhow::Result<()> {
    save_to(&path(), tr)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_and_invalid_preferences_use_english() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("config/language");
        assert!(!read(&path));
        save_to(&path, true)?;
        assert!(read(&path));
        save_to(&path, false)?;
        assert!(!read(&path));
        fs::write(&path, "invalid")?;
        assert!(!read(&path));
        Ok(())
    }
}
