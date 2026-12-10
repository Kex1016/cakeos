# G12: map your controller, on David's PC

Once the shell runs hecate `native/pad-mapping`, you don't need this script to fix a button:
Settings › gamepad › **buttons** lists each shell button with what it is on your pad now;
press **set**, then the button, and it's taken (**reset** goes back to the defaults). This
script is for now, before that build, and for anything the list can't see: a grip the kernel
never passes on shows nothing there, and the `hidraw` step below tells us whether it reaches
Linux at all.

`pad-map.py` asks you to press every button of the pad once (+, -, Home, Capture, the four face
buttons, L/R, ZL/ZR, both stick clicks, the d-pad, the four grips, then each stick) and records
which input node, event type and code each one sends. From that it writes:

- `map.json`: everything it saw, with the pad's ids, nodes and axis ranges;
- `hecate-config.json`: a `gamepad.controllers` entry for the shell (see below);
- `sdl-mapping.txt`: an SDL mapping line (`SDL_GAMECONTROLLERCONFIG`), for games that misread it.

It only reads. While it maps it holds the pad (`EVIOCGRAB`), so Steam and the shell don't act on
the presses; the hold ends when it exits. Python standard library only.

## Get it

```
nix shell nixpkgs#python3
curl -LO https://raw.githubusercontent.com/Kex1016/cakeos/plan/native-shell/docs/plans/native-shell/g12/pad-map.py
```

Close Steam first (it holds the pad and can react to the presses). Plug the pad in by USB if
you can; if it only works over Bluetooth, that's fine too. If it has a mode switch (Switch /
X-input / D-input), use the mode you play in, and say which.

## Steps

`sudo` is needed because a pad's extra nodes (the grips on some pads send keyboard keys on a
second node) are root-only. Run them from the folder with the script.

1. `sudo "$(command -v python3)" pad-map.py list`
   Shows each pad as `[N]`, with its other nodes under it. Note which N is yours (usually 0).
2. `sudo "$(command -v python3)" pad-map.py map --pad N`
   It first asks which letter is on the bottom one of the four letter buttons (you said A), then names those four by their letters. Then press each button
   it names, once. Sticks: push all the way in the named direction, then let go. A button your
   pad doesn't have: press `s` to skip it. `q` stops early and keeps what it has. At the end,
   press any button it didn't ask for (each once), then `s`.
3. If it says some grips sent nothing:
   `sudo "$(command -v python3)" pad-map.py hidraw --pad N`
   and hold each button it names for the whole 3 seconds (Enter starts each one). This records
   the raw HID reports, so we can see whether the grips reach Linux at all.
4. `sudo "$(command -v python3)" pad-map.py pack`
   Packs `~/pad-map-out/` into `~/pad-map-YYYYMMDD-HHMMSS.tar.gz`. Send that file back, plus
   the pad's make and model and its mode.

## Trying the map in the shell right away

`hecate-config.json` is a piece of the shell's config. Merge its `gamepad.controllers` block
into `~/.config/illogical-impulse/config.json` (under `gamepad`), and the shell picks it up live,
once the shell runs hecate `native/pad-mapping`. With it:

- `-` and `+` pressed together are the shell button (they already are `BTN_SELECT` and
  `BTN_START` on most pads: same as View + Menu);
- Capture and the grips (`Capture`, `L4`, `L5`, `R4`, `R5`) can go in chords, like
  `"View+Menu+R4": "screenshot"` in `gamepad.binds`, or be the shell button on their own with
  `"gamepad": { "button": "capture" }` (or `"L4"`, ...);
- the shell menu shows chords as `Minus+Plus+RB`.

Games are not affected: they read the pad themselves, grips included, when the kernel passes
them on.

## What the report will answer

Whether + and - and Capture are the codes the shell's defaults expect, whether the grips reach
evdev at all (and as which codes, on which node), and the SDL GUID and mapping of the pad.
Results go in `../results/G12/`, the analysis in `../handbacks/G12.md`.
