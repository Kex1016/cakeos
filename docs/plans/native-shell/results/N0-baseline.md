# N0: baseline of today's shell

- **Task**: N0, Sonnet, 2026-12-07. Scripts and how to rerun: [`n0/README.md`](n0/README.md).
- **What was measured**: the shell as it is on `hecate` master 62d5fcd (`hecate-shell` 0-unstable-26fe30f,
  Quickshell 0.3.1, Qt 6.11.2), at its defaults, on headless hecate with Mesa's software Vulkan
  (lavapipe, LLVM 21.1.8), one 1920x1080 output. A 4-vCPU Xeon 2.3 GHz cloud VM with 16 GB and no GPU.
- **Not measured yet**: a real GPU. `n0/run-on-pc.sh` does the same on David's PC (see the last section).
- **Raw logs**: project files `native-shell/N0/`.

## The numbers N1 and later tasks compare against

Medians of 3 cold and 3 warm runs ("cold" = page cache dropped and Mesa/Qt caches deleted).
Where cold and warm differ the range is given.

| Measure | N1's pass mark | Today's shell |
| --- | --- | --- |
| Start to bar drawn | ≤ 0.5 s, and faster than N0 | bar's first frame **1.23 s** (warm 0.89 to 1.24 s, cold 1.23 to 1.38 s); its content is final 40 ms later. First layer surface requested at 0.62 s |
| Launcher: key to frame | ≤ 16 ms | **18 ms** median per key typed one at a time (p95 23 ms, worst 30 ms); 17 ms typing fast once warm. The client's own dispatch-to-frame figure, which is what N1 reports, is 19 ms |
| Launcher: shortcut to first frame | – | **108 ms** (first open 156 ms), of which 42 ms is the `hecate-shell-ipc` process; the open animation then runs 26 frames for about **0.63 s** |
| Idle (nothing changing) | 0 redraws | the background draws once every 3 s (**11 frames in 30 s**), the bar 0 to 1; **0.8 %** of a core for the shell, **1.0 %** with its helpers. Same with the launcher left open (0.4 frames/s, 1.1 %) |
| RSS, bar + launcher | ≤ 150 MB, and below N0 | **286 MB** at idle (bar, background and widgets, launcher never opened); **523 MB** peak after using the launcher and **332 MB** after closing it (PSS with helpers 338 MB) |
| After an hour idle | – | RSS **330 MB**, flat from minute 5; **0.9 %** CPU; launcher as fast as before (see "One hour") |
| Closure size | – | **4.0 GiB** (706 store paths); the QML itself is 18 MB (366 files) |

For comparison, N1 measured (on a hecate with a measuring patch, two outputs, 400 launcher entries,
28 keys at 120 ms, so not exactly the same set-up): iced bar at 137 ms, launcher key to frame 6.3 ms,
138 MB, 0 idle redraws; gpui 225 ms, 2.1 ms, 178 MB, 0. N1's key-to-frame is the client's dispatch of
the key to its next commit, so the like-for-like N0 figure is the 19 ms client-side row, not an injection-to-frame one. Both halves of the bar that were waiting on
N0 ("faster than N0", "below N0") hold for both toolkits: 0.9 to 1.2 s here against 0.14 to 0.23 s
there, and 286 to 523 MB against 138 to 178 MB. N0's RSS also carries the wallpaper layer, the
desktop widgets and everything else the shell loads, which N1's spike has no counterpart for.

## What the baseline shows that the plan didn't say

1. **Idle is not idle.** The background layer commits a frame every 3 seconds, forever, and the
   shell's CPU never reaches zero (0.8 to 1.0 % of a core, about 30 CPU-seconds an hour).
2. **A locked screen costs five times an idle desktop.** The shell sits at about
   **4.9 % of a core while the screen is locked**: the lock surface commits 2 frames a second for as long as it is up
   (an open launcher, by contrast, is as quiet as the desktop: 0.4 frames/s, 1.1 %).
   The shell locks after 300 s without input, switches the screen off after 600 s and suspends after 3 h
   (`HecateIdle.qml`), so on a machine left alone this is the state it spends most of its idle time in.
   My first two hour runs were this, not an idle desktop; one is kept below as the locked-hour result.
