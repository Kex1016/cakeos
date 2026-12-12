# Wisp, the process monitor: btop's layout drawn with the shell's meters, a process tree with
# actions, and the small overlay over a game.
from kit import *
from b_satchel import WIN
from b_services import foot_note, COL, PX, content

def box(title, right, inner, style=''):
    return f'<div class="box" style="{style}"><span class="bt">{title}</span><span class="br">{right}</span>{inner}</div>'
def kv(k, v, ink=''): return f'<span style="display: flex; justify-content: space-between; gap: 2ch;"><span class="sub">{k}</span><span class="{ink}">{v}</span></span>'
def meter(name, pct, val, ink='', w=None, lw=5):
    return f'<span style="display: flex; align-items: center; gap: 1ch; white-space: nowrap;"><span class="sub" style="width: {lw}ch;">{name}</span>{bar8(pct, ink, w)}<span style="margin-left: auto;">{val}</span></span>'
def sl(mode, left, right, pos, cls=''):
    return f'<div class="sline"><span class="mode {cls}">{mode}</span>{left}<span class="push"></span>{right}<span>{pos}</span></div>'
TABS = '<nav class="tabs" aria-label="Views"><span class="on"><b>1</b>overview</span><span><b>2</b>processes</span></nav>'
TABS2 = '<nav class="tabs" aria-label="Views"><span><b>1</b>overview</span><span class="on"><b>2</b>processes</span></nav>'
def head(cmd, tabs):
    return f'<div class="pline"><span class="c2">@</span><span class="c6">universe</span><span class="c4">&raquo;</span><span class="c3">{cmd}</span><span class="sub">up 3 d 04:12 &middot; load 2.41 1.98 1.60</span>{tabs}</div>'

LOADS = [38, 71, 22, 64, 18, 45, 93, 27, 31, 12, 55, 40, 9, 26, 61, 34]
def ink_for(p): return 'love' if p >= 90 else ('gold' if p >= 70 else '')
PROCS = [('5120', 'deepwell.x86_64', 'cakes', '41.2', '5.2 G', '96', 'app-steam'), ('2210', 'zen', 'cakes', '6.8', '3.1 G', '2', 'app-zen'),
         ('1404', 'hecate', 'cakes', '2.9', '212 M', '4', 'hecate'), ('4412', 'kitty', 'cakes', '1.1', '96 M', '0', 'app-kitty'),
         ('1466', 'hecate-shell', 'cakes', '0.8', '148 M', '1', 'hecate-shell'), ('1390', 'pipewire', 'cakes', '0.6', '31 M', '', 'pipewire'),
         ('901', 'tailscaled', 'root', '0.2', '44 M', '', 'tailscaled')]

