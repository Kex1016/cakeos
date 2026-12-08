# N20 (2026-12-08): the pad boards still to draw. Reuses gen.py's helpers (page, pbar, HINTS, svg,
# glyph) and the placeholder covers from covers.py, uploaded to the canvas (ids in U).
# usage: PIXELARTICONS=.../svg python3 n20.py <canvas project dir>
import sys, os
HERE = os.path.dirname(os.path.abspath(__file__))
OUT_DIR = sys.argv[1] if len(sys.argv) > 1 else 'project'
src = open(os.path.join(HERE, 'gen.py')).read().split('# 1 Controller home')[0]
sys.argv = ['gen', OUT_DIR]
exec(src)
from controller import ring_glyph
I = lambda n, s=1, sh=True: svg(n, s, sh)
G = lambda n, s=1, l=None: glyph(n, s, l)

# canvas asset ids of covers.py's art: (cover, cover dithered, hero)
U = {
 'lantern': ('cd494f511268f61847b2301a883f4c9b','23eb1e864e2be4fc644accbe9324524d','c365e591a38eb9b0f7a758b09c96ac15'),
 'saltwind': ('4d888a1bf5ffe4ffb84e471c8d9962df','3ddd397801cf14e4f8aa1930fe527c08','540ffb86f98aacfe736f7bf7b6c4d695'),
 'orbit': ('14a821bdc0b8989535882e2319a3a2e5','a23da492ac941448651be8e4eef68776','82a893b472d3a62e724273b683552083'),
 'deepwell': ('b6802e294a5f493f0de2c153743cc8fa','5372b4b7c89e785001328acdf79d1ed2','140b525925515d8416b0a005b4e8f46b'),
 'tinknight': ('c1ca3e405051e78a0a8bede976aa6992','fc7b746d54dd712a0d3f79819007e4d8','b6aec6ad70ba671087d37a02b8a0667b'),
 'nightbus': ('6e4c71ca5167a573fae82b2a4b36a1be','04e97ee3086f2e2d12d363e3b3eeb4f6','0a53c7159c0711e1cc804c0fbe8623fa'),
}
B = lambda i: '/_blob/' + i
def cover(key, focus=False):
    c, d, _ = U[key]
    return f'<img class="cov" src="{B(c if focus else d)}" alt="" width="192" height="288">'
def gen_tile(name, ink, icon='games'):
    # no art anywhere: the kit draws a tile from the name, in one ink picked from the name
    return f'<span class="gtile {ink}" aria-hidden="true">{I(icon, 3)}<span class="gname">{name}</span></span>'
def header_tile(key):
    # Steam has only the wide header: it sits in the middle of the tile on a dithered ground
    return f'<span class="htile" aria-hidden="true"><img src="{B(U[key][2])}" alt="" width="192" height="120"></span>'
def tile(art, name, meta, focus=False, meta_cls='c1', state=''):
    f = ' focus' if focus else ''
    st = f' {state}' if state else ''
    return f'<div class="tile ctile{f}{st}">{art}<span class="md">{name}</span><span class="sm {meta_cls}">{meta}</span></div>'
def tabs(on):
    names = [('home', 'home'), ('games', 'games'), ('apps', 'apps'), ('quick', 'toggles'), ('media', 'media')]
    t = ''.join(f'<span class="{"on" if n == on else "off"} tl">{I(ic)}{n}</span>' for ic, n in names)
    return f'''<div style="display: flex; align-items: center; gap: 32px;">
        <span class="pg">LB</span><nav class="ptabs" aria-label="Pages">{t}</nav><span class="pg">RB</span>
        <span style="flex: 1 1 auto;"></span>
        <span class="sm c1">gamepad mode &middot; any key or mouse leaves it</span>
      </div>'''
def win(title, body, style, cls=''):
    return f'<section class="window{cls}" style="{style}"><span class="section-header md">{title}</span>{body}</section>'
HOMEWIN = 'position: absolute; left: 160px; top: 128px; width: 1600px; height: 860px; display: flex; flex-direction: column;'

