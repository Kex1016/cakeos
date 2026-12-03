#!/usr/bin/env nu
# Tests for cakeos-remote.nu (wol/plan.md §5j.4). Runs the script with PATH = fakes/ (plus
# sh, cat, stat and touch), a temp XDG_RUNTIME_DIR, CAKEOS_MAINFRAME_CONF and
# CAKEOS_REMOTE_ROOT (fake /proc, /sys, /dev). No logind, systemd or root needed.
#
#   nu test_remote.nu              all tests
#   nu test_remote.nu <substring>  only the tests whose name contains it

const HERE = path self .
const SCRIPT = ($HERE | path join "cakeos-remote.nu")
const KEEP = ($HERE | path join ".." ".." ".." "scripts" "keep")
const FAKES = ($HERE | path join "fakes")
const UID = 1000

# ---- harness -------------------------------------------------------------------------

def tools-dir [] {
    let d = (mktemp -d -t cakeos-remote-tools.XXXXXX)
    for t in [sh cat stat touch] {
        let p = (which -a $t | where type == external | get path.0?)
        if $p == null { error make --unspanned { msg: $"test_remote.nu needs `($t)` on PATH" } }
        ^ln -s $p $"($d)/($t)"
    }
    $d
}

def new-env [tools: string] {
    let tmp = (mktemp -d -t cakeos-remote-test.XXXXXX)
    for d in [run fake root/dev/pts root/proc root/sys/fs/cgroup bin] { mkdir $"($tmp)/($d)" }
    "device=/dev/disk/by-label/Large\nmount=/large\nlinks=Documents Pictures\nssh=true\nremote=true\nremote_idle_minutes=2\nremote_user=majo\n"
    | save $"($tmp)/mainframe"
    { tmp: $tmp, tools: $tools, user: "majo", uid: $UID }
}

def rt [t: record] { $"($t.tmp)/run" }
def flag [t: record] { $"($t.tmp)/run/cakeos-remote" }
def sdir [t: record] { $"($t.tmp)/run/cakeos-remote.d" }
def fake [t: record, name: string] { $"($t.tmp)/fake/($name)" }
def now [] { date now | format date "%s" | into int }

# Runs cakeos-remote (or another script) with the fakes; returns {stdout, stderr, exit_code}.
# With `no_xdg: true` in t, XDG_RUNTIME_DIR is unset, as under Tailscale SSH's `su -l`.
def --wrapped run-with-fakes [t: record, script: string, ...args: string] {
    let no_xdg = ($t.no_xdg? | default false)
    with-env ({
        PATH: [$"($t.tmp)/bin" $FAKES $t.tools]
        CAKEOS_MAINFRAME_CONF: $"($t.tmp)/mainframe"
        CAKEOS_REMOTE_ROOT: $"($t.tmp)/root"
        FAKE_DIR: $"($t.tmp)/fake"
        FAKE_UID: ($t.uid | into string)
        FAKE_USER: $t.user
    } | merge (if $no_xdg { {} } else { { XDG_RUNTIME_DIR: (rt $t) } })) {
        if $no_xdg { hide-env -i XDG_RUNTIME_DIR DBUS_SESSION_BUS_ADDRESS }
        run-external $nu.current-exe "-n" $script ...$args | complete
    }
}
def --wrapped cr [t: record, ...args: string] { run-with-fakes $t $SCRIPT ...$args }
def calls [t: record] {
    let f = (fake $t "calls.log")
    if ($f | path exists) { open --raw $f | lines } else { [] }
}
def clear-calls [t: record] { rm -f (fake $t "calls.log") }
# Index of the first call that starts with prefix, or -1
def call-at [t: record, prefix: string] {
    calls $t | enumerate | where {|c| $c.item | str starts-with $prefix } | get index.0? | default (-1)
}

def check [cond: bool, msg: string] { if not $cond { error make --unspanned { msg: $msg } } }
def check-eq [got: any, want: any, what: string] {
    if $got != $want { error make --unspanned { msg: $"($what): got ($got | to nuon), want ($want | to nuon)" } }
}
def check-ok [r: record, what: string] {
    if $r.exit_code != 0 { error make --unspanned { msg: $"($what): exit ($r.exit_code)\nstdout: ($r.stdout)\nstderr: ($r.stderr)" } }
}

# ---- fixtures ------------------------------------------------------------------------