def overview():
    cores = ''.join(f'<span><span class="sub" style="width: 2ch; text-align: right;">{i}</span>{bar8(p, ink_for(p))}<span style="width: 4ch; text-align: right;" class="{"c2" if p >= 90 else ("c3" if p >= 70 else "")}">{p}%</span></span>' for i, p in enumerate(LOADS))
    cpu = box('cpu', '16 threads &middot; 4.6 GHz &middot; pressure 1.2%', f'''<div style="display: grid; grid-template-columns: minmax(0, 1fr) 420px; gap: 24px; align-items: end;">
        <div style="{COL} gap: 6px;"><p style="display: flex; gap: 3ch; align-items: baseline;"><span style="font-size: 32px; line-height: 1;">38%</span><span class="sub">temp</span><span class="c3">61&deg;</span><span class="sub">fan</span><span>1180 rpm</span><span class="sub">power</span><span>54 W</span><span class="sub" style="margin-left: auto;">last 4 min</span></p>
        {graph(wave(3, 215, .38, .5, .35), 860, 104, 'foam')}</div>
        <div class="cores">{cores}</div></div>''')
    mem = box('memory', '32 GiB', f'''<div style="{COL} gap: 6px;">{meter('ram', 44, '14.2 G')}{meter('cache', 31, '9.9 G', 'iris')}{meter('swap', 3, '0.2 / 8 G')}{meter('zram', 12, '1.9 G &rarr; 0.5 G', 'foam')}
        {graph(wave(7, 100, .44, .1), 400, 48, 'iris')}</div>''')
    gpu = box('gpu', 'RX 7600 &middot; amdgpu', f'''<div style="{COL} gap: 6px;">{meter('busy', 96, '96%', 'love')}{meter('vram', 76, '6.1 / 8 G', 'gold')}
        <span style="display: flex; gap: 3ch;"><span class="sub">temp</span><span class="c3">72&deg;</span><span class="sub">power</span><span>148 W</span><span class="sub">clock</span><span>2.5 GHz</span></span>
        <span style="display: flex; gap: 3ch;"><span class="sub">top</span><span>deepwell <span class="c2">94%</span></span><span>hecate 4%</span><span>zen 2%</span></span>
        {graph(wave(11, 100, .86, .2), 400, 48, 'love')}</div>''')
    net = box('network', 'wlan0 &middot; home-5g', f'''<div style="{COL} gap: 6px;"><span style="display: flex; justify-content: space-between;"><span><span class="c6">&darr;</span> 4.2 MiB/s</span><span class="sub">peak 11.8 &middot; total 3.1 G</span></span>
        {graph(wave(5, 100, .3, .6, .4), 400, 40, 'foam')}
        <span style="display: flex; justify-content: space-between;"><span><span class="c7">&uarr;</span> 310 KiB/s</span><span class="sub">peak 2.4 M &middot; total 412 M</span></span>
        {graph(wave(9, 100, .12, .2, .3), 400, 28, 'iris')}
        <span style="display: flex; gap: 3ch;"><span class="sub">tailscale0</span><span>&darr; 12 K &uarr; 8 K</span><span class="sub" style="margin-left: auto;">192.168.1.24</span></span></div>''')
    disks = box('disks', 'io pressure 0.4%', f'''<div style="{COL} gap: 6px;">
        {meter('/', 61, '568 / 931 G', lw=8)}<span class="note" style="padding-left: 9ch;">nvme0n1 &middot; btrfs &middot; r 12 M/s &middot; w 48 M/s &middot; 41&deg;</span>
        {meter('games', 78, '1.4 / 1.8 T', 'gold', lw=8)}<span class="note" style="padding-left: 9ch;">nvme1n1 &middot; ext4 &middot; r 210 M/s &middot; w 0 &middot; 46&deg;</span>
        {meter('SANDISK', 17, '5 / 29 G', lw=8)}<span class="note" style="padding-left: 9ch;">sda1 &middot; exfat &middot; idle</span></div>''')
    cols = '7ch minmax(0, 1fr) 7ch 6ch 7ch 5ch 14ch'
    rows = f'<div class="tr h" style="--cols: {cols};"><span class="r">pid</span><span>name</span><span>user</span><span class="r by">cpu &darr;</span><span class="r">mem</span><span class="r">gpu</span><span>unit</span></div>'
    for k, (pid, name, user, c, m, g, unit) in enumerate(PROCS):
        rows += f'<div class="tr{" cur" if k == 0 else ""}" style="--cols: {cols};"><span class="r sub">{pid}</span><span>{name}</span><span class="{"c3" if user == "root" else "sub"}">{user}</span><span class="r {"c3" if float(c) > 30 else ""}">{c}</span><span class="r">{m}</span><span class="r">{g}</span><span class="sub">{unit}</span></div>'
    procs = box('processes', f'312 &middot; 4 running &middot; {kbd("2")} for all of them', rows, 'padding: 12px 4px 6px;')
    body = f'''<div class="body" style="gap: 0;">{head('wisp', TABS)}
        <div style="flex: 1 1 auto; min-height: 0; {COL} gap: 20px; padding: 16px 0 8px; border-top: 1px solid var(--ink-hairline); border-bottom: 1px solid var(--ink-hairline);">
          {cpu}
          <div style="display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 16px;">{mem}{gpu}{net}</div>
          <div style="display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 2fr); gap: 16px; flex: 1 1 auto;">{disks}{procs}</div>
        </div>
        {sl('NOR', '<span>every 1 s</span><span class="sub">gold from 70%, love from 90%, as in the bar&rsquo;s meters</span>', f'<span class="sub">{kbd("b")} hide a box &middot; {kbd("g")} game overlay &middot; {kbd("~")} keys</span>', '')}</div>'''
    page('WispOverview', 'Wisp: overview', bar('wisp: universe') + win('wisp: universe', body, WIN, 'app') +
         foot_note('btop&rsquo;s layout in haiiro. Bars, thresholds and graph cells are the shell&rsquo;s meters, so a number means the same here, in the bar&rsquo;s window and on the desktop widgets. Sampled only while the window is open.'))

