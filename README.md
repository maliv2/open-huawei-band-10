# Open Huawei Band 10

English · [Türkçe](README.tr.md)

A Linux desktop companion for Huawei Band 10 built with Rust, GTK 4 and libadwaita. Pair over Bluetooth, review activity and sleep, and keep a local health archive without a Huawei account. This is an independent project, unaffiliated with Huawei.

## Today

Select **Heart rate** or **Stress** to start a live measurement. Select the same tile again to stop or cancel a queued request. Other readings open **Health** at the matching chart when available. Select the band image to open **Band**. The battery level comes from the last successful battery reading during a full sync. A dash means no reading is available. **Workouts** and **Health** share the same date range.

Click a workout to see heart rate and SpO₂ recorded by the same source during the session. Charts show minute averages with gaps for missing readings. Workout sync fetches summaries. Sync activity within 24 hours of the workout to capture samples for the charts. [Sample workout in Turkish](docs/workout-tr.png)

In **Band**, expand a row to change settings. **Quick actions** includes alarms, weather and watch faces. **Band settings** groups health tracking, alerts, display, language and profile options. [Sample Band tab in Turkish](docs/band-tr.png)

While connected, **Scan**, **Pair via HiChain** and **Activate after factory reset** are disabled. The **Weather** row shows the city, temperature and conditions. Expand it for the daily range, humidity, wind and other details. [Sample weather view in Turkish](docs/weather-tr.png)

In **Health → Total sleep**, each daily bar shows light sleep, deep sleep, REM and naps. Hover over a day for stage durations. Awake time appears separately and does not increase the total. [Sample charts in Turkish](docs/sleep-stages-tr.png)

**Sleep stages** plots local time from left to right. Block widths show elapsed time. Gaps have no recording. Hover over the chart or focus it and use the arrow keys to inspect a stage. The totals include recorded naps and exclude awake time. Today skips awake time before the first sleep stage of each recording and includes the continuous part of the night before midnight. Health charts still split sleep by calendar day.

Average sleeping heart rate, HRV and SpO₂ use TruSleep session values when available, weighted by recorded sleep duration. Without a device average, heart rate and SpO₂ use samples recorded during sleep. Hover over a value for its source. Missing stages and unavailable averages are hidden. TruSleep summaries treat `4294967295` as missing. “HRV relative to baseline” stays raw until its unit is confirmed.

[Light theme preview with sample data](docs/today-en.png) · [Dark theme preview in Turkish](docs/today-tr.png) · [Omarchy panel with sample data](docs/panel-tr.png)

## Downloads

