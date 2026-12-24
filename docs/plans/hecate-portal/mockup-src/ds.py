#!/usr/bin/env python3
# The "Apps" group of the haiiro design system (2026-12-12, after David approved the D0 boards),
# and two additions to its "Gamepad" group. Every preview is cut out of the built canvas boards,
# so a card can't drift from what was approved.
#
# usage: python3 ds.py <built canvas project dir> <out dir> [<ds-assets.json>]
#   -> <out>/project/components/<Comp>/{README.md,preview.html}
#      <out>/portal.ds.css      the block appended to the design system's components/bundle.css
#      <out>/check/<Comp>.html  the same card on the canvas's own stylesheets (for ds_check.js)
#      <out>/pictures.json      the canvas pictures the previews show (name -> canvas asset id)
# <ds-assets.json> maps those picture names to the design system's own asset ids; without it the
# previews keep the canvas's ids and only render locally.
#
# In the design system everything is scoped under .apps (the pad sizes under .pad .apps), and the
# classes its bundle.css already uses for other parts are renamed: see RENAME.
import sys, os, re, json
from bs4 import BeautifulSoup
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
SRC, OUT = sys.argv[1], sys.argv[2]
DSA = json.load(open(sys.argv[3])) if len(sys.argv) > 3 else {}
import kit, apps as _apps, ui as _ui, filetypes as _ft
import b_pad

# canvas class -> design-system class. The first ten are taken in bundle.css (CodeBlock,
# PromptField, TabBar, the ask line, Tooltip, key labels, dimmed text, captions, list headings,
# 32px text);
# the last three are N20's renames of the pad stylesheet.
RENAME = {'code': 'ed', 'fld': 'ifld', 'tabs': 'atabs', 'ask': 'qline', 'tip': 'stip', 'k': 'ky', 'dim': 'dm',
          'cap': 'pcap', 'hd': 'shd', 'big': 'mnum', 'tile': 'ptile', 'cells': 'pcells', 'pbar2': 'padbar'}
SAME = re.compile(r'^\.(seg|spin)\b|^\.set( > \.d)?$')      # already in bundle.css with the same rules

# The parser folds a run of blanks between two tags into one unless a tag around it is on its
# preserve_whitespace_tags list. Preformatted text on the boards (white-space: pre) is laid out with
# blanks, so every tag counts as being on it.
class _EveryTag(frozenset):
    def __contains__(self, name): return True
def soup(markup): return BeautifulSoup(markup, 'html.parser', preserve_whitespace_tags=_EveryTag())

def css():
    src = open(os.path.join(HERE, 'portal.css')).read()
    out = ['/* ---- Apps (the portal apps and panels, from the D0 boards, 2026-12-12). Everything is scoped under',
           '   .apps; pad sizes under .pad .apps or .apps.pad. .ed, .ifld, .atabs, .qline, .stip, .ky, .dm, .pcap,',
           '   .shd and .mnum are the canvas\'s .code, .fld, .tabs, .ask, .tip, .k, .dim, .cap, .hd and .big. ---- */',
           '.apps, .apps * { box-sizing: border-box; }',
           '.apps p { margin: 0; }']
    for i, piece in enumerate(re.split(r'(/\*.*?\*/)', src, flags=re.S)):
        if i % 2:
            if i > 1: out.append(piece)
            continue
        for m in re.finditer(r'([^{}]+)\{([^}]*)\}', piece):
            fixed = []
            for s in (x.strip() for x in m.group(1).split(',')):
                if SAME.match(s): continue
                for a, b in RENAME.items(): s = re.sub(r'\.' + a + r'(?![\w-])', '.' + b, s)
                if s.startswith('.pad '): fixed += ['.pad .apps ' + s[5:], '.apps.pad ' + s[5:]]
                else: fixed.append('.apps ' + s)
            if fixed: out.append(f'{", ".join(fixed)} {{{m.group(2)}}}')
    keep = [l for i, l in enumerate(out) if not (l.startswith('/*') and i > 2 and (i + 1 == len(out) or out[i + 1].startswith('/*')))]
    return '\n'.join(keep) + '\n'

# ---- cutting parts out of the boards ----------------------------------------------------------------
_doc = {}
def doc(board):
    if board not in _doc:
        s = open(os.path.join(SRC, board + '.dc.html')).read()
        _doc[board] = soup(s[s.index('<x-dc>') + 6:s.index('</x-dc>')])
    return _doc[board]
def el(board, sel, i=0, up=0):
    e = doc(board).select(sel)[i]
    for _ in range(up): e = e.parent
    return e
def cut(board, sel, i=0, up=0, style=None, add=None, drop=()):
    """outer HTML of the i-th match (or its up-th parent); style replaces its style, add appends to it"""
    e = soup(str(el(board, sel, i, up))).find()
    for d in drop:
        for x in e.select(d): x.decompose()
    if style is not None: e['style'] = style
    if add: e['style'] = (e.get('style', '').rstrip('; ') + '; ' + add).lstrip('; ')
    return str(e).replace('viewbox=', 'viewBox=')

def ren(html):
    def cls(m): return 'class="' + ' '.join(RENAME.get(c, c) for c in m.group(1).split()) + '"'
    html = re.sub(r'class="([^"]*)"', cls, html)
    return re.sub(r'/_blob/([0-9a-f]{32})', lambda m: '/_blob/' + DSA.get(NAME_OF.get(m.group(1), ''), m.group(1)), html)
