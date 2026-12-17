# X3b: review of C3 (the Lens panel)

- **Reviewed**: hecate `portal/lens-panel` @ `a479ad8` (C3, five commits), merged in a local
  trial onto `feat/portal-services` @ `01a8fa3` (Wave 3 merged); C3's hand-back, plan part 9
  (reading (a)), board `Lens` (D0, approved), the capture marks it builds on (P3's
  `panels/bar/captures.rs`, P5's `control` rows) and the compositor's `capture_sessions` (P1a).
  Also X3 #6: P3's ScreenCast e2e on the merged capture code.
- **Reviewer**: a fresh agent that wrote none of this code and changed none of it
- **Date**: 2026-12-14

How it was checked: a trial merge (local `x3b/trial`, not pushed), `nix flake check --no-build`,
the Nix checks `fmt`, `keybind-docs`, `clippy`, `test` and `hecate-shell` on the trial, a read of
every file C3 touches, and a live run on headless hecate (e2e build: renderer and key FIFO,
two 1920x1080 outputs, llvmpipe) with the real `xdg-desktop-portal` 1.22, PipeWire 1.6.9,
Crossroads, Memento and the shell from the trial, driven by P3's dbus-next client (keys through
hecate's FIFO), OBS 32.2.2 and `wf-recorder`. Shots: project files `portal/X3b/shots/`,
harness and README: `portal/X3b/harness/`. The container has 4 cores, 15 GB, no GPU, no KVM.

## Trial merge

`git merge --no-ff -X diff-algorithm=histogram origin/portal/lens-panel` onto `01a8fa3`: no
conflicts. C3 was branched off `91a1ab8` (PR #43's head before the tailscale fix); the two
don't touch the same files. The IPC target count C3 set (34) holds on the merge.

## Check results

| Check | Result |
| --- | --- |
| `nix flake check --no-build` on the trial | passes |
| Nix `fmt`, `keybind-docs`, `clippy`, `test`, `hecate-shell` (`--max-jobs 2 --cores 2`, Attic for the dependencies) | all pass. `test`: 2,156 passed, 0 failed, 25 ignored in 57 binaries (the 33 Lens tests among them); `clippy` clean |
| VM tests | not run: no KVM (C3 changes no VM test) |

## Live run

- **Who is looking, everything at once** (`x3b-who-all.png`): a real portal cast (P3's client,
  `cast-hold`), your Memento recording of headless-1, the replay buffer (turned on with `r` in
  Lens), and `wf-recorder` started from a terminal were all listed, in that order (recording,
  buffer, cast, compositor client), with the right words, dots and times. **`wf-recorder`
  started from the launcher was not** (finding 1). hecate's own list had it as session 27.
- **Stops** (`stop.sh`): `x` on the terminal `wf-recorder` ended its session, on the portal cast
  ended the cast (the client's session closed), on your recording finished the file; the
  replay buffer row turns Settings' switch off. `x` sent right after `lens capturing` did
  nothing (Arm).
- **OBS** (`x3b-who-obs.png`): its PipeWire screen source cast through Crossroads was listed as
  "a program shares headless-1" (host apps have no app id; P3's known open item, X3 #4's record).
- **Lock** (`lock.sh`, `x3b-locked.png`): with Lens open, `lock activate` took the `lens` layer
  away, Lens's two preview captures ended (only Memento's buffer session stayed, frames held by
  P1a's lock rule), and `lens open` / `lens capturing` answered "the session is locked".
- Board `Lens`: the three frames, rows and key hints follow it (finding 5 lists the drift).

## X3 #6: P3's e2e on the merged capture code

All pass on the trial (C2's flush cycle in C1's `cast.rs` included):

| Step | Result |
| --- | --- |
| screen cast through the picker, `gst pipewiresrc` consumes 120 buffers | response 0, 1920x1080, 14.2 fps (always-copy on llvmpipe) |
| restore with the token, no picker | start in 23 ms, 18.5 fps |
| window cast | 696x494, 18.6 fps |
| restore of the window (it still exists) | no picker, streams |
| cancel (Esc in the picker) | response 1 |
| **OBS 32.2.2** PipeWire screen source | picker, then streaming BGRx 1920x1080 (live in OBS's preview); OBS restarted: **no picker**, streaming again with its token |
| **window cast while its window is hidden** (workspace 4, then back) | 15.0 fps visible, 19.4 fps hidden, 18.4 fps shown again: P1a's capture clock keeps a hidden captured window going, no 1 fps fallback |
| Screenshot, non-interactive x10 | p50 65 ms, max 138 ms (1920x1080, llvmpipe, a busy container) |
| Screenshot, interactive (region board) | Enter = whole output 1920x1080, Esc = response 1 |

So the issuedb record `lens-flush-change-not-reverified` (X3 #6) is fixed: nothing to change.

## Findings

| # | Severity | Where | Finding | Blocking | Fixed in |
| --- | --- | --- | --- | --- | --- |
| 1 | high | `crates/hecate-shell/src/panels/bar/captures.rs:115` (used by `panels/lens/mod.rs` `lookers`) | **An app the shell starts is left out of "who is looking" and the bar's dot.** `marks` skips every session whose client is the shell or *a child of the shell* (`parent(p) == Some(me)`), meant for the shell's own grim and Memento. But the launcher (`launcher/apps.rs` `spawn_detached`, and `systemd-run --scope`, which execs in place) starts every app as a direct child of the shell, and so do the pad home, the games list, quick and session actions and Lens's own "open". Reproduced: `wf-recorder` from a desktop entry, started through the launcher (pid 3711, ppid = the shell), captured headless-1 as hecate session 27 and appeared in neither Lens's list nor the bar (`x3b-who-all.png`; the terminal one did). Any screen grabber started the normal way is invisible to the one place that promises to list every capture. Fix: skip only the shell's own pid and the pids of its own capture helpers (Memento's recording and replay pids, the region tool's grim while it runs), not every child; a test with a launched child that captures | yes (for C3's merge) | fixed: `portal/lens-panel` ad1ad37, re-checked live |
| 2 | high | `crates/hecate/src/protocols/toplevel_export.rs`, `handlers/image_copy_capture.rs:1013` `capture_sessions` | **`hyprland_toplevel_export_manager_v1` captures windows without being listed.** It is still a global for every unsandboxed client (`state.rs` `advertised_globals`), and `capture_sessions` lists ext-image-copy sessions, cursor sessions and wlr-screencopy but not toplevel-export frames, so the bar, Lens and the idle capture hold never see such a client. Nothing of hecate's uses it since the native shell (X2 #7 noted it as dead). Fix in P1a's area: drop the global (simplest), or list its clients as sessions with `stop_capture` support. Not C3's code, but it breaks the same promise | yes (before master / X9; C3 may merge without it) | fixed: `portal/drop-toplevel-export` 3090a7e, re-checked |
| 3 | low | `crates/hecate-shell/src/panels/lens/mod.rs:989-1000` | The three switches (what you hear, microphone, replay buffer) act on a click at once; only their keys wait for the Arm delay. The hand-back says every acting button waits. A click that lands as Lens opens can turn the replay buffer on, which starts a capture. Gate `Hear`/`Mic`/`ReplaySwitch` on `may_click()` like the buttons | no | fixed: ad1ad37 |
| 4 | low | `crates/hecate-shell/src/panels/lens/library.rs:58` `poster` | A third copy of the `ffmpegthumbnailer` helper (after Scry's two), again with no timeout and no sandbox, run as the shell's child on any `rec-*`/`clip-*` file in the folders. The scan checks for a regular file, but the poster runs later by path, so a file swapped for a FIFO (or a video that stalls FFmpeg) parks a blocking thread for good and keeps that tile in `decoding`. Same issue as the open record `preview-thumbnailer-and-fifo-hang`: one shared helper with a deadline (and `O_NONBLOCK` open + `fstat` before) fixes all three | no | Lens's copy fixed in ad1ad37; Scry's and Satchel's stay open |
| 5 | low | `crates/hecate-shell/src/panels/lens/view.rs` | Drift from the approved board `Lens`: the record frame has no "lens: record" title (the prompt line takes its place), source tiles read `HEADLESS-1` in capitals without the size, library captions lack the source ("clip 21:02 · deepwell" on the board, "clip 21:02" here), the switches sit at the left rather than the right edge, and the action reads "show in files" for "show in satchel". Small; worth one pass before H1 | no | fixed: ad1ad37 |

Not findings, already open elsewhere: no pad layout and no default key (C3's questions for
David), the session menu's recording warning (C3 left open, S3's panel), portal casts from host
apps named "a program" (`crossroads-empty-app-id-shared`, P3).

## Remote keys, consent and the library

- **Remote input** (David's 2026-12-13 decision, P5 `eis/consent.rs`): Lens is not a consent
  surface and isn't in the list, which is right: nothing in it grants access to something a
  remote controller can't already do with the keyboard and pointer it was given. Its row for a
  RemoteDesktop session stops that session through Crossroads. The consent list (portal, share,
  pairing, devices layers and the Satchel chooser) is unchanged by C3; polkit still takes remote
  keys.
- **Arm**: every acting key (`enter p c a m r s x X y d`) waits 500 ms and ignores a key held
  from before or repeating (tests plus the live `x` above); record, pause, save, stop and
  double-click open buttons wait too. Only the switches don't (finding 3).
- **Library with untrusted files**: names must match `rec-`/`clip-`/`screenshot-` and the
  extension; symlinks and non-regular files are skipped (`DirEntry::metadata`, no follow); a file
  being recorded is left out; every action re-checks folder, name and regular file
  (`actionable`) right before it acts; MP4 headers are read `O_NONBLOCK|O_NOFOLLOW` with `fstat`,
  64 boxes and a 16 MiB `moov` cap; trash is `gio trash --` (reversible, no deletion), copy passes
  the URI as `$1` (no quoting), open runs `hecate-scry`/`xdg-open` with an absolute path.
  Only the video poster falls short (finding 4).

## Checked and fine

- Lock: no surface, no keys, no subscriptions (previews stop), library/thumbnails/previews
  dropped on the lock, IPC refused; scans or thumbnails that arrive after closing are dropped.
- The bar's left click on the capture mark opens `lens capturing`; hover keeps its popup.
- `region recordRegion` always draws a region and refuses while a recording runs.
- Who rows: recording (with its clock, paused = hollow), replay buffer (hollow, "kept in
  memory"), gold remote control first among marks, then casts and compositor clients; `X`
  stops each once; the stop paths are the right ones (Memento stop, Settings switch,
  `ScreenCasts1.Stop`, `StopCapture`), all seen live except `StopCapture` on a screencopy client
  beyond the one `wf-recorder`.
- `show_in_folder` now percent-encodes the URI (C3's fix, issuedb `show-in-folder-uri-unencoded`).
- `nix/shell-package.nix` adds `ffmpegthumbnailer` and `glib` (`gio`) to the shell's PATH;
  `docs/shell.md` has the Lens entry; the IPC count test is 34.

## Summary for David

- C3 (Lens) works live with a real cast, your recording and the replay buffer listed and stopped together, and it hides itself under the lock; P3's e2e (OBS included) passes on the merged capture code, so X3 #6 is closed.
- Two blocking: apps started from the launcher are missing from "who is looking" and the bar's dot (fix in C3 before it merges), and hecate's old toplevel-export protocol lets any app capture windows unlisted (P1a, before master).
- Three small ones: switch clicks skip the Arm delay, the video thumbnailer has no timeout, and a few labels drift from the board.

## Re-check (2026-12-14)

The fixes for both blocking findings, read and run by the same reviewer:

- **Branches**: hecate `portal/lens-panel` @ `ad1ad37` (C3: #1, #3, #4, #5) and
  `portal/drop-toplevel-export` @ `3090a7e` (P1a: #2), both merged `--no-ff` in a local trial onto
  `feat/portal-services` @ `01a8fa3` (`x3b/trial2`, not pushed): no conflicts.
- **#1**: `captures::marks` now skips the shell's own pid and pids registered in
  `services/capture_helpers.rs` (Memento's recording and replay processes, held until the child is
  reaped; the region tool's grim while it runs), nothing else. Live on the trial, the same
  desktop-entry `wf-recorder` started through the launcher (ppid = the shell) is listed in Lens and
  counted in the bar's dot, together with the portal cast, your recording, the replay buffer and a
  terminal `wf-recorder`; Memento's own two sessions and Lens's previews are not listed twice
  (`portal/X3b/shots/x3b-recheck-who-all.png`). The hand-back's open question: the pad menu's
  screenshot and the Claude ask's grim showing for a second is fine and not new; both run grim
  under `sh -c`, so it was a grandchild of the shell and already listed before.
- **#2**: the global, module, XML, refresh and tests are gone, nothing else in the tree uses it,
  and `every_capture_global_is_listed_in_capture_sessions` pins the capture globals a client sees
  to ext-image-copy-capture and wlr-screencopy. Live, `hecate msg protocols` and `wayland-info`
  on the trial list only those (and `zxdg_exporter_v2`, which exports handles, not pixels).
- **#3, #4, #5**: the switches go through `Lens::switch()` (Arm); Lens's poster opens
  `O_NONBLOCK|O_NOFOLLOW`, needs a regular file and is killed after 10 s (the path, not the fd, is
  passed on, so a later swap is still possible but now bounded); the board labels follow, and the
  two kept differences are reasonable.
- **Checks on the trial**: `nix flake check --no-build` passes; Nix `fmt`, `keybind-docs`,
  `clippy` (deny warnings), `test`, `hecate-shell` and `hecate` build. `test`: 2,159 passed,
  0 failed, 25 ignored in 57 binaries, the five new tests among them. VM tests not run (no KVM).

**Verdict: nothing blocks.** C3 and the toplevel-export fix may merge into
`feat/portal-services`; X3b has no open blocking finding. Still open, not blocking: Scry's and
Satchel's thumbnailer copies (issuedb `preview-thumbnailer-and-fifo-hang`).
