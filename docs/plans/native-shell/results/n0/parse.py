#!/usr/bin/env python3
"""Turns bench.sh's logs into the N0 numbers.

  parse.py <out dir> [label]      markdown tables on stdout; also <out dir>/summary.json

Times come from the shell's own WAYLAND_DEBUG log (TZ=UTC, wall clock to the microsecond) joined
with the marks bench.sh wrote (wall clock too). A frame counts as shown when the shell commits a
buffer to a layer surface (an attach followed by a commit), which is when it reaches the
compositor. Per run:
  start     launch -> first layer surface requested; -> bar's first frame; -> background's first frame;
            -> the shell's CPU going quiet (under 5 % of a core for 3 s)
  idle      commits per surface and CPU over the idle window (CPU from the process sampler)
  launcher  `hecate-shell-ipc shortcut trigger searchToggle` started -> first frame of the
            overview surface, and -> its last frame before 1.5 s of quiet ("settled")
  typing    wtype -d DELAY: key i is taken as injected at (first key's arrival) + i * DELAY; its
            latency is that -> the next overview frame. The client's own dispatch lag is included.
"""
import csv, glob, json, os, re, statistics, sys

DAY = 86_400_000_000
WL = re.compile(r"^\[(\d\d):(\d\d):(\d\d)\.(\d{6})\]\s+(?:\{[^}]*\}\s+)?(->)?\s*(\w+)#(\d+)\.(\w+)\((.*)\)")


def tod(epoch_us):
    return epoch_us % DAY


def ms(later, earlier):
    return ((later - earlier) % DAY) / 1000


def med(v):
    return statistics.median(v) if v else None


def pct(v, q):
    s = sorted(v)
    return s[min(len(s) - 1, int(round(q * (len(s) - 1))))] if s else None


def read_log(path):
    """-> (commits [(tod, namespace, surface id)], layer requests [(tod, namespace, id)], keys [tod])"""
    ns, pending, commits, requests, keys = {}, set(), [], [], []
    for line in open(path, errors="replace"):
        m = WL.match(line)
        if not m:
            continue
        h, mi, se, us, send, iface, oid, req, args = m.groups()
        t = ((int(h) * 60 + int(mi)) * 60 + int(se)) * 1_000_000 + int(us)
        if iface == "zwlr_layer_shell_v1" and req == "get_layer_surface":
            sm = re.search(r"wl_surface#(\d+)", args)
            nm = re.search(r'"quickshell:([^"]+)"', args)
            if sm and nm:
                ns[sm.group(1)] = nm.group(1)
                requests.append((t, nm.group(1), sm.group(1)))
        elif iface == "wl_surface" and send:
            if req == "attach" and "nil" not in args:
                pending.add(oid)
            elif req == "commit" and oid in pending:
                pending.discard(oid)
                commits.append((t, ns.get(oid, "other"), oid))
            elif req == "destroy":
                ns.pop(oid, None)
                pending.discard(oid)
        elif iface == "wl_keyboard" and req == "key" and not send:
            a = [x.strip() for x in args.split(",")]
            if len(a) == 4 and a[3] == "1":
                keys.append(t)
    return commits, requests, keys


def read_marks(path):
    out = []
    for line in open(path):
        p = line.rstrip("\n").split(" ", 2)
        if len(p) >= 2 and p[1].isdigit():
            out.append((p[0], tod(int(p[1])), p[2] if len(p) > 2 else ""))
    return out


def read_csv(path):
    rows = []
    if os.path.exists(path):
        for r in csv.DictReader(open(path)):
            rows.append({k: float(v) for k, v in r.items()})
    return rows


def cpu_between(rows, t0, t1, key):
    """% of one core between two epoch times, from the sampler's tick counters."""
    pts = [r for r in rows if t0 <= r["t"] <= t1]
    if len(pts) < 2:
        return None
    hz = pts[0]["tick_hz"]
    return (pts[-1][key] - pts[0][key]) / hz / (pts[-1]["t"] - pts[0]["t"]) * 100


