#!/usr/bin/env bash
# Screenshots of the dashboard's demo, headless: cage on pixman (no GPU), lavapipe for gpui,
# grim. Run it inside haiiro-gpui's harness/shell.nix.
#
#   harness/shot.sh <binary> <out dir> [scale]          default scale: 1
#
# Each line of SHOTS (or harness/shots.txt) is "<name> <dash arguments…>"; every one is written
# as <out>/<name>@<scale>x.png at 1280x800 logical pixels, after the app has drawn nothing for a
# second. SHOT_IDLE_S=5 also counts the frames drawn over five quiet seconds into idle.txt
# (must be 0). HAIIRO_FONTS_DIR must point at the haiiro fonts unless the binary has them.
set -euo pipefail
here=$(dirname "$(realpath "$0")")

if [[ ${1:-} != --inside ]]; then
  bin=$(realpath "${1:?binary}")
  out=$(realpath -m "${2:?output directory}")
  scale=${3:-1}
  mkdir -p "$out"
  export XDG_RUNTIME_DIR=$(mktemp -d)
  WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
    cage -- "$0" --inside "$bin" "$out" "$scale" >"$out/cage@${scale}x.log" 2>&1 || true
  rm -rf "$XDG_RUNTIME_DIR"
  exit 0
fi

bin=$2 out=$3 scale=$4
output=$(wlr-randr | awk 'NR==1{print $1}')
wlr-randr --output "$output" --custom-mode "$((1280 * scale))x$((800 * scale))" --scale "$scale"
export CAKEOS_ATTIC_DASH_FAST=1
while read -r name args; do
  [[ -z $name || $name == \#* ]] && continue
  [[ -n ${SHOT_ONLY:-} && " $SHOT_ONLY " != *" $name "* ]] && continue
  log="$out/$name@${scale}x.log"
  # shellcheck disable=SC2086
  WAYLAND_DEBUG=1 "$bin" --demo $args 2>"$log" &
  pid=$!
  for _ in $(seq 1 150); do grep -q 'commit()' "$log" && break; sleep 0.2; done
  last=-1
  while :; do
    n=$(grep -c 'commit()' "$log" || true)
    [[ $n == "$last" ]] && break
    last=$n
    sleep 1.2
  done
  for key in ${SHOT_KEYS:-}; do wtype -k "$key"; sleep 0.3; done
  grim "$out/$name@${scale}x.png"
  before=$(grep -c 'commit()' "$log" || true)
  sleep "${SHOT_IDLE_S:-0}"
  after=$(grep -c 'commit()' "$log" || true)
  echo "$name@${scale}x idle-frames $((after - before)) over ${SHOT_IDLE_S:-0}s" >>"$out/idle.txt"
  kill "$pid"
  wait "$pid" 2>/dev/null || true
  [[ ${SHOT_KEEP_LOGS:-0} == 1 ]] || rm -f "$log"
done < <(if [[ -n ${SHOTS:-} ]]; then printf '%s\n' "$SHOTS"; else cat "$here/shots.txt"; fi)
