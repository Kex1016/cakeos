#!/usr/bin/env bash
# G9: Steam in gamescope, on David's PC. Records what hecate-steam did and what Steam asked the
# SteamOS shims for. It starts and stops the gamescope session but changes nothing else.
#
#   steam-session-check.sh env             what is installed, what hecate says about the outputs
#   steam-session-check.sh start [args]    start the session (args go to hecate-steam), then record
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
    phase start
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
    hecate msg --json focused-output | jq -c '{name, mode: .modes[.current_mode], vrr_enabled}'
    echo "## matched rules (expect fullscreen, border 0, no_animations, tearing)"
    hecate msg rules --app-id gamescope 2>&1
    echo "## gaming state (tearing, direct scanout, pointer constraints)"
    hecate msg --json gaming 2>&1 | head -c 2000; echo
    echo "## processes in the unit"
    systemctl --user status hecate-steam.service --no-pager 2>&1 | sed -n 1,25p
    ;;
shims)
    phase shims
    echo "## every SteamOS helper Steam called (stderr of the unit)"
    journalctl --user -u hecate-steam.service --no-pager -o cat 2>&1 | grep -F '[hecate-steam]' | sort | uniq -c | sort -rn
    echo "## Steam's console log: helper and update lines"
    grep -iE 'steamos|polkit|pkexec|session-select|update-os|steamos-update' \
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
    die "usage: $0 env | start [args] | shims | stop | pack"
    ;;
esac