# logind sessions: [{id, uid, seat, class, state, tty, leader}]; missing tty = no TTY line
def sessions [t: record, list: list<record>] {
    let data = ($list | each {|s| [$s.id, $s.uid, "majo", $s.seat, $"/org/freedesktop/login1/session/_3($s.id)"] })
    { type: "a(susso)", data: [$data] } | to json -r | save -f (fake $t "sessions.json")
    for s in $list {
        let tty = ($s.tty? | default "")
        [$"Id=($s.id)" $"Class=($s.class)" $"State=($s.state)" (if $tty != "" { $"TTY=($tty)" }) $"Leader=($s.leader)"]
        | compact | str join "\n" | $in + "\n" | save -f (fake $t $"session-($s.id)")
    }
}
# /proc/<pid>/{status,cmdline,cgroup}
def proc [t: record, pid: int, name: string, ppid: int, --argv0: string = "", --cgroup: string = ""] {
    let d = $"($t.tmp)/root/proc/($pid)"
    mkdir $d
    $"Name:\t($name)\nUmask:\t0022\nState:\tS \(sleeping)\nPid:\t($pid)\nPPid:\t($ppid)\n" | save -f $"($d)/status"
    $"(if $argv0 == '' { $name } else { $argv0 })(char nul)" | save -f $"($d)/cmdline"
    $"0::($cgroup)\n" | save -f $"($d)/cgroup"
}
# tailscaled (pid 400, wrapped by nixpkgs) -> its be-child (450) -> login shell leader (500)
def tailscale-tree [t: record] {
    proc $t 400 ".tailscaled-wra" 1 --argv0 "/nix/store/x-tailscale/bin/tailscaled" --cgroup "/system.slice/tailscaled.service"
    proc $t 450 ".tailscaled-wra" 400 --argv0 "/nix/store/x-tailscale/bin/tailscaled" --cgroup "/system.slice/tailscaled.service"
    proc $t 500 "nu" 450 --cgroup "/user.slice/user-1000.slice/session-7.scope"
}
# One remote session 7 on pts/3, typed at `typed` (epoch seconds)
def one-remote [t: record, typed: int] {
    tailscale-tree $t
    sessions $t [{ id: "7", uid: $UID, seat: "", class: "user", state: "active", tty: "pts/3", leader: 500 }]
    pty $t "pts/3" $typed
}
def pty [t: record, tty: string, atime: int] {
    let p = $"($t.tmp)/root/dev/($tty)"
    if not ($p | path exists) { "" | save $p }
    ^touch -a -d $"@($atime)" $p
}
# Reading the fake pty would move its atime (the "typed" time) to now, so put it back.
def pty-text [t: record, tty: string] {
    let p = $"($t.tmp)/root/dev/($tty)"
    let atime = (^stat -c %X $p | str trim)
    let text = (open --raw $p)
    ^touch -a -d $"@($atime)" $p
    $text
}
def inhibitors [t: record, list: list<list<any>>] {
    { type: "a(ssssuu)", data: [$list] } | to json -r | save -f (fake $t "inhibitors.json")
}
def keep-unit [t: record, unit: string, populated: bool] {
    $"($unit) loaded active exited keep: sleep 900\n" | save --append (fake $t "units.txt")
    let cg = $"/user.slice/user-1000.slice/user@1000.service/app.slice/($unit)"
    $cg | save -f (fake $t $"cgroup-($unit)")
    mkdir $"($t.tmp)/root/sys/fs/cgroup($cg)"
    $"populated (if $populated { 1 } else { 0 })\nfrozen 0\n" | save -f $"($t.tmp)/root/sys/fs/cgroup($cg)/cgroup.events"
}
def stream-active [t: record, rc: int] {
    $"#!/bin/sh\nexit ($rc)\n" | save -f $"($t.tmp)/bin/cakeos-stream-active"
    ^chmod +x $"($t.tmp)/bin/cakeos-stream-active"
}
# Remote mode that has been quiet for `idle` seconds, warned `warned_ago` seconds ago
def quiet-remote [t: record, idle: int, warned_ago?: int] {
    check-ok (cr $t start) "start"
    let t0 = (now) - $idle
    ^touch -m -d $"@($t0)" (flag $t)
    $t0 | into string | save -f $"(sdir $t)/last-activity"
    if $warned_ago != null { (now) - $warned_ago | into string | save -f $"(sdir $t)/warned" }
    clear-calls $t
}
def suspended [t: record] { (call-at $t "systemctl suspend") >= 0 }
# start-flag.log as {unit: flag existed}
def start-flags [t: record] {
    let f = (fake $t "start-flag.log")
    if not ($f | path exists) { return {} }
    open --raw $f | lines | parse "{unit} {flag}" | reduce -f {} {|it, acc| $acc | upsert $it.unit ($it.flag == "1") }
}