# A. Games page --------------------------------------------------------------------------------
row1 = ''.join([
    tile(cover('lantern'), 'Lantern Moth', 'running', meta_cls='c6'),
    tile(cover('saltwind', True), 'Saltwind', 'steam &middot; yesterday', focus=True),
    tile(cover('orbit'), 'Orbit Caf&eacute;', 'steam &middot; 3 days'),
    tile(cover('deepwell'), 'Deepwell', 'steam &middot; 5 days'),
    tile(cover('tinknight'), 'Tin Knight', 'steam &middot; last week'),
    tile(cover('nightbus'), 'Night Bus', 'shortcut &middot; last month'),
])
row2 = ''.join([
    tile(header_tile('deepwell'), 'Kiln', 'steam &middot; header only'),
    tile(gen_tile('Pocket Garden', 'gold'), 'Pocket Garden', 'desktop &middot; never'),
    tile(gen_tile('Sudoku Rain', 'iris'), 'Sudoku Rain', 'desktop &middot; never'),
    tile(gen_tile('Marrow Road', 'foam'), 'Marrow Road', 'shortcut &middot; no art'),
])
page("PadGames.dc.html", "Gamepad mode: games page", f'''<div class="scr pad" style="width: 1920px; height: 1080px;">
  {pbar(crumb=("games","games"))}
  <div class="veil" style="top: 64px;"></div>
  {win("hecate: ~/pad/games", f"""<div class="content" style="display: flex; flex-direction: column; gap: 16px; flex: 1 1 auto; overflow: hidden; padding: 20px 40px;">
      {tabs("games")}
      <div style="display: flex; gap: 16px; align-items: center;">
        <span class="chip on md">all 10</span><span class="chip md">steam 8</span><span class="chip md">desktop 2</span>
        <span class="sm c1" style="margin-left: 8px;">&#9776; source</span>
        <span style="flex: 1 1 auto;"></span>
        <span class="sm c1 tl" style="gap: 8px;">sorted by <span class="c6">last played</span> &middot; {G('btn-x',1,'X')} sort</span>
      </div>
      <div class="shelf">
        <div class="covers6">{row1}</div>
        <div class="covers6">{row2}</div>
        <span class="scrollmark" aria-hidden="true"><i style="top: 0; height: 58%;"></i></span>
      </div>
      <div style="display: flex; justify-content: space-between; align-items: center; border-top: 2px solid var(--ink-hairline); padding-top: 14px;">
        <span class="md">Saltwind <span class="sm c1">&middot; steam &middot; 12 h played &middot; 3.8 GB &middot; /mnt/games</span></span>
        {HINTS([("","stick / D-pad","move"),("a","A","play"),("y","Y","details"),("x","X","sort"),("b","B","close"),("","LB/RB","pages")])}
      </div>
    </div>""", HOMEWIN)}
</div>''')

