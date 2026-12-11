# RG1: Gamepad input review

- **Reviewed**: hecate, each against `feat/native-shell` @ `e3fb086`:
  G1 `native/pad-service` @ `5c4311d`, G2 `native/input-activity` @ `3d1926a`,
  G3 `native/kit-pad-layer` @ `93bb93d`, G4 `native/games-library` @ `aa5e005`,
  G5 `native/controller-home` @ `715b250`, G6 `native/pad-layouts` @ `02a09d0`,
  G7 `native/pad-shell-menu` @ `eb076e4`, G12 `native/pad-mapping` @ `cfca903` (on G7),
  G8 `native/gamepad-vm-test` @ `fe6dd52` (+ trial `native/gamepad-vm-trial` @ `199d54c`),
  G10 `native/pointer-lock-rule` @ `34f0b55`, N7b `native/launcher-detach` @ `a1aa9d4`,
  N6b `native/power-chips-notify-progress` @ `c3f3171`; cakeos `plan/native-shell`
  (`results/G0/`, the hand-backs). The RG1 row's four checks were read line by line
  (`panels/gamepad/menu/{evdev,button,mod,mapping}.rs`, `services/gamepad/{owner,procs,mode,activity,mod}.rs`,
  `crates/hecate/src/ipc/activity.rs`); G3 to G6, G8, G10, N7b and N6b were read for how they
  touch pad input, not line by line. Tests were not re-run (the owners report them green; the
  merge runs `nix flake check`). A trial merge of all twelve branches was made to list conflicts.
- **Reviewer**: a fresh agent that wrote none of this code
- **Date**: 2026-12-10

## Findings

| # | Severity | Where | Finding | Blocking | Fixed in |
| --- | --- | --- | --- | --- | --- |
| 1 | medium | G7 `panels/gamepad/menu/mod.rs` `set_open`, `button.rs` `Out::Tap` | **The game is left with View or Menu held down.** The tap fires on the *first* release, the menu opens and grabs at once, so the second button's release goes only to the shell. The kernel does not resync other evdev readers when a grab ends (`evdev_ungrab` → `__input_release_device`: evdev has no `.start`), so the game still thinks that button is down after the menu closes; SDL drops the next press of it as "no change" (the first pause press after the menu is lost). Fix: take the grab only once none of the shell button's buttons is down on that pad (the menu can show at once), and check in `vm-gamepad` with an evdev reader in the stand-in game that every press it saw got its release. | yes | hecate `native/pad-shell-menu` `2e47612` (merged `52e5505`), VM step `shell-menu-releases` `9511a32` |
| 2 | medium | G2 `crates/hecate/src/ipc/activity.rs` `note_input_activity` | **Keyboard activity is sent while the session is locked and while an exclusive-keyboard layer (polkit) has the keyboard.** No key codes ever (checked: the event type has none, releases don't count, 100 ms throttle). But `feat/native-shell` has since made `key_stream` go quiet in exactly those cases because "a redacted marker would still give away its length and timing", and `input_activity_stream` is such a marker for any same-user client. The two branches conflict in `hecate-ipc/src/lib.rs`, `docs/cli.md`, `docs/ipc.md` anyway; resolve by skipping `KeyPress` under the same condition `key_stream` uses (the shell's own exclusive panels see their keys directly). | yes | G2 merge `824961f` (`activity_is_private`), shell side `42f118f` |
| 3 | medium | G7 `menu/mod.rs` `out()` | **The square menu can't be pointed.** `HoldMove` is dropped ("wired at the pad wave's merge"), so holding the shell button opens the 3x3 grid but a stick or D-pad never picks a cell, and releasing always cancels. Wire `HoldMove` to `square::post(Input::Point(dir))` (or the `padSquare<Dir>` shortcuts) in the merge. | yes | G7 merge `52e5505` (`square::post` in-process) |
| 4 | medium | G1 `services/gamepad/mod.rs` `input`, G3 `pad/input.rs`, G7 `button.rs` | In gamepad mode the kit reads G1's gilrs stream, not G7's recognizer, so the third button of a chord (View+Menu+RB switches the home's tab while taking the screenshot, +Y opens search) and the square menu's pointing (moves the home's focus under the grid) also reach the panel. View/Menu themselves are handled (the kit's Menu is spoiled by View). Suppress kit input while `ShellButton::active()` (G7 can publish it) or feed the kit from G7's `Out::Pass`. | no | open |
| 5 | medium | G7 `menu/evdev.rs` (grab), G1 `owner.rs` | `EVIOCGRAB` covers evdev and joydev readers only. A game that reads the pad through `hidraw` (SDL's HIDAPI driver, the default for PlayStation and Switch pads, and Steam's udev rules make those nodes user-readable) still sees every press made in the shell menu, including the held A of "quit game". The owner check does count hidraw holders, so it's only the grab. Document it in the plan (part 8, "what the game still sees") or have G7 skip the grab and say so in the menu when a hidraw holder is in the game's tree. | no | open |
| 6 | medium | G1 `owner.rs` `decide` | False "game" when one process serves many windows: a game started from a `foot --server`/kitty single-instance terminal is in the terminal server's tree, so focusing *any* other terminal window counts as that game (no pad mode, the shell menu instead, and its "quit game" asks the focused terminal window to close). G0's data had no such case. Consider counting a holder only if no other window has it as (an ancestor of) its own pid. | no | open |
| 7 | low | G7 `menu/evdev.rs` reader | `Input::Grabbed(true)` is sent when the grab was asked for, even if every `EVIOCGRAB` failed (someone else holds a grab); the menu then shows as if the game were cut off. Send whether at least one grab took. | no | open |
| 8 | low | G7 `menu/evdev.rs` `control().grab_until` | The deadline lives in a static that outlives the reader: switching `padMenu` off and on (or the last listener going and coming back) within 30 s of an open menu makes the new reader grab the pads with no menu open, until the deadline. `grab(None)` when the reader stops. | no | open |
| 9 | low | G7 `button.rs` `feed` (shell-button branch) | The release of a button pressed *before* the shell button and released while it is down is swallowed (its press was passed). In the open menu that leaves `hold` set, so a held-A "quit game" can fire after A was let go if the shell button was pressed meanwhile. Pass releases of buttons that aren't in `extra`. | no | open |
| 10 | low | G7 settings `gamepad.rs` `pad_input` | `REMAPPING` stays true if the pad is unplugged between learning a button and its release, so the shell button and chords stay dead until the gamepad page closes. Clear `learned` on `Input::Pads` without that pad. | no | open |
| 11 | low | G12 `menu/mapping.rs` vs G1 `pads.rs` | The maps apply to G7's reader only; the kit in gamepad mode reads gilrs (SDL's mapping DB). On a Nintendo or PlayStation pad the shell menu and the panels can disagree on which face button is A, and Capture/grips do nothing in gamepad mode. Already in G12's open points; keep it on the list. | no | open (G12) |
| 12 | low | N6b `services/notifications/store.rs` | A replacement with a `value` hint skips the unread count only while the old one is still a popup; once the toast has gone, every progress update of a long copy adds one unread. Skip it whenever the replaced notification is still unread. | no | open |
| 13 | low | N7b `panels/launcher/apps.rs` `spawn_named` | When `systemd-run` starts but fails (user bus unreachable despite `systemd/private`), the app never starts and nothing is logged, since only `NotFound` falls back. Log the exit status in the reaper thread. | no | open |

