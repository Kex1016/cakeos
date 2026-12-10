# Pad parts for the haiiro design system (2026-12-10, after David approved the N20 boards).
# Writes the "Gamepad" group of the design system from the same helpers the canvas boards use:
# components/Pad*/{README.md,preview.html} and pad.ds.css, the pad stylesheet as the design system
# carries it (appended to components/bundle.css).
#
# usage: PIXELARTICONS=.../svg python3 ds.py <out dir>
#        -> <out>/project/components/<Comp>/..., <out>/pad.ds.css
#
# The design system's bundle.css already has .tile (ThumbTile), .cells (PixelCells) and .pbar
# (PlayerBar), so those pad classes are renamed there: .tile -> .ptile, .cells -> .pcells,
# .pbar2 -> .padbar. Every pad rule is scoped under .pad. .seg, .set and .spin are already in the
# bundle (same rules), the old .pbar and the on-screen keyboard (.osk) were cut, so they are left out.
import sys, os, re
HERE = os.path.dirname(os.path.abspath(__file__))
OUT = sys.argv[1] if len(sys.argv) > 1 else 'ds-out'
sys.path.insert(0, HERE)
sys.argv = ['gen', OUT]
exec(open(os.path.join(HERE, 'gen.py')).read().split('# 1 Controller home')[0])
_n20 = open(os.path.join(HERE, 'n20.py')).read()
exec(_n20[_n20.index('from controller import ring_glyph'):_n20.index('# A. Games page')])
exec(_n20[_n20.index('def tb(name'):_n20.index('tester = f')])

# design-system asset ids of covers.py's "deepwell" art (copied from the canvas): cover, dithered, header
U = {'deepwell': ('33633dca477347914190026736494bf8', 'e01165afb963a387a38e6406bf505f72', 'f57f1c0c088a559f626252c039c279fa')}

def strip(label, html, note):
    return f'<div style="display: flex; flex-direction: column; gap: 12px;"><p class="lab" style="font-size: 16px;">{label}</p><div style="border: 2px solid var(--ink-hairline);">{html}</div><p class="sm c1">{note}</p></div>'

RENAME = {'tile': 'ptile', 'cells': 'pcells', 'pbar2': 'padbar'}
DROP = re.compile(r'^\.(osk|pbar|seg|set|spin)\b(?!2)')

def css():
    src = open(os.path.join(HERE, 'pad.css')).read()
    out = ['/* ---- Gamepad mode (pad parts, from the N20 boards, 2026-12-10). Everything is scoped under .pad;',
           '   .ptile, .pcells and .padbar are the canvas\'s .tile, .cells and .pbar2. ---- */']
    for i, piece in enumerate(re.split(r'(/\*.*?\*/)', src, flags=re.S)):
        if i % 2:
            if i > 1: out.append(piece)
            continue
        for m in re.finditer(r'([^{}]+)\{([^}]*)\}', piece):
            sels = [s.strip() for s in m.group(1).split(',')]
            if any(DROP.match(s) for s in sels): continue
            fixed = []
            for s in sels:
                for a, b in RENAME.items(): s = re.sub(r'\.' + a + r'\b', '.' + b, s)
                fixed.append(s if s == '.pad' or s.startswith('.pad ') else '.pad ' + s)
            out.append(f'{", ".join(fixed)} {{{m.group(2)}}}')
    keep = [l for i, l in enumerate(out) if not (l.startswith('/*') and i > 0 and (i + 1 == len(out) or out[i + 1].startswith('/*')))]
    keep += ['/* Outside a window\'s .content, paragraphs in these keep no margins */',
             '.pad .log p, .pad .capture p, .pad .sframe p { margin: 0; }']
    return '\n'.join(keep).replace('summoned by holding Guide', 'summoned by holding the shell button') + '\n'

def ren(html):
    def cls(m):
        return 'class="' + ' '.join(RENAME.get(c, c) for c in m.group(1).split()) + '"'
    return re.sub(r'class="([^"]*)"', cls, _glyphs(html))

