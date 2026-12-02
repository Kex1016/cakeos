#!/usr/bin/env python3
"""Turns bench.sh's logs into the A0 numbers: python3 parse.py <results dir> [label]

A frame counts as shown when the app commits a buffer to its main wl_surface (WAYLAND_DEBUG=1
timestamps every request; the main surface is the one given an xdg_surface). gpui draws some
frames outside the path its own `frame duration` measure wraps (a key release draws pending
changes before dispatching), so latencies come from the commits:

- cold start: launch -> first commit with a buffer
- typing: key handled by the app (SPIKE key) -> next commit; plus gpui's own frame durations
- page switch: F2 handled (SPIKE switch) -> next commit
- idle: commits and gpui frames in the idle phase; CPU from pidstat; RSS from /proc
"""
import glob, os, re, statistics, sys

DAY = 86_400_000_000

def dur_ms(text):
    m = re.match(r"([\d.]+)(ns|µs|us|ms|s)$", text.strip())
    v, unit = float(m.group(1)), m.group(2)
    return v * {"ns": 1e-6, "µs": 1e-3, "us": 1e-3, "ms": 1, "s": 1000}[unit]

def tod(epoch_us):
    return epoch_us % DAY

def delta_ms(later_tod, earlier_tod):
    return ((later_tod - earlier_tod) % DAY) / 1000

WL = re.compile(r"^\[(\d\d):(\d\d):(\d\d)\.(\d{6})\]\s+(?:\{[^}]*\}\s+)?(->)?\s*(\w+)#(\d+)\.(\w+)\((.*)\)")

def pct(values, q):
    s = sorted(values)
    return s[min(len(s) - 1, int(round(q * (len(s) - 1))))] if s else None

def med(values):
    return statistics.median(values) if values else None

def parse_run(path):
    launch = None
    phase = "start"
    main_surface = None
    attached = set()
    commits = []  # (tod µs, phase)
    inputs = []  # (kind, tod µs)
    gpui_frames = {}
    out = {"adapter": None}
    for line in open(path, errors="replace"):
        line = line.rstrip("\n")
        m = WL.match(line)
        if m:
            h, mi, se, us, send, iface, oid, req, args = m.groups()
            t = ((int(h) * 60 + int(mi)) * 60 + int(se)) * 1_000_000 + int(us)
            if not send:
                continue
            if iface == "xdg_wm_base" and req == "get_xdg_surface":
                sm = re.search(r"wl_surface#(\d+)", args)
                if sm and main_surface is None:
                    main_surface = sm.group(1)
            elif iface == "wl_surface" and oid == main_surface:
                if req == "attach" and "nil" not in args:
                    attached.add(oid)
                elif req == "commit" and oid in attached:
                    attached.discard(oid)
                    commits.append((t, phase))
            continue
        if "frame duration:" in line:
            gpui_frames.setdefault(phase, []).append(dur_ms(line.split("frame duration:")[1]))
            continue
        if "Selected GPU adapter" in line:
            out["adapter"] = line.split("]", 1)[-1].strip()
        m = re.search(r"SPIKE (\S+) (\S+)", line)
        if not m:
            continue
        ev, val = m.groups()
        if ev == "launch":
            launch = int(val)
        elif ev == "phase":
            phase = val
        elif ev in ("key", "switch"):
            inputs.append((ev, tod(int(val))))
        elif ev == "idle-frames":
            out["idle_gpui_frames"] = int(val)
        elif ev == "mem":
            k, v = line.split("SPIKE mem ")[1].split(":")
            out[k.strip()] = int(v.split()[0]) / 1024
    if launch is not None and commits:
        out["cold_start_ms"] = delta_ms(commits[0][0], tod(launch))
    out["first_frame_ms"] = (gpui_frames.get("start") or [None])[0]
    lat = {"key": [], "switch": []}
    for kind, t in inputs:
        nxt = next((c for c, _ in commits if (c - t) % DAY < DAY // 2), None)
        if nxt is not None:
            lat[kind].append(delta_ms(nxt, t))
    out["key_latency"] = lat["key"]
    out["switch"] = lat["switch"]
    out["typing_frames"] = gpui_frames.get("typing", [])
    out["typing_commits"] = sum(1 for _, p in commits if p == "typing")
    out["idle_commits"] = sum(1 for _, p in commits if p == "idle")
    pid = path[:-4] + ".pidstat"
    if os.path.exists(pid):
        lines = open(pid).read().splitlines()
        head = next((l.split() for l in lines if l.startswith("#") and "%CPU" in l), None)
        cpu = []
        for l in lines:
            t = l.split()
            if head and re.match(r"^\d\d:\d\d:\d\d$", t[0] if t else ""):
                # "# Time" is two tokens; a 12-hour clock adds AM/PM, a 24-hour one doesn't.
                cpu.append(float(t[head.index("%CPU") - (0 if t[1] in ("AM", "PM") else 1)]))
        out["idle_cpu"] = statistics.mean(cpu) if cpu else None
    return out

ROWS = [
    ("Cold start to first frame (ms)", lambda r: r.get("cold_start_ms")),
    ("First frame's draw alone, gpui (ms)", lambda r: r.get("first_frame_ms")),
    ("Typing: key to frame shown, median (ms)", lambda r: med(r["key_latency"])),
    ("Typing: key to frame shown, p95 (ms)", lambda r: pct(r["key_latency"], 0.95)),
    ("Typing: gpui frame duration, median (ms)", lambda r: med(r["typing_frames"])),
    ("Typing: frames shown for 28 keys", lambda r: r["typing_commits"]),
    ("Page switch: F2 to page shown, median of 6 (ms)", lambda r: med(r["switch"])),
    ("Page switch: worst of 6 (ms)", lambda r: max(r["switch"]) if r["switch"] else None),
    ("Idle 20 s: frames shown", lambda r: r.get("idle_commits")),
    ("Idle 20 s: CPU (% of one core)", lambda r: r.get("idle_cpu")),
    ("RSS after the run (MB)", lambda r: r.get("VmRSS")),
    ("Peak RSS (MB)", lambda r: r.get("VmHWM")),
]

def fmt(v):
    if v is None:
        return "–"
    return f"{v:.0f}" if abs(v) >= 10 else f"{v:.1f}"

def main():
    root = sys.argv[1]
    label = sys.argv[2] if len(sys.argv) > 2 else root
    runs = {}
    for path in sorted(glob.glob(os.path.join(root, "*-[0-9].log"))):
        runs.setdefault(os.path.basename(path).rsplit("-", 1)[0], []).append(parse_run(path))
    names = sorted(runs, key=lambda n: (n != "zed", n))
    print(f"## {label}\n")
    print("| Measure | " + " | ".join(f"{n}: runs → **median**" for n in names) + " |")
    print("| --- | " + " | ".join("---" for _ in names) + " |")
    for title, f in ROWS:
        cells = []
        for n in names:
            vals = []
            for r in runs[n]:
                try:
                    vals.append(f(r))
                except (KeyError, TypeError, ValueError):
                    vals.append(None)
            good = [v for v in vals if v is not None]
            cells.append(" / ".join(fmt(v) for v in vals) + f" → **{fmt(med(good))}**")
        print(f"| {title} | " + " | ".join(cells) + " |")
    print()
    for n in names:
        a = next((r["adapter"] for r in runs[n] if r["adapter"]), None)
        print(f"- {n}: {a or 'adapter not logged'}")

if __name__ == "__main__":
    main()