## Checked and fine

- **Grab release paths (G7)**: menu close (`grab(None)` + wake pipe), the reader's own 30 s
  deadline (enforced in the reader thread's `poll` timeout, so a stuck UI thread still lets go),
  the UI watchdog, pad unplug (`POLLHUP`/read error drops the fd, the menu closes on no pads),
  game exit or focus change (`Event::Compositor` closes), session lock, `gamepad.enable` off
  (subscription gone → reader exits → fds close), shell crash (the kernel drops the grab), a
  poisoned mutex (`want_grab` reads as false). Two readers overlapping for up to 500 ms on
  resubscribe: the second grab fails with EBUSY and is retried next loop. Steam's virtual pad
  (28de) is grabbed too, so a Proton game reading it is cut off.
- **input-activity (G2)**: carries only `keyboard`/`pointer`/`touch`; no key code, keysym,
  position or target; key releases never count; one per kind per 100 ms; `hide_pointer` resets
  the throttle; the pointer shows again on 8 px, a click, scroll or touch even with no stream
  listening (a crashed shell can't leave it hidden).
- **Owner check against G0 (G1)**: every G0 phase traced through `decide`: idle and Steam idle
  free; Celeste game (holder in tree); PRAGMATA game (`winedevice.exe` on Steam's virtual pad,
  same gamescope tree); SuperTuxKart game while Zen also holds; browser (Zen in `ignore`) free as
  the plan says; Celeste in the background free; Big Picture game; SurrounDead (mouse only) game
  by app id; Steam helpers with app id 0 not games. Each has a fixture test in
  `services/gamepad/tests.rs`. jsN and hidrawN holders count, not only eventN.
- **The 100 ms wait (G7)**: it holds back nothing that a game or the kit sees. Games read the
  pad themselves (no grab until the menu opens); the kit reads G1's stream directly. Inside the
  open menu a lone View or Menu is passed after 100 ms, on its release, or ahead of any other
  button, in order; a partner pressed later than 100 ms passes as a lone press; per pad. The kit's
  own Menu fires on release only when View wasn't down meanwhile.
- **Mode switch (G1)**: the table in `mode.rs` matches plan part 3; keyboard activity is ignored
  while a shell text field has the keyboard (G6 `pad::set_typing` reports it).
- **G10**: the release combo is only intercepted while a constraint is active and the session is
  not locked; denied rule and re-arm on click.
- **N7b**: scope name sanitised, `--scope` execs in place, `setsid` in `pre_exec` is
  async-signal-safe; the owner check still sees launched games as children of their windows.
- **Trial merge** onto `feat/native-shell` (order G2, G10, G3, G4, G1, G5, G6, G7, G12, G8,
  N7b, N6b) conflicts in: G2 (`hecate-ipc/src/lib.rs`, `docs/cli.md`, `docs/ipc.md`, see #2),
  G10 (`hecate/src/input/mod.rs`, `hecate/src/tests/mod.rs`, `docs/keybinds.md`), and
  `Cargo.lock` + `hecate-shell/src/services/mod.rs` for G1, G5, G6, G7, G12. G3, G4, G8, N7b and
  N6b merge clean.

## Summary for David

Three blocking: a game is left with View or Menu "held" after the shell menu (#1, G7), the
keyboard-activity event still ticks under the lock screen and polkit (#2, G2, fix at merge),
and the square menu's pointing isn't wired yet (#3, merge glue). The grab always comes back,
the event never carries keys, and the owner check matches all of G0's cases; the mapping (G12) is fine to merge.