NAME_OF = {v: k for k, v in kit.ASSETS.items()}
USED = {}

CARDS = []
def card(name, group, height, body, readme, width=None, pad=False, padding='24px'):
    for m in re.finditer(r'/_blob/([0-9a-f]{32})', body):
        if m.group(1) in NAME_OF: USED[NAME_OF[m.group(1)]] = m.group(1)
    w = f' width={width}' if width else ''
    wrap = 'pad apps' if pad else 'apps'
    html = (f'<!-- @dsCard group="{group}" height={height}{w} -->\n'
            '<!doctype html><html><head><meta charset="utf-8"></head><body>\n'
            f'<div class="{wrap}" style="padding:{padding};background:var(--color-base);color:var(--color-text)">\n{ren(body)}\n</div>\n</body></html>\n')
    d = os.path.join(OUT, 'project', 'components', name)
    os.makedirs(d, exist_ok=True)
    open(os.path.join(d, 'preview.html'), 'w').write(html)
    open(os.path.join(d, 'README.md'), 'w').write(readme.strip() + '\n')
    # the same body on the canvas's stylesheets, for the pixel comparison
    os.makedirs(os.path.join(OUT, 'check'), exist_ok=True)
    cv = (f'<!doctype html><html><head><meta charset="utf-8"><link rel="stylesheet" href="{SRC}/haiiro.css">'
          f'<link rel="stylesheet" href="{SRC}/ds/haiiro/components/bundle.css"><link rel="stylesheet" href="{SRC}/pad.css">'
          f'<link rel="stylesheet" href="{SRC}/portal.css"><style>body{{margin:0;background:#191724}}.scr{{background-image:none !important;height:auto !important}}</style></head><body>\n'
          f'<div class="scr{" pad" if pad else ""}"><div style="padding:{padding};background:var(--color-base);color:var(--color-text)">\n{body}\n</div></div>\n</body></html>\n')
    open(os.path.join(OUT, 'check', name + '.html'), 'w').write(cv)
    CARDS.append((name, group, height, width or 0, pad))

A = 'Apps'
COL = lambda gap=20, extra='': f'<div style="display: flex; flex-direction: column; gap: {gap}px;{extra}">'
ROW = lambda gap=24, extra='': f'<div style="display: flex; gap: {gap}px; align-items: flex-start;{extra}">'
LAB = lambda t: f'<p class="lab">{t}</p>'
def win(title, inner, w, h=None, body='', cls='app'):
    hs = f' height: {h}px;' if h else ''
    return f'<section class="window {cls}" style="width: {w}px;{hs}"><span class="section-header">{title}</span><div class="body" style="{body}">{inner}</div></section>'
def held(inner, w, h, extra=''):
    """a box for parts that are placed absolutely in their app (menus, sheets, the spot)"""
    return f'<div style="position: relative; width: {w}px; height: {h}px; {extra}">{inner}</div>'

# ---- contrast, for the READMEs ----------------------------------------------------------------------
PAL = {'base': '#191724', 'surface': '#1f1d2e', 'overlay': '#26233a', 'muted': '#6e6a86', 'subtle': '#908caa', 'text': '#e0def4',
       'love': '#eb6f92', 'gold': '#f6c177', 'rose': '#ebbcba', 'pine': '#31748f', 'foam': '#9ccfd8', 'iris': '#c4a7e7',
       'hl-med': '#403d52', 'hl-high': '#524f67'}
