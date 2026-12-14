#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/mali.band-panel"
dest="${XDG_CONFIG_HOME:-$HOME/.config}/omarchy/plugins/mali.band-panel"
omarchy plugin validate "$PWD"
mkdir -p "$dest"
exec 9<"$dest"
flock 9

# Quickshell may retain imported QML and JS by URL across reloadPlugins.
# Publish a complete new directory before switching the entry point.
files=(Model.js BandData.qml BandButton.qml BandPanel.qml band.png open.png i18n/*.json)
digest=$(sha256sum manifest.json "${files[@]}" | sha256sum)
revision="panel-${digest%% *}"
previous=$(jq -r '.entryPoints.barWidget // ""' "$dest/manifest.json" 2>/dev/null || true)
if [[ ! -d "$dest/$revision" ]]; then
  staging=$(mktemp -d "$dest/.stage-XXXXXXXX")
  trap 'rm -r -- "$staging"' EXIT
  cp --parents "${files[@]}" "$staging/"
  mv -T "$staging" "$dest/$revision"
  trap - EXIT
fi
jq --arg dir "$revision" '.entryPoints.barWidget = ($dir + "/BandButton.qml")' manifest.json > "$dest/.manifest.tmp"
mv -f "$dest/.manifest.tmp" "$dest/manifest.json"
omarchy plugin validate "$dest"
omarchy-shell shell reloadPlugins

if [[ $previous =~ ^(panel-[0-9a-f]{64})/BandButton\.qml$ && ${BASH_REMATCH[1]} != "$revision" ]]; then
  old="$dest/${BASH_REMATCH[1]}"
  rm -f -- "$old"/{Model.js,BandData.qml,BandButton.qml,BandPanel.qml,band.png,open.png,i18n/{en,tr}.json}
  rmdir --ignore-fail-on-non-empty "$old/i18n" "$old"
fi
