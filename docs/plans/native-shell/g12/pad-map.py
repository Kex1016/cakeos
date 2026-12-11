#!/usr/bin/env python3
"""Map a gamepad's buttons for hecate's shell (G12).

Lists the pads, then asks you to press each button (+, -, Home, Capture, face buttons, shoulders,
triggers, sticks, d-pad, the four grips) and records which evdev node, event type and code each
one sends. It writes a JSON report, a hecate config snippet (`gamepad.controllers`), an SDL
mapping line, and packs it all with the device's sysfs details into one archive to send back.

Python standard library only. Read-only, apart from an exclusive grab (EVIOCGRAB) of the pad
while it maps, so Steam or the shell don't act on the presses; the grab ends when it exits.

    pad-map.py list                 the pads and every input node of each
    pad-map.py map [--pad N] [--out DIR]
    pad-map.py hidraw [--pad N] [--out DIR]   raw HID reports, for buttons evdev never shows
    pad-map.py pack [--out DIR]
"""

import argparse
import datetime
import errno
import fcntl
import glob
import json
import os
import platform
import select
import struct
import subprocess
import sys
import tarfile
import termios
import time
import tty

SYS = "/sys/class/input"
EV_KEY, EV_ABS = 0x01, 0x03
BTN_MISC, BTN_JOYSTICK, BTN_GAMEPAD, KEY_MAX, ABS_MAX = 0x100, 0x120, 0x130, 0x2FF, 0x3F
ABS_HAT0X, ABS_HAT3Y = 0x10, 0x17
EVENT = struct.Struct("llHHi")  # struct input_event on 64-bit
EVIOCGRAB = 0x40044590


def eviocgabs(code):
    return 0x80184540 + code


BTN_NAMES = {
    0x100: "BTN_0", 0x101: "BTN_1", 0x102: "BTN_2", 0x103: "BTN_3", 0x104: "BTN_4",
    0x105: "BTN_5", 0x106: "BTN_6", 0x107: "BTN_7", 0x108: "BTN_8", 0x109: "BTN_9",
    0x110: "BTN_LEFT", 0x111: "BTN_RIGHT", 0x112: "BTN_MIDDLE", 0x113: "BTN_SIDE",
    0x114: "BTN_EXTRA",
    0x120: "BTN_TRIGGER", 0x121: "BTN_THUMB", 0x122: "BTN_THUMB2", 0x123: "BTN_TOP",
    0x124: "BTN_TOP2", 0x125: "BTN_PINKIE", 0x126: "BTN_BASE", 0x127: "BTN_BASE2",
    0x128: "BTN_BASE3", 0x129: "BTN_BASE4", 0x12A: "BTN_BASE5", 0x12B: "BTN_BASE6",
    0x12F: "BTN_DEAD",
    0x130: "BTN_SOUTH", 0x131: "BTN_EAST", 0x132: "BTN_C", 0x133: "BTN_NORTH",
    0x134: "BTN_WEST", 0x135: "BTN_Z", 0x136: "BTN_TL", 0x137: "BTN_TR", 0x138: "BTN_TL2",
    0x139: "BTN_TR2", 0x13A: "BTN_SELECT", 0x13B: "BTN_START", 0x13C: "BTN_MODE",
    0x13D: "BTN_THUMBL", 0x13E: "BTN_THUMBR",
    0x220: "BTN_DPAD_UP", 0x221: "BTN_DPAD_DOWN", 0x222: "BTN_DPAD_LEFT",
    0x223: "BTN_DPAD_RIGHT", 0x224: "BTN_GRIPL", 0x225: "BTN_GRIPR", 0x226: "BTN_GRIPL2",
    0x227: "BTN_GRIPR2",
}
for _i in range(40):
    BTN_NAMES[0x2C0 + _i] = f"BTN_TRIGGER_HAPPY{_i + 1}"
