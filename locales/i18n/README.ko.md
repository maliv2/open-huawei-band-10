# 번역 (`locales/`)

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · [日本語](README.ja.md) · **한국어** · [العربية](README.ar.md)

세 앱(**Linux**, **iPhone**, **Android**) 모두 이 단일 `locales/` 폴더를 공유합니다.
Rust, Swift, Kotlin 코드를 수정하지 않고 **JSON 파일 하나만 추가**하면 모든 플랫폼에 새 언어를 추가할 수 있습니다.

## 포함된 언어

| 코드 | 언어 | 방향 |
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

## 새 언어 추가하기

1. `locales/en.json`을 BCP-47 언어 코드로 `locales/<code>.json`에 복사합니다(예: `locales/nl.json`, `locales/pl.json`, `locales/pt-BR.json`).
2. 파일 상단의 `_meta` 블록을 수정합니다:
   ```json
   "_meta": {
     "code": "nl",
     "name": "Nederlands",
     "english_name": "Dutch",
     "direction": "ltr"
   }
   ```
   - `code`는 파일명과 일치해야 합니다(`nl.json` → `"nl"`).
   - `name`은 앱 내 **언어** 선택기에 표시됩니다.
   - `direction`은 `"ltr"` 또는 `"rtl"`입니다.
3. `"strings"` 안의 값을 번역합니다.
   - 왼쪽 키는 변경하지 마세요.
   - `{0}`, `{1}`, `{2}` 같은 번호 자리 표시자를 유지하세요(문법에 맞게 순서를 바꿀 수 있습니다).
   - 누락되거나 비어 있는 키는 자동으로 영어로 대체됩니다.
4. 파일을 검증합니다:
   ```sh
   python3 scripts/check-locales.py
   ```
5. 원하는 플랫폼을 다시 빌드합니다:
   - **Linux:** `cargo build --locked`(`build.rs`가 모든 `locales/*.json`을 자동 내장).
   - **iPhone:** Xcode와 `./ios/build-linux.sh`가 `locales/` 폴더를 자동 번들링.
   - **Android:** Gradle이 `locales/*.json`을 `assets/locales/`로 자동 복사.
