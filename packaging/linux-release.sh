#!/usr/bin/env bash
set -euo pipefail
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')
if ! grep -Fxq "pkgver=$version" packaging/PKGBUILD; then
    echo "PKGBUILD must match Cargo.toml version $version" >&2
    exit 1
fi
if [[ ${GITHUB_REF_TYPE:-} == tag && ${GITHUB_REF_NAME:-} != "v$version" ]]; then
    echo "Release tag must match Cargo.toml version v$version" >&2
    exit 1
fi
name=huawei-band-linux
base="$name-v$version-linux-x86_64"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p dist "$stage/$base" "$stage/pkg/DEBIAN"
install -m755 "target/release/$name" "$stage/$base/"
install -m644 README*.md LICENSE NOTICE packaging/*.desktop "$stage/$base/"
tar -C "$stage" -czf "dist/$base.tar.gz" "$base"
install -Dm755 "$stage/$base/$name" "$stage/pkg/usr/bin/$name"
install -Dm644 packaging/*.desktop -t "$stage/pkg/usr/share/applications/"
install -Dm644 README*.md LICENSE NOTICE -t "$stage/pkg/usr/share/doc/$name/"
cat >"$stage/pkg/DEBIAN/control" <<CONTROL
Package: $name
Version: $version
Architecture: amd64
Maintainer: maliv2 <259173856+maliv2@users.noreply.github.com>
Depends: bluez, libsecret-tools, libgtk-4-1 (>= 4.10), libadwaita-1-0 (>= 1.5), libdbus-1-3, libssl3t64, libc6 (>= 2.39), libgcc-s1
Recommends: curl, gnome-keyring, iproute2, qrencode
Description: Linux desktop companion for Huawei Band 10
CONTROL
dpkg-deb --root-owner-group --build "$stage/pkg" "dist/${name}_${version}_amd64.deb"
dpkg-deb --info "dist/${name}_${version}_amd64.deb"
cd dist
sha256sum "$base.tar.gz" "${name}_${version}_amd64.deb" > SHA256SUMS