def parse_run(root, name):
    commits, requests, keys = read_log(f"{root}/{name}.log")
    marks = read_marks(f"{root}/{name}.marks")
    raw = {}  # mark kind -> list of (tod, detail)
    for k, t, d in marks:
        raw.setdefault(k, []).append((t, d))
    r = {"name": name}
    launch = raw["launch"][0][0]
    if requests:
        r["first_layer_ms"] = ms(requests[0][0], launch)
    for ns in ("bar", "background"):
        c = [c for c in commits if c[1] == ns]
        if c:
            r[f"{ns}_first_frame_ms"] = ms(c[0][0], launch)
            r[f"{ns}_settled_ms"] = ms(max(x[0] for x in c if ms(x[0], c[0][0]) <= 1000), launch)
    quiet_t = raw["quiet"][0][0]
    r["startup_cpu_quiet_ms"] = ms(quiet_t, launch) - 3000  # the wait needs 3 s of quiet to return
    r["startup_frames"] = {ns: sum(1 for c in commits if c[1] == ns and (quiet_t - c[0]) % DAY < DAY // 2) for ns in sorted({c[1] for c in commits})}
    # idle window
    ph = {d: t for t, d in raw.get("phase", [])}
    if "idle-start" in ph:
        lo, hi = ph["idle-start"], ph["idle-end"]
        secs = ms(hi, lo) / 1000
        cnt = {}
        for c in commits:
            if (c[0] - lo) % DAY <= (hi - lo) % DAY:
                cnt[c[1]] = cnt.get(c[1], 0) + 1
        r["idle_s"] = secs
        r["idle_commits"] = cnt
    if "open-idle-start" in ph:
        lo, hi = ph["open-idle-start"], ph["open-idle-end"]
        r["open_idle_s"] = ms(hi, lo) / 1000
        r["open_idle_frames"] = sum(1 for c in commits if (c[0] - lo) % DAY <= (hi - lo) % DAY)
    # launcher opens
    opens = []
    starts = {d: t for t, d in raw.get("open-start", [])}
    ipcs = {d: t for t, d in raw.get("open-ipc-done", [])}
    quiets = {d: t for t, d in raw.get("open-quiet", [])}
    for k, t0 in starts.items():
        first = next((c for c in commits if c[1] == "overview" and (c[0] - t0) % DAY < DAY // 2), None)
        if not first:
            continue
        burst = [c[0] for c in commits if c[1] == "overview" and (c[0] - t0) % DAY <= (quiets[k] - t0) % DAY]
        opens.append({"id": k, "first_ms": ms(first[0], t0), "first_after_ipc_ms": ms(first[0], ipcs[k]),
                      "settled_ms": ms(max(burst), t0), "ipc_ms": ms(ipcs[k], t0), "frames": len(burst)})
    r["opens"] = opens
    # typing. wtype's real spacing is its delay plus a constant per-key overhead (about 5 ms),
    # so the nominal delay drifts: measure the overhead from a pass where the client is not
    # stalled (the slow ones: every key arrives when it is injected) and add it to each delay.
    overhead = []
    for tag_t, detail in raw.get("type-start", []):
        tag, delay_ms, text = detail.split("|", 2)
        if tag.endswith("slow"):
            end = next(t for t, _ in raw["type-quiet"] if (t - tag_t) % DAY < DAY // 2)
            ks = [k for k in keys if (k - tag_t) % DAY < (end - tag_t) % DAY]
            if len(ks) > 2:
                overhead.append(ms(ks[-1], ks[0]) / (len(ks) - 1) - float(delay_ms))
    over_us = (statistics.median(overhead) if overhead else 0.0) * 1000
    r["key_overhead_ms"] = over_us / 1000
    for tag_t, detail in raw.get("type-start", []):
        tag, delay_ms, text = detail.split("|", 2)
        delay = float(delay_ms) * 1000 + over_us
        end = next(t for t, _ in raw["type-quiet"] if (t - tag_t) % DAY < DAY // 2)
        typed_end = next(t for t, _ in raw["type-end"] if (t - tag_t) % DAY < DAY // 2)
        ks = [k for k in keys if (k - tag_t) % DAY < (end - tag_t) % DAY]
        nkeys = len(text)
        lat = []
        if ks:
            t_first = ks[0]
            for i in range(min(nkeys, len(ks))):
                t_i = t_first + i * delay
                nxt = next((c[0] for c in commits if c[1] == "overview" and (c[0] - t_i) % DAY < DAY // 2), None)
                if nxt is not None:
                    lat.append(ms(nxt, t_i))
        # client side only: key dispatched by the client -> next frame (A0's convention)
        cl = []
        for k in ks:
            nxt = next((c[0] for c in commits if c[1] == "overview" and (c[0] - k) % DAY < DAY // 2), None)
            if nxt is not None:
                cl.append(ms(nxt, k))
        win = [c[0] for c in commits if c[1] == "overview" and (c[0] - tag_t) % DAY <= (end - tag_t) % DAY]
        r.setdefault("typing", {})[tag] = {
            "delay_ms": float(delay_ms), "keys": nkeys, "key_events": len(ks), "latency_ms": lat,
            "dispatch_to_frame_ms": cl, "frames": len(win),
            "settle_ms": max(0.0, ms(max(win or [tag_t]), (ks[0] if ks else tag_t) + (nkeys - 1) * delay))}
    # process samples
    rows = read_csv(f"{root}/{name}.csv")
    if rows and "idle-start" in ph:
        ep = lambda t: None
        # sampler rows are epoch seconds; convert idle bounds (tod µs) by matching today's date
        base = rows[0]["t"] - (rows[0]["t"] % 86400)
        t0e, t1e = base + ph["idle-start"] / 1e6, base + ph["idle-end"] / 1e6
        if t0e < rows[0]["t"] - 5:
            t0e += 86400; t1e += 86400
        if "open-idle-start" in ph:
            o0, o1 = base + ph["open-idle-start"] / 1e6, base + ph["open-idle-end"] / 1e6
            if o0 < rows[0]["t"] - 5:
                o0 += 86400; o1 += 86400
            r["open_idle_cpu_pct"] = cpu_between(rows, o0, o1, "self_ticks")
        r["idle_cpu_self_pct"] = cpu_between(rows, t0e, t1e, "self_ticks")
        r["idle_cpu_tree_pct"] = cpu_between(rows, t0e, t1e, "tree_ticks")
        mid = [x for x in rows if t0e <= x["t"] <= t1e]
        if mid:
            last = mid[-1]
            r["idle_rss_mb"] = last["rss_kb"] / 1024
            r["idle_pss_mb"] = last["pss_kb"] / 1024
            r["idle_tree_pss_mb"] = last["tree_pss_kb"] / 1024
            r["idle_tree_rss_mb"] = last["tree_rss_kb"] / 1024
            r["idle_procs"] = last["procs"]
            r["idle_threads"] = last["threads"]
            r["idle_fds"] = last["fds"]
    if rows:
        r["peak_rss_mb"] = max(x["hwm_kb"] for x in rows) / 1024
        r["end_rss_mb"] = rows[-1]["rss_kb"] / 1024
        r["end_tree_pss_mb"] = rows[-1]["tree_pss_kb"] / 1024
    return r


def fmt(v, d=0):
    if v is None:
        return "–"
    return f"{v:.{d}f}" if abs(v) >= 10 or d == 0 else f"{v:.1f}"


def table(runs, rows, title):
    names = [r["name"] for r in runs]
    print(f"| {title} | " + " | ".join(names) + " | median |")
    print("| --- | " + " | ".join("---:" for _ in names) + " | ---: |")
    for label, f, d in rows:
        vals = []
        for r in runs:
            try:
                vals.append(f(r))
            except (KeyError, TypeError, ValueError, IndexError, StatisticsError):
                vals.append(None)
        good = [v for v in vals if v is not None]
        print(f"| {label} | " + " | ".join(fmt(v, d) for v in vals) + f" | **{fmt(med(good), d)}** |")
    print()


StatisticsError = statistics.StatisticsError


def hour_report(root):
    r = parse_run(root, "hour")
    rows = read_csv(f"{root}/hour.csv")
    marks = read_marks(f"{root}/hour.marks")
    ph = {d: t for k, t, d in marks if k == "phase"}
    base = rows[0]["t"] - (rows[0]["t"] % 86400)
    ep = lambda t: base + t / 1e6 + (86400 if base + t / 1e6 < rows[0]["t"] - 5 else 0)
    print("### One hour, one shell process\n")
    print("| minute | qs RSS (MB) | qs PSS (MB) | tree PSS (MB) | processes | threads | fds |")
    print("| ---: | ---: | ---: | ---: | ---: | ---: | ---: |")
    t0 = rows[0]["t"]
    lastmin = -10
    for x in rows:
        m = (x["t"] - t0) / 60
        if m - lastmin >= 5 or x is rows[-1]:
            print(f"| {m:.0f} | {x['rss_kb']/1024:.0f} | {x['pss_kb']/1024:.0f} | {x['tree_pss_kb']/1024:.0f} | {x['procs']:.0f} | {x['threads']:.0f} | {x['fds']:.0f} |")
            lastmin = m
    print()
    if "idle-long-start" in ph:
        lo, hi = ph["idle-long-start"], ph["idle-long-end"]
        commits, _, _ = read_log(f"{root}/hour.log")
        n = {}
        for c in commits:
            if (c[0] - lo) % DAY <= (hi - lo) % DAY:
                n[c[1]] = n.get(c[1], 0) + 1
        secs = ms(hi, lo) / 1000
        print(f"Frames committed during the {secs/60:.0f} idle minutes: " + ", ".join(f"{k} {v} ({v/secs:.2f}/s)" for k, v in sorted(n.items())) + "\n")
        print(f"CPU over the idle hour: shell process {fmt(cpu_between(rows, ep(lo), ep(hi), 'self_ticks'), 1)} % of one core, with its helpers {fmt(cpu_between(rows, ep(lo), ep(hi), 'tree_ticks'), 1)} %\n")
    print("Launcher before and after the hour (first frame after the shortcut, ms):\n")
    for o in r["opens"]:
        print(f"- open {o['id']}: first frame {o['first_ms']:.0f}, settled {o['settled_ms']:.0f}")
    print()
    for tag, t in r.get("typing", {}).items():
        print(f"- typing `{tag}`, a key every {t['delay_ms']:.0f} ms: median {fmt(med(t['latency_ms']))} ms, p95 {fmt(pct(t['latency_ms'], .95))} ms, {t['frames']} frames for {t['keys']} keys")
    return r


def main():
    root = sys.argv[1]
    label = sys.argv[2] if len(sys.argv) > 2 else root
    print(f"## {label}\n")
    names = sorted({os.path.basename(p)[:-len(".marks")] for p in glob.glob(f"{root}/*.marks")})
    if names == ["hour"]:
        r = hour_report(root)
        json.dump(r, open(f"{root}/summary.json", "w"), indent=1)
        return
    runs = [parse_run(root, n) for n in names if n != "hour"]
    runs.sort(key=lambda r: (r["name"].split("-")[0] != "cold", r["name"]))
    json.dump(runs, open(f"{root}/summary.json", "w"), indent=1)

    table(runs, [
        ("Launch to first layer surface requested (ms)", lambda r: r["first_layer_ms"], 0),
        ("Launch to bar's first frame (ms)", lambda r: r["bar_first_frame_ms"], 0),
        ("Launch to bar's last frame within 1 s of its first (ms)", lambda r: r["bar_settled_ms"], 0),
        ("Launch to background's first frame (ms)", lambda r: r["background_first_frame_ms"], 0),
        ("Launch to CPU quiet: under 5 % of a core for 3 s (ms)", lambda r: r["startup_cpu_quiet_ms"], 0),
        ("Frames the bar drew while starting", lambda r: r["startup_frames"].get("bar"), 0),
    ], "Start")
    table(runs, [
        ("Idle window (s)", lambda r: r["idle_s"], 0),
        ("Bar frames in the idle window", lambda r: r["idle_commits"].get("bar", 0), 0),
        ("Background frames in the idle window", lambda r: r["idle_commits"].get("background", 0), 0),
        ("All frames in the idle window", lambda r: sum(r["idle_commits"].values()), 0),
        ("CPU: shell process (% of one core)", lambda r: r["idle_cpu_self_pct"], 1),
        ("CPU: shell + helpers (% of one core)", lambda r: r["idle_cpu_tree_pct"], 1),
        ("RSS: shell process (MB)", lambda r: r["idle_rss_mb"], 0),
        ("PSS: shell process (MB)", lambda r: r["idle_pss_mb"], 0),
        ("PSS: shell + helper processes (MB)", lambda r: r["idle_tree_pss_mb"], 0),
        ("Processes in the tree", lambda r: r["idle_procs"], 0),
        ("Threads in the shell process", lambda r: r["idle_threads"], 0),
    ], "Idle")
    table(runs, [
        ("Launcher left open, nothing typed: frames per second", lambda r: r["open_idle_frames"] / r["open_idle_s"], 1),
        ("Launcher left open: CPU, shell process (% of one core)", lambda r: r["open_idle_cpu_pct"], 1),
    ], "Launcher left open")
    table(runs, [
        ("1st open: shortcut to first frame (ms)", lambda r: r["opens"][0]["first_ms"], 0),
        ("1st open: shortcut to settled (ms)", lambda r: r["opens"][0]["settled_ms"], 0),
        ("Later opens: first frame, median (ms)", lambda r: med([o["first_ms"] for o in r["opens"][1:]]), 0),
        ("Later opens: first frame, worst (ms)", lambda r: max(o["first_ms"] for o in r["opens"][1:]), 0),
        ("Later opens: settled, median (ms)", lambda r: med([o["settled_ms"] for o in r["opens"][1:]]), 0),
        ("Later opens: frames drawn, median", lambda r: med([o["frames"] for o in r["opens"][1:]]), 0),
        ("`qs ipc call` alone (ms)", lambda r: med([o["ipc_ms"] for o in r["opens"]]), 0),
    ], "Launcher open")
    for tag, title in (("first", "Typing, first time in this shell process (a key every 80 ms)"),
                       ("slow", "Typing slowly (a key every 400 ms: the cost of one key)"),
                       ("fast", "Typing fast again (a key every 80 ms, shell warm)")):
        table(runs, [
            ("Keys typed", lambda r, t=tag: r["typing"][t]["keys"], 0),
            ("Key to frame, median (ms)", lambda r, t=tag: med(r["typing"][t]["latency_ms"]), 0),
            ("Key to frame, p95 (ms)", lambda r, t=tag: pct(r["typing"][t]["latency_ms"], 0.95), 0),
            ("Key to frame, worst (ms)", lambda r, t=tag: max(r["typing"][t]["latency_ms"]), 0),
            ("Client side only: key dispatched to frame, median (ms)", lambda r, t=tag: med(r["typing"][t]["dispatch_to_frame_ms"]), 0),
            ("Frames drawn while typing", lambda r, t=tag: r["typing"][t]["frames"], 0),
            ("Last key to last frame (ms)", lambda r, t=tag: r["typing"][t]["settle_ms"], 0),
        ], title)
    table(runs, [
        ("Peak RSS of the run (MB)", lambda r: r["peak_rss_mb"], 0),
        ("RSS at the end of the run, launcher used (MB)", lambda r: r["end_rss_mb"], 0),
        ("PSS shell + helpers at the end (MB)", lambda r: r["end_tree_pss_mb"], 0),
    ], "Memory after using the launcher")


if __name__ == "__main__":
    main()
