# RG2: Steam and Decky review

- **Reviewed**: hecate `native/steam-gamescope` @ `65845ed` (G9: `07ffa29`, `ca99af3`, `5e6b94a` master
  merge, `089f571`, `65845ed`), hecate `native/decky-loader` @ `43b90ec` and cakeos
  `native/decky-loader` @ `8f5f229` (G11), hecate `native/pointer-lock-rule` @ `34f0b55` (G10, the
  release bind, which the RG2 row covers), each against its `feat/native-shell`. Hand-backs G9, G10,
  G11, `results/G9/` (runs 1 to 3), `results/G11/`, part 13 of the plan and `decisions.md`. Decky's
  own backend was read at its `v3.3.1` tag (the packaged version) to check what reaches its port.
- **Reviewer**: a fresh agent that wrote none of this code
- **Date**: 2026-12-10

## Findings

Paths are in hecate unless they say otherwise. Decky paths are in `SteamDeckHomebrew/decky-loader`
at `v3.3.1`, `backend/decky_loader/`.

| # | Severity | Where | Finding | Blocking | Fixed in |
| --- | --- | --- | --- | --- | --- |
| 1 | high | `nix/decky/module.nix:96-135`; cakeos `modules/desktops/hecate/decky.nix:12-18`; Decky `helpers.py:37-53`, `main.py:97`, `wsrouter.py:80-95`, `utilities.py:62-65`, `browser.py:309-326`, `plugin/sandboxed_plugin.py:72-73` | **Any local process, as any user, can get root through Decky's port, from boot, with Steam not running.** `/auth/token` hands the token to anyone who asks (the CSRF middleware lets it through; `vm-decky` confirms it answers). With it, `/ws?auth=<token>` opens the websocket, and a new connection replaces the old one, so the caller also receives the events. `utilities/install_plugin` with any artifact URL and its hash emits `loader/add_plugin_install_prompt` with the request id to that caller; `utilities/confirm_plugin_install` with that id installs it, no UI involved. A plugin whose `plugin.json` has `"flags": ["root"]` runs its backend as root. `utilities/filepicker_ls` also lists any directory as root. The service is `wantedBy multi-user.target`, so this is open whenever the machine is up. Part 13 accepts "plugins run with root's power" and "the debugging port lets any local program drive Steam's UI"; this is wider: no Steam, no plugin store, no click, and other user accounts and system services count too. A SteamOS Deck has the same API, which is why upstream doesn't close it. Read from the source, not run as an exploit. **Fix**: David decides and `decisions.md` records it. The cheapest narrowing, in cakeos `decky.nix`: an nftables output rule that lets only root and the primary user's uid connect to `127.0.0.1:1337` (and `:8080`), `meta skuid`, which leaves "any program of the primary user can become root without a password" as the accepted cost (as on a Deck). Optionally start Decky only with the Steam session instead of at boot. Owner: G11 (and cakeos `decky.nix`). | yes. David chose the narrowing (2026-12-10, `decisions.md`): the nftables rule for 1337 and 8080, root and the primary user only; owner G11 | G11 hecate `c0267f3` (`allowedUsers`: an `inet hecate-decky` nftables table rejects new connections to `lo` ports 1337/8080 unless `meta skuid` is root or a listed user; `vm-decky`: alice allowed, bob and `decky` refused), cakeos `d56977d` (`allowedUsers = [ primaryUser ]`) |
| 2 | medium | `nix/decky/module.nix:120-123` (`preStart`) | **The `chown -R <user>:` on every start undoes Decky's own root-plugin protection.** Decky makes a root plugin's directory and every `plugin.json` root-owned (`browser.py:120-135`, `set_plugin_dir_permissions`), so the plugin user can't edit code that runs as root or add the `root` flag. The `preStart` hands all of it back to `user` each time the service starts, so the plugin user (the `decky` default, or the primary user in CakeOS) can rewrite a root plugin or flag its own plugin `root`, and it runs as root after the next restart or reboot. Symlinks are not followed (checked: `chown -R` changes the link, not its target), so it is not a way to own files outside the state dir. This is the "state dir permissions" part of the RG2 row and holds whatever #1 decides. **Fix**: chown only the two directories, not recursively (`chown <user>: stateDir stateDir/plugins`), or leave it to the tmpfiles rule that already creates `stateDir`, plus a `d` rule for `plugins/`. Decky chowns each plugin it installs itself. Owner: G11. | yes | G11 hecate `c0267f3` (non-recursive `chown` of the state dir only: Decky chowns `plugins/` to root itself at start; `vm-decky` checks a root-owned `plugin.json` and file stay root's after a restart) |
| 3 | medium | `nix/decky/module.nix:92-94` | **The CEF file is made for every user who logs in, but plugins run as one user.** Any account's Steam then opens port 8080, Decky injects into whichever Steam holds it, and that user's Decky menu runs plugins as `cfg.user` (David's account in CakeOS). A second account on the machine gets the primary user's files through any plugin it installs, on top of #1. Desktop Steam opens the port too, so the port is open for every Steam, not only the gamescope session (part 13 says so; noted for completeness). **Fix**: create the file only for `cfg.user` (a system tmpfiles rule on that user's home), or a `cefDebugging.users` list defaulting to `[ cfg.user ]`. Owner: G11. | no | open |
| 4 | medium | `nix/steam-session/shims/steamos-session-select:9`, `nix/steam-session/hecate-steam.sh:94-101` (`--stop`), `hecate-steam.desktop` (Stop action) | **Leaving the session kills a game running in it without asking, and Steam gets no clean shutdown.** All three stop the unit at once, so systemd sends SIGTERM to Steam and to every game in its cgroup together (and SIGKILL after the default 90 s). The desktop-Steam path is careful (exit 3 while a `reaper SteamLaunch AppId=` runs, `steam -shutdown` otherwise), the session's own exit is not: a running game loses unsaved progress, and Steam can't sync the game's cloud saves after it exits because it is going down at the same moment. Whether Steam's own "Switch to Desktop" asks to close the game first wasn't recorded in the PC runs. **Fix**: in `--stop` (and the shim), refuse with exit 3 while a game runs in the session unless `--force`; otherwise `steam -shutdown`, wait for Steam to exit (as for desktop Steam), then stop the unit. Owner: G9. | no | open |
| 5 | medium | cakeos `modules/desktops/hecate/` (nothing sets it) | **CakeOS never turns on the session itself.** `wayland.windowManager.hecate.gaming.steamSession.enable` (the HM half: `hecate-steam`, "Steam (gamescope)" and the window rule) is set nowhere in cakeos, on any branch. Once hecate is relocked, CakeOS gets the NixOS half (FHS helpers, `programs.gamescope.enableWsi`, on by default with `gaming.enable` + Steam) and Decky, but no way to start the session, and the controller home's `hecate-steam --run <appid>` (G5) finds no command. No task in the plan owns this line. **Fix**: in cakeos `modules/desktops/hecate/home.nix`, set it from the gaming group (as `decky.nix` does, guarded on the option existing until the lock has G9). Owner: to assign (cakeos side of G9, or with the merge). | no | cakeos `d56977d` (`modules/desktops/hecate/steam-session.nix`, gaming group, guarded on the option existing; evaluated with G9 `65845ed` + G11 merged on a trial: on) |
| 6 | low | `nix/steam-session/shims/steamos-set-timezone` | CakeOS sets `time.timeZone` (cakeos `modules/system/core/locale.nix:16`), so NixOS makes timedated refuse `set-timezone`: Steam's time zone page will always fail. Harmless (nothing changes), but part 13 counts it among the helpers that "do the safe ones". **Fix**: make it a `refuse` shim with the message, or leave it and say so in the hand-back. Owner: G9. | no | open |
| 7 | low | `nix/steam-session/shims/pkexec` | The session's PATH puts the `pkexec` shim first for everything in the session, not only Steam: a game or tool that calls `pkexec` gets its command run as the user from PATH (or exit 127). Nothing escalates or breaks the system, so it is safe; noted so nobody is surprised by it. | no | open |
| 8 | low | `nix/hm-module.nix` (`windowRules`, `match.app_id = "gamescope"`) | The rule matches every gamescope window, so a game run through gamescope from desktop Steam's launch options or Lutris (`gamescope -W 1280 -H 720 -- %command%`) is forced fullscreen with no border too. gamescope's Wayland backend has no flag to set another app id. **Fix** (optional): say so in the option's description so a user knows to override it in `settings.window_rules`. Owner: G9. | no | open |
| 9 | low | `nix/decky/module.nix` | Decky's own Update button downloads a release into the state dir and then fails to restart into it (hand-back). Nothing runs the download (`ExecStart` is the package and `KEEP_SYSTEMD_SERVICE=1` keeps the unit), so it is only a confusing button. Left as the hand-back says. | no | open |
| 10 | low | `crates/hecate/src/input/mod.rs` (G10, `pointer_button`), `crates/hecate/src/input/pointer_lock.rs:87-97` | The click that takes a released lock back is also delivered to the game (a shot fired, in a shooter); most compositors do the same. `pointer_lock_released` keeps a closed window's surface until some click, which is harmless (no new surface can match it). G10 was not tried with real gamescope; G9's run 1 shows the lock it releases exists. | no | open |
| 11 | low | merge into hecate `feat/native-shell` | Trial merges (not committed): G11 alone merges clean. **G9** conflicts in `flake.nix` with the current tip: its side brings back `vm-shell`, which `feat/native-shell` removed with the QML shell, so keep `hecate-steam`, `vm-steam`, `hecate-shell-native` and `hecate-ocr` and leave `vm-shell` out; then G11's `imports` line conflicts in `nix/nixos-module.nix` (one list, both entries). **G10** conflicts with N8's Alt+Tab in `crates/hecate/src/input/mod.rs`, `src/tests/mod.rs` and `docs/keybinds.md`: keep both, the release combo first (it only applies while a lock is active). Run `nix flake check` and the three VM tests after. | no | open |

## Checked and fine

- **Shims are not destructive.** `steamos-update` and `steamos-update-os` exit 7 (no update), the
  BIOS and dock checks exit 0 and change nothing, `steamos-select-branch` only prints `main`, and
  format card, hostname, factory reset, sshd and recovery reboot refuse with exit 1. None runs
  anything as root: `pkexec` is a shim that runs the named helper as the user, from the shims
  directory first. Helpers Steam may call that have no shim (`steamos-format-device`,
  `steamos-trim-devices`, `steamos-priv-write`) are simply missing (exit 127), not run.
- **The FHS helpers** only add `/usr/bin/steamos-polkit-helpers/*` links to the same shims inside
  Steam's sandbox; desktop Steam doesn't call them outside SteamOS mode. `enableWsi` installs a
  layer that only acts with `ENABLE_GAMESCOPE_WSI=1`, which only the session sets.
- **Closing desktop Steam never kills a running game**: the session refuses with exit 3 while any
  `reaper SteamLaunch AppId=` runs as the user (exit 0, nothing touched, when it is the game
  asked for), `--keep` refuses with exit 2, and `steam -shutdown` is only sent with no game
  running; a game that outlives Steam's shutdown is not killed (the script waits and gives up
  with exit 4). Covered by `vm-steam` and run 1.
