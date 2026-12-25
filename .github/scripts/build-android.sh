#!/usr/bin/env bash
set -euo pipefail

version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["package"]["version"])')
android_version=$(python3 -c '
import re
from pathlib import Path
text = Path("android/app/build.gradle.kts").read_text()
m = re.search(r"versionName\s*=\s*\"([^\"]+)\"", text)
if not m:
    raise SystemExit("versionName not found in android/app/build.gradle.kts")
print(m.group(1))
')

if [[ "$android_version" != "$version" ]]; then
  echo "Version mismatch: Cargo.toml=$version vs Android=$android_version" >&2
  exit 1
fi

(
  cd android
  ./gradlew --no-daemon testDebugUnitTest assembleDebug
)

mkdir -p dist
apk="OpenBand10-v$version.apk"
cp "android/app/build/outputs/apk/debug/app-debug.apk" "dist/$apk"

python3 - "dist/$apk" <<'PY'
import sys
import zipfile

path = sys.argv[1]
with zipfile.ZipFile(path) as zf:
    if zf.testzip() is not None:
        raise SystemExit("Corrupt APK archive")
    names = set(zf.namelist())
    from pathlib import Path
    expected_locales = [f"assets/locales/{p.name}" for p in sorted(Path("locales").glob("*.json"))]
    if not expected_locales:
        raise SystemExit("No locale JSON files found in locales/")
    for required in ("AndroidManifest.xml", "classes.dex", "resources.arsc", *expected_locales):
        if required not in names:
            raise SystemExit(f"Missing {required} in APK")
    has_v1 = any(n.startswith("META-INF/") and (n.endswith(".RSA") or n.endswith(".DSA") or n.endswith(".EC") or n.endswith(".SF")) for n in names)
raw = open(path, "rb").read()
has_v2 = b"APK Sig Block 42" in raw
if not (has_v1 or has_v2):
    raise SystemExit("APK is not signed")
PY

(
  cd dist
  sha256sum "$apk" > SHA256SUMS
  sha256sum -c SHA256SUMS
)
