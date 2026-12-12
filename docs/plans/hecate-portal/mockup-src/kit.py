# Helpers for the "Portal and services" boards (D0). Every board is a static .dc.html page for the
# haiiro shell mockups canvas, written by page() and listed in BOARDS for build.py.
import os, sys, re, json, html
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from draw import resolve
from apps import APPS
import ui as _ui, filetypes as _ft
from controller import glyph as _glyph

OUT = None            # set by build.py
BOARDS = []           # (file, title, w, h)
ASSETS = json.load(open(os.path.join(HERE, 'assets.json')))
E = html.escape

# ---- pictures (art.py, uploaded to the canvas) --------------------------------------------------
def img(name, w, h, style='', alt=''):
    return f'<img src="/_blob/{ASSETS[name]}" width="{w}" height="{h}" alt="{alt}" style="width: {w}px; height: {h}px; {style}">'

# ---- icons: the portal icon set, inline so they take the palette --------------------------------
_KEY = {'#': 'text', 'w': 'text', 'm': 'muted', 'p': 'pine', 'g': 'gold', 'f': 'foam', 'i': 'iris', 'l': 'love', 'r': 'rose'}
def _path(pts):
    rows = {}
    for x, y in pts: rows.setdefault(y, []).append(x)
    d = []
    for y in sorted(rows):
        xs = sorted(rows[y]); i = 0
        while i < len(xs):
            s = xs[i]
            while i + 1 < len(xs) and xs[i + 1] == xs[i] + 1: i += 1
            d.append(f'M{s} {y}h{xs[i] - s + 1}v1h-{xs[i] - s + 1}z'); i += 1
    return ''.join(d)
def _svg(rows, accent, px, mono=None):
    n = len(rows); lay = {}
    for (x, y), ch in sorted(resolve(rows).items(), key=lambda t: (t[0][1], t[0][0])):
        lay.setdefault(mono or (accent if ch in 'ad' else _KEY[ch]), []).append((x, y))
    body = ''.join(f'<path style="fill: var(--color-{t})" d="{_path(p)}"></path>' for t, p in lay.items())
    return f'<svg class="px" viewBox="0 0 {n} {n}" width="{px}" height="{px}" shape-rendering="crispEdges" aria-hidden="true">{body}</svg>'
_APP = {name: (acc, f24, f16) for name, role, acc, f24, f16, what in APPS}
APP_ROLE = {name: role for name, role, acc, f24, f16, what in APPS}
def app(name, px=16):
    acc, f24, f16 = _APP[name]
    return _svg((f16 if px % 24 else f24)().rows(), acc, px)
def ic(name, px=16, mono=None):
    tok, rows = _ui.get(name)
    return _svg(rows, tok or 'text', px, mono)
def ft(name, px=16, link=None):
    if name == 'broken':
        return _svg(_ft.compose(_ft.BROKEN_BASE, 'broken'), 'muted', px)
    tok, rows = _ft.get(name)
    if link: rows = _ft.compose(rows, link)
    return _svg(rows, tok or 'text', px)
def pg(name, scale=1, label=None):
    """controller glyph (native-shell's): btn-a/b/x/y, btn-lb/rb/lt/rt, btn-menu, btn-view, dpad, stick-l, stick-r"""
    return _glyph(name, scale, label)
def hints(items, cls=''):
    """pad hint strip: [(glyph or [glyphs], text)]"""
    out = ''
    for g, t in items:
        gs = ''.join(pg(x) for x in ([g] if isinstance(g, str) else g))
        out += f'<span><span class="tl" style="gap: 4px;">{gs}</span>{t}</span>'
    return f'<div class="hints {cls}">{out}</div>'

# ---- small parts ---------------------------------------------------------------------------------
def kbd(k): return f'<span class="kbd">{k}</span>'
def keys(items, right=''):
    """a window's foot: [(key, what)]"""
    r = f'<span style="margin-left: auto;">{right}</span>' if right else ''
    return '<div class="foot">' + ''.join(f'<span>{kbd(k)} {t}</span>' for k, t in items) + r + '</div>'
