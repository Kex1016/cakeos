#!/usr/bin/env bash
# N0 bench: how today's QML shell (Quickshell + end4-pC) starts, idles and answers the launcher.
#
#   bench.sh headless   own hecate (--backend headless) + the shell, software Vulkan (lavapipe)
#   bench.sh live       the running hecate session (stops the hecate-shell unit, restores it after)
#
# Env (all optional in live mode):
#   OUT=<dir>          where the logs go (default ./out-<mode>-<date>)
#   COLD_RUNS=3 WARM_RUNS=3   cold = page cache dropped (+ Mesa/Qt shader caches deleted in headless)
#   IDLE_S=30          idle window per run
#   OPENS=5            launcher open/close cycles per run
#   TYPE_TEXT="..."    what to type into the launcher (letters, digits, spaces)
#   KEY_DELAY_MS=80    time between keys
#   HOUR=1             one long run instead: startup, launcher, 60 min idle, launcher again
#                      (headless: idle lock, screen off and suspend are turned off; NO_IDLE_LOCK=0 keeps them)
#   HOUR_S=3600        its idle length
# Headless needs HECATE=<bin/hecate>, SHELL_BIN=<hecate-shell bin dir>, WTYPE, plus MESA and VKL
# (mesa and vulkan-loader store paths) for the lavapipe ICD; run-headless.sh builds all of them.
# Needs: python3, wtype, coreutils. Writes per run <name>.log (WAYLAND_DEBUG,
# filtered to surface, layer and key lines), <name>.marks, <name>.csv (process samples).
set -u
MODE=${1:?usage: bench.sh headless|live}
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(realpath -m "${OUT:-./out-$MODE-$(date +%Y%m%d-%H%M)}")
COLD_RUNS=${COLD_RUNS:-3}; WARM_RUNS=${WARM_RUNS:-3}
IDLE_S=${IDLE_S:-30}; OPENS=${OPENS:-5}; KEY_DELAY_MS=${KEY_DELAY_MS:-80}
TYPE_TEXT=${TYPE_TEXT:-sample app 07}
HOUR=${HOUR:-0}; HOUR_S=${HOUR_S:-3600}
WTYPE=${WTYPE:-wtype}
mkdir -p "$OUT"
exec > >(tee -a "$OUT/bench.out") 2>&1
echo "== bench $MODE start $(date -Is) on $(uname -n), $(nproc) cpus, $(awk '/MemTotal/{print int($2/1024)}' /proc/meminfo) MiB"
grep -m1 'model name' /proc/cpuinfo || true

cleanup() {
  [[ -n ${QPID:-} ]] && kill "$QPID" 2>/dev/null
  [[ -n ${HPID:-} ]] && kill "$HPID" 2>/dev/null
  if [[ $MODE == live && ${UNIT_WAS_ACTIVE:-0} == 1 ]]; then systemctl --user start hecate-shell; fi
  [[ -n ${TMPRUN:-} ]] && rm -rf "$TMPRUN"
}
trap cleanup EXIT

