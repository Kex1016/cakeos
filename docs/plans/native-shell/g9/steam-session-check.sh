#!/usr/bin/env bash
# G9: Steam in gamescope, on David's PC. Records what hecate-steam did and what Steam asked the
# SteamOS shims for. It starts and stops the gamescope session but changes nothing else.
#
#   steam-session-check.sh env             what is installed, what hecate says about the outputs
#   steam-session-check.sh start [args]    start the session (args go to hecate-steam), then record
#                                          (each run in its own start-<time>.txt)
#   steam-session-check.sh fhs             which SteamOS helpers Steam's FHS root has at
#                                          /usr/bin/steamos-polkit-helpers/ (needs the rebuilt system)
#   steam-session-check.sh overlay         while the session runs: mangoapp, the overlay preset
#                                          Steam wrote, the session's environment
#   steam-session-check.sh xinfo           while the session runs: the size of Steam's X screen and
#                                          window inside gamescope, and the GAMESCOPE_* atoms Steam
#                                          set (frame limit, scaling filter)
#   steam-session-check.sh shims           which SteamOS helpers Steam called so far (from the journal)
#   steam-session-check.sh stop            end the session
#   steam-session-check.sh pack            bundle everything into one file to send back
#
# Run it as your own user, from a terminal on the hecate desktop. `HECATE_STEAM` names the
# hecate-steam to use (default: the one on PATH).
set -u
OUT="${G9_OUT:-$HOME/g9-out}"
HS="${HECATE_STEAM:-hecate-steam}"
mkdir -p "$OUT"
redact() { sed -e "s|$HOME|~|g"; }
die() { echo "steam-session-check: $*" >&2; exit 1; }
phase() { exec > >(redact | tee "$OUT/$1.txt") 2>&1; }

case "${1:-}" in
env)
    phase env
    echo "## tools"
    for c in hecate steam gamescope "$HS" systemd-run; do printf '%s: ' "$c"; command -v "$c" || echo MISSING; done
    gamescope --version 2>&1 | head -2
    echo "## setuid/cap wrapper for gamescope"
    ls -l "$(command -v gamescope)" 2>&1; getcap "$(readlink -f "$(command -v gamescope)")" 2>&1
    echo "## outputs (name, mode, vrr)"
    hecate msg outputs 2>&1
    hecate msg --json focused-output 2>&1 | head -c 600; echo
    echo "## Steam running now?"
    pgrep -ax steam || echo "no"
    pgrep -af 'reaper SteamLaunch' || echo "no game"
    echo "## session unit"
    systemctl --user is-active hecate-steam.service
    ;;
start)
    phase "start-$(date +%H%M%S)"
    shift
    echo "## command"
    "$HS" --dry-run "$@" 2>&1
    echo "## run"
    "$HS" "$@"; echo "exit $?"
    echo "## waiting up to 40 s for the gamescope window"
    for _ in $(seq 1 40); do
        w=$(hecate msg --json windows 2>/dev/null | jq -c '[.[] | select(.app_id=="gamescope")][0] // empty')
        [ -n "$w" ] && break
        sleep 1
    done
    echo "window: ${w:-NONE after 40 s}"
    [ -n "${w:-}" ] || { echo "## unit"; systemctl --user status hecate-steam.service --no-pager 2>&1 | tail -20; exit 0; }
    echo "## output it is on vs the window"
    hecate msg --json focused-output | jq -c '{name, mode: .modes[.current_mode], logical, vrr_enabled}'
    echo "## gamescope's arguments"
    pgrep -af '^[^ ]*gamescope' | grep -v reaper | head -2
    echo "## matched rules (expect fullscreen, border 0, no_animations, tearing)"
    hecate msg rules --app-id gamescope 2>&1
    echo "## gaming state (tearing, direct scanout, pointer constraints)"
    hecate msg --json gaming 2>&1 | head -c 2000; echo
    echo "## processes in the unit"
    systemctl --user status hecate-steam.service --no-pager 2>&1 | sed -n 1,25p
    ;;
