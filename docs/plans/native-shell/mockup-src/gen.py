import sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from icons import svg, ICONS
from controller import glyph, GLYPHS, ring_glyph
import re as _re
root = sys.argv[1]

_PG = {('a','A'):['btn-a'],('b','B'):['btn-b'],('x','X'):['btn-x'],('y','Y'):['btn-y'],
       ('','LB'):['btn-lb'],('','RB'):['btn-rb'],('','LT'):['btn-lt'],('','RT'):['btn-rt'],
       ('','LB/RB'):['btn-lb','btn-rb'],('','START'):['btn-start'],('','LT/RT'):['btn-lt','btn-rt'],('','&#9776;'):['btn-menu'],
       ('','&#8592;&#8594;'):['dpad-lr'],('','&#8595;&#8593;'):['dpad-ud'],('','stick / D-pad'):['stick-l','dpad']}
_LABEL = {'btn-a':'A','btn-b':'B','btn-x':'X','btn-y':'Y','btn-lb':'LB','btn-rb':'RB','btn-lt':'LT','btn-rt':'RT',
          'btn-menu':'menu button','btn-view':'view button','btn-back':'back button','btn-start':'start button','btn-guide':'Guide','dpad-lr':'D-pad left and right',
          'dpad-ud':'D-pad up and down','stick-l':'stick','dpad':'D-pad'}
def _pg(m):
    cls = m.group(1).split(); txt = m.group(2)
    scale = 2 if 'big' in cls else 1
    if 'shell' in cls:
        g = glyph('btn-shell-360' if '360' in cls else 'btn-shell', scale, 'Back and Start' if '360' in cls else 'View and Menu')
        return f'<span class="tl">{g}{("<span>" + txt + "</span>") if txt else ""}</span>'
    if 'guide' in cls:
        rest = txt.replace('&#9673;', '').strip()
        g = glyph('btn-guide', scale, 'Guide')
        return f'<span class="tl">{g}{("<span>" + rest + "</span>") if rest else ""}</span>'
    key = next((c for c in cls if c in 'abxy'), '')
    names = _PG.get((key, txt))
    if not names: return m.group(0)
    return '<span class="tl" style="gap: 4px;">' + ''.join(glyph(n, scale, _LABEL.get(n)) for n in names) + '</span>'
def _glyphs(html):
    return _re.sub(r'<span class="pg ?([^"]*)">(.*?)</span>', _pg, html)

def page(name, title, body, w=1920, h=1080, head=''):
    body = _glyphs(body)
    html = f'''<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>{title}</title>
<script src="./support.js"></script>
<link rel="stylesheet" href="haiiro.css">
<link rel="stylesheet" href="ds/haiiro/components/bundle.css">
<link rel="stylesheet" href="pad.css">
</head>
<body>
<x-dc>
<helmet>{head}
<style>
body{{margin:0;background:#191724}}
</style>
</helmet>
{body}
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{{"$preview":{{"width":{w},"height":{h}}}}}'>
class Component extends DCLogic {{
renderVals() {{ return {{}}; }}
}}
</script>
</body>
</html>
'''
    open(os.path.join(root, name), 'w').write(html)

def pbar(crumb=None, tabs=None, bell=3, cells=3, low=False, note=None):
    I=lambda n: svg(n,1)
    left = f'<span class="c5" aria-label="hecate">&#9788;</span>'
    if crumb:
        left += f'<span class="crumb">{I(crumb[0])}<span>{crumb[1]}</span></span>'
    else:
        left += f'<span class="crumb c1">{I("home")}<span>desktop</span></span>'
    if tabs:
        left += f'<span class="pg">LB</span><span class="sm c1">{tabs}</span><span class="pg">RB</span>'
    bat = ''.join('<i class="f"></i>' if i < cells else '<i></i>' for i in range(4))
    lowc = ' low' if low else ''
    bellc = 'c2' if bell else 'c1'
    mid = f'<span class="clock">21:34</span><span class="sm c1">mon 7 dec</span>'
    if note:
        mid = f'<span class="c6">{I("bell")}</span><span class="md">{note}</span>'
    return f'''<header class="pbar2">
    <div class="side">{left}</div>
    <div class="mid">{mid}</div>
    <div class="side right">
      <span class="st">{I("volume")}<span>64</span></span>
      <span class="st">{I("wifi")}</span>
      <span class="st {bellc}">{I("bell")}<span>{bell or ""}</span></span>
      <span class="st{lowc}"><span class="pnum">1</span>{I("pad")}<span class="cells{lowc}">{bat}</span></span>
      <span class="pg shell">hold</span>
    </div>
  </header>'''
