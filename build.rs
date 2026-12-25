use std::{env, fs, path::PathBuf};

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let locales_dir = manifest_dir.join("locales");
    println!("cargo:rerun-if-changed={}", locales_dir.display());

    let mut entries: Vec<(String, PathBuf)> = Vec::new();
    if let Ok(read_dir) = fs::read_dir(&locales_dir) {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("json")
                && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
            {
                println!("cargo:rerun-if-changed={}", path.display());
                entries.push((stem.to_owned(), path));
            }
        }
    }

    // Keep English first, then sort remaining locales alphabetically by code.
    entries.sort_by(|a, b| match (a.0.as_str(), b.0.as_str()) {
        ("en", "en") => std::cmp::Ordering::Equal,
        ("en", _) => std::cmp::Ordering::Less,
        (_, "en") => std::cmp::Ordering::Greater,
        _ => a.0.cmp(&b.0),
    });

    assert!(
        entries.iter().any(|(code, _)| code == "en"),
        "locales/en.json must exist"
    );

    let mut generated = String::from("pub const EMBEDDED_LOCALES: &[(&str, &str)] = &[\n");
    for (code, path) in &entries {
        let abs = path.canonicalize().unwrap_or_else(|_| path.clone());
        generated.push_str(&format!(
            "    ({code:?}, include_str!({:?})),\n",
            abs.to_string_lossy()
        ));
    }
    generated.push_str("];\n");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    fs::write(out_dir.join("locales_gen.rs"), generated).expect("write locales_gen.rs");
}
