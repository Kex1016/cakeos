#!/usr/bin/env nu
# cakeos-remote: remote mode for the Mainframe PC (wol/plan.md §5)
#
#   cakeos-remote [status [--json]]       what mode the PC is in, and why it is awake
#   cakeos-remote start [--stream] [--by <who>]
#   cakeos-remote end [--reason <why>]
#   cakeos-remote return [--force]        end the remote sessions and sleep (= cakeos-return)
#   cakeos-remote tick                    one idle check; cakeos-remote-idle.timer runs it
#
# Exits 0 on success (`start` included when already in remote mode) and 1 on any error,
# never 255, which the waking server would read as an SSH failure and retry.
# CAKEOS_MAINFRAME_CONF points at another conf file and CAKEOS_REMOTE_ROOT prefixes the
# /proc, /sys and /dev paths read here; both exist for the tests in test_remote.nu.

const SELF = "@self@"

# Tailscale SSH runs a command through `su -l`, which leaves XDG_RUNTIME_DIR unset, and then
# `systemctl --user` / `systemd-run --user` can't reach the user manager. Linger keeps the
# directory there. (The Nix wrapper exports it too; this covers running the script itself.)
if ($env.XDG_RUNTIME_DIR? | is-empty) {
    $env.XDG_RUNTIME_DIR = $"($env.CAKEOS_REMOTE_ROOT? | default '')/run/user/(^id -u | str trim)"
}

def rt [] { $env.XDG_RUNTIME_DIR }
def flag [] { $"(rt)/cakeos-remote" }          # the starship section reads this path
def sdir [] { $"(rt)/cakeos-remote.d" }
def root [] { $env.CAKEOS_REMOTE_ROOT? | default "" }
def now [] { date now | format date "%s" | into int }

# Runs an external that has to succeed. A failure becomes an error (exit 1) carrying its
# stderr, so the script never passes the external's own exit code on.
def --wrapped must [...argv: string] {
    let r = (run-external ...$argv | complete)
    if $r.exit_code != 0 {
        error make --unspanned { msg: $"`($argv | str join ' ')` failed \(exit ($r.exit_code)): ($r.stderr | str trim)" }
    }
    $r.stdout
}
# Runs an external whose failure is expected or harmless.
def --wrapped try-run [...argv: string] { run-external ...$argv | complete }

# /etc/cakeos/mainframe: key=value lines, written by mainframe.nix and mainframe-remote.nix
def conf [] {
    let f = ($env.CAKEOS_MAINFRAME_CONF? | default "/etc/cakeos/mainframe")
    if not ($f | path exists) { return {} }
    open --raw $f | lines | parse -r '^\s*(?<key>[A-Za-z0-9_]+)=(?<value>.*)$'
    | reduce -f {} {|it, acc| $acc | upsert $it.key ($it.value | str trim) }
}
def setup [] {
    let c = (conf)
    if ($c.remote? | default "false") != "true" { error make --unspanned { msg: "remote mode isn't set up on this machine" } }
    let owner = ($c.remote_user? | default "")
    if (^id -un | str trim) != $owner { error make --unspanned { msg: $"remote mode belongs to ($owner)" } }
    $c
}
def limit-seconds [c: record] {
    (try { $c.remote_idle_minutes? | default "30" | into int } catch { 30 }) * 60
}