def card(name, group, height, body, readme, width=None, pad='24px 32px'):
    w = f' width={width}' if width else ''
    html = (f'<!-- @dsCard group="{group}" height={height}{w} -->\n'
            '<!doctype html><html><head><meta charset="utf-8"></head><body>\n'
            f'<div class="pad" style="padding:{pad};background:var(--color-base);color:var(--color-text)">\n{ren(body)}\n</div>\n</body></html>\n')
    d = os.path.join(OUT, 'project', 'components', name)
    os.makedirs(d, exist_ok=True)
    open(os.path.join(d, 'preview.html'), 'w').write(html)
    open(os.path.join(d, 'README.md'), 'w').write(readme.strip() + '\n')

GROUP = 'Gamepad'
COL = lambda gap=24, extra='': f'<div style="display: flex; flex-direction: column; gap: {gap}px;{extra}">'
ROW = lambda gap=24, extra='': f'<div style="display: flex; gap: {gap}px; align-items: center;{extra}">'
LAB = lambda t: f'<p class="lab" style="font-size: 16px;">{t}</p>'

# 1. Focus -------------------------------------------------------------------------------------------------
card('PadFocus', GROUP, 420, f'''{COL(28)}
  {LAB('tiles')}
  <div style="display: grid; grid-template-columns: repeat(3, 280px); gap: 32px; padding-left: 32px;">
    <div class="tile focus"><span class="dith big pine" style="height: 120px;"></span><span>Hollow Knight</span><span class="sm c1">steam &middot; 2h ago</span></div>
    <div class="tile"><span class="dith big" style="height: 120px;"></span><span>Celeste</span><span class="sm c1">steam &middot; yesterday</span></div>
    <div class="tile"><span class="dith big lo" style="height: 120px;"></span><span>Balatro</span><span class="sm c1">steam &middot; 3 days</span></div>
  </div>
  {LAB('rows and a field')}
  <div style="display: grid; grid-template-columns: 560px 560px; gap: 40px;">
    <div class="list" style="gap: 4px;">
      <div class="prow focus"><span class="ic">{I("reboot")}</span><span class="grow">try again</span></div>
      <div class="prow"><span class="ic c3">{I("games")}</span><span class="grow">show steam</span><span class="meta">the big-screen session</span></div>
    </div>
    <div class="pfield focus"><span>lofi</span><span class="caret"></span></div>
  </div>
</div>''', '''
# PadFocus

Where the pad is: a 3px rose frame with a rose `»` in front of it, on tiles (`.ptile.focus`), rows (`.prow.focus`, on an overlay band) and fields (`.pfield.focus`). Gamepad mode's only focus mark.

Wrap every gamepad-mode surface in `.pad`: the 8x16 face at 2x (32px, `line-height` 1.15), `.md` 24px and `.sm` 16px. Pad targets are big: a row is at least 64px tall, a tile pads 16px.

- **Tiles** (`.ptile`): hairline frame on surface, picture then name then a `.sm .c1` meta line. Focused, the frame becomes 3px rose (padding drops to 15px so nothing moves) and `»` sits 32px to the left, so a grid of tiles needs 32px of air on its left.
- **Rows** (`.prow > .ic + .grow + .meta`): icon, the words, a 16px meta at the end. Focus adds the overlay band and the `»` inside the frame.
- **Fields** (`.pfield`): a text field in gamepad mode is typed on the real keyboard (there is no on-screen keyboard); focus is the same rose frame, the caret a 16x32 text block.
- Keyboard focus elsewhere in haiiro stays the 2px foam outline: rose means the pad.

The consumer provides the picture, the words and the icon. Contrast: rose 9.8:1 on surface and 9.0:1 on the overlay band; text 12.5:1 on surface; the `.c1` meta line is 3.2:1 on surface, so it only repeats what the tile already says (flagged, as on the boards). Tokens: `color-rose`, `color-surface`, `color-overlay`, `color-base`, `color-text`, `ink-hairline`, `ink-muted`.
''', width=1300)