# ---- tests ---------------------------------------------------------------------------

# idle-decision truth table
def test-idle-decision-truth-table [t: record] {
    let cases = [
        # now last limit warned want
        [1000 1000 120 null "none"]
        [1000 941 120 null "none"]      # idle 59 < limit-60
        [1000 940 120 null "warn"]      # idle 60
        [1000 940 120 990 "none"]       # warned already, idle < limit
        [1000 880 120 null "warn"]      # idle = limit but never warned: warn first
        [1000 880 120 951 "none"]       # warned 49 s ago
        [1000 880 120 950 "return"]     # warned 50 s ago
        [1000 0 120 0 "return"]
    ]
    let src = $"source '($SCRIPT)'; ($cases | to nuon) | each {|c| idle-decision $c.0 $c.1 $c.2 $c.3 } | to nuon"
    let r = (run-external $nu.current-exe "-n" "-c" $src | complete)
    check-ok $r "sourcing the script"
    check-eq ($r.stdout | str trim | from nuon) ($cases | each {|c| $c.4 }) "decisions"
}

# start refuses when not set up
def test-start-refuses-when-not-set-up [t: record] {
    "device=/dev/sda\nmount=/large\n" | save -f $"($t.tmp)/mainframe"
    let r = (cr $t start)
    check-eq $r.exit_code 1 "exit"
    check ($r.stderr | str contains "isn't set up") $"stderr: ($r.stderr)"
    check (not ((flag $t) | path exists)) "flag written"
    check-eq (calls $t) [] "calls"
}

# start refuses for another user
def test-start-refuses-for-another-user [t: record] {
    let r = (cr ($t | upsert user "guest") start)
    check-eq $r.exit_code 1 "exit"
    check ($r.stderr | str contains "belongs to majo") $"stderr: ($r.stderr)"
}

# start enters remote mode
def test-start-enters-remote-mode [t: record] {
    let before = (now)
    let r = (cr $t start)
    check-ok $r "start"
    check ($r.stdout | str contains "remote mode on") $"stdout: ($r.stdout)"
    let f = (open --raw (flag $t) | from json)
    check-eq $f.by "ssh" "by"
    check-eq $f.stream false "stream"
    check ($f.since >= $before and $f.since <= (now)) $"since ($f.since)"
    check (not ($"(flag $t).tmp" | path exists)) "tmp flag left behind"
    check ((call-at $t "systemctl --user start cakeos-remote-hold.service cakeos-remote-idle.timer") >= 0) "hold/timer not started"
    check ((call-at $t "systemctl --no-ask-password start --no-block cakeos-remote-watch.service") >= 0) "watcher not started"
}

# start twice exits 0 and keeps since and by
def test-start-twice-exits-0-and-keeps-since-and-by [t: record] {
    check-ok (cr $t start --by nic) "first start"
    { since: 123, by: "nic", stream: false } | to json -r | save -f (flag $t)
    ^touch -m -d "@1000" (flag $t)
    "1" | save -f $"(sdir $t)/warned"
    let r = (cr $t start --by ssh)
    check-ok $r "second start"
    check ($r.stdout | str contains "already in remote mode") $"stdout: ($r.stdout)"
    let f = (open --raw (flag $t) | from json)
    check-eq [$f.since $f.by] [123 "nic"] "since/by"
    check ((ls -l (flag $t) | get modified.0 | into int) > 1_000_000_000_000_000_000) "flag mtime not reset"
    check (not ($"(sdir $t)/warned" | path exists)) "warned not cleared"
}

# start --stream ORs stream and warns without sunshine
def test-start-stream-ors-stream-and-warns-without-sunshine [t: record] {
    check-ok (cr $t start) "start"
    let r = (cr $t start --stream)
    check-ok $r "start --stream"
    check ($r.stderr | str contains "streaming isn't set up") $"stderr: ($r.stderr)"
    check-eq (open --raw (flag $t) | from json | get stream) true "stream"
    check ((call-at $t "systemctl --user start sunshine.service") < 0) "sunshine started"
    check-ok (cr $t start) "start without --stream"
    check-eq (open --raw (flag $t) | from json | get stream) true "stream kept"
}

# start --stream starts sunshine when it exists
def test-start-stream-starts-sunshine-when-it-exists [t: record] {
    "[Service]\n" | save -f (fake $t "unit-sunshine.service")
    check-ok (cr $t start --stream) "start --stream"
    check ((call-at $t "systemctl --user start sunshine.service") >= 0) "sunshine not started"
}

