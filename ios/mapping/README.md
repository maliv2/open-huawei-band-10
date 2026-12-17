# Band 10 protocol mapping

**English** · [Türkçe](README.tr.md) · [iPhone guide](../README.md)

Use this checklist to compare one action at a time with the Bluetooth commands observed on an already paired test device. The last column lists hypotheses. See the [weather protocol](../../docs/weather-protocol.md) for confirmed packet layouts.

## Offline checks

Run from the repository root. The first command previews the weather steps without connecting to a device.

```sh
python3 -B ios/mapping/record.py W
python3 -B -m unittest discover -s ios/mapping
for test in ios/mapping/test_*.js; do node "$test"; done
```

## Device checks

Use only a device you control with an existing connection. Never reset, unpair or transfer keys for a test. Keep captures, identifiers, locations, notifications and readings private. Leave critical alerts and health tracking enabled.

Start with a 30-second idle baseline, then try weather and music. Wait for each operation to finish. Skip unsupported or irreversible steps, restore the initial state and repeat to check reproducibility. Record discrepancies between the phone and band.

With Frida tools installed on a configured test host, `python3 -B ios/mapping/record.py B --live` runs the baseline. Use a group letter or an individual ID. Review local metadata with `python3 -B ios/mapping/record.py --report <file.tsv>`. TX indicates a write from the app and RX a notification from the band.

## Scenarios

The recorder reads these IDs and splits actions at each **›**. Keep the order and step counts in sync with the Turkish table.

| ID | Actions | Candidate or note |
|---|---|---|
| B01 | Stay on the device card without touching anything | Idle |
| B02 | Pull down on the main Health screen to sync once | TX + RX |
| B03 | Return to the device card and check the battery indicator | 01/08 or cache |
| W01 | Open Weather reports | 0F |
| W02 | Turn reports off if enabled › Turn reports on | 0F/05,09 |
| W03 | Open Weather on the band › Sync once on the phone › Open the hourly forecast › Scroll to daily forecasts › Check UV, humidity, wind and air quality › Check sunrise, sunset and moon phase | 0F/04,0C,01,08 |
| W04 | Switch temperature units › Check the band › Restore the original unit | 0F or 0C |
| W05 | With existing location access, background the app › Reopen Weather on the band › Bring the app to the foreground › Restore the original weather setting | Cache check |
| M01 | Queue two tracks in Apple Music at low volume › Open Music on the band and check the title and playback state | 25 or AMS |
| M02 | Pause from the band › Resume › Next track › Previous track › Raise volume one step › Lower volume one step › Pause on the phone and check the band | 25/01–03 or AMS |
| M03 | Resume playback › Background the app › Pause from the band › Resume › Lock the iPhone › Pause › Resume › Unlock the iPhone and reopen the app | iOS media session |
| M04 | Start Spotify › Pause from the band › Resume › Next track › Raise volume › Lower volume › Stop Spotify on the phone | 25 or AMS |
| M05 | Start a YouTube playlist › Pause from the band › Resume › Next video › Raise volume › Lower volume › Stop YouTube on the phone | Repeat M03 if lock screen playback works |
| M06 | Toggle music control if available › Try playback from the band › Restore the setting › Stop playback and restore volume | Switch may be absent |
| N01 | Open notifications › Toggle notifications for a test app only › Send a blank local test notification › Restore the setting › Repeat the notification | ANCS or uygulama |
| N02 | Receive a test reminder on the lock screen › Open it on the band › Dismiss it from the band › Check the phone | ANCS |
| N03 | Observe an incoming call on a consenting test line › Mute from the band if available › Decline a second test call if available | Never record numbers |
| N04 | Toggle mute when unworn › Restore › Toggle disconnect alert › Restore | 02/08, 0B/03 |
| F01 | Start Find Phone in a quiet place › Stop immediately › Repeat with the screen locked › Stop immediately | 0B/01, 37/01 |
| F02 | Start Find Band from the phone › Stop immediately | 37/01 |
| F03 | Point the iPhone camera at a blank surface › Open remote shutter on the band › Take one test photo › Close Camera | iOS or BLE |
| A01 | Open alarms › Add a future one-time TEST alarm › Edit the minute › Disable it › Delete only TEST › Reload the list | 08/01,03,08 |
| A02 | List installed faces › Switch to another installed face › Restore the original › Change on the band › Check the phone › Restore the original | 27/01–03 |
| A03 | If space permits, open a free face › Install only if no deletion or overwrite is needed › Restore the original face | 27, 2C |
| D01 | Toggle raise to wake › Raise your wrist › Restore › Check scheduling if available | 01/09 |
| D02 | Change wrist › Restore › Change time format if available › Restore › Change distance unit › Restore | 01/1A,04, 0C/01 |
| D03 | Inspect Do Not Disturb › Open sleep mode › Change vibration › Restore › Change app order if available › Restore | Keep alerts on |
| D04 | Change brightness one step › Restore › Change screen timeout › Restore › Inspect always-on display › Change card order › Restore | Possibly local |
| H01 | Open health monitoring › Toggle movement reminders › Restore › Open activity goals › Optionally change the goal › Restore | 07/07,01 |
| H02 | Open automatic heart rate › Switch modes if available › Restore › Open heart rate zones | 07/17,13,21 |
| H03 | Inspect TruSleep › Open automatic SpO₂ › Open stress › Open emotional wellbeing › Open sleep breathing | 07/16,24, 20/09, 37 |
| H04 | Only if initially off, enable TruSleep › Restore › If off, enable automatic SpO₂ › Restore › If off, enable automatic stress unless calibration is required › Restore | Keep tracking active |
| H05 | Measure heart rate on the band › Sync after completion › Measure SpO₂ › Sync › Measure stress › Sync | Never record readings |
| S01 | Open steps › Open heart rate › Open sleep › Open SpO₂ › Open stress › Open workout history › Sync from the home screen › Repeat without new data | 07, 17, 28, 2C |
| S02 | Sync the next morning › Check sleep stages › Repeat and check for duplicates | 07/0C,0D, 2C |
| G01 | Start an indoor walk on the band › Pause › Resume › Finish › Save only if desired › Sync on the phone | 17/07,08 |
| G02 | Open outdoor walk preparation somewhere safe › Observe GPS status › Start › Pause › Resume › Finish › Save if desired › Sync | 18/01–03 |
| G03 | Open workout preparation on the phone › Start a walk › Check the band › Pause on the phone › Resume › Finish and sync | 18, 17 |
| L01 | Start the band timer › Stop › Start the stopwatch › Stop › Turn on flashlight › Turn off › Open breathing or relaxation | Local functions |
| L02 | Open device information › View firmware without updating › Inspect Apple Health without changing permissions › Check startup settings | App or iOS |
| R01 | Background the app › Lock the screen and wait two minutes › Unlock › Return to the app › Sync once | Connection continuity |
