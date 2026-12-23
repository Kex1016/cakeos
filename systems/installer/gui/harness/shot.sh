#!/usr/bin/env bash
# Screenshots of every installer step, headless: cage on pixman (no GPU), lavapipe for wgpu,
# grim. Run inside the kit's harness shell (kit/haiiro-iced/harness/shell.nix), after
# `cargo build`.
#
#   harness/shot.sh <binary> <out dir> [scale ...]        default scales: 1 2
#
# Each step is written as <out>/<step>@<scale>x.png at 1280x800 logical pixels, against
# harness/fake-backend.sh, with the blobs still (CAKEOS_REDUCED_MOTION=1) so a frame can settle.
# SHOT_STEPS="disk review" limits the steps, SHOT_SIZE=1024x768 changes the size,
# SHOT_KEYS="Tab Down" sends keys before each grab, SHOT_WAIT_S=4 waits before the grab
# (the install), SHOT_NAME names the file instead of the step, SHOT_LIVE=1 keeps the blobs moving.
set -euo pipefail
here=$(dirname "$(realpath "$0")")

if [[ ${1:-} != --inside ]]; then
  bin=$(realpath "${1:?binary}")
  out=$(realpath -m "${2:?output directory}")
  shift 2
  mkdir -p "$out"
  for scale in ${@:-1 2}; do
    export XDG_RUNTIME_DIR=$(mktemp -d)
    WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
      cage -- "$0" --inside "$bin" "$out" "$scale" >"$out/cage@${scale}x.log" 2>&1 || true
    rm -rf "$XDG_RUNTIME_DIR"
  done
  exit 0
fi

bin=$2 out=$3 scale=$4
size=${SHOT_SIZE:-1280x800}
w=${size%x*} h=${size#*x}
output=$(wlr-randr | awk 'NR==1{print $1}')
wlr-randr --output "$output" --custom-mode "$((w * scale))x$((h * scale))" --scale "$scale"
export CAKEOS_INSTALLER_BACKEND=$here/fake-backend.sh
# wgpu on lavapipe, as on real hardware; left to itself the installer draws in software here.
export ICED_BACKEND=${ICED_BACKEND:-wgpu}
[[ ${SHOT_LIVE:-0} == 1 ]] || export CAKEOS_REDUCED_MOTION=1
steps=${SHOT_STEPS:-$("$bin" --list-steps)}
for step in $steps; do
  name=${SHOT_NAME:-$step}
  log="$out/$name@${scale}x.log"
  run=$(mktemp -d)
  CAKEOS_INSTALLER_RUN=$run WAYLAND_DEBUG=1 "$bin" --step "$step" 2>"$log" &
  pid=$!
  for _ in $(seq 1 150); do grep -q 'wl_surface#[0-9]*.commit()' "$log" && break; sleep 0.2; done
  sleep 2
  for key in ${SHOT_KEYS:-}; do wtype -k "$key"; sleep 0.3; done
  sleep "${SHOT_WAIT_S:-1}"
  grim "$out/$name@${scale}x.png"
  kill "$pid"
  wait "$pid" 2>/dev/null || true
  rm -rf "$run"
  [[ ${SHOT_KEEP_LOGS:-0} == 1 ]] || rm -f "$log"
done
