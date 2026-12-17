# Mockup sources

The scripts D0 uses to draw the "Portal and services" boards of the haiiro shell mockups canvas
(https://claude.ai/artifact/JhLjPHf6N7PTanp8mfus2t). Rendered boards stay on the canvas and in
the project files (`portal/D0/`), not in git.

| File | What it is |
| --- | --- |
| `build.py` | writes every board into a copy of the canvas's `project/` folder; `--index` also lays the rows out in `canvas.json` |
| `kit.py` | the shared parts: window, prompt line, hints, buttons, settings rows, graphs, code view, `page()` |
| `b_satchel.py` | Satchel (14 boards) and the file chooser (3) |
| `b_services.py` | Reliquary, drives, Orrery, Memento's settings, Lens, the capture marks, the share picker |
| `b_portal.py` | Crossroads' dialogs |
| `b_scribe.py`, `b_wisp.py`, `b_ley.py`, `b_scry.py` | one file per app |
| `b_pad.py` | the two-stick keyboard and the pad layouts |
| `portal.css` | the row's stylesheet, copied next to the boards |
| `draw.py`, `apps.py`, `ui.py`, `filetypes.py` | the portal icon set (from project files `portal-apps/icons/gen/`), drawn inline |
| `controller.py` | pad glyphs, from the native shell plan's mockup scripts |
| `art.py`, `assets.json` | the placeholder pictures (night scenes in the palette) and their asset ids on the canvas |
| `note.txt` | the teal note beside the rows |
| `render.js` | static screenshots without the canvas runtime (Playwright) |
| `ds.py`, `ds-assets.json` | cuts the approved parts out of the built boards into design-system cards (`components/<Name>/README.md` and `preview.html`) and the stylesheet block; the json maps picture names to the design system's own asset ids |
| `ds_check.js` | renders each card with the design system's stylesheet and again with the canvas's, for a pixel comparison |

## Changing a board

```sh
# 1. a copy of the canvas's project folder: canvas.json at least, read from the live canvas
python3 build.py <project dir> --index
# 2. look at it (absolute paths; <blob dir> holds the pictures named by asset id)
node render.js <project dir> <blob dir> <out dir> 2 SatchelBrowse.dc.html
# 3. publish the changed boards, portal.css and canvas.json to the canvas
```

`--index` removes the boards and notes an earlier run placed and places them again below the
rows that are already there. It is for the first run and for added or resized boards. Once
the canvas page has saved `canvas.json` itself (it does when the canvas is opened), prefer
`--notes`: it only rewrites the texts of this row's notes and leaves every other line as the
page wrote it. Always start from the live `canvas.json`: a publish that undoes lines the page
wrote is refused. `render.js` reports elements whose
content is cut or sits outside its board.

## The design system

After David approved the boards (2026-12-12) their parts went into the haiiro design system
(https://claude.ai/artifact/YMSijrDsHwzCfhFi4jDaSA): the group Apps (20 cards) and two more
cards in Gamepad (StickKeyboard, PadAppRows).

```sh
# <project dir> is the built canvas folder from above
python3 ds.py <project dir> <out dir> ds-assets.json
# <ds dir> holds the design system's bundle.css as it was before the Apps block, tokens.json and fonts/
CANVAS_FONTS=1 node ds_check.js <out dir> <ds dir> <blob dir>   # shots/<Name>.ds.png and .cv.png must be equal
node ds_check.js <out dir> <ds dir> <blob dir>                  # prints any card taller or wider than its frame
```

`ds.py` writes `portal.ds.css`: `portal.css` with every rule scoped under `.apps` and ten classes
renamed, because the design system's stylesheet already has unscoped `.code`, `.fld`, `.tabs`,
`.ask`, `.tip`, `.k`, `.dim`, `.cap`, `.hd` and `.big` (they become `.ed`, `.ifld`, `.atabs`,
`.qline`, `.stip`, `.ky`, `.dm`, `.pcap`, `.shd`, `.mnum`; the pad's `.tile`, `.cells`, `.pbar2`
are `.ptile`, `.pcells`, `.padbar` as in N20). It is the block at the end of the design system's
`components/bundle.css` that starts `/* ---- Apps (`: when `portal.css` changes, rerun and
replace that block. `CANVAS_FONTS=1` renders both sides with the canvas's font stack, since the
design system's Unifont fallback draws a few glyphs (★ … ×) differently.
