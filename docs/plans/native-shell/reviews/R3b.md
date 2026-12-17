# R3b: N11 Claude and Apple desktop widgets (hecate #27)

- **Reviewed**: hecate `native/apple-claude-widgets` @ `705820b` (PR #27, the merge of `feat/native-shell` @ `f566139`
  into the branch, "with change-only polling"), against `feat/native-shell` @ `f566139`: 24 files, +5324 −8
  (`panels/widgets/{claude,claude_views,apple,apple_views}.rs`, `panels/claude/fail_toast.rs`,
  `services/apple/{airpods,drive,cider}.rs`, `services/claude/runner.rs`, tests). Hand-back `handbacks/N11.md`
  ("Second task"). Closes R3 finding 4. Shot and harness in project files `native-shell/R3b/`.
- **Reviewer**: a fresh agent that wrote none of this code
- **Date**: 2026-12-08

## Findings

| # | Severity | Where | Finding | Blocking | Fixed in |
| --- | --- | --- | --- | --- | --- |
| 1 | high | `crates/hecate-shell/src/services/idle.rs:214` (N4's), reached from `panels/widgets/mod.rs:1035` | **The `claudeBrief` or `claudeDigest` widget makes the shell burn a whole core while idle.** Either one on the desk: 3047 to 3063 CPU ticks in 30 s (about 100 % of a core) against 75 to 89 for the same desk without them; the other nine new widgets cost nothing measurable. The `hecate-services` thread spins; gdb shows it in `wl_display_read_events` from `idle.rs:214` on every sample. Both widgets `watch` the idle service (for the lock time), and the idle service's read loop clears the fd's readiness only on `WouldBlock`, but with `wayland-client`'s `system` backend (on in this build) `read()` returns `Ok(0)` when there is nothing to read, so `fd.readable()` is ready again at once and the loop never sleeps. The bug is in N4's service, not in #27, and it already hits the quick panel while it is mapped (`panels/quick/mod.rs:893`); #27 is what makes it permanent, because these desk widgets watch it for as long as they are shown. Fix in `services/idle.rs` (clear readiness after a read that returns, or use `read()`'s count), owner N4. Commits are not affected (watch is change-only), so the commit counts below hide it. | yes (for #27 and for N15's default desk) | N4 `506c251` (hecate #29), merged `14dec38`; re-checked: 3012 → 51 CPU ticks in 30 s |
| 2 | low | `panels/claude/fail_toast.rs:312` | **The failed-command toast redraws every 3 s while it is up.** It polls `failed-command.json` every 3 s and the panel has no `stamp`, so each poll redraws its surface even when nothing changed: 10 commits in 30 s with a record shown, 0 with none (measured). A `stamp` (record, answer, error, running, context) or a file watch would make it 0. | no | open |
| 3 | low | `panels/claude/fail_toast.rs:175` | **The toast's frame reads "notify: notify: nushell".** `Toast::new` already prefixes `notify: `; the other toasts pass just the app (`"claude"`, `app`). Pass `"nushell"`. See `native-shell/R3b/claude-apple-widgets.png`. | no | open |
| 4 | low | `panels/widgets/mod.rs:1045` | The brief's 60 s `ClaudeTick` is not aligned to the minute like the desk's own `ticks(60)`, so with the brief shown the desk redraws twice a minute instead of once (and the brief can start up to a minute late). Harmless at idle cost; aligning it with `ticks` or folding it into `Message::Tick` saves the extra redraw. | no | open |
| 5 | low | `services/claude/runner/tests.rs:51`, `panels/claude/fail_toast/tests.rs:45` | Not flaky in 6 runs, but two new tests still read process-wide state without `ENV_LOCK`: the runner test goes through `ask_dir()` (`XDG_STATE_HOME`, which `services/testing` sets from other tests), and the fail-toast test relies on the file's mtime changing within 20 ms (fine on ext4 and tmpfs, not on a filesystem with coarse mtimes). Take `ENV_LOCK` in the runner test; in the toast test, sleep past the mtime granularity or compare the contents. | no | open |
| 6 | low | PR #27, hand-back | **No screenshots shipped and nothing run against librepods, rclone or Cider** (the hand-back says so). I took one headless shot of all eleven widgets and the toast, all in their "not installed / nothing yet" states (`native-shell/R3b/claude-apple-widgets.png`): every widget draws, both Claude and Apple; the overlaps in it are my seeded positions, not the widgets. The playing-lyrics path (80 ms ticks while Cider plays) and the iCloud upload animation (500 ms while `uploading > 0`) were read, not measured. A run on David's PC with Cider playing would close it. | no | open |
| 7 | low | harness, not #27 | With `background.mode = "blobs"`, my headless shots showed only the compositor's blobs and no widgets at all, N10's ones included (with a wallpaper, all draw). N10's shots were all taken in wallpaper mode. Probably a harness artefact (the blobs are the compositor's), but N10 should check blobs mode once on a real session. | no | open |

## Idle measurement

N3's `r3-fix/measure.sh`, extended as `native-shell/R3b/harness/idle.sh` (seeds `desktop-widgets.json`, optional
Apple services on, optional `failed-command.json`, optional wallpaper): release build of `705820b` with N10's
`headless-outputs.patch`, headless hecate, lavapipe, wgpu, idle lock off, 15 s settle, 30 s count. The desk's default
widgets (clock, sky, timer, media, meters, network, repos and so on) are on in every run; "+9" is the new widgets
without the brief and digest: `claudeUsage, claudeSessions, claudeUpdates, claudeSettings, claudeClipboard, airpods,
icloudDrive, lyrics, queue`.