PBAR = pbar()

HINTS = lambda items: '<div class="hints">' + ''.join(f'<span><span class="pg {c}">{g}</span>{t}</span>' for c,g,t in items) + '</div>'

# 1 Controller home
page("PadHome.dc.html", "Gamepad mode: controller home", f'''<div class="scr pad" style="width: 1920px; height: 1080px;">
  {pbar(crumb=("home","controller home"))}
  <div class="veil" style="top: 64px;"></div>

  <section class="window" style="position: absolute; left: 160px; top: 128px; width: 1600px; height: 860px; display: flex; flex-direction: column;">
    <span class="section-header md">hecate: ~/pad</span>
    <div class="content" style="display: flex; flex-direction: column; gap: 28px; flex: 1 1 auto; overflow: hidden; padding: 24px 40px;">
      <div style="display: flex; align-items: center; gap: 32px;">
        <span class="pg">LB</span>
        <nav class="ptabs" aria-label="Pages"><span class="on tl">{svg("home")}home</span><span class="off tl">{svg("games")}games</span><span class="off tl">{svg("apps")}apps</span><span class="off tl">{svg("quick")}toggles</span><span class="off tl">{svg("media")}media</span></nav>
        <span class="pg">RB</span>
        <span style="flex: 1 1 auto;"></span>
        <span class="sm c1">gamepad mode &middot; any key or mouse leaves it</span>
      </div>

      <p class="lab" style="font-size: 16px;">continue</p>
      <div style="display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 32px; padding-left: 32px;">
        <div class="tile focus"><span class="dith big pine" style="height: 160px;"></span><span>Hollow Knight</span><span class="sm c1">steam &middot; 2h ago</span></div>
        <div class="tile"><span class="dith big" style="height: 160px;"></span><span>Celeste</span><span class="sm c1">steam &middot; yesterday</span></div>
        <div class="tile"><span class="dith big lo" style="height: 160px;"></span><span>Balatro</span><span class="sm c1">steam &middot; 3 days</span></div>
        <div class="tile"><span class="dith big" style="height: 160px;"></span><span>FFXIV</span><span class="sm c1">desktop &middot; 5 days</span></div>
      </div>

      <div style="display: grid; grid-template-columns: 1fr 1fr 1fr; gap: 32px; padding-left: 32px;">
        <div class="tile">
          <p class="lab tl">{svg("quick")}quick</p>
          <p><span class="chip on md">game mode</span> <span class="chip md">do not disturb</span></p>
          <p><span class="chip on md">wifi</span> <span class="chip on md">bluetooth</span></p>
        </div>
        <div class="tile">
          <p class="lab tl">{svg("media")}now playing</p>
          <p class="c7">lofi beats to relax</p>
          <p class="sm c1">spotify &middot; 1:42 / 3:10</p>
          <div class="progress_track" style="height: 12px;"><div class="progress_fill" style="width: 54%;"></div></div>
        </div>
        <div class="tile">
          <p class="lab tl">{svg("pad")}controllers</p>
          <p style="display: flex; justify-content: space-between; align-items: center;"><span>xbox one <span class="sm c1">bt</span></span><span class="cells"><i class="f"></i><i class="f"></i><i class="f"></i><i></i></span></p>
          <p style="display: flex; justify-content: space-between; align-items: center;"><span>xbox 360 <span class="sm c1">usb</span></span><span class="sm c6">wired</span></p>
        </div>
      </div>

      <div style="margin-top: auto; display: flex; justify-content: space-between; align-items: center;">
        {HINTS([("a","A","play"),("b","B","close"),("y","Y","details"),("","&#9776;","options"),("shell","","hold: square menu")])}
        <span class="sm c1">3 notifications</span>
      </div>
    </div>
  </section>
</div>''')

