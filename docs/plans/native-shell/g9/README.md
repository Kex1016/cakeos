# G9: Steam in gamescope, on David's PC

`steam-session-check.sh` records what `hecate-steam` does on your PC and which SteamOS helpers
Steam calls from its Deck-only menus. It starts and stops the gamescope session and changes
nothing else. Part 13 of [the plan](../../native-shell.md) says what `hecate-steam` is.

## Get it

On the hecate desktop, with Steam and gamescope installed (`programs.steam.enable`,
`programs.hecate.gaming.enable`):

```
nix run github:Kex1016/hecate/native/steam-gamescope#hecate-steam -- --dry-run
```

shows the command it would run and starts nothing. For the steps below, put it on PATH once:

```
nix shell github:Kex1016/hecate/native/steam-gamescope#hecate-steam
```

and run the steps in that shell. (Once it merges, `wayland.windowManager.hecate.gaming.steamSession.enable = true;`
installs it with the window rule. Until then the window rule is not there: step 2 shows what
hecate does without it, so also add the rule below to your hecate settings first if you can.)

```nix
settings.window_rules = [{
  match.app_id = "gamescope";
  fullscreen = true; border = { width = 0; radius = 0; }; no_animations = true; tearing = true;
}];
```

## Steps

Output goes to `~/g9-out/<name>.txt` and the terminal.

1. `./steam-session-check.sh env` (any time).
2. With **no Steam running**: `./steam-session-check.sh start`. Steam's big-screen UI should open
   fullscreen on the output you are on, no frame. Tell me if it opens on another output, windowed,
   or with a frame, and what you see (the first start may update Steam).
3. Inside it, try each Deck-only part and write down what happened (works, shows an error, does
   nothing, crashes). Do **not** confirm anything that formats a card, resets the machine or
   changes the host name:
   - the `...` quick access menu: performance overlay on and off, framerate limit;
   - Power menu: **Switch to Desktop** (the session should end and you land on the desktop);
   - Settings → System: *Check for updates* (should say up to date), Time zone, Developer;
   - Settings → Display (resolution, refresh rate), Storage (**do not** format);
   - start any game from the library.
4. Back on the desktop: `./steam-session-check.sh shims`. It lists every helper Steam called and
   the Steam console lines about them.
5. Mouse: start again (`start`), move the mouse out of the gamescope window onto your other
   output, back in, click. Then start a game that hides the cursor (mouse-look) and say whether
   the mouse stays inside the window. (`Mod+Escape` is G10's; it does not exist yet.)
6. Desktop Steam, no game: open Steam on the desktop, then `./steam-session-check.sh start --run <appid>`
   with any app id you own. Desktop Steam should close and the game start in gamescope.
7. Desktop Steam **with a game running**: start a game in desktop Steam, then run
   `./steam-session-check.sh start`. It must refuse (exit 3) and leave the game running.
8. `./steam-session-check.sh stop`, then `./steam-session-check.sh pack` and send the archive back
   with the notes from steps 2 to 7.

## What the report will answer

The hand-back (`../handbacks/G9.md`) lists, per Deck-only menu, whether it works with the shims,
what Steam really calls (and whether it uses the absolute `/usr/bin/steamos-polkit-helpers/...`
path, which the shims cannot answer on NixOS), and whether the window rule, output choice and
mouse behaviour match part 13. Results go in `../results/G9/`.

## Re-run after the fixes (2026-12-10)

Checks the three fixes from the first run: the update popup (SteamOS helpers now inside Steam's
FHS), the performance overlay and frame limiter (gamescope now runs `mangoapp`), and the output
choice (the focused window's output, at its logical size). About 15 minutes. Fetch the updated
script first (`curl -LO https://raw.githubusercontent.com/Kex1016/cakeos/plan/native-shell/docs/plans/native-shell/g9/steam-session-check.sh && chmod +x steam-session-check.sh`).

1. **Activate the fixed system until the next reboot** (the helpers live in Steam's FHS, which
   only a system build changes; `test` does not add a boot entry, a reboot undoes it). Use the
   config name your machine has in `/etc/cakeos/gen/` (`cakeos`, or `universe`/`tarot` on older
   installs):

   ```
   sudo nixos-rebuild test --refresh --flake /etc/cakeos#cakeos \
     --override-input hecate github:Kex1016/hecate/native/steam-gamescope
   ```

   This branch is not in the cache, so it may compile hecate (and hecate-greetd, which follows
   it) first. Then the session script, in the terminal you run the steps from:

   ```
   nix shell --refresh github:Kex1016/hecate/native/steam-gamescope#hecate-steam
   ```

2. `./steam-session-check.sh fhs`: lists `/usr/bin/steamos-polkit-helpers/` in Steam's FHS root;
   both firmware helpers must say exit 0.
3. Quit Steam. **Focus a window on DP-2** (the rotated one), then `./steam-session-check.sh start`.
   It should open fullscreen on DP-2, upright, filling it (1080x1920). `./steam-session-check.sh stop`,
   focus a window on DP-1, `start` again: it should open on DP-1 at 2560x1080.
4. In that session (DP-1), start any game, then in the `...` quick access menu → Performance:
   - performance overlay level 1, then 3: a bar or box with FPS appears over the game;
   - framerate limit (e.g. 30 or half rate): the overlay's FPS follows it.
   With the overlay on, run `./steam-session-check.sh overlay` from the desktop (or another
   output) and note what you saw.
5. Settings → System → **Check for updates**: there should be no "An error was encountered"
   popup any more.
6. `./steam-session-check.sh stop`, `./steam-session-check.sh shims`, `./steam-session-check.sh pack`,
   and send the archive with a line per step (worked / what you saw).

## Run 3 (after `65845ed`)

About 10 minutes. Only the frame limit and the window look are open. Fetch the script again
(same `curl` line as above).

1. Activate the new build until the next reboot (needed again: gamescope's Vulkan WSI layer,
   which the frame limit uses, is a system package):

   ```
   sudo nixos-rebuild test --refresh --flake /etc/cakeos#cakeos \
     --override-input hecate github:Kex1016/hecate/native/steam-gamescope
   nix shell --refresh github:Kex1016/hecate/native/steam-gamescope#hecate-steam
   ```

2. Quit Steam, focus a window on DP-1, `./steam-session-check.sh start`. Does the UI fill the
   screen and look sharp? Either way, run `./steam-session-check.sh xinfo` while it is up.
3. Start a game, turn the performance overlay on, set a frame limit (30, then half rate): does
   the overlay's FPS follow? Run `./steam-session-check.sh xinfo` again with the limit set.
4. `stop`, `pack`, and send the archive with a line for steps 2 and 3 (a screenshot if the
   window still looks wrong).

