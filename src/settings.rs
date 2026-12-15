use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    pub fn index(self) -> u32 {
        match self {
            Self::System => 0,
            Self::Light => 1,
            Self::Dark => 2,
        }
    }

    pub fn from_index(index: u32) -> Self {
        match index {
            1 => Self::Light,
            2 => Self::Dark,
            _ => Self::System,
        }
    }

    pub fn apply(self) {
        let scheme = match self {
            Self::System => adw::ColorScheme::Default,
            Self::Light => adw::ColorScheme::ForceLight,
            Self::Dark => adw::ColorScheme::ForceDark,
        };
        adw::StyleManager::default().set_color_scheme(scheme);
    }
}

pub const AUTO_SYNC_OPTIONS: [u32; 4] = [0, 15, 30, 60];

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PanelPosition {
    pub section: String,
    pub index: usize,
    pub widget: serde_json::Value,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: Theme,
    pub tray: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub panel_position: Option<PanelPosition>,
    pub pause_reconnect: bool,
    pub auto_sync_minutes: u32,
    pub forward_notifications: bool,
    pub excluded_notification_apps: String,
    pub find_phone_command: String,
}

impl AppSettings {
    pub fn auto_sync_index(&self) -> u32 {
        AUTO_SYNC_OPTIONS
            .iter()
            .position(|&m| m == self.auto_sync_minutes)
            .unwrap_or(0) as u32
    }

    pub fn auto_sync_from_index(index: u32) -> u32 {
        AUTO_SYNC_OPTIONS.get(index as usize).copied().unwrap_or(0)
    }
}

fn path() -> PathBuf {
    gtk::glib::user_config_dir().join("huawei-band-linux/settings.json")
}

fn load_from(path: &Path) -> AppSettings {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_to(path: &Path, settings: &AppSettings) -> anyhow::Result<()> {
    let dir = path.parent().expect("settings file has a parent directory");
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut file, settings)?;
    writeln!(file)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

pub fn load() -> AppSettings {
    load_from(&path())
}

pub fn save(settings: &AppSettings) -> anyhow::Result<()> {
    save_to(&path(), settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_and_falls_back_to_defaults() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("config/settings.json");
        assert_eq!(load_from(&file), AppSettings::default());

        let custom = AppSettings {
            theme: Theme::Dark,
            tray: Some(true),
            panel_position: None,
            pause_reconnect: true,
            auto_sync_minutes: 30,
            forward_notifications: true,
            excluded_notification_apps: "spotify, discord".into(),
            find_phone_command: "xdg-open https://example.com".into(),
        };
        save_to(&file, &custom)?;
        assert_eq!(load_from(&file), custom);
        assert_eq!(custom.auto_sync_index(), 2);
        assert_eq!(AppSettings::auto_sync_from_index(2), 30);

        fs::write(&file, "{invalid json")?;
        assert_eq!(load_from(&file), AppSettings::default());
        Ok(())
    }
}