# ---- environment ---------------------------------------------------------------------------
if [[ $MODE == headless ]]; then
  : "${HECATE:?}" "${SHELL_BIN:?}" "${MESA:?}" "${VKL:?}"
  TMPRUN=$(mktemp -d /tmp/n0-run.XXXX); chmod 700 "$TMPRUN"   # short path: the IPC socket needs it
  export HOME="$TMPRUN/home"
  mkdir -p "$HOME/.local/state/quickshell/user" "$HOME/.config" "$HOME/.cache"
  echo done > "$HOME/.local/state/quickshell/user/first_run.txt"   # no welcome window over the bar
  # The shell locks the session after 300 s without input, turns the screen off at 600 s and
  # suspends at 3 h (HecateIdle.qml). A long run needs the desktop to stay a desktop.
  if [[ ${NO_IDLE_LOCK:-$HOUR} == 1 ]]; then
    mkdir -p "$HOME/.config/illogical-impulse"
    echo '{"hyprland":{"idle":{"lock":0,"screenOff":0,"suspend":0}}}' > "$HOME/.config/illogical-impulse/config.json"
  fi
  export XDG_RUNTIME_DIR="$TMPRUN/run" XDG_CONFIG_HOME="$HOME/.config" XDG_STATE_HOME="$HOME/.local/state" XDG_CACHE_HOME="$HOME/.cache"
  mkdir -m 700 "$XDG_RUNTIME_DIR"
  unset WAYLAND_DISPLAY DISPLAY
  # 100 synthetic apps so the launcher has something to filter (a real machine has its own).
  APPS="$TMPRUN/share/applications"; mkdir -p "$APPS"
  for i in $(seq -w 1 100); do
    printf '[Desktop Entry]\nType=Application\nName=Sample App %s\nExec=true\nIcon=application-x-executable\nKeywords=sample;demo;test;\nCategories=Utility;\n' "$i" > "$APPS/sample-app-$i.desktop"
  done
  export XDG_DATA_DIRS="$TMPRUN/share:${XDG_DATA_DIRS:-/usr/share}"
  # Qt Quick over the lavapipe Vulkan driver: headless hecate has no dmabuf, so Qt's GL path
  # ("EGL not available") would not start.
  export VK_ICD_FILENAMES="$MESA/share/vulkan/icd.d/lvp_icd.x86_64.json" LD_LIBRARY_PATH="$VKL/lib:${LD_LIBRARY_PATH:-}" QSG_RHI_BACKEND=vulkan
  export XDG_CURRENT_DESKTOP=hecate
  HECATE_NO_SESSION=1 HECATE_LOG=hecate=info "$HECATE" --backend headless >"$OUT/hecate.log" 2>&1 &
  HPID=$!
  for _ in $(seq 1 60); do ls "$XDG_RUNTIME_DIR"/wayland-? >/dev/null 2>&1 && ls "$XDG_RUNTIME_DIR"/hecate.*.sock >/dev/null 2>&1 && break; sleep 0.5; done
  export WAYLAND_DISPLAY=$(basename "$(ls "$XDG_RUNTIME_DIR"/wayland-? | head -1)")
  export HECATE_SOCKET=$(ls "$XDG_RUNTIME_DIR"/hecate.*.sock | head -1)
  HCTL=("$HECATE") ; SHELL_CMD=("$SHELL_BIN/hecate-shell") ; IPC=("$SHELL_BIN/hecate-shell-ipc")
  export PATH="$(dirname "$HECATE"):$SHELL_BIN:$PATH"
else
  : "${WAYLAND_DISPLAY:?run this inside the hecate session}" "${HECATE_SOCKET:?run this inside the hecate session}"
  HCTL=(hecate); SHELL_CMD=(hecate-shell); IPC=(hecate-shell-ipc)
  if ! command -v hecate-shell >/dev/null; then
    # not on PATH: take it from the unit
    exe=$(systemctl --user show -p ExecStart hecate-shell | sed -n 's/.*path=\([^ ;]*\).*/\1/p')
    [[ -x $exe ]] || { echo "cannot find hecate-shell (not on PATH, not in the unit)"; exit 1; }
    SHELL_CMD=("$exe"); IPC=("$(dirname "$exe")/hecate-shell-ipc")
  fi
  if systemctl --user is-active --quiet hecate-shell; then UNIT_WAS_ACTIVE=1; systemctl --user stop hecate-shell; sleep 2; fi
fi
HCTL_BIN=${HCTL[0]}
{ echo "hecate: $("$HCTL_BIN" msg version 2>&1 | head -2 | tr '\n' ' ')"
  echo "outputs:"; "$HCTL_BIN" msg --json outputs | python3 -c 'import json,sys; [print("  ",k,v["logical"]["width"],"x",v["logical"]["height"],"scale",v["logical"]["scale"]) for k,v in json.load(sys.stdin).items()]'
  echo "shell: $(readlink -f "$(command -v "${SHELL_CMD[0]}")")"
  if command -v vulkaninfo >/dev/null; then vulkaninfo --summary 2>/dev/null | grep -E "deviceName|driverName|apiVersion" | head -4; fi
  echo "QSG_RHI_BACKEND=${QSG_RHI_BACKEND:-<default>}"; } | tee "$OUT/env.txt"

