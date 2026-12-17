# Pad layouts, and the dual-stick on-screen keyboard (after CakeTV's twin-stick keyboard).
from kit import *
from b_services import COL, PX
from b_satchel import WALL

LAYERS = {
    'abc': (['qwert', 'asdfg', 'zxcvb', '12345'], ['yuiop', "hjkl'", 'nm,.?', '67890']),
    'ABC': (['QWERT', 'ASDFG', 'ZXCVB', '12345'], ['YUIOP', 'HJKL"', 'NM;:!', '67890']),
    '#+=': (['!@#$%', '-_=+/', '[]{}~', '12345'], ['^&*()', '\\:;"`', '<>|€£', '67890']),
}
def half(rows, side, on=None, hit=False):
    out = ''
    for r, row in enumerate(rows):
        for c, ch in enumerate(row):
            cls = 'k' + (' n' if r == 3 else '') + (' on' if on == (r, c) else '') + (' hit' if hit and on == (r, c) else '')
            out += f'<span class="{cls}">{E(ch)}</span>'
    return f'<div class="half {side}">{out}</div>'
def stick(x, y, ink):
    """a stick's square: the dashed centre, and where the stick is now (x, y in -1..1)"""
    return f'<span class="stk"><b></b><i style="left: {22 + x * 20}px; top: {22 + y * 20}px; background: var(--color-{ink});"></i></span>'
def kb(layer='abc', lon=(1, 2), ron=(1, 2), lhit=False, rhit=False, lxy=(0, 0), rxy=(0, 0), mid=True, style=''):
    L, R = LAYERS[layer]
    ly = ''.join(f'<span class="{"on" if k == layer else ""}">{E(k)}</span>' for k in LAYERS)
    h = lambda g, t: f'<span>{"".join(pg(x) for x in g)}{t}</span>'
    m = f'''<div class="mid"><div class="ly">{ly}</div>
        {h(['btn-y'], 'next layer')}{h(['btn-x'], 'space')}{h(['btn-b'], 'backspace')}{h(['dpad-lr'], 'move the caret')}{h(['btn-menu'], 'enter, and close')}{h(['btn-view'], 'close')}</div>''' if mid else f'<div class="mid" style="min-width: 190px;"><div class="ly">{ly}</div></div>'
    side = lambda s, g, xy, ink: f'<div style="{COL} gap: 10px; align-items: center; font-size: 16px; color: var(--color-subtle);">{stick(xy[0], xy[1], ink)}<span style="display: flex; gap: 6px;">{"".join(pg(x) for x in g)}</span><span>types</span></div>'
    ls, rs = (side('l', ['btn-lt', 'btn-lb'], lxy, 'iris'), side('r', ['btn-rt', 'btn-rb', 'btn-a'], rxy, 'foam')) if mid else ('', '')
    return f'''<div class="kb" style="{style}">{ls}{half(L, 'l', lon, lhit)}{m}{half(R, 'r', ron, rhit)}{rs}</div>'''

def keyboard():
    nets = ''.join([
        f'<div class="prow"><span>{sig(3)}</span><span class="grow">home-5g</span><span class="meta">wpa3 &middot; connected</span></div>',
        f'<div class="prow focus"><span>{sig(4)}</span><span class="grow">attic-guest</span><span class="meta">wpa2 &middot; needs a password</span></div>',
        f'<div class="prow"><span>{sig(2)}</span><span class="grow">Telekom-8f2c</span><span class="meta">wpa2</span></div>',
    ])
    panel = f'''<section class="window" style="position: absolute; left: 360px; top: 104px; width: 1200px;"><span class="section-header">settings: ~/network/wi-fi</span>
        <div class="content" style="{COL} gap: 10px; padding: 16px 24px 20px;">{nets}
        <div style="display: flex; align-items: center; gap: 20px; padding: 8px 20px 0;"><span class="c3">password</span>
          <div class="pfield focus" style="flex: 1 1 auto;"><span>moonlake-21</span><span class="c6">l</span><span class="caret"></span></div>
          <span class="chip on" style="font-size: 16px;">shown</span></div>
        <p class="sm c1" style="padding: 0 20px;">12 typed &middot; the lit key on each side is where that stick points &middot; a preview of the right one is in foam</p></div></section>'''
    board = kb('abc', (0, 2), (1, 3), False, True, (0, -.8), (.4, 0), style='position: absolute; left: 0; right: 0; bottom: 0;')
    page('PadKeyboard', 'Pad keyboard: two sticks, two halves', pbar(ic('wifi', 32, 'text'), 'network') + '<div class="veil heavy" style="top: 64px;"></div>' + panel + board +
         f'<p class="c4 sm" style="position: absolute; left: 80px; right: 80px; bottom: 372px; text-align: center;">It opens by itself when a text field takes the focus in gamepad mode, and closes when the field loses it. At rest both sticks are on the home row: d on the left, k on the right.</p>',
         1920, 1080, pad=True)

