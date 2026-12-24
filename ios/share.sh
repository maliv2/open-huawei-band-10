#!/usr/bin/env bash
# Enable the one-file server on this NetworkManager home connection only.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p target
device=$(ip -4 route show default | awk 'NR==1 {print $5}')
profile=$(nmcli -g GENERAL.CON-UUID device show "$device")
[[ "$profile" =~ ^[a-fA-F0-9-]{36}$ && "$device" =~ ^[a-zA-Z0-9_.-]+$ ]]
umask 077
printf '%s\n%s\n' "$device" "$profile" >target/home-network
unit="$PWD/target/band-route-ipa.service"
cat >"$unit" <<UNIT
[Unit]
Description=Open Band 10 home IPA download
After=network.target network-online.target

[Service]
WorkingDirectory=$PWD
ExecStart=/usr/bin/python3 -I "$PWD/ios/share.py"
Restart=on-failure
RestartSec=10
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=read-only

[Install]
WantedBy=default.target
UNIT
systemctl --user enable "$unit"
systemctl --user daemon-reload
systemctl --user restart band-route-ipa.service