# start never exits 255
def test-start-never-exits-255 [t: record] {
    "255" | save -f (fake $t "rc-start")
    let r = (cr $t start)
    check-eq $r.exit_code 1 "exit"
    check ($r.stderr | str contains "failed (exit 255)") $"stderr: ($r.stderr)"
    check (not ((flag $t) | path exists)) "flag left behind"
}

# start works without XDG_RUNTIME_DIR (a Tailscale SSH command runs under su -l)
def test-start-works-without-xdg-runtime-dir [t: record] {
    let t = ($t | upsert no_xdg true)
    let r = (cr $t start)
    check-ok $r "start"
    check ((call-at $t "systemctl --user start cakeos-remote-hold.service cakeos-remote-idle.timer") >= 0) "hold/timer not started"
    check ($"($t.tmp)/root/run/user/($UID)/cakeos-remote" | path exists) "flag not in /run/user/<uid>"
    let s = (cr $t status --json)
    check-ok $s "status"
    check-eq ($s.stdout | from json | get mode) "remote" "mode"
    check-ok (cr $t return) "return"
    check ((call-at $t "systemd-run --user") >= 0) "return not started"
}

# start writes the flag after the user units and before the watcher
def test-start-writes-the-flag-after-the-user-units [t: record] {
    check-ok (cr $t start) "start"
    let f = (start-flags $t)
    check-eq $f."cakeos-remote-hold.service" false "flag before the hold started"
    check-eq $f."cakeos-remote-watch.service" true "flag after the watcher started"
}

# failed first start leaves normal mode
def test-failed-first-start-leaves-normal-mode [t: record] {
    "1" | save -f (fake $t "rc-start-cakeos-remote-watch.service")
    let r = (cr $t start)
    check-eq $r.exit_code 1 "exit"
    check ($r.stderr | str contains "start cakeos-remote-watch.service failed") $"stderr: ($r.stderr)"
    check (not ((flag $t) | path exists)) "flag left behind"
    let stop = (call-at $t "systemctl --user stop cakeos-remote-idle.timer cakeos-remote-hold.service")
    check ($stop > (call-at $t "systemctl --user start cakeos-remote-hold.service")) $"units not stopped: (calls $t | to nuon)"
}

# failed start in remote mode keeps remote mode
def test-failed-start-in-remote-mode-keeps-remote-mode [t: record] {
    check-ok (cr $t start --by nic) "first start"
    clear-calls $t
    "1" | save -f (fake $t "rc-start-cakeos-remote-watch.service")
    check-eq (cr $t start).exit_code 1 "exit"
    check-eq (open --raw (flag $t) | from json | get by) "nic" "flag"
    check ((call-at $t "systemctl --user stop") < 0) "units stopped"
}

# start says when the monitors can't be turned off
def test-start-says-when-the-monitors-can-t-be-turned-off [t: record] {
    let r = (cr $t start)
    check-ok $r "start on hecate"
    check (not ($r.stderr | str contains "monitors stay on")) $"stderr: ($r.stderr)"
    "remote_desktop=gnome\n" | save --append $"($t.tmp)/mainframe"
    let r = (cr $t start)
    check-ok $r "start on gnome"
    check ($r.stderr | str contains "the monitors stay on: only hecate can turn them off remotely (this desktop is gnome)") $"stderr: ($r.stderr)"
}

# keep works without XDG_RUNTIME_DIR and names every job uniquely
def test-keep-works-without-xdg-runtime-dir-and-names-every-job-uniquely [t: record] {
    let t = ($t | upsert no_xdg true)
    check-ok (run-with-fakes $t $KEEP make -j8) "keep 1"
    check-ok (run-with-fakes $t $KEEP make -j8) "keep 2"
    let units = (calls $t | where ($it starts-with "systemd-run --user") | parse -r '--unit=(?<u>\S+)' | get u)
    check-eq ($units | length) 2 "keep jobs"
    check ($units.0 != $units.1) $"same unit twice: ($units | to nuon)"
    check ($units | all {|u| $u starts-with "keep-make-" }) $"units: ($units | to nuon)"
}

# tick without flag cleans up
def test-tick-without-flag-cleans-up [t: record] {
    let r = (cr $t tick)
    check-ok $r "tick"
    check ((call-at $t "systemctl --user stop cakeos-remote-idle.timer cakeos-remote-hold.service sunshine.service") >= 0) "no cleanup"
    check ((call-at $t "busctl") < 0) "asked logind without a flag"
}

