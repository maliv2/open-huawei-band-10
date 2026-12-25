# Open Band 10 for iPhone

**English** · [Türkçe](i18n/README.tr.md) · [Deutsch](i18n/README.de.md) · [Español](i18n/README.es.md) · [Français](i18n/README.fr.md) · [Italiano](i18n/README.it.md) · [Português](i18n/README.pt.md) · [Русский](i18n/README.ru.md) · [中文](i18n/README.zh.md) · [日本語](i18n/README.ja.md) · [한국어](i18n/README.ko.md) · [العربية](i18n/README.ar.md)

[Download for iOS 16+](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Open Band 10 connects directly to your Huawei Band 10 over Bluetooth. You can sync and review your history away from your computer. Weather forecasts need internet access.

## Install and connect

1. Download the unsigned IPA and `SHA256SUMS` from the same release. Check the file before signing with `sha256sum -c --ignore-missing SHA256SUMS` on Linux. **Sign the IPA for your iPhone before installation.** Alternatively, open `BandRoute.xcodeproj` in Xcode, choose your team and a unique bundle identifier under **Signing & Capabilities**, then run on your device.
2. Sync any unsaved history on the previous device and disconnect it. A new pairing can replace the previous connection. If the band already works with this iPhone, reconnect without resetting it.
3. Tap the device card on **Today**, allow Bluetooth, choose **Find Band 10** and select your band. For a new pairing, fill in your profile and confirm on your wrist. If prompted to complete account-free setup, review the statements before continuing.
4. Sync starts on connection. Pull down to refresh. If your profile was unconfirmed, retry under **Band → Profile and goals**.

## Everyday use

- **Today and Health** — Tap the heart or stress icon to measure. Open a card to explore history, sleep stages and weekly trends.
- **Workouts** — Allow precise location for outdoor routes. Recording starts when the band requests GPS and ends when it stops requesting GPS or disconnects. Background recording depends on iOS permissions. Select a workout to see its route and readings.
- **Band** — Manage alarms, compatible watch faces, alerts and weather. Choose a fixed city to avoid location access. Automatic weather uses Apple place names and Open-Meteo forecasts. Coastal tide estimates are unsuitable for navigation.
- **Music and notifications** — Allow media access for Apple Music. Enable iOS notification sharing only if you want messages visible on the band. Support varies with firmware and media output.
- **Archive** — Import or export JSON and CSV files up to 128 MiB. Enable password protection before sharing. Exports exclude GPS routes and pairing keys. Back up before switching app identifiers.

## Connect to Linux over Wi-Fi

Keep the band connected to the iPhone. Follow the [Wi-Fi setup steps](../README.md#use-with-linux-over-wi-fi) on a trusted network. Keep the QR code private. The PC can request measurements, sync, send weather and change supported settings while the phone app is open.

Sync fills gaps from the last 30 days and refreshes the latest day during a session. Existing local values take priority. Edits and deletions stay local. Saved routes are copied to Linux automatically. To revoke access, choose **Forget PC** on iPhone and **Forget iPhone** on Linux.

## Development

From the repository root, run `./ios/tests/run.sh` for simulated Bluetooth and protocol tests. These checks cannot verify iOS permissions, background behavior or physical firmware. With Swift and a Darwin Swift SDK on Linux, `./ios/build-linux.sh` produces an unsigned IPA under `target/`. GitHub releases use Xcode.

The optional Linux home service (`ios/share.sh`) serves the newest completed build at `/OpenBand10.ipa` over HTTP on port 53317. Use only on a trusted home network. Signing is still required.

[Protocol mapping](mapping/README.md) · [Weather protocol](../docs/weather-protocol.md) · [Apple Media Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleMediaService_Reference/Specification/Specification.html) · [Apple Notification Center Service](https://developer.apple.com/library/archive/documentation/CoreBluetooth/Reference/AppleNotificationCenterService_Reference/Specification/Specification.html) · [Credits](../NOTICE)
