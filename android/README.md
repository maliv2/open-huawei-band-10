# Open Band 10 for Android

**English** · [Türkçe](i18n/README.tr.md) · [Deutsch](i18n/README.de.md) · [Español](i18n/README.es.md) · [Français](i18n/README.fr.md) · [Italiano](i18n/README.it.md) · [Português](i18n/README.pt.md) · [Русский](i18n/README.ru.md) · [中文](i18n/README.zh.md) · [日本語](i18n/README.ja.md) · [한국어](i18n/README.ko.md) · [العربية](i18n/README.ar.md)

[Download for Android 8.0+](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Open Band 10 connects directly to your Huawei Band 10 over Bluetooth Low Energy on Android 8.0 (API 26) and newer. It works without a Huawei account or Google Play Services, keeps your health history on your phone, and uses internet access only for Open-Meteo weather forecasts.

## Install and connect

1. Download `OpenBand10-v….apk` and `SHA256SUMS` from the same release. You can verify the download with `sha256sum -c --ignore-missing SHA256SUMS`. Allow installing unknown apps if Android prompts you, then install the APK directly.
2. Sync any unsaved history on the previous device and disconnect it. A new pairing can replace the previous connection. If the band already works with this phone, reconnect without resetting it.
3. Open the device card on **Today**, allow Bluetooth permissions, choose **Find Band 10** and select your band. For a new pairing, fill in your profile and confirm on your wrist.
4. Sync starts automatically on connection and stays active through a foreground service. Pull down to refresh. If your profile was unconfirmed, retry under **Band → Profile and goals**.

## Everyday use

- **Today and Health** — Start a live heart rate or stress measurement and explore daily history, sleep stages, SpO₂ and weekly trends.
- **Workouts** — Allow precise location for outdoor GPS routes. Recording starts when the band requests GPS and ends when it stops or disconnects.
- **Band** — Manage alarms, compatible watch faces (194 × 368), custom gallery photo faces, alerts, Find Phone and weather. Automatic weather uses Open-Meteo forecasts; coastal tide estimates are unsuitable for navigation.
- **Notifications and music** — Enable **Notification Access** for Open Band 10 to forward phone notifications to your wrist and control music across media apps (Spotify, YouTube Music, etc.).
- **Archive** — Import or export JSON, CSV and AI-ready health summaries locally on your device.

## Connect to Linux over Wi-Fi

Keep the band connected to your Android phone. Follow the [Wi-Fi setup steps](../README.md#use-with-linux-over-wi-fi) on a trusted network: start a session on Linux under **Band → Phone · Wi-Fi**, then open **Band → Linux PC** on Android and scan the QR code (offline via CameraX + ZXing).

The encrypted session fills gaps in recent history on both devices and copies saved GPS routes to Linux. Keep the Android app open to trigger measurements from your desktop.

## Development

From the repository root, run unit tests and build an APK with Gradle (JDK 17 and Android SDK 35 required):

```sh
cd android
./gradlew --no-daemon testDebugUnitTest assembleDebug
```

Or run `./.github/scripts/build-android.sh` to build, verify the APK structure and signature, and generate `dist/OpenBand10-v<version>.apk` with `SHA256SUMS`.

[Weather protocol](../docs/weather-protocol.md) · [Privacy and security](../SECURITY.md) · [Credits](../NOTICE)
