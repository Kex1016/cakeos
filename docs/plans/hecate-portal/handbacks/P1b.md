# P1b: Compositor binds, activity, output state

- **Branch / commits**: `portal/compositor-glue` @ `e849700` (repo: hecate, from `feat/portal-services` d422e99)
- **PR**: none yet (merges into `feat/portal-services` with Wave 1, after X1)
- **Date**: 2026-12-12

## What it built

The four pieces of compositor glue the plan gives P1b, each with its IPC contract in
`docs/ipc.md` (hecate):

- **Client shortcuts** (for P4's GlobalShortcuts portal), `crates/hecate/src/input/shortcuts.rs`
  and the key filter in `crates/hecate/src/input/mod.rs`:
  - `{"shortcuts": {"register": {"owner", "shortcuts": [{id, key, description}]}}}` replaces
    that connection's shortcuts for `owner` (Crossroads uses the session handle) and replies
    with one `ShortcutResult` per entry (`key` as hecate writes it, or `error`). Also
    `unregister` (one owner or all) and `list` (owner, id, key, description, pid from
    SO_PEERCRED, `shadowed`).
  - Presses and releases reach **only the registering connection**, as
    `{"Shortcut": {"owner", "id", "pressed", "time"}}` lines between its replies (`time` = the
    key event's CLOCK_MONOTONIC ms, what the portal's `Activated`/`Deactivated` want). The
    press never reaches the focused window; the release follows the press whatever the
    modifiers do in between.
  - Not a key logger: a combo needs Ctrl, Alt or Super/Mod unless the key types nothing
    (F1-F35, `XF86*`, Pause, Scroll_Lock, Print, Cancel); keyboard keys only, no bare modifier.
    Refused when a base/shell/config bind, the pointer-lock release
    (`gaming.release_pointer_lock`) or another client's shortcut holds the combo. Config binds
    are matched first, so one added later wins (`shadowed: true`). Nothing fires while locked,
    while an exclusive-keyboard layer (polkit) has the keyboard, while the overview, Alt+Tab
    or a pick has the keys, with keybinds toggled off, or while the focused window inhibits
    shortcuts. A shortcut held when the session locks is released at once (hook in
    `SessionLockHandler::lock`) and its key's real release is swallowed. Shortcuts go with
    their connection. Limits: 64 per owner, 512 in all, 256-byte strings.
  - `binds` lists them with source `client`; `hecate msg shortcuts [list]` and
    `hecate msg shortcuts listen Ctrl+Alt+P F13` (registers and prints presses: a test tool
    for P4 and for David).
- **`notify_activity` action** (for S3's pad activity), `crates/hecate/src/config/action.rs`,
  `crates/hecate/src/ipc/activity.rs`: `{"action": "notify_activity"}` (or `hecate msg action
  notify-activity`) resets ext-idle-notify's timers, so the shell's idle service starts over,
  and turns outputs that `power_off_outputs` turned off back on, as any input does. It never
  unlocks. No throttle in hecate: the plan has the pad service send it at most once a second.
- **Output state file and profiles** (for S4 Orrery and P1c), `crates/hecate/src/config/output_state.rs`:
  - `[output_state] enable = true, path = ...` (default `$XDG_STATE_HOME/hecate/outputs.toml`).
    The file holds one profile per **set of connected monitors** (enabled or not), monitors
    named `make model serial` from EDID (twins without serials get ` @<connector>`), never by
    connector. Layering is config `[outputs]` < profile < runtime overrides (`set`,
    wlr-output-management), built in `effective_config`/`config_with_overrides`, so every
    existing reader of `config.outputs` sees it unchanged.
  - A hotplug that changes the set applies the new set's profile, or the config's values when
    it has none (`refresh_output_profile`, after output-management's refresh, keyed on its head
    serial). The profile in use is remembered (`last` + its connectors), so at startup it is
    laid over the config before the backend lights the first output: no second modeset.
  - `{"output_profiles": "save"}` keeps the outputs as they are (mode, position, scale,
    transform, enabled, plus VRR and focus at startup from the effective config) as the
    profile of the monitors connected now and drops those connectors' runtime overrides;
    `{"reset": {}}` forgets it (or `{"reset": {"monitors": [...]}}` another set's) and drops
    the overrides; `status` and `reload`. Every reply is an `OutputProfilesStatus` (path,
    monitors, connectors, active, profiles, error). Written atomically (temp + rename), with a
    header comment; invalid entries are skipped and named in `error`.
    `hecate msg output-profiles [status|save|reset|reload]`.
  - The contract for S4: apply through wlr-output-management (overrides), ask "keep these
    settings?", then `save`; on no or timeout, `unset` the overrides as today. "Reset to the
    Nix defaults" is `reset`.
- **Window frame rate** (for M2's Wisp overlay), `crates/hecate/src/ipc/frame_rate.rs` and a
  hook in `handlers/compositor.rs`: commits that bring a new buffer to a window's main surface,
  counted over the last second, as `frame_rate` in `WindowDetails` (`{"window": "focused"}`)
  and in `gaming`'s windows; `null` for the first second. On request only, never in the
  `Window` list the event stream diffs (it changes every frame). For gamescope it is
  gamescope's own output rate, since gamescope is one window here.

## How it was checked

- `cargo test -p hecate -p hecate-ipc`: 415 + 7 pass (new: 5 shortcut unit tests, 5 shortcut
  fixture tests over real sockets, 3 state-file unit tests, 4 profile fixture tests,
  notify_activity in `tests/output_power.rs`, frame rate unit + fixture tests, an IPC shape
  test). The shortcut fixture tests check: the owner gets press and release and the app gets
  neither while other keys still reach it; another connection's event stream never sees a
  `Shortcut`; refused typing keys; a config bind added later wins; nothing while locked or
  while a polkit-style exclusive layer has the keyboard or with keybinds off; a held
  shortcut is released at the lock and its real release swallowed; shortcuts go with their
  connection. The profile tests: save, a second monitor plugged (config values), unplugged
  (profile back), reset; a new session comes up at the saved scale before any refresh; an
  override set after a save still wins and its unset falls back to the profile; an unreadable
  file is reported and overwritten by the next save; `enable = false` means no file.
- `cargo clippy --workspace --all-targets -- --deny warnings -A dead_code`: clean.
  `cargo fmt --all --check`: clean. `nix flake check --no-build`: all checks evaluate.
- Not run here: the `hm`, `vm` and `vm-native-shell` checks (KVM), and a hotplug on real DRM.
  No UI in this task, so no screenshots.

## Left open

- **Paths outside P1b's list**, each a few lines: `hecate-ipc/src/lib.rs` (the new request,
  payload and event types), `handlers/mod.rs` (release shortcuts at lock),
  `handlers/compositor.rs` (frame-rate hook), `overrides.rs` (profile layer),
  `state.rs` (one field, startup load, refresh call), `actions.rs` (the action arm, reload
  re-reads the state file when `output_state` changes), `protocols/output_management.rs`
  (`serial()` and `heads()` getters), `gaming.rs` and `ipc/payload.rs` (the new fields),
  `backend/headless.rs` (`unplug` for tests), and the shell's event match
  (`hecate-shell/src/ipc/compositor.rs`, one arm). P1a and P1c touch some of the same files;
  the merges should be small.
- **P1c**: the profile stores `OutputConfig` whole, so a `mirror` field P1c adds to it is
  saved and laid over like the rest; `snapshot()` in `output_state.rs` takes it from the
  effective config for free.
- **P4**: a key that is F13 on the keyboard arrives as `XF86Tools` in xkb's evdev keymap
  (keycode 191), so the portal should pass the trigger the person pressed in the dialog as the
  keysym hecate reports (`hecate msg keys` shows it), not a guessed name. Mouse buttons can't be
  shortcuts (the portal spec's triggers are keyboard ones).
- **S3**: the pad service should send `notify_activity` while a pad is used, also while
  locked (it wakes the screens and unlocks nothing).
- **S4 / hecate-greetd**: the greeter can point `output_state.path` at the copy its sync
  keeps; nothing in hecate-greetd was changed.
- **M2**: a game drawing into a subsurface of its own window isn't counted (main surface only).
- Profiles change only on a monitor-set change, so a runtime override left on a connector
  (kanshi, wlr-randr without a save) still goes over a profile, as overrides did before.
