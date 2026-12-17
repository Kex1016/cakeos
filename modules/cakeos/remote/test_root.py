"""Tests for cakeos-remote-root.py (wol/plan.md §5j.3).

    python3 -I -m unittest discover -s modules/cakeos/remote -p test_root.py

No root, no /dev/input, no python-evdev needed: evdev is a stub, and /run/user, /proc,
/dev/input and /sys/class/input are temp dirs. hecate is a socketserver that speaks its IPC.
"""
import collections
import contextlib
import errno
import importlib.util
import io
import itertools
import json
import os
import pwd
import shutil
import socketserver
import sys
import tempfile
import threading
import types
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
ME = pwd.getpwuid(os.getuid()).pw_name
UID = str(os.getuid())

Ev = collections.namedtuple("Ev", "type code value")
CODES = dict(
    EV_SYN=0, EV_KEY=1, EV_REL=2, EV_ABS=3, EV_MSC=4, EV_SW=5,
    REL_X=0, REL_Y=1, REL_HWHEEL=6, REL_DIAL=7, REL_WHEEL=8, REL_WHEEL_HI_RES=11, REL_HWHEEL_HI_RES=12,
    ABS_X=0, KEY_A=30, BTN_LEFT=272, SW_LID=0, MSC_SCAN=4,
)  # the real values (python-evdev 1.9.3)
C = types.SimpleNamespace(**CODES)


class FakeDevice:
    """An evdev.InputDevice: a pipe for select(), and a queue of events."""

    registry = {}

    def __init__(self, path, name):
        self.path, self.name = path, name
        self.r, self.w = os.pipe()
        os.set_blocking(self.r, False)
        self.queue, self.gone, self.closed = [], False, False
        FakeDevice.registry[path] = self

    @classmethod
    def open(cls, path):
        dev = cls.registry.get(path)
        if dev is None or dev.gone:
            raise OSError(errno.ENOENT, "No such file or directory", path)
        dev.closed = False
        return dev

    def fileno(self):
        return self.r

    def push(self, *events):
        self.queue.extend(events)
        os.write(self.w, b"x")

    def read(self):
        with contextlib.suppress(BlockingIOError):
            os.read(self.r, 4096)
        if self.gone:
            raise OSError(errno.ENODEV, "No such device")
        if not self.queue:
            raise BlockingIOError(errno.EAGAIN, "Resource temporarily unavailable")
        events, self.queue = self.queue, []
        return iter(events)

    def close(self):
        self.closed = True

    def destroy(self):
        for fd in (self.r, self.w):
            with contextlib.suppress(OSError):
                os.close(fd)


def load():
    evdev = types.ModuleType("evdev")
    ecodes = types.ModuleType("evdev.ecodes")
    for k, v in CODES.items():
        setattr(ecodes, k, v)
    evdev.ecodes = ecodes
    evdev.InputDevice = FakeDevice.open
    sys.modules["evdev"] = evdev
    sys.modules["evdev.ecodes"] = ecodes
    env = {"CAKEOS_REMOTE_USER": ME, "CAKEOS_REMOTE_BIN": "/nix/store/x-cakeos-remote/bin/cakeos-remote",
           "CAKEOS_REMOTE_COUNTERS": "", "CAKEOS_REMOTE_DETECT": "0"}
    with mock.patch.dict(os.environ, env):
        spec = importlib.util.spec_from_file_location("cakeos_remote_root", os.path.join(HERE, "cakeos-remote-root.py"))
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
    return mod


R = load()


class Clock:
    def __init__(self):
        self.mono, self.boot = 1000.0, 5000.0

    def advance(self, dt, suspended=0.0):
        self.mono += dt
        self.boot += dt + suspended


class FakeHecate:
    """hecate's IPC socket: newline-delimited JSON, one reply line per request."""

    def __init__(self, path, reply=None):
        self.lines, self.reply = [], reply or {"ok": {}}
        outer = self

        class Handler(socketserver.StreamRequestHandler):
            def handle(self):
                for line in self.rfile:
                    outer.lines.append(line)
                    self.wfile.write((json.dumps(outer.reply) + "\n").encode())

        self.server = socketserver.ThreadingUnixStreamServer(path, Handler)
        self.thread = threading.Thread(target=self.server.serve_forever, args=(0.05,), daemon=True)
        self.thread.start()

    def actions(self):
        return [json.loads(line)["action"]["action"] for line in self.lines]

    def stop(self):
        self.server.shutdown()
        self.server.server_close()


