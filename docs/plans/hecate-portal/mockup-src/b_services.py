# Shell-side services: Reliquary (clipboard history), removable drives, Orrery (displays),
# Memento (recording) and Lens (everything that captures the screen).
from kit import *

COL = 'display: flex; flex-direction: column;'
PX = 'image-rendering: pixelated;'
def content(inner, gap=10, style=''):
    return f'<div class="content" style="{COL} gap: {gap}px; {style}">{inner}</div>'
def li(mk, body, meta='', cls='', style=''):
    m = f'<span class="meta">{meta}</span>' if meta else ''
    return f'<div class="li {cls}" style="{style}"><span class="mk">&raquo;</span>{mk}{body}{m}</div>'
def num(n, ink='c1'): return f'<span class="{ink}" style="width: 1ch; flex: none;">{n}</span>'
def grow(t, cls=''): return f'<span class="grow {cls}">{t}</span>'
def foot_note(text, y=14): return note(text, f'left: 40px; right: 40px; bottom: {y}px;')

# ---- Reliquary ------------------------------------------------------------------------------------
def reliquary():
    thumb = lambda n: img(n + '-t', 120, 76, PX + ' flex: none; border: 1px solid var(--ink-hairline);')
    rows = ''.join([
        li(num('&#9733;', 'c3'), grow('ssh cakes@universe.local'), 'pinned'),
        li(num('&#9733;', 'c3'), grow('<span class="c7">#31748f</span> <span style="display: inline-block; width: 8px; height: 8px; background: #31748f;"></span> <span class="c1">pine</span>'), 'pinned'),
        li(num(1), grow('https://github.com/Kex1016/cakeos/pull/23'), 'zen &middot; now', 'sel'),
        li(num(2), grow('nix build .#nixosConfigurations.cakeos.config.system.build.toplevel'), 'kitty &middot; 4m'),
        li(num(3), thumb('tarn') + grow('<span class="c7">image</span> <span class="c1">2560&times;1440 png &middot; 1.8 MiB</span>'), 'lens &middot; 12m'),
        li(num(4), grow(f'{ft("image")} <span class="c7">3 files</span> <span class="c1">aurora.png, crescent.png, dusk.jpg</span>'), 'satchel &middot; 20m'),
        li(num(5), grow('The computer hums. It seems to be giving you a choice. <span class="c1">+2 lines</span>'), 'scribe &middot; 1h'),
        li(num(6), thumb('aurora') + grow('<span class="c7">image</span> <span class="c1">512&times;512 png &middot; 96 KiB</span>'), 'zen &middot; 3h'),
        li(num(7), grow('systemctl --user restart hecate-shell'), 'kitty &middot; yesterday'),
    ])
    main = win('reliquary: ~/clipboard', content(
        prompt('~/clipboard', 'grep', caret=True) + '<div class="hr"></div>' + f'<div class="list">{rows}</div>'
        + '<p class="note">38 kept of 200 &middot; entries leave after 7 days &middot; pinned ones stay</p>'),
        'position: absolute; left: 60px; top: 90px; width: 640px;',
        foot=keys([('enter', 'paste'), ('1-9', 'pick'), ('ctrl p', 'pin'), ('del', 'forget'), ('ctrl del', 'clear'), ('esc', 'close')]))
    hit = lambda s, w: s.replace(w, f'<span class="hit">{w}</span>')
    frows = ''.join([
        li(num(1), grow(hit('nix build .#nixosConfigurations.cakeos.config.system.build.toplevel', 'nix')), 'kitty &middot; 4m', 'sel'),
        li(num(2), grow(hit('sudo nixos-rebuild boot --flake /etc/cakeos#cakeos', 'nix')), 'kitty &middot; 2d'),
        li(num(3), grow(hit('https://search.nixos.org/options?query=udisks2', 'nix')), 'zen &middot; 5d'),
    ])
    find = win('reliquary: ~/clipboard', content(
        prompt('~/clipboard', 'grep', 'nix', caret=True) + '<div class="hr"></div>' + f'<div class="list">{frows}</div>'
        + '<div class="hr"></div><span class="lab">the whole entry</span>'
        + '<p style="white-space: pre-wrap; word-break: break-all;">nix build .#nixosConfigurations.cakeos.config.system.build.toplevel</p>'
        + '<p class="note">text &middot; 67 characters &middot; copied from kitty, today 21:30</p>'),
        'position: absolute; left: 760px; top: 90px; width: 620px;',
        foot=keys([('type', 'filter'), ('enter', 'paste'), ('tab', 'the whole entry'), ('esc', 'clear')]))
    rules = win('reliquary: what it never keeps', content(''.join([
        f'<p style="display: flex; gap: 1ch;"><span class="c2">&times;</span><span>keepassxc copied something</span><span class="sub" style="margin-left: auto;">marked secret, skipped</span></p>',
        f'<p style="display: flex; gap: 1ch;"><span class="c2">&times;</span><span>the middle-click selection</span><span class="sub" style="margin-left: auto;">never kept</span></p>',
        f'<p style="display: flex; gap: 1ch;"><span class="c3">&#9208;</span><span>while the screen is locked</span><span class="sub" style="margin-left: auto;">paused</span></p>',
        f'<p style="display: flex; gap: 1ch;"><span class="c1">&middot;</span><span>images over 10 MiB</span><span class="sub" style="margin-left: auto;">skipped</span></p>',
    ]), 6), 'position: absolute; left: 760px; top: 560px; width: 620px;')
    page('Reliquary', 'Reliquary: clipboard history', bar('zen: cakeos pull request #23') + '<div class="veil" style="top: 40px;"></div>' + main + find + rules +
         foot_note('Mod+V. Newest first, pins on top, typing filters. Enter puts the entry back on the clipboard (and pastes, if you turned that on). The launcher&rsquo;s v prefix opens the same list.'))

