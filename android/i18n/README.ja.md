# Android 版 Open Band 10

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · **日本語** · [한국어](README.ko.md) · [العربية](README.ar.md)

[Android 8.0 以降向けにダウンロード](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Open Band 10 は Android 8.0（API 26）以降で Huawei Band 10 と Bluetooth Low Energy で直接接続します。Huawei アカウントや Google Play 開発者サービスは不要で、健康履歴を端末内にローカル保存し、インターネット接続は Open-Meteo の天気予報取得のみに使用します。

## インストールと接続

1. 同じリリースから `OpenBand10-v….apk` と `SHA256SUMS` をダウンロードします。`sha256sum -c --ignore-missing SHA256SUMS` で検証できます。Android の案内に従い提供元不明のアプリを許可し、APK を直接インストールしてください。
2. 以前の端末で未保存の履歴を同期して切断します。新規ペアリングは以前の接続を上書きする場合があります。すでにこの端末で動作している場合はリセットせず再接続してください。
3. **今日** のデバイスカードを開き、Bluetooth 権限を許可して **Band 10 を検索** からお使いのバンドを選択します。新規ペアリング時はプロフィールを入力し、バンド側で確認します。
4. 接続すると自動で同期が始まり、フォアグラウンドサービスで維持されます。下に引いて更新できます。プロフィールが未確認の場合は **バンド → プロフィールと目標** から再試行してください。

## 日常の使い方

- **今日と健康** — 心拍数やストレスのリアルタイム測定を開始し、日次履歴、睡眠ステージ、SpO₂、週間トレンドを確認できます。
- **ワークアウト** — 屋外 GPS ルート用に正確な位置情報を許可します。バンドが GPS を要求すると記録が始まり、終了または切断時に停止します。
- **バンド** — アラーム、対応ウォッチフェイス（194 × 368）、ギャラリー写真ウォッチフェイス、通知、端末を探す、天気を管理します。自動天気は Open-Meteo を使用します（潮汐推定値は航海用ではありません）。
- **通知と音楽** — Open Band 10 の **通知へのアクセス** を有効にすると、スマホの通知をバンドへ転送し、各種音楽アプリ（Spotify、YouTube Music など）を操作できます。
- **アーカイブ** — JSON、CSV、AI 向け健康サマリーを端末内でローカルにインポート・エクスポートできます。

## Wi-Fi で Linux に接続する

バンドを Android 端末に接続したままにします。信頼できるネットワーク上で [Wi-Fi 連携手順](../../docs/i18n/README.ja.md#wi-fi-で-linux-と連携する) に従い、Linux 側で **バンド → スマートフォン · Wi-Fi** からセッションを開始し、Android 側の **バンド → Linux PC** で QR コードを読み取ります（CameraX + ZXing によるオフライン読み取り）。

暗号化セッションにより両端末の直近履歴を補完し、保存済み GPS ルートを Linux にコピーします。PC から測定を開始するには Android アプリを開いたままにしてください。

## 開発

リポジトリルートから Gradle で単体テストと APK ビルドを実行します（JDK 17 と Android SDK 35 が必要）：

```sh
cd android
./gradlew --no-daemon testDebugUnitTest assembleDebug
```

または `./.github/scripts/build-android.sh` を実行すると、ビルド、APK の構造と署名の検証、`dist/OpenBand10-v<version>.apk` および `SHA256SUMS` の生成を一括で行います。

[天気プロトコル](../../docs/weather-protocol.md) · [プライバシーとセキュリティ](../../SECURITY.md) · [謝辞](../../NOTICE)