- **Input handling in `hecate-steam`**: app ids must be digits (`--run '620;touch …'` refused in
  `vm-steam`), every value reaches `systemd-run` and `hecate msg` as its own argument, the output
  name from hecate is only passed quoted, and width/height/refresh are checked as numbers.
- **The MangoHud preset file** lives in `$XDG_RUNTIME_DIR/hecate-steam/` (the user's 0700 runtime
  dir), not a shared `/tmp`.
- **Decky's ports** bind `127.0.0.1` only (1337 in `vm-decky`, 1337 and Steam's 8080 on David's
  PC), so nothing is reachable from the network. `KEEP_SYSTEMD_SERVICE=1` stops its updater
  writing units into `/etc`, `USE_CEF_CLOSE_WORKAROUND=0` keeps gdb off `steamwebhelper`,
  `KillMode=mixed` leaves no plugin processes behind (checked in `vm-decky`), and non-root
  plugins drop to `user` with that user's `HOME`.
- **The package** is Jovian's at a named commit with both hashes, no new flake input or lock entry.
- **cakeos `decky.nix`** is guarded on the option existing (evaluates on today's lock), gated on
  the hecate desktop and the gaming group, and both values are `mkDefault`, as `decisions.md`
  records.
- **The release bind (G10)**: taken only while a lock or confinement is active, so Mod+Escape keeps
  its bind otherwise; ahead of every bind and of shortcut inhibitors (a game inhibiting shortcuts
  can't swallow it); skipped while the session is locked; a released window can't re-lock until a
  click in it; a `deny` rule drops an active constraint. 8 tests with a real client lock. The
  shipped gamescope rule needs no `pointer_lock` field: the default is `allow`, which is what part
  13 asks for.

## Summary for David

Two blocking, both Decky: any local program (any user, Steam not even running) can install a root plugin through Decky's API, so you need to accept that or let me narrow it to your own user (#1); and the service's start-up `chown -R` lets plugins turn themselves root (#2, a one-line fix in G11).
G9 and G10 have nothing blocking: Steam's shims are safe and desktop Steam is never closed over a running game, but leaving the session kills a game in it without asking (#4), and CakeOS never turns the session on (#5).
G9, G10 and G11 can merge once #1 is decided and #2 fixed; the merges have three small conflicts, listed in #11.