CARET = '<span class="car"></span>'
def prompt(path, cmd='', arg='', caret=False, user=None):
    u = f'<span class="c6">{user}</span>' if user else ''
    p = f'<span class="c6">{path}</span> ' if path else ''
    c = f' <span class="c3">{cmd}</span>' if cmd else ''
    a = f' <span>{arg}</span>' if arg else ''
    return f'<p><span class="c2">@</span>{u} {p}<span class="c4">&raquo;</span>{c}{a}{" " + CARET if caret else ""}</p>'
def btn(text, ink='c1', key=None):
    k = f' <span style="opacity: .7;">{key}</span>' if key else ''
    return f'<button class="ink {ink}" type="button">{text}{k}</button>'
def chip(text, on=False): return f'<span class="chip{" on" if on else ""}">{text}</span>'
def seg(items, on=0):
    return '<span class="seg">' + ''.join(f'<span{" class=\"on\"" if i == on else ""}>{t}</span>' for i, t in enumerate(items)) + '</span>'
def spin(v): return f'<span class="spin"><b>&lsaquo;</b>{v}<b>&rsaquo;</b></span>'
def setrow(name, ctl, desc='', off=False):
    d = f'<span class="d">{desc}</span>' if desc else ''
    return f'<div class="set{" off" if off else ""}"><span>{name}</span>{ctl}{d}</div>'
def sig(n): return '<span class="sig" aria-label="signal">' + ''.join(f'<i{" class=\"f\"" if i < n else ""}></i>' for i in range(4)) + '</span>'
def bar8(pct, ink='', w=None):
    st = f' style="width: {w}px;"' if w else ''
    return f'<span class="bar8 {ink}"{st}><i style="width: {pct}%;"></i></span>'
def progress(pct, ink=''):
    return f'<div class="progress_track"><div class="progress_fill {ink}" style="width: {pct}%;"></div></div>'
def win(title, body, style='', cls='', foot=''):
    return f'<section class="window {cls}" style="{style}"><span class="section-header">{title}</span>{body}{foot}</section>'
def note(text, style):
    return f'<p class="c4" style="position: absolute; {style}">{text}</p>'
def graph(vals, w, h, ink='foam', cell=4, top=True):
    """a history graph out of square cells: vals 0..1, newest right"""
    cols = w // cell; rows = h // cell
    vals = ([0] * cols + list(vals))[-cols:]
    lo = ''; hi = ''
    for i, v in enumerate(vals):
        n = max(0, min(rows, round(v * rows)))
        if n:
            lo += f'M{i * cell} {h - n * cell}h{cell - 1}v{n * cell}h-{cell - 1}z'
            hi += f'M{i * cell} {h - n * cell}h{cell - 1}v{cell - 1}h-{cell - 1}z'
    t = f'<path style="fill: var(--color-{ink})" d="{hi}"></path>' if top else ''
    return (f'<svg class="gph" viewBox="0 0 {w} {h}" width="{w}" height="{h}" shape-rendering="crispEdges" aria-hidden="true">'
            f'<path style="fill: var(--color-{ink}); opacity: .35" d="{lo}"></path>{t}</svg>')
def wave(seed, n, base=.35, amp=.3, spike=0):
    import math, random
    r = random.Random(seed); out = []; v = base
    for i in range(n):
        v += (r.random() - .5) * amp * .5 + (base - v) * .15
        s = spike if spike and r.random() < .06 else 0
        out.append(max(.03, min(1, v + s + math.sin(i / 5 + seed) * amp * .25)))
    return out

# ---- the bar (the desktop's, 40px) ---------------------------------------------------------------
def bar(title='kitty: ~/src/hecate', right='', music='&#9834; rain on pines', ws=2):
    wss = ''.join(f'<span{" class=\"on\"" if i == ws else (" class=\"empty\"" if i == 5 else "")}>{i}</span>' for i in range(1, 6))
    m = f'<span class="c7" style="overflow: hidden; text-overflow: ellipsis; max-width: 260px;">{music}</span>' if music else ''
    return f'''<header class="hbar" style="width: 100%; position: relative; z-index: 2;">
  <div class="grp" style="flex: 1 1 0; min-width: 0;"><span class="c5" aria-label="hecate">&#9788;</span>
    <nav class="ws" aria-label="Workspaces">{wss}</nav><span class="c1">&raquo;</span>
    <span style="color: var(--color-subtle); overflow: hidden; text-overflow: ellipsis;">{title}</span></div>
  <div class="grp" style="justify-content: center;"><span>21:34</span><span class="c1">sat 12 dec</span></div>
  <div class="grp" style="flex: 1 1 0; min-width: 0; justify-content: flex-end;">{right}{m}
    <span>us</span><span>vol <span class="c6">64</span></span><span>wlan <span class="c6">72</span></span><span class="ink c2" style="padding: 0 1ch;">3</span></div>
</header>'''