def anatomy():
    def small(layer, lon, ron, cap):
        return f'''<div style="{COL} gap: 8px;"><span class="sm c6">{cap}</span><div style="width: 780px; height: 182px; overflow: hidden; border: 2px solid var(--ink-hairline);"><div style="transform: scale(.62); transform-origin: 0 0; width: 1258px;">{kb(layer, lon, ron, mid=False, style='padding: 12px 16px; gap: 28px; border-top: 0;')}</div></div></div>'''
    # the stick square mapped onto a half: 5 columns by 4 rows
    cells = ''
    for r in range(4):
        for c in range(5):
            on = (r, c) == (0, 4)
            cells += f'<span style="border: 1px solid var(--ink-hairline); display: flex; align-items: center; justify-content: center; {"background: var(--color-overlay); color: var(--color-iris); outline: 3px solid var(--color-iris); outline-offset: -3px;" if on else ("color: var(--color-subtle);" if (r, c) != (1, 2) else "")}">{"qwert"[c] if r == 0 else ("asdfg"[c] if r == 1 else ("zxcvb"[c] if r == 2 else "12345"[c]))}</span>'
    sq = f'''<div style="position: relative; width: 400px; height: 320px; flex: none; display: grid; grid-template-columns: repeat(5, 1fr); grid-template-rows: repeat(4, 1fr); font-size: 24px;">{cells}
        <span style="position: absolute; left: 176px; top: 96px; width: 48px; height: 48px; border: 2px dashed var(--color-muted); box-sizing: border-box;"></span>
        <span style="position: absolute; left: 340px; top: 22px; width: 20px; height: 20px; background: var(--color-iris);"></span>
        <svg viewBox="0 0 400 320" width="400" height="320" style="position: absolute; inset: 0;" aria-hidden="true"><path d="M200 120 L350 32" style="stroke: var(--color-iris); stroke-width: 2; stroke-dasharray: 6 6; fill: none;"></path></svg></div>'''
    row = lambda g, t, s='': f'<div style="display: flex; align-items: center; gap: 16px; min-height: 44px;"><span style="display: flex; gap: 8px; width: 150px; flex: none;">{"".join(pg(x) for x in g)}</span><span>{t}</span><span class="sm c1">{s}</span></div>'
    left = f'''<div style="position: absolute; left: 80px; top: 60px; width: 800px; {COL} gap: 22px;">
        <h1 class="disp" style="font-size: 96px; text-shadow: var(--shadow-title);">two sticks, two halves</h1>
        <p class="c4 md">The keyboard from CakeTV, in haiiro. A qwerty keyboard cut down the middle: the left stick owns the left half, the right stick the right half. No cursor to walk across the keys: a stick points straight at a key.</p>
        <div style="display: flex; gap: 32px; align-items: flex-start;">{sq}
          <div class="md" style="{COL} gap: 12px;"><p>At rest a stick sits on the home row, on the middle key (the dashed square, <span class="c7">d</span> here, <span class="c7">k</span> on the right).</p><p>Pushing it all the way reaches the edge: up and right is <span class="c7">t</span>. A light push down is the row below, all the way down the digits.</p>
          <p class="sm c1">A small dead zone (0.12) keeps a resting stick from flickering between rows. CakeTV rests one row lower; this is the one change.</p></div></div>
        <div class="md" style="{COL} gap: 2px;">
          {row(['btn-lt', 'btn-lb'], 'type the left half&rsquo;s key')}{row(['btn-rt', 'btn-rb', 'btn-a'], 'type the right half&rsquo;s key')}
          {row(['btn-x'], 'space')}{row(['btn-b'], 'backspace')}{row(['btn-y'], 'abc &rarr; ABC &rarr; #+=', 'a capital drops back to abc after one letter')}
          {row(['dpad-lr'], 'move the caret')}{row(['btn-menu'], 'enter: send it and close')}{row(['btn-view'], 'close without sending')}</div>
        <p class="sm c1">A held trigger types once. No repeat, no word guesses. The buttons follow each controller&rsquo;s own map and can be changed in Settings &rsaquo; gamepad.</p></div>'''
    right = f'''<div style="position: absolute; left: 1020px; top: 80px; width: 800px; {COL} gap: 24px;">
        {small('abc', (1, 2), (1, 2), 'abc &middot; both sticks at rest')}
        {small('ABC', (0, 0), (2, 4), 'ABC &middot; one capital, then back to abc')}
        {small('#+=', (1, 2), (0, 3), '#+= &middot; the digits stay on the bottom row of every layer')}
        <div class="md" style="{COL} gap: 10px;"><p class="c6">where it shows up</p>
          <p>Ley&rsquo;s passwords and PINs, Scribe, the launcher, Satchel&rsquo;s prompts, the file chooser&rsquo;s name field, and any other app&rsquo;s text field (typed in as a virtual keyboard).</p>
          <p class="c6" style="padding-top: 8px;">other layouts</p>
          <p>A layout that only moves letters (qwertz, azerty) fits as it is. Letters beyond a to z don&rsquo;t fit 20 keys a side, so they would get <span class="c3">a layer of their own</span> after #+= (Hungarian needs 9: &aacute; &eacute; &iacute; &oacute; &ouml; &odblac; &uacute; &uuml; &udblac;). Until that is wanted: qwerty only.</p></div></div>'''
    page('PadKeyboardAnatomy', 'Pad keyboard: how it works, the three layers', '<div class="veil heavy"></div>' + left + right, 1920, 1240, display=True, pad=True)