# 2 Launcher: typed on the real keyboard (no on-screen keyboard, David 2026-12-07)
page("PadLauncher.dc.html", "Gamepad mode: launcher", f'''<div class="scr pad" style="width: 1920px; height: 1080px;">
  {pbar(crumb=("search","launcher"))}
  <div class="veil heavy" style="top: 64px;"></div>

  <section class="window" style="position: absolute; left: 400px; top: 128px; width: 1120px; display: flex; flex-direction: column;">
    <span class="section-header md">hecate: ~/launch</span>
    <div class="content" style="display: flex; flex-direction: column; gap: 20px; padding: 24px 32px;">
      <div class="pfield focus"><span style="white-space: pre;"><span class="c2">@</span> <span class="c6">~</span> <span class="c4">&raquo;</span> stea</span><span class="caret"></span><span style="flex: 1 1 auto;"></span><span class="kbd md">keyboard</span></div>
      <div class="list" style="gap: 4px;">
        <div class="prow"><span class="ic c5">{svg("apps",1)}</span><span class="grow">Steam</span><span class="meta">app &middot; on the desktop</span></div>
        <div class="prow"><span class="ic c3">{svg("games",1)}</span><span class="grow">Steam in gamescope</span><span class="meta">hecate-steam &middot; big screen</span></div>
        <div class="prow"><span class="ic c3">{svg("games",1)}</span><span class="grow">Saltwind</span><span class="meta">game &middot; steam</span></div>
        <div class="prow"><span class="ic">{svg("settings",1)}</span><span class="grow">steam settings</span><span class="meta">steam://settings</span></div>
      </div>
      <div class="hints"><span><span class="kbd md">type</span>search</span><span><span class="kbd md">enter</span>open the first</span><span><span class="pg">&#8595;&#8593;</span>results</span><span><span class="pg b">B</span>leave the field</span></div>
    </div>
  </section>
  <div style="position: absolute; left: 400px; bottom: 48px; width: 1120px; display: flex; flex-direction: column; gap: 12px;">
    <p class="c4 md">No on-screen keyboard. The launcher opens with the caret in its search field (A puts it back there); you type on the real keyboard and the shell stays in gamepad mode, because the keys go to its own field.</p>
    <p class="sm c1">Enter opens the first result, D-pad down moves into the list, Escape or B leaves the field. A key pressed anywhere else, or the mouse, leaves gamepad mode.</p>
  </div>
</div>''')

# 3 Quick panel simplified
page("PadQuick.dc.html", "Gamepad mode: quick panel", f'''<div class="scr pad" style="width: 1920px; height: 1080px;">
  {pbar(crumb=("quick","quick"))}

  <section class="window" style="position: absolute; right: 48px; top: 112px; width: 720px; height: 920px; display: flex; flex-direction: column;">
    <span class="section-header md">hecate: ~/quick</span>
    <div class="content" style="display: flex; flex-direction: column; gap: 8px; flex: 1 1 auto; overflow: hidden; padding: 24px 32px;">
      <div class="prow"><span class="ic">{svg("wifi")}</span><span class="grow">wifi</span><span class="c6">home-5g</span><span class="chip on md">on</span></div>
      <div class="prow"><span class="ic">{svg("bluetooth")}</span><span class="grow">bluetooth</span><span class="c6">2 devices</span><span class="chip on md">on</span></div>
      <div class="prow focus"><span class="ic">{svg("gamemode")}</span><span class="grow">game mode</span><span class="chip md">off</span></div>
      <div class="prow"><span class="ic">{svg("bell")}</span><span class="grow">do not disturb</span><span class="chip md">off</span></div>
      <div class="prow"><span class="ic">{svg("mic")}</span><span class="grow">mic</span><span class="chip on md">live</span></div>
      <div class="hr"></div>
      <div style="padding: 12px 20px; display: flex; flex-direction: column; gap: 12px;">
        <div class="progress_head md"><span>volume <span class="c1 sm">speakers</span></span><span class="progress_num">64</span></div>
        <div style="display: flex; align-items: center; gap: 16px;"><span class="pg">LT</span><div class="pslider" style="flex: 1 1 auto;"><div class="fill" style="width: 64%;"></div><span class="thumb" style="left: calc(64% - 6px);"></span></div><span class="pg">RT</span></div>
      </div>
      <div style="padding: 12px 20px; display: flex; flex-direction: column; gap: 12px;">
        <div class="progress_head md"><span>brightness</span><span class="progress_num">45</span></div>
        <div style="display: flex; align-items: center; gap: 16px;"><span class="pg">LT</span><div class="pslider" style="flex: 1 1 auto;"><div class="fill" style="width: 45%;"></div><span class="thumb" style="left: calc(45% - 6px);"></span></div><span class="pg">RT</span></div>
      </div>
      <div style="margin-top: auto;">{HINTS([("a","A","toggle"),("b","B","back"),("","LT/RT","adjust"),("x","X","open list")])}</div>
    </div>
  </section>

  <div style="position: absolute; left: 80px; top: 160px; width: 900px; display: flex; flex-direction: column; gap: 24px;">
    <p class="disp" style="font-size: 96px;">quick, by pad</p>
    <p class="c4 md">The desktop quick panel is a grid of small chips, three sliders, notifications and a calendar. With a pad it becomes one column of 64px rows. Sliders move with the triggers while focused. Notifications and the calendar leave this panel: notifications get their own cell in the square menu, the calendar stays a desktop thing.</p>
    <p class="c1 md">X on a toggle with a list (wifi, bluetooth) opens that list in place, as long-press does on the desktop.</p>
  </div>
</div>''')

