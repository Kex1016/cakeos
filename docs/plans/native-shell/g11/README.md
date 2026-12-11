# G11: Decky Loader, on David's PC

`decky-check.sh` runs hecate's Decky Loader package (`programs.hecate.gaming.decky`, hecate
`native/decky-loader`) as a **temporary** root unit, `decky-g11`, with the same settings the
NixOS option uses, so it needs no rebuild. It creates Steam's CEF debugging file if it is missing,
and keeps plugins in `/var/lib/decky-g11`. `stop --purge` takes all of that away again; a reboot
ends the unit too. Part 13 of [the plan](../../native-shell.md) says what Decky is for.

One difference from the option: here plugins run as **you** (as on a Deck), while the option's
default is a `decky` system user. The VM test (`vm-decky`) covers that default.

## Get it

Steam in gamescope comes from G9's branch, as in G9's run:

```
nix shell github:Kex1016/hecate/native/steam-gamescope#hecate-steam
```

Run the steps in that shell, from a terminal on the hecate desktop. `start`, `record` and `stop`
ask for your sudo password (the unit is root's, like the real service).

## Steps

Output goes to `~/g11-out/<name>.txt` and the terminal.

1. `./decky-check.sh env`
2. With **Steam closed** (desktop Steam too: Steam reads the CEF file only when it starts):
   `./decky-check.sh start`. It builds Decky (a few minutes the first time) and should end with
   the unit `active (running)` and something listening on `127.0.0.1:1337`.
3. `hecate-steam` (Steam in gamescope). Press the `...` button (quick access menu): a **plug icon**
   at the bottom of its tabs means Decky is in. Note how long it took to appear, or that it never did.
4. In Decky's tab, open the **store** (shopping bag icon) and install:
   - **ProtonDB Badges**: open any game's page; a ProtonDB badge should show on it.
   - **SteamGridDB**: on a game's page, press the gear/`...` → *Change artwork*, pick any art and
     apply it; it should stay after leaving the page.

   If one of them isn't in the store, take any other plugin and say which. Note for each:
   installs, shows up, works, or the error it shows.
5. Still in gamescope: Decky's tab → gear (settings) → check it shows a version (`v3.3.1`), and
   don't press *Update* (it can't update itself here, that is expected).
6. Back on the desktop (end the session with Power → Switch to Desktop, or run
   `./decky-check.sh record` from another terminal while it runs): `./decky-check.sh record`.
7. `./decky-check.sh stop --purge`, then `./decky-check.sh pack` and send the archive back with
   your notes from steps 3 to 5.

## What the report will answer

Whether Decky's menu reaches Steam in gamescope on NixOS through the CEF file alone, whether a
UI-only plugin and one with a Python backend work, which user each plugin's process runs as,
and what listens on 1337 and 8080 (the CEF port's address is RG2's question). Results go in
`../results/G11/`, the analysis in `../handbacks/G11.md`.