def prow(body, meta='', focus=False, style=''):
    m = f'<span class="meta">{meta}</span>' if meta else ''
    return f'<div class="prow{" focus" if focus else ""}" style="{style}">{body}{m}</div>'

def satchel():
    rows = ''
    for f in WALL[:11]:
        icon = ft('broken', 32) if f[0] == 'broken' else ft(f[0], 32, 'link' if f[6] else None)
        cls = f[2] + (' cur' if f[1] == 'crescent.png' else '') + (' sel' if f[1] in ('aurora.png',) else '')
        rows += f'<div class="fr {cls}">{icon}<span class="nm">{f[1]}</span><span class="lm">{f[3]}</span></div>'
    pv = f'''<div style="{COL} gap: 16px; padding: 16px 24px;">{img('crescent', 240, 150, 'width: 720px; height: 450px; ' + PX)}
        <dl class="kvs" style="margin: 0;"><dt>picture</dt><dd>3840 &times; 2400 &middot; png</dd><dt>size</dt><dd>1.2 MiB</dd><dt>changed</dt><dd>9 dec, 22:14</dd><dt>opens in</dt><dd>scry</dd></dl></div>'''
    body = f'''<section class="window app" style="position: absolute; left: 60px; top: 100px; width: 1800px; height: 900px;"><span class="section-header">satchel: ~/pictures/wallpapers</span>
        <div class="body" style="padding: 12px 20px 8px;">
          <div style="display: flex; align-items: center; gap: 16px; padding-bottom: 12px; white-space: nowrap;"><span class="c2">@</span><span class="path"><span>~</span><i>/</i><span>pictures</span><i>/</i><span class="here">wallpapers</span></span><span class="c4">&raquo;</span>
            <span class="ptabs" style="margin-left: auto;">{pg('btn-lb')}<span class="on">wallpapers</span><span class="off">src/hecate</span><span class="off">downloads</span>{pg('btn-rb')}</span></div>
          <div class="cols"><div class="col">{rows}</div><div class="col">{pv}</div></div>
          <div style="display: flex; align-items: center; gap: 24px; padding-top: 12px;"><span class="mode">NOR</span><span class="md">1 selected &middot; 2.1 MiB</span><span class="md sub">6 of 22 &middot; 212 GiB free</span>
            <span style="margin-left: auto;">{hints([('btn-a', 'open'), ('btn-b', 'up a folder'), ('btn-x', 'select'), ('btn-y', 'actions'), ('btn-menu', 'go to'), ('btn-view', 'find'), (['btn-lt', 'btn-rt'], 'page')])}</span></div></div></section>'''
    menu = f'''<div class="menu" style="left: 520px; top: 330px; min-width: 520px; font-size: 32px; padding: 8px 0;">
        <div class="prow focus">{ft('image', 32)}<span class="grow">open in scry</span></div><div class="prow">{ic('copy', 32)}<span class="grow">copy</span></div><div class="prow">{ic('paste', 32)}<span class="grow">paste 1 file here</span></div>
        <div class="prow">{ic('file-text', 32)}<span class="grow">rename</span><span class="meta">opens the keyboard</span></div><div class="prow">{ic('trash', 32)}<span class="grow">trash</span></div><div class="prow">{ic('file', 32)}<span class="grow">everything about it</span></div></div>'''
    page('SatchelPad', 'Satchel by pad', pbar(app('satchel', 24), 'satchel') + body + menu +
         f'<p class="c4 sm" style="position: absolute; left: 80px; right: 80px; bottom: 28px;">Two columns instead of three: the folder and what the cursor is on; B is the parent. Y opens the actions the keyboard has on single keys. Go to (Menu) is the places list; find and rename open the two-stick keyboard.</p>',
         1920, 1080, pad=True)

