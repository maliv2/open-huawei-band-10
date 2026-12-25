# 翻訳（`locales/`）

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · **日本語** · [한국어](README.ko.md) · [العربية](README.ar.md)

3 つのアプリ（**Linux**、**iPhone**、**Android**）はこの単一の `locales/` フォルダを共有しています。
Rust・Swift・Kotlin のコードを一切変更せず、**JSON ファイルを 1 つ追加するだけ** で全プラットフォームに新しい言語を追加できます。

## 収録言語

| コード | 言語 | 文字方向 |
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

## 新しい言語を追加する

1. `locales/en.json` を BCP-47 言語コードで `locales/<code>.json` にコピーします（例：`locales/nl.json`、`locales/pl.json`、`locales/pt-BR.json`）。
2. ファイル先頭の `_meta` を更新します：
   ```json
   "_meta": {
     "code": "nl",
     "name": "Nederlands",
     "english_name": "Dutch",
     "direction": "ltr"
   }
   ```
   - `code` はファイル名と一致させる必要があります（`nl.json` → `"nl"`）。
   - `name` はアプリ内の **言語** セレクターに表示されます。
   - `direction` は `"ltr"` または `"rtl"` です。
3. `"strings"` 内の値を翻訳します。
   - 左側のキーは変更しないでください。
   - `{0}`、`{1}`、`{2}` などの番号付きプレースホルダーを保持してください（文法に合わせて順序を変更可能です）。
   - 未翻訳または空のキーは自動で英語にフォールバックします。
4. ファイルを検証します：
   ```sh
   python3 scripts/check-locales.py
   ```
5. 各プラットフォームを再ビルドします：
   - **Linux：** `cargo build --locked`（`build.rs` がすべての `locales/*.json` を自動埋め込み）。
   - **iPhone：** Xcode と `./ios/build-linux.sh` が `locales/` フォルダを自動バンドル。
   - **Android：** Gradle が `locales/*.json` を `assets/locales/` に自動コピー。