# 4 Session + notifications
page("PadSession.dc.html", "Gamepad mode: session menu and notifications", f'''<div class="scr pad" style="width: 1920px; height: 1080px;">
  {pbar(crumb=("power","session"))}
  <div class="veil heavy" style="top: 64px;"></div>

  <section class="window" style="position: absolute; left: 120px; top: 160px; width: 760px;">
    <span class="section-header md">hecate: ~/session</span>
    <div class="content" style="display: flex; flex-direction: column; gap: 6px; padding: 24px 32px;">
      <p class="c4 md" style="margin-bottom: 16px;">The computer hums. It seems to be giving you a choice.</p>
      <div class="prow"><span class="ic">{svg("sleep")}</span><span class="grow">sleep</span></div>
      <div class="prow focus"><span class="ic c3">{svg("reboot")}</span><span class="grow c3">reboot</span>{ring_glyph(0.42, 'reboot', 1, label='A held, 0.4 of 1 s')}</div>
      <div class="prow"><span class="ic c2">{svg("power")}</span><span class="grow c2">shut down</span></div>
      <div class="prow"><span class="ic">{svg("logout")}</span><span class="grow">log out</span></div>
      <div class="prow"><span class="ic c7">{svg("apps")}</span><span class="grow c7">boot windows</span><span class="meta">asks for your password</span></div>
      <div style="margin-top: 20px;">{HINTS([("a","A","hold to confirm"),("b","B","cancel")])}</div>
      <p class="sm c1">Reboot and shut down need A held for one second, so a stray press can't do it: the ring round the A fills in 24 steps in the action's ink, then the pad rumbles once.</p>
    </div>
  </section>

  <section class="window" style="position: absolute; left: 1000px; top: 160px; width: 800px; height: 760px; display: flex; flex-direction: column;">
    <span class="section-header md">notifications <span class="badge">3</span></span>
    <div class="content" style="display: flex; flex-direction: column; gap: 16px; padding: 24px 32px; flex: 1 1 auto;">
      <div class="tile focus" style="margin-left: 32px;">
        <p style="display: flex; justify-content: space-between;"><span class="c6">discord</span><span class="sm c1">2m</span></p>
        <p class="md"><span class="c5">Kuro</span>: are we still on for tonight?</p>
        <p class="sm c1">A open &middot; X dismiss</p>
      </div>
      <div class="tile" style="margin-left: 32px;">
        <p style="display: flex; justify-content: space-between;"><span class="c6">cakeos</span><span class="sm c1">40m</span></p>
        <p class="md">3 updates on main</p>
      </div>
      <div class="tile" style="margin-left: 32px;">
        <p style="display: flex; justify-content: space-between;"><span class="c6">screenshot</span><span class="sm c1">1h</span></p>
        <p class="md c7">2026-12-07_11-02.png</p>
      </div>
      <div style="margin-top: auto;">{HINTS([("a","A","open"),("x","X","dismiss"),("y","Y","clear all"),("b","B","back")])}</div>
    </div>
  </section>
</div>''')