# ---- Drives -----------------------------------------------------------------------------------------
def drives():
    tray = f'<span style="display: inline-flex; align-items: center; gap: 6px;">{ft("drive-usb")}<span class="c6">2</span></span>'
    toast = f'''<div style="position: absolute; right: 24px; top: 72px; width: 420px; {COL} gap: 22px;">
      {win('notify: <span class="c6">drives</span>', content(
          f'<p style="display: flex; align-items: center; gap: 10px;">{ft("drive-usb", 32)}<span><span class="c6">SANDISK</span> mounted<br><span class="note">29 GiB exfat &middot; 24 GiB free &middot; /run/media/cakes/SANDISK</span></span></p>'
          f'<p style="display: flex; gap: 8px;">{btn("open", "c3")}{btn("eject", "c1")}</p>', 8))}
      {win('notify: <span class="c6">drives</span>', content(
          f'<p style="display: flex; align-items: center; gap: 10px;">{ft("drive-usb", 32)}<span><span class="c6">SANDISK</span> can be unplugged<br><span class="note">written out and powered off</span></span></p>', 8))}
      {win('notify: <span class="c2">drives</span>', content(
          f'<p style="display: flex; align-items: center; gap: 10px;">{ft("drive-usb", 32)}<span><span class="c2">backup</span> is busy<br><span class="note">2 programs still have files open there</span></span></p>'
          f'<p style="display: flex; gap: 8px;">{btn("show them", "c3")}{btn("dismiss", "c1")}</p>', 8), cls='love')}
      <p class="c1" style="font-size: 12px; text-align: right;">one at a time on a real desktop; stacked here to show all three</p>
    </div>'''
    def dev(icon, name, sub, right, cls='', extra=''):
        return f'''<div class="li {cls}" style="align-items: flex-start; padding: 6px 8px;"><span class="mk">&raquo;</span>{ft(icon, 32)}
          <span class="grow" style="white-space: normal;"><span class="c6">{name}</span><br><span class="note">{sub}</span>{extra}</span>
          <span style="display: flex; gap: 8px; align-self: center;">{right}</span></div>'''
    busy = f'''<span style="display: block; margin-top: 6px; padding: 6px 8px; background: var(--color-base); border-left: 3px solid var(--color-love); font-size: 12px; line-height: 18px;">
        <span class="c2">can&rsquo;t unmount yet</span><br>
        <span>kitty</span> <span class="sub">(pid 4412) &middot; working directory</span><br>
        <span>scry</span> <span class="sub">(pid 5120) &middot; holiday-2025.mkv open</span></span>'''
    lst = win('quick: drives', content(
        prompt('~/drives', 'ls') + '<div class="hr"></div><div class="list">'
        + dev('drive-usb', 'SANDISK', 'usb &middot; exfat &middot; 24 of 29 GiB free' + ' ' + bar8(17, '', 64), btn('open', 'c5') + btn('eject', 'c1'), 'sel')
        + dev('drive-usb', 'backup', 'usb &middot; ext4 on luks &middot; 412 of 931 GiB free', btn('end them', 'c2') + btn('retry', 'c1'), '', busy)
        + dev('locked', 'archive-2024', 'usb &middot; luks &middot; locked', btn('unlock', 'c3'))
        + dev('disk-image', 'CAKEOS_2026_12', 'dvd &middot; iso9660 &middot; read-only', btn('open', 'c5') + btn('eject', 'c1'))
        + dev('drive-phone', 'pixel 9', 'mtp &middot; through gvfs, opens in satchel', btn('open', 'c5'))
        + '</div><div class="hr"></div>'
        + '<p class="note">New drives mount by themselves and say so. Nothing opens by itself. &ldquo;never mount this one&rdquo; is in the row&rsquo;s menu.</p>'),
        'position: absolute; left: 60px; top: 90px; width: 560px;',
        foot=keys([('enter', 'open in satchel'), ('e', 'eject'), ('u', 'unlock'), ('m', 'more')]))
    luks = win('drives: unlock archive-2024', content(
        '<p class="c4">An encrypted drive was plugged in.</p>'
        f'<p style="display: flex; align-items: center; gap: 10px;">{ft("locked", 32)}<span><span class="c6">archive-2024</span><br><span class="note">Samsung T7 &middot; 1 TB &middot; luks2</span></span></p>'
        f'<label style="display: flex; align-items: center; gap: 1ch;"><span class="c2">@</span><span class="c6">archive-2024</span><span class="c4">&raquo;</span><span class="c3">passphrase:</span><span class="c7" style="letter-spacing: 2px;">*********</span>{CARET}</label>'
        f'<p style="display: flex; align-items: center; gap: 8px;">{chip("remember in the keyring", True)}<span class="note">never written to a file</span></p>'
        f'<p style="display: flex; gap: 8px;">{btn("unlock and mount", "c3", "enter")}{btn("not now", "c1", "esc")}</p>', 12),
        'position: absolute; left: 60px; top: 606px; width: 560px;', 'gold')
    wrong = win('drives: unlock archive-2024', content(
        f'<p class="c2">That passphrase didn&rsquo;t open it.</p>'
        f'<label style="display: flex; align-items: center; gap: 1ch;"><span class="c2">@</span><span class="c6">archive-2024</span><span class="c4">&raquo;</span><span class="c3">passphrase:</span>{CARET}</label>'
        f'<p class="note">2 tries left before it waits 30 s.</p>', 10),
        'position: absolute; left: 660px; top: 606px; width: 320px;', 'love')
    page('Drives', 'Drives: toast, list and unlock', bar('satchel: ~/pictures/wallpapers', tray) + lst + luks + wrong + toast +
         foot_note('A drive mounts when it is plugged in, then a toast tells you. The list lives in the quick panel and in the bar&rsquo;s tray while anything is mounted; Satchel&rsquo;s g list reads the same service. While locked nothing mounts.'))

