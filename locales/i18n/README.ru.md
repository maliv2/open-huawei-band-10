# Переводы (`locales/`)

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · **Русский** · [中文](README.zh.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

Все три приложения (**Linux**, **iPhone** и **Android**) используют общую папку `locales/`.
Вы можете добавить новый язык сразу на все платформы, добавив **один JSON-файл**, без изменений в коде на Rust, Swift или Kotlin.

## Встроенные языки

| Код | Язык | Направление |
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

## Как добавить новый язык

1. Скопируйте `locales/en.json` в `locales/<код>.json`, используя код BCP-47 (например `locales/nl.json`, `locales/pl.json` или `locales/pt-BR.json`).
2. Обновите блок `_meta` в начале файла:
   ```json
   "_meta": {
     "code": "nl",
     "name": "Nederlands",
     "english_name": "Dutch",
     "direction": "ltr"
   }
   ```
   - `code` должен совпадать с именем файла (`nl.json` → `"nl"`).
   - `name` отображается в меню выбора **языка** в приложении.
   - `direction` — `"ltr"` или `"rtl"`.
3. Переведите значения в `"strings"`.
   - Ключи слева оставьте без изменений.
   - Сохраните нумерованные подстановки `{0}`, `{1}`, `{2}` (их порядок можно менять под грамматику языка).
   - Отсутствующие или пустые ключи автоматически используют английский вариант.
4. Проверьте файл:
   ```sh
   python3 scripts/check-locales.py
   ```
5. Пересоберите нужную платформу:
   - **Linux:** `cargo build --locked` (`build.rs` автоматически встраивает все `locales/*.json`).
   - **iPhone:** Xcode и `./ios/build-linux.sh` автоматически упаковывают папку `locales/`.
   - **Android:** Gradle автоматически копирует `locales/*.json` в `assets/locales/`.