class Base(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="crr")
        self.addCleanup(shutil.rmtree, self.tmp, True)
        for d in ("run/" + UID + "/cakeos-remote.d", "proc", "dev/input", "sys/class/input", "sleep"):
            os.makedirs(self.path(d))
        roots = dict(RUN_USER=self.path("run"), PROC=self.path("proc"), DEV_INPUT=self.path("dev/input"),
                     SYS_INPUT=self.path("sys/class/input"), SLEEPDIR=self.path("sleep"),
                     USER=ME, COUNTERS=[], DETECT=False)
        for k, v in roots.items():
            p = mock.patch.object(R, k, v)
            p.start()
            self.addCleanup(p.stop)
        self.session = "2"
        self.loginctl = []
        p = mock.patch.object(R, "out", self.fake_out)
        p.start()
        self.addCleanup(p.stop)
        self.ran = []
        p = mock.patch.object(R, "run", lambda args, timeout=30: self.ran.append(list(args)) or True)
        p.start()
        self.addCleanup(p.stop)
        p = mock.patch.object(R, "log", lambda msg: None)
        p.start()
        self.addCleanup(p.stop)
        self.servers = []
        self.addCleanup(self.stop_servers)
        FakeDevice.registry = {}
        self.addCleanup(lambda: [d.destroy() for d in FakeDevice.registry.values()])

    def path(self, *parts):
        return os.path.join(self.tmp, *parts)

    def fake_out(self, *args):
        self.loginctl.append(args)
        if args[:3] == ("loginctl", "show-seat", "seat0"):
            return self.session
        if args[:2] == ("loginctl", "show-session"):
            return UID
        return ""

    def stop_servers(self):
        for s in self.servers:
            s.stop()

    def process(self, pid, cgroup):
        os.makedirs(self.path("proc", str(pid)), exist_ok=True)
        with open(self.path("proc", str(pid), "cgroup"), "w") as f:
            f.write(f"0::{cgroup}\n")

    def compositor(self, pid, session="2", mtime=None, reply=None, listen=True):
        """A hecate of seat0's user: its process in session-<session>.scope, and its socket."""
        self.process(pid, f"/user.slice/user-{UID}.slice/session-{session}.scope")
        sock = self.path("run", UID, f"hecate.wayland-1.{pid}.sock")
        if listen:
            server = FakeHecate(sock, reply)
            self.servers.append(server)
        else:
            open(sock, "w").close()
            server = None
        if mtime is not None:
            os.utime(sock, (mtime, mtime))
        return server

    def flag_path(self):
        return self.path("run", UID, "cakeos-remote")

    def set_flag(self, mtime=None):
        with open(self.flag_path(), "w") as f:
            f.write('{"since": 1, "by": "ssh", "stream": false}')
        if mtime is not None:
            os.utime(self.flag_path(), (mtime, mtime))

    def device(self, n, kind, name=None):
        sysdev = {
            "usb": f"devices/pci0000:00/0000:00:14.0/usb1/1-2/1-2:1.0/0003:046D:C52B.0001/input/input{n}/event{n}",
            "pci": f"devices/platform/i8042/serio0/input/input{n}/event{n}",
            "uinput": f"devices/virtual/input/input{n}/event{n}",
            "uhid": f"devices/virtual/misc/uhid/0005:054C:0CE6.0003/input/input{n}/event{n}",
        }[kind]
        os.makedirs(self.path("sys", sysdev))
        os.symlink(self.path("sys", sysdev), self.path("sys/class/input", f"event{n}"))
        node = self.path("dev/input", f"event{n}")
        open(node, "w").close()
        return FakeDevice(node, name or f"{kind} {n}")

    def end_unit_started(self):
        return ["systemctl", "--user", f"--machine={ME}@", "start", "--no-block", "cakeos-remote-end.service"] in self.ran