def processes():
    cols = '7ch minmax(0, 1fr) 6ch 6ch 7ch 5ch 9ch 4ch'
    def r(pid, name, user, c, m, g, io, ni, cls='', ind=0, mark=''):
        pad_ = '<span class="sub">' + ('&#9474; ' * (ind - 1) + ('&#9500;&#9472; ' if ind else '')) + '</span>'
        return f'<div class="tr {cls}" style="--cols: {cols};"><span class="r sub">{pid}</span><span>{pad_}{mark}{name}</span><span class="{"c3" if user == "root" else "sub"}">{user}</span><span class="r">{c}</span><span class="r">{m}</span><span class="r">{g}</span><span class="r sub">{io}</span><span class="r">{ni}</span></div>'
    U = lambda n: f'<span class="c6">&#9662; {n}</span>'
    rows = f'<div class="tr h" style="--cols: {cols};"><span class="r">pid</span><span>unit &rsaquo; process</span><span>user</span><span class="r by">cpu &darr;</span><span class="r">mem</span><span class="r">gpu</span><span class="r">io</span><span class="r">ni</span></div>'
    rows += ''.join([
        r('', U('app-steam.scope'), 'cakes', '42.0', '6.1 G', '96', '210 M/s', ''),
        r('4980', 'steam', 'cakes', '0.6', '612 M', '', '', '0', ind=1),
        r('5088', 'reaper', 'cakes', '0.0', '2 M', '', '', '0', ind=1),
        r('5120', 'deepwell.x86_64', 'cakes', '41.2', '5.2 G', '96', '210 M/s', '-4', 'cur', 2),
        r('5131', 'gamescope-wl', 'cakes', '0.2', '48 M', '', '', '0', ind=2),
        r('', U('app-zen.scope'), 'cakes', '6.8', '3.1 G', '2', '1 M/s', ''),
        r('2210', 'zen', 'cakes', '2.1', '690 M', '2', '', '0', ind=1),
        r('2301', 'zen <span class="sub">web content &times;14</span>', 'cakes', '4.7', '2.4 G', '', '', '0', ind=1),
        r('', U('hecate.service'), 'cakes', '2.9', '212 M', '4', '', ''),
        r('1404', 'hecate', 'cakes', '2.9', '212 M', '4', '', '-10', ind=1),
        r('', '<span class="c6">&#9656; hecate-shell.service</span> <span class="sub">4</span>', 'cakes', '0.8', '148 M', '1', '', ''),
        r('', '<span class="c6">&#9656; app-kitty.scope</span> <span class="sub">3</span>', 'cakes', '1.1', '96 M', '', '', ''),
        r('', '<span class="c6">&#9656; pipewire.service</span> <span class="sub">2</span>', 'cakes', '0.6', '31 M', '', '', ''),
        r('', '<span class="c6">&#9656; memento.service</span> <span class="sub">1</span>', 'cakes', '0.4', '120 M', '3', '4 M/s', ''),
        r('', '<span class="c3">&#9656; tailscaled.service</span> <span class="sub">1</span>', 'root', '0.2', '44 M', '', '', ''),
        r('', '<span class="c3">&#9656; system.slice</span> <span class="sub">41 more</span>', 'root', '0.4', '1.2 G', '', '', ''),
    ])
    det = f'''<div style="{COL} gap: 6px; padding: 6px 12px;">
        <p style="display: flex; align-items: center; gap: 10px;">{ft('executable', 32)}<span>deepwell.x86_64<br><span class="note">pid 5120 &middot; running &middot; started 20:02 &middot; 1 h 32 min</span></span></p>
        <dl class="kvs" style="margin: 0;">
        <dt class="h">where it runs</dt>
        <dt>unit</dt><dd class="c6">app-steam.scope</dd>
        <dt>parent</dt><dd>reaper <span class="sub">5088</span></dd>
        <dt>command</dt><dd>./deepwell.x86_64 -fullscreen -vulkan</dd>
        <dt>folder</dt><dd class="c6">/mnt/games/library/common/Deepwell</dd>
        <dt class="h">what it takes</dt>
        <dt>cpu</dt><dd>41.2% <span class="sub">&middot; 28 threads &middot; 5 h 02 of cpu time</span></dd>
        <dt>memory</dt><dd>5.2 G <span class="sub">&middot; pss &middot; 0 swapped</span></dd>
        <dt>gpu</dt><dd>96% <span class="sub">&middot; 5.4 G vram</span></dd>
        <dt>disk</dt><dd>r 210 M/s <span class="sub">&middot; w 0 &middot; 312 files open</span> {kbd('o')}</dd>
        <dt class="h">priority</dt>
        <dt>nice</dt><dd><span class="c6">-4</span> <span class="sub">&middot; set by gamemode</span> {kbd('n')}</dd>
        <dt>io</dt><dd>best-effort 4 {kbd('i')}</dd>
        <dt>limits</dt><dd class="sub">none on this scope</dd>
        <dt class="h">more</dt>
        <dt>children</dt><dd>gamescope-wl <span class="sub">5131</span></dd>
        <dt>environment</dt><dd class="sub">84 variables {kbd('e')}</dd></dl></div>'''
    menu = f'''<div class="menu" style="left: 430px; top: 150px; min-width: 330px;">
        <div class="mi" style="color: var(--ink-muted); font-size: 12px; text-transform: uppercase; letter-spacing: .08em;">signal deepwell.x86_64 (5120)</div>
        <div class="mi on"><span class="grow">end it <span class="sub">TERM, lets it save</span></span>{kbd('t')}</div>
        <div class="mi"><span class="grow c2">kill it <span class="sub">KILL, at once</span></span>{kbd('k')}</div>
        <div class="mi"><span class="grow">pause <span class="sub">STOP</span></span>{kbd('s')}</div>
        <div class="mi"><span class="grow">resume <span class="sub">CONT</span></span>{kbd('c')}</div>
        <div class="mi"><span class="grow">reload <span class="sub">HUP</span></span>{kbd('h')}</div>
        <div class="mi"><span class="grow">interrupt <span class="sub">INT &middot; USR1 &middot; USR2</span></span>{kbd('i 1 2')}</div>
        <div class="hr"></div>
        <div class="mi"><span class="grow">stop the whole unit <span class="sub">app-steam.scope, 4 processes</span></span>{kbd('u')}</div>
        <div class="mi"><span class="grow">priority&hellip; <span class="sub">nice, io, unit weight</span></span>{kbd('n')}</div></div>'''
    ask = f'''<div class="ask gold"><div class="q"><span class="c3">renice</span><span>tailscaled (901) to</span><span class="fld on">-5{CARET}</span><span class="root">as root</span><span class="sub">raising priority and other users&rsquo; processes ask for your password</span>
        <span style="margin-left: auto; display: flex; gap: 8px;">{btn("set", "c3", "enter")}{btn("cancel", "c1", "esc")}</span></div></div>'''
    body = f'''<div class="body" style="gap: 0;">{head('wisp', TABS2)}
        <div class="cols" style="grid-template-columns: minmax(0, 1fr) 430px;"><div class="col">{rows}</div><div class="col">{det}</div>{menu}</div>
        {ask}
        {sl('TREE', '<span>by unit</span><span class="sub">312 processes &middot; 58 units</span>', f'<span class="sub">{kbd("t")} list / tree / by parent &middot; {kbd("/")} filter &middot; {kbd("F")} follow &middot; {kbd("K")} signal &middot; {kbd("n")} nice</span>', '4/312')}</div>'''
    page('WispProcesses', 'Wisp: processes, signals, priority', bar('wisp: universe') + win('wisp: universe', body, WIN, 'app') +
         foot_note('Satchel&rsquo;s columns again: the tree and what the cursor is on. K lists the signals with their keys; a whole unit stops through systemd. Root&rsquo;s processes are gold and ask for the password in the prompt line.'))