# tick warns then returns
def test-tick-warns-then-returns [t: record] {
    one-remote $t ((now) - 1000)
    quiet-remote $t 90
    check-ok (cr $t tick) "tick 1"
    check ($"(sdir $t)/warned" | path exists) "no warned record"
    check (pty-text $t "pts/3" | str contains "goes to sleep in 60 s") "no warning on the pty"
    check (not (suspended $t)) "suspended at the warning"

    check-ok (cr $t tick) "tick 2"
    check (not (suspended $t)) "suspended less than 50 s after the warning"

    let t0 = (now) - 130
    ^touch -m -d $"@($t0)" (flag $t)
    $t0 | into string | save -f $"(sdir $t)/last-activity"
    (now) - 55 | into string | save -f $"(sdir $t)/warned"
    clear-calls $t
    check-ok (cr $t tick) "tick 3"
    let order = [
        (call-at $t "systemctl --user stop cakeos-remote-idle.timer sunshine.service")
        (call-at $t "loginctl terminate-session 7")
        (call-at $t "systemctl --user stop cakeos-remote-hold.service")
        (call-at $t "systemctl suspend")
    ]
    check (($order | all {|i| $i >= 0 }) and ($order | sort) == $order) $"call order ($order | to nuon): (calls $t | to nuon)"
    check (not ((flag $t) | path exists)) "flag still there"
    check ($"(sdir $t)/slept-from-remote" | path exists) "no marker"
    check (pty-text $t "pts/3" | str contains "going to sleep (idle)") "no goodbye on the pty"
}

# typing keeps it awake and clears the warning
def test-typing-keeps-it-awake-and-clears-the-warning [t: record] {
    one-remote $t ((now) - 2)
    quiet-remote $t 500 70
    check-ok (cr $t tick) "tick"
    check (not (suspended $t)) "suspended while typing"
    check (not ($"(sdir $t)/warned" | path exists)) "warning not cleared"
    let last = (open --raw $"(sdir $t)/last-activity" | into int)
    check ($last >= (now) - 10) $"last-activity ($last)"
}

# ssh session without a tty counts as active
def test-ssh-session-without-a-tty-counts-as-active [t: record] {
    tailscale-tree $t
    sessions $t [{ id: "8", uid: $UID, seat: "", class: "user", state: "active", leader: 500 }]
    quiet-remote $t 500 70
    check-ok (cr $t tick) "tick"
    check (not (suspended $t)) "suspended during scp"
    let s = (cr $t status --json | get stdout | from json)
    check-eq $s.busy ["ssh command, session 8"] "busy"
    check-eq $s.idle_seconds 0 "idle"
}

# foreign blocking inhibitor counts, the hold and delay locks don't
def test-foreign-blocking-inhibitor-counts-the-hold-and-delay-locks-don-t [t: record] {
    one-remote $t ((now) - 1000)
    inhibitors $t [["sleep" "cakeos-remote" "remote mode decides when to sleep" "block" $UID 300] ["sleep:shutdown" "NetworkManager" "" "delay" 0 200]]
    quiet-remote $t 500 70
    check-ok (cr $t tick) "tick with hold + delay"
    check (suspended $t) "hold or delay lock kept it awake"

    inhibitors $t [["shutdown:sleep" "awake" "make -j16" "block" $UID 4242]]
    quiet-remote $t 500 70
    check-ok (cr $t tick) "tick with awake"
    check (not (suspended $t)) "suspended under awake"
}

# running keep job counts, a finished one doesn't
def test-running-keep-job-counts-a-finished-one-doesn-t [t: record] {
    one-remote $t ((now) - 1000)
    keep-unit $t "keep-sleep-20261203-101010.service" false
    quiet-remote $t 500 70
    check-ok (cr $t tick) "tick with finished keep"
    check (suspended $t) "finished keep kept it awake"

    keep-unit $t "keep-zellij-20261203-111111.service" true
    quiet-remote $t 500 70
    check-ok (cr $t tick) "tick with running keep"
    check (not (suspended $t)) "suspended under a running keep"
    let s = (cr $t status --json | get stdout | from json)
    check-eq $s.busy ["keep: keep-zellij-20261203-111111.service"] "busy"
}

# moonlight client counts
def test-moonlight-client-counts [t: record] {
    one-remote $t ((now) - 1000)
    stream-active $t 1
    quiet-remote $t 500 70
    check-ok (cr $t tick) "tick, no client"
    check (suspended $t) "no client, still awake"

    stream-active $t 0
    quiet-remote $t 500 70
    check-ok (cr $t tick) "tick, client"
    check (not (suspended $t)) "suspended while streaming"
}

