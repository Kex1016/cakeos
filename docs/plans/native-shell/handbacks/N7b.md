# N7b: Launcher apps outlive the shell

- **Branch / commits**: hecate `native/launcher-detach` @ `a1aa9d4` (one commit on `feat/native-shell` `e3fb086`)
- **PR**: none yet (branch only, not merged)
- **Date**: 2026-12-10

## What it built

G8's VM test found that apps started from the launcher die when the shell crashes or
`hecate-shell` restarts. They were already in their own process group, so the cause is the
cgroup: the shell runs as a systemd user unit, and systemd kills the unit's whole cgroup
(`KillMode=control-group`) when the main process dies, whatever the children's session.

- `crates/hecate-shell/src/panels/launcher/apps.rs`: `spawn` now runs the program through
  `systemd-run --user --scope --collect --quiet --unit=app-hecate_shell-<name>-<stamp>`
  (`scoped`, same shape as G5's `launch::scoped`), so it lives in a cgroup of its own. `--scope`
  execs the program, so it keeps the shell's environment. Where there is no user manager
  (`$XDG_RUNTIME_DIR/systemd/private` missing) or no `systemd-run` on PATH, the program is
  started as it is. Either way it now gets `setsid` (a session of its own) instead of only
  `process_group(0)`. `spawn_named` puts a name in the unit; the launcher passes the desktop
  id (`org.kde.dolphin.desktop` -> `app-hecate_shell-org.kde.dolphin-<stamp>.scope`).
- Every caller of `apps::spawn`/`sh`/`sh_args`/`open` gets this (launcher, square menu's
  non-game actions, session, region, wallpapers, quick panel, lock/greeter power actions). A
  `wl-copy` started from the shell now keeps the clipboard across a shell restart too.
- `nix/tests/vm-native-shell.nix`: new step `launcher-survives` right after `launcher`: foot
  (launched from the launcher) must be in an `app-hecate_shell-foot-*` cgroup and not the
  shell's, survive `systemctl --user kill -s SIGKILL hecate-shell-e2e`, keep its window, and
  still be alive after the shell is restarted and its bar is back.

## How it was checked

- `cargo test -p hecate-shell --lib launcher::apps`: 7 passed, including the two new tests
  (`launches_get_their_own_scope`: argv and unit name; `spawned_apps_lead_a_session_of_their_own`:
  `getsid`/`getpgid` of a spawned child equal its pid). `cargo clippy --all-targets` adds no
  warning in the launcher; `cargo fmt --check` clean.
- `vm-native-shell` driver built from the branch, run under TCG (4 cores) with
  `HECATE_E2E_STEPS=bar,launcher,launcher-survives,journal`: all four PASS
  (bar 242 s, launcher 497 s, launcher-survives 51 s, journal 4 s; no panics or errors logged).
- No UI changed, so no screenshots.

## Left open

- G5's `panels/gamepad/home/launch.rs` has its own copy of `scoped`. Once the pad wave merges,
  it can call `launcher::apps::scoped` instead (G5's owner, not done here: that file isn't on
  `feat/native-shell` yet).
- A shell run by hand outside systemd but with a user manager also scopes its spawns; that is
  intended (same behaviour as a desktop launcher).
