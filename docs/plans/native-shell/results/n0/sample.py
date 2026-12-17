#!/usr/bin/env python3
"""Process sampler and quiet-waiter for the N0 bench (stdlib only).

  sample.py sample PID OUT.csv INTERVAL_S DURATION_S
      Every INTERVAL_S: RSS/PSS of PID, RSS/PSS and CPU ticks of PID plus every descendant,
      threads and fds of PID. CPU ticks of the tree are the live processes' utime+stime plus the
      reaped children PID itself accounted (cutime/cstime), so short-lived helpers are counted.
  sample.py wait-quiet PID QUIET_S MAX_S
      Returns when the tree has used under 5 % of one core for QUIET_S, or after MAX_S.
      Prints the seconds it waited.
"""
import os, sys, time

TICK = os.sysconf("SC_CLK_TCK")


def children_map():
    kids = {}
    for d in os.listdir("/proc"):
        if not d.isdigit():
            continue
        try:
            with open(f"/proc/{d}/stat") as f:
                s = f.read()
            ppid = int(s[s.rindex(")") + 2:].split()[1])
        except (OSError, ValueError):
            continue
        kids.setdefault(ppid, []).append(int(d))
    return kids


def tree(pid):
    kids, out, todo = children_map(), [], [pid]
    while todo:
        p = todo.pop()
        out.append(p)
        todo.extend(kids.get(p, []))
    return out


def stat_ticks(pid):
    with open(f"/proc/{pid}/stat") as f:
        s = f.read()
    t = s[s.rindex(")") + 2:].split()
    # fields after the comm: state ppid ... utime(11) stime(12) cutime(13) cstime(14)
    return int(t[11]) + int(t[12]), int(t[13]) + int(t[14])


def rss_pss(pid):
    rss = pss = 0
    try:
        with open(f"/proc/{pid}/smaps_rollup") as f:
            for line in f:
                if line.startswith("Rss:"):
                    rss = int(line.split()[1])
                elif line.startswith("Pss:"):
                    pss = int(line.split()[1])
    except OSError:
        pass
    return rss, pss


def snapshot(pid):
    procs = tree(pid)
    rss_t = pss_t = ticks_t = 0
    for p in procs:
        try:
            r, s = rss_pss(p)
            rss_t += r
            pss_t += s
            ticks_t += stat_ticks(p)[0]
        except OSError:
            pass
    self_ticks, reaped = stat_ticks(pid)
    rss, pss = rss_pss(pid)
    with open(f"/proc/{pid}/status") as f:
        threads = next(int(l.split()[1]) for l in f if l.startswith("Threads:"))
        f.seek(0)
        hwm = next((int(l.split()[1]) for l in f if l.startswith("VmHWM:")), 0)
    try:
        fds = len(os.listdir(f"/proc/{pid}/fd"))
    except OSError:
        fds = 0
    return {
        "rss_kb": rss, "pss_kb": pss, "hwm_kb": hwm, "tree_rss_kb": rss_t, "tree_pss_kb": pss_t,
        "procs": len(procs), "threads": threads, "fds": fds,
        "self_ticks": self_ticks, "tree_ticks": ticks_t + reaped,
    }


def sample(pid, out, interval, duration):
    cols = ["t", "rss_kb", "pss_kb", "hwm_kb", "tree_rss_kb", "tree_pss_kb", "procs", "threads",
            "fds", "self_ticks", "tree_ticks"]
    t0 = time.time()
    with open(out, "w") as f:
        f.write(",".join(cols) + f",tick_hz\n")
        while True:
            try:
                s = snapshot(pid)
            except (OSError, StopIteration):
                break
            s["t"] = round(time.time(), 3)
            f.write(",".join(str(s[c]) for c in cols) + f",{TICK}\n")
            f.flush()
            if time.time() - t0 >= duration:
                break
            time.sleep(interval)


def wait_quiet(pid, quiet, max_s):
    """Waits until the tree has used under 5 % of one core for QUIET_S in a row (and at least
    QUIET_S have passed). A log-based wait cannot work: the shell redraws its background every
    3 s even when idle, so the Wayland log never stops growing."""
    t0 = time.time()
    hist = []
    while time.time() - t0 < max_s:
        try:
            s = snapshot(pid)
        except (OSError, StopIteration):
            break
        now = time.time()
        hist.append((now, s["tree_ticks"]))
        while len(hist) > 1 and now - hist[1][0] >= quiet:
            hist.pop(0)
        if now - t0 >= quiet and now - hist[0][0] >= quiet * 0.9:
            if (hist[-1][1] - hist[0][1]) / TICK / (hist[-1][0] - hist[0][0]) < 0.05:
                break
        time.sleep(0.1)
    print(round(time.time() - t0, 2))


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[0] == "sample":
        sample(int(a[1]), a[2], float(a[3]), float(a[4]))
    elif a[0] == "wait-quiet":
        wait_quiet(int(a[1]), float(a[2]), float(a[3]))
    else:
        sys.exit(__doc__)