# B. Didn't start --------------------------------------------------------------------------------
row = ''.join([
    tile(cover('lantern'), 'Lantern Moth', 'steam &middot; 2h ago'),
    tile(cover('saltwind'), 'Saltwind', 'steam &middot; yesterday'),
    tile(cover('tinknight', True), 'Tin Knight', "didn&rsquo;t start", focus=True, meta_cls='c2'),
    tile(cover('orbit'), 'Orbit Caf&eacute;', 'steam &middot; 3 days'),
    tile(cover('deepwell'), 'Deepwell', 'steam &middot; 5 days'),
    tile(cover('nightbus'), 'Night Bus', 'steam shortcut'),
])
page("PadLaunch.dc.html", "Gamepad mode: a game that didn't start", f'''<div class="scr pad" style="width: 1920px; height: 1080px;">
  {pbar(crumb=("home","controller home"))}
  <div class="veil" style="top: 64px;"></div>
  {win("hecate: ~/pad", f"""<div class="content" style="display: flex; flex-direction: column; gap: 20px; flex: 1 1 auto; overflow: hidden; padding: 20px 40px;">
      {tabs("home")}
      <p class="lab" style="font-size: 16px;">continue</p>
      <div class="covers6">{row}</div>
    </div>""", HOMEWIN)}
  <div class="veil heavy" style="top: 64px;"></div>
  {win("tin knight", f"""<div class="content" style="display: flex; flex-direction: column; gap: 14px; padding: 24px 32px;">
      <p class="c4 md">You wait. Nothing happens.</p>
      <p class="md">Tin Knight didn&rsquo;t start.</p>
      <p class="sm c1">No window and no pad use from it in 60 s. Steam may be showing an error in its own window, or the game wants an update first.</p>
      <div class="list" style="gap: 4px; margin-top: 6px;">
        <div class="prow focus"><span class="ic">{I("reboot")}</span><span class="grow">try again</span></div>
        <div class="prow"><span class="ic c3">{I("games")}</span><span class="grow">show steam</span><span class="meta">the big-screen session</span></div>
        <div class="prow"><span class="ic">{I("search")}</span><span class="grow">show the log</span><span class="meta">hecate-steam</span></div>
      </div>
      <div class="log" aria-label="Last lines of the log">
        <p><span class="c1">21:31:02</span> hecate-steam: run 2410400</p>
        <p><span class="c1">21:31:04</span> steam: app 2410400 state: update required</p>
        <p><span class="c1">21:32:02</span> shell: no window, no pad holder after 60 s</p>
      </div>
      <div>{HINTS([("a","A","choose"),("b","B","back")])}</div>
    </div>""", "position: absolute; left: 50%; top: 220px; transform: translateX(-50%); width: 820px;", " love")}
</div>''')

# C. Empty library -------------------------------------------------------------------------------
page("PadEmpty.dc.html", "Gamepad mode: empty library", f'''<div class="scr pad" style="width: 1920px; height: 1080px;">
  {pbar(crumb=("games","games"))}
  <div class="veil" style="top: 64px;"></div>
  {win("hecate: ~/pad/games", f"""<div class="content" style="display: flex; flex-direction: column; gap: 16px; flex: 1 1 auto; overflow: hidden; padding: 20px 40px;">
      {tabs("games")}
      <div style="flex: 1 1 auto; display: flex; gap: 64px; align-items: center; justify-content: center;">
        <span class="emptyart" aria-hidden="true">{I("games", 3)}</span>
        <div style="display: flex; flex-direction: column; gap: 18px; width: 760px;">
          <p class="c4">The shelf is empty.</p>
          <p class="md">No games yet. The shell looked in two places:</p>
          <div class="md" style="display: flex; flex-direction: column; gap: 8px;">
            <p class="tl"><span class="c3">{I("games")}</span>steam <span class="sm c1">~/.local/share/Steam &middot; signed in, nothing installed</span></p>
            <p class="tl"><span class="c5">{I("apps")}</span>apps <span class="sm c1">no desktop entries in the Game category</span></p>
          </div>
          <div class="list" style="gap: 4px; margin-top: 8px;">
            <div class="prow focus"><span class="ic c3">{I("games")}</span><span class="grow">open steam</span><span class="meta">store and library, big screen</span></div>
          </div>
          <p class="sm c1">When Steam isn&rsquo;t installed at all the line reads &ldquo;steam: not installed&rdquo; and there is no button: in CakeOS Steam comes with the gaming group, which a pad can&rsquo;t turn on.</p>
        </div>
      </div>
      <div style="display: flex; justify-content: space-between; align-items: center;">
        {HINTS([("a","A","open steam"),("b","B","close"),("","LB/RB","pages")])}
        <span class="sm c1">home hides its continue row until a game shows up</span>
      </div>
    </div>""", HOMEWIN)}
</div>''')

# D. Tile states and the held-A ring -------------------------------------------------------------------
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
rings = ''.join(f'<div class="sframe ring"><div class="sbox">{ring_glyph(p, ink, 2, done=(p == 1), label=lbl)}</div><span class="nm">{lbl}</span></div>'
                for p, ink, lbl in [(0, 'danger', '0 ms'), (0.25, 'danger', '250 ms'), (0.5, 'danger', '500 ms'), (0.75, 'danger', '750 ms'), (1, 'danger', '1 s: done, rumble')])
