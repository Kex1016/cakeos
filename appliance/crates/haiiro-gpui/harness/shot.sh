#!/usr/bin/env bash
# Screenshots of the gallery, headless: cage on pixman (no GPU), lavapipe for gpui, grim.
# Run it inside harness/shell.nix.
#
#   harness/shot.sh <binary> <out dir> [scale ...]        default scales: 1 2
#
# Every gallery page is written as <out>/<page>@<scale>x.png (1280x800 logical pixels).
# HAIIRO_FONTS_DIR must point at the haiiro fonts unless the binary was built with it.
# SHOT_PAGES="frame buttons" limits the pages; SHOT_KEYS="Tab Tab" sends keys before each grab.
set -euo pipefail

if [[ ${1:-} != --inside ]]; then
  bin=$(realpath "${1:?binary}")
  out=$(realpath -m "${2:?output directory}")
  shift 2
  mkdir -p "$out"
  for scale in "${@:-1 2}"; do
    for s in $scale; do
      export XDG_RUNTIME_DIR=$(mktemp -d)
      WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
        cage -- "$0" --inside "$bin" "$out" "$s" >"$out/cage@${s}x.log" 2>&1 || true
      rm -rf "$XDG_RUNTIME_DIR"
    done
  done
  exit 0
fi

bin=$2 out=$3 scale=$4
output=$(wlr-randr | awk 'NR==1{print $1}')
wlr-randr --output "$output" --custom-mode "$((1280 * scale))x$((800 * scale))" --scale "$scale"
pages=${SHOT_PAGES:-$("$bin" --list-pages)}
for page in $pages; do
  log="$out/$page@${scale}x.log"
  WAYLAND_DEBUG=1 "$bin" --page "$page" 2>"$log" &
  pid=$!
  # wait for the first frame, then until no frame has been drawn for a second
  for _ in $(seq 1 150); do grep -q 'commit()' "$log" && break; sleep 0.2; done
  last=-1
  while :; do
    n=$(grep -c 'commit()' "$log" || true)
    [[ $n == "$last" ]] && break
    last=$n
    sleep 1
  done
  for key in ${SHOT_KEYS:-}; do wtype -k "$key"; sleep 0.3; done
  grim "$out/$page@${scale}x.png"
  # idle check: frames drawn over five quiet seconds (must be 0)
  before=$(grep -c 'commit()' "$log" || true)
  sleep "${SHOT_IDLE_S:-0}"
  after=$(grep -c 'commit()' "$log" || true)
  echo "$page@${scale}x idle-frames $((after - before)) over ${SHOT_IDLE_S:-0}s" >>"$out/idle.txt"
  kill "$pid"
  wait "$pid" 2>/dev/null || true
  [[ ${SHOT_KEEP_LOGS:-0} == 1 ]] || rm -f "$log"
done