class Decide(unittest.TestCase):
    # (detect, before known, a counter rose, flag set, marker set) -> result, from plan §5a
    TABLE = {}
    for _b, _r, _s in itertools.product((True, False), repeat=3):
        TABLE[(False, _b, _r, True, _s)] = "touch"     # #13: detection off, flag set
        TABLE[(False, _b, _r, False, _s)] = "lights" if _s else "none"  # #13, F12 without detection
        TABLE[(True, False, _r, True, _s)] = "end"     # #11: no counters saved: not a NIC wake
        TABLE[(True, False, _r, False, _s)] = "lights" if _s else "none"  # #12
    for _f, _s in itertools.product((True, False), repeat=2):
        TABLE[(True, True, True, _f, _s)] = "start"   # #9, #10
    TABLE[(True, True, False, True, True)] = "end"     # #11
    TABLE[(True, True, False, True, False)] = "end"    # #11
    TABLE[(True, True, False, False, True)] = "lights"  # #12 [F12]
    TABLE[(True, True, False, False, False)] = "none"  # plain wake from normal mode

    def test_full_truth_table(self):
        self.assertEqual(len(self.TABLE), 32)
        for (detect, known, rose, remote, slept), want in self.TABLE.items():
            before = {"/a": 5, "/b": 7} if known else None
            after = {"/a": 6 if rose else 5, "/b": 7}
            with self.subTest(detect=detect, known=known, rose=rose, remote=remote, slept=slept):
                self.assertEqual(R.decide(before, after, detect, remote, slept), want)

    def test_only_a_rise_of_a_known_counter_counts(self):
        self.assertEqual(R.decide({"/a": 5}, {"/a": 5, "/new": 9}, True, False, False), "none")
        self.assertEqual(R.decide({"/a": 5}, {"/a": 4}, True, False, False), "none")
        self.assertEqual(R.decide({"/a": 5}, {}, True, True, False), "end")
        self.assertEqual(R.decide({}, {"/a": 1}, True, False, False), "none")
        self.assertEqual(R.decide({"/a": 5, "/b": 1}, {"/a": 5, "/b": 2}, True, False, False), "start")


class Activity(unittest.TestCase):
    def test_keys(self):
        m = R.Motion()
        self.assertTrue(R.is_activity(Ev(C.EV_KEY, C.KEY_A, 1), m, 0))
        self.assertFalse(R.is_activity(Ev(C.EV_KEY, C.KEY_A, 0), m, 0))   # release
        self.assertFalse(R.is_activity(Ev(C.EV_KEY, C.KEY_A, 2), m, 0))   # autorepeat
        self.assertTrue(R.is_activity(Ev(C.EV_KEY, C.BTN_LEFT, 1), m, 0))

    def test_motion_threshold(self):
        m = R.Motion()
        self.assertFalse(R.is_activity(Ev(C.EV_REL, C.REL_X, 3), m, 0.0))
        self.assertFalse(R.is_activity(Ev(C.EV_REL, C.REL_Y, -3), m, 0.3))
        self.assertFalse(R.is_activity(Ev(C.EV_REL, C.REL_X, -3), m, 0.6))
        self.assertTrue(R.is_activity(Ev(C.EV_REL, C.REL_X, 1), m, 0.9))   # 10 within 1 s

    def test_motion_spread_out_never_counts(self):
        m = R.Motion()
        for i in range(50):  # a 1-unit jitter every 0.3 s: at most 4 per second
            self.assertFalse(R.is_activity(Ev(C.EV_REL, C.REL_X, 1), m, i * 0.3))

    def test_one_big_move(self):
        self.assertTrue(R.is_activity(Ev(C.EV_REL, C.REL_Y, -40), R.Motion(), 0))

    def test_wheels(self):
        m = R.Motion()
        for code in (C.REL_WHEEL, C.REL_HWHEEL, C.REL_WHEEL_HI_RES, C.REL_HWHEEL_HI_RES):
            self.assertTrue(R.is_activity(Ev(C.EV_REL, code, -1), m, 0))
            self.assertFalse(R.is_activity(Ev(C.EV_REL, code, 0), m, 0))
        self.assertFalse(R.is_activity(Ev(C.EV_REL, C.REL_DIAL, 5), m, 0))

    def test_other_types_ignored(self):
        m = R.Motion()
        for ev in (Ev(C.EV_ABS, C.ABS_X, 30000), Ev(C.EV_SW, C.SW_LID, 1), Ev(C.EV_MSC, C.MSC_SCAN, 458756),
                   Ev(C.EV_SYN, 0, 0)):
            self.assertFalse(R.is_activity(ev, m, 0))


