# G0 results: who holds the pad, David's PC

Raw output of `g0/pad-holders.sh` (one file per phase, 2 s interval, home paths shortened to `~`),
run 2026-12-07 on hecate (Wayland), CachyOS kernel 7.3.6, pad = GameSir dongle ("Generic X-Box
pad", USB `3537:103e`, `xpad` driver, `event30`/`js0`). Games: Celeste (native Steam), PRAGMATA
(Proton, inside gamescope), SuperTuxKart (non-Steam SDL), Gamepad Tester in Zen (Gecko),
Steam Big Picture (gamescope), SurrounDead (Proton, mouse only).

Analysis: [`../../handbacks/G0.md`](../../handbacks/G0.md).

| File | Focused window (14 of 15 samples) | Holders of the real pad `event30` besides hecate | Holders of Steam's virtual pad `event259` |
| --- | --- | --- | --- |
| `idle.txt` | foot | none | (no such node) |
| `steam-idle.txt` | Steam | steam | none |
| `steam.txt` | Celeste (fullscreen) | steam, Celeste.bin.x86_64 (SteamAppId 504230) | (no such node) |
| `proton.txt` | gamescope: PRAGMATA | steam | winedevice.exe (STEAM_COMPAT_APP_ID 3357650) |
| `sdl.txt` | SuperTuxKart | steam, supertuxkart, zen | (no such node) |
| `browser.txt` | zen: Gamepad Tester | steam, zen | (no such node) |
| `browser-plain.txt` | zen: AniList toolbox | steam, zen | (no such node) |
| `steam-background.txt` | foot (Celeste behind it) | steam, Celeste, zen | (no such node) |
| `bigpicture.txt` | gamescope: Steam Big Picture | steam (`-tenfoot`), zen, winedevice.exe (app id 0) | zen, winedevice.exe (app id 0) |
| `mouse-game.txt` | gamescope: SurrounDead | steam, zen | (no such node) |

Every focused window was `foot` in the first sample of each run (the terminal that started the
script), then the game.

View + Menu test (David, by hand, no script): pressing both buttons on a game, the game receives both.

`browser-plain-rerun.txt`: Zen restarted with one plain tab, focused: only `steam` holds `event30`; Zen holds no pad node.