ABS_NAMES = {
    0x00: "ABS_X", 0x01: "ABS_Y", 0x02: "ABS_Z", 0x03: "ABS_RX", 0x04: "ABS_RY",
    0x05: "ABS_RZ", 0x06: "ABS_THROTTLE", 0x07: "ABS_RUDDER", 0x08: "ABS_WHEEL",
    0x09: "ABS_GAS", 0x0A: "ABS_BRAKE", 0x10: "ABS_HAT0X", 0x11: "ABS_HAT0Y",
    0x12: "ABS_HAT1X", 0x13: "ABS_HAT1Y", 0x14: "ABS_HAT2X", 0x15: "ABS_HAT2Y",
    0x16: "ABS_HAT3X", 0x17: "ABS_HAT3Y",
}


def key_name(code):
    return BTN_NAMES.get(code, f"KEY_{code:#x}")


def abs_name(code):
    return ABS_NAMES.get(code, f"ABS_{code:#x}")


# What to press, in order. `hecate` is the shell's button name for it (by position: A is the
# bottom face button whatever its label); `sdl` the SDL mapping key.
STEPS = [
    ("plus", "the + button (Start)", "Menu", "start"),
    ("minus", "the - button (Select)", "View", "back"),
    ("home", "the Home button", "Guide", "guide"),
    ("capture", "the Capture button (square, under the d-pad side; Share on some pads)", "Capture", "misc1"),
    ("face_bottom", "the letter button at the BOTTOM of the four (A/B/X/Y) on the right side", "A", "a"),
    ("face_right", "the letter button on the RIGHT of the four", "B", "b"),
    ("face_left", "the letter button on the LEFT of the four", "X", "x"),
    ("face_top", "the letter button at the TOP of the four", "Y", "y"),
    ("l", "the left shoulder (L)", "LB", "leftshoulder"),
    ("r", "the right shoulder (R)", "RB", "rightshoulder"),
    ("zl", "the left trigger (ZL), all the way", "LT", "lefttrigger"),
    ("zr", "the right trigger (ZR), all the way", "RT", "righttrigger"),
    ("lstick_click", "the left stick, pressed in", "LS", "leftstick"),
    ("rstick_click", "the right stick, pressed in", "RS", "rightstick"),
    ("dpad_up", "d-pad UP", "Up", "dpup"),
    ("dpad_down", "d-pad DOWN", "Down", "dpdown"),
    ("dpad_left", "d-pad LEFT", "Left", "dpleft"),
    ("dpad_right", "d-pad RIGHT", "Right", "dpright"),
    ("grip_left_upper", "the LEFT grip button, the UPPER one (nearer the triggers)", "L4", "paddle2"),
    ("grip_left_lower", "the LEFT grip button, the LOWER one", "L5", "paddle4"),
    ("grip_right_upper", "the RIGHT grip button, the UPPER one (nearer the triggers)", "R4", "paddle1"),
    ("grip_right_lower", "the RIGHT grip button, the LOWER one", "R5", "paddle3"),
    ("lstick_right", "the left stick: push it RIGHT, all the way, then let go", None, "leftx"),
    ("lstick_down", "the left stick: push it DOWN, all the way, then let go", None, "lefty"),
    ("rstick_right", "the right stick: push it RIGHT, all the way, then let go", None, "rightx"),
    ("rstick_down", "the right stick: push it DOWN, all the way, then let go", None, "righty"),
]


def read(path):
    try:
        with open(path) as f:
            return f.read().strip()
    except OSError:
        return ""


def bits(bitmap):
    """The set bits of a sysfs capabilities bitmap (hex words, most significant first)."""
    out = set()
    words = bitmap.split()
    wbits = 64 if platform.architecture()[0] == "64bit" else 32
    for i, w in enumerate(reversed(words)):
        v = int(w, 16)
        b = 0
        while v:
            if v & 1:
                out.add(i * wbits + b)
            v >>= 1
            b += 1
    return out


