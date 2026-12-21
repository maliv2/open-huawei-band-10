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

## Use both together

Keep the band connected to your iPhone. On the same trusted network, open **Band → iPhone · Wi-Fi → Start Wi-Fi session** on Linux. On iPhone, open **Band → Linux PC** and scan the QR code within three minutes.

The encrypted session fills gaps in recent history on both devices and copies saved GPS routes to Linux. Keep the iPhone app open to start a measurement from your desktop. Linux stores history and routes in unencrypted local databases.

[Privacy and security](SECURITY.md) · [Roadmap](ROADMAP.md) · [Credits](NOTICE) · [AGPL-3.0-or-later](LICENSE)

This independent project is unaffiliated with Huawei.
