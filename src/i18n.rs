macro_rules! tr {
    ($key:literal $(,)?) => {
        $crate::i18n::translate($key)
    };
}

macro_rules! tr_format {
    ($key:literal $(, $arg:expr)* $(,)?) => {
        $crate::i18n::translate_fmt($key, &[$(&$arg as &dyn ::std::fmt::Display),*])
    };
}

include!(concat!(env!("OUT_DIR"), "/locales_gen.rs"));

use std::{
    collections::HashMap,
    fmt::Display,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct LanguageInfo {
    pub code: String,
    pub name: String,
    #[allow(dead_code)]
    pub english_name: String,
    #[serde(default = "default_direction")]
    #[allow(dead_code)]
    pub direction: String,
}

fn default_direction() -> String {
    "ltr".to_owned()
}

#[derive(Deserialize)]
struct LocaleFile {
    #[serde(rename = "_meta")]
    meta: LanguageInfo,
    strings: HashMap<String, String>,
}

struct Registry {
    languages: Vec<LanguageInfo>,
    catalogs: HashMap<String, HashMap<String, String>>,
}

static REGISTRY: OnceLock<Registry> = OnceLock::new();
static CURRENT_CODE: OnceLock<String> = OnceLock::new();

fn registry() -> &'static Registry {
    REGISTRY.get_or_init(|| {
        let mut languages = Vec::with_capacity(EMBEDDED_LOCALES.len());
        let mut catalogs = HashMap::with_capacity(EMBEDDED_LOCALES.len());
        for (expected_code, raw) in EMBEDDED_LOCALES {
            if let Ok(parsed) = serde_json::from_str::<LocaleFile>(raw)
                && parsed.meta.code == *expected_code
            {
                catalogs.insert(parsed.meta.code.clone(), parsed.strings);
                languages.push(parsed.meta);
            }
        }
        Registry {
            languages,
            catalogs,
        }
    })
}

fn path() -> PathBuf {
    gtk::glib::user_config_dir().join("huawei-band-linux/language")
}

fn read_code(path: &Path) -> String {
    let reg = registry();
    if let Ok(raw) = fs::read_to_string(path) {
        let code = raw.trim();
        if reg.catalogs.contains_key(code) {
            return code.to_owned();
        }
    }
    "en".to_owned()
}

pub fn available_languages() -> &'static [LanguageInfo] {
    &registry().languages
}

pub fn current_code() -> &'static str {
    CURRENT_CODE.get_or_init(|| read_code(&path())).as_str()
}

pub fn turkish() -> bool {
    current_code() == "tr"
}

pub fn translate(key: &'static str) -> &'static str {
    let reg = registry();
    let code = current_code();
    if let Some(value) = reg
        .catalogs
        .get(code)
        .and_then(|map| map.get(key))
        .filter(|value| !value.is_empty())
    {
        return value.as_str();
    }
    if code != "en"
        && let Some(value) = reg
            .catalogs
            .get("en")
            .and_then(|map| map.get(key))
            .filter(|value| !value.is_empty())
    {
        return value.as_str();
    }
    key
}

pub fn translate_fmt(key: &'static str, args: &[&dyn Display]) -> String {
    format_template(translate(key), args)
}

fn format_template(template: &str, args: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(template.len() + args.len() * 8);
    let bytes = template.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 1
                && j < bytes.len()
                && bytes[j] == b'}'
                && let Ok(index) = template[i + 1..j].parse::<usize>()
                && let Some(arg) = args.get(index)
            {
                let _ = std::fmt::Write::write_fmt(&mut out, format_args!("{arg}"));
                i = j + 1;
                continue;
            }
        }
        let ch = template[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn save_to(path: &Path, code: &str) -> anyhow::Result<()> {
    let normalized = if registry().catalogs.contains_key(code) {
        code
    } else {
        "en"
    };
    let dir = path.parent().expect("language file has a parent directory");
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    writeln!(file, "{normalized}")?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

pub fn save(code: &str) -> anyhow::Result<()> {
    save_to(&path(), code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_and_invalid_preferences_use_english() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("config/language");
        assert_eq!(read_code(&path), "en");
        save_to(&path, "tr")?;
        assert_eq!(read_code(&path), "tr");
        save_to(&path, "en")?;
        assert_eq!(read_code(&path), "en");
        fs::write(&path, "invalid")?;
        assert_eq!(read_code(&path), "en");
        Ok(())
    }

    #[test]
    fn embedded_locales_include_all_popular_languages() {
        let langs = available_languages();
        let expected = [
            ("en", "ltr"),
            ("tr", "ltr"),
            ("de", "ltr"),
            ("es", "ltr"),
            ("fr", "ltr"),
            ("it", "ltr"),
            ("pt", "ltr"),
            ("ru", "ltr"),
            ("zh", "ltr"),
            ("ja", "ltr"),
            ("ko", "ltr"),
            ("ar", "rtl"),
        ];
        for (code, dir) in expected {
            let info = langs
                .iter()
                .find(|l| l.code == code)
                .unwrap_or_else(|| panic!("missing embedded locale: {code}"));
            assert_eq!(info.direction, dir, "direction mismatch for {code}");
            assert!(!info.name.is_empty(), "empty name for {code}");
            let catalog = registry().catalogs.get(code).expect("catalog present");
            assert!(
                !catalog
                    .get("Today")
                    .map(String::as_str)
                    .unwrap_or("")
                    .is_empty(),
                "missing 'Today' in {code}"
            );
            assert!(
                !catalog
                    .get("theme.Light")
                    .map(String::as_str)
                    .unwrap_or("")
                    .is_empty(),
                "missing 'theme.Light' in {code}"
            );
        }
    }

    #[test]
    fn format_template_reorders_placeholders_safely() {
        let a = "Alice";
        let b = 42;
        assert_eq!(
            format_template("{1} steps for {0}", &[&a, &b]),
            "42 steps for Alice"
        );
        assert_eq!(
            format_template("Keep {9} and {bad}", &[&a]),
            "Keep {9} and {bad}"
        );
    }
}