def overlay():
    game = img('hollow-v', 1920, 1080, 'position: absolute; inset: 0; ' + PX) + '''<div style="position: absolute; left: 80px; bottom: 70px; font-size: 32px; display: flex; gap: 32px; align-items: center; text-shadow: 2px 2px 0 #191724;">
        <span style="color: var(--color-love);">&#9829;&#9829;&#9829;&#9825;</span><span>depth 214 m</span><span style="color: var(--color-gold);">&#9670; 38</span></div>'''
    def line(k, v, pct=None, ink='', extra=''):
        b = bar8(pct, ink, 120) if pct is not None else ''
        return f'<span style="display: flex; align-items: center; gap: 12px; white-space: nowrap;"><span class="sub" style="width: 4ch;">{k}</span>{b}<span>{v}</span><span class="sub" style="margin-left: auto;">{extra}</span></span>'
    def prow(name, cpu, mem, cls=''):
        return f'<div class="tr {cls}" style="--cols: minmax(0, 1fr) 5ch 6ch; height: 40px; font-size: 24px; padding: 0 10px;"><span>{name}</span><span class="r">{cpu}</span><span class="r sub">{mem}</span></div>'
    stats = (line('cpu', '38%', 38, '', '61&deg;') + line('gpu', '96%', 96, 'love', '72&deg;') + line('ram', '14.2 / 32 G', 44) + line('vram', '6.1 / 8 G', 76, 'gold'))
    small = f'''<div style="position: absolute; right: 32px; top: 32px; width: 440px; background: rgba(31, 29, 46, 0.86); border: 2px solid var(--color-overlay); padding: 12px 16px; font-size: 24px; line-height: 32px; {COL} gap: 2px;">
        <span style="display: flex; justify-content: space-between; align-items: baseline;"><span class="sub">wisp</span><span><span style="font-size: 32px;" class="c6">144</span> <span class="sub">fps</span></span></span>
        {stats}
        <div style="border-top: 2px solid var(--ink-hairline); margin-top: 6px; padding-top: 4px;">{prow('deepwell', '41%', '5.2 G')}{prow('zen', '7%', '3.1 G')}{prow('hecate', '3%', '212 M')}</div></div>'''
    opened = f'''<div style="position: absolute; left: 32px; top: 32px; width: 900px; background: var(--color-surface); border: 3px solid var(--color-rose); padding: 14px 16px 10px; font-size: 24px; line-height: 32px; {COL} gap: 2px; box-shadow: 8px 8px 0 rgba(25, 23, 36, 0.7);">
        <span style="display: flex; justify-content: space-between; align-items: baseline;"><span>wisp <span class="sub">&middot; the game keeps running</span></span><span><span style="font-size: 32px;" class="c6">144</span> <span class="sub">fps &middot; 6.9 ms</span></span></span>
        {graph(wave(4, 216, .8, .2, .0), 864, 40, 'foam')}
        {stats}
        <div style="border-top: 2px solid var(--ink-hairline); margin-top: 6px; padding-top: 4px;">
          {prow('deepwell', '41%', '5.2 G')}{prow('zen <span class="sub">&middot; 15 processes</span>', '7%', '3.1 G', 'cur')}{prow('hecate', '3%', '212 M')}{prow('memento <span class="sub">&middot; replay buffer</span>', '1%', '120 M')}{prow('kitty', '1%', '96 M')}</div>
        <div style="background: var(--color-overlay); border-left: 4px solid var(--color-love); padding: 8px 12px; margin-top: 8px; display: flex; align-items: center; gap: 16px; white-space: nowrap;"><span>end <span class="c7">zen</span>?</span><span class="sub">it can save first</span>
          <span style="margin-left: auto; display: flex; gap: 16px; align-items: center;"><span class="tl" style="display: inline-flex; gap: 8px; align-items: center;">{pg('btn-x')}<span>hold to end</span></span><span class="tl" style="display: inline-flex; gap: 8px; align-items: center;">{pg('btn-b')}<span>no</span></span></span></div>
        {hints([('dpad-ud', 'process'), ('btn-x', 'end'), ('btn-y', 'priority'), ('btn-lb', 'corner'), ('btn-b', 'back to the game')])}</div>'''
    lab = lambda t, st: f'<span style="position: absolute; {st} font-size: 16px; padding: 2px 8px; background: var(--color-base); color: var(--color-rose);">{t}</span>'
    page('WispOverlay', 'Wisp: the Game Mode overlay, over a game', game + opened + small +
         lab('opened with the pad chord: it takes the pad, the game doesn&rsquo;t see it', 'left: 32px; top: 596px;') +
         lab('at rest: a corner of the game&rsquo;s screen, click-through, no focus', 'right: 32px; top: 356px;') +
         f'<p class="c4" style="position: absolute; left: 80px; right: 80px; bottom: 16px; font-size: 16px; text-shadow: 1px 1px 0 #191724;">Off by default. Toggled from the pad shell menu, a chord or a key. Both states shown on one screen here; a real one has a single overlay, in the corner you choose.</p>',
         1920, 1080, pad=True)

ALL = [overview, processes, overlay]
ROWS = [('portal-wisp', 'Wisp, the process monitor', ['WispOverview.dc.html', 'WispProcesses.dc.html', 'WispOverlay.dc.html'])]