# 2. Tabs --------------------------------------------------------------------------------------------------
card('PadTabs', GROUP, 120, f'''{COL(28)}{tabs("games")}{tabs("home")}</div>''', '''
# PadTabs

A panel's pages, stepped with the shoulder buttons: LB and RB glyphs either side, the current page on a pine band, the rest subtle, each with its pad icon at 1x.

Markup: the LB glyph, `nav.ptabs > span.on.tl | span.off.tl` (icon + word), the RB glyph. Text 24px. Five pages at most; a panel with one page shows no tabs. The line may end with a `.sm .c1` note on the right (the controller home says how to leave gamepad mode there).

Contrast: text on pine 4.0:1 (single words only, as everywhere in the shell); subtle 5.5:1 on base. Tokens: `color-pine`, `color-text`, `color-subtle`.
''', width=1600)

# 3. Bar ---------------------------------------------------------------------------------------------------
card('PadBar', GROUP, 520, f'''{COL(28)}
  {strip("on the desktop", pbar(), "Nothing open: the crumb says desktop. The shell button glyph is the only hint the bar keeps.")}
  {strip("a panel open", pbar(crumb=("home","controller home"), tabs="home &middot; games &middot; apps"), "The crumb names the panel; LB / RB and the page names show when it has pages.")}
  {strip("a notification arrives", pbar(note="Kuro: are we still on for tonight?", bell=4), "The middle shows it for 4 s instead of the clock, then the bell counts it.")}
  {strip("pad battery low", pbar(cells=1, low=True), "The pad's cells turn love under 20 %; each pad has its player number.")}
</div>''', '''
# PadBar

The bar in gamepad mode: 64px instead of 40, icons instead of words, three parts. Left, where you are (the pine ☼ and a crumb on an overlay band); middle, the clock at 32px and the date; right, volume, network, notifications and each pad last (player number on pine, the pad icon, battery as `.pcells`), then the shell-button glyph.

Markup: `header.padbar > div.side + div.mid + div.side.right`, `.crumb` (`.crumb.c1` when nothing is open), `.st` status items (`.st.low` love), `.pnum`, `.pcells > i(.f)`. Text 24px, icons at 1x.

- Workspaces, the window title, the tray and the keyboard layout go: a pad can't act on them. Any key or mouse movement brings back the desktop Bar.
- A notification takes the middle for 4 s, then the bell counts it.
- Over a game neither bar shows; ChordToast appears top right instead.

Contrast: text 12.5:1 on surface; love 5.7:1; the battery cells are foam (9.7:1) or love. Same surface and 3px overlay seam as the desktop Bar. Tokens: `color-surface`, `color-overlay`, `color-pine`, `color-foam`, `color-love`, `color-gold`, `color-text`.
''', width=1920, pad='16px 24px')

# 4. Hint strip --------------------------------------------------------------------------------------------
H1 = HINTS([("a","A","play"),("b","B","close"),("x","X","sort"),("y","Y","details"),("","LB/RB","pages"),("","LT/RT","adjust"),("","&#9776;","options"),("shell","","hold: square menu")])
H2 = HINTS([("a","A","play"),("b","B","close"),("x","X","sort"),("y","Y","details"),("","LB/RB","pages"),("","LT/RT","adjust"),("","START","options"),("shell 360","","hold: square menu")])
card('PadHints', GROUP, 150, f'''{COL(20)}{LAB('xbox one')}{H1}{LAB('the same, on a 360')}{H2}</div>''', '''
# PadHints

The line at the foot of every pad surface: what each button does here, as a controller glyph and one word. 16px subtle text, 40px between hints, 10px between glyph and word.

Markup: `.hints > span > (glyph) + word`. Hints follow the pad in use: a 360 shows Back and Start where a One shows View and Menu, and the shell button is its own 48px glyph, so a hint line can't assume square glyphs. Order: A, B, X, Y, then shoulders, then menus, then the shell button. Leave out buttons that do nothing on that screen.

Contrast: subtle 5.5:1 on base; face-button glyphs carry their own inks (see ControllerGlyphs). Tokens: `color-subtle`.
''', width=1600)