# ---- Orrery (Settings > displays) ----------------------------------------------------------------
def mon(name, sub, x, y, w, h, cls='', n='', extra=''):
    return f'''<div class="mon {cls}" style="left: {x}px; top: {y}px; width: {w}px; height: {h}px;">
        <span style="display: flex; justify-content: space-between;"><span>{name}</span><span class="big c1">{n}</span></span>{extra}<span class="note">{sub}</span></div>'''
def orrery():
    lay = f'''<div class="lay" style="height: 210px; flex: none;">
        {mon('DP-1 <span class="c3">&#9733;</span>', '2560&times;1440 @ 165 &middot; 1&times;', 248, 22, 256, 144, 'on', '1')}
        {mon('HDMI-A-1', '1920&times;1200 @ 60', 504, 34, 192, 120, '', '2')}
        {mon('DP-2', 'LG OLED55 &middot; off', 728, 22, 192, 108, 'offx', '3')}
        <span class="note" style="position: absolute; left: 10px; bottom: 6px;">drag a screen to place it &middot; it snaps to edges &middot; drop one on another to mirror</span>
        <span style="position: absolute; right: 10px; top: 8px; display: flex; gap: 8px;">{btn("identify", "c1", "i")}</span></div>'''
    rows = ''.join([
        setrow('mode', spin('2560&times;1440'), '3840&times;2160 isn&rsquo;t offered: this panel tops out at 1440p'),
        setrow('refresh', spin('165 Hz'), '144, 120, 60 also offered'),
        setrow('scale', spin('1&times;'), 'whole steps keep the pixels square; 1.25 and 1.5 are there if you must'),
        setrow('rotation', seg(['0', '90', '180', '270'], 0)),
        setrow('variable refresh', seg(['off', 'on', 'fullscreen only'], 2), 'adaptive sync, for games'),
        setrow('hdr', '<span class="sub">not in hecate yet</span>', off=True),
        setrow('enabled', seg(['off', 'on'], 1)),
        setrow('focus at startup', seg(['off', 'on'], 1), 'the screen the first window and the pointer land on'),
    ])
    body = f'''<div class="body" style="gap: 10px; padding: 12px 14px 8px;">{lay}
        <div style="display: flex; align-items: baseline; gap: 2ch;"><p class="h6">DP-1 &middot; LG 27GP850</p><span class="note">serial 104NTVS3K921 &middot; 597&times;336 mm &middot; 109 ppi</span></div>
        <div style="{COL}">{rows}</div>
        <div class="info" style="margin-top: auto;"><span>this desk <span class="sub">&middot; 3 screens, remembered by make and serial, applied whenever these are plugged in</span></span>
          <span class="push">{btn("reset to the Nix defaults", "c1")}</span></div></div>'''
    page('Orrery', 'Orrery: Settings &rsaquo; displays', settings('<span class="c3">cat</span> displays', 'displays', 'cat displays', body,
         keys([('h j k l', 'pick a screen'), ('shift + h j k l', 'move it'), ('m', 'mirror'), ('i', 'identify'), ('enter', 'apply')])) +
         foot_note('Screens to scale. The one being edited has the rose frame; its settings are the rows below. What you set here wins over the Nix config until it is reset.', 4))
    # dragging, mirroring, keep?
    lay2 = f'''<div class="lay" style="height: 250px; flex: none;">
        {mon('DP-1 <span class="c3">&#9733;</span>', '2560&times;1440 @ 165', 258, 40, 256, 144, '', '1')}
        {mon('HDMI-A-1', 'rotated 90', 134, 24, 120, 192, 'on', '2')}
        <span class="snap" style="left: 256px; top: 12px; width: 2px; height: 216px;"></span>
        <span class="ptr" style="left: 206px; top: 120px;"></span>
        {mon('DP-2 &rarr; DP-1', 'mirror &middot; fit, with bars', 600, 40, 192, 108, 'mir', '3')}
        <span class="note" style="position: absolute; left: 10px; bottom: 6px;">HDMI-A-1 is being dragged to the left edge of DP-1 &middot; the gold line is the snap</span></div>'''
    rows2 = ''.join([
        setrow('mirrors', spin('DP-1'), 'drop it on empty space to make it its own screen again'),
        setrow('picture', seg(['fit, with bars', 'stretch'], 0), '2560&times;1440 shown on 3840&times;2160: exact 1.5&times;'),
        setrow('enabled', seg(['off', 'on'], 1)),
    ])
    keep = f'''<div class="info" style="border-left-color: var(--color-gold); padding: 10px 12px;"><span class="c3">keep these settings?</span>
        <span>going back in <span class="c3">11 s</span></span>{bar8(73, 'gold', 160)}
        <span class="push">{btn("keep", "c3", "enter")}{btn("go back", "c1", "esc")}</span></div>'''
    body2 = f'''<div class="body" style="gap: 10px; padding: 12px 14px 8px;">{lay2}
        <div style="display: flex; align-items: baseline; gap: 2ch;"><p class="h6">DP-2 &middot; LG OLED55</p><span class="note">the TV, mirroring the main screen</span></div>
        <div style="{COL}">{rows2}</div>
        <div style="margin-top: auto; {COL} gap: 10px;">{keep}
        <p class="note">Nothing else can be changed until this is answered. No answer means it goes back, so a mode the screen can&rsquo;t show never strands you.</p></div></div>'''
    page('OrreryApply', 'Orrery: move, mirror, keep?', settings('<span class="c3">apply</span> displays', 'displays', 'cat displays', body2,
         keys([('enter', 'keep'), ('esc', 'go back now')])) +
         foot_note('Dragging snaps to edges. A screen dropped onto another mirrors it (iris, hatched). Every apply asks to be kept and reverts after 15 seconds.', 4))

