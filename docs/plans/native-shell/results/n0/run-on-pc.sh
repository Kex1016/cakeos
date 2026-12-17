#!/usr/bin/env bash
# N0 on a real machine: the same measurements as the headless baseline, on your GPU.
#
#   Run it from a terminal inside your hecate session (it needs WAYLAND_DISPLAY and HECATE_SOCKET):
#     bash run-on-pc.sh             # about 12 minutes
#
# What it does: stops your hecate-shell unit (the bar and everything else disappears), starts the
# shell itself a few times (3 cold: page cache dropped, 3 warm), idles each for 30 s, opens and
# closes the launcher 5 times and types into it, then starts your unit again. The launcher is
# opened with the same shortcut your Mod+A bind runs. It needs sudo once, to drop the page cache
# (NO_SUDO=1 skips it, then "cold" runs are only as cold as the cache already is).
# Nothing leaves your machine: it writes a folder and a .tar.gz next to this script.
# Don't touch the keyboard or mouse while it runs: it types into the launcher.
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
: "${WAYLAND_DISPLAY:?run this from a terminal inside the hecate session}"
: "${HECATE_SOCKET:?run this from a terminal inside the hecate session (HECATE_SOCKET unset)}"

# Tools the bench needs: python3 and wtype. Fetch them with Nix when missing.
need=()
command -v python3 >/dev/null || need+=(nixpkgs#python3)
command -v wtype >/dev/null || need+=(nixpkgs#wtype)
if ((${#need[@]})); then
  echo "fetching ${need[*]} with nix shell"
  exec nix shell "${need[@]}" -c bash "$0" "$@"
fi

[[ ${NO_SUDO:-0} == 1 ]] || { echo "sudo is needed once to drop the page cache between cold runs"; sudo -v; }

STAMP=$(date +%Y%m%d-%H%M)
export OUT=${OUT:-$HERE/pc-$(hostname)-$STAMP}
export COLD_RUNS=${COLD_RUNS:-3} WARM_RUNS=${WARM_RUNS:-3}
export TYPE_TEXT=${TYPE_TEXT:-terminal emulator}
mkdir -p "$OUT"

# Machine facts for the report.
{
  echo "date: $(date -Is)"; echo "host: $(hostname)"; echo "kernel: $(uname -r)"
  grep -m1 'model name' /proc/cpuinfo; echo "cpus: $(nproc)"
  awk '/MemTotal/{printf "ram: %d MiB\n", $2/1024}' /proc/meminfo
  echo "gpu:"; (lspci -nn 2>/dev/null | grep -iE 'vga|3d|display' || echo "  (lspci missing)")
  for c in /sys/class/drm/card?/device/driver; do [[ -e $c ]] && echo "  $(basename "$(dirname "$(dirname "$c")")") driver: $(basename "$(readlink -f "$c")")"; done
  [[ -r /proc/driver/nvidia/version ]] && head -1 /proc/driver/nvidia/version
  echo "session: ${XDG_SESSION_TYPE:-?} ${XDG_CURRENT_DESKTOP:-?}"
  echo "hecate: $(hecate msg version 2>&1 | head -1)"
  echo "outputs:"; hecate msg --json outputs | python3 -c 'import json,sys; [print("  ",k,v["logical"]["width"],"x",v["logical"]["height"],"@",v["logical"]["scale"], "refresh", v["modes"][v["current_mode"]]["refresh_rate"]/1000) for k,v in json.load(sys.stdin).items()]'
  echo "power: $(cat /sys/class/power_supply/AC*/online 2>/dev/null | head -1 | sed 's/1/on AC/;s/0/on battery/')  governor: $(cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor 2>/dev/null)"
  echo "load before: $(cut -d' ' -f1-3 /proc/loadavg)"
} | tee "$OUT/machine.txt"
echo
echo "Close heavy apps (games, browsers with many tabs) for cleaner numbers. Starting in 5 s; Ctrl+C now to stop."
sleep 5

"$HERE/bench.sh" live

python3 "$HERE/parse.py" "$OUT" "pc $(hostname)" | tee "$OUT/report.md"
tar -C "$(dirname "$OUT")" -czf "$OUT.tar.gz" "$(basename "$OUT")"
echo
echo "Done. Your shell is back. Give the report above, or this file, to Claude:"
echo "  $OUT.tar.gz"