# 5. Controller glyphs -------------------------------------------------------------------------------------
groups = [("face buttons", ["btn-a","btn-b","btn-x","btn-y"]), ("shoulders", ["btn-lb","btn-rb","btn-lt","btn-rt"]),
          ("d-pad", ["dpad","dpad-up","dpad-down","dpad-left","dpad-right","dpad-ud","dpad-lr"]),
          ("sticks and centre", ["stick-l","stick-r","btn-view","btn-menu","btn-guide"]),
          ("360 centre and the shell button", ["btn-back","btn-start","btn-shell","btn-shell-360"])]
secs = ''
for title, names in groups:
    cs = ''.join(f'<div class="icell"><div class="row">{glyph(n,3)}{glyph(n,2)}{glyph(n,1)}</div><span class="nm">{n}</span></div>' for n in names)
    secs += f'{COL(12)}{LAB(title)}<div style="display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); gap: 16px;">{cs}</div></div>'
card('ControllerGlyphs', GROUP, 1100, f'{COL(24)}{secs}</div>', '''
# ControllerGlyphs

The controller's buttons as 24x24 pixel glyphs (`svg.cg`, crispEdges), for every hint in gamepad mode. Shown at 24, 48 or 72px, never in between.

- **Face buttons** are solid discs in their ink with the letter cut out: A foam, B love, X pine, Y gold. Everything else is drawn in `currentColor` (the text ink by default).
- **360 centre**: Back and Start are discs with an arrowhead cut out, where a One has View and Menu.
- **The shell button** is View and Menu pressed together (Back and Start on a 360), so it has one glyph of its own: two 20px buttons joined by `+`, 48x24. Hint layouts must allow for it.
- **Guide** is a plain ring with a diamond, never a console maker's logo, and shows only when `gamepad.button = "guide"`.
- D-pad variants fill the arm that does something on that screen.

Drawn for haiiro, no third-party art. Generator: `controller.py` in cakeos `docs/plans/native-shell/mockup-src/`; the shell kit (`haiiro_iced::pad`) ships the same maps as bitmaps. Not drawn yet: Nintendo-style `-` / `+`, Capture and back grips.

Contrast: pine X is 3.4:1 on base (a shape, 3:1); the others are 5.7:1 or more. Tokens: `color-foam`, `color-love`, `color-pine`, `color-gold`, `color-iris`, `color-text`.
''', width=1700)

# 6. Held-A ring -------------------------------------------------------------------------------------------
rings = ''.join(f'<div class="sframe ring"><div class="sbox">{ring_glyph(p, "danger", 2, done=(p == 1), label=l)}</div><span class="nm">{l}</span></div>'
                for p, l in [(0, '0 ms'), (0.25, '250 ms'), (0.5, '500 ms'), (0.75, '750 ms'), (1, '1 s: done, rumble')])
gold = ''.join(f'<span>{ring_glyph(p, "reboot", 1, done=(p == 1))}</span>' for p in (0, .25, .5, .75, 1))
card('HoldRing', GROUP, 520, f'''{COL(24)}
  {LAB('held A &middot; quit game, shut down')}
  <div class="srow">{rings}</div>
  {ROW(48)}<span class="lab" style="font-size: 16px;">reboot, in gold</span><span style="display: flex; gap: 24px; align-items: center;">{gold}</span></div>
  <div style="width: 640px;"><div class="prow focus"><span class="ic c2">{I("power")}</span><span class="grow c2">quit game</span>{ring_glyph(.5, 'danger', 1, label='A held, half way')}</div></div>
</div>''', '''
# HoldRing

The confirm for anything a pad can't undo (quit game, shut down, reboot): A must be held for one second, and a ring round the A glyph fills while it is.

- 40x40 at 1x: the A glyph, and a 3px ring two pixels out on a highlight-high track.
- It fills clockwise from 12 o'clock in 24 steps (one every 42 ms), in the action's ink: love for quit and shut down, gold for reboot. Never an easing curve.
- Let go early and it drains in 4 steps and nothing happens. Full, four rumble ticks show, the pad rumbles once (120 ms) and the action runs.
- In a row it sits at the end at 1x, after the words, in place of the meta. It is a bitmap of its own, not the A glyph with an outline.

Generator: `ring_glyph(progress, ink, scale, done)` in `controller.py`. Contrast: the fill is the action's ink (love 6.1:1, gold 10.8:1 on base); the track is 2.2:1 and only shows how far there is to go. Tokens: `color-love`, `color-gold`, `color-foam`, `color-highlight-high`.
''', width=1300)