# 5 Controller menu over a game
page("PadGameMenu.dc.html", "Over a game: shell menu", f'''<div class="scr pad" style="width: 1920px; height: 1080px; background: #12101b;">
  <div class="game"><span class="gl">a fullscreen game that holds the pad (detected) &middot; no bar, no gamepad mode</span></div>

  <section class="window" style="position: absolute; left: 64px; top: 64px; width: 560px;">
    <span class="section-header md">shell menu</span>
    <div class="content" style="display: flex; flex-direction: column; gap: 4px; padding: 20px 24px;">
      <p class="sm c1" style="margin-bottom: 8px;">Hollow Knight &middot; 1h 12m &middot; pad held by the game</p>
      <div class="prow focus"><span class="ic">{svg("screenshot")}</span><span class="grow">screenshot</span><span class="chord">{glyph("btn-shell",1,"View and Menu")}+{glyph("btn-rb",1,"RB")}</span></div>
      <div class="prow"><span class="ic c2">{svg("record")}</span><span class="grow">record last 30 s</span><span class="chord">{glyph("btn-shell",1,"View and Menu")}+{glyph("btn-lb",1,"LB")}</span></div>
      <div class="prow"><span class="ic">{svg("volume")}</span><span class="grow">volume <span class="c6">64</span></span><span class="chord">{glyph("btn-shell",1,"View and Menu")}+{glyph("dpad-ud",1,"D-pad up and down")}</span></div>
      <div class="prow"><span class="ic">{svg("mic")}</span><span class="grow">mute mic</span><span class="chord">{glyph("btn-shell",1,"View and Menu")}+{glyph("btn-y",1,"Y")}</span></div>
      <div class="prow"><span class="ic c3">{svg("gamemode")}</span><span class="grow">game mode <span class="c6">on</span></span></div>
      <div class="prow"><span class="ic c3">{svg("bell")}</span><span class="grow">notifications <span class="c6">3</span></span></div>
      <div class="prow"><span class="ic c2">{svg("power")}</span><span class="grow c2">quit game</span><span class="meta">hold</span>{ring_glyph(0, 'danger', 1, label='hold A')}</div>
      <div class="prow"><span class="ic">{svg("logout")}</span><span class="grow">session</span></div>
      <div class="hr"></div>
      <p class="sm c1">your picks, in your order &middot; Settings &rsaquo; gamepad</p>
      <div style="margin-top: 8px;">{HINTS([("a","A","do it"),("b","B","back to game")])}</div>
    </div>
  </section>

  <section class="window foam" style="position: absolute; right: 64px; top: 64px; width: 460px;">
    <span class="section-header md c6">saved</span>
    <div class="content" style="display: flex; gap: 16px; align-items: center; padding: 16px 20px;">
      <span class="dith pine" style="width: 96px; height: 56px;"></span>
      <div><p class="md">screenshot</p><p class="sm c1 tl" style="gap: 6px;">{glyph("btn-shell",1,"View and Menu")}+{glyph("btn-rb",1,"RB")}<span>&middot; ~/pictures/screenshots</span></p></div>
    </div>
  </section>

  <section class="window" style="position: absolute; right: 64px; top: 220px; width: 460px;">
    <span class="section-header md">volume</span>
    <div class="content" style="display: flex; gap: 16px; align-items: center; padding: 16px 20px;">
      <span class="md">vol</span><div class="pslider" style="flex: 1 1 auto;"><div class="fill" style="width: 69%;"></div></div><span class="md c6">69</span>
    </div>
  </section>

  <div style="position: absolute; left: 64px; bottom: 120px; width: 1100px; display: flex; flex-direction: column; gap: 16px;">
    <p class="c4 md">While a game uses the pad there is no gamepad mode, only this menu. View and Menu pressed together open it, and the shell holds the pad until B; the game sees nothing more. Chords (View + Menu + RB) work without opening it and show a small toast top right. The Guide button stays Steam&rsquo;s.</p>
  </div>
</div>''')