rings_gold = ''.join(f'<span>{ring_glyph(p, "reboot", 1, done=(p == 1))}</span>' for p in (0, .25, .5, .75, 1))
page("PadStates.dc.html", "Gamepad mode: game tiles and the held-A ring", f'''<div class="scr pad" style="width: 1920px; height: 1240px; background: var(--color-base);">
  <div style="position: absolute; left: 64px; top: 48px; right: 64px; display: flex; flex-direction: column; gap: 28px;">
    <div style="display: flex; align-items: baseline; gap: 40px;">
      <p class="disp" style="font-size: 96px; white-space: nowrap; flex: none;">tiles and holds</p>
      <p class="md c4">Every state a game tile can be in, and the ring that fills while A is held on something that can&rsquo;t be undone.</p>
    </div>
    <p class="lab" style="font-size: 16px;">game tile</p>
    <div class="srow">{states}</div>
    <p class="sm c1">Covers are 192&times;288 (2&times; Steam&rsquo;s 600&times;900 art scaled to whole pixels). Only the focused tile shows the original; the rest show the haiiro copy (ordered Bayer to the palette). Art falls back cover &rarr; header &rarr; a tile drawn from the name, its ink picked from the name so it stays the same.</p>
    <p class="lab" style="font-size: 16px; margin-top: 8px;">held A &middot; quit game, shut down</p>
    <div class="srow">{rings}
      <div class="sframe" style="flex: 1 1 auto;"><div class="sbox" style="justify-content: flex-start; padding: 0 24px;"><div class="prow focus" style="flex: 1 1 auto;"><span class="ic c2">{I("power")}</span><span class="grow c2">quit game</span>{ring_glyph(.5, 'danger', 1, label='A held, half way')}</div></div><span class="nm">in a row: the ring sits at the end, 1&times;</span></div>
    </div>
    <div style="display: flex; gap: 48px; align-items: center;">
      <span class="lab" style="font-size: 16px;">reboot, in gold</span>
      <span style="display: flex; gap: 24px; align-items: center;">{rings_gold}</span>
    </div>
    <p class="sm c1">40&times;40 at 1&times;: the A glyph with a 3px ring two pixels out. It fills clockwise from the top in 24 steps (one every 42 ms), in the action&rsquo;s ink: love for quit and shut down, gold for reboot. Let go early and it drains in 4 steps and nothing happens. Full: the ticks show, the pad rumbles once (120 ms) and the action runs. Never an easing curve: the ring steps, like everything in haiiro.</p>
  </div>
</div>''', h=1240)

# E. Settings > gamepad, with the live tester -----------------------------------------------------------
JACQUARD = '<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Jacquard+24&amp;display=swap">'
def rail(sel):
    li = lambda n, m, on=False, ink='', sub=False: (f'<div class="li{" sel" if on else ""}"{" style=\"padding-left: 28px;\"" if sub else ""}>'
                                                 f'<span class="mk">&raquo;</span><span class="grow {ink}">{n}</span><span class="meta">{m}</span></div>')
    lis = ''.join(li(n, m) for n, m in [('general', '9'), ('bar', '8'), ('desktop', '12'), ('panels', '10')])
    lis += li('gamepad', '2 pads', ink='c6')
    lis += li('pads and tester', '', on=(sel == 'gamepad'), sub=True) + li('controls', '5 chords', on=(sel == 'controls'), sub=True)
    lis += ''.join(li(n, m) for n, m in [('calendars', 'icloud'), ('services', '7')])
    return f'''<section class="window" style="width: 280px; flex: none;">
        <span class="section-header">ls</span>
        <div class="list" style="padding: 6px 0;">{lis}
          <div class="hr"></div><span class="lab" style="padding: 2px 8px;">hecate</span>
          <div class="li"><span class="mk">&raquo;</span><span class="grow">windows</span><span class="meta">6</span></div>
          <div class="li"><span class="mk">&raquo;</span><span class="grow">displays</span><span class="meta">2 screens</span></div>
          <div class="li"><span class="mk">&raquo;</span><span class="grow">mouse</span><span class="meta">3</span></div>
          <div class="hr"></div>
          <div class="li"><span class="mk">&raquo;</span><span class="grow">about</span><span class="meta">&uarr;3</span></div>
        </div>
      </section>'''