def nodes():
    """Every event node, with what makes it one device: the HID/USB parent and phys/uniq."""
    out = []
    for p in sorted(glob.glob(f"{SYS}/event*"), key=lambda s: int(s.rsplit("event", 1)[1])):
        name = os.path.basename(p)
        dev = os.path.join(p, "device")
        real = os.path.realpath(dev)
        keys = bits(read(f"{dev}/capabilities/key"))
        absb = bits(read(f"{dev}/capabilities/abs"))
        out.append({
            "node": f"/dev/input/{name}",
            "id": int(name[5:]),
            "name": read(f"{dev}/name"),
            "phys": read(f"{dev}/phys"),
            "uniq": read(f"{dev}/uniq"),
            "bus": int(read(f"{dev}/id/bustype") or "0", 16),
            "vendor": int(read(f"{dev}/id/vendor") or "0", 16),
            "product": int(read(f"{dev}/id/product") or "0", 16),
            "version": int(read(f"{dev}/id/version") or "0", 16),
            "sysfs": real,
            # The HID device (or USB interface) above the input device: nodes sharing it are
            # one controller's (hid-nintendo's IMU node, a pad's extra keyboard node).
            "parent": os.path.dirname(real),
            "driver": os.path.basename(os.path.realpath(os.path.join(real, "..", "driver")))
            if os.path.exists(os.path.join(real, "..", "driver")) else "",
            "keys": sorted(keys),
            "abs": sorted(absb),
            "gamepad": BTN_GAMEPAD in keys or (BTN_JOYSTICK in keys and bool(absb)),
        })
    return out


def family(all_nodes, pad):
    """The pad's node and every other node of the same controller."""
    def root(path):
        # Up to the HID device (bus:vendor:product.N) or the USB device.
        parts = path.split("/")
        for i in range(len(parts) - 1, 0, -1):
            seg = parts[i]
            if seg.count(":") == 2 and "." in seg and len(seg) >= 14:
                return "/".join(parts[: i + 1])
        return os.path.dirname(path)
    r = root(pad["parent"])
    out = []
    for n in all_nodes:
        same_root = n["parent"].startswith(r)
        same_uniq = pad["uniq"] and n["uniq"] == pad["uniq"]
        same_phys = pad["phys"] and n["phys"] and n["phys"].split("/")[0] == pad["phys"].split("/")[0]
        if n is pad or same_root or same_uniq or same_phys:
            out.append(n)
    return out


def pads(all_nodes):
    return [n for n in all_nodes if n["gamepad"]]


def describe(n):
    return (f"event{n['id']:<3} {n['vendor']:04x}:{n['product']:04x}  {n['name']}"
            f"{'  [virtual]' if '/virtual/' in n['sysfs'] else ''}  driver={n['driver'] or '?'}")


def cmd_list(_args):
    all_nodes = nodes()
    ps = pads(all_nodes)
    if not ps:
        print("No pads found. Is it connected (and switched to Switch/Nintendo mode, if it has modes)?")
        return 1
    for i, p in enumerate(ps):
        print(f"[{i}] {describe(p)}")
        for n in family(all_nodes, p):
            if n is not p:
                print(f"      + {describe(n)}")
    print("\nUse --pad N with `map` to pick one (default 0).")
    return 0


def pick(all_nodes, index):
    ps = pads(all_nodes)
    if not ps:
        sys.exit("No pads found. Connect the controller and run `list`.")
    if index >= len(ps):
        sys.exit(f"There is no pad {index}; `list` shows {len(ps)}.")
    return ps[index]


def absinfo(fd, code):
    buf = bytearray(24)
    try:
        fcntl.ioctl(fd, eviocgabs(code), buf)
    except OSError:
        return None
    value, mn, mx, fuzz, flat, res = struct.unpack("6i", buf)
    return {"value": value, "min": mn, "max": mx, "flat": flat}


