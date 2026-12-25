# Translations (`locales/`)

**English** · [Türkçe](i18n/README.tr.md) · [Deutsch](i18n/README.de.md) · [Español](i18n/README.es.md) · [Français](i18n/README.fr.md) · [Italiano](i18n/README.it.md) · [Português](i18n/README.pt.md) · [Русский](i18n/README.ru.md) · [中文](i18n/README.zh.md) · [日本語](i18n/README.ja.md) · [한국어](i18n/README.ko.md) · [العربية](i18n/README.ar.md)

All three apps (**Linux**, **iPhone**, and **Android**) share this single `locales/` folder.
You can add a new language to every platform at once by adding **one JSON file** — no Rust, Swift, or Kotlin code changes required.

## Included languages

| Code | Language | Direction |
|---|---|---|
| `en` | English | LTR |
| `tr` | Türkçe | LTR |
| `de` | Deutsch | LTR |
| `es` | Español | LTR |
| `fr` | Français | LTR |
| `it` | Italiano | LTR |
| `pt` | Português | LTR |
| `ru` | Русский | LTR |
| `zh` | 简体中文 | LTR |
| `ja` | 日本語 | LTR |
| `ko` | 한국어 | LTR |
| `ar` | العربية | RTL |

## Add a new language

1. Copy `locales/en.json` to `locales/<code>.json` using a BCP-47 language code (for example `locales/de.json`, `locales/fr.json`, `locales/es.json`, or `locales/pt-BR.json`).
2. Update the `_meta` block at the top of your new file:
   ```json
   "_meta": {
     "code": "de",
     "name": "Deutsch",
     "english_name": "German",
     "direction": "ltr"
   }
   ```
   - `code` must match the filename (`de.json` → `"de"`).
   - `name` is shown in the in-app **Language** selector.
   - `direction` is `"ltr"` or `"rtl"`.
3. Translate the values inside `"strings"`.
   - Keep keys (left side) untouched.
   - Preserve numbered placeholders such as `{0}`, `{1}`, `{2}`. You may reorder them to fit your language's grammar.
   - Any missing or empty key automatically falls back to English.
4. Validate your file:
   ```sh
   python3 scripts/check-locales.py
   ```
5. Rebuild any platform:
   - **Linux:** `cargo build --locked` (`build.rs` embeds every `locales/*.json` automatically).
   - **iPhone:** Xcode and `./ios/build-linux.sh` bundle the `locales/` folder automatically.
   - **Android:** Gradle copies `locales/*.json` into `assets/locales/` automatically.
