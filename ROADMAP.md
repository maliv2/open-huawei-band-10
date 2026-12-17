# Open Huawei Band 10 roadmap

**English** · [Türkçe](ROADMAP.tr.md) · [Current features](README.md)

Linux and iPhone already support direct Bluetooth connections, local history and optional Wi-Fi sync. The priorities below describe planned work toward v1.0. They carry no release dates.

## Linux and iPhone

- Bring coastal tides and the remaining [weather details](docs/weather-protocol.md) to Linux. Compare forecasts on the same band across both platforms.
- Test outdoor GPS, reconnects, background sync, notifications and music on physical devices. Check locked and unlocked iPhones separately.
- Improve recovery after interrupted sync. Repeated transfers should preserve distinct readings without duplicates. Define how edits, deletions and conflicts travel between devices.
- Extend remote controls and make permissions explicit. Verify that each request runs once and that revoking access blocks further commands.

## Longer term

- Share protocol and archive logic through a Rust core while keeping native interfaces.
- Explore Android, Windows and macOS clients with offline history and independent setup.
- Evaluate optional end-to-end encrypted internet sync. Keep pairing, local history and direct sync usable offline.
- Test additional band models before claiming support. Document the firmware and features verified on each model.

## Release checks

Test fresh installs, upgrades, backup restoration and package integrity. Review privacy, translations and licensing, and record which checks ran on hardware. See [Security](SECURITY.md) for reporting and data handling.
