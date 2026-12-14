#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --locked
install -Dm755 target/release/huawei-band-linux "$HOME/.local/bin/huawei-band-linux"
exec "$HOME/.local/bin/huawei-band-linux"
