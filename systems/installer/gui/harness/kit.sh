#!/usr/bin/env bash
# Copies the haiiro-iced kit from a hecate checkout (default ../../../../hecate, or $1) into
# kit/haiiro-iced, where Cargo.toml looks for it. gui.nix does the same from the hecate input.
set -euo pipefail
gui=$(dirname "$(realpath "$0")")/..
src=$(realpath "${1:-$gui/../../../../hecate}")/crates/haiiro-iced
rm -rf "$gui/kit/haiiro-iced"
mkdir -p "$gui/kit"
cp -r "$src" "$gui/kit/haiiro-iced"
chmod -R u+w "$gui/kit/haiiro-iced"
echo "kit copied from $src"
