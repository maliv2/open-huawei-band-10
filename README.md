# Open Huawei Band 10

**English** · [Türkçe](README.tr.md) · [Download the latest release](https://github.com/maliv2/open-huawei-band-10/releases/latest)

Connect your Huawei Band 10 to **Linux or iPhone** over Bluetooth. Each app works on its own, keeps your history on your device and needs no Huawei account. If you use both, you can sync them over Wi-Fi.

## Choose your app

| | Huawei Band Linux | Open Band 10 for iPhone |
|---|---|---|
| Download | Ubuntu 24.04 `.deb` or Linux x86_64 `.tar.gz` | iOS 16+ · `OpenBand10-v…-unsigned.ipa` |
| First step | Pair in Linux Bluetooth settings, then choose **Band → Pair via HiChain**. | **Sign the IPA before installing.** Open the device card and tap **Find Band 10**. |
| Platform features | Desktop panel, Apple Health XML import and encrypted backups | Outdoor GPS routes and location-based forecasts |
| Instructions | [Linux setup and build guide](docs/linux.md) | [iPhone setup and signing](ios/README.md) |

For a new pairing, enter your profile and confirm on the band. If the band already connects to your iPhone, use Wi-Fi to add Linux without pairing the band again.

## What both apps do

- Review steps, distance, calories, sleep stages and workouts. Track heart rate, blood oxygen and stress over time.
- Start a heart rate or stress measurement, set alarms and goals, and install compatible watch faces.
- Send weather forecasts, moon phases and coastal tides to the band, receive notifications and control music from your wrist. Availability depends on permissions and firmware.

<p align="center">
  <img src="docs/today-en.png" width="520" alt="Linux Today screen with activity totals and a sleep timeline">
  <br><em>Huawei Band Linux with sample data</em>
</p>

## Storage footprint

Both apps are designed to stay lightweight and fast without bloating your device:

- **~150× smaller than the official app (99.3% less storage):** On iPhone, **Open Band 10** takes **6.1 MB total** (4.7 MB app + 1.4 MB documents & data) compared to **918.8 MB** (701.3 MB app + 217.5 MB data) for **HUAWEI Health: Europe**, while handling daily sync, health history, sleep stages, workouts, GPS routes, weather, watch faces, alarms, notifications and music controls locally.
- **Optimized local storage:**
  - **iOS:** Switching the local health archive to a delta-varint + LZFSE binary format cut iOS Documents & Data from **2.6 MB → 1.4 MB (~46% less)** — and compressed the health archive file itself by **~40–65×**.
  - **Linux:** Normalizing `health.sqlite` and compressing day-bucketed GPS routes in `routes.sqlite` reduced local database size by **~8.7× (~88.6% less)** (e.g., 2.66 MB → ~304 KB for two weeks of continuous tracking).
  - Existing data from earlier versions is automatically migrated and verified on first launch with zero data loss.

| App | App Size | Documents & Data | Total |
|---|---:|---:|---:|
| HUAWEI Health: Europe (17.0.103) | 701.3 MB | 217.5 MB | **918.8 MB** |
| Open Band 10 (before optimization) | 4.7 MB | 2.6 MB | **7.3 MB** |
| **Open Band 10 (optimized)** | **4.7 MB** | **1.4 MB** | **6.1 MB** |

<p align="center">
  <img src="docs/storage-huawei-health.jpg" width="240" alt="HUAWEI Health: Europe iOS storage showing 701.3 MB app size and 217.5 MB documents and data">
  <img src="docs/storage-open-band-before.jpg" width="240" alt="Open Band 10 iOS storage before optimization showing 4.7 MB app size and 2.6 MB documents and data">
  <img src="docs/storage-open-band-after.jpg" width="240" alt="Open Band 10 iOS storage after optimization showing 4.7 MB app size and 1.4 MB documents and data">
  <br><em>Left: HUAWEI Health (918.8 MB) · Middle: Open Band 10 before (7.3 MB) · Right: Open Band 10 optimized (6.1 MB)</em>
</p>

## Use both together

Keep the band connected to your iPhone. On the same trusted network, open **Band → iPhone · Wi-Fi → Start Wi-Fi session** on Linux. On iPhone, open **Band → Linux PC** and scan the QR code within three minutes.

The encrypted session fills gaps in recent history on both devices and copies saved GPS routes to Linux. Keep the iPhone app open to start a measurement from your desktop. Linux stores history and routes in unencrypted local databases.

[Privacy and security](SECURITY.md) · [Roadmap](ROADMAP.md) · [Credits](NOTICE) · [AGPL-3.0-or-later](LICENSE)

This independent project is unaffiliated with Huawei.