# 7. Pad icons ---------------------------------------------------------------------------------------------
names = [("home","controller home"),("search","launcher"),("quick","quick panel"),("bell","notifications"),("media","media"),("windows","window picker"),
         ("screenshot","screenshot"),("record","record"),("power","shut down / quit"),("sleep","sleep"),("reboot","reboot"),("logout","log out"),
         ("games","games"),("apps","apps"),("settings","settings"),("pad","controller"),("gamemode","game mode"),("volume","volume"),
         ("wifi","wifi"),("bluetooth","bluetooth"),("mic","mic"),("back","back"),("check","on / done")]
cellsh = ''.join(f'<div class="icell"><div class="row"><span class="grid16" style="padding: 0;">{svg(n,3)}</span><span>{svg(n,2)}</span><span>{svg(n,1)}</span><span>{svg(n,2,False)}</span></div><span class="nm">{l} <span class="c1">&middot; {n}</span></span></div>' for n, l in names)
inuse = ''.join(f'<span class="st md {c}">{svg(n)}<span>{t}</span></span>' for n, c, t in [("volume","","64"),("bell","c2","3"),("gamemode","c3","game mode"),("check","c6","saved"),("media","c7","lofi"),("record","c2","rec 0:30")])
card('PadIcons', GROUP, 1000, f'''{COL(28)}<div class="isheet">{cellsh}</div>{ROW(48)}<span class="lab" style="font-size: 16px;">in use</span>{inuse}</div></div>''', '''
# PadIcons

The gamepad mode's icon set: 24x24 pixel icons (`svg`, crispEdges). The outline is in the ink the element already uses; a dithered shade in one accent ink fills the main shape, kept one pixel off the outline. The one exception to haiiro's "no icon set", and only inside `.pad`.

- Sizes: 1x (24, rows and the bar), 2x (48, tiles), 3x (72, the square menu). Never in between.
- Without the shade (last column) for small or disabled states.
- Record's dot is solid because it means live.
- Names: home, search, quick, bell, media, windows, screenshot, record, power, sleep, reboot, logout, games, apps, settings, pad, gamemode, volume, wifi, bluetooth, mic, back, check.

Outlines are rasterised from **pixelarticons** 2.4.2 by Gerrit Halfmann (MIT License, github.com/halfmage/pixelarticons), except bluetooth and record, drawn to match. Keep that notice wherever the icons ship. Generator: `icons.py` in cakeos `docs/plans/native-shell/mockup-src/` (needs `PIXELARTICONS`); the shell kit ships them as bitmaps.

Contrast: outlines take their element's ink; on base, text is 13.4:1 and the accents 6.1:1 or more. Tokens: `color-text` and the accent inks.
''', width=1920)

# 8. Game tile ---------------------------------------------------------------------------------------------
def frame(label, html, note=''):
    n = f'<span class="sm c1">{note}</span>' if note else ''
    return f'<div class="sframe"><div class="sbox">{html}</div><span class="nm">{label}</span>{n}</div>'