mark() { echo "$1 $(now_us) ${2:-}" >>"$MARKS"; }
# What Qt Quick renders with (QSG_INFO prints it), from a 10 s launch of the shell.
QSG_INFO=1 TZ=UTC timeout 10 "${SHELL_CMD[@]}" 2>&1 | grep -aiE 'rhi|vulkan|opengl|renderer|vendor|llvmpipe|swrast|backend' | grep -avE 'enabled|Enabling|extension|queue family' | head -40 >"$OUT/qsg-info.txt"
sleep 2
now_us() { local t=$EPOCHREALTIME; echo "${t/./}"; }
drop_caches() {
  sync
  if [[ $(id -u) == 0 ]]; then sh -c 'echo 3 > /proc/sys/vm/drop_caches' 2>/dev/null && return; fi
  [[ ${NO_SUDO:-0} == 1 ]] && { echo "note: page cache not dropped"; return; }
  sudo -n sh -c 'echo 3 > /proc/sys/vm/drop_caches' 2>/dev/null || echo "note: page cache not dropped (no root)"
}
layers() { "$HCTL_BIN" msg --json layers 2>/dev/null; }

# The launcher must be closed before a pass opens it and before idling: `shortcut trigger` toggles.
ensure_closed() {
  for _ in 1 2 3; do
    "$HCTL_BIN" msg --json layers 2>/dev/null | grep -q 'quickshell:overview' || return 0
    echo "note: launcher still open, closing it"; mark launcher-was-open
    "${IPC[@]}" shortcut trigger searchToggle >/dev/null 2>&1
    python3 "$HERE/sample.py" wait-quiet $QPID 1.5 20 >/dev/null
  done
}

# Types TYPE_TEXT into the launcher with KEYMS between keys, one wtype process (one keymap).
# Opens the launcher first and closes it (Escape) after. Marks: type-start "<tag>|<ms>|<text>".
type_pass() {
  local tag=$1 keyms=$2
  ensure_closed
  "${IPC[@]}" shortcut trigger searchToggle >/dev/null 2>&1
  python3 "$HERE/sample.py" wait-quiet $QPID 1.5 20 >/dev/null
  mark type-start "$tag|$keyms|$TYPE_TEXT"
  "$WTYPE" -d "$keyms" "$TYPE_TEXT"
  mark type-end
  python3 "$HERE/sample.py" wait-quiet $QPID 1.5 60 >/dev/null
  mark type-quiet
  "$WTYPE" -k Escape
  python3 "$HERE/sample.py" wait-quiet $QPID 1.5 20 >/dev/null
  ensure_closed
}

# ---- one run -------------------------------------------------------------------------------
# marks: "<kind> <epoch µs> [detail]"; the parser joins them with the Wayland log by time of day.
run_one() {
  local name=$1 cold=$2
  local log="$OUT/$name.log"; MARKS="$OUT/$name.marks"
  : >"$log"; : >"$MARKS"
  if [[ $cold == 1 ]]; then
    [[ $MODE == headless ]] && rm -rf "$XDG_CACHE_HOME"/mesa_shader_cache* "$XDG_CACHE_HOME"/qtshadercache* "$XDG_CACHE_HOME"/quickshell 2>/dev/null
    drop_caches
  fi
  echo "-- $name (cold=$cold)"
  mark launch
  TZ=UTC WAYLAND_DEBUG=client "${SHELL_CMD[@]}" 2> >(grep -a --line-buffered -E 'wl_surface#[0-9]+\.(commit|attach|destroy)\(|get_layer_surface|wl_keyboard#[0-9]+\.key\(' >"$log") >"$OUT/$name.shell.log" &
  QPID=$!
  # `hecate-shell` execs qs, so $QPID is the shell process.
  for _ in $(seq 1 600); do [[ $("$HCTL_BIN" msg --json layers 2>/dev/null | grep -c 'quickshell:bar') -ge 1 ]] && break; kill -0 $QPID 2>/dev/null || break; sleep 0.05; done
  mark bar-listed
  python3 "$HERE/sample.py" wait-quiet $QPID 3 90 >"$OUT/$name.quiet"
  mark quiet "startup $(cat "$OUT/$name.quiet")s"
  python3 "$HERE/sample.py" sample $QPID "$OUT/$name.csv" 1 100000 &
  SPID=$!

  ensure_closed
  mark phase idle-start
  sleep "$IDLE_S"
  mark phase idle-end

  # launcher: open and close OPENS times; the first one is the cold one
  for i in $(seq 1 "$OPENS"); do
    mark open-start "$i"
    "${IPC[@]}" shortcut trigger searchToggle >/dev/null 2>&1
    mark open-ipc-done "$i"
    python3 "$HERE/sample.py" wait-quiet $QPID 1.5 20 >/dev/null
    mark open-quiet "$i"
    "${IPC[@]}" shortcut trigger searchToggle >/dev/null 2>&1
    mark close "$i"
    python3 "$HERE/sample.py" wait-quiet $QPID 1.5 20 >/dev/null
  done

  # the launcher left open and untouched: does it keep redrawing?
  ensure_closed
  "${IPC[@]}" shortcut trigger searchToggle >/dev/null 2>&1
  python3 "$HERE/sample.py" wait-quiet $QPID 3 30 >/dev/null
  mark phase open-idle-start
  sleep "${OPEN_IDLE_S:-20}"
  mark phase open-idle-end
  "${IPC[@]}" shortcut trigger searchToggle >/dev/null 2>&1
  python3 "$HERE/sample.py" wait-quiet $QPID 1.5 20 >/dev/null

  # typing: "first" is the first typing of the shell's life (KEY_DELAY_MS apart), "slow" one key
  # at a time (SLOW_DELAY_MS: the cost of a single key), "fast" like "first" but once warm
  type_pass first "$KEY_DELAY_MS"
  type_pass slow "${SLOW_DELAY_MS:-400}"
  type_pass fast "$KEY_DELAY_MS"
  mark phase end

  kill $SPID 2>/dev/null; wait $SPID 2>/dev/null
  grep -E '^(VmRSS|VmHWM|Threads)' "/proc/$QPID/status" >"$OUT/$name.status"
  kill $QPID 2>/dev/null; wait $QPID 2>/dev/null; QPID=
  sleep 2
}

