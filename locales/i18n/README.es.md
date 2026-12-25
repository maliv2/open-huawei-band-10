# Traducciones (`locales/`)

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · **Español** · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

Las tres aplicaciones (**Linux**, **iPhone** y **Android**) comparten esta única carpeta `locales/`.
Puedes añadir un nuevo idioma a todas las plataformas a la vez agregando **un solo archivo JSON**, sin modificar código Rust, Swift ni Kotlin.

## Idiomas incluidos

| Código | Idioma | Dirección |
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

## Añadir un nuevo idioma

1. Copia `locales/en.json` a `locales/<código>.json` usando un código BCP-47 (por ejemplo `locales/nl.json`, `locales/pl.json` o `locales/pt-BR.json`).
2. Actualiza el bloque `_meta` al inicio del archivo:
   ```json
   "_meta": {
     "code": "nl",
     "name": "Nederlands",
     "english_name": "Dutch",
     "direction": "ltr"
   }
   ```
   - `code` debe coincidir con el nombre del archivo (`nl.json` → `"nl"`).
   - `name` se muestra en el selector de **Idioma** de la app.
   - `direction` es `"ltr"` o `"rtl"`.
3. Traduce los valores dentro de `"strings"`.
   - Mantén intactas las claves (lado izquierdo).
   - Conserva los marcadores numerados `{0}`, `{1}`, `{2}` (puedes reordenarlos según la gramática).
   - Cualquier clave ausente o vacía vuelve automáticamente al inglés.
4. Valida tu archivo:
   ```sh
   python3 scripts/check-locales.py
   ```
5. Recompila cualquier plataforma:
   - **Linux:** `cargo build --locked` (`build.rs` incrusta automáticamente cada `locales/*.json`).
   - **iPhone:** Xcode y `./ios/build-linux.sh` empaquetan automáticamente la carpeta `locales/`.
   - **Android:** Gradle copia automáticamente `locales/*.json` en `assets/locales/`.
