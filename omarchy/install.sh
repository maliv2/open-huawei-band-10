#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
plugin=mali.huawei-band
panel=mali.band-panel
src="omarchy/$plugin"
plugins="${XDG_CONFIG_HOME:-$HOME/.config}/omarchy/plugins"
cargo build --release --locked
omarchy plugin validate "$PWD/$src"
install -Dm755 target/release/huawei-band-linux "$HOME/.local/bin/huawei-band-linux"
for id in "$plugin" "$panel"; do
  dest="$plugins/$id"
  install -d "$dest/i18n"
  install -m644 "$src"/i18n/*.json "$dest/i18n/"
  install -m644 "$src"/{Model.js,BandData.qml} "$dest/"
  if [[ $id == "$plugin" ]]; then
    install -m644 "$src"/{BarWidget.qml,manifest.json} "$dest/"
  else
    install -m644 "$src"/{BandButton.qml,BandPanel.qml,band.png,open.png} "$dest/"
    install -m644 "$src/panel.json" "$dest/manifest.json"
  fi
  omarchy plugin validate "$dest"
done
omarchy-shell shell reloadPlugins
for attempt in {1..20}; do
  if omarchy plugin list | awk -v id="$panel" '$1 == id { found = 1 } END { exit !found }'; then break; fi
  sleep 0.25
done
layout="${XDG_CONFIG_HOME:-$HOME/.config}/omarchy/shell.json"
has_widget() { jq -e --arg id "$1" 'any(.bar.layout[][]; .id == $id)' "$layout" >/dev/null; }
placement=(--section centerEnd)
if has_widget omarchy.weather; then placement=(--after omarchy.weather); fi
if has_widget "$plugin"; then
  omarchy bar move "$plugin" "${placement[@]}"
else
  omarchy bar put "$plugin" "${placement[@]}"
fi
if has_widget kobo.freebuds; then
  omarchy bar put "$panel" --after kobo.freebuds
else
  omarchy bar put "$panel" --section right
fi