# ---- the pad bar (64px), after native-shell's PadBar board ---------------------------------------
def pbar(icon, name, right=''):
    cells = '<i class="f"></i><i class="f"></i><i class="f"></i><i></i>'
    return f'''<header class="pbar2" style="position: relative; z-index: 2;">
    <div class="side"><span class="c5" aria-label="hecate">&#9788;</span><span class="crumb">{icon}<span>{name}</span></span></div>
    <div class="mid"><span class="clock">21:34</span><span class="sm c1">sat 12 dec</span></div>
    <div class="side right">{right}
      <span class="st">{ic("wifi", 32, "text")}</span>
      <span class="st"><span class="pnum">1</span><span class="cells">{cells}</span></span>
      <span class="tl">{pg("btn-shell", 1, "View and Menu")}<span>hold</span></span>
    </div>
  </header>'''

# ---- code: a tiny highlighter in the editor's haiiro theme ---------------------------------------
_RULES = {
    'toml': [(r'#.*', 'c'), (r'^\s*\[\[?[^\]]*\]\]?', 'h'), (r'"[^"]*"|\'[^\']*\'', 's'), (r'\b(true|false)\b', 'n'),
             (r'\b\d[\d_.]*\b', 'n'), (r'^[\w.-]+(?=\s*=)', 'k'), (r'(?<=[{,] )[\w.-]+(?=\s*=)', 'k'), (r'[=\[\]{},]', 'p')],
    'nix': [(r'#.*', 'c'), (r'"[^"]*"', 's'), (r"''.*", 's'), (r'\b(let|in|with|inherit|if|then|else|rec|import)\b', 'w'),
            (r'\b(true|false|null)\b', 'n'), (r'\b\d+\b', 'n'), (r'\b(lib|pkgs|config)\b', 'f'),
            (r'[\w.\-"]+(?=\s*=)', 'k'), (r'[=;{}\[\]():,]', 'p')],
    'sh': [(r'#.*', 'c'), (r'"[^"]*"|\'[^\']*\'', 's'), (r'\$\{?[\w@]+\}?', 'n'), (r'\b(if|then|else|fi|for|do|done|in|set|exit|case|esac)\b', 'w'),
           (r'^\s*[\w.-]+(?=\s)', 'k'), (r'[|&;<>()\[\]]', 'p')],
    'md': [(r'^#+ .*', 'h'), (r'`[^`]*`', 's'), (r'^\s*[-*] ', 'p'), (r'\[[^\]]*\]\([^)]*\)', 'k'), (r'\*\*[^*]*\*\*', 'n')],
    'ini': [(r'[#;].*', 'c'), (r'^\[[^\]]*\]', 'h'), (r'^[\w.-]+(?=\s*=)', 'k'), (r'=', 'p'), (r'\b\d[\d.]*\b', 'n')],
    'txt': [],
}
def hl(lang, line, find=None):
    rules = [(re.compile(rx), c) for rx, c in _RULES[lang]]
    out = ''; i = 0
    while i < len(line):
        best = None
        for rx, c in rules:
            m = rx.match(line, i) if not rx.pattern.startswith('^') else (rx.match(line) if i == 0 else None)
            if m and m.end() > i: best = (m, c); break
        if best:
            m, c = best; out += f'<span class="k-{c}">{E(m.group(0))}</span>'; i = m.end()
        else:
            j = i + 1
            while j < len(line) and not any((rx.match(line, j) if not rx.pattern.startswith('^') else None) for rx, c in rules): j += 1
            out += E(line[i:j]); i = j
    if find:
        for word, cls in find:
            out = out.replace(E(word), f'<span class="match {cls}">{E(word)}</span>')
    return out