def settings_page(name, title, prompt, page_html, foot):
    page(name, title, f'''<div class="scr" style="width: 1440px; height: 900px;">
  <div class="veil heavy"></div>
  <div style="position: absolute; inset: 0; padding: 32px 50px 24px; display: flex; flex-direction: column; gap: 18px;">
    <div style="display: flex; align-items: flex-end; gap: 24px;">
      <h1 class="disp" style="font-size: 120px; text-shadow: var(--shadow-title); flex: 1 1 auto;">settings</h1>
      <p style="padding-bottom: 12px;"><span class="c2">@</span> <span class="c6">~/settings/gamepad</span> <span class="c4">&raquo;</span> <span class="c3">{prompt}</span> <span style="background: var(--color-text);">&#160;</span></p>
    </div>
    <div style="flex: 1 1 auto; display: flex; gap: 24px; min-height: 0;">
      {rail('gamepad' if name == 'PadSettings.dc.html' else 'controls')}
      <section class="window" style="flex: 1 1 auto; min-width: 0; display: flex; flex-direction: column;">
        <span class="section-header">{title.split(': ')[1]}</span>
        <div class="content" style="flex: 1 1 auto; min-height: 0;">{page_html}</div>
        <div class="foot">{foot}<span style="margin-left: auto;">saved to ~/.config/hecate/shell.toml [gamepad]</span></div>
      </section>
    </div>
  </div>
</div>''', w=1440, h=900, head=JACQUARD)

def tb(name, down=False, label=None, scale=2):
    return f'<span class="tb{" down" if down else ""}">{G(name, scale, label)}</span>'
def stickbox(x, y, label, moved):
    # square box, dashed square dead zone (0.35), the stick as a rose pixel square
    px = 46 + x * 40; py = 46 + y * 40
    cls = 'c4' if moved else 'c1'
    return f'''<div class="tcell" style="flex-direction: column; gap: 4px;">
      <span class="sbox2" role="img" aria-label="{label} stick at {x:.2f}, {y:.2f}"><span class="dz"></span><i style="left: {px - 5:.0f}px; top: {py - 5:.0f}px;"></i></span>
      <span class="{cls}" style="font-size: 12px;">{label} {x:+.2f} {y:+.2f}</span></div>'''
def trig(name, v, label):
    return f'''<div class="tcell" style="gap: 8px; align-items: flex-end;">{tb(name, v > 0.1, label)}
      <span style="display: flex; flex-direction: column; align-items: center; gap: 2px;"><span class="tbar" role="img" aria-label="{label} {int(v*100)}%"><i style="height: {int(v*100)}%;"></i></span><span class="c1" style="font-size: 12px;">{int(v*100)}</span></span></div>'''
tester = f'''<div class="tester">
  <div class="tcell" style="grid-area: lt;">{trig('btn-lt', .7, 'LT')}</div>
  <div class="tcell" style="grid-area: lb;">{tb('btn-lb', False, 'LB')}</div>
  <div class="tcell" style="grid-area: rb;">{tb('btn-rb', False, 'RB')}</div>
  <div class="tcell" style="grid-area: rt;">{trig('btn-rt', 0, 'RT')}</div>
  <div class="tcell" style="grid-area: ls;">{stickbox(0.62, -0.18, 'L', True)}</div>
  <div class="tcell" style="grid-area: mid; gap: 8px;">{tb('btn-view', False, 'View')}{tb('btn-guide', False, 'Guide')}{tb('btn-menu', False, 'Menu')}</div>
  <div class="tcell abxy" style="grid-area: face;"><span style="grid-area: y;">{tb('btn-y', False, 'Y')}</span><span style="grid-area: x;">{tb('btn-x', False, 'X')}</span><span style="grid-area: b;">{tb('btn-b', False, 'B')}</span><span style="grid-area: a;">{tb('btn-a', True, 'A, down')}</span></div>
  <div class="tcell" style="grid-area: dp;">{tb('dpad-right', True, 'D-pad right, down')}</div>
  <div class="tcell" style="grid-area: rs;">{stickbox(0.0, 0.0, 'R', False)}</div>
</div>'''
log = ''.join(f'<p><span class="c1">{t}</span> {e}</p>' for t, e in [
    ('21:34:07.912', 'A <span class="c6">down</span>'), ('21:34:07.880', 'D-pad right <span class="c6">down</span>'),
    ('21:34:07.604', 'LT 0.70')])