class Physical(Base):
    def test_kinds(self):
        self.device(3, "usb")
        self.device(4, "pci")
        self.device(20, "uinput")
        self.device(21, "uhid")
        node = lambda n: self.path("dev/input", f"event{n}")  # noqa: E731
        self.assertTrue(R.physical(node(3)))
        self.assertTrue(R.physical(node(4)))
        self.assertFalse(R.physical(node(20)))   # uinput: Sunshine, ydotool
        self.assertTrue(R.physical(node(21)))    # uhid BLE keyboard [F10]
        self.assertFalse(R.physical(node(99)))   # no sysfs entry yet

    def test_devices_listing(self):
        self.device(3, "usb", "Logitech USB Receiver")
        self.device(20, "uinput", "ydotoold virtual device")
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            self.assertEqual(R.devices(), 0)
        rows = [line.split("\t") for line in buf.getvalue().splitlines()]
        self.assertEqual([(os.path.basename(r[0]), r[1], r[2]) for r in rows],
                         [("event3", "physical", "Logitech USB Receiver"),
                          ("event20", "virtual", "ydotoold virtual device")])


class Sockets(Base):
    def test_session_scope_first_then_newest(self):
        self.compositor(100, session="2", mtime=1000, listen=False)
        self.compositor(200, session="7", mtime=3000, listen=False)   # another session: fallback
        self.compositor(300, session="2", mtime=2000, listen=False)
        names = [os.path.basename(s) for s in R.compositor_sockets()]
        self.assertEqual(names, ["hecate.wayland-1.300.sock", "hecate.wayland-1.100.sock",
                                 "hecate.wayland-1.200.sock"])

    def test_session_ids_are_not_prefixes(self):
        self.session = "1"
        self.compositor(100, session="12", mtime=2000, listen=False)
        self.compositor(200, session="1", mtime=1000, listen=False)
        self.assertEqual(os.path.basename(R.compositor_sockets()[0]), "hecate.wayland-1.200.sock")

    def test_dead_and_malformed_left_out(self):
        self.compositor(100, listen=False)
        shutil.rmtree(self.path("proc", "100"))               # crashed: stale socket
        for name in ("hecate.sock", "hecate.wayland-1.abc.sock", "other.wayland-1.5.sock"):
            open(self.path("run", UID, name), "w").close()
        self.assertEqual(R.compositor_sockets(), [])

    def test_no_active_session(self):
        self.session = ""
        self.compositor(100, listen=False)
        self.assertEqual(R.compositor_sockets(), [])
        self.assertEqual(len(self.loginctl), 1)


class Protocol(Base):
    def test_request_line(self):
        hc = self.compositor(100)
        self.assertTrue(R.hecate("power_off_outputs", tries=1))
        self.assertEqual(hc.lines, [b'{"action":{"action":"power_off_outputs"}}\n'])

    def test_error_reply_falls_through(self):
        bad = self.compositor(100, mtime=2000, reply={"error": "invalid action: nope"})
        good = self.compositor(200, mtime=1000)
        took = R.hecate("power_on_outputs", tries=1)
        self.assertEqual(os.path.basename(took), "hecate.wayland-1.200.sock")
        self.assertEqual((bad.actions(), good.actions()), (["power_on_outputs"], ["power_on_outputs"]))

    def test_refused_socket_skipped(self):
        self.compositor(100, mtime=2000, listen=False)  # file left behind, nobody listening
        good = self.compositor(200, mtime=1000)
        self.assertTrue(R.hecate("power_off_outputs", tries=1))
        self.assertEqual(good.actions(), ["power_off_outputs"])

    def test_retries_then_gives_up(self):
        with mock.patch.object(R.time, "sleep") as sleep:
            self.assertIsNone(R.hecate("power_off_outputs", tries=3))
        self.assertEqual(sleep.call_count, 2)


