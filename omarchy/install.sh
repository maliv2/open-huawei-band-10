#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
panel=mali.band-panel
src="omarchy/$panel"
plugins="${XDG_CONFIG_HOME:-$HOME/.config}/omarchy/plugins"
cargo build --release --locked
omarchy plugin validate "$PWD/$src"
install -Dm755 target/release/huawei-band-linux "$HOME/.local/bin/huawei-band-linux"
dest="$plugins/$panel"
install -d "$dest/i18n"
install -m644 "$src"/i18n/*.json "$dest/i18n/"
install -m644 "$src"/{Model.js,BandData.qml,BandButton.qml,BandPanel.qml,band.png,open.png,manifest.json} "$dest/"
omarchy plugin validate "$dest"
omarchy-shell shell reloadPlugins
for attempt in {1..20}; do
  if omarchy plugin list | awk -v id="$panel" '$1 == id { found = 1 } END { exit !found }'; then break; fi
  sleep 0.25
done
layout="${XDG_CONFIG_HOME:-$HOME/.config}/omarchy/shell.json"
has_widget() { jq -e --arg id "$1" 'any(.bar.layout[][]; .id == $id)' "$layout" >/dev/null; }
if has_widget kobo.freebuds; then
  omarchy bar put "$panel" --after kobo.freebuds
else
  omarchy bar put "$panel" --section right
fi
