#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
plugin=mali.huawei-band
dest="${XDG_CONFIG_HOME:-$HOME/.config}/omarchy/plugins/$plugin"
cargo build --release --locked
omarchy plugin validate "$PWD/omarchy/$plugin"
install -Dm755 target/release/huawei-band-linux "$HOME/.local/bin/huawei-band-linux"
install -d "$dest/i18n"
install -m644 omarchy/"$plugin"/i18n/*.json "$dest/i18n/"
install -m644 omarchy/"$plugin"/{Model.js,BarWidget.qml} "$dest/"
install -m644 omarchy/"$plugin"/manifest.json "$dest/"
omarchy plugin validate "$dest"
# The shell discovers a newly installed manifest asynchronously.
omarchy-shell shell reloadPlugins
for attempt in {1..20}; do
  if omarchy plugin list | awk -v id="$plugin" '$1 == id { found = 1 } END { exit !found }'; then break; fi
  sleep 0.25
done
omarchy bar put "$plugin" --section centerBegin --index 0