# ---- Memento: Settings > recording -----------------------------------------------------------------
def recording():
    rows = ''.join([
        setrow('save to', '<span><span class="c6">~/videos/recordings</span> ' + kbd('enter') + '</span>', 'clips from the replay buffer go to ~/videos/clips'),
        setrow('container', seg(['mp4', 'mkv'], 0), 'mp4 plays everywhere; mkv survives a crash mid-recording'),
        setrow('codec', seg(['h.264', 'h.265', 'av1'], 0), 'all three are encoded by the GPU here (RX 7600, VA-API); x264 on the CPU if that fails'),
        setrow('quality', seg(['small', 'balanced', 'high', 'lossless'], 2), 'about 18 Mbit/s at 2560&times;1440 @ 60'),
        setrow('frame rate', spin('60'), 'the screen&rsquo;s own rate, capped here'),
        setrow('pointer', seg(['hidden', 'shown'], 1)),
        f'<p class="h6" style="padding-top: 14px;">sound</p>',
        setrow('what you hear', seg(['off', 'on'], 1), 'the default output: <span class="c6">Schiit Modi</span>'),
        setrow('microphone', seg(['off', 'on'], 0), 'the default input: <span class="c6">Shure MV7</span> &middot; recorded as its own track in mkv'),
        f'<p class="h6" style="padding-top: 14px;">replay buffer</p>',
        setrow('keep the last moments', seg(['off', 'on'], 1), 'always recording into memory; a chord saves it as a clip'),
        setrow('length', f'<span style="display: inline-flex; align-items: center; gap: 12px;"><span class="slider" style="width: 220px;"><span class="progress_fill" style="display: block; width: 14%;"></span><span class="thumb" style="left: 14%;"></span></span>{spin("30 s")}</span>', 'from 5 s to 10 min'),
        f'''<div class="info foam"><span>at this length, codec and quality it holds about <span class="c6">68 MiB</span> of memory</span><span class="sub">10 min would be 1.3 GiB</span></div>''',
    ])
    body = f'<div class="body" style="padding: 12px 14px 8px;"><div style="{COL}">{rows}</div></div>'
    page('Recording', 'Memento: Settings &rsaquo; recording', settings('<span class="c3">cat</span> recording', 'recording', 'cat recording', body,
         keys([('j k', 'row'), ('h l', 'change'), ('enter', 'pick a folder')])) +
         foot_note('Memento&rsquo;s settings. The memory the replay buffer takes is shown before it is turned on, never after.', 4))

