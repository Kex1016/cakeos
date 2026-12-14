# P1a: Compositor capture work

- **Branch / commits**: `portal/compositor-capture` @ `3ef349e` (repo: hecate), cut from `feat/portal-services` d422e99
- **PR**: none yet (merges into `feat/portal-services` with Wave 1, after X1)
- **Date**: 2026-12-12

## What it built

All in hecate's compositor, on `ext-image-copy-capture` (and `wlr-screencopy` for the list and stop):

- **Cheaper captures** (X0 finding 5, the cheap fixes before any redesign),
  `render/capture.rs` + `handlers/image_copy_capture.rs`:
  - a session keeps **one texture** (`ShmTarget`) for shm buffers instead of a new one per
    frame. The frame stays in it, so the next capture draws only the damage (buffer age 1);
  - a session remembers which frame each client buffer last received (`buffers`, `history`,
    8 frames). A capture reads back and copies only what that buffer is missing: this frame's
    damage, the frames it missed, and the client's own `damage_buffer`. A new or unknown buffer
    gets everything. DMA-BUF frames render straight into the client's buffer at that buffer's
    age (whole when the client's damage goes beyond what hecate knows it missed);
  - the probe that decides whether a frame has damage is still its own tracker, so idle
    sessions bind nothing.
- **Hidden windows**: a window held by a capture session that nobody sees (another workspace,
  minimized, "show desktop") gets frame callbacks from a clock at its output's refresh rate,
  instead of the 1 s fallback. The clock runs only while such a window exists and not while
  locked (`captured_hidden_windows`, `update_capture_clock`).
- **Cursor sessions** (`create_pointer_cursor_session`, for cursor-as-metadata): constraints
  are the cursor image's size in ARGB8888 shm; `enter`/`leave`, `position` (the hotspot, in
  the source's buffer pixels) and `hotspot` follow the pointer every loop iteration; frames
  carry the cursor image when it changes. Works for outputs and windows (window-relative; no
  cursor while the window is hidden or the session locked). Window captures now also honour
  `paint_cursors` (embedded cursor over the window).
- **The lock**: window captures get no frame while locked (a pending frame completes after
  the unlock); output captures go on and show what the output shows, the lock screen.
  `hyprland-toplevel-export` copies wait for the unlock too (one line in
  `protocols/toplevel_export.rs`, outside the row's paths, because it would otherwise leak
  windows under the lock).
- **`capture_sessions` on hecate's IPC** (`hecate-ipc`: `Request::CaptureSessions`,
  `Request::StopCapture { id }`, `Event::CaptureSessionsChanged`, part of the full state):
  id, protocol (`ext_image_copy_capture` or `wlr_screencopy`), target (output, region,
  window id, or gone), `cursor`, and the client's pid/executable/sandbox. ext sessions are
  listed from start to end; a wlr-screencopy manager while it copied a frame in the last 2 s.
  `stop_capture` sends `stopped` (ext) or fails every further frame on that manager (wlr).
  CLI: `hecate msg capture-sessions`, `hecate msg stop-capture <id>`. Documented in
  `docs/ipc.md` and `docs/cli.md`.
- Outside the row's paths, the least needed: `state.rs` (one `capture` field),
  `ipc/payload.rs` (`client_info` split out of `ipc_clients`), and one no-op arm in
  `hecate-shell/src/ipc/compositor.rs` for the new event (P3 adds the capture dot).

## How it was checked

- 9 new tests, all pass under llvmpipe: rotating buffers get exactly what they missed (an
  off-centre window, so upside-down rows would show; a moved window clears its old place),
  the client's `damage_buffer` is copied again, a hidden captured window gets ≥ 8 frame
  callbacks in 300 ms and the clock stops with the session, nothing behind the lock (window
  frame waits, output shows the lock surface, frame completes after unlock), cursor sessions
  on an output (enter, position, hotspot, ARGB image with pixels, move, leave when hidden)
  and on a window (enters only over it, window-relative), list and stop of ext and wlr
  sessions, and the event stream. `cargo test --workspace --exclude hecate-ocr`: all pass
  (hecate 402, shell 630, the rest); hecate-ocr doesn't link in the container (its ONNX
  runtime), unrelated. `cargo clippy --workspace --all-targets -- --deny warnings -A
  dead_code`: clean. `nix flake check --no-build`: passes.