def reliquary():
    thumb = lambda n: img(n + '-t', 60, 38, PX + ' width: 152px; height: 96px; flex: none; border: 2px solid var(--ink-hairline);')
    rows = (prow('<span class="c3">&#9733;</span><span class="grow">ssh cakes@universe.local</span>', 'pinned')
            + prow('<span class="c1">1</span><span class="grow">https://github.com/Kex1016/cakeos/pull/23</span>', 'zen &middot; now', True)
            + prow('<span class="c1">2</span><span class="grow">nix build .#nixosConfigurations.cakeos.config&hellip;</span>', 'kitty &middot; 4m')
            + prow(f'<span class="c1">3</span>{thumb("tarn")}<span class="grow"><span class="c7">image</span> <span class="c1 md">2560&times;1440</span></span>', 'lens &middot; 12m', style='min-height: 116px;')
            + prow('<span class="c1">4</span><span class="grow">The computer hums. It seems to be&hellip;</span>', 'scribe &middot; 1h')
            + prow(f'<span class="c1">5</span>{thumb("aurora")}<span class="grow"><span class="c7">image</span> <span class="c1 md">512&times;512</span></span>', 'zen &middot; 3h', style='min-height: 116px;'))
    panel = f'''<section class="window" style="position: absolute; right: 50px; top: 104px; width: 900px; height: 920px; display: flex; flex-direction: column;"><span class="section-header">reliquary: ~/clipboard</span>
        <div class="content" style="{COL} gap: 6px; padding: 16px 20px; flex: 1 1 auto;">{rows}
        <div style="margin-top: auto; padding: 0 12px;">{hints([('btn-a', 'paste'), ('btn-x', 'pin'), ('btn-y', 'forget'), ('btn-view', 'find'), ('btn-b', 'close')])}</div></div></section>'''
    left = f'''<div style="position: absolute; left: 80px; top: 160px; width: 800px; {COL} gap: 24px;">
        <h1 class="disp" style="font-size: 96px; text-shadow: var(--shadow-title);">reliquary, by pad</h1>
        <p class="c4 md">The same list in 64px rows. A puts the entry back on the clipboard and pastes it into the field you came from. Find opens the two-stick keyboard and filters as you type.</p>
        <p class="c1 md">Opened from the square menu, or by holding the right stick in a text field.</p></div>'''
    page('ReliquaryPad', 'Reliquary by pad', pbar(app('reliquary', 24), 'reliquary') + '<div class="veil" style="top: 64px;"></div>' + left + panel, 1920, 1080, pad=True)

