#!/usr/bin/env bash
# G0: who holds the pad? Read-only: it only reads /proc, /sys and udev, and changes nothing.
#
#   pad-holders.sh PHASE [SECONDS] [INTERVAL]   sample while you play (see README.md next to it)
#   pad-holders.sh pack                         bundle every phase into one file to send back
#
# PHASE is one of: idle steam-idle steam proton sdl browser (anything else works too).
# Run it as your normal user (not root), from a terminal, while the game is focused.
set -u
OUT="${G0_OUT:-$HOME/g0-out}"
PADRE='054c|045e|057e|28de|046d|0e6f|2dc8|20d6|24c6|0f0d|1532|044f'  # vendors only used to flag hidraw

die() { echo "pad-holders: $*" >&2; exit 1; }
redact() { sed -e "s|$HOME|~|g" -e "s|/home/$USER|~|g"; }

pack() {
    [ -d "$OUT" ] || die "nothing in $OUT yet"
    f="$HOME/g0-pad-holders-$(date +%Y%m%d-%H%M%S).tar.gz"
    tar -C "$(dirname "$OUT")" -czf "$f" "$(basename "$OUT")" && echo "wrote $f"
    echo "Paste the phase files (or attach this archive); check them for anything private first."
    exit 0
}

[ "${1:-}" ] || die "usage: $0 PHASE [SECONDS] [INTERVAL] | pack"
[ "$1" = pack ] && pack
PHASE=$1; SECS=${2:-30}; STEP=${3:-2}
[ "$(id -u)" -ne 0 ] || [ -n "${G0_ALLOW_ROOT:-}" ] || die "run as your own user: /proc/<pid>/fd of the game must be the same access the shell will have"
mkdir -p "$OUT"
FILE="$OUT/$PHASE.txt"
exec > >(redact | tee "$FILE") 2>&1

focused() {
    # best effort, first that answers wins
    if command -v hecate >/dev/null 2>&1 && o=$(hecate msg focused-window 2>/dev/null) && [ -n "$o" ]; then echo "hecate: $o" | tr '\n' ' '
    elif command -v hyprctl >/dev/null 2>&1 && o=$(hyprctl activewindow 2>/dev/null) && [ -n "$o" ]; then echo "hyprctl: $(echo "$o" | grep -E 'class|title|pid' | tr -s ' \n' ' ')"
    elif command -v swaymsg >/dev/null 2>&1 && o=$(swaymsg -t get_tree 2>/dev/null | grep -m1 -B2 -A0 '"focused": true') && [ -n "$o" ]; then echo "sway: $(echo "$o" | tr -s ' \n' ' ')"
    elif command -v xdotool >/dev/null 2>&1 && o=$(xdotool getactivewindow getwindowname getwindowpid 2>/dev/null); then echo "xdotool: $(echo "$o" | tr '\n' ' ')"
    else echo "unknown (no hecate/hyprctl/swaymsg/xdotool answered)"; fi
}

