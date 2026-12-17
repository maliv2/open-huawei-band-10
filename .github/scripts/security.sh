#!/usr/bin/env bash
set -euo pipefail

tools=$(mktemp -d)
trap 'rm -rf "$tools"' EXIT
install_tool() {
  local name=$1 url=$2 sha=$3
  curl --proto '=https' --proto-redir '=https' -fsSL --retry 3 "$url" -o "$tools/$name.tgz"
  echo "$sha  $tools/$name.tgz" | sha256sum -c -
  tar -xzOf "$tools/$name.tgz" --wildcards "*$name" > "$tools/$name"
  chmod 755 "$tools/$name"
}
install_tool gitleaks https://github.com/gitleaks/gitleaks/releases/download/v8.30.1/gitleaks_8.30.1_linux_x64.tar.gz \
  551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb
install_tool actionlint https://github.com/rhysd/actionlint/releases/download/v1.7.12/actionlint_1.7.12_linux_amd64.tar.gz \
  8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8
install_tool cargo-audit https://github.com/rustsec/rustsec/releases/download/cargo-audit/v0.23.0/cargo-audit-x86_64-unknown-linux-gnu-v0.23.0.tgz \
  b77993532b253fcbf550996d7716465ec3d734d4e74e7f87bfb65a19add0fb59

"$tools/actionlint"
"$tools/gitleaks" git --redact=100 --log-opts=HEAD .
"$tools/cargo-audit" audit