class Watch(Base):
    def setUp(self):
        super().setUp()
        self.clock = Clock()
        self.hc = self.compositor(100)
        self.set_flag()
        self.kbd = self.device(3, "usb", "keyboard")

    def watcher(self):
        w = R.Watcher(mono=lambda: self.clock.mono, boot=lambda: self.clock.boot)
        self.addCleanup(w.close)
        return w

    def past_grace(self, w):
        self.assertTrue(w.step(0))
        self.clock.advance(R.GRACE + 0.1)

    def test_outputs_off_then_key_after_grace_ends_remote(self):
        w = self.watcher()
        self.assertTrue(w.step(0))
        self.assertEqual(self.hc.actions(), ["power_off_outputs"])
        self.kbd.push(Ev(C.EV_KEY, C.KEY_A, 1))
        self.clock.advance(1)
        self.assertTrue(w.step(0))                       # inside the 5 s grace
        self.clock.advance(R.GRACE)
        self.kbd.push(Ev(C.EV_KEY, C.KEY_A, 1))
        self.assertFalse(w.step(0))
        self.assertFalse(os.path.exists(self.flag_path()))
        self.assertEqual(self.hc.actions(), ["power_off_outputs", "power_on_outputs"])
        self.assertTrue(self.end_unit_started())

    def test_releases_repeats_and_small_motion_keep_remote(self):
        mouse = self.device(4, "usb", "mouse")
        w = self.watcher()
        self.past_grace(w)
        self.kbd.push(Ev(C.EV_KEY, C.KEY_A, 0), Ev(C.EV_KEY, C.KEY_A, 2), Ev(C.EV_ABS, C.ABS_X, 7))
        mouse.push(Ev(C.EV_REL, C.REL_X, 1), Ev(C.EV_REL, C.REL_Y, 1))
        self.assertTrue(w.step(0))
        self.clock.advance(2)                            # outside the 1 s window
        mouse.push(*[Ev(C.EV_REL, C.REL_X, 1)] * 9)
        self.assertTrue(w.step(0))
        self.assertTrue(os.path.exists(self.flag_path()))
        mouse.push(Ev(C.EV_REL, C.REL_X, -1))           # the 10th unit within 1 s
        self.assertFalse(w.step(0))

    def test_virtual_devices_not_watched(self):
        pad = self.device(20, "uinput", "Sunshine X-Box One (virtual) pad")
        ble = self.device(21, "uhid", "BLE keyboard")
        w = self.watcher()
        self.past_grace(w)
        self.assertNotIn(pad.path, w.devs)
        self.assertIn(ble.path, w.devs)
        pad.push(Ev(C.EV_KEY, C.KEY_A, 1))
        self.assertTrue(w.step(0))
        ble.push(Ev(C.EV_KEY, C.KEY_A, 1))
        self.assertFalse(w.step(0))

    def test_new_flag_mtime_asserts_outputs_off_again(self):
        w = self.watcher()
        self.assertTrue(w.step(0))
        st = os.stat(self.flag_path())
        os.utime(self.flag_path(), ns=(st.st_atime_ns, st.st_mtime_ns + 1_000_000))   # `start` again
        self.clock.advance(0.5)
        self.assertTrue(w.step(0))
        self.assertEqual(self.hc.actions(), ["power_off_outputs", "power_off_outputs"])

    def test_flag_removed_ends_quietly(self):
        w = self.watcher()
        self.assertTrue(w.step(0))
        os.unlink(self.flag_path())                      # `cakeos-remote end`, or do-return
        self.assertFalse(w.step(0))
        self.assertEqual(self.hc.actions(), ["power_off_outputs"])
        self.assertEqual(self.ran, [])

    def test_resume_restarts_grace_before_reading(self):
        w = self.watcher()
        self.past_grace(w)
        self.assertTrue(w.step(0))
        self.clock.advance(1, suspended=3600)
        self.kbd.push(Ev(C.EV_KEY, C.KEY_A, 1))         # the wake's own key press
        self.assertTrue(w.step(0))
        self.clock.advance(R.GRACE - 1)
        self.kbd.push(Ev(C.EV_KEY, C.KEY_A, 1))
        self.assertTrue(w.step(0))
        self.clock.advance(1.1)
        self.kbd.push(Ev(C.EV_KEY, C.KEY_A, 1))
        self.assertFalse(w.step(0))

    def test_unplug_and_replug(self):
        w = self.watcher()
        self.past_grace(w)
        self.kbd.gone = True
        self.kbd.push()
        self.assertTrue(w.step(0))                       # read fails: dropped
        self.assertNotIn(self.kbd.path, w.devs)
        self.kbd.gone = False
        self.clock.advance(R.SCAN)
        self.assertTrue(w.step(0))                       # rescanned
        self.assertIn(self.kbd.path, w.devs)
        os.unlink(self.kbd.path)
        self.clock.advance(R.SCAN)
        self.assertTrue(w.step(0))
        self.assertNotIn(self.kbd.path, w.devs)

    def test_new_compositor_gets_outputs_off(self):
        w = self.watcher()
        self.assertTrue(w.step(0))
        st = os.stat(self.path("run", UID, "hecate.wayland-1.100.sock"))
        greeter = self.compositor(300, mtime=st.st_mtime + 10)   # greeter restarted
        self.clock.advance(1)
        self.assertTrue(w.step(0))
        self.assertEqual(greeter.actions(), [])          # checked every RECHECK s
        self.clock.advance(R.RECHECK)
        self.assertTrue(w.step(0))
        self.assertEqual(greeter.actions(), ["power_off_outputs"])
        self.clock.advance(R.RECHECK)
        self.assertTrue(w.step(0))
        self.assertEqual(greeter.actions(), ["power_off_outputs"])   # once
        self.assertEqual(self.hc.actions(), ["power_off_outputs"])

    def test_no_compositor_yet_retries_with_backoff(self):
        self.hc.stop()
        self.servers.remove(self.hc)
        os.unlink(self.path("run", UID, "hecate.wayland-1.100.sock"))
        w = self.watcher()
        self.assertTrue(w.step(0))
        calls = len(self.loginctl)
        self.clock.advance(1)
        self.assertTrue(w.step(0))
        self.assertEqual(len(self.loginctl), calls)      # backing off: not every second
        hc = self.compositor(400)
        self.clock.advance(1.5)
        self.assertTrue(w.step(0))
        self.assertEqual(hc.actions(), ["power_off_outputs"])

    def test_watch_without_flag_exits(self):
        os.unlink(self.flag_path())
        self.assertEqual(R.watch(), 0)
        self.assertEqual(self.hc.actions(), [])