pads_page = f'''<div style="display: grid; grid-template-columns: minmax(0, 1.25fr) minmax(0, 1fr); gap: 0 32px;">
  <div>
    <p class="c6" style="padding: 6px 0;">pads</p>
    <div class="list" style="margin-bottom: 8px;">
      <div class="li sel"><span class="mk">&raquo;</span><span class="pnum">1</span><span class="grow">xbox one controller <span class="c1">bluetooth &middot; xpadneo</span></span><span class="cells"><i class="f"></i><i class="f"></i><i class="f"></i><i></i></span></div>
      <div class="li"><span class="mk">&raquo;</span><span class="pnum">2</span><span class="grow">xbox 360 controller <span class="c1">usb &middot; xpad &middot; ring led 2</span></span><span class="c6" style="font-size: 12px;">wired</span></div>
    </div>
    <p class="c6" style="padding: 6px 0; display: flex; justify-content: space-between;"><span>tester &middot; pad 1</span><span style="display: flex; gap: 12px;"><button class="ink c1" type="button">rumble</button><button class="ink c1" type="button">find (blink)</button></span></p>
    {tester}
    <p style="display: flex; justify-content: space-between; padding: 8px 0; border-top: 1px solid var(--ink-hairline);"><span>held by</span><span class="c6">nobody: gamepad mode would start</span></p>
    <div class="log" style="font-size: 12px;">{log}</div>
  </div>
  <div>
    <p class="c6" style="padding: 6px 0;">gamepad mode</p>
    <div class="set"><span>enter on pad input</span><span class="chip on">on</span><span class="d">Off: pads only run chords and the shell menu.</span></div>
    <div class="set"><span>shell button</span><span class="seg"><span class="on">view + menu</span><span>guide</span></span><span class="d">Guide: for machines without Steam, which keeps Guide otherwise.</span></div>
    <div class="set"><span>hold for the square menu</span><span class="spin"><b>&lsaquo;</b>250 ms<b>&rsaquo;</b></span></div>
    <div class="set"><span>stick dead zone</span><span class="spin"><b>&lsaquo;</b>0.35<b>&rsaquo;</b></span><span class="d">The dashed square in the tester.</span></div>
    <div class="set"><span>repeat</span><span class="spin"><b>&lsaquo;</b>350 / 90 ms<b>&rsaquo;</b></span></div>
    <div class="set"><span>rumble</span><span class="chip on">on</span><span class="d">One short pulse when a held A finishes.</span></div>
    <p class="c6" style="padding: 14px 0 6px;">games</p>
    <div class="set"><span>covers</span><span class="seg"><span class="on">dither unfocused</span><span>all in colour</span></span></div>
    <div class="set"><span>sources</span><span><span class="chip on">steam</span> <span class="chip on">desktop</span></span></div>
    <div class="set"><span>never a game</span><span class="c1" style="font-size: 12px;">zen, firefox, discord</span><span class="d">Apps that hold a pad but shouldn&rsquo;t end gamepad mode (gamepad.ignore).</span></div>
  </div>
</div>'''
settings_page("PadSettings.dc.html", "Settings: pads and tester", "hecate pad test", pads_page,
              '<span><span class="kbd">&uarr;&darr;</span> move</span><span><span class="kbd">space</span> toggle</span><span><span class="kbd">&larr;&rarr;</span> choose</span><span>the tester reads every pad, even in desktop mode</span>')

