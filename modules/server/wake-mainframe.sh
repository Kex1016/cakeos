# wake-mainframe: wake the main PC with a magic packet, wait until it answers on the tailnet,
# then optionally put it into remote mode over Tailscale SSH. Runs on the always-on server.
# writeShellApplication adds the shebang and `set -euo pipefail`.
#
# Exit codes: 0 awake (woken, or already awake) | 2 usage | 3 setup problem
#             4 no answer within timeout        | 5 woke, but remote start failed

fail() {
    code=$1
    shift
    echo "wake-mainframe: $*" >&2
    exit "$code"
}

usage() {
    cat <<'USAGE'
usage: wake-mainframe [--stream] [--no-remote]

  --stream     enter remote mode with streaming (implies remote mode)
  --no-remote  only wake the PC, even if remote mode is configured

Settings come from /etc/wake-mainframe.conf (services.wake-mainframe); WAKE_* variables in the
environment override it, and WAKE_CONF points at another file.
USAGE
}

CONF=${WAKE_CONF:-/etc/wake-mainframe.conf}
if [ -r "$CONF" ]; then
    # shellcheck source=/dev/null
    . "$CONF"
fi
: "${WAKE_MAC:=}" "${WAKE_HOST:=universe}" "${WAKE_TIMEOUT:=120}" "${WAKE_INTERVAL:=3}"
: "${WAKE_IFACE:=}" "${WAKE_REMOTE:=0}" "${WAKE_SSH_USER:=}"
: "${WAKE_REMOTE_CMD:=/run/current-system/sw/bin/cakeos-remote}"
: "${WAKE_RECHECK:=5}" "${WAKE_SSH_TIMEOUT:=60}"

stream=0
noremote=0
for a in "$@"; do
    case $a in
        --stream) stream=1 ;;
        --no-remote) noremote=1 ;;
        -h | --help)
            usage
            exit 0
            ;;
        *) fail 2 "unknown argument: $a (see --help)" ;;
    esac
done
if [ $stream = 1 ] && [ $noremote = 1 ]; then
    fail 2 "--stream needs remote mode; drop --no-remote"
fi

[ -n "$WAKE_MAC" ] || fail 3 "no MAC address (services.wake-mainframe.mac, or WAKE_MAC)"
[[ $WAKE_MAC =~ ^([0-9A-Fa-f]{2}:){5}[0-9A-Fa-f]{2}$ ]] || fail 3 "malformed MAC address: $WAKE_MAC"
[[ $WAKE_TIMEOUT =~ ^[1-9][0-9]*$ ]] || fail 3 "WAKE_TIMEOUT must be a positive number of seconds"
[[ $WAKE_INTERVAL =~ ^[1-9][0-9]*$ ]] || fail 3 "WAKE_INTERVAL must be a positive number of seconds"
[[ $WAKE_RECHECK =~ ^[0-9]+$ ]] || fail 3 "WAKE_RECHECK must be a number of seconds"
[[ $WAKE_SSH_TIMEOUT =~ ^[1-9][0-9]*$ ]] || fail 3 "WAKE_SSH_TIMEOUT must be a positive number of seconds"

remote=$WAKE_REMOTE
[ $noremote = 1 ] && remote=0
[ $stream = 1 ] && remote=1
if [ "$remote" = 1 ] && [ -z "$WAKE_SSH_USER" ]; then
    fail 3 "remote mode needs an ssh user (services.wake-mainframe.sshUser, or WAKE_SSH_USER)"
fi

ip=$(tailscale ip -4 "$WAKE_HOST" 2>/dev/null | head -n1) ||
    fail 3 "tailscaled is not running here, or '$WAKE_HOST' is not in the tailnet"
[ -n "$ip" ] || fail 3 "no tailnet address for '$WAKE_HOST'"

# --until-direct=false: with it on (the default), a pong that only came through DERP makes
# `tailscale ping` exit 1 ("direct connection not established"), which isn't "asleep".
pc_up() { tailscale ping --until-direct=false -c 1 --timeout 2s "$ip" >/dev/null 2>&1; }

# A pong in the second or two between `cakeos-return`'s suspend and the NIC going down would
# read as "already awake", so a first answer has to come twice.
if pc_up && { sleep "$WAKE_RECHECK"; pc_up; }; then
    echo "$WAKE_HOST is already awake; leaving remote mode alone (someone may be at the desk)."
    exit 0
fi

iface=$WAKE_IFACE
if [ -z "$iface" ]; then
    iface=$(ip -4 route show default | awk '{for(i=1;i<NF;i++) if($i=="dev"){print $(i+1); exit}}')
fi
[ -n "$iface" ] || fail 3 "no interface given and no default route"
brd=$(ip -4 -o addr show dev "$iface" scope global | awk '{for(i=1;i<NF;i++) if($i=="brd"){print $(i+1); exit}}') ||
    fail 3 "cannot read the addresses of $iface"
if [ -z "$brd" ]; then
    echo "wake-mainframe: no broadcast address on $iface; using 255.255.255.255" >&2
    brd=255.255.255.255
fi

echo "Waking $WAKE_HOST ($WAKE_MAC) via $iface, broadcast $brd; waiting up to ${WAKE_TIMEOUT}s."
start=$SECONDS
deadline=$((SECONDS + WAKE_TIMEOUT))
while :; do
    t0=$SECONDS
    wakeonlan -i "$brd" "$WAKE_MAC" >/dev/null || fail 3 "wakeonlan failed on $iface"
    if pc_up; then break; fi
    if [ $SECONDS -ge $deadline ]; then
        fail 4 "$WAKE_HOST did not answer within ${WAKE_TIMEOUT}s"
    fi
    spent=$((SECONDS - t0))
    if [ "$spent" -lt "$WAKE_INTERVAL" ]; then sleep $((WAKE_INTERVAL - spent)); fi
done
echo "$WAKE_HOST is up after $((SECONDS - start))s."

[ "$remote" = 1 ] || exit 0

cmd="$WAKE_REMOTE_CMD start"
[ $stream = 1 ] && cmd="$cmd --stream"
# The tailnet answers before the SSH policy and the user session are ready, so retry. Exit 255
# is ssh's own failure, and 124 is `timeout` cutting off an ssh that hung (a tailnet rule with
# `check` waits for a browser re-auth, which ConnectTimeout doesn't cover); anything else is
# cakeos-remote's answer and is final.
rc=0
for attempt in 1 2 3 4 5; do
    rc=0
    timeout "$WAKE_SSH_TIMEOUT" ssh -o BatchMode=yes -o ConnectTimeout=10 -o StrictHostKeyChecking=accept-new \
        "$WAKE_SSH_USER@$ip" "$cmd" || rc=$?
    if [ $rc = 0 ]; then
        if [ $stream = 1 ]; then echo "Remote mode started, streaming."; else echo "Remote mode started."; fi
        exit 0
    fi
    if { [ $rc != 255 ] && [ $rc != 124 ]; } || [ $attempt = 5 ]; then break; fi
    sleep 3
done
fail 5 "'$cmd' failed (ssh exit $rc). The PC is awake and its monitors may still be on."
