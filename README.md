# Open Huawei Band 10

**English** · [Türkçe](docs/i18n/README.tr.md) · [Deutsch](docs/i18n/README.de.md) · [Español](docs/i18n/README.es.md) · [Français](docs/i18n/README.fr.md) · [Italiano](docs/i18n/README.it.md) · [Português](docs/i18n/README.pt.md) · [Русский](docs/i18n/README.ru.md) · [中文](docs/i18n/README.zh.md) · [日本語](docs/i18n/README.ja.md) · [한국어](docs/i18n/README.ko.md) · [العربية](docs/i18n/README.ar.md)

[Download the latest release](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Connect your Huawei Band 10 to **Linux, iPhone or Android** over Bluetooth. Each app works on its own, keeps your history on your device and needs no Huawei account. If you use Linux alongside your phone, you can sync them over Wi-Fi.

## Choose your app

| | Huawei Band Linux | Open Band 10 for iPhone | Open Band 10 for Android |
|---|---|---|---|
| Download | Ubuntu 24.04 `.deb` or Linux x86_64 `.tar.gz` | iOS 16+ · `OpenBand10-v…-unsigned.ipa` | Android 8.0+ · `OpenBand10-v….apk` |
| First step | Pair in Linux Bluetooth settings, then choose **Band → Pair via HiChain**. | **Sign the IPA before installing.** Open the device card and tap **Find Band 10**. | Install the APK directly, open the device card and tap **Find Band 10**. |
| Platform features | Desktop panel, Apple Health XML import and encrypted backups | Outdoor GPS routes and location-based forecasts | Outdoor GPS routes, notification forwarding, universal music control and offline QR sync (no Google Play Services) |
| Instructions | [Linux setup and build guide](docs/linux.md) | [iPhone setup and signing](ios/README.md) | [Android setup and build guide](android/README.md) |

For a new pairing, enter your profile and confirm on the band. If the band already connects to your iPhone or Android phone, use Wi-Fi to add Linux without pairing the band again.

## What all apps do

- Review steps, distance, calories, sleep stages and workouts. Track heart rate, blood oxygen and stress over time.
- Start a heart rate or stress measurement, set alarms and goals, and install compatible watch faces.
- Send weather forecasts, moon phases and coastal tides to the band, receive notifications and control music from your wrist. Availability depends on permissions and firmware.
- Switch between **12 built-in languages** (English, Türkçe, Deutsch, Español, Français, Italiano, Português, Русский, 中文, 日本語, 한국어, العربية) powered by a single shared [`locales/`](locales/README.md) directory — anyone can add a new language for Linux, iPhone and Android by adding just one JSON file.

<p align="center">
  <img src="docs/images/today-en.png" width="520" alt="Linux Today screen with activity totals and a sleep timeline">
  <br><em>Huawei Band Linux with sample data</em>
</p>

## Storage footprint

All three apps are designed to stay lightweight and fast without bloating your device:

- **~149× smaller base app size than the official app (99.3% smaller):** On iPhone, **Open Band 10** has a base app size of **4.7 MB** compared to **701.3 MB** for **HUAWEI Health: Europe**, while handling daily sync, health history, sleep stages, workouts, GPS routes, weather, watch faces, alarms, notifications and music controls locally.
- **Optimized local data storage:**
  - **iOS:** Switching the local health archive to a delta-varint + LZFSE binary format cut Open Band 10's iOS Documents & Data on the same device from **2.6 MB → 1.4 MB (~46% less)** — and compressed the health archive file itself by **~40–65×**.
  - **Linux:** Normalizing `health.sqlite` and compressing day-bucketed GPS routes in `routes.sqlite` reduced local database size by **~8.7× (~88.6% less)** (e.g., 2.66 MB → ~304 KB for two weeks of continuous tracking).
  - Existing data from earlier versions is automatically migrated and verified on first launch with zero data loss.

| App | App Size | Documents & Data (on test iPhone) |
|---|---:|---:|
| HUAWEI Health: Europe (17.0.103) | **701.3 MB** | 217.5 MB* |
| Open Band 10 (before optimization) | **4.7 MB** | 2.6 MB |
| **Open Band 10 (optimized)** | **4.7 MB** | **1.4 MB** |

*\*Documents & Data varies by usage history and cache; the ~149× comparison above is based strictly on the base App Size (701.3 MB vs 4.7 MB).*

<p align="center">
  <img src="docs/images/storage-huawei-health.jpg" width="240" alt="HUAWEI Health: Europe iOS storage showing 701.3 MB app size and 217.5 MB documents and data">
  <img src="docs/images/storage-open-band-before.jpg" width="240" alt="Open Band 10 iOS storage before optimization showing 4.7 MB app size and 2.6 MB documents and data">
  <img src="docs/images/storage-open-band-after.jpg" width="240" alt="Open Band 10 iOS storage after optimization showing 4.7 MB app size and 1.4 MB documents and data">
  <br><em>Left: HUAWEI Health (701.3 MB app) · Middle: Open Band 10 before (4.7 MB app, 2.6 MB data) · Right: Open Band 10 optimized (4.7 MB app, 1.4 MB data)</em>
</p>

## Use with Linux over Wi-Fi

Keep the band connected to your iPhone or Android phone. On the same trusted network, open **Band → Phone · Wi-Fi → Start Wi-Fi session** on Linux. On your phone, open **Band → Linux PC** and scan the QR code within three minutes.

The encrypted session fills gaps in recent history on both devices and copies saved GPS routes to Linux. Keep the phone app open to start a measurement from your desktop. Linux stores history and routes in unencrypted local databases.

[Translations (`locales/`)](locales/README.md) · [Privacy and security](SECURITY.md) · [Credits](NOTICE) · [AGPL-3.0-or-later](LICENSE)

This independent project is unaffiliated with Huawei.
