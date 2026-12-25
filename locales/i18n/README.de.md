# Übersetzungen (`locales/`)

[English](../README.md) · [Türkçe](README.tr.md) · **Deutsch** · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

Alle drei Apps (**Linux**, **iPhone** und **Android**) teilen sich diesen einzigen `locales/`-Ordner.
Du kannst allen Plattformen gleichzeitig eine neue Sprache hinzufügen, indem du **eine einzige JSON-Datei** ergänzt — ohne Änderungen an Rust-, Swift- oder Kotlin-Code.

## Enthaltene Sprachen

| Code | Sprache | Schreibrichtung |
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

## Neue Sprache hinzufügen

1. Kopiere `locales/en.json` nach `locales/<code>.json` mit einem BCP-47-Sprachcode (z. B. `locales/nl.json`, `locales/pl.json` oder `locales/pt-BR.json`).
2. Aktualisiere den `_meta`-Block am Anfang deiner Datei:
   ```json
   "_meta": {
     "code": "nl",
     "name": "Nederlands",
     "english_name": "Dutch",
     "direction": "ltr"
   }
   ```
   - `code` muss dem Dateinamen entsprechen (`nl.json` → `"nl"`).
   - `name` wird im **Sprache**-Auswahlmenü der App angezeigt.
   - `direction` ist `"ltr"` oder `"rtl"`.
3. Übersetze die Werte unter `"strings"`.
   - Lasse die Schlüssel (linke Seite) unverändert.
   - Behalte nummerierte Platzhalter wie `{0}`, `{1}`, `{2}` bei (Reihenfolge darf an die Grammatik angepasst werden).
   - Fehlende oder leere Schlüssel fallen automatisch auf Englisch zurück.
4. Prüfe deine Datei:
   ```sh
   python3 scripts/check-locales.py
   ```
5. Erstelle eine beliebige Plattform neu:
   - **Linux:** `cargo build --locked` (`build.rs` bettet alle `locales/*.json` automatisch ein).
   - **iPhone:** Xcode und `./ios/build-linux.sh` bündeln den `locales/`-Ordner automatisch.
   - **Android:** Gradle kopiert `locales/*.json` automatisch nach `assets/locales/`.