def scry():
    body = f'''{img('aurora', 240, 150, 'position: absolute; left: 96px; top: 0; width: 1728px; height: 1080px; ' + PX)}
        <div style="position: absolute; left: 0; right: 0; bottom: 0; padding: 18px 40px 20px; background: rgba(31, 29, 46, 0.9); border-top: 3px solid var(--color-overlay); display: flex; align-items: center; gap: 32px;">
          <span class="mode">VIEW</span><span class="md">aurora.png</span><span class="md sub">4 of 22 &middot; fit</span>
          <span style="margin-left: auto;">{hints([(['btn-lb', 'btn-rb'], 'previous, next'), (['btn-lt', 'btn-rt'], 'zoom'), ('stick-r', 'pan'), ('btn-a', 'play'), ('btn-x', 'about it'), ('btn-y', 'gallery'), ('btn-b', 'close')])}</span></div>
        <p class="sm" style="position: absolute; left: 40px; top: 24px; padding: 4px 10px; background: var(--color-base); color: var(--color-rose);">Scry by pad: the picture is the screen. The strip of hints hides after 3 s without input and comes back on any button.</p>'''
    page('ScryPad', 'Scry by pad', '<div style="position: absolute; inset: 0; background: #0d0c14;"></div>' + body, 1920, 1080, pad=True)

def scribe():
    src = '''# hecate's config. Home Manager writes this file.
[idle]
lock = 300
screenOff = 420
suspend = 1800
lockedScreenOff = 30

[lock]
beforeSleep = true

[clipboard]
max = 200
days = 7
paste = false'''
    c = code('toml', src, cur=3, find=[('lock', '')]).replace('class="code"', 'class="code" style="font-size: 32px; line-height: 44px;"').replace('<div>', '<div style="height: 44px;">').replace('<div class="cl">', '<div class="cl" style="height: 44px;">')
    body = f'''<section class="window app" style="position: absolute; left: 60px; top: 100px; width: 1800px; height: 900px;"><span class="section-header">scribe: ~/.config/hecate/config.toml</span>
        <div class="body" style="padding: 12px 20px 8px;">
          <div style="display: flex; align-items: center; gap: 16px; padding-bottom: 12px; white-space: nowrap;"><span class="c2">@</span><span class="path"><span>~</span><i>/</i><span>.config</span><i>/</i><span>hecate</span><i>/</i><span class="here">config.toml</span></span><span class="c4">&raquo;</span>
            <span class="ptabs" style="margin-left: auto;">{pg('btn-lb')}<span class="off">keymap.toml</span><span class="on">config.toml</span>{pg('btn-rb')}</span></div>
          <div class="info md" style="margin-bottom: 8px;"><span><span class="c3">read-only</span> a link into the Nix store</span><span class="sub">written by Home Manager</span></div>
          <div style="flex: 1 1 auto; min-height: 0; overflow: hidden; border-top: 2px solid var(--ink-hairline); border-bottom: 2px solid var(--ink-hairline); padding: 10px 0;">{c}</div>
          <div style="display: flex; align-items: center; gap: 24px; padding-top: 12px;"><span class="mode ro">RO</span><span class="md">toml</span><span class="md sub">line 3 of 14 &middot; &ldquo;lock&rdquo; 3 of 5</span>
            <span style="margin-left: auto;">{hints([('stick-l', 'scroll'), ('btn-x', 'next match'), ('btn-view', 'find'), ('btn-y', 'select and copy'), ('btn-a', 'edit here'), ('btn-b', 'close')])}</span></div></div></section>'''
    page('ScribePad', 'Scribe by pad', pbar(app('scribe', 24), 'scribe') + body +
         f'<p class="c4 sm" style="position: absolute; left: 80px; right: 80px; bottom: 28px;">Reading works with the pad alone: scroll, find, tabs, copy. Edit here puts the caret on the line and opens the two-stick keyboard; a real keyboard is still the way to write more than a line.</p>',
         1920, 1080, pad=True)

ALL = [keyboard, anatomy, satchel, reliquary, scry, scribe]
ROWS = [('portal-pad', 'Gamepad: the two-stick keyboard and the apps by pad', ['PadKeyboard.dc.html', 'PadKeyboardAnatomy.dc.html', 'SatchelPad.dc.html', 'ReliquaryPad.dc.html', 'ScribePad.dc.html', 'ScryPad.dc.html'])]