3. **The launcher's first typing stalls.** Typing `sample app 07` at 80 ms per key into a launcher with
   100 matching apps froze it for about **1.2 s** after the first key (the 12 later keys were all
   delivered together when it came back). Once warm, the same typing costs 17 ms per key. How long
   the stall is depends on how many entries match; the PC run uses your own app list.
4. **Memory after use stays up.** Opening and using the launcher takes the shell from 286 MB to a 523 MB
   peak, and it settles back to only 332 MB: lazy loaders don't give their memory back.
5. **The closure is dominated by things that are not the shell.** 1.0 GB is tesseract's language data
   for every language (`tesseract-5.5.3` with `all` traineddata, for the OCR region tool). The Python
   environment adds 397 MB that nothing else needs (numpy 52 MB, opencv 91 MB with blas, lapack,
   openblas, ffmpeg-headless and protobuf under it); 391 MB of that goes away when the image scripts
   move to Rust (N6a), leaving python itself, `requests` and `google-auth`. Other big ones: Qt declarative
   167 MB, deno 138 MB (via yt-dlp), a second Python (3.13, 129 MB), rclone 106 MB, Breeze icons 66 MB.
6. **Log noise worth knowing about**: every run logs `PixelGrid.qml[46]: TypeError: Value is undefined`
   about 180 times and a binding loop in `WidgetsLoader.qml:112`; with no D-Bus the shell also warns
   about UPower, notifications, SNI, polkit and pipewire. None of it stops the shell.
7. **The headless set-up cannot run Qt's usual GL path**: headless hecate offers no `linux-dmabuf`, so
   Qt says "EGL not available" and no window opens. The bench sets `QSG_RHI_BACKEND=vulkan` over lavapipe,
   which is the stack N1's spike used. On David's PC the shell uses whatever Qt picks by default, so the PC
   numbers are not directly comparable to these; they are the real-GPU numbers.

## One hour

Two kinds of hour, one shell process each, started at launch, with the launcher opened and typed
into once at the start and once at the end. Sampled every 15 s; frames from the Wayland log.

**Idle desktop** (the shell's idle lock, screen-off and suspend turned off in the bench's config; the
real defaults are 300 s, 600 s and 3 h):

| minute | shell RSS (MB) | PSS with helpers (MB) | processes | threads | fds |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 0 (idle, launcher not yet used) | 288 | 289 | 4 | 25 | 64 |
| 5 (after the first launcher use) | 332 | 339 | 4 | 26 | 67 |
| 30 | 332 | 338 | 4 | 26 | 67 |
| 60 | 330 | 336 | 4 | 26 | 67 |
| 61 (launcher used again) | 389 | 395 | 4 | 28 | 71 |