def login1 [method: string] {
    must busctl --json=short call org.freedesktop.login1 /org/freedesktop/login1 org.freedesktop.login1.Manager $method
    | from json | get data.0
}
# Is pid, or one of its first 8 ancestors, tailscaled? nixpkgs wraps tailscaled, so the
# running binary is .tailscaled-wrapped, whose comm the kernel cuts to ".tailscaled-wra";
# argv[0] keeps the plain name (makeWrapper's exec -a).
def from-tailscaled [pid: int] {
    mut p = $pid
    for _ in 0..8 {
        if $p <= 1 { return false }
        let st = (try { open --raw $"(root)/proc/($p)/status" | lines } catch { [] })
        if ($st | is-empty) { return false }
        let name = ($st | where ($it starts-with "Name:") | get 0? | default "" | str replace "Name:" "" | str trim)
        if $name in ["tailscaled", ".tailscaled-wra"] { return true }
        let argv0 = (try { open --raw $"(root)/proc/($p)/cmdline" | split row (char nul) | get 0? | default "" } catch { "" })
        if ($argv0 | path basename) == "tailscaled" { return true }
        $p = (try { $st | where ($it starts-with "PPid:") | get 0 | str replace "PPid:" "" | str trim | into int } catch { 0 })
    }
    false
}
def session-props [id: string] {
    let r = (try-run loginctl show-session $id -p Id -p Class -p State -p TTY -p Leader)
    if $r.exit_code != 0 { return null }           # it ended since ListSessions
    let p = ($r.stdout | lines | parse -r '^(?<key>[A-Za-z]+)=(?<value>.*)$'
        | reduce -f {} {|it, acc| $acc | upsert $it.key $it.value })
    # loginctl may leave out empty properties (a session without a TTY)
    {
        Id: ($p.Id? | default $id)
        Class: ($p.Class? | default "")
        State: ($p.State? | default "")
        TTY: ($p.TTY? | default "")
        Leader: (try { $p.Leader? | default "0" | into int } catch { 0 })
    }
}
# Tailscale SSH sessions of this user: class user, no seat, not closing, leader under tailscaled
def remote-sessions [] {
    let uid = (^id -u | str trim | into int)
    login1 ListSessions
    | where {|s| ($s.1 | into int) == $uid and $s.3 == "" }
    | each {|s| session-props ($s.0 | into string) }
    | compact
    | where {|p| $p.Class == "user" and $p.State != "closing" and (from-tailscaled $p.Leader) }
}
# logind's ListInhibitors: a(ssssuu) what, who, why, mode, uid, pid. Skips the hold.
def blocking-inhibitors [] {
    login1 ListInhibitors
    | each {|i| { what: $i.0, who: $i.1, why: $i.2, mode: $i.3, uid: $i.4, pid: $i.5 } }
    | where {|i| $i.mode == "block" and ("sleep" in ($i.what | split row ":")) and $i.who != "cakeos-remote" }
}
def populated [unit: string] {
    let r = (try-run systemctl --user show $unit -p ControlGroup --value)
    let cg = ($r.stdout | str trim)
    if $r.exit_code != 0 or $cg == "" { return false }
    try { open --raw $"(root)/sys/fs/cgroup($cg)/cgroup.events" | str contains "populated 1" } catch { false }
}
def keep-units [] {
    let r = (try-run systemctl --user list-units "keep-*.service" --all --plain --no-legend)
    if $r.exit_code != 0 { return [] }
    $r.stdout | lines
    | each {|l| $l | str trim | split row -r '\s+' | where ($it =~ '^keep-.*\.service$') | get 0? }
    | compact
}
def live-keeps [] { keep-units | where {|u| populated $u } }
def moonlight-connected [] {            # §8b.4: Sunshine captured a virtual output in the last 90 s
    (which cakeos-stream-active | is-not-empty) and ((try-run cakeos-stream-active).exit_code == 0)
}
def tty-atime [tty: string] {
    try { must stat -c %X $"(root)/dev/($tty)" | str trim | into int } catch { 0 }
}
def flag-mtime [] {
    try { must stat -c %Y (flag) | str trim | into int } catch { 0 }
}
def activity [] {
    let s = (remote-sessions)
    let ttys = ($s | where TTY != "" | get TTY)
    {
        sessions: $s
        ttys: $ttys
        typed: ($ttys | each {|t| tty-atime $t } | append 0 | math max)
        reasons: ([]
            | append ($s | where TTY == "" | each {|x| $"ssh command, session ($x.Id)" })
            | append (blocking-inhibitors | each {|i| $"($i.who): ($i.why)" })
            | append (live-keeps | each {|u| $"keep: ($u)" })
            | append (if (moonlight-connected) { ["moonlight"] } else { [] }))
    }
}
def tell [ttys: list<string>, msg: string] {
    for t in $ttys { try { $"\r\n($msg)\r\n" | save --append --raw $"(root)/dev/($t)" } }
}
# none | warn | return. A return needs the warning to have gone out at least 50 s earlier.
def idle-decision [now: int, last: int, limit: int, warned: any] {
    let idle = $now - $last
    if $idle >= $limit and $warned != null and ($now - $warned) >= 50 {
        "return"
    } else if $idle >= ($limit - 60) and $warned == null {
        "warn"
    } else {
        "none"
    }
}
def read-int [f: string] { try { open --raw $f | str trim | into int } catch { null } }
def read-flag [] { try { open --raw (flag) | from json } catch { null } }

