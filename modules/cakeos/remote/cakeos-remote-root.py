"""cakeos-remote-root: the root half of remote mode (wol/plan.md §5).

  watch           while the remote flag exists, keep seat0's compositor outputs off; end
                  remote mode on the first physical key press, button, wheel or real
                  pointer motion
  presleep        save the wake counters (before sleep.target)
  resume          after a wake: enter remote mode (NIC wake), end it, or light the monitors
  outputs on|off  the same request by hand
  devices         list the input event nodes and whether the watcher counts them

Root is needed because hecate's IPC socket is 0600 for its owner (the user at the desk, or
`greeter` at the login screen), and an SSH shell has no $HECATE_SOCKET to find it with.
"""
import collections
import contextlib
import glob
import json
import os
import pwd
import select
import socket
import stat
import subprocess
import sys
import time

import evdev
from evdev import ecodes as e

# Substituted by modules/cakeos/mainframe-remote.nix; the environment overrides them (tests).
USER = os.environ.get("CAKEOS_REMOTE_USER", "@user@")
REMOTE = os.environ.get("CAKEOS_REMOTE_BIN", "@remote@")
COUNTERS = os.environ.get("CAKEOS_REMOTE_COUNTERS", "@counters@").split()
DETECT = os.environ.get("CAKEOS_REMOTE_DETECT", "@detect@") == "1"
SLEEPDIR = os.environ.get("CAKEOS_REMOTE_SLEEPDIR", "/run/cakeos-remote-sleep")

# System roots, swapped for temp dirs by the tests.
RUN_USER = "/run/user"
PROC = "/proc"
DEV_INPUT = "/dev/input"
SYS_INPUT = "/sys/class/input"

GRACE = 5.0           # s of input ignored after the watcher starts and after a resume
MOTION = 10           # pointer units ...
MOTION_WINDOW = 1.0   # ... within this many seconds
SCAN = 2.0            # s between input device rescans (hotplug, re-enumeration after resume)
RECHECK = 5.0         # s between checks for a new compositor on seat0
RETRY_MAX = 60.0      # s, longest wait between failed power_off_outputs attempts

WHEELS = {
    e.REL_WHEEL,
    e.REL_HWHEEL,
    getattr(e, "REL_WHEEL_HI_RES", 11),
    getattr(e, "REL_HWHEEL_HI_RES", 12),
}


def log(msg):
    print(msg, file=sys.stderr, flush=True)


def out(*args):
    """Run a command and return its stripped stdout ("" if it can't run)."""
    try:
        res = subprocess.run(args, capture_output=True, text=True, timeout=10)
    except (OSError, subprocess.SubprocessError) as err:
        log(f"{args[0]}: {err}")
        return ""
    return res.stdout.strip()


def run(args, timeout=30):
    """Run a command, log a failure, and say whether it worked."""
    try:
        res = subprocess.run(args, capture_output=True, text=True, timeout=timeout)
    except (OSError, subprocess.SubprocessError) as err:
        log(f"{args[0]}: {err}")
        return False
    if res.returncode != 0:
        log(f"{' '.join(args)}: exit {res.returncode}: {res.stderr.strip()}")
    return res.returncode == 0


def rt():
    return f"{RUN_USER}/{pwd.getpwnam(USER).pw_uid}"


def flag():
    return rt() + "/cakeos-remote"


MARKER = "slept-from-remote"


def marker_dir():
    return rt() + "/cakeos-remote.d"