class Reader:
    def __init__(self, fam):
        self.fds = {}
        self.info = {}
        self.denied = []
        for n in fam:
            try:
                fd = os.open(n["node"], os.O_RDONLY | os.O_NONBLOCK)
            except OSError as e:
                if e.errno in (errno.EACCES, errno.EPERM):
                    self.denied.append(n["node"])
                continue
            try:
                fcntl.ioctl(fd, EVIOCGRAB, 1)
            except OSError:
                pass
            self.fds[fd] = n
            self.info[n["node"]] = {a: absinfo(fd, a) for a in n["abs"]}

    def close(self):
        for fd in self.fds:
            try:
                fcntl.ioctl(fd, EVIOCGRAB, 0)
            except OSError:
                pass
            os.close(fd)

    def drain(self):
        for fd in self.fds:
            try:
                while os.read(fd, EVENT.size * 64):
                    pass
            except BlockingIOError:
                pass

    def events(self, timeout):
        """(node, type, code, value) until `timeout`, or a key on stdin ('s' skip, 'q' quit)."""
        r, _, _ = select.select(list(self.fds) + [sys.stdin], [], [], timeout)
        out = []
        for fd in r:
            if fd is sys.stdin:
                ch = sys.stdin.read(1)
                out.append(("stdin", ch, 0, 0))
                continue
            try:
                data = os.read(fd, EVENT.size * 64)
            except BlockingIOError:
                continue
            for off in range(0, len(data) - EVENT.size + 1, EVENT.size):
                _, _, t, c, v = EVENT.unpack_from(data, off)
                if t in (EV_KEY, EV_ABS):
                    out.append((self.fds[fd]["node"], t, c, v))
        return out


def abs_rest(info):
    if not info:
        return 0
    return (info["min"] + info["max"]) / 2 if info["min"] < 0 else info["min"]


def capture(reader, step, is_stick):
    """Wait for this step's input. Returns the record, or None (skipped)."""
    reader.drain()
    best = None  # for an axis: the code that moved furthest from rest
    deadline = None
    while True:
        evs = reader.events(0.1)
        for node, t, c, v in evs:
            if node == "stdin":
                if t in ("s", "S"):
                    return None
                if t in ("q", "Q"):
                    raise KeyboardInterrupt
                continue
            if t == EV_KEY and v == 1 and not is_stick:
                # Wait for the release, so its own events don't land in the next step.
                rel = time.time() + 3
                while time.time() < rel:
                    if any(n == node and tt == EV_KEY and cc == c and vv == 0
                           for n, tt, cc, vv in reader.events(0.1)):
                        break
                return {"node": node, "type": "key", "code": c, "name": key_name(c)}
            if t == EV_ABS:
                info = reader.info.get(node, {}).get(c)
                if not info:
                    continue
                span = max(info["max"] - info["min"], 1)
                if c in range(ABS_HAT0X, ABS_HAT3Y + 1):
                    if v != 0 and not is_stick:
                        rel = time.time() + 3
                        while time.time() < rel:
                            if any(n == node and cc == c and vv == 0 for n, _, cc, vv in reader.events(0.1)):
                                break
                        return {"node": node, "type": "hat", "code": c, "name": abs_name(c), "value": v}
                    continue
                moved = (v - abs_rest(info)) / span
                if abs(moved) > 0.35:
                    if best is None or abs(moved) > abs(best["moved"]):
                        best = {"node": node, "type": "abs", "code": c, "name": abs_name(c),
                                "value": v, "moved": round(moved, 3), "min": info["min"],
                                "max": info["max"]}
                        deadline = time.time() + 0.6
        if best and deadline and time.time() >= deadline:
            # Wait for it to come back, so the way back doesn't land in the next step.
            info = reader.info[best["node"]][best["code"]]
            span = max(info["max"] - info["min"], 1)
            end = time.time() + 5
            back = False
            while not back and time.time() < end:
                for n, t, c, v in reader.events(0.1):
                    if n == best["node"] and t == EV_ABS and c == best["code"]:
                        back = abs((v - abs_rest(info)) / span) < 0.15
            return best


def sdl_guid(p):
    le = lambda v: struct.pack("<H", v & 0xFFFF)
    raw = le(p["bus"]) + le(0) + le(p["vendor"]) + le(0) + le(p["product"]) + le(0) + le(p["version"]) + b"\0\0"
    return raw.hex()