def code(lang, src, start=1, cur=None, err=(), add=(), find=None, nums=True, post=None):
    """the editor widget: src as lines; cur = current line number; post = {line: html appended}"""
    out = ''
    for k, line in enumerate(src.strip('\n').split('\n')):
        n = start + k
        cls = ' class="cl"' if n == cur else (' class="err"' if n in err else (' class="add"' if n in add else ''))
        num = f'<span class="n">{n}</span>' if nums else ''
        out += f'<div{cls}>{num}<span>{hl(lang, line, find)}{(post or {}).get(n, "")}</span></div>'
    return f'<div class="code">{out}</div>'

# ---- pages ---------------------------------------------------------------------------------------
JACQUARD = '<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Jacquard+24&amp;display=swap">'
def page(name, title, body, w=1440, h=900, display=False, pad=False):
    assert '{{' not in body, name
    title = html.unescape(title)
    cls = 'scr pad' if pad else 'scr'
    head = JACQUARD if display else ''
    doc = f'''<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>{E(title)}</title>
<script src="./support.js"></script>
<link rel="stylesheet" href="haiiro.css">
<link rel="stylesheet" href="ds/haiiro/components/bundle.css">
<link rel="stylesheet" href="pad.css">
<link rel="stylesheet" href="portal.css">
</head>
<body>
<x-dc>
<helmet>{head}
<style>
body{{margin:0;background:#191724}}
</style>
</helmet>
<div class="{cls}" style="width: {w}px; height: {h}px;">
{body}
</div>
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{{"$preview":{{"width":{w},"height":{h}}}}}'>
class Component extends DCLogic {{
renderVals() {{ return {{}}; }}
}}
</script>
</body>
</html>
'''
    open(os.path.join(OUT, name + '.dc.html'), 'w').write(doc)
    BOARDS.append((name + '.dc.html', title, w, h))

def settings(title_cmd, rail_on, page_title, page_body, foot='', sub=None, pad_note=''):
    """the settings app's frame (after the DashSettings and PadSettings boards): rail + one page"""
    rail = [('general', '9'), ('bar', '8'), ('desktop', '12'), ('panels', '10'), ('gamepad', '2 pads'), ('calendars', 'icloud'),
            ('recording', 'h.264'), ('shortcuts', '2 apps'), ('services', '7'), None,
            ('windows', '6'), ('displays', '3 screens'), ('network', 'home-5g'), ('bluetooth', '3 devices'), ('mouse', '3'), ('idle', '5'), None, ('about', '&uarr;3')]
    rows = ''
    for r in rail:
        if r is None:
            rows += '<div class="hr"></div>' + ('<span class="lab" style="padding: 2px 8px;">hecate</span>' if 'windows' not in rows else '')
            continue
        on = r[0] == rail_on
        nm = f'<span class="grow{" c6" if on else ""}">{r[0]}</span>'
        rows += f'<div class="li{" sel" if on and not sub else ""}"><span class="mk">&raquo;</span>{nm}<span class="meta">{r[1]}</span></div>'
        if on and sub:
            for s, meta, son in sub:
                rows += f'<div class="li{" sel" if son else ""}" style="padding-left: 28px;"><span class="mk">&raquo;</span><span class="grow">{s}</span><span class="meta">{meta}</span></div>'
    return f'''<div class="veil heavy"></div>
  <div style="position: absolute; inset: 0; padding: 24px 50px 46px; display: flex; flex-direction: column; gap: 14px;">
    <div style="display: flex; align-items: flex-end; gap: 24px;">
      <h1 class="disp" style="font-size: 96px; text-shadow: var(--shadow-title); flex: 1 1 auto;">settings</h1>
      <p style="padding-bottom: 12px;"><span class="c2">@</span> <span class="c6">~/settings/{rail_on}</span> <span class="c4">&raquo;</span> {title_cmd}</p>
    </div>
    <div style="flex: 1 1 auto; display: flex; gap: 24px; min-height: 0;">
      <section class="window" style="width: 280px; flex: none;"><span class="section-header">ls</span><div class="list" style="padding: 6px 0;">{rows}</div></section>
      <section class="window app" style="flex: 1 1 auto; min-width: 0;"><span class="section-header">{page_title}</span>{page_body}{foot}</section>
    </div>
  </div>{pad_note}'''