# only tailscale ssh sessions are remote
def test-only-tailscale-ssh-sessions-are-remote [t: record] {
    tailscale-tree $t
    proc $t 600 "systemd" 1                                   # desk-side run0 / machinectl
    proc $t 610 "bash" 600
    proc $t 700 "tailscaled-be" 1 --argv0 "/run/current-system/sw/bin/tailscaled"  # argv0 only
    proc $t 710 "nu" 700
    sessions $t [
        { id: "2", uid: $UID, seat: "seat0", class: "user", state: "active", tty: "tty1", leader: 500 }
        { id: "3", uid: 1001, seat: "", class: "user", state: "active", tty: "pts/1", leader: 500 }
        { id: "4", uid: $UID, seat: "", class: "user", state: "closing", tty: "pts/2", leader: 500 }
        { id: "5", uid: $UID, seat: "", class: "user", state: "active", tty: "pts/4", leader: 610 }
        { id: "6", uid: $UID, seat: "", class: "greeter", state: "active", tty: "pts/5", leader: 500 }
        { id: "7", uid: $UID, seat: "", class: "user", state: "online", tty: "pts/3", leader: 500 }
        { id: "9", uid: $UID, seat: "", class: "user", state: "active", tty: "pts/6", leader: 710 }
    ]
    check-ok (cr $t start) "start"
    let s = (cr $t status --json)
    check-ok $s "status"
    check-eq ($s.stdout | from json | get sessions) [{ id: "7", tty: "pts/3" } { id: "9", tty: "pts/6" }] "sessions"
}

# vanished session is skipped
def test-vanished-session-is-skipped [t: record] {
    one-remote $t ((now) - 1000)
    let data = [["7" $UID "majo" "" "/x/_37"] ["11" $UID "majo" "" "/x/_311"]]
    { type: "a(susso)", data: [$data] } | to json -r | save -f (fake $t "sessions.json")
    check-ok (cr $t start) "start"
    let s = (cr $t status --json)
    check-ok $s "status"
    check-eq ($s.stdout | from json | get sessions | get id) ["7"] "sessions"
}

# return refuses outside remote mode
def test-return-refuses-outside-remote-mode [t: record] {
    let r = (cr $t return)
    check-eq $r.exit_code 1 "exit"
    check ($r.stderr | str contains "not in remote mode; use `cakeos-return --force`") $"stderr: ($r.stderr)"
    check ((call-at $t "systemd-run") < 0) "started a return"
}

# return --force works outside remote mode
def test-return-force-works-outside-remote-mode [t: record] {
    let r = (cr $t return --force)
    check-ok $r "return --force"
    check ((call-at $t "systemd-run --user --quiet --collect --unit=cakeos-remote-return @self@ return --detached --reason manual") >= 0) $"calls: (calls $t | to nuon)"
}

# return detaches into the user manager
def test-return-detaches-into-the-user-manager [t: record] {
    one-remote $t (now)
    check-ok (cr $t start) "start"
    clear-calls $t
    let r = (cr $t return)
    check-ok $r "return"
    check ($r.stdout | str contains "goes to sleep") $"stdout: ($r.stdout)"
    check ((call-at $t "systemd-run --user --quiet --collect --unit=cakeos-remote-return @self@ return --detached --reason manual") >= 0) $"calls: (calls $t | to nuon)"
    check ((call-at $t "loginctl terminate-session") < 0) "terminated a session from inside it"
    check ((call-at $t "systemctl suspend") < 0) "suspended from inside the session"
    check ((flag $t) | path exists) "flag removed before detaching"
}

# return refuses with a foreign inhibitor, not with one in a remote session
def test-return-refuses-with-a-foreign-inhibitor-not-with-one-in-a-remote-session [t: record] {
    one-remote $t (now)
    proc $t 4242 "awake" 1 --cgroup "/user.slice/user-1000.slice/session-2.scope"
    proc $t 4343 "awake" 500 --cgroup "/user.slice/user-1000.slice/session-7.scope"
    check-ok (cr $t start) "start"
    inhibitors $t [["sleep" "awake" "make" "block" $UID 4343]]
    check-ok (cr $t return) "return with the remote session's own awake"

    inhibitors $t [["sleep" "awake" "steam update" "block" $UID 4242]]
    clear-calls $t
    let r = (cr $t return --force)
    check-eq $r.exit_code 1 "exit"
    check ($r.stderr | str contains "held awake by awake: steam update (pid 4242)") $"stderr: ($r.stderr)"
    check ((call-at $t "systemd-run") < 0) "started a return"
}

# second return while one runs fails cleanly
def test-second-return-while-one-runs-fails-cleanly [t: record] {
    check-ok (cr $t start) "start"
    "1" | save -f (fake $t "rc-systemd-run")
    let r = (cr $t return)
    check-eq $r.exit_code 1 "exit"
    check ($r.stderr | str contains "already running?") $"stderr: ($r.stderr)"
}