fhs)
    phase fhs
    steam=$(readlink -f "$(command -v steam)")
    echo "steam: $steam"
    root=$(grep -ao '/nix/store/[a-z0-9]*-steam[^ "/]*-fhsenv-rootfs' "$steam" 2>/dev/null | head -1)
    [ -n "$root" ] || root=$(nix-store -qR "$steam" 2>/dev/null | grep -- '-fhsenv-rootfs$' | head -1)
    echo "FHS root: ${root:-NOT FOUND}"
    ls -l "$root/usr/bin/steamos-polkit-helpers/" 2>&1
    for h in jupiter-biosupdate jupiter-dock-updater; do
        "$root/usr/bin/steamos-polkit-helpers/$h" --check-only; echo "$h exit $? (expect 0)"
    done
    ;;
overlay)
    phase "overlay-$(date +%H%M%S)"
    echo "## mangoapp (gamescope starts it with --mangoapp)"
    pgrep -af mangoapp || echo "NOT RUNNING"
    echo "## the overlay preset Steam wrote (no_display until you pick a level)"
    cat "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/hecate-steam/mangohud.config" 2>&1
    echo "## the session's environment (Steam reads these to show the controls)"
    systemctl --user show hecate-steam.service -p Environment --value 2>&1 | tr ' ' '\n' |
        grep -E '^(STEAM_|MANGOHUD|GAMESCOPE_)' | redact
    echo "## gamescope's arguments"
    pgrep -af '^[^ ]*gamescope' | grep -v reaper | head -2
    echo "## Steam's console: mangoapp, limiter, overlay lines"
    grep -iE 'mango|fps ?limit|framerate|perf.?overlay' \
        "$HOME/.local/share/Steam/logs/console-linux.txt" 2>/dev/null | tail -25 || echo "no console log"
    ;;
xinfo)
    phase "xinfo-$(date +%H%M%S)"
    pid=$(systemctl --user show hecate-steam.service -p MainPID --value)
    [ -n "$pid" ] && [ "$pid" != 0 ] || die "the session is not running"
    # gamescope's own Xwayland is a child of the unit's main process.
    disp=$(pgrep -a -P "$pid" Xwayland | grep -o ' :[0-9]*' | head -1 | tr -d ' ')
    echo "gamescope Xwayland display: ${disp:-NOT FOUND}"
    [ -n "$disp" ] || exit 0
    x="nix shell nixpkgs#xprop nixpkgs#xwininfo nixpkgs#xrandr nixpkgs#xdpyinfo -c"
    echo "## X screen size"
    DISPLAY=$disp $x xdpyinfo 2>&1 | grep -E 'dimensions|resolution'
    DISPLAY=$disp $x xrandr 2>&1 | head -5
    echo "## top-level windows (size, name)"
    DISPLAY=$disp $x xwininfo -root -children 2>&1 | grep -E '^ +0x' | head -20
    echo "## GAMESCOPE_* atoms on the root window (FPS limit, scaler, focus)"
    DISPLAY=$disp $x xprop -root 2>&1 | grep -i gamescope | head -40
    echo "## gamescope's arguments"
    pgrep -af '^[^ ]*gamescope' | grep -v reaper | head -2
    echo "## Vulkan WSI layer (needed by the frame limit)"
    ls /run/opengl-driver/share/vulkan/implicit_layer.d/ 2>&1 | grep -i gamescope || echo "NO gamescope WSI layer"
    ls /run/opengl-driver-32/share/vulkan/implicit_layer.d/ 2>&1 | grep -i gamescope || echo "NO 32-bit gamescope WSI layer"
    ;;
shims)
    phase shims
    echo "## every SteamOS helper Steam called (stderr of the unit)"
    journalctl --user -u hecate-steam.service --no-pager -o cat 2>&1 | grep -F '[hecate-steam]' | sort | uniq -c | sort -rn
    echo "## Steam's console log: helper and update lines"
    grep -iE 'steamos|polkit|pkexec|session-select|update-os|steamos-update|jupiter|update process' \
        "$HOME/.local/share/Steam/logs/console-linux.txt" 2>/dev/null | tail -40 || echo "no console log"
    ;;
stop)
    "$HS" --stop
    ;;
pack)
    f="$HOME/g9-steam-session-$(date +%Y%m%d-%H%M%S).tar.gz"
    tar -C "$(dirname "$OUT")" -czf "$f" "$(basename "$OUT")" && echo "wrote $f"
    echo "Skim the files for anything private first."
    ;;
*)
    die "usage: $0 env | start [args] | fhs | overlay | xinfo | shims | stop | pack"
    ;;
esac