class SleepWake(Base):
    def setUp(self):
        super().setUp()
        self.counter = self.path("sys/class/net/enp9s0/device/power/wakeup_count")
        os.makedirs(os.path.dirname(self.counter))
        self.write_counter(4)
        os.makedirs(self.path("sys/class/net/lo"))
        R.COUNTERS = [self.path("sys/class/net/en*/device/power/wakeup_count")]
        self.hc = self.compositor(100)

    def write_counter(self, n):
        with open(self.counter, "w") as f:
            f.write(f"{n}\n")

    def saved(self):
        return self.path("sleep", "counters.json")

    def test_presleep_saves_counters(self):
        self.assertEqual(R.presleep(), 0)
        with open(self.saved()) as f:
            self.assertEqual(json.load(f), {self.counter: 4})

    def test_nic_wake_starts_remote_as_the_user(self):
        R.DETECT = True
        R.presleep()
        self.write_counter(5)
        self.assertEqual(R.resume(), 0)
        self.assertEqual(self.ran, [["systemd-run", "--user", f"--machine={ME}@", "--quiet", "--collect", "--wait",
                                     "--unit=cakeos-remote-nic-start", R.REMOTE, "start", "--by", "nic"]])
        self.assertFalse(os.path.exists(self.saved()))  # used once

    def test_key_wake_from_remote_ends_it(self):
        R.DETECT = True
        R.presleep()
        self.set_flag()
        R.resume()
        self.assertFalse(os.path.exists(self.flag_path()))
        self.assertEqual(self.hc.actions(), ["power_on_outputs"])
        self.assertTrue(self.end_unit_started())

    def test_no_saved_counters_is_not_a_nic_wake(self):
        R.DETECT = True
        self.set_flag()
        self.write_counter(99)
        R.resume()
        self.assertFalse(os.path.exists(self.flag_path()))

    def test_garbage_saved_counters(self):
        R.DETECT = True
        with open(self.saved(), "w") as f:
            f.write("{nope")
        self.write_counter(99)
        R.resume()
        self.assertEqual(self.ran, [])

    def test_key_wake_after_remote_sleep_lights_monitors(self):
        R.DETECT = True
        R.presleep()
        marker = self.path("run", UID, "cakeos-remote.d", "slept-from-remote")
        open(marker, "w").close()
        R.resume()
        self.assertEqual(self.hc.actions(), ["power_on_outputs"])
        self.assertFalse(os.path.exists(marker))
        self.assertEqual(self.ran, [])

    def test_detection_off_only_touches_the_flag(self):
        R.presleep()
        self.write_counter(5)
        self.set_flag(mtime=1000)
        R.resume()
        self.assertGreater(os.stat(self.flag_path()).st_mtime, 1000)   # idle baseline reset [F6]
        self.assertEqual((self.ran, self.hc.actions()), ([], []))

    def test_detection_off_key_wake_after_remote_sleep_lights_monitors(self):
        R.presleep()
        marker = self.path("run", UID, "cakeos-remote.d", "slept-from-remote")
        open(marker, "w").close()
        R.resume()
        self.assertEqual(self.hc.actions(), ["power_on_outputs"])
        self.assertFalse(os.path.exists(marker))
        self.assertEqual(self.ran, [])

    def test_marker_directory_symlink_not_followed(self):
        R.presleep()
        elsewhere = self.path("elsewhere")
        os.makedirs(elsewhere)
        victim = os.path.join(elsewhere, "slept-from-remote")
        open(victim, "w").close()
        d = self.path("run", UID, "cakeos-remote.d")
        shutil.rmtree(d, ignore_errors=True)
        os.symlink(elsewhere, d)
        R.resume()
        self.assertTrue(os.path.exists(victim))
        self.assertEqual(self.hc.actions(), [])   # not a remote sleep

    def test_marker_symlink_removed_not_followed(self):
        R.presleep()
        victim = self.path("victim")
        open(victim, "w").close()
        d = self.path("run", UID, "cakeos-remote.d")
        os.makedirs(d, exist_ok=True)
        os.symlink(victim, os.path.join(d, "slept-from-remote"))
        R.resume()
        self.assertTrue(os.path.exists(victim))
        self.assertFalse(os.path.lexists(os.path.join(d, "slept-from-remote")))
        self.assertEqual(self.hc.actions(), [])

    def test_flag_symlink_not_followed_by_touch(self):
        R.presleep()
        victim = self.path("victim")
        open(victim, "w").close()
        os.utime(victim, (1000, 1000))
        os.symlink(victim, self.flag_path())
        R.resume()
        self.assertEqual(os.stat(victim).st_mtime, 1000)

    def test_detection_off_no_flag_does_nothing(self):
        R.presleep()
        self.write_counter(5)
        R.resume()
        self.assertEqual((self.ran, self.hc.actions()), ([], []))
        self.assertFalse(os.path.exists(self.flag_path()))

    def test_unreadable_counter_ignored(self):
        with open(self.counter, "w") as f:
            f.write("\n")
        self.assertEqual(R.counters(), {})


class Main(Base):
    def test_usage(self):
        with contextlib.redirect_stderr(io.StringIO()) as err:
            self.assertEqual(R.main(["x"]), 2)
            self.assertEqual(R.main(["x", "outputs", "dim"]), 2)
        self.assertIn("usage:", err.getvalue())

    def test_outputs(self):
        hc = self.compositor(100)
        self.assertEqual(R.main(["x", "outputs", "off"]), 0)
        self.assertEqual(R.main(["x", "outputs", "on"]), 0)
        self.assertEqual(hc.actions(), ["power_off_outputs", "power_on_outputs"])

    def test_outputs_without_compositor(self):
        self.assertEqual(R.main(["x", "outputs", "on"]), 1)


if __name__ == "__main__":
    unittest.main()
