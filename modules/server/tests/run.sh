#!/usr/bin/env bash
# Tests for wake-mainframe.sh against stub tailscale/ip/wakeonlan/ssh (tests/stubs).
#   bash modules/server/tests/run.sh [path/to/wake-mainframe.sh]
# Runs the script the way writeShellApplication does (`set -euo pipefail`), with the stubs first
# on PATH, WAKE_CONF=/dev/null and every WAKE_* setting cleared. Needs bash, coreutils and gawk.
# The checks are single-quoted on purpose: check() evals them after run() sets $rc and friends.
# shellcheck disable=SC2016
set -uo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
script=${1:-$here/../wake-mainframe.sh}
stubs=${STUBS:-$here/stubs}
pass=0 failed=0

# run <env assignments...> -- <script args...>: sets $rc, $out, $err, $calls.
run() {
    local envs=()
    while [ $# -gt 0 ] && [ "$1" != -- ]; do envs+=("$1"); shift; done
    shift
    STUB_DIR=$(mktemp -d)
    : >"$STUB_DIR/calls"
    rc=0
    env -i PATH="$stubs:$PATH" HOME="$STUB_DIR" STUB_DIR="$STUB_DIR" WAKE_CONF=/dev/null \
        WAKE_MAC=f0:2f:74:31:ff:00 WAKE_TIMEOUT=3 WAKE_INTERVAL=1 WAKE_RECHECK=0 "${envs[@]}" \
        bash -euo pipefail "$script" "$@" >"$STUB_DIR/out" 2>"$STUB_DIR/err" || rc=$?
    out=$(cat "$STUB_DIR/out") err=$(cat "$STUB_DIR/err") calls=$(cat "$STUB_DIR/calls")
    rm -rf "$STUB_DIR"
}

count() { grep -c "^$1 " <<<"$calls" || true; }

check() {
    local name=$1
    shift
    if "$@"; then
        pass=$((pass + 1))
        echo "ok   $name"
    else
        failed=$((failed + 1))
        echo "FAIL $name (rc=$rc)"
        printf '  stdout: %s\n  stderr: %s\n  calls:\n%s\n' "$out" "$err" "    ${calls//$'\n'/$'\n'    }"
    fi
}

# --- usage (exit 2) and --help ---------------------------------------------------------------
run -- --help
check "--help exits 0" eval '[ $rc = 0 ] && grep -q "usage: wake-mainframe" <<<"$out" && [ -z "$calls" ]'

run -- --bogus
check "unknown argument exits 2" eval '[ $rc = 2 ] && grep -q "unknown argument: --bogus" <<<"$err"'

run WAKE_SSH_USER=majo -- --stream --no-remote
check "--stream with --no-remote exits 2" eval '[ $rc = 2 ] && grep -q "needs remote mode" <<<"$err" && [ -z "$calls" ]'

# --- setup problems (exit 3) -----------------------------------------------------------------
run WAKE_MAC= --
check "no MAC exits 3" eval '[ $rc = 3 ] && grep -q "no MAC" <<<"$err"'

run WAKE_MAC=f0:2f:74:31:ff --
check "malformed MAC exits 3" eval '[ $rc = 3 ] && grep -q "malformed MAC" <<<"$err"'

run WAKE_TIMEOUT=0 --
check "zero timeout exits 3" eval '[ $rc = 3 ] && grep -q WAKE_TIMEOUT <<<"$err"'

run WAKE_REMOTE=1 --
check "remote mode without ssh user exits 3" eval '[ $rc = 3 ] && grep -q "needs an ssh user" <<<"$err" && [ -z "$calls" ]'

run -- --stream
check "--stream without ssh user exits 3" eval '[ $rc = 3 ] && grep -q "needs an ssh user" <<<"$err"'

run STUB_TS_DOWN=1 --
check "tailscaled down exits 3" eval '[ $rc = 3 ] && grep -q "tailscaled is not running" <<<"$err" && [ $(count wakeonlan) = 0 ]'

run STUB_TS_IP= --
check "no tailnet address exits 3" eval '[ $rc = 3 ] && grep -q "no tailnet address" <<<"$err"'

run STUB_NO_ROUTE=1 --
check "no interface and no default route exits 3" eval '[ $rc = 3 ] && grep -q "no default route" <<<"$err" && [ $(count wakeonlan) = 0 ]'

run STUB_WOL_RC=1 --
check "wakeonlan failure exits 3" eval '[ $rc = 3 ] && grep -q "wakeonlan failed on enp3s0" <<<"$err"'

# --- already awake (exit 0, nothing sent) ----------------------------------------------------
run STUB_UP_AFTER=0 WAKE_REMOTE=1 WAKE_SSH_USER=majo --
check "already awake exits 0 without packet or ssh" eval '[ $rc = 0 ] && grep -q "already awake" <<<"$out" && [ $(count wakeonlan) = 0 ] && [ $(count ssh) = 0 ]'

run STUB_UP_AFTER=0 WAKE_SSH_USER=majo -- --stream
check "already awake with --stream still leaves remote mode alone" eval '[ $rc = 0 ] && [ $(count ssh) = 0 ] && [ $(count wakeonlan) = 0 ]'

run STUB_UP_AFTER=0 --
check "readiness uses tailscale ping without --until-direct" eval 'grep -q "^tailscale ping --until-direct=false -c 1 --timeout 2s 100.64.0.2$" <<<"$calls"'

run STUB_PING_RCS="0 1 1 0" WAKE_TIMEOUT=30 --
check "a pong that doesn't come twice isn't awake: it is woken" eval '[ $rc = 0 ] && ! grep -q "already awake" <<<"$out" && grep -q "universe is up after" <<<"$out" && [ $(count wakeonlan) = 2 ] && [ $(count tailscale) -ge 5 ]'

start=$SECONDS
run STUB_UP_AFTER=0 WAKE_RECHECK=2 --
# shellcheck disable=SC2034 # read by the eval below
took=$((SECONDS - start))
check "already awake asks twice, WAKE_RECHECK apart" eval '[ $rc = 0 ] && grep -q "already awake" <<<"$out" && [ $(grep -c "^tailscale ping" <<<"$calls") = 2 ] && [ $took -ge 2 ]'

run WAKE_RECHECK=x --
check "bad WAKE_RECHECK exits 3" eval '[ $rc = 3 ] && grep -q WAKE_RECHECK <<<"$err"'

# --- never answers (exit 4) ------------------------------------------------------------------
start=$SECONDS
run STUB_UP_AFTER=-1 WAKE_TIMEOUT=3 WAKE_INTERVAL=1 --
# shellcheck disable=SC2034 # read by the eval below
took=$((SECONDS - start))
check "no answer exits 4 after the timeout" eval '[ $rc = 4 ] && grep -q "did not answer within 3s" <<<"$err" && [ $took -ge 3 ] && [ $took -le 6 ]'
check "keeps resending to the subnet broadcast" eval '[ $(count wakeonlan) -ge 3 ] && ! grep "^wakeonlan" <<<"$calls" | grep -vqx "wakeonlan -i 192.168.1.255 f0:2f:74:31:ff:00"'

# --- woken (exit 0) --------------------------------------------------------------------------
run STUB_UP_AFTER=3 WAKE_TIMEOUT=30 --
check "answers after the 3rd packet: exit 0, no ssh" eval '[ $rc = 0 ] && grep -q "universe is up after" <<<"$out" && [ $(count wakeonlan) = 3 ] && [ $(count ssh) = 0 ]'

run STUB_UP_AFTER=1 WAKE_IFACE=eth1 --
check "WAKE_IFACE skips the default route" eval '[ $rc = 0 ] && grep -q "^ip -4 -o addr show dev eth1 scope global$" <<<"$calls" && ! grep -q "route show" <<<"$calls"'

run STUB_UP_AFTER=1 STUB_NO_BRD=1 --
check "no broadcast address falls back to 255.255.255.255" eval '[ $rc = 0 ] && grep -q "^wakeonlan -i 255.255.255.255 " <<<"$calls" && grep -q "no broadcast address" <<<"$err"'

run STUB_UP_AFTER=1 WAKE_REMOTE=1 WAKE_SSH_USER=majo -- --no-remote
check "--no-remote overrides configured remote mode" eval '[ $rc = 0 ] && [ $(count ssh) = 0 ]'

# --- remote mode -----------------------------------------------------------------------------
run STUB_UP_AFTER=1 WAKE_REMOTE=1 WAKE_SSH_USER=majo --
check "remote mode runs cakeos-remote start by absolute path" eval '[ $rc = 0 ] && grep -q "^Remote mode started.$" <<<"$out" && [ $(count ssh) = 1 ] && grep -q "^ssh .* majo@100.64.0.2 /run/current-system/sw/bin/cakeos-remote start$" <<<"$calls"'
check "ssh is non-interactive" eval 'grep "^ssh" <<<"$calls" | grep -q -- "-o BatchMode=yes -o ConnectTimeout=10 -o StrictHostKeyChecking=accept-new"'

run STUB_UP_AFTER=1 WAKE_SSH_USER=majo WAKE_REMOTE_CMD=cakeos-remote -- --stream
check "--stream turns remote mode on and passes --stream" eval '[ $rc = 0 ] && grep -q "streaming" <<<"$out" && grep -q "^ssh .* majo@100.64.0.2 cakeos-remote start --stream$" <<<"$calls"'

run STUB_UP_AFTER=1 WAKE_REMOTE=1 WAKE_SSH_USER=majo STUB_SSH_RCS="255 255 0" --
check "ssh 255 is retried until it works" eval '[ $rc = 0 ] && [ $(count ssh) = 3 ]'

run STUB_UP_AFTER=1 WAKE_REMOTE=1 WAKE_SSH_USER=majo STUB_SSH_RCS=1 --
check "cakeos-remote failure exits 5 without retrying" eval '[ $rc = 5 ] && [ $(count ssh) = 1 ] && grep -q "ssh exit 1" <<<"$err"'

run STUB_UP_AFTER=1 WAKE_REMOTE=1 WAKE_SSH_USER=majo STUB_SSH_RCS=255 --
check "ssh 255 five times exits 5" eval '[ $rc = 5 ] && [ $(count ssh) = 5 ] && grep -q "ssh exit 255" <<<"$err"'

start=$SECONDS
run STUB_UP_AFTER=1 WAKE_REMOTE=1 WAKE_SSH_USER=majo STUB_SSH_HANG=1 WAKE_SSH_TIMEOUT=1 --
# shellcheck disable=SC2034 # read by the eval below
took=$((SECONDS - start))
check "a hung ssh is cut off and retried like 255" eval '[ $rc = 0 ] && [ $(count ssh) = 2 ] && grep -q "^Remote mode started.$" <<<"$out" && [ $took -lt 15 ]'

run STUB_UP_AFTER=1 WAKE_REMOTE=1 WAKE_SSH_USER=majo STUB_SSH_RCS="124 1" --
check "exit 124 is retried, the next answer is final" eval '[ $rc = 5 ] && [ $(count ssh) = 2 ] && grep -q "ssh exit 1" <<<"$err"'

# --- the config file -------------------------------------------------------------------------
conf=$(mktemp)
cat >"$conf" <<'CONF'
WAKE_MAC=${WAKE_MAC:-'aa:bb:cc:dd:ee:ff'}
WAKE_HOST=${WAKE_HOST:-'mainframe'}
WAKE_IFACE=${WAKE_IFACE:-''}
WAKE_REMOTE=${WAKE_REMOTE:-'1'}
WAKE_SSH_USER=${WAKE_SSH_USER:-'majo'}
CONF
run WAKE_CONF="$conf" WAKE_MAC= STUB_UP_AFTER=1 --
check "config file supplies the settings" eval '[ $rc = 0 ] && grep -q "^tailscale ip -4 mainframe$" <<<"$calls" && grep -q "aa:bb:cc:dd:ee:ff" <<<"$calls" && [ $(count ssh) = 1 ]'
run WAKE_CONF="$conf" WAKE_MAC=11:22:33:44:55:66 WAKE_HOST=other STUB_UP_AFTER=1 -- --no-remote
check "environment overrides the config file" eval '[ $rc = 0 ] && grep -q "^tailscale ip -4 other$" <<<"$calls" && grep -q "11:22:33:44:55:66" <<<"$calls"'
rm -f "$conf"

echo "$pass passed, $failed failed"
[ "$failed" = 0 ]
