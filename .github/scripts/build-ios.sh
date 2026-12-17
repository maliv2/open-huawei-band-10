#!/usr/bin/env bash
set -euo pipefail
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
xcodebuild -project ios/BandRoute.xcodeproj -target BandRoute -configuration Release \
  -sdk iphoneos ARCHS=arm64 CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO \
  CONFIGURATION_BUILD_DIR="$stage/Payload" OBJROOT="$stage/obj" SYMROOT="$stage/build" build
app="$stage/Payload/OpenBand10.app"
plutil -lint "$app/Info.plist"
lipo "$app/OpenBand10" -verify_arch arm64
if codesign -dv "$app" 2>/dev/null; then
  echo "Expected an unsigned app" >&2
  exit 1
fi
version=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Info.plist")
mkdir -p dist
ipa="OpenBand10-v$version-unsigned.ipa"
root="$PWD"
(cd "$stage" && zip -q -r "$root/dist/$ipa" Payload/OpenBand10.app)
python3 .github/scripts/verify-ios.py "dist/$ipa"
(cd dist && shasum -a 256 "$ipa" > SHA256SUMS && shasum -a 256 -c SHA256SUMS)
