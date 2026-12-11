#!/usr/bin/env bash
# G11: Decky Loader on David's PC. Runs hecate's Decky package as a temporary root unit
# (`decky-g11`, the same settings as programs.hecate.gaming.decky but without a rebuild), so
# Steam in gamescope can be tried with a UI-only plugin and one with a backend.
#
#   decky-check.sh env              what is there: tools, Steam's CEF file, ports, old units
#   decky-check.sh start            build Decky, create Steam's CEF file, start unit decky-g11 (sudo)
#   decky-check.sh record           what Decky did: log, plugins, who their processes run as, ports
#   decky-check.sh stop [--purge]   stop the unit; --purge also deletes /var/lib/decky-g11 and the
#                                   CEF file if this script made it
#   decky-check.sh pack             bundle everything into one file to send back
#
# Run it as your own user from a terminal on the hecate desktop. Nothing is installed: the unit
# is transient (gone at stop or reboot), plugins live in /var/lib/decky-g11.
set -u
OUT="${G11_OUT:-$HOME/g11-out}"
REF="${G11_REF:-github:Kex1016/hecate/native/decky-loader}"
STATE=/var/lib/decky-g11
CEF="$HOME/.local/share/Steam/.cef-enable-remote-debugging"
UNIT=decky-g11
mkdir -p "$OUT"
redact() { sed -e "s|$HOME|~|g" -e "s|\b$USER\b|<user>|g"; }
die() { echo "decky-check: $*" >&2; exit 1; }
phase() { exec > >(redact | tee "$OUT/$1.txt") 2>&1; }
ports() {
    echo "## listening on 1337 (Decky) and 8080 (Steam's CEF debugging)"
    sudo ss -Htlnp '( sport = :1337 or sport = :8080 )' 2>&1 || echo "nothing"
}

case "${1:-}" in
env)
    phase env
    echo "## tools"
    for c in nix steam gamescope hecate-steam systemd-run ss; do printf '%s: ' "$c"; command -v "$c" || echo MISSING; done
    echo "## Steam's CEF debugging file"
    ls -l "$CEF" 2>&1
    echo "## Steam running now?"
    pgrep -ax steam || echo "no"
    echo "## Decky already here? (units, old installs)"
    systemctl list-units --all --no-pager 'plugin_loader*' 'decky*' 2>&1 | head -5
    ls -d "$HOME/homebrew" "$STATE" 2>&1
    ports
    ;;
start)
    phase start
    echo "## build"
    pkg=$(nix build --no-link --print-out-paths "$REF#decky-loader") || die "build failed"
    echo "$pkg"
    echo "## Steam's CEF debugging file"
    if [ -e "$CEF" ]; then echo "already there"; else
        mkdir -p "$(dirname "$CEF")" && touch "$CEF" && echo "$CEF" > "$OUT/.made-cef" && echo "created"
    fi
    pgrep -x steam >/dev/null && echo "NOTE: Steam is running; it reads the file only when it starts. Close it (hecate-steam does) before step 3."
    echo "## unit $UNIT"
    sudo mkdir -p "$STATE/plugins"
    sudo systemd-run --unit="$UNIT" --description="Decky Loader (G11 test)" \
        -p KillMode=mixed -p TimeoutStopSec=45 -p WorkingDirectory="$STATE" \
        -E UNPRIVILEGED_USER="$USER" -E UNPRIVILEGED_PATH="$STATE" -E PRIVILEGED_PATH="$STATE" \
        -E PLUGIN_PATH="$STATE/plugins" -E LOG_LEVEL=INFO \
        -E KEEP_SYSTEMD_SERVICE=1 -E USE_CEF_CLOSE_WORKAROUND=0 \
        "$pkg/bin/decky-loader" || die "systemd-run failed"
    for _ in $(seq 1 30); do sudo ss -Htln 'sport = :1337' | grep -q . && break; sleep 1; done
    systemctl status "$UNIT" --no-pager 2>&1 | sed -n 1,12p
    ports
    ;;
record)
    phase record
    echo "## unit"
    systemctl status "$UNIT" --no-pager 2>&1 | sed -n 1,30p
    echo "## processes in it (user, pid, command)"
    for p in $(systemctl show -P ControlGroup "$UNIT" | xargs -I{} cat /sys/fs/cgroup{}/cgroup.procs 2>/dev/null); do
        ps -o user=,pid=,args= -p "$p"
    done
    echo "## plugins: flags, backend or not, owner"
    for d in "$STATE"/plugins/*/; do
        [ -d "$d" ] || continue
        n=$(basename "$d")
        flags=$(sudo jq -c '.flags' "$d/plugin.json" 2>/dev/null)
        if sudo test -s "$d/main.py"; then be="backend: main.py $(sudo wc -l <"$d/main.py") lines"; else be="no backend"; fi
        [ -d "$d/bin" ] && be="$be, bin/: $(sudo ls "$d/bin" | tr '\n' ' ')"
        echo "$n  flags=$flags  $be  owner=$(sudo stat -c %U "$d")"
    done
    echo "## plugin logs (last lines each)"
    for f in "$STATE"/logs/*/*.log; do sudo test -f "$f" && { echo "### $f"; sudo tail -5 "$f"; }; done 2>/dev/null
    ports
    echo "## Decky's log"
    journalctl -u "$UNIT" --no-pager -o cat 2>&1 | tail -150
    ;;
stop)
    sudo systemctl stop "$UNIT" 2>&1; echo "stopped"
    if [ "${2:-}" = "--purge" ]; then
        sudo rm -rf "$STATE" && echo "removed $STATE"
        [ -f "$OUT/.made-cef" ] && rm -f "$(cat "$OUT/.made-cef")" "$OUT/.made-cef" && echo "removed the CEF file"
    fi
    ;;
pack)
    f="$HOME/g11-decky-$(date +%Y%m%d-%H%M%S).tar.gz"
    tar -C "$(dirname "$OUT")" --exclude=.made-cef -czf "$f" "$(basename "$OUT")" && echo "wrote $f"
    echo "Skim the files for anything private first."
    ;;
*)
    die "usage: $0 env | start | record | stop [--purge] | pack"
    ;;
esac