# ---- one long run: startup, launcher, an hour of idle, launcher again -------------------------
run_hour() {
  local name=hour
  local log="$OUT/$name.log"; MARKS="$OUT/$name.marks"
  : >"$log"; : >"$MARKS"
  [[ $MODE == headless ]] && rm -rf "$XDG_CACHE_HOME"/mesa_shader_cache* "$XDG_CACHE_HOME"/quickshell 2>/dev/null
  drop_caches
  mark launch
  TZ=UTC WAYLAND_DEBUG=client "${SHELL_CMD[@]}" 2> >(grep -a --line-buffered -E 'wl_surface#[0-9]+\.(commit|attach|destroy)\(|get_layer_surface|wl_keyboard#[0-9]+\.key\(' >"$log") >"$OUT/$name.shell.log" &
  QPID=$!
  python3 "$HERE/sample.py" wait-quiet $QPID 3 90 >"$OUT/$name.quiet"
  mark quiet "startup $(cat "$OUT/$name.quiet")s"
  python3 "$HERE/sample.py" sample $QPID "$OUT/$name.csv" 15 $((HOUR_S + 600)) &
  SPID=$!
  exercise() {
    local tag=$1
    for i in 1 2 3; do
      mark open-start "$tag$i"
      "${IPC[@]}" shortcut trigger searchToggle >/dev/null 2>&1
      mark open-ipc-done "$tag$i"
      python3 "$HERE/sample.py" wait-quiet $QPID 1.5 20 >/dev/null
      mark open-quiet "$tag$i"
      "${IPC[@]}" shortcut trigger searchToggle >/dev/null 2>&1
      mark close "$tag$i"
      python3 "$HERE/sample.py" wait-quiet $QPID 1.5 20 >/dev/null
    done
    type_pass "$tag-fast" "$KEY_DELAY_MS"
    type_pass "$tag-slow" "${SLOW_DELAY_MS:-400}"
  }
  mark phase exercise-first; exercise a
  ensure_closed
  mark phase idle-long-start
  sleep "$HOUR_S" & wait $!
  mark phase idle-long-end
  ensure_closed
  mark phase exercise-last; exercise z
  mark phase end
  kill $SPID 2>/dev/null; wait $SPID 2>/dev/null
  grep -E '^(VmRSS|VmHWM|Threads)' "/proc/$QPID/status" >"$OUT/$name.status"
  kill $QPID 2>/dev/null; wait $QPID 2>/dev/null; QPID=
}

if [[ $HOUR == 1 ]]; then
  run_hour
else
  n=0
  for i in $(seq 1 "$COLD_RUNS"); do run_one "cold-$i" 1; done
  for i in $(seq 1 "$WARM_RUNS"); do run_one "warm-$i" 0; done
fi
echo "== bench done $(date -Is)"