# 6 Mode switch + window picker
page("PadSwitch.dc.html", "Entering and leaving gamepad mode", f'''<div class="scr pad" style="width: 1920px; height: 1080px;">
  {pbar()}

  <section class="window foam" style="position: absolute; left: 50%; top: 104px; transform: translateX(-50%); width: 760px;">
    <span class="section-header md c6">gamepad mode</span>
    <div class="content" style="display: flex; gap: 20px; align-items: center; padding: 16px 24px;">
      <span class="c6">{svg("pad",2)}</span>
      <div><p class="md">xbox one controller connected</p><p class="sm c1">the shell follows the pad until you touch the keyboard or mouse</p></div>
    </div>
  </section>

  <section class="window" style="position: absolute; left: 160px; top: 300px; width: 1600px;">
    <span class="section-header md">hecate: ~/windows</span>
    <div class="content" style="display: flex; flex-direction: column; gap: 24px; padding: 32px 40px;">
      <div style="display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 32px; padding-left: 32px;">
        <div class="tile"><span class="dith big lo" style="height: 200px;"></span><span>kitty</span><span class="sm c1">~/src/hecate</span></div>
        <div class="tile focus"><span class="dith big pine" style="height: 200px;"></span><span>zen</span><span class="sm c1">haiiro design system</span></div>
        <div class="tile"><span class="dith big" style="height: 200px;"></span><span>spotify</span><span class="sm c1">lofi beats</span></div>
        <div class="tile"><span class="dith big lo" style="height: 200px;"></span><span>dolphin</span><span class="sm c1">~/Downloads</span></div>
      </div>
      {HINTS([("a","A","focus"),("x","X","close window"),("b","B","back"),("","&#8592;&#8594;","pick")])}
    </div>
  </section>

  <div style="position: absolute; left: 160px; top: 760px; width: 1600px; display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 40px;">
    <div><p class="lab" style="font-size: 16px;">enters</p><p class="md">any pad input while no game holds the pad</p></div>
    <div><p class="lab" style="font-size: 16px;">leaves</p><p class="md">any key or mouse movement; or a game opens the pad</p></div>
    <div><p class="lab" style="font-size: 16px;">window picker</p><p class="md">the square menu&rsquo;s left cell. Drawn by hecate, like the overview; live previews</p></div>
  </div>
</div>''')

# 7 Square menu with icons
cells=[("&#8598;","media","now playing","media"),("&#8593;","launcher","search","search"),("&#8599;","quick","toggles","quick"),
       ("&#8592;","windows","picker","windows"),None,("&#8594;","notifications","3 new","bell"),
       ("&#8601;","screenshot","region","screenshot"),("&#8595;","home","controller","home"),("&#8600;","session","power","power")]
grid=''
for c in cells:
    if c is None:
        grid+=f'<div class="hub">{glyph("btn-shell",2,"View and Menu")}<span>release: open</span><span>back to centre: cancel</span></div>'
        continue
    d,n,k,ic=c
    f=' focus' if n=='quick' else ''
    grid+=f'<div class="cell{f}"><span class="dir">{d}</span>{svg(ic,3)}<span>{n}</span><span class="key">{k}</span></div>'
page("PadRadial.dc.html","Gamepad mode: square menu (hold View + Menu)",f'''<div class="scr pad" style="width: 1920px; height: 1080px;">
  {pbar()}
  <div class="veil" style="top: 64px;"></div>

  <section class="window" style="position: absolute; left: 50%; top: 50%; transform: translate(-50%, -46%); padding: 24px;">
    <span class="section-header md">hecate: ~/summon</span>
    <div class="content" style="padding: 24px;">
      <div class="sq" aria-label="Square menu">{grid}</div>
    </div>
  </section>

  <div style="position: absolute; left: 80px; top: 200px; width: 460px; display: flex; flex-direction: column; gap: 28px;">
    <p class="disp" style="font-size: 96px;">square menu</p>
    <p class="c4 md">The radial menu, made square. Hold View and Menu together and it appears around the middle of the screen; tilt either stick (or press the D-pad) towards a cell, let go, and that panel opens.</p>
    <div style="display: flex; gap: 20px; align-items: center;">
      <span class="stick"><i style="right: 6px; top: 6px;"></i></span>
      <span class="md c1">stick up-right picks <span class="c4">quick</span></span>
    </div>
  </div>

  <div style="position: absolute; right: 80px; top: 200px; width: 460px; display: flex; flex-direction: column; gap: 20px;">
    <p class="lab" style="font-size: 16px;">rules</p>
    <p class="md">Eight cells, eight directions; the centre cancels.</p>
    <p class="md">Cells are yours: Settings &rsaquo; gamepad sets what each direction opens (any panel or action).</p>
    <p class="md">Tap View + Menu: controller home. Hold (250 ms): this. Over a game: the shell menu instead.</p>
    <p class="md c1">On a 360 the same pair is Back + Start. With gamepad.button = "guide" the Guide button does all of this instead.</p>
    <p class="md c1">A quick flick-and-release works without looking: the cell is chosen by direction, not by focus.</p>
  </div>

  <div style="position: absolute; left: 50%; bottom: 40px; transform: translateX(-50%);">{HINTS([("shell","","hold"),("","stick / D-pad","point"),("shell","","release to open"),("b","B","cancel")])}</div>
</div>''')

