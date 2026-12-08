# N0 bench scripts

Measures today's QML shell (Quickshell 0.3.1 + end4-pC, hecate's `hecate-shell`) the way N1
and later tasks will measure the native one. Results: [`../N0-baseline.md`](../N0-baseline.md).

| File | What it is |
| --- | --- |
| `run-headless.sh <hecate checkout>` | builds what the headless bench needs with Nix and runs it |
| `bench.sh headless\|live` | the bench itself: starts the shell, idles, opens the launcher, types |
| `run-on-pc.sh` | wrapper for David's PC: `bench.sh live`, then the report and a `.tar.gz` |
| `sample.py` | stdlib-only process sampler (RSS, PSS, CPU ticks of the shell and its helpers) and CPU-quiet waiter |
| `parse.py <out dir> [label]` | turns a bench folder into the markdown tables (and `summary.json`) |
| `data/` | the numbers behind `N0-baseline.md` (`summary.json` of each run); raw logs are in the project files `native-shell/N0/` |

## Running it

```sh
# cloud box or any Linux with Nix, no GPU: own hecate (--backend headless) + the shell on lavapipe
OUT=/tmp/n0 ./run-headless.sh ~/hecate            # cold x3, warm x3: about 9 minutes
OUT=/tmp/n0-hour HOUR=1 ./run-headless.sh ~/hecate # one process for an hour, launcher before and after
python3 parse.py /tmp/n0 "headless hecate, lavapipe, 1920x1080"

# David's PC, inside the hecate session (it stops and restarts the hecate-shell unit)
bash run-on-pc.sh            # about 12 minutes; HOUR=1 for the hour run
```

`bench.sh` is configured by environment variables, listed in its header (`COLD_RUNS`, `WARM_RUNS`,
`IDLE_S`, `OPENS`, `TYPE_TEXT`, `KEY_DELAY_MS`, `SLOW_DELAY_MS`, `HOUR_S`).

## What is measured, and how

Everything is read off the shell's own Wayland traffic (`WAYLAND_DEBUG=client`, `TZ=UTC`, wall clock
to the microsecond) joined with timestamps the bench writes before it acts. A **frame** is an
attach followed by a commit on a surface: the moment it reaches the compositor. Surfaces are told
apart by their layer-shell namespace (`quickshell:bar`, `quickshell:background`,
`quickshell:overview` = the launcher).

| Measure | From | To |
| --- | --- | --- |
| first layer surface | `hecate-shell` launched | first `get_layer_surface` |
| bar's first frame | launch | first buffer committed on the bar |
| bar's last frame within 1 s of its first | launch | last bar commit up to 1 s after its first |
| CPU quiet | launch | start of the first 3 s window under 5 % of one core (tree of processes) |
| idle | a 30 s window after CPU quiet | frames per surface; CPU from the sampler's tick counters (`utime+stime`, plus reaped children for the tree) |
| launcher open | the moment `hecate-shell-ipc shortcut trigger searchToggle` is started (so it includes that process's own start, about 40 ms: hecate's Mod+A bind spawns it the same way) | first frame of the launcher surface; and its last frame before 1.5 s of low CPU ("settled") |
| typing | key `i` injected = first key's arrival + `i` x delay (one `wtype -d` process, so one keymap) | next frame of the launcher surface |

Notes on typing: the client's own dispatch time is no use as the start (a busy client dispatches
queued keys late, which hides exactly the latency we want), so the injection time is computed.
That is exact when the shell is idle at the first key, which the bench makes sure of.
"Slow" typing (400 ms apart) is the cost of one key with no queue; "first" and "fast" (80 ms
apart) show what a backlog does.

Memory: `RSS` and `PSS` of the shell process, and PSS summed over the shell and every process it
started (`hecate msg` and the like). PSS splits shared pages fairly, so it is what the shell costs on top of
the rest of the system.

## Caveats

- **Headless hecate has no GPU path.** It advertises `wl_shm` and no `linux-dmabuf`, so Qt's
  default OpenGL/EGL backend cannot start ("EGL not available"). The bench sets
  `QSG_RHI_BACKEND=vulkan` over Mesa's software Vulkan driver (lavapipe), which draws into shared
  memory. That is the same stack N1's gpui and iced builds will run on, so the numbers are
  comparable with theirs, but they say nothing about a real GPU: that is what `run-on-pc.sh` is for.
- One output (1920x1080); headless hecate cannot make a second one.
- The headless launcher is given 100 synthetic desktop entries ("Sample App 001" ...), typed text
  is `sample app 07`. On the PC it is your real app list and `terminal emulator`.
- The Quickshell config is the shell's defaults with no `config.json`; `first_run.txt` is
  pre-created so the welcome window does not cover the bar.
- Wall clock on a shared cloud VM: expect a few percent of noise between runs.
- **Run one shell at a time.** `qs ipc` talks to whichever shell is running, so a second shell (or a test of
  `run-on-pc.sh`) next to a measurement answers its shortcuts and spoils it.
- **The shell locks itself** after 300 s of no input (screen off at 600 s, suspend at 3 h). Short runs never
  get there; `HOUR=1` writes a config that turns all three off (`NO_IDLE_LOCK=0` keeps them: that is the
  locked-screen hour in the report).
- **Key spacing.** `wtype -d N` really spaces keys by N plus about 5 ms; `parse.py` measures that from the slow
  typing pass and adds it, rather than trusting the nominal delay (R0 finding 1).