| Panels | Desk | Outputs | Commits / 30 s | CPU ticks / 30 s |
| --- | --- | --- | --- | --- |
| `background` | defaults | 1 | 10 | 46 to 81 |
| `background,claudeSessions,claudeAsk,claudeFailToast`, Apple services on | defaults + 9 | 1 | 8, 13 | 67, 78 |
| `background` | defaults | 2 | 20, 22 | 76, 79 |
| `background` | defaults + 9 | 2 | 20, 22 | 75, 89 |
| `background` | defaults + `claudeBrief` (or `claudeDigest`) | 1 or 2 | 6 to 10 a surface | **1011 to 1012 / 10 s, 3063 / 30 s** (finding 1) |
| `claudeFailToast` | record shown | 1 | 10 | 24 |
| `claudeFailToast` | no record | 1 | 0 | 19 |

The background's own 10 commits in 30 s a surface are as in R3's re-check (8); the nine new widgets add none.

## Checked and fine

- **Merge with N10's change-only work**: the conflict R3 named is resolved the right way. `Message::Poll` is gone with
  N10's sampler; `fetch_for_new` asks only for the brief file, the settings list and one clipboard read. The clipboard
  is a change-only stream (`claude.rs:332`, `cliphist` every 3 s, sends only a different entry), lyrics tick only when
  the line, the sung characters or the second change (`apple.rs:135`, keyed on the song's timing) and not at all while
  paused, the "no lyrics" countdown stops after 8 s, and the iCloud step runs only while files upload. The AirPods,
  Drive and Cider services publish through `Io::modify`, which sends only a changed state; Cider keeps a steady song's
  position unless it drifts by 0.8 s. Matches the measurements above.
- **Tests**: `cargo test --release -p hecate-shell --lib`, 6 runs in a row, 354 passed each time (R3 #3's tests among
  them). `cargo clippy --workspace --all-targets -- --deny warnings -A dead_code` is clean. `nix flake check --no-build`
  passes at `705820b`.
- **Isolation of what goes to Claude**: `services/claude/runner.rs` runs `claude -p` with `--tools ""`,
  `--strict-mcp-config`, `--disable-slash-commands`, hooks off, no session persistence, the ask panel's environment
  (no CLAUDE.md, no memory, not a bridge session), in the ask directory; input on stdin only. Brief, digest, notes,
  clipboard and fail-toast runs start only on a press (the brief also on its own schedule when the user turned it on,
  never while locked); each widget's "sent" shows the text.
- **Settings proposals**: `parse_proposal` takes only `key = value` on the first line, a key that already exists, not
  secret-like, with the same JSON kind as now, and nothing is written before "apply".
- **Permission answers from the sessions widget** go only to a request still pending for that session, and only on a
  press (N11's rule from R3 holds). "Open in terminal" runs the configured terminal in the session's directory; the
  session's data is not put in the command line.
- **Toast stacking**: `claudeFailToast` reads the sessions panel's toast height from an atomic written in
  `ClaudeSessions::surfaces`; the core reconciles panels in list order and sessions comes first, so it is never a pass
  behind.
- **Mixed mode**: the sessions and usage widgets read the native bridge only when `claudeSessions` is a native panel
  (one socket), as the hand-back says.

## Summary for David

#27 can merge once N4 fixes one thing: the idle service spins a whole core whenever something watches it, and the new Claude brief and digest widgets watch it all the time.
Otherwise the merge with N10's change-only polling is right: the nine other Claude and Apple widgets add no redraws at idle, the tests passed 6 times in a row, and clippy and `nix flake check` pass.
Small things left: the fail toast redraws every 3 s while it is up and its frame says "notify:" twice, and nothing has run against real AirPods, iCloud or Cider yet.
