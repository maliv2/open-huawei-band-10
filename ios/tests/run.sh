#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
python3 - <<'PLIST'
import plistlib
with open("Info.plist", "rb") as source:
    info = plistlib.load(source)
for key in ("NSLocationWhenInUseUsageDescription", "NSLocationAlwaysAndWhenInUseUsageDescription"):
    assert info.get(key, "").strip(), f"Missing {key}"
assert {"location", "bluetooth-central"} <= set(info["UIBackgroundModes"])
PLIST
out=../target/ios-protocol-tests
mkdir -p "$out/Sources"
cp Sources/App/Localization.swift Sources/Protocol/Companion.swift Sources/Protocol/WatchPackage.swift Sources/Protocol/GalleryPhoto.swift Sources/Bluetooth/Sync.swift tests/SimulatedBand.swift Sources/Health/Health.swift Sources/Bluetooth/BandWire.swift Sources/Protocol/Packets.swift Sources/Bluetooth/HiChain.swift tests/main.swift "$out/Sources/"
cd "$out"
python3 - <<'PY'
import zipfile,io
for name,screen in [("valid","HWHD07"),("other","HWHD08")]:
    inner=io.BytesIO()
    with zipfile.ZipFile(inner,"w") as file:
        file.writestr("watchface.bin",bytes(range(64)))
    with zipfile.ZipFile(name+".hwt","w") as file:
        file.writestr("description.xml",f"<HwTheme><title>Test</title><screen><![CDATA[{screen}]]></screen></HwTheme>")
        file.writestr("com.huawei.watchface",inner.getvalue())
PY
if [[ $(uname) == Darwin ]]; then
    swiftc Sources/*.swift -o ProtocolTest
    ./ProtocolTest
else
    cat >Package.swift <<'SWIFT'
// swift-tools-version: 6.0
import PackageDescription
let package = Package(name: "ProtocolTest", dependencies: [
    .package(url: "https://github.com/apple/swift-crypto.git", exact: "3.12.3")
], targets: [
    .executableTarget(name: "ProtocolTest", dependencies: [
        .product(name: "_CryptoExtras", package: "swift-crypto"),
        .product(name: "Crypto", package: "swift-crypto")
    ], path: "Sources")
])
SWIFT
    cp ../../ios/tests/Package.resolved .
    swift run --force-resolved-versions -j 4
fi