# 8 Icon sheet
names=[("home","controller home"),("search","launcher"),("quick","quick panel"),("bell","notifications"),("media","media"),("windows","window picker"),
       ("screenshot","screenshot"),("record","record"),("power","shut down / quit"),("sleep","sleep"),("reboot","reboot"),("logout","log out"),
       ("games","games"),("apps","apps"),("settings","settings"),("pad","controller"),("gamemode","game mode"),("volume","volume"),
       ("wifi","wifi"),("bluetooth","bluetooth"),("mic","mic"),("back","back"),("check","on / done")]
cellsh=''
inks=['','c6','c4','c3','c7','c5']
for i,(n,label) in enumerate(names):
    ink=inks[i%len(inks)] if i<6 else ''
    cellsh+=f'<div class="icell"><div class="row"><span class="grid16" style="padding: 0;">{svg(n,3)}</span><span>{svg(n,2)}</span><span>{svg(n,1)}</span><span>{svg(n,2,False)}</span></div><span class="nm">{label} <span class="c1">&middot; {n}</span></span></div>'
page("PadIcons.dc.html","haiiro pad icons",f'''<div class="scr pad" style="width: 1920px; height: 1240px; background: var(--color-base);">
  <div style="position: absolute; left: 64px; top: 48px; right: 64px; display: flex; flex-direction: column; gap: 32px;">
    <div style="display: flex; align-items: baseline; gap: 40px;">
      <p class="disp" style="font-size: 96px;">pad icons</p>
      <p class="md c4">24 &times; 24 pixel icons: the outline in the ink the element already uses, and a dithered shade in one accent ink inside the main shape, kept one pixel off the outline. Shown at 1&times; (24, rows and the bar), 2&times; (48) and 3&times; (72, the square menu), never in between. Last column: without the shade, for small or disabled states.</p>
    </div>
    <div class="isheet">{cellsh}</div>
    <div style="display: flex; gap: 48px; align-items: center;">
      <span class="lab" style="font-size: 16px;">in use</span>
      <span class="st md">{svg("volume")}<span>64</span></span>
      <span class="st md c2">{svg("bell")}<span>3</span></span>
      <span class="st md c3">{svg("gamemode")}<span>game mode</span></span>
      <span class="st md c6">{svg("check")}<span>saved</span></span>
      <span class="st md c7">{svg("media")}<span>lofi</span></span>
      <span class="st md c2">{svg("record")}<span>rec 0:30</span></span>
    </div>
    <p class="sm c1">Outlines are pixelarticons by Gerrit Halfmann (MIT, credited in the kit), except bluetooth and record, drawn to match. Shades: 2&times;2 checker, the haiiro dither, one accent per icon; record&rsquo;s dot is solid because it means live. The kit ships them as bitmaps generated from these maps.</p>
  </div>
</div>''', h=1240)

# 9 Bar redesign
def strip(label, html, note):
    return f'<div style="display: flex; flex-direction: column; gap: 12px;"><p class="lab" style="font-size: 16px;">{label}</p><div style="border: 2px solid var(--ink-hairline);">{html}</div><p class="sm c1">{note}</p></div>'