- **No growth.** RSS is flat within 5 MB from minute 5 to 60, and the launcher after the hour is as fast
  as before it (the 389 MB at minute 61 is the launcher's own load, as at minute 1).
- **Steady redraws, as at the start:** the background committed 1,381 frames in the hour (0.38 per second)
  and the bar 60 (one a minute, the clock). CPU: **0.9 %** of a core for the shell, **1.1 %** with helpers.
- **Launcher before / after the hour:** first open 241 ms / 101 ms to the first frame, later opens 118 and 128 ms / 83 and 94 ms,
  settled in about 640 / 610 ms; one key at a time 20 ms / 21 ms; fast typing 1,066 ms (the first-typing stall) / 15 ms.

**Locked screen** (the shell's default: it locked itself 4 min 55 s into the run and stayed locked for
the other 55 minutes; measured once by accident, then kept): the bar's surface is destroyed and not
replaced, the lock surface commits **2.0 frames a second**, and the shell uses **4.9 %** of a core
(4.9 % with helpers); the background commits 0.03 a second. RSS stays flat at 366 to 378 MB. That is 5 to 6 times the idle desktop,
and it is where a PC left alone spends its time.

## Closure

| | MB |
| --- | ---: |
| `hecate-shell` closure (706 paths) | 4,119 |
| of which tesseract language data (`all`) | 1,016 |
| of which the Python environment's own paths (numpy, opencv, blas, lapack, ffmpeg-headless, protobuf, ...) | 397 |
| qtdeclarative | 167 |
| deno (via yt-dlp) | 138 |
| python 3.14 + python 3.13 | 137 + 129 |
| rclone | 106 |
| the shell package itself (366 QML files, assets) | 18 |
| `hecate` compositor closure, for reference | 397 |

(Sizes are NAR sizes from `nix path-info`, measured on the flake's nixpkgs.) A machine with the shell
already downloads only what its system doesn't have in common; this is the whole closure.

## Full tables

*Corrected 2026-12-08 (R0 finding 1): key times now use wtype's measured spacing, not its nominal delay; the first version said 52 and 48 ms.*

Headless hecate, lavapipe, 1920x1080, `bench.sh headless` (3 cold, then 3 warm runs). The first
typing pass is the one that stalls; "slow" is one key at a time; "fast again" is the same typing
once the shell has done it before.

| Start | cold-1 | cold-2 | cold-3 | warm-1 | warm-2 | warm-3 | median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Launch to first layer surface requested (ms) | 571 | 669 | 693 | 573 | 571 | 831 | **621** |
| Launch to bar's first frame (ms) | 1228 | 1378 | 1319 | 928 | 893 | 1240 | **1234** |
| Launch to bar's last frame within 1 s of its first (ms) | 1271 | 1425 | 1359 | 951 | 991 | 1273 | **1272** |
| Launch to background's first frame (ms) | 1144 | 1285 | 1237 | 696 | 815 | 1158 | **1151** |
| Launch to CPU quiet: under 5 % of a core for 3 s (ms) | 1896 | 2159 | 1956 | 1528 | 1299 | 1870 | **1883** |
| Frames the bar drew while starting | 3 | 2 | 2 | 2 | 2 | 3 | **2** |

| Idle | cold-1 | cold-2 | cold-3 | warm-1 | warm-2 | warm-3 | median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Idle window (s) | 30 | 30 | 30 | 30 | 30 | 30 | **30** |
| Bar frames in the idle window | 1 | 1 | 0 | 0 | 0 | 1 | **0** |
| Background frames in the idle window | 11 | 11 | 12 | 10 | 10 | 11 | **11** |
| All frames in the idle window | 12 | 12 | 12 | 10 | 10 | 12 | **12** |
| CPU: shell process (% of one core) | 0.7 | 0.9 | 0.8 | 0.9 | 0.7 | 1.0 | **0.8** |
| CPU: shell + helpers (% of one core) | 0.9 | 1.2 | 1.0 | 1.1 | 1.0 | 1.2 | **1.0** |
| RSS: shell process (MB) | 287 | 287 | 288 | 274 | 285 | 276 | **286** |
| PSS: shell process (MB) | 283 | 283 | 284 | 271 | 281 | 272 | **282** |
| PSS: shell + helper processes (MB) | 293 | 293 | 294 | 281 | 291 | 282 | **292** |
| Processes in the tree | 4 | 4 | 4 | 4 | 4 | 4 | **4** |
| Threads in the shell process | 26 | 26 | 25 | 26 | 26 | 26 | **26** |

| Launcher left open | cold-1 | cold-2 | cold-3 | warm-1 | warm-2 | warm-3 | median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Launcher left open, nothing typed: frames per second | 0.5 | 0.4 | 0.4 | 0.4 | 0.4 | 0.5 | **0.4** |
| Launcher left open: CPU, shell process (% of one core) | 0.8 | 0.9 | 1.1 | 1.0 | 1.1 | 1.1 | **1.1** |

| Launcher open | cold-1 | cold-2 | cold-3 | warm-1 | warm-2 | warm-3 | median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1st open: shortcut to first frame (ms) | 177 | 187 | 219 | 125 | 134 | 124 | **156** |
| 1st open: shortcut to settled (ms) | 692 | 704 | 737 | 647 | 652 | 643 | **672** |
| Later opens: first frame, median (ms) | 95 | 94 | 111 | 112 | 105 | 122 | **108** |
| Later opens: first frame, worst (ms) | 117 | 108 | 130 | 139 | 133 | 135 | **132** |
| Later opens: settled, median (ms) | 610 | 613 | 629 | 631 | 628 | 642 | **628** |
| Later opens: frames drawn, median | 26 | 26 | 26 | 26 | 26 | 26 | **26** |
| `qs ipc call` alone (ms) | 39 | 34 | 45 | 49 | 37 | 49 | **42** |

| Typing, first time in this shell process (a key every 80 ms) | cold-1 | cold-2 | cold-3 | warm-1 | warm-2 | warm-3 | median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Keys typed | 13 | 13 | 13 | 13 | 13 | 13 | **13** |
| Key to frame, median (ms) | 809 | 546 | 700 | 948 | 717 | 791 | **754** |
| Key to frame, p95 (ms) | 1235 | 971 | 1126 | 1374 | 1143 | 1216 | **1179** |
| Key to frame, worst (ms) | 1320 | 1056 | 1211 | 1459 | 1228 | 1301 | **1264** |
| Client side only: key dispatched to frame, median (ms) | 13 | 8 | 25 | 14 | 13 | 11 | **13** |
| Frames drawn while typing | 4 | 4 | 4 | 4 | 4 | 4 | **4** |
| Last key to last frame (ms) | 974 | 552 | 819 | 1021 | 818 | 871 | **845** |

| Typing slowly (a key every 400 ms: the cost of one key) | cold-1 | cold-2 | cold-3 | warm-1 | warm-2 | warm-3 | median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Keys typed | 13 | 13 | 13 | 13 | 13 | 13 | **13** |
| Key to frame, median (ms) | 20 | 17 | 17 | 22 | 19 | 15 | **18** |
| Key to frame, p95 (ms) | 24 | 21 | 22 | 26 | 28 | 23 | **23** |
| Key to frame, worst (ms) | 31 | 25 | 31 | 28 | 31 | 26 | **30** |
| Client side only: key dispatched to frame, median (ms) | 20 | 17 | 18 | 21 | 19 | 15 | **19** |
| Frames drawn while typing | 23 | 23 | 23 | 23 | 23 | 23 | **23** |
| Last key to last frame (ms) | 222 | 230 | 221 | 246 | 224 | 216 | **223** |

| Typing fast again (a key every 80 ms, shell warm) | cold-1 | cold-2 | cold-3 | warm-1 | warm-2 | warm-3 | median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Keys typed | 13 | 13 | 13 | 13 | 13 | 13 | **13** |
| Key to frame, median (ms) | 19 | 11 | 22 | 17 | 18 | 16 | **17** |
| Key to frame, p95 (ms) | 26 | 15 | 31 | 22 | 23 | 26 | **24** |
| Key to frame, worst (ms) | 34 | 17 | 36 | 24 | 33 | 31 | **32** |
| Client side only: key dispatched to frame, median (ms) | 20 | 14 | 23 | 19 | 19 | 15 | **19** |
| Frames drawn while typing | 14 | 14 | 14 | 14 | 14 | 14 | **14** |
| Last key to last frame (ms) | 237 | 213 | 238 | 225 | 230 | 252 | **233** |

| Memory after using the launcher | cold-1 | cold-2 | cold-3 | warm-1 | warm-2 | warm-3 | median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Peak RSS of the run (MB) | 530 | 531 | 526 | 519 | 520 | 520 | **523** |
| RSS at the end of the run, launcher used (MB) | 334 | 333 | 335 | 325 | 331 | 328 | **332** |
| PSS shell + helpers at the end (MB) | 340 | 339 | 341 | 331 | 337 | 334 | **338** |


## For David: real-GPU numbers

On your PC, in a terminal inside the hecate session:

```sh
cd <your cakeos checkout>/docs/plans/native-shell/results/n0
bash run-on-pc.sh
```

It takes about 12 minutes and needs your sudo password once (to drop the page cache between cold
runs; `NO_SUDO=1 bash run-on-pc.sh` skips that). It **stops your hecate-shell for the duration**
(no bar, no launcher), starts the shell itself six times, opens and closes the launcher and types
`terminal emulator` into it, so leave the keyboard and mouse alone, and starts your unit again at
the end (also if you press Ctrl+C). Close games and browsers first for cleaner numbers.

It prints the same tables as above and writes `pc-<hostname>-<date>.tar.gz` next to the script
(machine facts, GPU, what Qt Quick rendered with, the logs). Paste the tables here, or put the
tarball in the thread, and I will record them in `results/` as the PC column.