states = ''.join([
    frame('idle', tile(cover('deepwell'), 'Deepwell', 'steam &middot; 5 days'), 'dithered copy'),
    frame('focused', tile(cover('deepwell', True), 'Deepwell', 'steam &middot; 5 days', focus=True), 'own colours'),
    frame('starting', tile(cover('deepwell', True), 'Deepwell', '<span class="dots"><i></i><i></i><i class="off"></i></span> starting', focus=True, meta_cls='c6'), 'up to 60 s'),
    frame('running', tile(cover('deepwell'), 'Deepwell', 'running &middot; A resumes', meta_cls='c6'), 'focuses its window'),
    frame("didn&rsquo;t start", tile(cover('deepwell', True), 'Deepwell', "didn&rsquo;t start", focus=True, meta_cls='c2'), 'A: what happened'),
    frame('header only', tile(header_tile('deepwell'), 'Kiln', 'steam'), 'no cover, wide header'),
    frame('no art', tile(gen_tile('Pocket Garden', 'gold'), 'Pocket Garden', 'desktop'), 'drawn from the name'),
])
card('GameTile', GROUP, 520, f'<div class="srow" style="padding-left: 32px;">{states}</div>', '''
# GameTile

A game in the library and on the controller home: its cover at 192x288 (Steam's 600x900 art at whole pixels), the name at 24px and a 16px status line, on a PadFocus tile (`.ptile.ctile`).

- **Idle** tiles show the haiiro copy of the cover (ordered Bayer to the palette); only the **focused** tile shows the original.
- **Starting**: three foam cells that step, never spin (`.dots`), for up to 60 s. **Running**: foam "running", A focuses its window. **Didn't start**: the line turns love and A opens what happened (try again, show steam, the log).
- Art falls back cover, then **header only** (`.htile`: the wide header in the middle of a dithered tile), then **no art** (`.gtile.gold|iris|foam`: the games icon and the name on a tinted dither). The ink comes from a hash of the name, so it stays the same.
- Rows of six (`.covers6`) with 20px gaps; `.shelf` scrolls with a foam `.scrollmark`.

The consumer provides the art (cover, header), the name and the status. Contrast: name 12.5:1 on surface, foam 9.7:1, love 5.7:1, `.c1` meta 3.2:1 (flagged: repeats the source). Tokens: `color-surface`, `color-base`, `color-highlight-med`, `color-foam`, `color-love`, `color-gold`, `color-iris`, `color-rose`.
''', width=1920, pad='24px 32px')

# 9. Square menu -------------------------------------------------------------------------------------------
cells = [("&#8598;","media","now playing","media"),("&#8593;","launcher","search","search"),("&#8599;","quick","toggles","quick"),
         ("&#8592;","windows","picker","windows"),None,("&#8594;","notifications","3 new","bell"),
         ("&#8601;","screenshot","region","screenshot"),("&#8595;","home","controller","home"),("&#8600;","session","power","power")]
grid = ''
for c in cells:
    if c is None:
        grid += f'<div class="hub">{glyph("btn-shell",2,"View and Menu")}<span>release: open</span><span>back to centre: cancel</span></div>'; continue
    d, n, k, ic = c
    grid += f'<div class="cell{" focus" if n == "quick" else ""}"><span class="dir">{d}</span>{svg(ic,3)}<span>{n}</span><span class="key">{k}</span></div>'
card('SquareMenu', GROUP, 760, f'''{ROW(40, ' align-items: center;')}
  <section class="window" style="padding: 24px;"><span class="section-header md">hecate: ~/summon</span><div class="content" style="padding: 24px;"><div class="sq" aria-label="Square menu">{grid}</div></div></section>
  {COL(20, ' width: 360px;')}<div style="display: flex; gap: 20px; align-items: center;"><span class="stick"><i style="right: 6px; top: 6px;"></i></span><span class="md c1">stick up-right picks <span class="c4">quick</span></span></div></div>
</div>''', '''
# SquareMenu

haiiro's radial menu, made square: hold the shell button (View and Menu) for 250 ms and a 3x3 grid appears in the middle of the screen. Tilt either stick or press the D-pad towards a cell and let go: that panel opens. The centre cancels.

- Cells (`.sq > .cell`) are 200x200 on surface: the direction arrow top left, the icon at 3x, the name, a 16px key word. The picked cell is the PadFocus rose frame on overlay.
- The hub (`.sq > .hub`) is a 5px double pine frame on base with the shell-button glyph and two hints.
- The cell is chosen by direction, not focus, so a flick-and-release works without looking. `.stick` shows the stick's position in a hint.
- The eight cells are the user's (Settings › gamepad › controls, see ChordCapture). Tap the shell button: controller home. Over a game: the ShellMenu instead.

Contrast: rose 9.0:1 on overlay; the pine hub frame 3.4:1 on base (a border). Tokens: `color-surface`, `color-overlay`, `color-base`, `color-pine`, `color-rose`, `color-muted`, `ink-hairline`.
''', width=1200)