def _lum(h):
    c = [int(h[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    c = [x / 12.92 if x <= .03928 else ((x + .055) / 1.055) ** 2.4 for x in c]
    return .2126 * c[0] + .7152 * c[1] + .0722 * c[2]
def cr(a, b):
    x, y = sorted((_lum(PAL[a]), _lum(PAL[b])), reverse=True)
    return f'{(x + .05) / (y + .05):.1f}:1'

# 1. Icons ---------------------------------------------------------------------------------------------
cells = ''.join(f'<div style="display: flex; flex-direction: column; gap: 10px; align-items: flex-start; width: 150px;">'
                f'<span style="display: flex; gap: 14px; align-items: flex-end;">{kit.app(n, 48)}{kit.app(n, 24)}{kit.app(n, 16)}</span>'
                f'<span>{n}</span><span class="note">{role}</span></div>' for n, role, *_ in _apps.APPS)
card('AppIcons', A, 310, f'''{COL(16)}{LAB('the ten apps &middot; 48, 24 and the 16px drawing')}
  <div style="display: flex; flex-wrap: wrap; gap: 28px 20px; max-width: 880px;">{cells}</div></div>''', f'''
# AppIcons

The pixel icons of hecate's own apps: Satchel, Scribe, Scry, Ley, Memento, Lens, Orrery, Wisp, Reliquary and Crossroads.

Each is drawn twice by hand: on a 24px grid (shown at 24, 48, 72 or 96) and again on a 16px grid, one line of the VGA face, for rows, tabs and the bar. Never scale one drawing to the other size, and never show either at a size that is not a whole multiple.

Markup: inline `svg.px` with one path per ink, so the icon takes the palette. The outline is `color-text`; each app has one accent (satchel and wisp gold, scribe and orrery iris, scry and ley foam, memento love, lens and reliquary rose, crossroads pine), used as a solid and as a dithered shade kept off the outline.

- The launcher, the bar's window title and each app's own window notch use them. Other programs keep their own icons, shown in full colour in a hairline frame.
- Same drawing rules as PadIcons, but drawn from nothing: no pixelarticons outlines here.

Contrast: the outline is text ({cr('text', 'base')} on base). Accents are never the only carrier of meaning: every icon reads in one ink. Tokens: `color-text` and the six accent colours.
''', width=940)

ui_cells = ''.join(f'<span style="display: inline-flex; gap: 8px; align-items: center; width: 170px;">{kit.ic(n, 16)}<span class="sub">{n}</span></span>' for n in _ui.ORDER)
card('UiIcons', A, 264, f'''{COL(16)}{LAB('shared 16px icons')}
  <div style="display: flex; flex-wrap: wrap; gap: 10px 12px; max-width: 920px;">{ui_cells}</div>
  <p class="note">At 32px in gamepad mode: {' '.join(kit.ic(n, 32) for n in _ui.ORDER[:8])}</p></div>''', f'''
# UiIcons

The shared 16px icons the apps use in rows, menus and status lines: one line of the VGA face high, an outline in the text ink and at most one solid accent.

Markup: inline `svg.px`, 16px, or 32px inside `.pad`. They sit on the text baseline (`vertical-align: -3px`; middle in gamepad mode).

- An icon never stands alone: a word is always beside it, so it is decoration for the eye, not a control label. A row that fits no icon still works.
- Use them only where a list mixes kinds (files, drives, devices, capture sources). Settings rows, buttons and tabs stay words.
- The media ones (play, pause, stop, record) replace nothing in the shell's Transport, which keeps its 8x8 glyphs.

Contrast: outline {cr('text', 'surface')} on surface. Tokens: `color-text`, plus the accent each icon names.
''', width=980)

ft_groups = ''
for gname, tok, names in _ft.GROUPS:
    ft_groups += (f'<div style="display: flex; flex-direction: column; gap: 6px; min-width: 150px;">{LAB(gname)}' +
                  ''.join(f'<span style="display: inline-flex; gap: 8px; align-items: center;">{kit.ft(n, 16)}<span class="sub">{n}</span></span>' for n in names) + '</div>')
links = ''.join(f'<span style="display: inline-flex; gap: 8px; align-items: center;">{kit.ft(n, 32, "link")}</span>' for n in _ft.LINKED)
card('FileTypeIcons', A, 342, f'''{COL(18)}
  <div style="display: flex; flex-wrap: wrap; gap: 18px 28px; max-width: 960px;">{ft_groups}</div>
  <div style="display: flex; gap: 28px; align-items: center;">{LAB('a link is a badge on its target&rsquo;s icon, never a type')}<span style="display: flex; gap: 14px;">{links}{kit.ft('broken', 32)}</span></div></div>''', f'''
# FileTypeIcons

Satchel's file icons: 16px, one family colour per kind of file, so a column can be read by colour before the names are.

Families: folders, archives and disk images gold; text, documents and PDFs iris; code and config foam; pictures, video and audio rose; executables love; unknown muted; drives pine. Status marks (git, locked, trash, tag) are text ink.

- **A symlink is not a type.** It is a small arrow badge with a 1px clear halo, put bottom left on the icon of whatever it points at. A broken link is a dashed muted page with a snapped love arrow.
- The name's colour says the same thing the icon does (ColumnList), so a row still reads with icons switched off.
- The file chooser and Scry's strip use the same set.

Contrast on surface: gold {cr('gold', 'surface')}, iris {cr('iris', 'surface')}, foam {cr('foam', 'surface')}, rose {cr('rose', 'surface')}, love {cr('love', 'surface')}; muted and pine are {cr('muted', 'surface')} and {cr('pine', 'surface')}, used here for the unknown type and for drives, always with the name beside them. Tokens: the family colours above.
''', width=1010)

# 2. The app frame's lines -------------------------------------------------------------------------------
plines = ''.join(cut(b, '.pline') for b in ['SatchelBrowse', 'SatchelDrop', 'ScribeNormal', 'WispOverview', 'ScrySingle'])
card('PathCrumb', A, 236, win('satchel: ~/pictures/wallpapers', plines, 1100, body='gap: 8px;'), f'''
# PathCrumb

An app's header is one prompt line: `@ path »`, with the tabs at its right. There is no toolbar and no menu bar under it.

Markup: `div.pline > span.c2 (@) + span.path + span.c4 (») + nav.atabs`. In the path every part is a `span` (a click target), the separators are `i`, the last part is `.here`. Tabs are `span` with the tab's number in a `b`; the open one is `.on` (a pine band).

- The path is foam and the place you are in is text, as in every prompt line. A part or a tab under the pointer or being dropped on is `.hot` (overlay band, 1px rose outline).
- An app that has no path puts its name in gold after the arrow (`» wisp`), then quiet facts in subtle.
- Tabs show at most a short name. Their number is the key that opens them.

Contrast: foam {cr('foam', 'surface')} and text {cr('text', 'surface')} on surface; the tab on pine is {cr('text', 'pine')} (single words only, as everywhere in the shell); subtle tabs {cr('subtle', 'surface')}. Tokens: `color-foam`, `color-love`, `color-rose`, `color-pine`, `color-subtle`, `color-overlay`.
''', width=1150)

slines = ''.join(cut(b, '.sline', i) for b, i in [('SatchelBrowse', 0), ('SatchelRename', 0), ('ScribeInsert', 0), ('ScribeNix', 0), ('ScryVideo', 0), ('WispProcesses', 0)])
card('StatusLine', A, 258, win('satchel: ~/pictures/wallpapers', slines, 1340, body='gap: 4px;'), f'''
# StatusLine

An app's foot is one line: a mode block, what is under the cursor, and quiet facts pushed right.

Markup: `div.sline > span.mode + … + span.push`. Modes: plain `.mode` (pine) for normal, `.mode.vis` iris, `.mode.ins` gold, `.mode.ro` muted for read-only, `.mode.rec` love while something records. The word is three or four capitals (`NOR`, `INS`, `VIS`, `FIND`, `RO`, `PLAY`).

- One line, never two. When the app must ask something, the PromptQuestion takes this line's place.
- A running job shows here as a count and an 8px bar (LoadGraphs); the full list is TaskRows.
- Permissions, sizes and positions are plain text; nothing here is a button.

Contrast: text on pine {cr('text', 'pine')} and on muted {cr('text', 'muted')} (single words); surface on gold {cr('surface', 'gold')}, on iris {cr('surface', 'iris')}, on love {cr('surface', 'love')}. Tokens: `color-pine`, `color-iris`, `color-gold`, `color-muted`, `color-love`, `color-subtle`.
''', width=1390)

# 3. Satchel ----------------------------------------------------------------------------------------------
card('ColumnList', A, 430, win('satchel: ~/pictures/wallpapers', cut('SatchelBrowse', '.pline') + cut('SatchelBrowse', '.cols') + cut('SatchelBrowse', '.sline'), 1360, 380), f'''
# ColumnList

Miller columns: the parent folder, the folder you are in, and a preview of the row you are on. Satchel's whole window, and the file chooser's.

Markup: `div.cols > div.col × 3`, rows are `div.fr > span.mk (») + icon + span.nm + span.lm`. Row kinds colour the name: `.dir` foam, `.run` iris, `.dm` subtle (hidden and ignored files), plain text for the rest.

| class | mark | means |
| --- | --- | --- |
| `.cur` | overlay band, rose `»` | the row you are on |
| `.par` | overlay band | where you came from, in the parent column |
| `.sel` | gold edge | selected |
| `.yank` | foam edge | copied, waiting for a paste |
| `.cut` | love edge, name muted | cut |
| `.vis` | iris edge and tint | inside a visual range |
| `.hot` | 1px rose outline | under a drag |

- Rows are 24px, one line; long names end in an ellipsis and the linemode never shrinks (Linemodes).
- The mouse works on the same marks: a `.tick` box shows on the row under the pointer, a dashed iris `.band` is the rubber band.
- A filter or search match inside a name is `.hit` (gold band).

Contrast on surface: text {cr('text', 'surface')}, foam {cr('foam', 'surface')}, iris {cr('iris', 'surface')}, subtle {cr('subtle', 'surface')}; on the overlay band text is {cr('text', 'overlay')}. The cut row's muted name is {cr('muted', 'surface')}: it is on its way out, and the love edge carries the state. Tokens: `color-overlay`, `color-rose`, `color-gold`, `color-foam`, `color-love`, `color-iris`, `ink-hairline`.
''', width=1410)

boxes = ''.join(cut('SatchelLinemodes', '.box', i) for i in range(7))
card('Linemodes', A, 552, f'<div style="display: flex; flex-wrap: wrap; gap: 22px 16px; max-width: 1340px; padding-top: 8px;">{boxes}</div>', f'''
# Linemodes

What a ColumnList row shows after the name: one fact, right-aligned, in subtle. The modes are yazi's, one key each (`m s`, `m m`, `m p`, `m o`, `m b`).

Markup: `span.lm` at the end of a `.fr`. Modes: size (items for a folder), modified, permissions, owner, created, or none. The card also lists the row states of ColumnList and the row marks.

- Dates are short (`12 dec 21:34`; another year shows the year instead of the time). Permissions are the ten characters, the set bits in text and the dashes muted.
- Row marks sit between the name and the linemode, one character wide (`span.g`): git modified a gold `M`, untracked a foam `?`, ignored muted. A lock or a drive icon marks read-only files and mount points.
- A tag is a `.tagc` chip (rose hairline) after the name, whatever the mode.
- A link shows its target after an arrow in muted; when the name and the target don't both fit, the target gives way first.

Contrast: subtle {cr('subtle', 'surface')} on surface, {cr('subtle', 'overlay')} on the current row. Tokens: `color-subtle`, `color-muted`, `color-gold`, `color-foam`, `color-rose`.
''', width=1390)

card('WhichKey', A, 330, win('satchel: ~/pictures/wallpapers', held(cut('SatchelGoto', '.wk'), 1336, 250), 1360, body='padding: 0 10px 10px;'), f'''
# WhichKey

The sheet that says what can follow a prefix key: it rises from the foot of the columns the moment `g`, `z`, `,` or Space is pressed, and goes with the next key.

Markup: `div.wk > span > b (the key) + text + i (a quiet value)`, four columns; `span.h` is a section label across the sheet; `.on` marks the entry a held key is about to pick.

- Keys are gold, what they do is text, where they lead is subtle. The same sheet lists goto places, sort orders and linemodes.
- It covers the lower rows of the columns and nothing else: no veil, no frame of its own, an overlay ground with a 3px highlight seam on top.
- Every entry is clickable. Nothing in an app is reachable only from here.

Contrast on overlay: gold {cr('gold', 'overlay')}, text {cr('text', 'overlay')}, subtle {cr('subtle', 'overlay')}. Tokens: `color-overlay`, `color-highlight-med`, `color-gold`, `color-subtle`.
''', width=1410)

asks = cut('SatchelPrompt', '.ask', 0) + ''.join(cut('SatchelPrompt', '.ask', i, up=1, add='flex: none') for i in (1, 2, 3))
card('PromptQuestion', A, 548, f'''{COL(28)}{win('satchel: ~/pictures/wallpapers', cut('SatchelPrompt', '.ask', 0), 1300)}
  <div style="display: flex; gap: 20px; flex-wrap: wrap; padding-top: 8px;">{''.join(cut('SatchelPrompt', '.ask', i, up=1, add='flex: none') for i in (1, 2, 3))}</div>
  {win('scribe: keymap.toml', cut('ScribeFind', '.ask'), 1300)}</div>''', f'''
# PromptQuestion

An app asks in its prompt line, where the StatusLine was, never in a dialog of its own. Renames, new names, confirmations, conflicts, find and replace all happen here.

Markup: `div.qline > div.q (the question as a prompt line) + div.opts (the answers)`. `.qline.gold` when something would be overwritten or needs rights, `.qline.love` when it can't be undone. A typed value is `span.ifld` (`.on` rose while focused, `.bad` love when it can't be used) with the block caret `span.car`.

- Answers are ink buttons with their key shown; the safe one comes first and Esc always backs out.
- A conflict asks once per name and offers "apply to the rest". It shows both files' size and date so the answer needs no second look.
- The question names the thing: `delete 3 files?`, not `are you sure?`.

Contrast: the 3px top seam is highlight-med, gold or love on surface (gold {cr('gold', 'surface')}, love {cr('love', 'surface')}); field text {cr('text', 'base')} on base. Tokens: `color-highlight-med`, `color-gold`, `color-love`, `color-rose`, `color-base`, `ink-hairline`.
''', width=1350)

menus = (held(cut('SatchelMenu', '.menu', style='left: 0; top: 0; width: 330px;'), 350, 400) +
         held(cut('SatchelDrop', '.menu', style='left: 0; top: 0; min-width: 300px;'), 320, 140) +
         held(cut('WispProcesses', '.menu', style='left: 0; top: 0; min-width: 330px;'), 460, 200))
card('AppMenu', A, 450, ROW(32) + menus + '</div>', f'''
# AppMenu

The menu inside an app: right click, a drop, or the menu key. Each entry shows the key that does the same thing.

Markup: `div.menu > div.mi > icon + span.grow + span.kbd`, `div.hr` between groups; `.mi.on` is the entry under the cursor (highlight band, rose `»`).

- Overlay ground, 1px highlight frame, a hard 8px shadow of base: it is the one raised thing in an app besides the sheets.
- A drop menu lists only move, copy, link and cancel, at the pointer.
- Destructive entries come last, after a rule, with their word in love.
- Entries are the app's own; nothing from other programs is added to it.

Contrast on overlay: text {cr('text', 'overlay')}, subtle keys {cr('subtle', 'overlay')}, love {cr('love', 'overlay')}; on the highlight band text is {cr('text', 'hl-med')}. Tokens: `color-overlay`, `color-highlight-high`, `color-highlight-med`, `color-rose`, `color-love`.
''', width=1250)

card('TaskRows', A, 460, held(cut('SatchelTasks', '.sheet', style='left: 0; top: 0; width: 860px;'), 880, 410), f'''
# TaskRows

Long jobs (copies, moves, extractions, a trash being emptied) as rows with an 8px progress bar, in a sheet over the columns.

Markup: `div.sheet > div.shd + div.task × n`, a task is `icon + name + state` with a `.d` detail line and a `div.progress_track > div.progress_fill` under it. `.task.cur` is the row you are on. Fill inks: text while running, `.gold` waiting on a question, `.love` failed, `.foam` done.

- The detail line says what, from where to where, how fast and how long is left, in that order.
- A job that needs root shows the gold `.root` tag.
- Finished jobs stay in the list until it is closed; a failed one keeps its error as the detail line.
- The StatusLine shows the count and one bar while the sheet is closed.

Contrast on surface: text {cr('text', 'surface')}, subtle detail {cr('subtle', 'surface')}; bars are solid against the track at {cr('text', 'surface')} (text), {cr('gold', 'surface')} (gold), {cr('love', 'surface')} (love), {cr('foam', 'surface')} (foam). Tokens: `color-surface`, `color-highlight-high`, `ink-track`, `color-gold`, `color-love`, `color-foam`.
''', width=930)

card('Spot', A, 620, held(cut('SatchelSpot', '.spot'), 520, 570, 'border: 1px solid var(--ink-hairline);'), f'''
# Spot

Everything known about one file, as a key and value list in the preview column (yazi's spot).

Markup: `div.spot > dl.kvs > dt + dd`, with `.h` rows as section labels (`file`, `image`, `git`, `tags`). Keys are muted, values text; a value too long for its line ends in an ellipsis and is copied whole.

- Sections appear only when they have something to say: image size for pictures, duration and codec for media, the target for links.
- Tags are `.tagc` chips. Paths are foam, as everywhere.
- Each value can be copied with one key; the line under the cursor is an overlay band.

Contrast on surface: values {cr('text', 'surface')}; the muted keys are {cr('muted', 'surface')}, the system's label colour, and are never the only place a fact is named. Tokens: `color-muted`, `ink-muted`, `ink-hairline`, `color-rose`.
''', width=570)

# 4. Scribe -------------------------------------------------------------------------------------------------
ed = (cut('ScribeNix', '.info', 0) + f'<div style="height: 200px; overflow: hidden; border-top: 1px solid var(--ink-hairline);">{cut("ScribeFind", ".code")}</div>' +
      cut('ScribeInsert', '.info', 0) + cut('ScribeNix', '.info', 1))
card('EditorView', A, 380, win('scribe: keymap.toml', ed, 1300), f'''
# EditorView

Text as Scribe shows it, and as every preview of a text file shows it: line numbers, the line you are on, and marks for what was found or is wrong.

Markup: `div.ed > div (a line) > span.n (its number) + the text`. `.cl` is the current line (overlay band, its number in text), `.err` a line a check complains about (love tint), `.add` a changed line (foam tint). Inside a line: `.match` a find result, `.match.at` the one you are on (gold), `.bk` the matching bracket (foam outline), `.ws` trailing whitespace.

Syntax inks: `.k-c` comments muted, `.k-s` strings gold, `.k-k` keywords foam, `.k-n` numbers iris, `.k-f` functions iris, `.k-h` headings and keys rose, `.k-w` warnings love, `.k-p` punctuation subtle.

- 16px on a 20px line, no wrapping in the editor; the preview form is the same part, read-only, without the cursor.
- Above or below the text an `.info` bar speaks for the file: gold when it is read-only or managed by something else, love for a failed check, foam and iris for notes. Its buttons are pushed right.
- This is the app's editor. CodeBlock stays what it was: a few commands or a diff inside a window.

Contrast on surface: text {cr('text', 'surface')}, gold {cr('gold', 'surface')}, foam {cr('foam', 'surface')}, iris {cr('iris', 'surface')}, rose {cr('rose', 'surface')}, subtle {cr('subtle', 'surface')}. Comments and line numbers are muted, {cr('muted', 'surface')}: the boards keep code comments quieter than CodeBlock does, so prefer subtle wherever a comment must be read. Tokens: the ink colours, `color-overlay`, `color-highlight-high`.
''', width=1350)

# 5. Orrery --------------------------------------------------------------------------------------------------
card('MonitorCanvas', A, 540, COL(20, ' width: 1000px;') + cut('Orrery', '.lay') + cut('OrreryApply', '.lay') + '</div>', f'''
# MonitorCanvas

The screens, drawn to scale on a grid, in Settings › displays. The one being edited wears the rose frame; its settings are the rows under the canvas.

Markup: `div.lay > div.mon`, each with its number (`.mnum`), name and mode. `.mon.on` is the screen being edited (3px rose, overlay), `.mon.offx` a screen that is switched off (dashed, muted), `.mon.mir` one that mirrors another (iris frame, hatched). `span.snap` is the gold line that shows while an edge snaps.

- Screens are placed by dragging or with the arrow keys; they snap to each other's edges and can't overlap. Dropping one onto another mirrors it.
- The canvas shows the arrangement only. Mode, scale, rotation and VRR are SettingRows.
- Every apply asks to be kept and goes back by itself after 15 seconds.

Contrast: names are text on surface ({cr('text', 'surface')}) or overlay ({cr('text', 'overlay')}); the rose frame is {cr('rose', 'base')} against the canvas, the subtle frames {cr('subtle', 'base')}. A switched-off screen's muted label is {cr('muted', 'base')} and says `off` in words. Tokens: `color-rose`, `color-iris`, `color-gold`, `color-subtle`, `ink-track`.
''', width=1050)

# 6. Wisp ----------------------------------------------------------------------------------------------------
g = doc('WispOverview').select('.box')
card('LoadGraphs', A, 440, f'''{COL(22, ' width: 1300px; padding-top: 10px;')}{cut('WispOverview', '.box', 0)}
  <div style="display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 16px;">{cut('WispOverview', '.box', 1)}{cut('WispOverview', '.box', 2)}{cut('WispOverview', '.box', 3)}</div></div>''', f'''
# LoadGraphs

Load over time and load right now, for Wisp: graphs built from square cells and 8px bars, in hairline boxes labelled like a command.

Markup: a `div.box` with its label `span.bt` on the top edge and a quiet readout `span.br` at the right. Inside: `svg.gph`, a history graph of 4px cells (the newest at the right, the top cell of each column solid, the rest at 35%); `span.bar8 > i`, an 8px bar for one value; `div.cores`, two columns of name, bar and number.

- One ink per graph: foam for CPU, iris for memory, gold for the GPU, rose for the network. A bar turns `.gold` from 70% and `.love` from 90%, and the number beside it always says the value.
- No smooth lines and no gradients: a graph is cells, as PixelCells and the free widgets are.
- The same bar is the StatusLine's job bar and the drive's fill in the devices list.

Contrast: bars and top cells are solid on surface (text {cr('text', 'surface')}, foam {cr('foam', 'surface')}, iris {cr('iris', 'surface')}, gold {cr('gold', 'surface')}, love {cr('love', 'surface')}); labels subtle {cr('subtle', 'surface')}. Tokens: `ink-hairline`, `ink-track`, and the four graph inks.
''', width=1350)

card('ProcessTable', A, 462, win('wisp: processes', cut('WispProcesses', '.pline') + cut('WispProcesses', '.cols', drop=['.menu'], add='height: 330px; flex: none') + cut('WispProcesses', '.sline'), 1360), f'''
# ProcessTable

A sortable table whose rows are bands, with a tree form: Wisp's processes, and the same rows for Ley's networks and Bluetooth devices.

Markup: `div.tr` rows on one grid (`--cols` on the table sets the template), cells are `span`, numbers `.r` right-aligned. `.tr.h` is the head (12px capitals, the sorted column `.by` in text with its arrow); `.tr.cur` the row you are on; `.tr.dm` a quiet row (kernel threads, sleeping). In tree form the name cell is indented and led by box-drawing branches.

- One line per row, 22px. A name that doesn't fit ends in an ellipsis; numbers never do.
- Sorting is a key or a click on a head. The current row keeps its place on screen when the order changes.
- What can be done to a row (signals, priority) is an AppMenu and asks in the PromptQuestion; ending something that isn't yours goes through the gold polkit dialog.
- The details of the current row are a Spot beside the table.

Contrast on surface: text {cr('text', 'surface')}, quiet rows subtle {cr('subtle', 'surface')}; a number that crossed its limit is gold or love and still a number. Tokens: `color-overlay`, `ink-muted`, `ink-hairline`, `color-subtle`.
''', width=1410)

# 7. Scry -----------------------------------------------------------------------------------------------------
stage = f'<div style="height: 300px; display: flex;">{cut("ScrySingle", ".stage")}</div>'
grid = cut('ScryGallery', '.grid', add='flex: none', drop=['.th:nth-child(n+13)'])
card('ViewerStage', A, 840, COL(24) + win('scry: tarn.png', cut('ScrySingle', '.pline') + stage + cut('ScrySingle', '.strip') + cut('ScrySingle', '.sline'), 1100) +
     win('scry: ~/pictures/wallpapers', grid, 1100) + '</div>', f'''
# ViewerStage

Scry's picture: a near-black stage, the strip of its neighbours under it, and the same pictures as a grid.

Markup: `div.stage > img` (`.stage.chk` puts a 16px checker behind a picture with transparency); `div.strip > div.th` and `div.grid > div.th`, a thumbnail with its name `.nm` under it in the grid. `.th.on` is the current one (2px rose frame, overlay), `.th.sel` carries an 8px gold corner.

- The stage is the one ground darker than base (`#0d0c14`), so pictures are judged against black, not against the theme. Nothing is drawn over the picture.
- Pictures are shown whole by default and at whole-pixel zoom steps above 100%, nearest-neighbour, so pixel art stays sharp.
- Content pictures are never dithered (the Imagery rule's exception).
- Facts about the picture are a Spot at the right, switched with one key.

Contrast: the rose frame is {cr('rose', 'surface')} on surface; names under thumbnails are subtle, {cr('subtle', 'surface')}. Tokens: `color-rose`, `color-gold`, `color-overlay`, `color-highlight-low`.
''', width=1150)

card('MediaControls', A, 352, COL(26) + win('scry: night-drive.mkv', cut('ScryVideo', '.seek', up=1) + cut('ScryVideo', '.sline'), 1100, body='padding-top: 96px;') +
     win('scry: rain on pines.flac', cut('ScryAudio', '.seek', up=1), 1100) + '</div>', f'''
# MediaControls

Scry's seek bar and the line under it, for video and audio.

Markup: `div.seek > span.buf + span.fill + span.thumb`, with `span.ch` chapter cuts and `span.ab` the gold a to b loop above the bar; `div.stip` is the time and frame shown while the pointer is on the bar. The line under it is text: position and length, then words and values for volume, speed, subtitles and audio track.

- The bar is 10px with a 1px text frame, like Progress; what is buffered is highlight-high, what is played is text.
- Transport is keys and the shell's own Transport glyphs. There are no round buttons and nothing fades out: the controls leave by pixelating after three seconds without input, and stay while paused.
- Audio shows its cover instead of a stage, undithered, in a hairline frame.

Contrast: played against the track {cr('text', 'surface')}; the gold loop {cr('gold', 'surface')}; values foam {cr('foam', 'surface')}. Tokens: `color-text`, `color-highlight-high`, `color-gold`, `ink-track`, `color-overlay`.
''', width=1150)

# 8. Capture, signal ---------------------------------------------------------------------------------------------
bars = ''.join(cut('CaptureMarks', '.hbar', i, up=1) for i in range(6))
card('CaptureMarks', A, 488, COL(18, ' width: 1400px;') + bars + '</div>', f'''
# CaptureMarks

Whatever looks at the screen shows in the Bar, always in the same place, right of the clock: a square love dot and a few words.

Markup: `span.dot` (8px square; 16px in gamepad mode) before the words, inside the Bar's centre group. `.dot` love: something is capturing the screen. `.dot.gold`: something controls this PC (remote desktop, input capture). `.dot.foam`: the replay buffer is armed and nothing leaves the machine. `.dot.off`: paused.

- The words say who and what: `rec 02:14`, `discord · screen 1`, `replay 30 s`. Two captures show a count and open Lens.
- The mark can't be hidden by the program that captures, and it shows on every screen.
- In pictures of screens and windows that are live (the share picker, Lens), a small love `live` tag sits on the picture's corner (`.live`).
- Under a lock nothing behind it is captured; the mark stays.

Contrast: love on surface {cr('love', 'surface')}, gold {cr('gold', 'surface')}, foam {cr('foam', 'surface')}. The dot is never the only signal: the words stand beside it. Tokens: `color-love`, `color-gold`, `color-foam`, `color-muted`.
''', width=1450)

wifi = doc('LeyWifi')
qr = [t for t in wifi.select('svg') if 'px' not in (t.get('class') or [])]
qr_html = str(qr[0].parent).replace('viewbox=', 'viewBox=') if qr else ''
card('SignalSteps', A, 312, ROW(28) + f'<div style="width: 900px; padding-top: 8px;">{cut("LeyWifi", ".box")}</div>' +
     f'<section class="window" style="width: 310px;"><span class="section-header">share: home-5g</span>{qr_html}</section></div>', f'''
# SignalSteps

Signal strength as four pixel steps, and a network as a QR tile: the two small drawings of Ley's pages.

Markup: `span.sig > i × 4`, the steps that are reached `.f` (foam), the rest highlight-high; 12px high, 24px in gamepad mode. The QR tile is an `svg` of square cells, text on base, with a quiet zone of four cells, at a whole number of pixels per cell.

- Steps, not bars that fade: a network has 0 to 4. The number beside it (`72`) is there when room allows.
- A saved network that is out of range shows no steps and a subtle name.
- The QR tile only appears on request, in a window that names what it shares, and never for a password that was not shown on purpose.

Contrast: foam steps {cr('foam', 'surface')} on surface against {cr('hl-high', 'surface')} for the empty ones, so strength reads by count and height, not by colour. QR cells {cr('text', 'base')}. Tokens: `color-foam`, `color-highlight-high`, `color-text`, `color-base`.
''', width=1290)

# 9. Gamepad ------------------------------------------------------------------------------------------------------
kbs = (b_pad.kb('abc') + '<div style="height: 28px;"></div>' + b_pad.kb('#+=', (1, 2), (0, 3), False, True, (0, 0), (.4, -.8)))
card('StickKeyboard', 'Gamepad', 712, kbs, f'''
# StickKeyboard

The on-screen keyboard of gamepad mode: a QWERTY keyboard cut in two, one half per stick. A stick points straight at a key; there is no cursor to walk.

Markup: `div.kb > div.half.l + div.mid + div.half.r`, keys are `span.ky` (the digits row `.ky.n`), the key a stick points at is `.ky.on` (iris on the left half, foam on the right), a key being typed flashes `.ky.hit`. `.mid` holds the layer chips (`.ly`, the current one on gold) and the button hints. `span.stk` shows where a stick is.

- **At rest both sticks are on the home row**, `d` and `k`. Full deflection reaches the corners; a 0.12 dead zone keeps a resting stick still.
- LT or LB types the left key; RT, RB or A the right one. B is backspace, X space, Y the next layer (`abc`, `ABC` for one letter, `#+=`). Menu enters and closes, View closes, the d-pad moves the caret. A held trigger types once.
- The digits are the bottom row of every layer. QWERTY only.
- It opens when a text field takes the focus in gamepad mode and closes when the field loses it. It is the only on-screen keyboard; with a real keyboard in reach it never shows.
- Buttons follow each controller's own map (ControllerGlyphs).

Contrast: keys are text on base, {cr('text', 'base')}; the lit keys iris {cr('iris', 'overlay')} and foam {cr('foam', 'overlay')} on overlay, and they differ by side and by their double frame, not by colour alone; a typed key is surface on foam, {cr('surface', 'foam')}. Tokens: `color-iris`, `color-foam`, `color-gold`, `color-overlay`, `ink-hairline`.
''', width=1920, pad=True, padding='24px 0')

pad_app = cut('SatchelPad', '.window.app', style='width: 1800px; height: 520px;')
card('PadAppRows', 'Gamepad', 570, pad_app, f'''
# PadAppRows

An app's rows at couch size: the ColumnList, the ProcessTable, the Spot's list, fields and bars inside `.pad`.

Markup: the same parts as on the desktop, inside `.pad .apps`. A file row `.fr` is 56px with 32px text and a 24px linemode; a table row `.tr` 48px with 24px text; `.kvs` 24px; `.ifld` 64px high; `.bar8` 16px; the mode block 24px; the capture dot 16px.

- Two columns, not three: the list and its preview. The parent column is one press of B away.
- The row you are on wears PadFocus's 3px rose frame, here as on every pad list. Selection keeps its gold edge.
- What the keyboard does with prefix keys the pad does from the X menu (an AppMenu at pad size); hints at the foot are PadHints.
- Icons are the 16px drawings at 2x.

Contrast: as on the desktop; the rose frame is {cr('rose', 'surface')} on surface. Tokens: `color-rose`, `color-overlay`, `color-gold`.
''', width=1920, pad=True, padding='24px 60px')

open(os.path.join(OUT, 'portal.ds.css'), 'w').write(css())
json.dump(USED, open(os.path.join(OUT, 'pictures.json'), 'w'), indent=1)
json.dump(CARDS, open(os.path.join(OUT, 'cards.json'), 'w'))
print(len(CARDS), 'cards;', len(USED), 'pictures:', ' '.join(sorted(USED)))
