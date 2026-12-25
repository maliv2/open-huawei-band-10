#!/usr/bin/env bash
# Requires Swift, a Darwin Swift SDK with its own Mach-O linker and Python 3.
set -euo pipefail
cd "$(dirname "$0")/.."
sdk="${DARWIN_SDK:-$HOME/.config/swiftpm/swift-sdks/darwin.artifactbundle}"
dev="$sdk/Developer"
tool="$dev/Toolchains/XcodeDefault.xctoolchain/usr/lib"
root="$sdk/$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["targetTriples"]["arm64-apple-ios"]["sdkRootPath"])' "$sdk/swift-sdk.json")"
version="$(basename "$root" .sdk)"
version="${version#iPhoneOS}"
product=OpenBand10
app="target/ios/Payload/$product.app"
mkdir -p "$app"
swiftc -swift-version 5 -Xfrontend -enable-cross-import-overlays \
    -target arm64-apple-ios16.0 -sdk "$root" -resource-dir "$tool/swift" \
    -use-ld="$sdk/toolset/bin/ld64.lld" \
    -Xlinker -platform_version -Xlinker ios -Xlinker 16.0 -Xlinker "$version" \
    "$tool"/clang/*/lib/darwin/libclang_rt.ios.a -O ios/Sources/*/*.swift -o "$app/$product"
python3 - "$app" <<'PY'
from pathlib import Path
import plistlib, re, sys, tomllib, zipfile

app = Path(sys.argv[1])
version = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
project = Path("ios/BandRoute.xcodeproj/project.pbxproj").read_text()
builds = re.findall(r"CURRENT_PROJECT_VERSION = (\d+);", project)
if len(set(builds)) != 1 or set(re.findall(r"MARKETING_VERSION = ([^;]+);", project)) != {version}:
    raise RuntimeError("Inconsistent Xcode and Cargo versions")
info = plistlib.loads(Path("ios/Info.plist").read_bytes())
info.update(CFBundleIdentifier="com.mali.openhuaweiband10",
            CFBundleExecutable=app.stem,
            CFBundleVersion=builds[0], CFBundleShortVersionString=version,
            MinimumOSVersion="16.0", UIDeviceFamily=[1],
            CFBundleSupportedPlatforms=["iPhoneOS"], LSRequiresIPhoneOS=True)
info["CFBundleIcons"] = {"CFBundlePrimaryIcon":{"CFBundleIconFiles":["AppIcon60x60"]}}
assets = Path("ios/Assets.xcassets")
resources = [assets/"BandDevice.imageset/BandDevice.png", *sorted((assets/"AppIcon.appiconset").glob("AppIcon60x60@*.png"))]
for path in resources:
    (app/path.name).write_bytes(path.read_bytes())
locales_dst = app / "locales"
locales_dst.mkdir(parents=True, exist_ok=True)
locale_files = sorted(Path("locales").glob("*.json"))
for path in locale_files:
    (locales_dst / path.name).write_bytes(path.read_bytes())
(app / "Info.plist").write_bytes(plistlib.dumps(info, fmt=plistlib.FMT_BINARY))
destination = Path(f"target/OpenBand10-v{version}-unsigned.ipa")
temporary = destination.with_suffix(".ipa.part")
with zipfile.ZipFile(temporary, "w", zipfile.ZIP_DEFLATED) as ipa:
    for name in (info["CFBundleExecutable"], "Info.plist", *(path.name for path in resources)):
        ipa.write(app / name, (app / name).relative_to("target/ios"))
    for path in locale_files:
        rel = (locales_dst / path.name).relative_to("target/ios")
        ipa.write(locales_dst / path.name, rel)
with zipfile.ZipFile(temporary) as ipa:
    if ipa.testzip() is not None:
        raise RuntimeError("Invalid IPA")
temporary.replace(destination)
PY
