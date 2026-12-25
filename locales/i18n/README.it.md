# Traduzioni (`locales/`)

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · **Italiano** · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

Tutte e tre le app (**Linux**, **iPhone** e **Android**) condividono questa singola cartella `locales/`.
Puoi aggiungere una nuova lingua su tutte le piattaforme contemporaneamente aggiungendo **un solo file JSON**, senza modificare codice Rust, Swift o Kotlin.

## Lingue incluse

| Codice | Lingua | Direzione |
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

## Aggiungere una nuova lingua

1. Copia `locales/en.json` in `locales/<codice>.json` usando un codice BCP-47 (ad esempio `locales/nl.json`, `locales/pl.json` o `locales/pt-BR.json`).
2. Aggiorna il blocco `_meta` in cima al file:
   ```json
   "_meta": {
     "code": "nl",
     "name": "Nederlands",
     "english_name": "Dutch",
     "direction": "ltr"
   }
   ```
   - `code` deve corrispondere al nome del file (`nl.json` → `"nl"`).
   - `name` appare nel selettore **Lingua** dell’app.
   - `direction` è `"ltr"` o `"rtl"`.
3. Traduci i valori in `"strings"`.
   - Non modificare le chiavi (lato sinistro).
   - Mantieni i segnaposto numerati `{0}`, `{1}`, `{2}` (puoi riordinarli secondo la grammatica).
   - Le chiavi mancanti o vuote tornano automaticamente all’inglese.
4. Valida il file:
   ```sh
   python3 scripts/check-locales.py
   ```
5. Ricompila una piattaforma qualsiasi:
   - **Linux:** `cargo build --locked` (`build.rs` incorpora automaticamente ogni `locales/*.json`).
   - **iPhone:** Xcode e `./ios/build-linux.sh` includono automaticamente la cartella `locales/`.
   - **Android:** Gradle copia automaticamente `locales/*.json` in `assets/locales/`.