# ---- Lens: the panel ----------------------------------------------------------------------------------
def lens():
    src = f'''<div style="display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 10px;">
        <div class="th on" style="{COL} gap: 4px;">{img('tarn-v', 256, 144, 'width: 100%; height: auto; ' + PX)}<span>{ic("display")} DP-1 <span class="sub">2560&times;1440</span></span></div>
        <div class="th" style="{COL} gap: 4px;">{img('dusk-v-d', 256, 144, 'width: 100%; height: auto; ' + PX)}<span>{ic("file")} a window&hellip;</span></div>
        <div class="th" style="{COL} gap: 4px;"><span class="dith lo" style="display: block; aspect-ratio: 16 / 9; position: relative;"><span class="band" style="left: 22%; top: 20%; width: 50%; height: 56%;"></span></span><span>{ic("search")} a region&hellip;</span></div></div>'''
    rec = win('lens: record', content(
        prompt('~/lens', 'record', 'DP-1') + src
        + setrow('what you hear', seg(['off', 'on'], 1)) + setrow('microphone', seg(['off', 'on'], 0))
        + setrow('replay buffer', seg(['off', 'on'], 1) , 'the last 30 s, 68 MiB &middot; save with ' + kbd('mod shift r') + ' or ' + 'View + Menu + LB')
        + f'<p style="display: flex; gap: 8px; align-items: center; padding-top: 6px;">{btn("&#9679; record", "c2", "enter")}{btn("save the last 30 s", "c3", "c")}<span class="note" style="margin-left: auto;">h.264 mp4 &middot; high &middot; settings ' + kbd('s') + '</span></p>', 8),
        'position: absolute; left: 60px; top: 90px; width: 620px;')
    def cap(dot, who, what, since, how, stop='stop', cls=''):
        return f'''<div class="li {cls}" style="align-items: flex-start; padding: 6px 8px;"><span class="mk">&raquo;</span><span class="dot {dot}" style="margin-top: 5px;"></span>
            <span class="grow" style="white-space: normal;"><span>{who}</span> <span class="sub">{what}</span><br><span class="note">{how}</span></span>
            <span class="meta" style="align-self: center;">{since}</span><span style="align-self: center;">{btn(stop, "c2")}</span></div>'''
    who = win('lens: who is looking', content(
        '<div class="list">'
        + cap('', 'discord', 'shares DP-1', '14 min', 'screen cast through the portal &middot; pointer shown', cls='sel')
        + cap('', 'memento', 'records a region of DP-1', '02:14', 'your recording &middot; what you hear, no microphone')
        + cap('gold', 'rustdesk', 'controls keyboard and pointer, sees DP-1', '3 min', 'remote desktop through the portal &middot; clipboard not shared')
        + cap('', 'sunshine', 'captures the virtual screen', '1 h', 'not through the portal &middot; stop ends this capture only')
        + '</div><div class="hr"></div>'
        + f'<p class="note">While anything is listed here the bar shows the dot, and the screen neither locks nor turns off by itself.</p>', 8),
        'position: absolute; left: 60px; top: 520px; width: 620px;', foot=keys([('j k', 'row'), ('x', 'stop'), ('X', 'stop all')]))
    def item(name, cap_, dur='', on=False, kind='video'):
        d = f'<span style="position: absolute; right: 4px; bottom: 22px; padding: 0 4px; background: var(--color-base); font-size: 12px;">{dur}</span>' if dur else ''
        return f'<div class="th{" on" if on else ""}" style="position: relative;">{img(name, 256, 144, "width: 190px; height: 107px; " + PX)}{d}<span class="nm">{ft(kind)} {cap_}</span></div>'
    lib = win('lens: library', content(
        prompt('~/lens', 'ls', '-t') + f'''<div class="grid" style="display: grid; grid-template-columns: repeat(3, 198px); gap: 8px 10px;">
        {item('ridge-v', 'clip 21:02 &middot; deepwell', '0:30', True)}{item('hollow-v', 'rec 20:41 &middot; region', '2:14')}{item('aurora-v', 'shot 20:38 &middot; DP-1', '', False, 'image')}
        {item('moonlake-v', 'shot 19:12 &middot; zen', '', False, 'image')}{item('pines-v', 'rec 18:50 &middot; kitty', '12:04')}{item('crescent-v', 'clip 17:33 &middot; deepwell', '0:30')}
        {item('dusk-v', 'shot yesterday &middot; region', '', False, 'image')}{item('tarn-v', 'rec yesterday &middot; DP-1', '48:10')}{item('aurora-v-d', 'shot 9 dec &middot; scry', '', False, 'image')}</div>'''
        + '<div class="hr"></div>'
        + '<p style="display: flex; gap: 2ch;"><span>clip-2026-12-12_21-02.mp4</span><span class="sub">2560&times;1440 &middot; h.264 &middot; 61 MiB</span></p>', 10),
        'position: absolute; left: 730px; top: 90px; width: 650px;',
        foot=keys([('enter', 'open in scry'), ('s', 'show in satchel'), ('y', 'copy'), ('d', 'trash'), ('/', 'filter')]))
    page('Lens', 'Lens: record, who is looking, library', bar('deepwell', '<span><span class="dot"></span> <span class="c2">02:14</span></span><span><span class="dot"></span> discord</span>') +
         '<div class="veil" style="top: 40px;"></div>' + rec + who + lib +
         foot_note('Lens is the one place for everything that captures the screen: start a recording, see and stop whoever is looking, and find what was captured. No streaming, no studio.'))

