# N16: the native shell against N0 and N1's bar

- **Task**: N16, Opus, 2026-12-09. Hand-back: [`../handbacks/N16.md`](../handbacks/N16.md).
- **What was measured**: the native shell (`crates/hecate-shell`), every panel native (the set
  N15 makes the default), at its defaults: default desktop widgets on the blob desktop, idle lock,
  screen-off and suspend turned off as in N0's bench. Two builds:
  - **fixed**: N15's tree (`native/remove-quickshell` `00865c2`) plus a one-line scratch fix for
    the blob desktop's widgets (`panels/widgets/mod.rs:580`, below), store path
    `/nix/store/d2a2v8xm…-hecate-shell-1.0.0`. This is what a user gets once that bug is fixed,
    and it is the build for the hour and for every memory figure.
  - **unfixed**: `feat/native-shell` `ec979dc` (`/nix/store/4qp0q4v2…-hecate-shell-1.0.0`). On
    this tree the default blob desktop lays its widgets out at 0x0 and draws none of them (the
    bug), so its memory figures are low by about 50 MB. Its latencies are kept: they were taken
    on a quiet machine, and nothing in them draws the desk (see "Which run each row comes from").
- **Where**: the same kind of machine and set-up as N0: a 4-vCPU Xeon 2.3 GHz cloud VM with 16 GB
  and no GPU, headless hecate (the e2e build, `nix/tests/e2e-hecate.nix`: a GLES renderer on
  llvmpipe so layers are composited), the shell on wgpu over Mesa lavapipe (LLVM 21.1.8), MSAA x4,
  1920x1080 outputs. N0 had one output; the start, idle and launcher runs here have **two**, so
  "bar on every output" means both. The hour run has one output, like N0's.
- **Method**: N0's bench (`results/n0/bench.sh`) pointed at the native shell (namespaces
  `hecate-shell:*`, IPC `hecate-shell msg`, 100 synthetic apps, `wtype` typing `sample app 07`),
  3 cold runs (page cache dropped, Mesa shader cache deleted) and 3 warm ones, medians.
  Times are from the shell's own `WAYLAND_DEBUG` log (a frame is a buffer attached and committed to
  a layer surface) joined with the bench's marks; CPU and memory from `/proc` every second (15 s in
  the hour run).
- **Raw data and scripts**: project files `native-shell/N16/perf/`: `two/` (unfixed, quiet
  machine) and `two-fixed/` (fixed, while two TCG VM tests ran) start/idle/launcher on two
  outputs; `nometers/` the idle check without the meters and network widgets (unfixed);
  `hour-fixed/` the hour (fixed; `hour/` is the same on the unfixed build); `scripts/` bench.sh,
  run.sh, sample.py, parse.py. Each run has `<run>.log` (Wayland), `.marks`, `.csv` (samples),
  `tables.md` (all tables).
- **Parser fix**: the native shell binds two `wl_keyboard`s and each receives every key. N0's parser
  counted each key twice, which made its per-key estimate drift (a first pass said 694 ms per key).
  `parse.py` now counts a key once; the corrected figures agree with the raw log, where every key is
  followed by a launcher frame 10 to 35 ms later.

## Against N1's bar and N0