[GitHub Releases](https://github.com/maliv2/open-huawei-band-10/releases/latest) provides an Ubuntu 24.04 amd64 package, a Linux x86_64 tarball and SHA256SUMS. The tarball requires compatible system libraries. Download both files and the checksum list into one directory to verify them with `sha256sum -c SHA256SUMS`. On Ubuntu, install the downloaded package with `sudo apt install ./huawei-band-linux_*_amd64.deb`.

## Run from source

You need a Bluetooth LE adapter, BlueZ, D-Bus, GTK 4.10+, libadwaita 1.5+, OpenSSL, a C compiler, pkg-config and Rust. The project pins Rust 1.99.1 in [mise.toml](mise.toml). Install `secret-tool` and unlock a Secret Service keyring such as GNOME Keyring for pairing. Automatic weather uses `curl`.

On Arch Linux or Omarchy, with Rust installed, run the following commands.

```sh
sudo pacman -S --needed base-devel git bluez bluez-utils gtk4 libadwaita libsecret gnome-keyring openssl curl
sudo systemctl enable --now bluetooth
git clone https://github.com/maliv2/open-huawei-band-10.git
cd open-huawei-band-10
cargo run --release --locked
```

To build and install an Arch package instead, run `cd packaging && makepkg -si` from the checkout. Launch **Huawei Band 10 Linux** from your desktop menu or run `huawei-band-linux`.

For Debian or Ubuntu, use a release with the required GTK and libadwaita versions. Install `build-essential pkg-config libgtk-4-dev libadwaita-1-dev libdbus-1-dev libssl-dev bluez libsecret-tools` alongside Rust and a keyring. Fedora development packages include `gtk4-devel libadwaita-devel dbus-devel openssl-devel`.

## First launch

1. **Choose your language & settings.** English is the default. Open the gear in the top right (**Settings**) to configure app language (restarts on change), appearance (System / Light / Dark), periodic automatic health sync (Off / 15 / 30 / 60 min), automatic Linux desktop notification forwarding (with an optional ignored-apps filter), and an optional custom command/app to launch when **Find Phone** is triggered from the band. Finish any active operation before changing language. App language is separate from **Band → Display and language → Band language**.
2. **Pair the band** in Linux Bluetooth settings. Open **Band → Pair via HiChain** and accept the prompt on the band. The key is saved in your system keyring. On subsequent launches the app tries to reconnect and sync automatically.
3. **Review your data.** Open **Today** for steps, goal progress, recent readings and sleep. **Health** shows trends and individual values. Gaps mean no samples were recorded. Band and Apple Health steps are shown separately.
4. **Refresh as needed.** Use **Sync all** for a full refresh. **Sync selected** retries one category without updating time or weather. A partial sync keeps completed categories.

The band can reject an encrypted HiChain session while Bluetooth stays connected. The app checks once after 35 seconds and before reusing the session. If the band rejects it, the next request renews the session using the saved key. On a band previously paired to Huawei Health, the phone icon may stay gray; activating a factory-reset Band 10 directly from this app turns the connection icon blue.

## Desktop panel

[Compact panel preview without a connected band](docs/tray-tr.png)

On first launch, choose **System tray** or **No icon**. Change your choice under **Settings → Desktop panel**. The desktop controls placement. Ubuntu and other GNOME sessions need AppIndicator support. KDE Plasma and other desktops need a StatusNotifierItem tray. If registration fails, closing the main window still works normally.

Click the icon or choose **Band panel** from its menu. The compact window shows battery and connection status and lets you measure heart rate and stress. SpO₂, sleep, steps and active energy are read-only. Hover over a reading for its date. The menu also opens the full app, syncs all data or quits. With the tray active, closing the main window hides the app. Ctrl+Q quits. Enabling the tray does not add a login startup entry.

## Omarchy top bar

On Omarchy with Quickshell, first launch also offers **Omarchy bar**. The plugin is bundled with the app. Move a portable binary to its permanent location first. To install from source, quit any running copy with Ctrl+Q and run `./omarchy/install.sh` from this checkout. It installs the release binary in `~/.local/bin` and opens it. Choosing the Omarchy bar adds a band icon on the right, next to FreeBuds when available. The widget starts the app in the background and uses the existing auto-sync preference. An existing panel suppresses the second icon.

To apply panel-only changes without rebuilding the application, run `./omarchy/update-panel.sh`. Each revision gets a distinct component path so Quickshell loads the updated files.

- Click the band icon for the last synced battery level and six colored tiles. The panel shows light, deep, REM, awake and nap durations. The daily total includes naps and excludes awake time. The panel shows each stage’s share of recorded time in one colored bar. Missing stages appear as dashes. The connection dot turns red when disconnected. Select the arrow to open the app.
- Use **Today → Copy sleep summary** to copy each stage’s start, end and duration with its timestamped readings in chronological order. Heart rate, SpO₂ and other measurements keep their original times. TruSleep session averages and sleep scores appear separately. When individual HRV samples are unavailable, the app does not fill in minutes with the average. Device fields with unconfirmed units are marked as raw. The button resets three seconds after the last click. A clipboard manager may retain this health data.
- Click the heart or brain to measure heart rate or stress. Click again to stop or cancel a queued request.
- SpO₂, sleep, steps and active calories show the latest synced data. Clicking these tiles does not start a sync.
- Right-click the band icon to open the app. Steps and calories are daily totals. Other values use the latest available day in the last seven days. A dash means no record.

The running app shares only a compact summary and operation status in a user-only file under `$XDG_RUNTIME_DIR`. Readings are visible when the panel is open. Remove the band icon in Omarchy bar settings and quit the app to stop background use.

## Before a factory reset

On **Band**, choose **Band backup → Save band settings** and wait for verification. This syncs the band and creates an encrypted `Band-*.bandvault` in the app data folder. Keep the original system keyring. For a portable copy of health history, use the separate password-protected backup on **Archive**.

After a factory reset (once you select the language on the band and reach the QR setup screen), pair the band in Linux Bluetooth settings, then open **Band → Band backup → Activate after factory reset** (or **Pair via HiChain → Pair after factory reset**). This skips the previous key, requests a new HiChain pairing, sets the clock, sends the initial device/service queries, declares account-free setup (the app never confirms an account switch), and—with your explicit confirmation—sends a one-time acceptance of Huawei’s three device statements so the band leaves the QR screen and shows a blue connection icon. You can either **Activate from scratch** or choose **Activate & restore backup…** to immediately apply a saved `Band-*.bandvault` (supported preferences, profile, step goal, missing event alarms and the selected watch face if still installed). You can also run **Import band settings** separately at any time. Settings come from the last confirmed values in this app; alarms and the face selection are read from the band. Custom face files, unrecorded preferences and unsynced data cannot be recovered. Use **Archive → Restore history from local band backup** to merge the saved records into the computer’s archive.

## Features and device testing

The following results are from a Band 10 on Linux. Available commands depend on firmware.

| Feature | Status |
| --- | --- |
| Pairing, post-reset activation (blue connection icon), reconnection, battery, steps, calories, distance, heart rate, resting heart rate, SpO₂ and basic sleep | Tested on hardware |
| Find my band, Find computer (band-triggered alert), manual & automatic desktop notifications, daily step goal and weather updates | Tested on hardware (Find computer & automatic desktop forwarding added) |
| TruSleep, stress, emotions, HRV, workouts, alarms, measurement settings, heart rate zones and installed watch faces | Implemented with device-dependent support |
| Live heart rate & stress measurement | Tested on hardware (live heart rate and ~40-second HRV stress measurement with band stress calibration; heart rate falls back to a recorded sample from the past 30 minutes if unavailable) |
| Disconnect vibration | Did not trigger when Bluetooth was turned off. The phone icon can remain gray during a working sync. |
| Music controls | Automatic while connected via MPRIS (play/pause, next/previous when supported by the active player) and PipeWire (`wpctl`) system volume |
| Custom watch faces | Experimental local .hwt installation, pending hardware verification |
| Do Not Disturb and smart alarms | Unsupported on the tested firmware |

After syncing, go to **Watch faces → Choose .hwt…**. Choose a trusted Band 10 file (194 × 368). The app checks the package and screen metadata locally and shows the cover when available. [Example preview in Turkish](docs/watchface-tr.png). If the screen, file type or installed list cannot be verified, only preview is available.

Choose **Install & activate** and keep the band nearby. The app transfers the face under a new name and checks the active entry in the band's list. Firmware may reject an otherwise compatible package. If confirmation fails, refresh the list before trying again. The app never removes a face to free space.

**Find my band** sends a stop command after five seconds or when you press **Stop**. A Bluetooth outage can delay the stop. If the alert continues, dismiss it on the band. Keep the app open so it can retry the stop when the connection returns.

To try music controls, close the app and run `HUAWEI_BAND_MUSIC=1 cargo run --locked`. Start playback in an MPRIS player. Under **Band**, leave the artist and title blank and start the music session. Stop the session before other Bluetooth operations.

## Privacy and backups

- Bluetooth and health processing stay on your computer. **The local SQLite database is unencrypted** and uses user-only permissions. Its default location is `~/.local/share/huawei-band-linux/health.sqlite` under the XDG data directory. CSV and JSON exports are also unencrypted.
- In **Archive**, select **Import Apple Health XML** and open `export.xml` from an extracted Apple Health export. Only records with Huawei in the source or device information are imported. Repeated imports skip duplicates.
- Use a SQLCipher-encrypted `.bandvault` backup to move records between computers. Choose a separate password of at least 12 characters. Automatic backups store the password in the system keyring. Restore merges records and preserves existing local values on conflicts. Keep the password available separately.
- App language (`language`) and app settings (`settings.json`: theme, auto-sync interval, notification forwarding) are stored in `$XDG_CONFIG_HOME/huawei-band-linux/`, normally under `~/.config`. Changing them leaves the archive intact.

### Optional weather

Use **Band → Weather → Choose city**. City searches and forecasts send the search text or selected coordinates to [Open-Meteo](https://open-meteo.com/). Weather refreshes on launch, on full sync and every 30 minutes while the app is open, including feels-like temperature, humidity, wind, UV index, hourly precipitation probability, sunrise/sunset, moonrise/moonset and moon phase when supported by the band. Use **Refresh now** for an immediate update. The band display may take a few seconds to catch up.

Without a selected city, the app can read `weather.json` next to the database. Replace the sample values and timestamp with current observations.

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

Supported conditions are `clear`, `partly_cloudy`, `cloudy`, `rain`, `thunderstorm`, `snow` and `fog`. Daily lows and highs are optional.

## Development

[CI](https://github.com/maliv2/open-huawei-band-10/actions/workflows/ci.yml) checks formatting, desktop packaging, Clippy and both languages, then builds Linux artifacts for pull requests and pushes to main. Pushing a tag matching the Cargo version (for example `v0.1.0`) runs the same checks and publishes the verified packages via the [release workflow](.github/workflows/release.yml).

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Default tests use synthetic packets and temporary archives. To check a paired device, close the app and run `cargo test --locked paired_band_status -- --ignored --nocapture` with one paired Band 10. Run hardware tests individually. Some change device settings or send alerts. Remove health data, credentials and device identifiers from issue reports.

Licensed under [AGPL-3.0-or-later](LICENSE). See [NOTICE](NOTICE) for protocol sources and attribution.
