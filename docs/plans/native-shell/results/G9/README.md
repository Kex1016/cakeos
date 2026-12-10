# G9 results: Steam in gamescope, David's PC

Run 2026-12-09 (CET evening) with `g9/steam-session-check.sh` and hecate `native/steam-gamescope`
@ `07ffa29` from `nix shell`, so **without** the shipped window rule (`rules: none`). gamescope
3.17.0, outputs DP-1 2560x1080@200 (VRR capable, off) and DP-2 1920x1080@60 rotated 90°.
Home paths are `~`, the user name in one PATH entry is `<user>`.

| File | What it is |
| --- | --- |
| `env.txt` | step 1: tools, outputs, Steam running, unit state |
| `start.txt` | the **last** `start` only (the script overwrites it): dry run, unit, window, rules, gaming state |
| `shims.txt` | step 4: shims Steam called (unit journal) and Steam's console lines about helpers |
| `notes.txt` | David's notes for steps 2 to 7, as sent |
| [`run2/`](run2/README.md) | the re-run after the first fixes (2026-12-10) |
| [`run3/`](run3/README.md) | the re-run after `65845ed` (2026-12-10): everything passes |

Analysis and what needs fixing: [`../../handbacks/G9.md`](../../handbacks/G9.md), section "PC run".

## Per step

| Step | Result | Evidence |
| --- | --- | --- |
| 2 Window | Opened fullscreen on DP-1 (where hecate-steam said it would), `states: focused, fullscreen`, direct scanout on. No rule matched, so no tearing; expected without the rule | `start.txt` |
| 3 Quick access: performance overlay, frame limit | **Shows nothing / no effect** | notes |
| 3 Switch to Desktop | Steam ran `steamos-session-select plasma` through PATH, the shim caught it | `shims.txt` 23:04:22 |
| 3 Check for updates | **Popup "An error was encountered during the update process"**, otherwise "up to date". Each check runs `steamos-select-branch -c`/`-l` (shim, PATH) and then `/usr/bin/steamos-polkit-helpers/jupiter-biosupdate` (absolute, *No such file*) | notes, `shims.txt` 23:07:16, 23:13:14-23:13:42 |
| 3 Display | **No settings for the monitors** | notes |
| 3 Storage | Works; no format option (all disks initialised) | notes |
| 3 Time zone, Developer | not reported | |
| 3 Start a game | Works | notes |
| 5 Mouse | Steam's UI does not grab the pointer (moves to other windows). **A game keeps the pointer with no way out** (gamescope's lock, G10's release bind not in this build) | notes |
| 6 Desktop Steam, no game, `--run` | Desktop Steam closed, the game started in gamepad Steam | notes |
| 7 Desktop Steam with a game | Refused, as described (exit 3) | notes |

## The open question: absolute helper paths

**Yes.** Steam runs some helpers by absolute path through `/bin/sh`, so PATH shims never see them:
`/usr/bin/steamos-polkit-helpers/jupiter-dock-updater` (at start) and
`/usr/bin/steamos-polkit-helpers/jupiter-biosupdate` (on every update check), both *No such file or
directory* inside Steam's FHS sandbox. `steamos-select-branch` and `steamos-session-select` are
called by bare name and reach the shims. `steamos-update` was never called in this run, by either
route. This matches what others found on NixOS
([lytedev/nix#572](https://git.lyte.dev/lytedev/nix/pulls/572): Steam hardcodes
`/usr/bin/steamos-polkit-helpers/`; their fix puts the helpers into Steam's FHS through
`programs.steam.extraPackages` and makes `jupiter-biosupdate` an exit-0 stub).