| Measure | N1's bar (pass / fail) | N0 (QML shell) | N16 (native) | Result |
| --- | --- | --- | --- | --- |
| Start to bar drawn on every output | ≤ 0.5 s and faster than N0 / slower than N0 | 1.23 s (bar's first frame, one output) | **0.33 s** median on two outputs, quiet machine (cold 0.42 to 0.45 s, warm 0.22 to 0.24 s); first layer requested at 39 ms. Fixed build with two VM tests running: 0.69 s (cold 0.89 to 0.96, warm 0.32 to 0.49) | **pass** |
| Launcher: key to frame (client's dispatch to its next frame, N1's convention) | ≤ 16 ms / > 33 ms | 19 ms | **10 ms** one key at a time; 20 to 21 ms typing at 80 ms a key | **pass** one key at a time; typing fast is between the two marks |
| Launcher: key injected to frame | – | 18 ms one at a time; first typing stalled 1.2 s, then 17 ms | **12 ms** one at a time (worst 15 ms); 21 ms typing fast the first time (no stall), 23 ms again | better than N0 |
| Launcher: shortcut to first frame | – | 108 ms (first open 156 ms) | **31 ms** (first open 34 ms); the pixelate-in settles at 585 ms (N0's animation: 0.63 s). Hour, fixed build, under load: 22 to 78 ms | better than N0 |
| Idle: redraws with nothing changing | 0 / any steady redraw | background 11 frames in 30 s, bar 0 to 1 | default widgets: background **19 frames in 30 s** on two outputs (about 9 each; unfixed 18), bar 1 to 2 (the clock). Without the meters and network widgets: **3 a minute per output** (the minute's clock, plus 2 from the repos widget's 60 s poll) | **fail** (see below) |
| Idle CPU | – | 0.8 % of a core (1.0 % with helpers) | fixed: 1.2 % on two outputs with the default widgets (two VM tests running), **0.8 %** on one output over the hour; unfixed, quiet: 1.1 % on two outputs, 0.6 % on two outputs without the meters and network widgets | about N0 |
| RSS, bar + launcher | ≤ 150 MB and below N0 / above N0 | 286 MB idle, 523 MB peak, 332 MB after using the launcher | fixed, two outputs: **278 MB** idle, 354 MB peak, 312 MB after; one output (the hour): 235 MB at start, **249 MB** idle, 313 MB after the launcher | below N0 (one output: 37 MB less), above 150 MB: **neither** |
| After an hour idle | – | RSS 330 MB flat, 0.9 % CPU, launcher as fast | fixed: RSS **249 MB** flat from minute 5 to 60, **0.8 %** CPU (0.8 % with helpers), launcher first frame 73, 42, 32 ms before and 22, 78, 42 ms after (two VM tests running; unfixed on a lighter load: 39 to 46 ms both ends) | better than N0 |
| Start to CPU quiet (under 5 % for 3 s) | – | 1.88 s | **0.46 s** quiet machine (fixed, under load: 1.07 s) | better than N0 |
| Closure | – | 4.0 GiB (706 paths) | **2,651 MiB** (495 paths), the `hecate-shell` package on N15's tree; the binary alone 133 MiB (28 paths) | 36 % smaller |
| IME | fcitx5 commits CJK text | – | not re-measured (N7: passes) | – |
| Lock surface | locks both outputs, survives unplug | – | the VM test locks both outputs (screenshots `lock`, `lock-headless-2`); see the hand-back for its run; unplug not re-tested (N13: passes) | pass (N13), VM run in the hand-back |

### Which run each row comes from

- **Latencies** (start, launcher, keys) are from `two/` on a quiet machine. The fixed build's
  `two-fixed/` ran while two TCG VM tests (4 vCPUs between them) shared the 4 cores, and every
  latency in it is 2 to 5 times longer (key to frame 51 ms, first frame 76 ms): that is the load,
  lavapipe and llvmpipe being CPU renderers. The fix changes only how the desk is laid out; the
  launcher is its own surface and the desk does not redraw while it opens or takes keys, so the
  quiet figures stand for the fixed build. A quiet re-run of the fixed build was not possible before
  the session's time ran out.
- **Memory and CPU** do not depend on the load: they come from the fixed build (`two-fixed/`,
  `hour-fixed/`). The unfixed figures (224 MB idle on two outputs, 223 MB over the hour) are about
  50 MB low because no widget was drawn.

### Idle redraws

The bar asks for 0 redraws when nothing changes. With the default widgets the background (the desk)
redraws about every 3 s per output, because the meters and network widgets show the CPU, memory and
network rates and their sampler sends a reading whenever those change (`panels/widgets/sampler.rs`),
and every reading redraws the whole desk. On this VM the rates change at nearly every sample. That
is a change being drawn, and it costs the same as N0's QML background (0.37 frames a second there,
0.34 a second here over the hour), so it is not a regression; but it is not 0.

With those two widgets off, what is left is once a minute per output for the clocks (bar and desk),
which change, and **two desk redraws a minute per output that draw nothing new**: the repos widget's
60 s timer sets `repos_loading` and then stores the same list again (`panels/widgets/mod.rs:749`
and `:762`), each a message, each a full redraw. That is the steady redraw the bar fails on (N10's
widgets; small, not blocking).

### The hour

Fixed build, one output, idle lock off, the launcher opened 3 times and typed into twice at both
ends (N0's method). The hour ran while the end-to-end VM tests (TCG) used the other cores, so its
latencies carry that load; its CPU and memory are per process and are not affected.

| minute | shell RSS (MB) | shell PSS (MB) | processes | threads | fds |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 0 (launcher not yet used) | 235 | 189 | 2 | 39 | 43 |
| 5 | 249 | 202 | 2 | 39 | 43 |
| 30 | 249 | 202 | 2 | 40 | 43 |
| 60 | 249 | 202 | 2 | 40 | 43 |
| 61 (launcher used again) | 313 | 254 | 2 | 41 | 46 |

Frames in the 60 idle minutes: background 1,211 (0.34 a second, the meters as above; N0 1,381),
bar 60 (the clock; N0 60). No growth: RSS is the same from minute 5 to 60 to the kilobyte. The
unfixed build's hour (`hour/`) has the same shape 26 MB lower (223 MB flat, 0.6 % CPU).

### In the VM test (TCG, not comparable)

Under TCG (no KVM) everything is tens of times slower; these are not budgets, only what the test
saw: shell start to a bar on both outputs 26 s; per-step times are in the hand-back.

## Closure

| | MiB |
| --- | ---: |
| `hecate-shell` on N15's tree (00865c2), 495 paths | 2,651 |
| of which tesseract's `all` language data (OCR region tool) | 1,015 |
| python 3.14 + python 3.13 | 137 + 128 |
| rclone | 106 |
| flite (narrator) | 60 |
| perl | 55 |
| the shell binary alone (`hecate-shell-native`), 28 paths | 133 (of which its own store path 41) |
| N15's figure for the same package before (QML + native) | 4,182 |
| N0's (QML shell) | 4,119 MB (3,928 MiB) |

NAR sizes from `nix path-info -S`. What is left is not the shell: three quarters of the closure is the
commands it runs (tesseract, two Pythons, rclone, flite, ffmpeg, GTK for the portals).

## Not measured

- A real GPU (N0's `run-on-pc.sh` would need porting to the native IPC; not done).
- The fixed build's latencies on a quiet machine (see above).
- `nometers/` was run on the unfixed build only; with the fix the desk draws its widgets, which
  does not add redraws (the redraws come from messages, not from layout).
