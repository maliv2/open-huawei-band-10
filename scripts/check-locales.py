#!/usr/bin/env python3
"""Validate unified locale files in locales/*.json across Linux, iOS, and Android."""

import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LOCALES_DIR = ROOT / "locales"
PLACEHOLDER_RE = re.compile(r"\{(\d+)\}")
CODE_RE = re.compile(r"^[a-z]{2,3}(?:-[A-Za-z0-9]{2,8})*$")


def fail(msg: str) -> None:
    print(f"ERROR: {msg}", file=sys.stderr)
    sys.exit(1)


def extract_code_keys() -> set[str]:
    """Extract literal translation keys referenced in Rust, Swift, and Kotlin sources."""
    keys: set[str] = set()
    str_lit = r'"((?:[^"\\]|\\.)*)"'

    def unescape(raw: str) -> str:
        return (
            raw.replace(r"\"", '"')
            .replace(r"\n", "\n")
            .replace(r"\r", "\r")
            .replace(r"\t", "\t")
            .replace(r"\\", "\\")
        )

    # Rust: tr!("...") and tr_format!("...", ...)
    for path in sorted((ROOT / "src").rglob("*.rs")):
        if path.name == "i18n.rs":
            continue
        src = path.read_text(encoding="utf-8")
        for m in re.finditer(r"\btr(?:_format)?!\s*\(\s*" + str_lit, src):
            keys.add(unescape(m.group(1)))

    # Swift: label("...") and label("...", ...)
    for path in sorted((ROOT / "ios" / "Sources").rglob("*.swift")):
        if path.name == "Localization.swift":
            continue
        src = path.read_text(encoding="utf-8")
        for m in re.finditer(r"(?<!func )\blabel\s*\(\s*" + str_lit, src):
            keys.add(unescape(m.group(1)))

    # Kotlin: label("...") and label("...", ...)
    for path in sorted((ROOT / "android" / "app" / "src" / "main" / "java").rglob("*.kt")):
        if path.name == "Strings.kt":
            continue
        src = path.read_text(encoding="utf-8")
        for m in re.finditer(r"(?<!fun )\blabel\s*\(\s*" + str_lit, src):
            keys.add(unescape(m.group(1)))

    return keys


def validate_locales(strict: bool = False, check_code: bool = True) -> dict[str, dict]:
    if not LOCALES_DIR.is_dir():
        fail(f"Missing locales directory: {LOCALES_DIR}")

    en_path = LOCALES_DIR / "en.json"
    if not en_path.is_file():
        fail("Missing base locale file: locales/en.json")

    locale_files = sorted(LOCALES_DIR.glob("*.json"))
    if not locale_files:
        fail("No locale JSON files found in locales/")

    catalogs: dict[str, dict] = {}
    for path in locale_files:
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
        except Exception as exc:
            fail(f"{path.name}: invalid JSON ({exc})")

        if not isinstance(data, dict):
            fail(f"{path.name}: root must be a JSON object")

        meta = data.get("_meta")
        strings = data.get("strings")
        if not isinstance(meta, dict):
            fail(f"{path.name}: missing or invalid '_meta' object")
        if not isinstance(strings, dict):
            fail(f"{path.name}: missing or invalid 'strings' object")

        code = meta.get("code")
        name = meta.get("name")
        english_name = meta.get("english_name")
        direction = meta.get("direction", "ltr")

        if not isinstance(code, str) or not CODE_RE.match(code):
            fail(f"{path.name}: invalid _meta.code {code!r}")
        if path.stem != code:
            fail(f"{path.name}: filename stem {path.stem!r} must match _meta.code {code!r}")
        if not isinstance(name, str) or not name.strip():
            fail(f"{path.name}: _meta.name must be a non-empty string")
        if not isinstance(english_name, str) or not english_name.strip():
            fail(f"{path.name}: _meta.english_name must be a non-empty string")
        if direction not in ("ltr", "rtl"):
            fail(f"{path.name}: _meta.direction must be 'ltr' or 'rtl'")

        for k, v in strings.items():
            if not isinstance(k, str) or not isinstance(v, str):
                fail(f"{path.name}: all keys and values in 'strings' must be strings")
            if not v.strip():
                fail(f"{path.name}: empty translation for key {k!r}")
            expected_ph = set(PLACEHOLDER_RE.findall(k))
            actual_ph = set(PLACEHOLDER_RE.findall(v))
            if expected_ph != actual_ph:
                fail(
                    f"{path.name}: placeholder mismatch for key {k!r}: "
                    f"expected {sorted(expected_ph)}, got {sorted(actual_ph)} in {v!r}"
                )

        catalogs[code] = data

    base_keys = set(catalogs["en"]["strings"].keys())
    if not base_keys:
        fail("locales/en.json has no strings")

    for code, data in catalogs.items():
        keys = set(data["strings"].keys())
        extra = keys - base_keys
        if extra:
            fail(f"locales/{code}.json contains unknown keys not in en.json: {sorted(extra)[:5]}")
        missing = base_keys - keys
        if (strict or code in ("en", "tr")) and missing:
            fail(f"locales/{code}.json is missing {len(missing)} keys from en.json: {sorted(missing)[:5]}")
        if missing:
            pct = 100.0 * (len(base_keys) - len(missing)) / len(base_keys)
            print(f"INFO: locales/{code}.json covers {pct:.1f}% ({len(base_keys) - len(missing)}/{len(base_keys)})")

    if check_code:
        used_keys = extract_code_keys()
        missing_in_en = sorted(used_keys - base_keys)
        if missing_in_en:
            fail(f"Source code references {len(missing_in_en)} key(s) missing from locales/en.json: {missing_in_en[:5]}")

    print(f"Validated {len(catalogs)} locale(s) ({', '.join(sorted(catalogs))}), {len(base_keys)} keys.")
    return catalogs


def main() -> None:
    parser = argparse.ArgumentParser(description="Validate shared locales/*.json files.")
    parser.add_argument("--strict", action="store_true", help="Require 100%% key coverage for every locale file.")
    parser.add_argument("--no-code-check", action="store_true", help="Skip scanning source files for missing keys.")
    args = parser.parse_args()
    validate_locales(strict=args.strict, check_code=not args.no_code_check)


if __name__ == "__main__":
    main()
