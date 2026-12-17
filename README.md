# Open Huawei Band 10

**English** · [Türkçe](README.tr.md)　|　[Download for Linux and iPhone](https://github.com/maliv2/open-huawei-band-10/releases/latest) · [Build from source](#build-from-source)

Sync your Huawei Band 10 over Bluetooth, explore your sleep and workouts, and control music from your wrist. Your health history stays on your Linux computer. No Huawei account is required.

<p align="center">
  <img src="docs/today-en.png" width="560" alt="Today shows 12,569 steps, 7 hours 15 minutes of sleep, a sleep timeline and 78% battery">
  <br><em>Today in dark mode with the sleep timeline and daily totals. All screenshots use sample data.</em>
</p>

<p align="center">
  <img src="docs/panel-en.png" width="480" alt="Omarchy panel showing Band 10 battery, six daily readings and a breakdown of sleep stages">
  <br><em>Click the band icon at the top right of the Omarchy bar to check your sleep or start a heart rate or stress measurement.</em>
</p>

## Get started

You'll need a Huawei Band 10 and a computer with Bluetooth LE. This independent project is unaffiliated with Huawei.

1. **Install the app.** Choose the Ubuntu 24.04 package (`.deb`) or the Linux x86_64 archive (`.tar.gz`) from [Releases](https://github.com/maliv2/open-huawei-band-10/releases/latest). Open the package with your software installer or extract the archive and run `huawei-band-linux`.
2. **Pair in Linux.** Open Bluetooth settings and pair your Band 10. Make sure your desktop keyring is unlocked.
3. **Confirm on your wrist.** In the app, choose **Band → Pair via HiChain**. Enter your height, weight, birth date and gender for a new pairing. Accept the prompt on the band and check automatic heart rate after setup. The app saves the key and tries to reconnect automatically next time.
4. **Select Sync all** on **Today**. In **Settings**, you can schedule a sync every 15, 30 or 60 minutes, change the theme or switch to Turkish. Changing the app language restarts the app and leaves the band's language unchanged.

> The redesigned Today dashboard, workout charts, desktop panel and local watch face installation are available in v0.3.0 and later.

## Read your day

- **Check a live reading.** Select **Heart rate** or **Stress** on **Today**. Select it again to stop. Stay still for about 40 seconds for stress. If live heart rate fails, check the timestamp. The app may show a sample from the past 30 minutes.
- **Explore a night.** Hover over **Sleep stages** or focus the chart and use the arrow keys. Naps count toward sleep. Awake time is listed separately. **Copy sleep summary** copies the timeline and readings to your clipboard.
- **Compare days.** Open **Health → Total sleep** and hover over a bar to see light, deep, REM and nap durations. **Today** includes the part of your night before midnight. **Health** splits sleep by calendar day.

### Review a workout

Open **Workouts** and select a session. The two charts below follow the same 40-minute run. Each point averages one minute of readings. A gap means there was no sample.

Zone times estimate how long you spent in each heart rate zone using minute averages and the saved thresholds for the band, or the defaults if unavailable. Missing minutes and readings below the warm-up threshold are excluded. Sync **Workouts** again to retrieve recovery times for recent sessions. When the band reports a duration, the percentage shows how much of that interval has elapsed since the workout ended.

<p align="center">
  <img src="docs/workout-en.png" width="520" alt="Workout details for a 5.80 km run with heart rate and blood oxygen charts from 08:10 to 08:50">
</p>

**Missing a chart?** Workout sync retrieves summaries. Sync **Activity** within 24 hours of your workout to collect readings from the same source. **Health** and **Workouts** share a date range.

### Open Band 10 · iPhone and Linux

[Open Band 10](ios/README.md) · Beta 33

Keep the band connected to the iPhone. On the same local network, open **Band → iPhone · Wi-Fi → Start Wi-Fi session** on Linux. Linux releases its own idle Bluetooth connection and pauses direct connection attempts during the session. No new pairing is necessary.

1. Open **Band → Linux PC** on iPhone. Scan your own PC’s QR code within three minutes or enter the session code. Linux uses `qrencode` for the QR image and `ip` to find the local address.
2. Sync fills gaps from the past 30 days on both devices for steps, distance, energy, heart rate, resting heart rate, oxygen, stress, sleep and workout summaries. The last day refreshes every 15 minutes during the session. The local value wins for the same metric and start time. Edits and deletions do not propagate. This version assumes one band.
3. The QR panel manages the connection. On Linux, click the heart rate or stress tile in **Today** to measure. Click again to cancel. **Sync** updates all health categories. The iPhone also runs a full sync when Linux requests a single category. **Band** includes clock, weather, find and eight settings. Settings show the last choices saved on iPhone. All saved GPS routes are copied to Linux automatically. Routes match workouts by time. Both Linux databases are unencrypted on disk.
4. Keep Open Band 10 in the foreground. One command runs at a time. Requests expire after 90 seconds. Cancellation cannot undo applied changes. Linux and iPhone save the pairing in their keyrings. Reopening the app on the same network starts a sync. iOS background refresh can exchange the last day of health data when scheduled. Timing varies. To revoke access, use **Forget iPhone** on Linux and **Forget PC** on iPhone. If the PC address changes, forget both entries and scan again.

When the iPhone goes offline, Linux returns to direct Bluetooth automatically. Direct pairing and sync are available under **Band → Bluetooth**. Wi-Fi sessions preserve Linux pairing and keys.

Update both apps and generate a new QR code. The app uses TCP port 53317. If present, the home IPA service relays encrypted frames to the local session. Keep the session code private. Local transfers use AES-256-GCM. HiChain keys, Apple Health imports and backup keys stay on their original device. Hardware validation is pending.

## Make the band your own

Open **Band** to edit alarms, set a step goal or adjust health tracking. Expand a row to see its controls. While connected, scan, pairing and reset activation are disabled.

| Weather | Watch faces |
| :--- | :--- |
| <img src="docs/weather-en.png" width="340" alt="Expanded weather for İzmir showing 12 °C, wind and sunset"> | <img src="docs/watchface-en.png" width="340" alt="Preview of the Gece watch face with the Install and activate button"> |
| **Band → Weather → Choose city** sends your search or coordinates to [Open-Meteo](https://open-meteo.com/). Forecasts refresh at launch, on full sync and every 30 minutes while open. | After syncing, open **Watch faces → Choose .hwt…**. Select a trusted Band 10 file (194 × 368), review the preview and choose **Install & activate**. Keep the band nearby. |

**Watch faces → Watch face store → Browse** opens a directory of external sites. [4PDA](https://4pda.to/forum/index.php?showtopic=1025248&st=560) hosts community files. [GoTo.WF](https://goto.wf/band6) uses Huawei Health for installation. [Amazfit Watch Faces](https://amazfitwatchfaces.com/h-band-6/fresh) and [HHBand6](https://t.me/s/HHBand6) list older Band 6 designs. Check Band 10 compatibility before installing. Some sites require an account or payment.

Drag a trusted 194 × 368 `.hwt` file into the store or choose **Open .hwt…** to preview it. Sync before opening the store to enable installation. External files only undergo local package and screen checks.

Installation is experimental. The Terminal face was installed and activated on a real Band 10. Other packages may be rejected. If the app cannot verify compatibility, only preview is available. If confirmation fails, refresh the list before retrying. The app never deletes faces to make room.

### From your desktop or your wrist

- **Desktop panel** — Choose **System tray** or **No icon** at first launch. On Omarchy with Quickshell you can also choose **Omarchy bar**. Turn **Settings → Desktop panel** on or off and select **Save**. On Omarchy, choose whether the icon appears in the bar or in the system tray. With the tray active, closing the window hides the app. Press **Ctrl+Q** to quit.
- **Notifications and music** — In **Settings**, turn on notification forwarding and exclude any apps you want to keep private. While connected, use the band to pause playback, skip tracks or change volume.
- **Find a device** — **Band → Find my band** plays an alert for five seconds. Press **Stop** to end it early. If Bluetooth drops, dismiss the alert on the band and keep the app open so it can retry. The band's **Find Phone** action alerts your computer or runs a command you set in **Settings**.

## Keep your history safe

**The local archive, CSV and JSON exports are unencrypted.** The archive is restricted to your user account. Clipboard managers may keep copied sleep reports.

| What you want to do | Where to go |
| :--- | :--- |
| Import an Apple Health export | **Archive → Import Apple Health XML**. Extract the export and select `export.xml`. Only Huawei records are imported. Repeat imports skip duplicates. |
| Move history to another computer | In **Archive**, create an encrypted `.bandvault` with a separate password of at least 12 characters. Keep the password safe. Restore merges records and keeps local values on conflicts. |
| Prepare for a factory reset | **Band → Band backup → Save band settings**. Wait for verification and keep the original system keyring. The backup includes synced history and confirmed settings. |

<details>
<summary>Restore a band that has already been reset</summary>

On the QR setup screen, pair in Linux, then select **Band → Band backup → Activate after factory reset**. Review the device statements before confirming. Choose **Activate from scratch** or **Activate & restore backup…** and select your `Band-*.bandvault`.

The app can restore supported settings, profile, step goal, missing event alarms and the selected face if still installed. It cannot recover custom face files or unsynced data. Use **Archive → Restore history from local band backup** to merge saved history.

</details>

## Features under consideration

### Weather, moon phases and tides

- The complete Huawei Band 10 weather, lunar (illumination % and lunar cycle day via `0F/08` + `01/05` + `18/07`), coastal tide (`0F/0B`), and CN/Global weather icon code protocol is documented in [docs/weather-protocol.md](docs/weather-protocol.md) and verified on real Band 10 hardware in the iOS companion app (`Beta 53`).
- Port coastal tides (`0F/0B`), `18/07` city coordinates, and the full CN/Global condition code table to the Linux desktop app.
- Note: Band 10 reports extended capability bit `192` as `false`, so feels-like temperature, humidity, and weather alerts are not supported on the watch's built-in weather screen.

## Troubleshooting

- **Bluetooth is connected but sync fails.** Try syncing again with the keyring unlocked. The app can renew a rejected session with the saved key. A gray phone icon can coexist with a working connection. A reset is unnecessary for this check.
- **One category failed.** Completed categories are kept. Use **Band → Sync one category → Sync selected** to retry without updating time or weather. Activity covers 24 hours, basic sleep 48 hours, TruSleep and stress 7 days, and workouts 30 days.
- **A control is missing.** Firmware determines available commands. Do Not Disturb and smart alarms were unavailable on the tested band. Turning Bluetooth off did not trigger disconnect vibration.

## Technical reference

### Build from source

Use Rust 1.99.1 ([mise.toml](mise.toml)), a C compiler, pkg-config, GTK 4.10+, libadwaita 1.5+, OpenSSL, BlueZ and D-Bus. Pairing needs `secret-tool` and an unlocked Secret Service keyring. Weather uses `curl`.

On Arch Linux or Omarchy with Rust installed, run

```sh
sudo pacman -S --needed base-devel git bluez bluez-utils gtk4 libadwaita libsecret gnome-keyring openssl curl iproute2 qrencode
sudo systemctl enable --now bluetooth
git clone https://github.com/maliv2/open-huawei-band-10.git
cd open-huawei-band-10
cargo run --release --locked
```

For an Arch package, run `cd packaging && makepkg -si` from the checkout. On Debian or Ubuntu install `build-essential pkg-config libgtk-4-dev libadwaita-1-dev libdbus-1-dev libssl-dev bluez libsecret-tools gnome-keyring curl iproute2 qrencode`. Fedora development packages include `gtk4-devel libadwaita-devel dbus-devel openssl-devel`.

<details>
<summary>Release verification and desktop integration</summary>

Download the packages you need and `SHA256SUMS` from the same release into one directory and run `sha256sum -c --ignore-missing SHA256SUMS`. Check that each downloaded file reports OK. Sign the [iPhone IPA](ios/README.md) before installation. On Ubuntu, run `sudo apt install ./huawei-band-linux_*_amd64.deb`. The tarball needs compatible system libraries.

GNOME needs AppIndicator support for the tray. KDE Plasma uses StatusNotifierItem. Music controls use MPRIS and PipeWire (`wpctl`). Track skipping depends on the player.

On Omarchy, move portable builds to a permanent location before enabling the bar. For a source install, quit the app and run `./omarchy/install.sh`. Use `./omarchy/update-panel.sh` for panel-only updates. The widget starts the app in the background and reads a user-only summary under `$XDG_RUNTIME_DIR`. Remove the widget and quit the app to stop background use.

</details>

<details>
<summary>Local files and offline weather input</summary>

The SQLite archive defaults to `~/.local/share/huawei-band-linux/health.sqlite`. Portable backups use SQLCipher. Automatic backup passwords and pairing keys stay in the system keyring. Preferences live in `$XDG_CONFIG_HOME/huawei-band-linux/` (normally `~/.config/huawei-band-linux/`) as `language` and `settings.json`.

With no city selected, place `weather.json` beside the database. Replace the example values and timestamp with current observations.

```json
{
  "location": "Istanbul",
  "current_c": 9,
  "low_c": 6,
  "high_c": 11,
  "condition": "cloudy",
  "observed_at": "2026-12-12T10:00:00+03:00"
}
```

Use `clear`, `partly_cloudy`, `cloudy`, `rain`, `thunderstorm`, `snow` or `fog`. Daily lows and highs are optional.

</details>

### Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
node omarchy/model.test.cjs
./ios/tests/run.sh
# Linux
cargo test --locked companion::tests::swift_rust_loopback -- --exact --ignored
```

[CI](.github/workflows/ci.yml) runs on pull requests and pushes to `dev` and `main`. It checks credentials and Rust advisories, tests both languages, runs the Omarchy and offline protocol suites, exercises Rust–Swift sync over loopback and builds the iPhone app with Xcode. The required `linux` check waits for all jobs.

Download `linux-x86_64` (Ubuntu package and tarball) and `iphone-unsigned` (IPA) from a successful Actions run. Extract each artifact separately and run `sha256sum -c SHA256SUMS` in each directory. Sign the IPA yourself before installation. After CI passes on `main`, the [release workflow](.github/workflows/release.yml) tags each new Cargo version and publishes both Linux packages, the unsigned iPhone IPA and a shared SHA-256 manifest. Existing releases stay unchanged. See [Security](SECURITY.md) for data handling and private reporting.

Default tests use synthetic data. For a hardware check, close the app and run `cargo test --locked paired_band_status -- --ignored --nocapture` with one paired band. Run hardware tests individually. Some change settings or trigger alerts. Remove health data, identifiers and keys from issue reports.

[AGPL-3.0-or-later](LICENSE) · [Protocol sources and credits](NOTICE)