# ---- Capture marks: the bar, toasts, the session menu ---------------------------------------------
def capture():
    def state(label, right, desc):
        return f'''<div style="{COL} gap: 4px;"><p style="display: flex; gap: 2ch; align-items: baseline; padding: 0 40px;"><span class="lab">{label}</span><span class="note">{desc}</span></p>
          {bar('deepwell', right)}</div>'''
    dot = lambda cls='': f'<span class="dot {cls}"></span>'
    states = ''.join([
        state('recording', f'<span>{dot()} <span class="c2">02:14</span></span>', 'A square love dot and the time. Click, the record key or View + Menu + LB stops it.'),
        state('recording, paused', f'<span>{dot("off")} <span class="c1">02:14 paused</span></span>', 'The dot empties. Nothing is being written.'),
        state('an app shares the screen', f'<span>{dot()} <span>discord</span></span>', 'The app&rsquo;s name instead of a time. Click opens Lens on that row.'),
        state('several at once', f'<span>{dot()} <span class="c2">02:14</span></span><span>{dot()} <span>discord +1</span></span>', 'Your recording first, then the apps.'),
        state('replay buffer armed', f'<span>{dot("off")} <span class="c1">30 s</span></span>', 'Hollow: kept in memory, nothing saved until the chord.'),
        state('an app controls this pc', f'<span>{dot("gold")} <span class="c3">rustdesk</span></span>', 'Gold, as everything that acts with your authority. Mod+Escape takes the keyboard and pointer back.'),
    ])
    left = f'<div style="position: absolute; left: 0; top: 28px; width: 1440px; {COL} gap: 18px;">{states}</div>'
    toasts = f'''<div style="position: absolute; left: 40px; right: 40px; top: 560px; display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 24px; align-items: start;">
      {win('notify: <span class="c6">memento</span>', content(
          f'<div style="display: flex; gap: 12px;">{img("hollow-v", 256, 144, "width: 128px; height: 72px; flex: none; " + PX)}<span><span class="c6">recording saved</span><br>2:14 &middot; 38 MiB<br><span class="note">~/videos/recordings/rec-2026-12-12_20-41.mp4</span></span></div>'
          f'<p style="display: flex; gap: 8px;">{btn("open", "c3")}{btn("show in folder", "c1")}</p>', 8))}
      {win('notify: <span class="c6">memento</span>', content(
          f'<div style="display: flex; gap: 12px;">{img("ridge-v", 256, 144, "width: 128px; height: 72px; flex: none; " + PX)}<span><span class="c6">last 30 s saved</span><br>deepwell &middot; 61 MiB<br><span class="note">~/videos/clips/clip-2026-12-12_21-02.mp4</span></span></div>'
          f'<p style="display: flex; gap: 8px;">{btn("open", "c3")}{btn("show in folder", "c1")}</p>', 8))}
      {win('session: something is in the way', content(
          '<p class="c4">You asked to shut down. Two things asked you not to.</p><div class="list">'
          + li(app("memento"), grow('memento <span class="sub">is recording (02:14)</span>'), '', 'sel')
          + li(ic("file-text"), grow('zen <span class="sub">is downloading cakeos-2026.12.iso</span>'))
          + '</div>' + f'<p style="display: flex; gap: 8px;">{btn("shut down anyway", "c2")}{btn("wait", "c1", "esc")}</p>'
          + '<p class="note">Apps get 5 s to answer before the list shows.</p>', 8), cls='gold')}
    </div>'''
    page('CaptureMarks', 'Capture marks: bar, toasts, what blocks a shutdown', left + toasts +
         foot_note('Whatever looks at the screen shows in the bar, always in the same place, right of the centre. Under a lock nothing behind it can be captured: recordings and casts get the lock screen.'))