# 10. Shell menu -------------------------------------------------------------------------------------------
SG = lambda b, l: f'<span class="chord">{glyph("btn-shell",1,"View and Menu")}+{glyph(b,1,l)}</span>'
card('ShellMenu', GROUP, 760, f'''<div style="position: relative; height: 700px;">
  <div class="game"><span class="gl" style="left: 640px;">a fullscreen game that holds the pad</span></div>
  <section class="window" style="position: absolute; left: 40px; top: 40px; width: 560px;">
    <span class="section-header md">shell menu</span>
    <div class="content" style="display: flex; flex-direction: column; gap: 4px; padding: 20px 24px;">
      <p class="sm c1" style="margin-bottom: 8px;">Hollow Knight &middot; 1h 12m &middot; pad held by the game</p>
      <div class="prow focus"><span class="ic">{svg("screenshot")}</span><span class="grow">screenshot</span>{SG("btn-rb","RB")}</div>
      <div class="prow"><span class="ic c2">{svg("record")}</span><span class="grow">record last 30 s</span>{SG("btn-lb","LB")}</div>
      <div class="prow"><span class="ic">{svg("volume")}</span><span class="grow">volume <span class="c6">64</span></span>{SG("dpad-ud","D-pad up and down")}</div>
      <div class="prow"><span class="ic">{svg("mic")}</span><span class="grow">mute mic</span>{SG("btn-y","Y")}</div>
      <div class="prow"><span class="ic c3">{svg("gamemode")}</span><span class="grow">game mode <span class="c6">on</span></span></div>
      <div class="prow"><span class="ic c3">{svg("bell")}</span><span class="grow">notifications <span class="c6">3</span></span></div>
      <div class="prow"><span class="ic c2">{svg("power")}</span><span class="grow c2">quit game</span><span class="meta">hold</span>{ring_glyph(0, 'danger', 1, label='hold A')}</div>
      <div class="prow"><span class="ic">{svg("logout")}</span><span class="grow">session</span></div>
      <div style="margin-top: 8px;">{HINTS([("a","A","do it"),("b","B","back to game")])}</div>
    </div>
  </section>
</div>''', '''
# ShellMenu

What the shell button opens over a game that holds the pad. There is no gamepad mode while a game uses the pad, only this: a Window top left over the game, the shell holding the pad until B, and the game seeing nothing more.

- First line: the game, its play time and who holds the pad (`.sm .c1`).
- PadFocus rows (`.prow`), each with its pad icon, the action, and its chord at the end (`.chord`: the shell-button glyph `+` a button) when it has one.
- David's defaults, in order: screenshot, record the last 30 s, volume, mic, game mode, notifications, quit game, session. The user picks and orders them in Settings › gamepad › controls.
- Quit game and session always ask for a held A (HoldRing at the end of the row).
- Behind it, a game is drawn as a dithered stand-in (`.game`), never a real picture.

Contrast: as PadFocus; love 5.7:1 on surface. Tokens: `color-surface`, `color-pine`, `color-rose`, `color-love`, `color-gold`, `color-foam`.
''', width=900, pad='0')

# 11. Chord toast ------------------------------------------------------------------------------------------
card('ChordToast', GROUP, 300, f'''{COL(28, ' width: 460px; padding-top: 12px;')}
  <section class="window foam"><span class="section-header md c6">saved</span>
    <div class="content" style="display: flex; gap: 16px; align-items: center; padding: 16px 20px;"><span class="dith pine" style="width: 96px; height: 56px;"></span>
      <div><p class="md">screenshot</p><p class="sm c1 tl" style="gap: 6px; white-space: nowrap;">{glyph("btn-shell",1,"View and Menu")}+{glyph("btn-rb",1,"RB")}<span>&middot; ~/pictures/screenshots</span></p></div></div>
  </section>
  <section class="window"><span class="section-header md">volume</span>
    <div class="content" style="display: flex; gap: 16px; align-items: center; padding: 16px 20px;"><span class="md">vol</span><div class="pslider" style="flex: 1 1 auto;"><div class="fill" style="width: 69%;"></div></div><span class="md c6">69</span></div>
  </section>
</div>''', '''
# ChordToast

What a chord shows over a game: a 460px Window top right, 64px in from the edges, that says what happened and which chord did it. Chords (the shell button `+` a third button) run without opening the ShellMenu.

- A finished action is a Toast in foam (`.window.foam`, foam label): a picture of the result where there is one, the action at 24px and the chord glyphs with where it went.
- A level (volume, brightness) is a plain Window with a `.pslider`: thick 20px track, square thumb, the value in foam.
- They pixelate in and out like every Toast and stack top down. In gamepad mode on the desktop the same chords show the normal Toast or OSD instead.

Contrast: foam 9.7:1 on surface, text 12.5:1. Tokens: `color-foam`, `color-surface`, `color-text`, `ink-track`.
''', width=600)

