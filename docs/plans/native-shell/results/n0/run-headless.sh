#!/usr/bin/env bash
# Builds what the headless bench needs and runs it: ./run-headless.sh <hecate checkout> [bench env...]
# e.g. OUT=/tmp/n0-out ./run-headless.sh ~/hecate
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
SRC=$(realpath "${1:?usage: run-headless.sh <hecate checkout>}")
build() { nix build "$@" --no-link --print-out-paths; }
HECATE=$(build "$SRC#hecate" | head -1)/bin/hecate
SHELL_BIN=$(build "$SRC#hecate-shell" | head -1)/bin
MESA=$(build nixpkgs#mesa | head -1)
VKL=$(build nixpkgs#vulkan-loader | head -1)
WTYPE=$(build nixpkgs#wtype | head -1)/bin/wtype

export HECATE SHELL_BIN MESA VKL WTYPE
export PATH="$(build nixpkgs#procps | head -1)/bin:$PATH"
exec "$HERE/bench.sh" headless