# ---- Share picker -------------------------------------------------------------------------------------
def share():
    def src(name, cap_, on=False, live=True, h=None, w='100%', tick=False):
        t = f'<span class="tick on" style="position: absolute; right: 8px; top: 8px;">&#10003;</span>' if tick else ''
        return f'''<div class="th{" on" if on else ""}" style="{COL} gap: 4px; position: relative;"><span class="{"live" if live else ""}" style="display: block;">{img(name, 256, 144, f"width: {w}; height: auto; " + PX)}</span>{t}<span style="white-space: nowrap; overflow: hidden; text-overflow: ellipsis;">{cap_}</span></div>'''
    body = content(
        '<p class="c4">Another program wants to see your screen.</p>'
        f'<p><span class="c7">discord</span> wants to share <span class="c3">one or more</span> screens or windows.</p>'
        f'<nav style="display: flex; gap: 0; align-items: center;" aria-label="Source type"><span class="ink c5">screens 2</span><span class="ink flat">windows 6</span><span class="note" style="margin-left: auto;">the pictures are live</span></nav>'
        f'''<div style="display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px;">
          {src('tarn-v', 'DP-1 &middot; 2560&times;1440 &middot; main', True, tick=True)}{src('moonlake-v', '<span class="c1">HDMI-A-1 &middot; 1920&times;1200</span>')}</div>'''
        '<span class="lab">windows</span>'
        f'''<div style="display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 10px;">
          {src('pines-v-d', 'kitty: ~/src/hecate')}{src('dusk-v', 'deepwell')}{src('aurora-v-d', 'zen: github')}{src('hollow-v-d', 'satchel: wallpapers <span class="sub">ws 3</span>')}</div>'''
        + setrow('pointer', seg(['hidden', 'shown'], 1), 'discord asked for it to be part of the picture')
        + setrow('remember for discord', seg(['off', 'on'], 0), 'next time it shares DP-1 without asking; undo in Lens')
        + f'<p style="display: flex; gap: 8px; justify-content: flex-end; align-items: center;"><span class="note" style="margin-right: auto;">1 chosen &middot; space adds another</span>{btn("cancel", "c1", "esc")}{btn("share DP-1", "c3", "enter")}</p>', 12)
    dlg = win('share: discord wants your screen', body, 'position: absolute; left: 60px; top: 78px; width: 820px;', 'gold',
              keys([('tab', 'screens / windows'), ('h j k l', 'move'), ('space', 'choose'), ('enter', 'share')]))
    locked = win('share: obs asks again', content(
        '<p><span class="c7">obs</span> shared <span class="c6">kitty: ~/src/hecate</span> before. That window is gone.</p>'
        f'<p class="note">A remembered choice is this screen by make and serial, or this window by app and title. When it can&rsquo;t be found the picker opens again.</p>'
        f'<p style="display: flex; gap: 8px;">{btn("pick again", "c3", "enter")}{btn("cancel", "c1", "esc")}</p>', 10),
        'position: absolute; left: 930px; top: 78px; width: 450px;', 'gold')
    noshell = win('notify: <span class="c2">crossroads</span>', content(
        '<p><span class="c2">discord&rsquo;s request was refused</span></p><p>The shell isn&rsquo;t running, so nobody could be asked. Nothing was shared.</p>', 6),
        'position: absolute; left: 930px; top: 320px; width: 450px;', 'love')
    lockd = win('share: while locked', content(
        f'<div style="display: flex; gap: 12px;"><span class="dith big" style="width: 128px; height: 72px; flex: none; display: flex; align-items: center; justify-content: center;">{ic("lock", 32)}</span>'
        '<span>A cast or recording that runs into a lock gets the lock screen. Window captures get no new frames.<br><span class="note">Requests that need you wait for the unlock.</span></span></div>', 6),
        'position: absolute; left: 930px; top: 500px; width: 450px;')
    page('SharePicker', 'Share picker: live previews', bar('discord: #voice') + '<div class="veil heavy" style="top: 40px;"></div>' + dlg + locked + noshell + lockd +
         foot_note('Replaces the old picker on the Dialogs board. Screens and windows are small live captures through Lens, windows on other workspaces included. Gold, because another program is asking.'))

ALL = [reliquary, drives, orrery, recording, lens, capture, share]
ROWS = [
    ('portal-services', 'Reliquary, drives, Orrery', ['Reliquary.dc.html', 'Drives.dc.html', 'Orrery.dc.html', 'OrreryApply.dc.html']),
    ('portal-capture', 'Lens and Memento: capture, recording, sharing', ['Lens.dc.html', 'CaptureMarks.dc.html', 'Recording.dc.html', 'SharePicker.dc.html']),
]
