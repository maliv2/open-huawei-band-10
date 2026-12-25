# Open Huawei Band 10

[English](../../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · **日本語** · [한국어](README.ko.md) · [العربية](README.ar.md)

[最新リリースをダウンロード](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Huawei Band 10 を Bluetooth で **Linux、iPhone、Android** に接続できます。各アプリは単体で動作し、履歴をデバイス内にローカル保存するため Huawei アカウントは不要です。スマートフォンと Linux を併用している場合は Wi-Fi で同期できます。

## アプリを選ぶ

| | Huawei Band Linux | iPhone 版 Open Band 10 | Android 版 Open Band 10 |
|---|---|---|---|
| ダウンロード | Ubuntu 24.04 `.deb` または Linux x86_64 `.tar.gz` | iOS 16 以降 · `OpenBand10-v…-unsigned.ipa` | Android 8.0 以降 · `OpenBand10-v….apk` |
| 最初のステップ | Linux の Bluetooth 設定でペアリングし、**バンド → HiChain でペアリング** を選択します。 | **インストール前に IPA に署名してください。** デバイスカードを開き **Band 10 を検索** をタップします。 | APK を直接インストールし、デバイスカードを開いて **Band 10 を検索** をタップします。 |
| プラットフォーム機能 | デスクトップパネル、Apple ヘルスケア XML インポート、暗号化バックアップ | 屋外 GPS ルートと位置情報ベースの天気予報 | 屋外 GPS ルート、通知転送、汎用音楽コントロール、オフライン QR 同期（Google Play 開発者サービス不要） |
| ガイド | [Linux セットアップ・ビルドガイド](linux.ja.md) | [iPhone セットアップと署名](../../ios/i18n/README.ja.md) | [Android セットアップ・ビルドガイド](../../android/i18n/README.ja.md) |

新規ペアリング時はプロフィールを入力し、バンド側で確認してください。すでに iPhone または Android に接続している場合は、再ペアリングせずに Wi-Fi で Linux を追加できます。

## 3 つのアプリ共通の機能

- 歩数、距離、カロリー、睡眠ステージ、ワークアウトを確認し、心拍数・血中酸素・ストレスの推移を記録できます。
- 心拍数やストレスの測定開始、アラームや目標の設定、対応ウォッチフェイスのインストールに対応しています。
- 天気予報・月齢・潮汐をバンドへ送信し、通知の受信や手元からの音楽操作を行えます（権限とファームウェアに依存します）。
- 共通の [`locales/`](../../locales/i18n/README.ja.md) フォルダにより **12 言語を標準搭載**（English, Türkçe, Deutsch, Español, Français, Italiano, Português, Русский, 中文, 日本語, 한국어, العربية）。JSON ファイルを 1 つ追加するだけで Linux・iPhone・Android の全プラットフォームに新しい言語を追加できます。

<p align="center">
  <img src="../images/today-en.png" width="520" alt="Linux の今日画面（アクティビティ合計と睡眠タイムライン）">
  <br><em>サンプルデータ表示時の Huawei Band Linux</em>
</p>

## ストレージ使用量

3 つのアプリはいずれも軽量・高速に動作するよう設計されています：

- **公式アプリより約 149 倍小さい基本サイズ（99.3% 削減）：** iPhone 版 **Open Band 10** の基本サイズは **4.7 MB**（**HUAWEI Health: Europe** は **701.3 MB**）。日々の同期、健康履歴、睡眠、ワークアウト、GPS ルート、天気、ウォッチフェイス、アラーム、通知、音楽操作をすべてローカルで処理します。
- **最適化されたローカル保存：**
  - **iOS：** delta-varint + LZFSE バイナリ形式により、同一端末の *書類とデータ* を **2.6 MB → 1.4 MB（約 46% 削減）** に圧縮し、アーカイブ本体を **約 40〜65 倍** 軽量化しました。
  - **Linux：** `health.sqlite` の正規化と `routes.sqlite` の日別 GPS ルート圧縮により、ローカル DB サイズを **約 8.7 倍（約 88.6% 削減）** 縮小しました。
  - 旧バージョンのデータは初回起動時に自動でロスレス移行されます。

## Wi-Fi で Linux と連携する

バンドは iPhone または Android に接続したままにしておきます。同じ信頼できるネットワーク上で、Linux 側の **バンド → スマートフォン · Wi-Fi → Wi-Fi セッションを開始** を開き、スマートフォン側の **バンド → Linux PC** から 3 分以内に QR コードを読み取ります。

暗号化セッションにより両端末の直近履歴の欠損を補完し、保存済み GPS ルートを Linux にコピーします。

[翻訳 (`locales/`)](../../locales/i18n/README.ja.md) · [プライバシーとセキュリティ](../../SECURITY.md) · [謝辞](../../NOTICE) · [AGPL-3.0-or-later](../../LICENSE)

本プロジェクトは独立したオープンソースプロジェクトであり、Huawei とは無関係です。