desk_bar='''<header class="hbar" style="width: 100%;"><div class="grp" style="flex: 1 1 0; min-width: 0;"><span class="c5">&#9788;</span><nav class="ws" aria-label="Workspaces"><span>1</span><span class="on">2</span><span>3</span><span class="urgent">4</span><span class="empty">5</span></nav><span class="c1">&raquo;</span><span style="color: var(--color-subtle);">kitty: ~/src/hecate</span></div><div class="grp"><span>21:34</span><span class="c1">mon 7 dec</span></div><div class="grp" style="flex: 1 1 0; min-width: 0; justify-content: flex-end;"><span class="c7">&#9834; lofi</span><span class="c3">&#8593;3</span><span>us</span><span>vol <span class="c6">64</span></span><span>wlan <span class="c6">72</span></span><span class="ink c2" style="padding: 0 1ch;">3</span></div></header>'''
page("PadBar.dc.html","Gamepad mode: the bar",f'''<div class="scr pad" style="width: 1920px; height: 1240px; background: var(--color-base);">
  <div style="position: absolute; left: 64px; top: 48px; right: 64px; display: flex; flex-direction: column; gap: 36px;">
    <div style="display: flex; align-items: baseline; gap: 40px;">
      <p class="disp" style="font-size: 96px;">the pad bar</p>
      <p class="md c4">In gamepad mode the 40px text bar becomes 64px with icons: where you are on the left, the clock in the middle, status on the right with each pad last. Workspaces, the window title, the tray and the keyboard layout go: a pad can't act on them.</p>
    </div>
    {strip("desktop bar (keyboard and mouse, unchanged)", desk_bar, "For comparison. Any key or mouse movement brings this back.")}
    {strip("gamepad mode, on the desktop", pbar(), "Nothing open: the crumb says desktop. The shell button (View + Menu; Back + Start on a 360) is the only hint the bar keeps.")}
    {strip("a panel open", pbar(crumb=("home","controller home"), tabs="home &middot; games &middot; apps"), "The crumb names the panel; LB / RB and the page names show when the panel has pages.")}
    {strip("a notification arrives", pbar(note="Kuro: are we still on for tonight?", bell=4), "The middle shows it for 4 s instead of the clock, then the bell counts it. The square menu&rsquo;s bell cell opens the list.")}
    {strip("pad battery low", pbar(cells=1, low=True), "The pad's cells turn love under 20 %; with two pads each gets its player number and its own cells.")}
    <div style="display: flex; gap: 48px;">
      <p class="sm c1" style="flex: 1 1 0;">Height 64px, IBM 8&times;16 at 24px for text and 32px for the clock, icons at 2&times; (32px). Same surface, same 3px overlay rule under it as the desktop bar.</p>
      <p class="sm c1" style="flex: 1 1 0;">Over a game neither bar shows; chord toasts appear top right instead (see the shell menu board).</p>
    </div>
  </div>
</div>''', h=1240)

# 10 Controller glyphs
groups=[("face buttons",["btn-a","btn-b","btn-x","btn-y"]),("shoulders",["btn-lb","btn-rb","btn-lt","btn-rt"]),
        ("d-pad",["dpad","dpad-up","dpad-down","dpad-left","dpad-right","dpad-ud","dpad-lr"]),
        ("sticks and centre",["stick-l","stick-r","btn-view","btn-menu","btn-guide"]),
        ("360 centre and the shell button",["btn-back","btn-start","btn-shell","btn-shell-360"])]
secs=''
for title,names in groups:
    cells=''.join(f'<div class="icell"><div class="row">{glyph(n,3)}{glyph(n,2)}{glyph(n,1)}</div><span class="nm">{n}</span></div>' for n in names)
    secs+=f'<div style="display: flex; flex-direction: column; gap: 12px;"><p class="lab" style="font-size: 16px;">{title}</p><div style="display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); gap: 16px;">{cells}</div></div>'
page("PadButtons.dc.html","haiiro controller glyphs",f'''<div class="scr pad" style="width: 1920px; height: 1440px; background: var(--color-base);">
  <div style="position: absolute; left: 64px; top: 48px; right: 64px; display: flex; flex-direction: column; gap: 28px;">
    <div style="display: flex; align-items: baseline; gap: 40px;">
      <p class="disp" style="font-size: 96px;">buttons</p>
      <p class="md c4">The controller&rsquo;s own buttons as 24 &times; 24 pixel glyphs, for every hint in gamepad mode. Face buttons are solid discs in their haiiro ink with the letter cut out (A foam, B love, X pine, Y gold); the rest are in the text ink. Same sizes as the icons: 24, 48, 72.</p>
    </div>
    {secs}
    <div style="display: flex; gap: 48px; align-items: center;">
      <span class="lab" style="font-size: 16px;">in a hint strip</span>
      {HINTS([("a","A","play"),("b","B","close"),("x","X","sort"),("y","Y","details"),("","LB/RB","pages"),("","LT/RT","adjust"),("","&#9776;","options"),("shell","","hold: square menu")])}
    </div>
    <div style="display: flex; gap: 48px; align-items: center;">
      <span class="lab" style="font-size: 16px;">the same, on a 360</span>
      {HINTS([("a","A","play"),("b","B","close"),("x","X","sort"),("y","Y","details"),("","LB/RB","pages"),("","LT/RT","adjust"),("","START","options"),("shell 360","","hold: square menu")])}
    </div>
    <p class="sm c1">Drawn here, no third-party art. Hints follow the pad in use: a 360 shows Back and Start where a One shows View and Menu. The shell button is the pair pressed together, so it gets one glyph of its own. Guide is a plain ring with a diamond rather than any console maker&rsquo;s logo, and shows only when gamepad.button = &quot;guide&quot;. The D-pad variants fill the arm that does something on that screen.</p>
  </div>
</div>''', h=1440)