# detached return ends sessions in order and sleeps
def test-detached-return-ends-sessions-in-order-and-sleeps [t: record] {
    one-remote $t (now)
    check-ok (cr $t start) "start"
    clear-calls $t
    check-ok (cr $t return --detached --reason manual) "return --detached"
    let order = [
        (call-at $t "systemctl --user stop cakeos-remote-idle.timer sunshine.service")
        (call-at $t "loginctl terminate-session 7")
        (call-at $t "systemctl --user stop cakeos-remote-hold.service")
        (call-at $t "systemctl suspend")
    ]
    check (($order | all {|i| $i >= 0 }) and ($order | sort) == $order) $"call order ($order | to nuon): (calls $t | to nuon)"
    check (not ((flag $t) | path exists)) "flag still there"
    check ($"(sdir $t)/slept-from-remote" | path exists) "no marker"
    check (pty-text $t "pts/3" | str contains "going to sleep (manual)") "no goodbye"
}

# failed suspend goes back to remote mode
def test-failed-suspend-goes-back-to-remote-mode [t: record] {
    one-remote $t (now)
    check-ok (cr $t start) "start"
    clear-calls $t
    "1" | save -f (fake $t "rc-suspend")
    let r = (cr $t return --detached)
    check-eq $r.exit_code 1 "exit"
    check ($r.stderr | str contains "suspend failed") $"stderr: ($r.stderr)"
    check (not ($"(sdir $t)/slept-from-remote" | path exists)) "marker left"
    check-eq (open --raw (flag $t) | from json | get by) "retry" "by"
    check ((call-at $t "systemctl --user start cakeos-remote-hold.service") > (call-at $t "systemctl suspend")) "hold not restarted"
}

# failed forced suspend from normal mode stays normal
def test-failed-forced-suspend-from-normal-mode-stays-normal [t: record] {
    "1" | save -f (fake $t "rc-suspend")
    let r = (cr $t return --detached)
    check-eq $r.exit_code 1 "exit"
    check (not ((flag $t) | path exists)) "entered remote mode"
}

# end leaves remote mode
def test-end-leaves-remote-mode [t: record] {
    check-ok (cr $t start) "start"
    clear-calls $t
    let r = (cr $t end --reason input)
    check-ok $r "end"
    check ($r.stdout | str contains "remote mode off (input)") $"stdout: ($r.stdout)"
    check (not ((flag $t) | path exists)) "flag still there"
    check ((call-at $t "systemctl --user stop cakeos-remote-idle.timer cakeos-remote-hold.service sunshine.service") >= 0) "units not stopped"
    check ((call-at $t "systemctl --no-ask-password stop --no-block cakeos-remote-watch.service") >= 0) "watcher not stopped"
    check ((call-at $t "systemctl suspend") < 0) "suspended"
    let r2 = (cr $t end)
    check-ok $r2 "end again"
    check ($r2.stdout | str contains "not in remote mode") $"stdout: ($r2.stdout)"
}

# status
def test-status [t: record] {
    let n = (cr $t)
    check-ok $n "bare cakeos-remote"
    check ($n.stdout | str contains "remote mode: off") $"stdout: ($n.stdout)"
    check-eq (cr $t status --json | get stdout | from json | get mode) "normal" "mode"

    one-remote $t ((now) - 1000)
    "active\n" | save -f (fake $t "active-cakeos-remote-watch.service")
    check-ok (cr $t start --by nic) "start"
    ^touch -m -d $"@((now) - 300)" (flag $t)
    let s = (cr $t status --json | get stdout | from json)
    check-eq [$s.mode $s.by $s.stream $s.limit_seconds $s.watcher $s.busy] ["remote" "nic" false 120 "active" []] "status"
    check ($s.idle_seconds >= 300 and $s.idle_seconds < 310) $"idle ($s.idle_seconds)"
    let h = (cr $t status)
    check-ok $h "status"
    for want in ["remote mode: on since" "by nic" "idle: 5 of 2 min" "sessions: 7 (pts/3)" "watcher: active" "hold: inactive; the desktop's own idle-suspend"] {
        check ($h.stdout | str contains $want) $"missing `($want)` in:\n($h.stdout)"
    }
    check-eq $s.hold "inactive" "hold"
    "active\n" | save -f (fake $t "active-cakeos-remote-hold.service")
    let h = (cr $t status)
    check ($h.stdout | str contains "hold: active") $"stdout: ($h.stdout)"
}