# 12. Tester -----------------------------------------------------------------------------------------------
_t = _n20[_n20.index('tester = f'):_n20.index("pads_page = f")]
exec(_t)
card('PadTester', GROUP, 440, f'''{COL(8, ' width: 640px;')}
  <p class="c6" style="font-size: 16px;">tester &middot; pad 1</p>
  {tester}
  <p style="display: flex; justify-content: space-between; padding: 8px 0; border-top: 1px solid var(--ink-hairline); font-size: 16px;"><span>held by</span><span class="c6">nobody: gamepad mode would start</span></p>
  <div class="log" style="font-size: 12px;">{log}</div>
</div>''', '''
# PadTester

The live pad tester in Settings › gamepad: every button, trigger and stick of one pad, drawn as the pad is laid out. It is a keyboard-and-mouse page (settings has no pad layout), at the desktop's 16px.

- Buttons (`.tb`) are ControllerGlyphs at 2x; pressed, they get the PadFocus rose frame on overlay (`.tb.down`).
- Triggers (`.tbar`): a 16x48 bar filling from the bottom in rose, the value under it.
- Sticks (`.sbox2`): a 92px box, the dead zone as a dashed square (`.dz`), the stick a 10px rose square, its position under it.
- Face buttons sit in a diamond (`.abxy`). Under the grid: who holds the pad, and an event log (`.log`).

Markup: `.tester` is a five-column grid with areas lt, lb, rb, rt, ls, mid, face, dp, rs. Contrast: rose 9.0:1 on overlay; subtle outlines 5.5:1 on base. Tokens: `color-rose`, `color-overlay`, `color-subtle`, `color-base`, `ink-hairline`, `ink-muted`.
''', width=800)

# 13. Chord capture and the square menu editor ---------------------------------------------------------------
_c = _n20[_n20.index("CH = lambda"):_n20.index("controls_page = f")]
exec(_c)
card('ChordCapture', GROUP, 440, f'''<div style="display: grid; grid-template-columns: 560px 380px; gap: 40px; font-size: 16px;">
  <div>{brow}<div class="set"><span>quick save note <span class="c1">(new)</span></span>{capture}</div></div>
  <div><p class="c6" style="padding: 6px 0;">square menu</p><div class="msq">{sq}</div></div>
</div>''', '''
# ChordCapture

Settings › gamepad › controls: binding a chord and editing the square menu, at the desktop's 16px.

- A bound chord is a SettingRow with its `.chord` glyphs on the right.
- **Capture** (`.capture`): a rose frame on overlay that says "Press the buttons now.", the shell-button glyph held at 2x and a dashed rose `.slot` for the next button. Escape cancels; a chord already taken says by what.
- **Square menu editor** (`.msq`): the SquareMenu at 96x62 per cell (`.mcell`, 12px), the selected cell in the rose frame, the hub in the double pine frame. Enter picks from every panel and action.

Contrast: rose 9.0:1 on overlay; text 12.5:1 on surface. Tokens: `color-rose`, `color-overlay`, `color-pine`, `color-base`, `color-surface`, `ink-hairline`.
''', width=1100)

open(os.path.join(OUT, 'pad.ds.css'), 'w').write(css())
print('wrote', OUT)
