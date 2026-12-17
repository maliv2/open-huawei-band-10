"""Verify the actual IPA, including version parity with the Linux cross-build."""
import plistlib
import re
import sys
import zipfile
from pathlib import Path

ipa = Path(sys.argv[1])
product = "OpenBand10"
prefix = f"Payload/{product}.app/"
with zipfile.ZipFile(ipa) as archive:
    names = archive.namelist()
    if archive.testzip() or len(names) != len(set(names)) or any(
        not name.startswith(prefix) or ".." in name.split("/") or "_CodeSignature" in name
        or name.endswith((".mobileprovision", ".p12", ".pem", ".key")) for name in names
    ):
        raise SystemExit("Unexpected IPA contents")
    info = plistlib.loads(archive.read(prefix + "Info.plist"))
    version = info["CFBundleVersion"]
    expected = re.search(r'CFBundleVersion="(\d+)"', Path("ios/build-linux.sh").read_text())[1]
    if not (
        version == expected and ipa.name == f"BandRoute-Beta{version}-unsigned.ipa"
        and info["CFBundleIdentifier"] == "com.mali.openhuaweiband10"
        and info["MinimumOSVersion"] == "16.0" and info["CFBundleExecutable"] == product
        and info["CFBundleSupportedPlatforms"] == ["iPhoneOS"]
        and archive.getinfo(prefix + product).file_size > 0
        and info["CFBundleIcons"]["CFBundlePrimaryIcon"]["CFBundleIconFiles"]
        and any(name.startswith(prefix + "AppIcon") and name.endswith(".png") for name in names)
        and (prefix + "Assets.car" in names or prefix + "BandDevice.png" in names)
    ):
        raise SystemExit("Missing resources or inconsistent iPhone build metadata")
print(f"Validated {ipa.name}")