# Nushell can't call a command by a computed name, so every test is listed here.
def tests [] {
    [
        ['idle-decision truth table' {|t| test-idle-decision-truth-table $t }]
        ['start refuses when not set up' {|t| test-start-refuses-when-not-set-up $t }]
        ['start refuses for another user' {|t| test-start-refuses-for-another-user $t }]
        ['start enters remote mode' {|t| test-start-enters-remote-mode $t }]
        ['start twice exits 0 and keeps since and by' {|t| test-start-twice-exits-0-and-keeps-since-and-by $t }]
        ['start --stream ORs stream and warns without sunshine' {|t| test-start-stream-ors-stream-and-warns-without-sunshine $t }]
        ['start --stream starts sunshine when it exists' {|t| test-start-stream-starts-sunshine-when-it-exists $t }]
        ['start never exits 255' {|t| test-start-never-exits-255 $t }]
        ['start works without XDG_RUNTIME_DIR' {|t| test-start-works-without-xdg-runtime-dir $t }]
        ['start writes the flag after the user units' {|t| test-start-writes-the-flag-after-the-user-units $t }]
        ['failed first start leaves normal mode' {|t| test-failed-first-start-leaves-normal-mode $t }]
        ['failed start in remote mode keeps remote mode' {|t| test-failed-start-in-remote-mode-keeps-remote-mode $t }]
        ["start says when the monitors can't be turned off" {|t| test-start-says-when-the-monitors-can-t-be-turned-off $t }]
        ['keep works without XDG_RUNTIME_DIR and names every job uniquely' {|t| test-keep-works-without-xdg-runtime-dir-and-names-every-job-uniquely $t }]
        ['tick without flag cleans up' {|t| test-tick-without-flag-cleans-up $t }]
        ['tick warns then returns' {|t| test-tick-warns-then-returns $t }]
        ['typing keeps it awake and clears the warning' {|t| test-typing-keeps-it-awake-and-clears-the-warning $t }]
        ['ssh session without a tty counts as active' {|t| test-ssh-session-without-a-tty-counts-as-active $t }]
        ["foreign blocking inhibitor counts, the hold and delay locks don't" {|t| test-foreign-blocking-inhibitor-counts-the-hold-and-delay-locks-don-t $t }]
        ["running keep job counts, a finished one doesn't" {|t| test-running-keep-job-counts-a-finished-one-doesn-t $t }]
        ['moonlight client counts' {|t| test-moonlight-client-counts $t }]
        ['only tailscale ssh sessions are remote' {|t| test-only-tailscale-ssh-sessions-are-remote $t }]
        ['vanished session is skipped' {|t| test-vanished-session-is-skipped $t }]
        ['return refuses outside remote mode' {|t| test-return-refuses-outside-remote-mode $t }]
        ['return --force works outside remote mode' {|t| test-return-force-works-outside-remote-mode $t }]
        ['return detaches into the user manager' {|t| test-return-detaches-into-the-user-manager $t }]
        ['return refuses with a foreign inhibitor, not with one in a remote session' {|t| test-return-refuses-with-a-foreign-inhibitor-not-with-one-in-a-remote-session $t }]
        ['second return while one runs fails cleanly' {|t| test-second-return-while-one-runs-fails-cleanly $t }]
        ['detached return ends sessions in order and sleeps' {|t| test-detached-return-ends-sessions-in-order-and-sleeps $t }]
        ['failed suspend goes back to remote mode' {|t| test-failed-suspend-goes-back-to-remote-mode $t }]
        ['failed forced suspend from normal mode stays normal' {|t| test-failed-forced-suspend-from-normal-mode-stays-normal $t }]
        ['end leaves remote mode' {|t| test-end-leaves-remote-mode $t }]
        ['status' {|t| test-status $t }]
    ]
}

# ---- runner --------------------------------------------------------------------------

def main [filter: string = ""] {
    let tools = (tools-dir)
    let tests = (tests | where {|x| $x.0 | str contains $filter })
    mut failed = []
    for test in $tests {
        let name = $test.0
        let t = (new-env $tools)
        let err = (try { do $test.1 $t; null } catch {|e| $e.msg })
        if $err == null { print $"ok    ($name)" } else {
            print $"FAIL  ($name)\n      ($err | str replace -a "\n" "\n      ")"
            $failed = ($failed | append $name)
        }
        rm -rf $t.tmp
    }
    rm -rf $tools
    print $"\n(($tests | length) - ($failed | length)) passed, ($failed | length) failed"
    if ($failed | is-not-empty) { exit 1 }
}
