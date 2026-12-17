# G0: who holds the pad, on David's PC

`pad-holders.sh` lists every pad node (`/dev/input/event*`, `js*`, `hidraw*`) with its ids, whether
it is a virtual (uinput) device, and every process that has it open, once every 2 seconds while
you play. It only reads `/proc`, `/sys` and udev; it changes nothing and needs no root.

It tests part 2 of [the plan](../../native-shell.md): that Steam's own client is never the
answer, that its virtual pad (vendor `28de`) leads to the game, that a browser holds a pad only
when a page uses the Gamepad API, and what Proton, Flatpak and pressure-vessel look like in `/proc`.

## Steps

Copy the script to the PC (or clone this repo) and run it from a terminal **as your own user**.
Each run is one phase; the output goes to `~/g0-out/<phase>.txt` and to the terminal. Plug in the
pad you normally use, wired or Bluetooth, before you start, and say which it is in your reply.

| # | Phase name | Set up | Command |
| --- | --- | --- | --- |
| 1 | `idle` | No Steam, no game open. Press a few buttons. | `./pad-holders.sh idle 20` |
| 2 | `steam-idle` | Start Steam (desktop mode, not Big Picture). No game. Press buttons. | `./pad-holders.sh steam-idle 20` |
| 3 | `steam` | Start a **native Linux Steam game** that uses the pad. Get to where the pad works, keep the window focused, press buttons while it samples. | `./pad-holders.sh steam 30` |
| 4 | `proton` | A **Proton game** that uses the pad, same way. | `./pad-holders.sh proton 30` |
| 5 | `sdl` | A **non-Steam SDL game** (any native game, or `sdl2-jstest`/`jstest-gtk`, or a Lutris or Heroic game), same way. | `./pad-holders.sh sdl 30` |
| 6 | `browser` | Open a pad page in your browser (https://hardwaretester.com/gamepad), press a button once so the page sees the pad, then run the command. Keep the tab focused. | `./pad-holders.sh browser 30` |
| 7 | `browser-plain` | Same browser, a normal page (no pad page), nothing pad-related open. | `./pad-holders.sh browser-plain 20` |
| 8 | `steam-background` | The Steam game from phase 3 still running, but **focus another window** (a terminal). | `./pad-holders.sh steam-background 20` |

Extra to try when you can (name the phase anything, it is just a label):

- Big Picture, or a game started from Steam in gamescope, as `bigpicture`.
- A mouse-only game focused with the pad plugged in, as `mouse-game`.
- View + Menu pressed together on a game, then say in your reply what the game did (pause menu?).
  This is the "does the game see the chord's first press" check from part 3.

Run `./pad-holders.sh <phase> 30 2` the same way; the arguments are phase, seconds, interval.
You can run the script from a second terminal while the game keeps focus (use a keybind, or SSH from
another machine, since opening a terminal over the game changes the focused window; the script
prints the focused window each time so the file shows which it was).

When you are done:

```
./pad-holders.sh pack
```

This makes `~/g0-pad-holders-<time>.tar.gz`. Send it back (or paste the phase files), and add
which games you used for each phase, the pad's model and connection, and what the View + Menu
test did. Commands lines in the output may contain paths and game names; paths under your home are
shortened to `~`. Skim the files for anything private first.

## What the report will answer

The hand-back (`../handbacks/G0.md`) goes through the plan's part 2 claim by claim: Steam's
virtual pad ids and holders, whether the client process ever shows up as the holder, what each
game type looks like (pid, app id, sandbox), what a browser shows with and without a pad page,
whether a focused game is always found by pid (and when the fullscreen fallback is needed), and
what the 100 ms View + Menu wait must allow for. Results go in `../results/G0/`.