# --- pad nodes ---------------------------------------------------------------
# one line per node: node | kind | name | bus:vendor:product | virtual? | sysfs
nodes() {
    local d h real virt name b v p n u id nm vend flag
    for d in /sys/class/input/input*; do
        [ -e "$d/name" ] || continue
        h=$(ls "$d" | grep -E '^(event|js)[0-9]+$' | tr '\n' ' ')
        echo "$h" | grep -q 'js[0-9]' || { command -v udevadm >/dev/null && udevadm info -q property -p "$d" 2>/dev/null | grep -q '^ID_INPUT_JOYSTICK=1' || continue; }
        real=$(readlink -f "$d"); virt=no; case $real in /sys/devices/virtual/*) virt=yes;; esac
        name=$(cat "$d/name"); b=$(cat "$d/id/bustype"); v=$(cat "$d/id/vendor"); p=$(cat "$d/id/product")
        for n in $h; do echo "/dev/input/$n | input | $name | $b:$v:$p | virtual=$virt | uniq=$(cat "$d/uniq" 2>/dev/null) phys=$(cat "$d/phys" 2>/dev/null)"; done
    done
    for d in /sys/class/hidraw/hidraw*; do
        [ -e "$d" ] || continue
        u=$(cat "$d/device/uevent" 2>/dev/null)
        id=$(echo "$u" | sed -n 's/^HID_ID=//p'); nm=$(echo "$u" | sed -n 's/^HID_NAME=//p')
        vend=$(echo "$id" | awk -F: '{printf "%04x", strtonum("0x"$2)}' 2>/dev/null)
        flag=other; echo "$vend" | grep -qE "^($PADRE)$" && flag=likely-pad
        echo "/dev/$(basename "$d") | hidraw | $nm | $id | $flag | "
    done
}

# --- holders -----------------------------------------------------------------
# every open fd on a node we care about: pid | fd target | rdev | comm | exe | ppid | app id | sandbox | cmdline
holders() {
    find /proc/[0-9]*/fd -maxdepth 1 -type l -printf '%p\t%l\n' 2>/dev/null |
    awk -F'\t' '$2 ~ "^/dev/(input/(event|js)[0-9]+|hidraw[0-9]+|uinput|uhid)$" || $2 ~ "^/dev/input/by-"' |
    while IFS=$'\t' read -r fd tgt; do
        pid=${fd#/proc/}; pid=${pid%%/*}
        rd=$(stat -L -c '%t:%T' "$fd" 2>/dev/null)
        comm=$(cat /proc/$pid/comm 2>/dev/null); exe=$(readlink /proc/$pid/exe 2>/dev/null)
        ppid=$(awk '/^PPid:/{print $2}' /proc/$pid/status 2>/dev/null)
        app=$(tr '\0' '\n' < /proc/$pid/environ 2>/dev/null | grep -E '^(SteamAppId|SteamGameId|STEAM_COMPAT_APP_ID)=' | tr '\n' ' ')
        sb=none
        [ -e /proc/$pid/root/.flatpak-info ] && sb=flatpak
        grep -q 'snap\.' /proc/$pid/cgroup 2>/dev/null && sb=snap
        tr '\0' ' ' < /proc/$pid/cmdline 2>/dev/null | grep -q pressure-vessel && sb="$sb+pressure-vessel"
        cmd=$(tr '\0' ' ' < /proc/$pid/cmdline 2>/dev/null | cut -c1-140)
        echo "$pid | ${tgt} | major:minor=$rd | $comm | $exe | ppid=$ppid | ${app:-noappid} | sandbox=$sb | $cmd"
    done 2>/dev/null | sort -t'|' -k2,2 -k1,1n
}

echo "=== G0 pad holders: phase '$PHASE' ==="
echo "date: $(date -Is)   host: $(uname -srm)   user groups: $(id -nG)"
echo "session: ${XDG_SESSION_TYPE:-?} / ${XDG_CURRENT_DESKTOP:-?} / ${WAYLAND_DISPLAY:-no wayland}"
echo "steam running: $(pgrep -x steam >/dev/null && echo yes || echo no)   gamescope: $(pgrep -x gamescope >/dev/null && echo yes || echo no)"
echo "hid-steam/xpad/xpadneo/hid_playstation loaded: $(lsmod 2>/dev/null | awk '$1~/^(hid_steam|xpad|xpadneo|hid_playstation|hid_nintendo|uinput)$/{printf "%s ",$1}')"
echo "uinput perms: $(ls -l /dev/uinput 2>&1)"
echo
echo "--- /proc/bus/input/devices (raw) ---"
cat /proc/bus/input/devices
echo
COUNT=$(( SECS / STEP )); [ "$COUNT" -ge 1 ] || COUNT=1
echo "Sampling $COUNT times, every ${STEP}s. Keep the game focused and press buttons on the pad."
for i in $(seq 1 "$COUNT"); do
    echo
    echo "##### sample $i  $(date +%T)  focused: $(focused)"
    echo "--- nodes (node | kind | name | bus:vendor:product | virtual/flag | extra)"
    nodes
    echo "--- holders (pid | node | rdev | comm | exe | ppid | app id | sandbox | cmdline)"
    holders
    [ "$i" -lt "$COUNT" ] && sleep "$STEP"
done
echo
echo "--- unprivileged view note: processes of other users or in other namespaces may be hidden above ---"
echo "=== done: $FILE ==="
