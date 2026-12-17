# N6b: power-profile chips and notification progress (N15 leftovers)

- **Branch / commits**: hecate `native/power-chips-notify-progress` @ `c3f3171` (`c2e5e47` bar, `c3f3171` notify; on `feat/native-shell` `e3fb086`)
- **PR**: none (branch only)
- **Date**: 2026-12-10

## What it built

- `panels/bar`: the battery window ends with power-profiles-daemon's chips, `saver`,
  `balanced` and `perf` (perf only where the daemon offers it), as `BatteryIndicator.qml` had
  them. Read when the window opens, set on a click (shown at once, then corrected by the
  daemon's answer). Reuses `panels/widgets/sources::{profiles, set_profile}`, so both
  `org.freedesktop.UPower.PowerProfiles` and `net.hadess.PowerProfiles` work. No daemon, no row.
- `panels/notify`: a toast with the `value` hint draws the kit's Progress under its body
  (`progress  42%`, foam `done` at 100), and its height counts it.
- `services/notifications` (N4's path, three small additions the panel needs): `progress` on
  `Incoming`/`Notification` from the `value` hint (any int type, clamped to 0..100); a
  replacement that carries progress and replaces a toast still on screen doesn't count a new
  unread one, so a copy updating its bar every second doesn't run the bar's count up.
- `decisions.md`: the N15 leftovers line (closes R5 #14).

## How it was checked

- `cargo test -p hecate-shell`: 470 pass (new: `power_profile_chips`, `progress_adds_a_bar`,
  `the_value_hint_is_progress`, `moving_a_progress_bar_is_not_a_new_unread_one`).
- `cargo clippy -p hecate-shell --all-targets -- --deny warnings`: clean. `cargo fmt`: clean.
- Headless hecate (the N16 e2e patch) with a fake UPower battery and power-profiles-daemon on a
  second bus as the system bus, `notify-send` for toasts. Shots in project files
  `native-shell/N6b/`: `bar-battery-chips.png`, `bar-battery-chips-perf.png` (after a click on
  perf; the fake daemon logged `set performance`), `toasts-progress.png` (a copy at 64% after
  three replacements, a finished download), `bar-unread-after-progress.png` (2 unread after 4
  sends). Harness in `native-shell/N6b/harness/`.

## Left open

- The quick panel's notification list (N9) doesn't draw the bar; only the popups do.
- `nix flake check` not run (no merge asked for).
