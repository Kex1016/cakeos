#!/usr/bin/env bash
# Screenshots of every setup step, headless: cage on pixman (no GPU), lavapipe for gpui,
# grim. The app runs with --demo (a pretend machine), so nothing is touched. Run it inside
# appliance/crates/haiiro-gpui/harness/shell.nix.
#
#   harness/shot.sh <binary> <out dir> [scale ...]        default scales: 1 2
#
# Writes <out>/<shot>@<scale>x.png at 1280x800 logical pixels. HAIIRO_FONTS_DIR must point at
# the haiiro fonts unless the binary was built with it. SHOT_ONLY="disk storage" limits the
# shots; SHOT_IDLE_S=5 counts the frames drawn while nothing happens (into idle.txt; must be 0).
#
# A shot is a name and the app's arguments:
set -euo pipefail

shots() {
  cat <<'LIST'
welcome --step welcome
disk --step disk
network --step network
storage --step storage
restore --step restore
attic --step attic
updates --step updates
access --step access
review --step review
confirm --step review --keys Return
install --step install --demo-hold system
install-failed --step install --demo-fail system
done --step done
storage-error --step storage --keys clear-field
LIST
}

if [[ ${1:-} != --inside ]]; then
  bin=$(realpath "${1:?binary}")
  out=$(realpath -m "${2:?output directory}")
  shift 2
  mkdir -p "$out"
  : >"$out/idle.txt"
  for s in ${@:-1 2}; do
    export XDG_RUNTIME_DIR=$(mktemp -d)
    WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
      cage -- "$0" --inside "$bin" "$out" "$s" >"$out/cage@${s}x.log" 2>&1 || true
    rm -rf "$XDG_RUNTIME_DIR"
  done
  exit 0
fi

bin=$2 out=$3 scale=$4
output=$(wlr-randr | awk 'NR==1{print $1}')
wlr-randr --output "$output" --custom-mode "$((1280 * scale))x$((800 * scale))" --scale "$scale"

settle() { # wait for the first frame, then until no frame was drawn for a second
  local log=$1 last=-1 n
  for _ in $(seq 1 150); do grep -q 'commit()' "$log" && break; sleep 0.2; done
  while :; do
    n=$(grep -c 'commit()' "$log" || true)
    [[ $n == "$last" ]] && break
    last=$n
    sleep 1
  done
}

shots | while read -r name args; do
  if [[ -n ${SHOT_ONLY:-} && " $SHOT_ONLY " != *" $name "* ]]; then continue; fi
  keys=
  if [[ $args == *--keys* ]]; then keys=${args#*--keys }; args=${args%% --keys*}; fi
  log="$out/$name@${scale}x.log"
  # shellcheck disable=SC2086
  WAYLAND_DEBUG=1 "$bin" --demo $args 2>"$log" &
  pid=$!
  settle "$log"
  case $keys in
    "") ;;
    clear-field) # empty the access key and try to go on: the step's problems show
      wtype -k Tab; sleep 0.3                     # bucket -> access key
      wtype -M ctrl -k a -m ctrl; sleep 0.2
      wtype -k BackSpace; sleep 0.2
      wtype -k Return; settle "$log" ;;
    *) wtype -k Shift_L; sleep 0.3
       for k in $keys; do wtype -k "$k"; sleep 0.3; done
       settle "$log" ;;
  esac
  grim "$out/$name@${scale}x.png"
  before=$(grep -c 'commit()' "$log" || true)
  sleep "${SHOT_IDLE_S:-0}"
  after=$(grep -c 'commit()' "$log" || true)
  echo "$name@${scale}x idle-frames $((after - before)) over ${SHOT_IDLE_S:-0}s" >>"$out/idle.txt"
  kill "$pid"
  wait "$pid" 2>/dev/null || true
  [[ ${SHOT_KEEP_LOGS:-0} == 1 ]] || rm -f "$log"
done