- **Numbers**, headless hecate with P0's renderer patch, 1080p60, llvmpipe, 4 cores, P0's
  `p0-cast` / `p0-sink` (`e1.sh`, 20 s), hecate CPU in % of one core:

  | Scene | No capture | Before (d422e99) | After (3ef349e) |
  | --- | --- | --- | --- |
  | 320×240 window ticking at 60 Hz, client sends full `damage_buffer` (as P0's client does) | 58 / 61 | 134 (**+75**) | 88 (**+27**) |
  | same, client sends no damage (hecate's own per-buffer tracking) | 58 / 61 | 130 (+72) | 72 (**+11**) |
  | full-screen ticker, every pixel changes every frame | 121–138 | +109 to +138 over 3 runs | +115 to +125 over 3 runs |

  Delivered 60 fps in the small-window scene before and after. The full-screen case can't
  get cheaper this way (all of it is damage): there the cost is the second draw plus the
  readback, and this container's noise (X0 #6) is larger than any difference. So: the cheap
  fixes take most of the cost off ordinary desktop captures; the redesign (copy the frame the
  output already drew instead of drawing the scene again) only matters for full-screen motion
  (games, video) and should wait for a GPU number from David's PC, as P0 said.
- Logs and the harness (`measure.sh`, `s1.sh`, and a 3-line patch to P0's `p0-cast` that
  sends no client damage when `P1A_NO_CLIENT_DAMAGE=1`): project files `portal/P1a/`. No UI,
  so no screenshots.

## X3b fix (2026-12-14, hecate `portal/drop-toplevel-export`)

- **X3b #2: `hyprland-toplevel-export` is removed**, as the plan's compositor section says once
  the share picker uses Lens. Gone: the global and its entry in `advertised_globals`
  (`hecate msg protocols`), `protocols/toplevel_export.rs`, the protocol XML,
  `refresh_toplevel_export`, and the test client's binding and its test. Nothing in hecate,
  hecate-greetd or cakeos used it (searched all three: only docs and the plan named it).
- **Guard**: `every_capture_global_is_listed_in_capture_sessions` in
  `crates/hecate/src/tests/image_copy_capture.rs` reads the globals a real client sees and
  checks that the capture ones are exactly ext-image-copy-capture (manager + two source
  managers) and wlr-screencopy, both listed by `capture_sessions`, and that
  `advertised_globals()` says the same. A new capture global fails it until it is tracked.
- `docs/protocols.md` row and the CHANGELOG updated. The "Left open" notes below about
  toplevel-export (not listed, waits under the lock) no longer apply.
- Checks (Nix, cloud, on 3090a7e): `nix flake check --no-build` passes; `checks.fmt`,
  `checks.clippy` and `checks.test` build (2,123 tests, 0 failed; hecate 452 with the new
  guard). The guard failed once as written (it matched xdg-foreign's `zxdg_exporter_v2` by
  the word "export"), so it can fail; fixed to name capture protocols only. One earlier test
  run failed `services::gamepad::tests::blockers_are_counted` in hecate-shell (no shell code
  changed; passed on the rerun), recorded as issuedb `gamepad-blockers-test-shares-global`.
  VM tests not run here (no KVM); the coordinator's re-check covers them.

## Left open

- **The DMA-BUF path is untested**: no render node in the container (headless offers shm
  only). Its buffer-age logic mirrors the shm path's, which the tests cover. C1 or the first
  PC run with OBS/Zen should confirm a dmabuf stream stays correct when a window moves.
- **Per-output modifier lists and VRR frame timing** (part 2's first bullet) need David's
  PC: constraints still offer every EGL render format/modifier for every output. P0's
  `p0-cast --constraints-only` prints them per output when someone wants them.
- **Full-screen motion still costs a second draw** (above). Before redesigning, get hecate's
  CPU/GPU per 1080p60 stream on the PC.
- `presentation_time` is still the time of the copy, not of the output's scanout (P0 #6).
- **For C1 (Lens)**: send `damage_buffer` with what each buffer really missed (the union of
  the `damage` events since that buffer was last filled), or none at all and let hecate track
  it; full damage every frame costs a full copy (the +27% row). Ask for cursor sessions for
  portal cursor mode 4 (metadata): hotspot and position arrive as events, the image as
  ARGB8888 frames only when it changes.
- **For P3 / C3**: the bar's capture dot and Lens's "who is capturing" list read
  `CaptureSessionsChanged`; filter the shell's own captures by `client.pid` (its grim
  screenshots and previews show up as wlr-screencopy for 2 s).
  `hyprland-toplevel-export` isn't listed (frame-by-frame, no session to name); it waits under
  the lock and goes away once the share picker uses Lens, as planned.
- **For X1**: the lock rule is in `refresh_frame_captures` (window frames skipped while
  `wm.is_locked()`), `cursor_position` (no cursor over a window while locked),
  `captured_hidden_windows` (no clock while locked) and `refresh_toplevel_export`. Output
  captures rely on `render_elements_for` drawing the lock screen, as the output does.
