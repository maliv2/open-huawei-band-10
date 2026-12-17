#!/usr/bin/env bash
set -euo pipefail
(cd dist && sha256sum -c SHA256SUMS)
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
tar -xzf dist/*.tar.gz -C "$stage" --strip-components=1
dpkg-deb -x dist/*.deb "$stage/deb"
test "$(dpkg-deb -f dist/*.deb Architecture)" = amd64
test "$(dpkg-deb -f dist/*.deb Package)" = huawei-band-linux
test "$(dpkg-deb -f dist/*.deb Version)" = "$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')"
for bin in "$stage/huawei-band-linux" "$stage/deb/usr/bin/huawei-band-linux"; do
  test -x "$bin"
  cmp target/release/huawei-band-linux "$bin"
done
for file in NOTICE LICENSE README.md README.tr.md; do
  cmp "$file" "$stage/$file"
  cmp "$file" "$stage/deb/usr/share/doc/huawei-band-linux/$file"
done
desktop-file-validate "$stage"/*.desktop "$stage/deb/usr/share/applications/"*.desktop
