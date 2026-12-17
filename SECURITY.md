# Security

## Reporting a problem

If GitHub offers **Report a vulnerability** on the [Security page](https://github.com/maliv2/open-huawei-band-10/security), use it for a private report. Otherwise open an issue requesting a private contact channel without disclosing details. Include the affected version, platform, expected behavior and a reproduction using synthetic data in the private report.

Keep real health records, locations, identifiers, packet captures, pairing codes, credentials and unredacted screenshots out of issues, builds and logs. If a Wi-Fi pairing secret is exposed, forget that pairing on both devices before generating a new one.

## Data and trust boundaries

- Linux stores health and route data in local SQLite files. Protect the account and disk. The system keyring holds secrets. Portable Linux backups use SQLCipher. JSON and CSV exports on Linux contain plaintext.
- On iPhone, enable password protection before sharing health exports. The 128 MiB transfer limit applies to both plaintext and password-protected files. The app cannot recover a forgotten password.
- Use a trusted LAN for pairing. An unused QR invitation expires after three minutes. A saved pairing allows future sessions until revoked. The optional local HTTP IPA service is separate from the authenticated, encrypted sync protocol.
- Treat custom find-computer commands as trusted shell code. Web addresses are passed directly to the desktop URL opener. Keep credentials out of commands.
- Use the intended commit's verified CI run. Check the SHA-256 manifest separately for each artifact. An unsigned IPA requires your own signing process. Checksums detect corruption and do not establish publisher identity.

## Repository checks

CI scans commit history for credentials, checks the tracked file list and audits Cargo.lock against RustSec. Vulnerability findings fail the build. Maintenance warnings remain visible for review. Swift test dependencies are pinned in ios/tests/Package.resolved. The iPhone app uses Apple frameworks. CI uses synthetic records, simulated Bluetooth responses and loopback networking.