def cleanup [] {
    try-run systemctl --user stop cakeos-remote-idle.timer cakeos-remote-hold.service sunshine.service | ignore
    rm -f (flag) $"(sdir)/warned" $"(sdir)/last-activity"
}
# Runs inside the user manager (the idle service, or the transient cakeos-remote-return),
# never inside an SSH session, which it is about to end [F4].
def do-return [reason: string] {
    let was_remote = ((flag) | path exists)
    let s = (remote-sessions)
    mkdir (sdir)
    touch $"(sdir)/slept-from-remote"
    tell ($s | where TTY != "" | get TTY) $"cakeos: going to sleep \(($reason))."
    try-run systemctl --user stop cakeos-remote-idle.timer sunshine.service | ignore
    rm -f (flag) $"(sdir)/warned" $"(sdir)/last-activity"
    for x in $s { try-run loginctl terminate-session $x.Id | ignore }
    try-run systemctl --user stop cakeos-remote-hold.service | ignore
    sleep 1sec
    let r = (try-run systemctl suspend)
    if $r.exit_code != 0 {
        print -e $"suspend failed: ($r.stderr | str trim)"
        rm -f $"(sdir)/slept-from-remote"
        # Back into remote mode, so the idle timer tries again instead of leaving the PC
        # awake behind dark monitors. A forced return from normal mode just stays normal.
        if $was_remote { main start --by retry }
        error make --unspanned { msg: "suspend failed" }
    }
}

# Remote mode for the Mainframe PC: monitors off, SSH only, sleeps when idle. Same as `status`.
def main [] { main status }

# Enter remote mode, or reset its idle timer when already in it (exits 0 either way).
def "main start" [--stream, --by: string = "ssh"] {
    let c = (setup)
    mkdir (sdir)
    let prev = (read-flag)
    try {
        # The user units first and the flag after them, so a start that can't reach the user
        # manager doesn't leave the flag behind with nothing acting on it.
        must systemctl --user start cakeos-remote-hold.service cakeos-remote-idle.timer | ignore
        { since: ($prev.since? | default (now)), by: ($prev.by? | default $by), stream: (($prev.stream? | default false) or $stream) }
        | to json -r | save -f $"(flag).tmp"
        mv -f $"(flag).tmp" (flag)                 # new mtime = new idle baseline [F6]
        rm -f $"(sdir)/warned"
        # The watcher exits at once without the flag, so it comes after it.
        must systemctl --no-ask-password start --no-block cakeos-remote-watch.service | ignore
        if $stream {
            if (try-run systemctl --user cat sunshine.service).exit_code == 0 {
                must systemctl --user start sunshine.service | ignore
            } else {
                print -e "streaming isn't set up yet (plan §8)"
            }
        }
    } catch {|e|
        # A failed first start goes back to normal mode; an earlier remote mode stays as it was.
        if $prev == null {
            rm -f (flag) $"(flag).tmp"
            try-run systemctl --user stop cakeos-remote-idle.timer cakeos-remote-hold.service sunshine.service | ignore
        }
        error make --unspanned { msg: $e.msg }
    }
    let desktop = ($c.remote_desktop? | default "hecate")
    if $desktop != "hecate" {
        print -e $"the monitors stay on: only hecate can turn them off remotely \(this desktop is ($desktop))"
    }
    print (if $prev == null { "remote mode on" } else { "already in remote mode; idle timer reset" })
}

# One idle check: warn the remote sessions, or end them and sleep (cakeos-remote-idle.timer).
def "main tick" [] {
    let c = (setup)
    if not ((flag) | path exists) { cleanup; return }
    mkdir (sdir)
    let limit = (limit-seconds $c)
    let a = (activity)
    let t = (now)
    let prev = (read-int $"(sdir)/last-activity" | default 0)
    let last = (if ($a.reasons | is-empty) { [$prev (flag-mtime) $a.typed] | math max } else { $t })
    $last | into string | save -f $"(sdir)/last-activity"
    let warned = (read-int $"(sdir)/warned")
    match (idle-decision $t $last $limit $warned) {
        "warn" => {
            $t | into string | save -f $"(sdir)/warned"
            tell $a.ttys "cakeos: idle; this PC goes to sleep in 60 s. Type anything, or use awake/keep."
        }
        "return" => { do-return "idle" }
        _ => { if ($t - $last) < ($limit - 60) { rm -f $"(sdir)/warned" } }
    }
}