def sdl_indices(p):
    """SDL's button, axis and hat numbering of the pad node (SDL's Linux joystick driver)."""
    keys = set(p["keys"])
    buttons = {}
    for i in list(range(BTN_JOYSTICK, KEY_MAX)) + list(range(0, BTN_JOYSTICK)):
        if i in keys:
            buttons[i] = len(buttons)
    absb = set(p["abs"])
    axes = {}
    for i in range(ABS_MAX):
        if ABS_HAT0X <= i <= ABS_HAT3Y:
            continue
        if i in absb:
            axes[i] = len(axes)
    hats = {}
    for i in range(ABS_HAT0X, ABS_HAT3Y + 1, 2):
        if i in absb or i + 1 in absb:
            hats[i] = len(hats)
            hats[i + 1] = hats[i]
    return buttons, axes, hats


def sdl_mapping(p, results):
    buttons, axes, hats = sdl_indices(p)
    parts = []
    for key, _, _, sdl in STEPS:
        rec = results.get(key)
        if not rec or rec["node"] != p["node"]:
            continue
        if rec["type"] == "key" and rec["code"] in buttons:
            parts.append(f"{sdl}:b{buttons[rec['code']]}")
        elif rec["type"] == "abs" and rec["code"] in axes:
            if sdl in ("lefttrigger", "righttrigger"):
                parts.append(f"{sdl}:a{axes[rec['code']]}")
            elif sdl in ("leftx", "lefty", "rightx", "righty"):
                inv = "~" if rec["moved"] < 0 else ""
                parts.append(f"{sdl}:a{axes[rec['code']]}{inv}")
        elif rec["type"] == "hat" and rec["code"] in hats:
            # SDL hat bits: up 1, right 2, down 4, left 8.
            x = rec["code"] % 2 == 0
            bit = (2 if rec["value"] > 0 else 8) if x else (4 if rec["value"] > 0 else 1)
            parts.append(f"{sdl}:h{hats[rec['code']]}.{bit}")
    name = p["name"].replace(",", " ")
    return f"{sdl_guid(p)},{name},{','.join(parts)},platform:Linux,"


def hecate_snippet(p, results, layout):
    """`gamepad.controllers` for ~/.config/illogical-impulse/config.json."""
    buttons = {}
    for key, _, hecate, _ in STEPS:
        rec = results.get(key)
        if not rec or hecate is None or rec["type"] != "key":
            continue
        buttons[rec["name"]] = hecate
    entry = {"layout": layout, "buttons": buttons}
    extra = sorted({r["node"] for r in results.values() if r and r["node"] != p["node"]})
    if extra:
        entry["note"] = f"some buttons come from other nodes of the pad: {', '.join(extra)}"
    return {"gamepad": {"controllers": {f"{p['vendor']:04x}:{p['product']:04x}": entry}}}


