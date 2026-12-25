# iPhone 版 Open Band 10

[English](../README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [中文](README.zh.md) · **日本語** · [한국어](README.ko.md) · [العربية](README.ar.md)

[iOS 16 以降向けにダウンロード](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Open Band 10 は Bluetooth で Huawei Band 10 に直接接続します。PC が手元になくても履歴を同期・確認できます。天気予報にはインターネット接続が必要です。

## インストールと接続

1. 同じリリースから未署名の IPA と `SHA256SUMS` をダウンロードします。署名前に Linux で `sha256sum -c --ignore-missing SHA256SUMS` を実行して検証できます。**インストール前に iPhone 向けに IPA へ署名してください。** または Xcode で `BandRoute.xcodeproj` を開き、**Signing & Capabilities** でチームと一意の Bundle ID を設定して実機実行できます。
2. 以前の端末で未保存の履歴を同期して切断します。新規ペアリングは以前の接続を上書きする場合があります。すでにこの iPhone で動作している場合はリセットせず再接続してください。
3. **今日** のデバイスカードをタップし、Bluetooth を許可して **Band 10 を検索** からバンドを選択します。新規ペアリング時はプロフィールを入力して手首で確認してください。
4. 接続時に同期が開始されます。下に引いて更新できます。プロフィールが未確認の場合は **バンド → プロフィールと目標** から再試行してください。

## 日常の使い方

- **今日と健康** — ハートまたはストレスのアイコンをタップして測定します。カードを開くと履歴・睡眠ステージ・週間トレンドを確認できます。
- **ワークアウト** — 屋外ルート用に正確な位置情報を許可します。バンドが GPS を要求すると記録が始まり、終了または切断時に停止します。
- **バンド** — アラーム、対応ウォッチフェイス、通知、天気を管理します。位置情報を使わない場合は固定都市を選択できます。自動天気は Apple 地名と Open-Meteo を使用します（潮汐推定値は航海用ではありません）。
- **音楽と通知** — Apple Music 用にメディアアクセスを許可します。バンドにメッセージを表示したい場合のみ iOS 通知共有を有効にしてください。
- **アーカイブ** — 最大 128 MiB の JSON/CSV ファイルをインポート・エクスポートできます。共有前にパスワード保護を有効にしてください（GPS ルートとペアリング鍵は除外されます）。

## Wi-Fi で Linux に接続する

バンドを iPhone に接続したままにします。信頼できるネットワーク上で [Wi-Fi 連携手順](../../docs/i18n/README.ja.md#wi-fi-で-linux-と連携する) に従い、QR コードは外部に共有しないでください。アプリが開いている間、PC から測定・同期・天気送信・対応設定の変更を行えます。

同期は直近 30 日間の欠損を補完し当日分を更新します。既存のローカル値が優先され、保存済みルートは自動的に Linux へコピーされます。アクセスを取り消すには iPhone で **PC を忘れる**、Linux で **iPhone を忘れる** を選択します。

## 開発

リポジトリルートから `./ios/tests/run.sh` で模擬 Bluetooth・プロトコルテストを実行できます。Linux で Swift と Darwin Swift SDK を使えば `./ios/build-linux.sh` で `target/` 配下に未署名 IPA を生成できます（GitHub リリースは Xcode を使用）。

任意の Linux 宅内サービス（`ios/share.sh`）はポート 53317 の HTTP `/OpenBand10.ipa` で最新ビルドを配信します（信頼できる宅内ネットワーク専用・署名必須）。

[プロトコル対応表](../mapping/README.md) · [天気プロトコル](../../docs/weather-protocol.md) · [Apple Media Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleMediaService_Reference/Specification/Specification.html) · [Apple Notification Center Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleNotificationCenterService_Reference/Specification/Specification.html) · [謝辞](../../NOTICE)