# Leave remote mode and stay awake (physical input does this through cakeos-remote-end).
def "main end" [--reason: string = "manual"] {
    setup | ignore
    let was_remote = ((flag) | path exists)
    cleanup
    try-run systemctl --no-ask-password stop --no-block cakeos-remote-watch.service | ignore
    print (if $was_remote { $"remote mode off \(($reason))" } else { "not in remote mode" })
}

# End the remote sessions and put the PC to sleep (cakeos-return).
def "main return" [--force, --detached, --reason: string = "manual"] {
    setup | ignore
    if $detached { do-return $reason; return }
    if not ((flag) | path exists) and not $force {
        error make --unspanned { msg: "not in remote mode; use `cakeos-return --force`" }
    }
    # Inhibitors held inside a remote session end with it; anything else would block the
    # suspend, and --force doesn't override that [F9].
    let ids = (remote-sessions | get Id)
    let foreign = (blocking-inhibitors | where {|i|
        let cg = (try { open --raw $"(root)/proc/($i.pid)/cgroup" } catch { "" })
        not ($ids | any {|id| $cg | str contains $"/session-($id).scope" }) })
    if ($foreign | is-not-empty) {
        $foreign | each {|i| print -e $"held awake by ($i.who): ($i.why) \(pid ($i.pid))" } | ignore
        error make --unspanned { msg: "stop those first" }
    }
    let keeps = (live-keeps)
    if ($keeps | is-not-empty) {
        print -e $"still running, paused while asleep: ($keeps | str join ', ')"
    }
    print "Ending remote sessions; the PC goes to sleep."
    # The fixed unit name keeps a second return from running at the same time.
    let r = (try-run systemd-run --user --quiet --collect --unit=cakeos-remote-return $SELF return --detached --reason $reason)
    if $r.exit_code != 0 {
        error make --unspanned { msg: $"couldn't start the return \(already running?): ($r.stderr | str trim)" }
    }
}

# Show the mode, idle time, what keeps the PC awake and the remote sessions.
def "main status" [--json] {
    let c = (conf)
    if ($c.remote? | default "false") != "true" { error make --unspanned { msg: "remote mode isn't set up on this machine" } }
    let limit = (limit-seconds $c)
    let f = (read-flag)
    let watcher = ((try-run systemctl is-active cakeos-remote-watch.service).stdout | str trim)
    let st = if $f == null {
        { mode: "normal", since: null, by: null, stream: false, idle_seconds: null, limit_seconds: $limit, busy: [], sessions: [], watcher: $watcher, hold: null }
    } else {
        let a = (activity)
        let prev = (read-int $"(sdir)/last-activity" | default 0)
        let last = ([$prev (flag-mtime) $a.typed] | math max)
        {
            mode: "remote"
            since: ($f.since? | default null)
            by: ($f.by? | default null)
            stream: ($f.stream? | default false)
            idle_seconds: (if ($a.reasons | is-empty) { [((now) - $last) 0] | math max } else { 0 })
            limit_seconds: $limit
            busy: $a.reasons
            sessions: ($a.sessions | each {|x| { id: $x.Id, tty: $x.TTY } })
            watcher: $watcher
            hold: ((try-run systemctl --user is-active cakeos-remote-hold.service).stdout | str trim)
        }
    }
    if $json { return ($st | to json) }
    if $st.mode == "normal" {
        print $"remote mode: off \(watcher ($st.watcher))"
        return
    }
    let since = (try { $st.since * 1_000_000_000 | into datetime | date to-timezone local | format date "%Y-%m-%d %H:%M" } catch { "?" })
    print $"remote mode: on since ($since), by ($st.by)(if $st.stream { ', streaming' } else { '' })"
    print $"idle: ($st.idle_seconds // 60) of ($limit // 60) min(if ($st.busy | is-empty) { '' } else { $', kept awake by ($st.busy | str join "; ")' })"
    let ss = ($st.sessions | each {|x| $"($x.id) \((if $x.tty == '' { 'no tty' } else { $x.tty }))" })
    print $"sessions: (if ($ss | is-empty) { 'none' } else { $ss | str join ', ' })"
    print $"watcher: ($st.watcher)"
    if $st.hold == "active" {
        print "hold: active"
    } else {
        print $"hold: ($st.hold); the desktop's own idle-suspend can still put the PC to sleep \(systemctl --user status cakeos-remote-hold)"
    }
}
