# A0 bench: runs inside cage (as its client), launches each spike binary SPIKE_RUNS times and
# records what harness/parse.py needs. Per run: drop the page cache and Mesa's shader cache
# (cold start, like a first boot), launch, wait for the first frame, type, switch pages, idle.
# WAYLAND_DEBUG=1 timestamps every wl_surface.commit, which is when a frame reaches cage.
#
# SPIKE_BINS="zed=/path/to/spike-zed ce=/path/to/spike-ce"   SPIKE_RESULTS=<dir>
# SPIKE_RUNS=3   SPIKE_KEY_DELAY_MS=80   SPIKE_IDLE_S=20   SPIKE_POWEROFF=1 (VM only)
# SPIKE_SETTLE_S=1.5: no new frame for this long = caught up
# SPIKE_WAIT_S: how long to wait for each step's frames (generous under TCG)
set +e -u # no errexit: a step that times out is logged and the bench moves on
results=${SPIKE_RESULTS:?}
runs=${SPIKE_RUNS:-3}
key_delay=${SPIKE_KEY_DELAY_MS:-80}
idle_s=${SPIKE_IDLE_S:-20}
wait_s=${SPIKE_WAIT_S:-180}
settle_s=${SPIKE_SETTLE_S:-1.5}
text="attic.haiiro.moe/cakeos-main"
mkdir -p "$results"
# NixOS keeps the setuid sudo in /run/wrappers/bin, which a systemd unit's PATH lacks.
sudo=/run/wrappers/bin/sudo
[[ -x $sudo ]] || sudo=sudo
exec >>"$results/bench.out" 2>&1
echo "== bench start $(date -Is) on $(uname -n), $(nproc) cpus"
grep -m1 'model name' /proc/cpuinfo || true
# Headless cage starts at 1280x720; SPIKE_MODE=1280x800 sets the output like the VM's.
if [[ -n ${SPIKE_MODE:-} ]]; then
  wlr-randr --output "$(wlr-randr | awk 'NR==1{print $1}')" --custom-mode "$SPIKE_MODE" || echo "note: could not set $SPIKE_MODE"
fi
wlr-randr 2>/dev/null | head -5 || true

# Counts lines matching $2 in file $1.
count() { grep -c -- "$2" "$1" || true; }

# Waits until file $1 has at least $2 lines matching $3, or $wait_s seconds pass.
wait_for() {
  local deadline=$((SECONDS + wait_s))
  while (($(count "$1" "$3") < $2)); do
    ((SECONDS > deadline)) && { echo "timeout waiting for $3 x$2 in $1"; return 1; }
    sleep 0.2
  done
}

# Waits until no new frame has been drawn for $settle_s (the app has caught up with its input).
settle() {
  local n last=-1
  local deadline=$((SECONDS + wait_s))
  while :; do
    n=$(count "$1" "commit()")
    [[ $n == "$last" ]] && return 0
    ((SECONDS > deadline)) && { echo "timeout settling $1"; return 1; }
    last=$n
    sleep "$settle_s"
  done
}

for spec in ${SPIKE_BINS:?}; do
  name=${spec%%=*}
  bin=${spec#*=}
  for run in $(seq 1 "$runs"); do
    log="$results/$name-$run.log"
    : >"$log"
    rm -rf "${XDG_CACHE_HOME:-$HOME/.cache}"/mesa_shader_cache* "${XDG_CACHE_HOME:-$HOME/.cache}"/wgpu* 2>/dev/null
    sync
    if [[ $(id -u) == 0 ]]; then
      sh -c 'echo 3 > /proc/sys/vm/drop_caches' 2>/dev/null || echo "note: page cache not dropped"
    else
      "$sudo" -n sh -c 'echo 3 > /proc/sys/vm/drop_caches' 2>/dev/null || echo "note: page cache not dropped"
    fi
    echo "SPIKE launch $(date +%s%6N)" >>"$log"
    WAYLAND_DEBUG=1 ZED_MEASUREMENTS=1 RUST_LOG=${RUST_LOG:-info} "$bin" 2>>"$log" &
    pid=$!
    echo "-- $name run $run pid $pid"
    wait_for "$log" 1 "frame duration" || { kill "$pid"; continue; }
    settle "$log"
    [[ $run == 1 ]] && grim "$results/$name-setup-empty.png"

    echo "SPIKE phase typing $(date +%s%6N)" >>"$log"
    wtype -d "$key_delay" "$text"
    settle "$log"
    [[ $run == 1 ]] && grim "$results/$name-setup.png"

    echo "SPIKE phase switching $(date +%s%6N)" >>"$log"
    for i in 1 2 3 4 5 6; do
      wtype -k F2
      wait_for "$log" "$i" "SPIKE switch-frame"
      settle "$log"
      [[ $run == 1 && $i == 1 ]] && grim "$results/$name-status.png"
    done

    echo "SPIKE phase idle $(date +%s%6N)" >>"$log"
    frames_before=$(count "$log" "frame duration")
    LC_ALL=C pidstat -u -h -p "$pid" 1 "$idle_s" >"$results/$name-$run.pidstat" 2>&1
    frames_after=$(count "$log" "frame duration")
    echo "SPIKE idle-frames $((frames_after - frames_before)) over ${idle_s}s" >>"$log"
    grep -E '^(VmRSS|VmHWM)' "/proc/$pid/status" | sed 's/^/SPIKE mem /' >>"$log"
    kill "$pid"
    wait "$pid" 2>/dev/null
  done
done
echo "== bench done $(date -Is)"
sync
[[ ${SPIKE_POWEROFF:-0} == 1 ]] && "$sudo" -n poweroff
exit 0
