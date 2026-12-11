# Pad wave merge (with G9, G11, G10, N7b, N6b)

- **Date**: 2026-12-10
- **Into**: hecate `feat/native-shell` `e3fb086` → `04f9024`; cakeos `feat/native-shell` `1e727c7` → `ef142c0`; hecate-greetd `feat/native-shell` → `c365010`
- **Review**: [RG1](../reviews/RG1.md) (3 blocking, fixed below), [RG2](../reviews/RG2.md) (no blocking open)
- **David**: merge the mapping and start the rest (2026-12-10); merge G9 and G11 too (decision card, 2026-12-10)

## hecate merges (`--no-ff`, in this order)

| Task | Branch @ commit | Merge | Conflicts |
| --- | --- | --- | --- |
| G2 | `native/input-activity` @ `3d1926a` | `824961f` | `hecate-ipc/src/lib.rs` (kept `LockChanged` and `InputActivity`), `docs/cli.md`, `docs/ipc.md`; RG1 #2 fixed here |
| G10 | `native/pointer-lock-rule` @ `34f0b55` | `2cb228f` | `input/mod.rs` (release combo ahead of Alt+Tab), `tests/mod.rs`, `docs/keybinds.md` |
| G3 | `native/kit-pad-layer` @ `93bb93d` | `8d8bc91` | none |
| G4 | `native/games-library` @ `aa5e005` | `678e3f3` | none |
| G1 | `native/pad-service` @ `5c4311d` | `580abe7` | `Cargo.lock` (union of both sides' packages; `cargo metadata` changed nothing), `services/mod.rs` |
| G5 | `native/controller-home` @ `715b250` | `214746d` | `services/mod.rs` |
| G6 | `native/pad-layouts` @ `02a09d0` | `076cdba` | none |
| G7 | `native/pad-shell-menu` @ `2e47612` (RG1 #1 fix on `eb076e4`) | `52e5505` | `panels/gamepad/mod.rs` (both created it), `panels/mod.rs`; RG1 #3 wired here |
| G12 | `native/pad-mapping` @ `cfca903` | `b2bc7a3` | none |
| G8 | `native/gamepad-vm-test` @ `fe6dd52` | `6108561` | none |
| N7b | `native/launcher-detach` @ `a1aa9d4` | `9af2179` | none |
| N6b | `native/power-chips-notify-progress` @ `c3f3171` | `22054d6` | `panels/bar/mod.rs` imports |
| G9 | `native/steam-gamescope` @ `65845ed` | `4117b32` | `flake.nix` (dropped the re-added `vm-shell` check, RG2) |
| G11 | `native/decky-loader` @ `43833e9` | `bcf8e2f` | `flake.nix`, `nix/nixos-module.nix` (one `imports` list for steam-session and decky) |

Commits on top of the merges:

- `9511a32` test(gamepad): `shell-menu-releases` step, the VM check RG1 #1 asked for
- `1f3d302` fix(shell): build glue (`InputActivity` arm in `ipc/compositor.rs`, `progress` in a G6 test)
- `ed9955d` fix(shell): N7b's `spawn_detached` set `current_dir` to a missing `HOME`, which failed
  the spawn in the Nix sandbox (`checks.test` caught it; cargo test outside Nix passed)
- `42f118f` fix(shell): keys on the shell's own surfaces count as keyboard activity (see RG1 #2 below)
- `f2ed8a9` test(gamepad): `shell-menu-idle` waits for "pads released": two clocks close the
  idle menu at the same 30 s (the reader's grab deadline and the UI watchdog), and either may win
- `362dacd` and `04f9024`: the test FIFO's key presses now go through G2's activity
  rule as a real keyboard's do (they called `handle_key` directly, so `leave-pad-mode` could
  never pass), and `leave-pad-mode` waits for the home first

## RG1 blocking findings

1. **G7 grab on the first release**: fixed on `native/pad-shell-menu` `2e47612`. The menu opens at
   once but takes `EVIOCGRAB` only when no button is down on any pad (`ShellButton::any_down`), so
   the game sees the release of every press it saw (any held button, not only View/Menu). New VM
   step `shell-menu-releases`: View up, Menu 5 s later; the game's evdev log has no View/Menu left down.
2. **G2 keyboard activity under lock/polkit**: `State::activity_is_private` drops `KeyPress` while
   the session is locked or an exclusive-keyboard layer has the keyboard, decided before the key
   is handled (so the unlocking Enter stays quiet too), the same rule as `key_stream`. Test
   `input_activity_skips_keys_while_locked_or_an_exclusive_layer_has_the_keyboard`. Side effect
   found by the VM test: the controller home is itself an exclusive-keyboard layer, so typing on
   it no longer left pad mode. `42f118f` makes the shell report keys its own surfaces get
   (`Command::Activity(Keyboard)` to the gamepad service), as RG1 assumed it did.
3. **Square menu pointing**: the shell button's `HoldStart`/`HoldMove`/`HoldEnd` post
   `square::Input::Open`/`Point`/`Release` in-process (the shortcuts went through the socket, so a
   direction held at the hold's start could arrive before the open). Test `the_hold_points_the_square_menu`.

## Checks on `04f9024`

- `cargo test --workspace --exclude hecate-ocr`: compositor 393, shell 609, kit 45, others green
  (hecate-ocr links onnxruntime only inside Nix; `checks.hecate-ocr` and `checks.test` cover it).
- `nix flake check --no-build`: passes. Built: `hecate`, `hecate-shell`, `hecate-shell-native`,
  `hecate-ocr`, `clippy`, `test`, `fmt`, `keybind-docs`, `shell-claude-bridge`, `hm`. Built with
  `--max-jobs 1`: in parallel they ran a 15 GB container out of memory.
- `vm-gamepad` under TCG, run 4 on `04f9024`: **21 of 21 steps pass** in 2738 s, including the
  new `shell-menu-releases` and `leave-pad-mode` (needs G2). Run 1 had 19/21 (leave-pad-mode,
  shell-menu-idle; fixed above), run 2 was cut by a container restart, run 3 had 20/21
  (leave-pad-mode: the FIFO). Logs, journal, budgets and shots: project files
  `native-shell/pad-wave-merge/vm-gamepad-run4/`. In run 4 the key left pad mode through
  hecate's stream, not the shell's own path from `42f118f` (its debug line never showed), so
  that path is covered by reasoning only.
- Not run: `vm`, `vm-native-shell` (~2 h), `vm-steam`, `vm-decky` (G9/G11 ran theirs; RG2 re-checked).

## Relocks

- hecate-greetd `feat/native-shell` `c365010`: `flake.lock` hecate → `04f9024` (hand-edited
  rev/narHash/lastModified from `nix flake prefetch`); `checks.hecate-greetd` and `checks.module` build.
- cakeos `feat/native-shell`: `59ab3af` merges G11 (`native/decky-loader` @ `d56977d`), `ef142c0`
  locks hecate `04f9024` and hecate-greetd `c365010`. The hecate, gnome and plasma presets
  evaluate (cloud: every third-party `github:` input overridden to `git+https`), and
  `programs.hecate.gaming.decky.enable` is true in the hecate preset.

## Still open (not blocking)

- RG1 #4 to #13 (owners in the review). RG2 #12 was fixed by G11 `43833e9` before this merge (N18 #10).
- The square menu's own runner is still local (`TODO(G7)` in `square/mod.rs`).