def cmd_map(args):
    all_nodes = nodes()
    p = pick(all_nodes, args.pad)
    fam = family(all_nodes, p)
    print(f"Mapping {describe(p)}")
    for n in fam:
        if n is not p:
            print(f"  also reading {describe(n)}")
    bottom = ""
    while bottom not in ("a", "b"):
        bottom = input("Of the four letter buttons on the right (A, B, X, Y), which letter is on the\n"
                       "one at the BOTTOM, nearest you: A or B? ").strip().lower()
    layout = "plusminus" if bottom == "a" else "nintendo"
    reader = Reader(fam)
    if p["node"] in reader.denied or not reader.fds:
        reader.close()
        sys.exit("Can't open the pad's nodes. Run it with sudo (see the README).")
    if reader.denied:
        print(f"  (can't open {', '.join(reader.denied)}: run with sudo to read those too)")
    print("\nThe pad is held by this script while it runs (Steam and the shell won't see it).")
    print("For each line, press that button once (sticks: push, then let go).")
    print("No such button: press s to skip. q quits (what was mapped so far is kept).\n")
    results = {}
    old = termios.tcgetattr(sys.stdin) if sys.stdin.isatty() else None
    try:
        if old:
            tty.setcbreak(sys.stdin.fileno())
        # Name the four letter buttons by the letters printed on this pad.
        letters = ({"face_bottom": "A", "face_right": "B", "face_left": "X", "face_top": "Y"}
                   if bottom == "a" else
                   {"face_bottom": "B", "face_right": "A", "face_left": "Y", "face_top": "X"})
        for key, text, _, _ in STEPS:
            if key in letters:
                text = f"the {letters[key]} button ({text.split(' ', 1)[1]})"
            print(f"  {text} ... ", end="", flush=True)
            rec = capture(reader, key, key.startswith(("lstick_r", "lstick_d", "rstick_r", "rstick_d")))
            results[key] = rec
            if rec is None:
                print("skipped")
            else:
                where = "" if rec["node"] == p["node"] else f" on {rec['node']}"
                print(f"{rec['name']}{where}")
        print("\nLast: press any button the list missed (each once), then s to finish.")
        extras = []
        while True:
            rec = capture(reader, "extra", False)
            if rec is None:
                break
            print(f"  extra: {rec['name']} on {rec['node']}")
            extras.append(rec)
    except KeyboardInterrupt:
        print("\nstopped")
        extras = []
    finally:
        if old:
            termios.tcsetattr(sys.stdin, termios.TCSADRAIN, old)
        reader.close()

    out = args.out
    os.makedirs(out, exist_ok=True)
    report = {
        "when": datetime.datetime.now().isoformat(timespec="seconds"),
        "kernel": platform.release(),
        "pad": p,
        "nodes": fam,
        "absinfo": reader.info,
        "steps": results,
        "extras": extras,
        "sdl": sdl_mapping(p, results),
        "bottom_label": bottom.upper(),
        "hecate": hecate_snippet(p, results, layout),
    }
    with open(os.path.join(out, "map.json"), "w") as f:
        json.dump(report, f, indent=2)
    with open(os.path.join(out, "hecate-config.json"), "w") as f:
        json.dump(report["hecate"], f, indent=2)
    with open(os.path.join(out, "sdl-mapping.txt"), "w") as f:
        f.write(report["sdl"] + "\n")
    dupes = {}
    for k, r in results.items():
        if r and r["type"] == "key":
            dupes.setdefault((r["node"], r["code"]), []).append(k)
    print(f"\nWrote {out}/map.json, hecate-config.json, sdl-mapping.txt")
    for (_, code), ks in dupes.items():
        if len(ks) > 1:
            print(f"  note: {', '.join(ks)} all sent {key_name(code)} (the pad can't tell them apart here)")
    missing = [k for k, r in results.items() if r is None]
    if any(k.startswith("grip") for k in missing):
        print("  Some grips sent nothing evdev shows. Run the `hidraw` step next (README step 4).")
    print("Then run `pack`.")
    return 0