def take_marker():
    """Remove do-return's marker and say whether it was there.

    The directory belongs to the user, so no symlink is followed: not the directory (that
    would let root delete a file of that name anywhere) and not the marker.
    """
    try:
        fd = os.open(marker_dir(), os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    except OSError:
        return False
    try:
        try:
            st = os.stat(MARKER, dir_fd=fd, follow_symlinks=False)
        except FileNotFoundError:
            return False
        with contextlib.suppress(FileNotFoundError):
            os.unlink(MARKER, dir_fd=fd)
        return stat.S_ISREG(st.st_mode)
    finally:
        os.close(fd)


def touch_flag():
    """New mtime on the flag (a new idle baseline); a symlink is touched itself, never followed."""
    with contextlib.suppress(FileNotFoundError):
        os.utime(flag(), follow_symlinks=False)


# hecate ---------------------------------------------------------------------------------------

def socket_pid(path):
    """hecate binds $XDG_RUNTIME_DIR/hecate.<display>.<pid>.sock (hecate-ipc socket_path)."""
    parts = os.path.basename(path).split(".")
    if len(parts) < 4 or parts[0] != "hecate" or parts[-1] != "sock" or not parts[-2].isdigit():
        return None
    return parts[-2]


def in_session(pid, sid):
    try:
        with open(f"{PROC}/{pid}/cgroup") as f:
            lines = f.read().splitlines()
    except OSError:
        return False
    scope = f"/session-{sid}.scope/"
    return any(scope in line + "/" for line in lines)


def compositor_sockets():
    """seat0's active session -> the IPC sockets of its compositor, best first.

    Sockets of a process inside that session's scope come first, then other live ones; each
    group newest first. A socket whose process is gone is left out.
    """
    sid = out("loginctl", "show-seat", "seat0", "-p", "ActiveSession", "--value")
    if not sid:
        return []
    uid = out("loginctl", "show-session", sid, "-p", "User", "--value")
    if not uid.isdigit():
        return []
    ours, others = [], []
    for sock in glob.glob(f"{RUN_USER}/{uid}/hecate.*.sock"):
        pid = socket_pid(sock)
        if pid is None or not os.path.exists(f"{PROC}/{pid}"):
            continue
        try:
            mtime = os.path.getmtime(sock)
        except OSError:
            continue
        (ours if in_session(pid, sid) else others).append((mtime, sock))
    return [s for _, s in sorted(ours, reverse=True)] + [s for _, s in sorted(others, reverse=True)]


def request(sock, req):
    """One request line, one reply line (hecate-ipc: {"ok": ...} or {"error": "..."})."""
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        s.settimeout(2)
        s.connect(sock)
        s.sendall((json.dumps(req, separators=(",", ":")) + "\n").encode())
        with s.makefile("rb") as f:
            line = f.readline(65536)
    reply = json.loads(line)
    if not isinstance(reply, dict):
        raise ValueError(f"bad reply {line!r}")
    return reply


def hecate_on(sockets, action):
    """Send an action to the first socket that takes it: `hecate msg action <action>`.

    Returns that socket, or None.
    """
    for sock in sockets:
        try:
            reply = request(sock, {"action": {"action": action}})
        except (OSError, ValueError) as err:
            log(f"{action}: {sock}: {err}")
            continue
        if "ok" in reply:
            log(f"{action} via {sock}")
            return sock
        log(f"{action}: {sock}: {reply.get('error', reply)}")
    return None


def hecate(action, tries=10):
    """`hecate_on` seat0's compositor, retrying once a second while there is none."""
    for attempt in range(tries):
        if attempt:
            time.sleep(1)
        sock = hecate_on(compositor_sockets(), action)
        if sock:
            return sock
    log(f"{action}: no compositor on seat0 took it")
    return None


def end_remote(tries=1):
    """Physical input or a plain wake: back to normal mode (state machine #3, #11)."""
    with contextlib.suppress(FileNotFoundError):
        os.unlink(flag())
    hecate("power_on_outputs", tries=tries)
    run(["systemctl", "--user", f"--machine={USER}@", "start", "--no-block", "cakeos-remote-end.service"])


# input ----------------------------------------------------------------------------------------

def physical(path):
    """True unless the node is a uinput device (Sunshine, ydotool).

    Exactly /devices/virtual/input/: uhid devices (BLE keyboards) sit under
    /devices/virtual/misc/uhid/ and are physical [F10]. A node with no sysfs entry yet is
    skipped until the next scan.
    """
    link = os.path.join(SYS_INPUT, os.path.basename(path))
    if not os.path.exists(link):
        return False
    return "/devices/virtual/input/" not in os.path.realpath(link)


class Motion:
    """Pointer travel (|dx| + |dy|) of one device over the last MOTION_WINDOW seconds."""

    def __init__(self):
        self.moves = collections.deque()
        self.total = 0

    def add(self, value, now):
        self.moves.append((now, abs(value)))
        self.total += abs(value)
        while now - self.moves[0][0] > MOTION_WINDOW:
            self.total -= self.moves.popleft()[1]
        return self.total >= MOTION


def is_activity(ev, motion, now):
    if ev.type == e.EV_KEY:
        return ev.value == 1  # presses only: no releases, no autorepeat
    if ev.type == e.EV_REL:
        if ev.code in (e.REL_X, e.REL_Y):
            return motion.add(ev.value, now)
        return ev.code in WHEELS and ev.value != 0
    return False  # EV_ABS (stick drift, tablets hovering), EV_SW, EV_MSC, EV_SYN


class Watcher:
    """The `watch` loop, one `step()` at a time."""

    def __init__(self, mono=time.monotonic, boot=None):
        self.mono = mono
        self.boot = boot or (lambda: time.clock_gettime(time.CLOCK_BOOTTIME))
        now = mono()
        self.slept = self.gap()
        self.grace = now + GRACE
        self.seen = None        # flag mtime that power_off_outputs answers to
        self.pending = False    # outputs-off still to be sent
        self.applied = None     # best socket when power_off_outputs last went through
        self.best = None        # best socket at the last check
        self.failures = 0
        self.retry_at = now
        self.checked = now - RECHECK
        self.scanned = now - SCAN
        self.devs = {}
        self.motion = {}

    def gap(self):
        """CLOCK_BOOTTIME runs on through suspend, CLOCK_MONOTONIC doesn't."""
        return self.boot() - self.mono()

    def scan(self):
        for path in [p for p in self.devs if not os.path.exists(p)]:
            self.drop(self.devs[path])
        for path in sorted(glob.glob(os.path.join(DEV_INPUT, "event*"))):
            if path in self.devs or not physical(path):
                continue
            try:
                dev = evdev.InputDevice(path)
            except OSError:
                continue
            self.devs[path] = dev
            log(f"watching {path}: {dev.name}")

    def drop(self, dev):
        self.devs.pop(dev.path, None)
        self.motion.pop(dev.path, None)
        with contextlib.suppress(OSError):
            dev.close()

    def close(self):
        for dev in list(self.devs.values()):
            self.drop(dev)

    def outputs_off(self, now):
        """Outputs off after every new flag mtime (each `start`), and on a new compositor.

        A new compositor is a restarted greeter or session; without this it would come up
        with its monitors lit (plan §5i).
        """
        if now - self.checked < RECHECK and not (self.pending and now >= self.retry_at):
            return
        self.checked = now
        socks = compositor_sockets()
        best = socks[0] if socks else None
        if best != self.best:
            self.best = best
            if best is not None and best != self.applied:
                self.pending, self.retry_at = True, now
        if not self.pending or now < self.retry_at:
            return
        if hecate_on(socks, "power_off_outputs"):
            self.applied, self.pending, self.failures = best, False, 0
        else:
            self.failures += 1
            self.retry_at = now + min(RETRY_MAX, 2.0 ** self.failures)

    def wait(self, timeout):
        try:
            return select.select(list(self.devs.values()), [], [], timeout)[0]
        except (OSError, ValueError) as err:
            log(f"select: {err}; rescanning")
            self.close()
            self.scanned = self.mono() - SCAN
            return []

    def step(self, timeout=1.0):
        """One pass. False once remote mode is over: the flag is gone, or physical input came."""
        try:
            mtime = os.stat(flag()).st_mtime_ns
        except FileNotFoundError:
            log("flag gone: remote mode is over")
            return False
        now = self.mono()
        if mtime != self.seen:
            self.seen, self.pending, self.retry_at = mtime, True, now
        if now - self.scanned >= SCAN:
            self.scanned = now
            self.scan()
        self.outputs_off(now)

        ready = self.wait(timeout)
        now = self.mono()
        gap = self.gap()
        if gap - self.slept > 1:  # checked before reading, so the wake's own input is ignored
            self.slept = gap
            self.grace = now + GRACE
            log(f"resumed from sleep: ignoring input for {GRACE:.0f} s")
        for dev in ready:
            try:
                events = list(dev.read())
            except BlockingIOError:
                continue
            except OSError:
                self.drop(dev)
                continue
            if now < self.grace:
                continue
            motion = self.motion.setdefault(dev.path, Motion())
            if any(is_activity(ev, motion, now) for ev in events):
                log(f"physical input from {dev.name} ({dev.path}): back to normal mode")
                end_remote()
                return False
        return True


def watch():
    if not os.path.exists(flag()):
        log("not in remote mode")
        return 0
    watcher = Watcher()
    try:
        while watcher.step():
            pass
    finally:
        watcher.close()
    return 0


# sleep and wake -------------------------------------------------------------------------------

def counters():
    res = {}
    for pat in COUNTERS:
        for path in glob.glob(pat):
            with contextlib.suppress(OSError, ValueError), open(path) as f:
                res[path] = int(f.read())
    return res


def decide(before, after, detect, remote, slept_remote):
    """What a wake means (state machine #9 to #13).

    before/after: wake counters from presleep and now (before is None when unknown).
    remote: the flag is still set (Zr). slept_remote: do-return's marker is set.

    After a remote sleep the monitors light unless the NIC is known to have woken the PC,
    detection on or off [F12]: hecate still has its outputs off, and the waking key isn't
    delivered. With detection off a WoL wake lights them too, until the server's `start`
    turns them off again a few seconds later.
    """
    nic = detect and before is not None and any(v > before.get(k, v) for k, v in after.items())
    if nic:
        return "start"
    if remote:
        return "end" if detect else "touch"
    return "lights" if slept_remote else "none"


def presleep():
    os.makedirs(SLEEPDIR, mode=0o700, exist_ok=True)
    found = counters()
    tmp = os.path.join(SLEEPDIR, "counters.json.tmp")
    with open(tmp, "w") as f:
        json.dump(found, f)
    os.replace(tmp, os.path.join(SLEEPDIR, "counters.json"))
    log(f"presleep: counters {found}")
    return 0


def resume():
    saved = os.path.join(SLEEPDIR, "counters.json")
    try:
        with open(saved) as f:
            before = json.load(f)
    except (OSError, ValueError):
        before = None
    if isinstance(before, dict):
        before = {k: v for k, v in before.items() if isinstance(v, int)}
    else:
        before = None
    # Used once: a wake without a presleep must not compare against an older sleep.
    with contextlib.suppress(FileNotFoundError):
        os.unlink(saved)
    after = counters()
    slept_remote = take_marker()
    remote = os.path.lexists(flag())
    what = decide(before, after, DETECT, remote, slept_remote)
    log(f"resume: {what} (detect {DETECT}, remote {remote}, slept from remote {slept_remote})")
    log(f"resume: counters {before} -> {after}")
    if what == "start":
        run(["systemd-run", "--user", f"--machine={USER}@", "--quiet", "--collect", "--wait",
             "--unit=cakeos-remote-nic-start", REMOTE, "start", "--by", "nic"], timeout=120)
    elif what == "touch":
        touch_flag()
    elif what == "end":
        end_remote(tries=3)
    elif what == "lights":
        hecate("power_on_outputs")
    return 0


# by hand --------------------------------------------------------------------------------------

def devices():
    def number(path):
        tail = os.path.basename(path)[len("event"):]
        return int(tail) if tail.isdigit() else -1

    for path in sorted(glob.glob(os.path.join(DEV_INPUT, "event*")), key=number):
        link = os.path.join(SYS_INPUT, os.path.basename(path))
        try:
            dev = evdev.InputDevice(path)
            name = dev.name
            dev.close()
        except OSError as err:
            name = f"? ({err.strerror})"
        kind = "physical" if physical(path) else "virtual"
        print(f"{path}\t{kind}\t{name}\t{os.path.realpath(link)}")
    return 0


USAGE = "usage: cakeos-remote-root watch | presleep | resume | outputs on|off | devices"


def main(argv):
    cmd = argv[1:]
    if cmd == ["watch"]:
        return watch()
    if cmd == ["presleep"]:
        return presleep()
    if cmd == ["resume"]:
        return resume()
    if cmd == ["devices"]:
        return devices()
    if len(cmd) == 2 and cmd[0] == "outputs" and cmd[1] in ("on", "off"):
        return 0 if hecate(f"power_{cmd[1]}_outputs", tries=1) else 1
    print(USAGE, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
