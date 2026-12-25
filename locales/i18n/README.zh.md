# 翻译（`locales/`）

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · **中文** · [日本語](README.ja.md) · [한국어](README.ko.md) · [العربية](README.ar.md)

三款应用（**Linux**、**iPhone** 和 **Android**）共享这一个 `locales/` 目录。
只需添加 **一个 JSON 文件**，即可同时为所有平台新增语言支持，无需修改任何 Rust、Swift 或 Kotlin 代码。

## 已包含语言

| 代码 | 语言 | 文字方向 |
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

## 添加新语言

1. 将 `locales/en.json` 复制为 `locales/<代码>.json`（使用 BCP-47 语言代码，例如 `locales/nl.json`、`locales/pl.json` 或 `locales/pt-BR.json`）。
2. 更新文件顶部的 `_meta` 字段：
   ```json
   "_meta": {
     "code": "nl",
     "name": "Nederlands",
     "english_name": "Dutch",
     "direction": "ltr"
   }
   ```
   - `code` 必须与文件名一致（`nl.json` → `"nl"`）。
   - `name` 会显示在应用内的 **语言** 选择器中。
   - `direction` 为 `"ltr"` 或 `"rtl"`。
3. 翻译 `"strings"` 中的值：
   - 保持左侧键名不变。
   - 保留 `{0}`、`{1}`、`{2}` 等编号占位符（可按语法调整顺序）。
   - 缺失或为空的键会自动回退到英文。
4. 校验文件：
   ```sh
   python3 scripts/check-locales.py
   ```
5. 重新构建任意平台：
   - **Linux：** `cargo build --locked`（`build.rs` 自动嵌入所有 `locales/*.json`）。
   - **iPhone：** Xcode 与 `./ios/build-linux.sh` 会自动打包 `locales/` 目录。
   - **Android：** Gradle 会自动将 `locales/*.json` 复制到 `assets/locales/`。