# F. Settings > gamepad > controls: chords, square menu, shell menu --------------------------------------
CH = lambda *g: '<span class="chord">' + '+'.join(G(n, 1, l) for n, l in g) + '</span>'
SH = ('btn-shell', 'View and Menu')
binds = [
    (CH(SH), 'controller home &middot; over a game: shell menu', False),
    (CH(SH, ('btn-rb', 'RB')), 'screenshot', False),
    (CH(SH, ('btn-lb', 'LB')), 'record the last 30 s', False),
    (CH(SH, ('dpad-ud', 'D-pad up and down')), 'volume &plusmn;5', False),
    (CH(SH, ('btn-y', 'Y')), 'mute mic', False),
]
brow = ''.join(f'<div class="set"><span>{a}</span>{c}</div>' for c, a, _ in binds)
capture = f'''<div class="capture">
  <p class="c4">Press the buttons now.</p>
  <p class="tl" style="gap: 10px;">{G('btn-shell', 2, 'View and Menu')}<span class="c1">held</span> + <span class="slot">?</span></p>
  <p style="font-size: 12px;" class="c1">Hold View + Menu, then press the third button. Escape cancels; a chord that&rsquo;s taken says by what.</p>
</div>'''
cells = [('&#8598;', 'media', 'media'), ('&#8593;', 'launcher', 'search'), ('&#8599;', 'quick', 'quick'), ('&#8592;', 'windows', 'windows'), None,
         ('&#8594;', 'notifications', 'bell'), ('&#8601;', 'screenshot', 'screenshot'), ('&#8595;', 'home', 'home'), ('&#8600;', 'session', 'power')]
sq = ''
for c in cells:
    if c is None:
        sq += f'<div class="mcell hub">{G("btn-shell", 1, "View and Menu")}</div>'; continue
    d, n, ic = c
    sel = ' sel' if n == 'screenshot' else ''
    sq += f'<div class="mcell{sel}"><span class="dir">{d}</span>{I(ic, 1)}<span>{n}</span></div>'
menu_items = [('screenshot', True), ('record', True), ('volume', True), ('mic mute', True), ('game mode', True), ('notifications', True), ('quit game', True), ('session', True), ('brightness', False)]
mi = ''.join(f'<div class="li{" sel" if n == "game mode" else ""}"><span class="mk">&raquo;</span><span class="chip{" on" if on else ""}">{"in" if on else "off"}</span><span class="grow">{n}</span><span class="meta">{i + 1 if on else ""}</span></div>' for i, (n, on) in enumerate(menu_items))
controls_page = f'''<div style="display: grid; grid-template-columns: minmax(0, 1.1fr) minmax(0, 1fr); gap: 0 32px;">
  <div>
    <p class="c6" style="padding: 6px 0;">chords</p>
    {brow}
    <div class="set"><span>quick save note <span class="c1">(new)</span></span>{capture}</div>
    <p style="font-size: 12px; padding-top: 10px;" class="c1">Any action a keybind can run: volume, media, screenshot, recording, game mode, mic, session, a panel. Also in Nix: programs.hecate.shell.gamepad.binds.</p>
  </div>
  <div>
    <p class="c6" style="padding: 6px 0;">shell menu over a game</p>
    <div class="list">{mi}</div>
    <p style="font-size: 12px; padding-top: 10px;" class="c1">In, in this order. Alt+&uarr;&darr; moves the selected item. Quit game and session always ask for a held A.</p>
    <p class="c6" style="padding: 14px 0 6px;">square menu</p>
    <div style="display: flex; gap: 20px; align-items: flex-start;">
      <div class="msq">{sq}</div>
      <div style="display: flex; flex-direction: column; gap: 6px; font-size: 12px; width: 140px;">
        <span class="c1">&#8601; down-left</span>
        <span class="c4" style="font-size: 16px;">screenshot</span>
        <span class="c1">enter picks from every panel and action</span>
      </div>
    </div>
  </div>
</div>'''
settings_page("PadSettingsControls.dc.html", "Settings: controls", "hecate pad bind", controls_page,
              '<span><span class="kbd">enter</span> rebind</span><span><span class="kbd">del</span> clear</span><span><span class="kbd">alt &uarr;&darr;</span> reorder</span>')