def cmd_hidraw(args):
    """Raw HID reports while each missed button is held: for grips the kernel driver drops."""
    all_nodes = nodes()
    p = pick(all_nodes, args.pad)
    # Every HID device of the pad: a dongle's pad node is often xpad (no HID at all) while its
    # second interface (keyboard, mouse, vendor reports) is HID and may carry the grips.
    hid = []
    for n in family(all_nodes, p):
        parts = n["sysfs"].split("/")
        for i, seg in enumerate(parts):
            if seg.count(":") == 2 and "." in seg:
                root = "/".join(parts[: i + 1])
                for h in sorted(glob.glob(os.path.join(root, "hidraw", "hidraw*"))):
                    if (h, root) not in hid:
                        hid.append((h, root))
    if not hid:
        print("This pad has no hidraw node at all. Nothing to do.")
        return 0
    if len(hid) > 1:
        print("HID devices of this pad: " + ", ".join("/dev/" + os.path.basename(h) for h, _ in hid))
    fds = []
    for h, root in hid:
        dev = "/dev/" + os.path.basename(h)
        try:
            fds.append((os.open(dev, os.O_RDONLY | os.O_NONBLOCK), dev, root))
        except OSError as e:
            sys.exit(f"Can't open {dev} ({e.strerror}). Run it with sudo.")
    out = args.out
    os.makedirs(out, exist_ok=True)
    log = {"devices": [d for _, d, _ in fds], "pad": p["name"], "captures": {}}

    def grab(seconds):
        reports, end = [], time.time() + seconds
        by_fd = {fd: dev for fd, dev, _ in fds}
        while time.time() < end:
            r, _, _ = select.select(list(by_fd), [], [], 0.05)
            for fd in r:
                try:
                    reports.append(f"{by_fd[fd]}:{os.read(fd, 512).hex()}")
                except BlockingIOError:
                    pass
        return reports

    print("Each capture is 3 seconds: hold the button for all of it.")
    for label in ["nothing (hands off)", "the LEFT upper grip", "the LEFT lower grip",
                  "the RIGHT upper grip", "the RIGHT lower grip", "the Capture button",
                  "nothing again (hands off)"]:
        input(f"  Enter, then hold {label} ... ")
        reps = grab(3)
        log["captures"][label] = {"count": len(reps), "distinct": sorted(set(reps))[:60]}
        print(f"    {len(reps)} reports, {len(set(reps))} distinct")
    log["report_descriptors"] = {}
    for fd, dev, root in fds:
        os.close(fd)
        try:
            with open(os.path.join(root, "report_descriptor"), "rb") as f:
                log["report_descriptors"][dev] = f.read().hex()
        except OSError:
            pass
    with open(os.path.join(out, "hidraw.json"), "w") as f:
        json.dump(log, f, indent=2)
    print(f"Wrote {out}/hidraw.json. Now run `pack`.")
    return 0


def cmd_pack(args):
    out = args.out
    os.makedirs(out, exist_ok=True)
    with open(os.path.join(out, "system.txt"), "w") as f:
        f.write(f"kernel: {platform.release()}\n\n")
        for n in nodes():
            f.write(json.dumps({k: n[k] for k in n if k not in ("keys", "abs")}) + "\n")
            f.write(f"  keys: {' '.join(key_name(k) for k in n['keys'])}\n")
            f.write(f"  abs: {' '.join(abs_name(a) for a in n['abs'])}\n")
        for cmd in (["lsmod"], ["ls", "-l", "/dev/input/by-id"]):
            try:
                f.write(f"\n$ {' '.join(cmd)}\n" + subprocess.run(cmd, capture_output=True, text=True, timeout=10).stdout)
            except (OSError, subprocess.SubprocessError):
                pass
    name = f"pad-map-{datetime.datetime.now():%Y%m%d-%H%M%S}.tar.gz"
    path = os.path.join(os.path.dirname(os.path.abspath(out)), name)
    with tarfile.open(path, "w:gz") as t:
        t.add(out, arcname="pad-map")
    if os.environ.get("SUDO_UID"):
        uid, gid = int(os.environ["SUDO_UID"]), int(os.environ.get("SUDO_GID", "0"))
        for root, dirs, files in os.walk(out):
            for x in dirs + files:
                os.chown(os.path.join(root, x), uid, gid)
        os.chown(out, uid, gid)
        os.chown(path, uid, gid)
    print(f"Packed {path}: send that file back.")
    return 0


def main():
    home = os.path.expanduser(f"~{os.environ['SUDO_USER']}") if os.environ.get("SUDO_USER") else os.path.expanduser("~")
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name in ("list", "map", "hidraw", "pack"):
        s = sub.add_parser(name)
        s.add_argument("--pad", type=int, default=0)
        s.add_argument("--out", default=os.path.join(home, "pad-map-out"))
    args = ap.parse_args()
    return {"list": cmd_list, "map": cmd_map, "hidraw": cmd_hidraw, "pack": cmd_pack}[args.cmd](args)


if __name__ == "__main__":
    sys.exit(main())
