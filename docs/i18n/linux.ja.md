# Huawei Band Linux

[English](../linux.md) · [Türkçe](linux.tr.md) · [Deutsch](linux.de.md) · [Español](linux.es.md) · [Français](linux.fr.md) · [Italiano](linux.it.md) · [Português](linux.pt.md) · [Русский](linux.ru.md) · [中文](linux.zh.md) · **日本語** · [한국어](linux.ko.md) · [العربية](linux.ar.md) · [概要](README.ja.md)

## はじめに

Huawei Band 10 と Bluetooth LE 対応の Linux PC が必要です。本プロジェクトは独立したオープンソースであり、Huawei とは無関係です。

1. **アプリをインストール。** [Releases](https://github.com/maliv2/open-huawei-band-10/releases/latest) から Ubuntu 24.04 パッケージ（`.deb`）または Linux x86_64 アーカイブ（`.tar.gz`）をダウンロードし、インストールまたは展開して `huawei-band-linux` を実行します。
2. **Linux でペアリング。** Bluetooth 設定で Band 10 をペアリングし、キーリングのロックを解除しておきます。
3. **手首で確認。** アプリで **バンド → HiChain でペアリング** を選び、身長・体重・生年月日・性別を入力してバンド側で承認します。鍵が保存され次回から自動再接続を試みます。
4. **「今日」で「すべて同期」を選択。** **設定** で自動同期（15/30/60 分）、テーマ、12 言語の切り替えが行えます（バンド側の言語は変わりません）。

<p align="center">
  <img src="../images/today-en.png" width="560" alt="ダークモードの今日画面（活動合計と睡眠タイムライン）">
  <br><em>ダークモードの今日画面と睡眠タイムライン（サンプルデータ）。</em>
</p>

## 日常の使い方

- **ライブ測定：** **今日** で **心拍数** または **ストレス** を選択します（ストレス測定は約 40 秒間静止してください）。
- **睡眠とトレンド：** **睡眠ステージ** にカーソルを合わせるか矢印キーで操作し、**健康 → 合計睡眠** で日別比較やクリップボードへのコピーができます。
- **ワークアウト：** **ワークアウト** を開いて心拍数・SpO₂・心拍ゾーン・回復時間を確認できます。
- **カスタマイズ：** アラーム、歩数目標、[Open-Meteo](https://open-meteo.com/) 天気（月齢・潮汐対応）、互換 `.hwt` ウォッチフェイス（194 × 368）、デスクトップパネル（トレイ / Omarchy バー）、通知転送、MPRIS 音楽操作、**バンド／端末を探す** を利用できます。

## データとバックアップ

- ローカル SQLite アーカイブ（`~/.local/share/huawei-band-linux/health.sqlite`）と CSV/JSON エクスポートは暗号化されておらず、ユーザーアカウント限定で保護されます。
- **アーカイブ → Apple Health XML をインポート** から取り込み可能です。
- 別 PC への移行や初期化前には **アーカイブ** または **バンド → バンドバックアップ** から暗号化 `.bandvault` を作成してください。

## ソースからビルド

Rust 1.99.1（[mise.toml](../../mise.toml)）、C コンパイラ、`pkg-config`、GTK 4.10+、libadwaita 1.5+、OpenSSL、BlueZ、D-Bus、`secret-tool`、`curl` が必要です。

```sh
# Arch Linux / Omarchy
sudo pacman -S --needed base-devel git bluez bluez-utils gtk4 libadwaita libsecret gnome-keyring openssl curl iproute2 qrencode
sudo systemctl enable --now bluetooth
git clone https://github.com/maliv2/open-huawei-band-10.git
cd open-huawei-band-10
cargo run --release --locked
```

Arch パッケージ：`cd packaging && makepkg -si`。Debian/Ubuntu では `build-essential pkg-config libgtk-4-dev libadwaita-1-dev libdbus-1-dev libssl-dev bluez libsecret-tools gnome-keyring curl iproute2 qrencode` をインストールしてください。

[iPhone ガイド](../../ios/i18n/README.ja.md) · [Android ガイド](../../android/i18n/README.ja.md) · [プライバシーとセキュリティ](../../SECURITY.md) · [AGPL-3.0-or-later](../../LICENSE) · [謝辞](../../NOTICE)
