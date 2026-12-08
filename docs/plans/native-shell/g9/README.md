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
