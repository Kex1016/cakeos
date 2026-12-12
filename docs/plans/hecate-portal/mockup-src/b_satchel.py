# Satchel (file manager) and the file chooser. yazi decides how it feels: Miller columns, a prompt
# line, which-key hints, no toolbar. Every Dolphin capability is behind a key, a prompt or the spot.
from kit import *

# icon, name, row class, size, modified, permissions, link target
WALL = [
    ('folder', 'dithered', 'dir', '14 items', '12 dec 21:10', 'drwxr-xr-x', ''),
    ('folder', 'phone', 'dir', '31 items', ' 2 dec 18:02', 'drwxr-xr-x', ''),
    ('folder', 'unsorted', 'dir', '208 items', '28 nov 09:40', 'drwxr-xr-x', ''),
    ('image', 'aurora.png', '', '2.1 MiB', '11 dec 23:58', '-rw-r--r--', ''),
    ('document', 'credits.odt', '', '18 KiB', ' 3 nov 14:20', '-rw-r--r--', ''),
    ('image', 'crescent.png', '', '1.2 MiB', ' 9 dec 22:14', '-rw-r--r--', ''),
    ('image', 'current.png', '', '8 B', '12 dec 08:00', 'lrwxrwxrwx', 'tarn.png'),
    ('executable', 'dither.sh', 'run', '1.8 KiB', '30 nov 19:44', '-rwxr-xr-x', ''),
    ('config', 'dither.toml', '', '412 B', '30 nov 19:51', '-rw-r--r--', ''),
    ('image', 'dusk.jpg', '', '840 KiB', ' 6 dec 17:31', '-rw-r--r--', ''),
    ('image', 'hollow.png', '', '1.9 MiB', ' 5 dec 01:12', '-rw-r--r--', ''),
    ('image', 'moonlake.png', '', '1.4 MiB', ' 4 dec 23:40', '-rw-r--r--', ''),
    ('broken', 'old.png', 'dim', '21 B', '14 aug 11:03', 'lrwxrwxrwx', '../old/old.png'),
    ('archive', 'originals.tar.zst', '', '2.1 GiB', ' 1 dec 02:30', '-rw-r--r--', ''),
    ('unknown', 'palette.gpl', '', '1.1 KiB', '19 nov 21:34', '-rw-r--r--', ''),
    ('image', 'pines.png', '', '1.7 MiB', ' 4 dec 23:12', '-rw-r--r--', ''),
    ('audio', 'rain-on-pines.flac', '', '28 MiB', '22 nov 16:05', '-rw-r--r--', ''),
    ('image', 'ridge.jpg', '', '910 KiB', ' 2 dec 20:48', '-rw-r--r--', ''),
    ('text', 'sources.md', '', '1.2 KiB', '12 dec 20:59', '-rw-r--r--', ''),
    ('image', 'tarn.png', '', '1.6 MiB', ' 9 dec 22:41', '-rw-r--r--', ''),
    ('video', 'timelapse.mkv', '', '312 MiB', '28 nov 03:15', '-rw-r--r--', ''),
    ('pdf', 'zine.pdf', '', '4.4 MiB', '17 oct 12:00', '-r--r--r--', ''),
]
PICS = [('folder', 'camera', 'dir'), ('folder', 'icloud', 'dir'), ('folder', 'memes', 'dir'), ('folder', 'screenshots', 'dir'),
        ('folder', 'wallpapers', 'dir'), ('image', 'avatar.png', ''), ('image', 'cakes.png', '')]

def perm(s):
    ink = {'r': 'c3', 'w': 'c2', 'x': 'c6', '-': 'c1', 'd': 'c6', 'l': 'c7'}
    return '<span class="perm">' + ''.join(f'<span class="{ink[c]}">{c}</span>' for c in s) + '</span>'

def fr(icon, name, lm='', cls='', to='', git='', tick=None, link=None, extra=''):
    i = ft('broken') if icon == 'broken' else ft(icon, 16, link or ('link' if to else None))
    t = f' <span class="to">&rarr; {to}</span>' if to else ''
    g = {'M': '<span class="g c3">M</span>', '?': '<span class="g c6">?</span>', 'A': '<span class="g c6">A</span>',
         '!': '<span class="g c1">&middot;</span>', '': ''}[git]
    tk = '' if tick is None else f'<span class="tick{" on" if tick else ""}">{"&#10003;" if tick else "+"}</span>'
    l = f'<span class="lm">{lm}</span>' if lm else ''
    return f'<div class="fr {cls}"><span class="mk">&raquo;</span>{tk}{i}<span class="nm">{name}{t}</span>{extra}{g}{l}</div>'

def listing(files=WALL, lm=3, cur=None, marks=None, ticks=None, only=None):
    """rows of a folder; lm = which field shows on the right (3 size, 4 modified, 5 permissions)"""
    out = ''
    for f in files:
        if only and f[1] not in only: continue
        cls = f[2] + (' cur' if f[1] == cur else '') + ' ' + (marks or {}).get(f[1], '')
        right = '' if lm is None else (perm(f[lm]) if lm == 5 else f[lm])
        out += fr(f[0], f[1], right, cls, f[6], tick=(ticks or {}).get(f[1]))
    return out

def parent(cur='wallpapers', files=PICS):
    return ''.join(fr(i, n, '', c + (' par' if n == cur else '')) for i, n, c in files)

def crumb(path, hot=None, icon=None):
    parts = path.split('/')
    out = []
    for k, p in enumerate(parts):
        cls = 'here' if k == len(parts) - 1 else ''
        if hot == p: cls += ' hot'
        out.append(f'<span class="{cls}">{p}</span>')
    return f'<span class="path">{"<i>/</i>".join(out)}</span>'

def tabs(items, on=0, hot=None):
    return '<nav class="tabs" aria-label="Tabs">' + ''.join(
        f'<span class="{"on" if k == on else ""}{" hot" if k == hot else ""}"><b>{k + 1}</b>{t}</span>' for k, t in enumerate(items)) + '</nav>'
TABS = ['wallpapers', 'src/hecate', 'downloads']

def sline(mode='NOR', mid='', right='212 GiB free', pos='20/22', cls='', left=None):
    l = left if left is not None else f'{perm("-rw-r--r--")}<span>1.6 MiB</span><span class="sub">9 dec 22:41</span>'
    return f'<div class="sline"><span class="mode {cls}">{mode}</span>{l}<span class="push"></span>{mid}<span class="sub">{right}</span><span>{pos}</span></div>'

def pv_image(name='tarn', w=480, h=300, cap='tarn.png &middot; 3840&times;2400 &middot; png &middot; 1.6 MiB', dith=False, extra=''):
    return f'<div class="pv">{img(name + ("-d" if dith else ""), w, h)}<p class="cap">{cap}</p>{extra}</div>'
def pv_dir(rows): return rows
SOURCES = '''# wallpapers

Night scenes, all drawn for the blobs' palette.

- `tarn.png` and `moonlake.png`: the lake set
- `aurora.png`: the one with the **crescent**
- [credits](credits.odt) for the two photos

## dithering

Run `./dither.sh <file>`; settings in `dither.toml`.
Two tones, Bayer 4x4, pixels doubled.'''
def pv_text(lang='md', src=SOURCES, cap='sources.md &middot; markdown &middot; 12 lines &middot; read-only preview', **kw):
    return f'<div class="pv">{code(lang, src, **kw)}<p class="cap" style="margin-top: auto;">{cap}</p></div>'

WIN = 'position: absolute; left: 40px; top: 64px; width: 1360px; height: 780px;'
COLS = 'grid-template-columns: 180px minmax(0, 1fr) 520px;'
def satchel(title, path, c1, c2, c3, bottom, tab=TABS, tab_on=0, over='', style=WIN, cols=COLS, head=None, hot=None, tab_hot=None, cls=''):
    hd = head or f'<div class="pline"><span class="c2">@</span>{crumb(path, hot)}<span class="c4">&raquo;</span>{tabs(tab, tab_on, tab_hot) if tab else ""}</div>'
    return win(title, f'''<div class="body">{hd}
      <div class="cols" style="{cols}"><div class="col">{c1}</div><div class="col">{c2}</div><div class="col">{c3}</div>{over}</div>
      {bottom}</div>''', style, 'app ' + cls)

def frame(body, title='satchel: ~/pictures/wallpapers', right='', text=''):
    n = note(text, 'left: 40px; right: 40px; bottom: 14px;') if text else ''
    return bar(title, right) + body + n

def boards():
    # 1. Browsing --------------------------------------------------------------------------------
    sel = {'aurora.png': 'sel', 'crescent.png': 'sel', 'dusk.jpg': 'sel', 'pines.png': 'yank'}
    exif = '''<dl class="kvs" style="margin: 0;"><dt>taken</dt><dd>9 dec 2026, 22:41 <span class="sub">&middot; no camera data</span></dd>
      <dt>colour</dt><dd>8-bit rgb, srgb</dd><dt>opens with</dt><dd>scry</dd></dl>'''
    page('SatchelBrowse', 'Satchel: browsing', frame(
        satchel('satchel: ~/pictures/wallpapers', '~/pictures/wallpapers', parent(), listing(cur='tarn.png', marks=sel),
                pv_image(extra=exif),
                sline(mid='<span class="c3">3 selected &middot; 4.1 MiB</span><span class="c6">1 yanked</span>')),
        text='Three columns: where you came from, where you are, what the cursor is on. The header is a prompt line whose path parts are targets; tabs sit at its right. A gold edge is selected, foam is yanked, love is cut. No toolbar, no menu bar.'))

    # 2. Linemodes and row marks -------------------------------------------------------------------
    names = ['dithered', 'aurora.png', 'current.png', 'dither.sh', 'old.png', 'originals.tar.zst', 'sources.md', 'tarn.png', 'zine.pdf']
    def strip(label, key, lm, w):
        return f'''<div class="box" style="width: {w}px; padding: 12px 0 6px;"><span class="bt">{label}</span><span class="br">{key}</span>{listing(lm=lm, cur="tarn.png", only=names)}</div>'''
    owner = [f[:3] + ('cakes users',) + f[4:] for f in WALL]
    owner[21] = owner[21][:3] + ('root root',) + owner[21][4:]
    btime = [f[:3] + (' 3 nov 2026',) + f[4:] for f in WALL]
    strips = (strip('size', 'm s', 3, 300) + strip('modified', 'm m', 4, 312) + strip('permissions', 'm p', 5, 312)
              + f'''<div class="box" style="width: 312px; padding: 12px 0 6px;"><span class="bt">owner</span><span class="br">m o</span>{listing(owner, 3, "tarn.png", only=names)}</div>'''
              + f'''<div class="box" style="width: 312px; padding: 12px 0 6px;"><span class="bt">created</span><span class="br">m b</span>{listing(btime, 3, "tarn.png", only=names)}</div>''')
    marks = ''.join([
        fr('image', 'the row you are on', 'overlay band, rose &raquo;', 'cur'),
        fr('image', 'selected', 'space', 'sel'), fr('image', 'yanked', 'y', 'yank'), fr('image', 'cut', 'x', 'cut'),
        fr('image', 'visual range', 'v', 'vis'),
        fr('folder', 'the folder you are inside', 'parent column', 'dir par'),
        fr('image', 'link', 'badge on the target&rsquo;s icon', '', 'tarn.png'),
        fr('broken', 'broken link', 'dashed page, snapped arrow', 'dim', 'gone.png'),
    ])
    marks2 = ''.join([
        fr('text', 'read-only for you', 'lock', '', extra=ft('locked')),
        fr('drive-usb', 'a mount point', 'drive icon', 'dir'),
        fr('code', 'git: modified', '', '', git='M'), fr('code', 'git: untracked', '', '', git='?'),
        fr('code', 'git: ignored', '', 'dim', git='!'),
        fr('text', '.hidden', 'shown with .', 'dim'),
        fr('image', 'ta<span class="hit">rn</span>.png', 'filter or find match', ''),
        fr('pdf', 'tagged', 'tags from xattrs', '', extra='<span class="tagc" style="margin: 0;">print</span>'),
    ])
    wk = lambda title, items: f'<div class="wk" style="position: static; grid-template-columns: repeat(2, minmax(0, 1fr));"><span class="h">{title}</span>' + ''.join(f'<span><b>{k}</b>{t}</span>' for k, t in items) + '</div>'
    page('SatchelLinemodes', 'Satchel: linemodes and row marks', frame(win('satchel: linemodes', f'''<div class="body" style="gap: 22px; padding-top: 18px;">
      <div style="display: flex; gap: 16px; padding: 0 6px;">{strips}</div>
      <div style="display: grid; grid-template-columns: 430px 430px minmax(0, 1fr); gap: 16px; padding: 0 6px;">
        <div class="box" style="padding: 12px 0 6px;"><span class="bt">row states</span>{marks}</div>
        <div class="box" style="padding: 12px 0 6px;"><span class="bt">row marks</span>{marks2}</div>
        <div style="display: flex; flex-direction: column; gap: 12px;">
          {wk("m &middot; linemode", [("s", "size"), ("m", "modified"), ("b", "created"), ("p", "permissions"), ("o", "owner"), ("n", "none")])}
          {wk(", &middot; sort", [("n", "natural"), ("N", "natural, reversed"), ("m", "modified"), ("M", "modified, reversed"), ("s", "size"), ("e", "extension"), ("t", "type"), ("d", "folders first: on")])}
          <p class="note">Sort and hidden are remembered per folder, in the state dir, never in .directory files.</p>
        </div>
      </div></div>''', 'position: absolute; left: 40px; top: 150px; width: 1360px; height: 590px;', 'app'), 'satchel: linemodes',
        text='Linemodes are the answer to a details view: one key changes what every row carries on its right. One linemode at a time, as in yazi; everything about one file is in the spot.'))

    # 3. The spot ------------------------------------------------------------------------------------
    spot = f'''<div class="spot">
      <p style="display: flex; gap: 10px; align-items: center;">{ft("image", 32)}<span>tarn.png<br><span class="note">png image &middot; opens with scry</span></span>
        <span style="margin-left: auto;" class="c3">&#9733;&#9733;&#9733;&#9733;<span class="c1">&#9733;</span></span></p>
      <dl class="kvs" style="margin: 0;">
        <dt class="h">file</dt>
        <dt>path</dt><dd class="c6">~/pictures/wallpapers/tarn.png</dd>
        <dt>size</dt><dd>1.6 MiB <span class="sub">(1 677 312 bytes)</span></dd>
        <dt>modified</dt><dd>wed 9 dec 2026, 22:41:07</dd><dt>created</dt><dd>tue 3 nov 2026, 19:02:44</dd>
        <dt>accessed</dt><dd>today, 21:30:12</dd>
        <dt>on</dt><dd>/home <span class="sub">&middot; btrfs &middot; 212 GiB free of 931</span></dd>
        <dt class="h">access</dt>
        <dt>mode</dt><dd>{perm("-rw-r--r--")} <span class="sub">0644</span> <span class="kbd">c</span></dd>
        <dt>owner</dt><dd>cakes <span class="sub">&middot; group</span> users <span class="kbd">o</span> <span class="root">as root</span></dd>
        <dt class="h">image</dt>
        <dt>pixels</dt><dd>3840 &times; 2400 <span class="sub">&middot; 8-bit rgb</span></dd>
        <dt>exif</dt><dd class="sub">none</dd>
        <dt class="h">yours</dt>
        <dt>tags</dt><dd><span class="tagc">lake</span><span class="tagc">current</span><span class="kbd">t</span></dd>
        <dt>comment</dt><dd>the one on the lock screen <span class="kbd">C</span></dd>
        <dt>rating</dt><dd>4 of 5 <span class="kbd">1-5</span></dd>
        <dt class="h">git</dt>
        <dt>status</dt><dd class="sub">not in a repository</dd>
        <dt class="h">checksums</dt>
        <dt>sha-256</dt><dd><span class="c7">9f2c&hellip;e41a</span> <span class="sub">&middot; press</span> <span class="kbd">s</span> <span class="sub">for sha-1, md5</span></dd>
      </dl>
      <p class="note" style="margin-top: auto;">Tags, comment and rating are the xattrs Dolphin writes, so they show there too.</p></div>'''
    page('SatchelSpot', 'Satchel: the spot (Tab)', frame(
        satchel('satchel: ~/pictures/wallpapers', '~/pictures/wallpapers', parent(), listing(cur='tarn.png'), spot,
                sline('SPOT', cls='vis', mid=f'<span class="sub">{kbd("j k")} row {kbd("c")} chmod {kbd("y")} copy value {kbd("tab")} close</span>')),
        text='Tab opens the spot over the preview: everything about the file under the cursor, and the same keys edit it. It replaces the information panel and the properties dialog.'))

    # 4. Goto ----------------------------------------------------------------------------------------
    goto = '<div class="wk">' + ''.join(
        f'<span class="h">{h}</span>' + ''.join(f'<span><b>{k}</b>{t}{("<i>" + m + "</i>") if m else ""}</span>' for k, t, m in items)
        for h, items in [
            ('g &middot; go to', [('h', '~', ''), ('d', 'downloads', ''), ('D', 'documents', ''), ('p', 'pictures', ''), ('m', 'music', ''), ('v', 'videos', ''), ('c', '~/.config', ''), ('/', 'root', '')]),
            ('bookmarks &middot; shared with dolphin and gtk', [('1', 'icloud drive', ''), ('2', '~/src', ''), ('3', '/etc/cakeos', ''), ('b', 'add this folder', '')]),
            ('drives', [('u', f'{ft("drive-usb")} SANDISK', '29 GiB &middot; E eject'), ('U', f'{ft("locked")} backup', 'luks &middot; locked'), ('i', f'{ft("drive-internal")} games', '/mnt/games'), ('I', f'{ft("drive-phone")} pixel 9', 'mtp')]),
            ('remotes', [('s', f'{ft("drive-network")} universe.local', 'sftp &middot; mounted'), ('S', f'{ft("drive-network")} nas/media', 'smb'), ('n', 'connect to server&hellip;', ''), ('', '', '')]),
            ('elsewhere', [('t', 'trash', '41 items'), ('r', 'recent', ''), ('g', 'top of the list', ''), ('space', 'type a path', '')]),
        ]) + '</div>'
    sub = ''.join(fr('image', n, s) for n, s in [('aurora.png', '212 KiB'), ('crescent.png', '140 KiB'), ('dusk.png', '96 KiB'), ('hollow.png', '201 KiB'),
                                                   ('moonlake.png', '188 KiB'), ('pines.png', '176 KiB'), ('ridge.png', '101 KiB'), ('tarn.png', '190 KiB')])
    page('SatchelGoto', 'Satchel: goto and which-key hints', frame(
        satchel('satchel: ~/pictures/wallpapers', '~/pictures/wallpapers', parent(), listing(cur='dithered'), sub,
                sline(left=f'{perm("drwxr-xr-x")}<span>14 items</span><span class="sub">12 dec 21:10</span>', mid='<span class="c3">g</span>', pos='1/22'), over=goto),
        text='After a prefix key a hint lists what can follow. g is also the places panel: XDG folders, the bookmarks Dolphin and GTK share, drives from udisks (mount, eject, unlock) and remotes through GVfs.'))

    # 5. The prompt line: a conflict, and the other questions ---------------------------------------
    ask = f'''<div class="ask gold">
      <div class="q"><span class="c3">paste</span><span>3 files into</span><span class="c6">~/pictures/wallpapers</span><span class="sub" style="margin-left: auto;">2 of 3 &middot; <span class="c3">tarn.png is already here</span></span></div>
      <div style="display: grid; grid-template-columns: 7ch 16px 22ch 10ch 14ch auto; gap: 2px 2ch; align-items: center;">
        <span class="c1">here</span>{ft("image")}<span>tarn.png</span><span>1.6 MiB</span><span class="sub">9 dec 22:41</span><span class="sub">3840&times;2400</span>
        <span class="c1">coming</span>{ft("image")}<span>tarn.png</span><span>2.3 MiB</span><span class="sub">12 dec 20:05</span><span class="c6">5120&times;3200 &middot; newer, larger</span></div>
      <div class="opts">{btn("overwrite", "c2", "o")}{btn("skip", "c1", "s")}{btn("keep both", "c6", "k")}<span class="sub">as tarn (1).png</span>
        <span style="margin-left: 3ch;">{chip("apply to the rest", False)} {kbd("a")}</span><span class="sub" style="margin-left: auto;">{kbd("esc")} stop here &middot; what is done can be undone with {kbd("u")}</span></div></div>'''
    box = lambda t, body, w=430: f'<div class="box" style="width: {w}px; background: var(--color-surface);"><span class="bt">{t}</span>{body}</div>'
    others = f'''<div style="position: absolute; left: 40px; top: 660px; display: flex; gap: 16px;">
      {box("r &middot; rename", f'<div class="ask" style="border: 0; padding: 0;"><div class="q"><span class="c3">rename</span><span class="fld on" style="flex: 1 1 auto;"><span class="selx">tarn</span>.png{CARET}</span></div><p class="note">The name is selected, the extension is not. A selection opens bulk rename.</p></div>')}
      {box("D &middot; delete for good", f'<div class="ask love" style="border: 0; padding: 0;"><div class="q"><span class="c2">delete</span><span>3 files for good?</span><span class="sub">4.1 MiB &middot; no undo</span></div><div class="opts">{btn("delete", "c2", "y")}{btn("no", "c1", "n")}<span class="sub">d sends them to the trash instead</span></div></div>')}
      {box("an encrypted archive", f'<div class="ask gold" style="border: 0; padding: 0;"><div class="q"><span class="c3">password</span><span class="fld on" style="flex: 1 1 auto;"><span class="c7">&bull;&bull;&bull;&bull;&bull;&bull;&bull;</span>{CARET}</span></div><p class="note">private.7z is encrypted. Kept for this window only.</p></div>', 448)}</div>'''
    page('SatchelPrompt', 'Satchel: the prompt line, with a conflict', frame(
        satchel('satchel: ~/pictures/wallpapers', '~/pictures/wallpapers', parent(), listing(cur='tarn.png', marks={'tarn.png': 'hot'}),
                pv_image(extra='<p class="note">The file already here. <span class="c3">Tab</span> shows the incoming one.</p>'), ask,
                style='position: absolute; left: 40px; top: 64px; width: 1360px; height: 560px;') + others,
        text='Questions are asked in the line at the bottom, where the status was, never in a dialog. A conflict shows both files and asks once per name; errors show in the same line for a few seconds.'))

    # 6. Tasks -----------------------------------------------------------------------------------------
    def task(icon, name, right, d, pct=None, ink='', cur=False, root=False):
        r = ' <span class="root">as root</span>' if root else ''
        p = progress(pct, ink) if pct is not None else ''
        return f'<div class="task{" cur" if cur else ""}">{icon}<span>{name}{r}</span><span class="sub">{right}</span>{p}<span class="d">{d}</span></div>'
    tasks = f'''<div class="sheet" style="left: 230px; top: 70px; width: 860px;">
      <div class="hd"><span><span class="c3">w</span> &middot; tasks <span class="sub">2 running &middot; 1 paused &middot; 1 failed</span></span><span class="note">{kbd("space")} pause {kbd("x")} cancel {kbd("enter")} show the folder {kbd("u")} undo a finished one</span></div>
      <div class="hr" style="margin: 0;"></div>
      {task(ic("copy"), "copy 212 files to /run/media/cakes/SANDISK/wallpapers", "41% &middot; 38 MiB/s &middot; 1 m 12 s left", "unsorted/2024-08-14_2231.png &middot; 1.9 of 4.6 GiB &middot; syncs before it says done", 41, "", True)}
      {task(ic("archive"), "extract originals.tar.zst here", "68% &middot; 2 conflicts skipped", "originals/2025/ridge-full.png", 68, "foam")}
      {task(ic("pause"), "move timelapse.mkv to universe.local:/srv/media", "paused at 12%", "across filesystems: copies, checks the size, then removes the source", 12, "gold")}
      {task(ic("lock"), "copy hecate.toml to /etc/cakeos/gen", "done &middot; 2 s ago", "asked for your password once; ran through hecate-satchel-helper", None, root=True)}
      {task(ic("trash", 16), "trash 14 files", "done &middot; 1 min ago", "u puts them back")}
      {task(ic("stop", 16, "love"), '<span class="c2">copy cakeos.iso to SANDISK</span>', '<span class="c2">no space left</span>', "stopped at 2.9 of 3.4 GiB &middot; the partial file was removed &middot; nothing was changed at the source", 85, "love")}
    </div>'''
    page('SatchelTasks', 'Satchel: tasks (w)', frame(
        satchel('satchel: ~/pictures/wallpapers', '~/pictures/wallpapers', parent(), listing(cur='tarn.png'), pv_image(dith=True),
                sline('TASK', mid=f'<span>{ic("copy")} 2 tasks {bar8(47)} 47%</span>'), over=tasks),
        text='File operations are tasks: speed, time left, the file in hand, pause and cancel. A cancelled or failed copy removes its partial file. Work that needs root says so on its row. The status line keeps the total while the list is closed.'))

    # 7. Trash -----------------------------------------------------------------------------------------
    tr = [('image', 'ridge-old.jpg', '', '~/pictures/wallpapers', 'today 21:02', '910 KiB'), ('folder', 'node_modules', 'dir', '~/src/site', 'today 19:40', '412 MiB'),
          ('archive', 'cakeos-2026.11.iso', '', '~/downloads', 'yesterday', '3.4 GiB'), ('text', 'notes (1).md', '', '~/documents', 'yesterday', '2.0 KiB'),
          ('video', 'clip-0412.mp4', '', '~/videos/clips', '10 dec', '88 MiB'), ('image', 'screenshot-0231.png', '', '~/pictures/screenshots', '10 dec', '1.1 MiB'),
          ('image', 'screenshot-0232.png', '', '~/pictures/screenshots', '10 dec', '1.0 MiB'), ('pdf', 'invoice-draft.pdf', '', '~/documents/tax', '8 dec', '96 KiB'),
          ('document', 'letter.odt', '', '/run/media/cakes/SANDISK', '7 dec', '22 KiB'), ('unknown', 'core.4412', '', '~/src/hecate', '6 dec', '1.2 GiB')]
    trows = ''.join(fr(i, n, f'<span style="display: inline-block; width: 26ch; overflow: hidden; text-overflow: ellipsis; vertical-align: bottom;" class="c6">{o}</span><span style="display: inline-block; width: 12ch;">{d}</span><span style="display: inline-block; width: 9ch; text-align: right;" class="c1">{s}</span>',
                       c + (' cur' if n == 'cakeos-2026.11.iso' else '') + (' sel' if 'screenshot' in n else '')) for i, n, c, o, d, s in tr)
    places = ''.join(fr(i, n, m, c) for i, n, m, c in [('folder', '~', '', 'dir'), ('drive-usb', 'SANDISK', '', 'dir'), ('trash', 'trash', '41', 'dir par')])
    tprev = f'''<div class="pv"><p style="display: flex; gap: 10px; align-items: center;">{ft("disk-image", 32)}<span>cakeos-2026.11.iso<br><span class="note">disk image &middot; 3.4 GiB</span></span></p>
      <dl class="kvs" style="margin: 0;"><dt>was in</dt><dd class="c6">~/downloads</dd><dt>deleted</dt><dd>fri 11 dec 2026, 16:22</dd><dt>trash of</dt><dd>/home <span class="sub">&middot; ~/.local/share/Trash</span></dd><dt>expires</dt><dd class="sub">never (no auto-empty)</dd></dl>
      <p class="note">letter.odt sits in the stick&rsquo;s own .Trash-1000, so trashing it copied nothing.</p></div>'''
    page('SatchelTrash', 'Satchel: the trash', frame(
        satchel('satchel: trash', 'trash:', places, trows, tprev,
                sline(left=f'<span>{ft("trash")} 41 items &middot; 5.2 GiB</span>', mid=f'<span class="sub">{kbd("r")} restore {kbd("D")} delete for good {kbd("E")} empty the trash</span><span class="c3">2 selected</span>', right='where &middot; when &middot; size', pos='3/41'),
                tab=['wallpapers', 'src/hecate', 'trash'], tab_on=2, cols='grid-template-columns: 180px minmax(0, 1fr) 400px;'),
        'satchel: trash',
        text='The trash is a place like any other. Its linemode is where the file was and when it went; r restores it (asking in the prompt line if something took its place). Each drive keeps its own trash.'))

    # 8. Search ----------------------------------------------------------------------------------------
    res = [('code', 'crates/hecate-shell/src/services/images/', 'dither.rs', '14', 'pub fn <span class="hit">dither</span>_bayer(img: &amp;RgbaImage, tones: [Rgb; 2])', 'M'),
           ('code', 'crates/hecate-shell/src/services/images/', 'dither.rs', '61', 'fn <span class="hit">dither</span>_row(row: &amp;mut [u8], y: u32) {', 'M'),
           ('code', 'crates/hecate-shell/src/services/images/', 'thumbs.rs', '208', 'if cfg.<span class="hit">dither</span> { out = dither_bayer(&amp;out, HAIIRO) }', ''),
           ('code', 'crates/hecate/src/render/', 'blobs.rs', '33', '// ordered <span class="hit">dither</span>, 6px cells', ''),
           ('code', 'crates/hecate/src/render/', 'pixelate.rs', '90', 'let d = <span class="hit">dither</span>::threshold(x, y);', ''),
           ('config', 'crates/haiiro-iced/', 'Cargo.toml', '18', '<span class="hit">dither</span> = { path = "../dither" }', '?'),
           ('text', 'docs/', 'shell.md', '412', 'Wallpapers are <span class="hit">dither</span>ed to two tones unless', ''),
           ('text', 'docs/', 'shell.md', '430', '`background.<span class="hit">dither</span> = false` keeps the colours.', ''),
           ('code', 'nix/haiiro/', 'kitty.nix', '7', '# no <span class="hit">dither</span>ing here: terminals take the palette', ''),
           ('config', 'resources/', 'config.default.toml', '96', '<span class="hit">dither</span> = true', '')]
    srows = ''.join(fr(i, f'<span class="c1">{d}</span>{n}<span class="c7">:{l}</span>', f'<span style="display: inline-block; width: 50ch; overflow: hidden; text-overflow: ellipsis; vertical-align: bottom; color: var(--color-text);">{m}</span>',
                       'cur' if l == '14' else '', git=g) for i, d, n, l, m, g in res)
    rs = '''use image::{Rgb, RgbaImage};

/// Two tones, ordered: the design
/// system's photo treatment.
const BAYER: [[u8; 4]; 4] = [
    [0, 8, 2, 10], [12, 4, 14, 6],
    [3, 11, 1, 9], [15, 7, 13, 5],
];

pub fn dither_bayer(img: &RgbaImage, tones: [Rgb; 2])
    -> RgbaImage
{
    let mut out = img.clone();
    for (y, row) in out.rows_mut().enumerate() {
        dither_row(row, y as u32);
    }'''
    page('SatchelSearch', 'Satchel: search results', frame(
        satchel('satchel: search in ~/src/hecate', '~/src/hecate', '', srows,
                pv_text('nix', rs, 'dither.rs &middot; rust &middot; line 14 of 122', start=5, cur=14, find=[('dither', 'at')]),
                sline('FIND', left=f'<span class="c3">S</span><span class="fld on" style="min-width: 24ch;">dither{CARET}</span><span class="sub">by content &middot; rg&rsquo;s rules &middot; .gitignore respected</span>',
                      mid=f'<span>{bar8(64, "foam")} searching &middot; 2.1 s &middot; {kbd("esc")} stops</span>', right='38 matches in 12 files', pos='1/38'),
                tab=TABS, tab_on=1, cols='grid-template-columns: 0 minmax(0, 1fr) 470px;',
                head=f'<div class="pline"><span class="c2">@</span>{crumb("~/src/hecate")}<span class="c4">&raquo;</span><span class="c3">rg</span><span>dither</span>{tabs(TABS, 1)}</div>'),
        'satchel: search in ~/src/hecate',
        text='s finds by name, S by content. Results stream into a list that behaves like a folder: move, preview, select, yank, open at the line. Built in, no indexer; a search that takes more than a second shows its progress and can be stopped.'))

    # 9. Bulk rename -----------------------------------------------------------------------------------
    old = ['aurora.png', 'crescent.png', 'dusk.jpg', 'hollow.png', 'moonlake.png', 'pines.png', 'ridge.jpg', 'tarn.png']
    new = ['night-01-aurora.png', 'night-02-crescent.png', 'night-03-dusk.jpg', 'night-04-hollow.png', 'night-05-moonlake.png', 'night-06-pines.png', 'night-07-pines.png', 'night-08-tarn.png']
    ed = code('txt', '\n'.join(new[:6] + ['night-07-pines.png', 'night-08-tarn.png']), cur=7, err=(7,), post={7: CARET})
    diff = ''.join(f'<div class="fr{" hot" if k == 6 else ""}">{ft("image")}<span class="nm"><span class="sub">{o}</span> <span class="c4">&rarr;</span> <span class="{"c2" if k in (5, 6) else ""}">{n}</span></span>{"<span class=\"lm c2\">same name twice</span>" if k in (5, 6) else ""}</div>' for k, (o, n) in enumerate(zip(old, new)))
    rename = f'''<div class="sheet" style="left: 40px; top: 40px; right: 40px; bottom: 60px; flex-direction: row; gap: 0; padding: 0;">
      <div style="flex: 1 1 0; min-width: 0; display: flex; flex-direction: column; border-right: 1px solid var(--ink-hairline);">
        <p style="padding: 8px 12px;"><span class="c3">rename</span> 8 files <span class="sub">&middot; one name per line &middot; the editor&rsquo;s keys</span></p>
        <div style="flex: 1 1 auto; padding: 4px 0;">{ed}</div>
        <div class="sline" style="padding: 6px 12px;"><span class="mode ins">INS</span><span class="sub">7:19</span><span class="push"></span><span class="sub">{kbd("esc")} normal {kbd(":w")} apply {kbd(":q")} leave</span></div></div>
      <div style="flex: 1 1 0; min-width: 0; display: flex; flex-direction: column;">
        <p style="padding: 8px 12px;">what will change <span class="sub">&middot; 8 renames &middot;</span> <span class="c2">1 clash</span></p>
        <div style="flex: 1 1 auto; padding: 4px 0;">{diff}</div>
        <p class="note" style="padding: 8px 12px;">Nothing is renamed until there is no clash. It applies as one task, and one <span class="kbd">u</span> undoes all eight.</p></div></div>'''
    allsel = {n: 'sel' for n in old}
    page('SatchelRename', 'Satchel: bulk rename', frame(
        satchel('satchel: ~/pictures/wallpapers', '~/pictures/wallpapers', parent(), listing(cur='tarn.png', marks=allsel), pv_image(dith=True),
                sline(mid='<span class="c3">8 selected &middot; 11.7 MiB</span>'), over=rename),
        text='r on a selection opens the editor widget with one name per line, the way yazi hands the list to $EDITOR, without leaving the window. The right side shows what will happen before anything does.'))

    # 10. Connect to server ----------------------------------------------------------------------------
    conn = '<div class="wk" style="grid-template-columns: repeat(2, minmax(0, 1fr));">' + '<span class="h">saved &middot; tab completes, enter mounts</span>' + ''.join(
        f'<span class="{c}"><b>{k}</b>{ft("drive-network")} {t}<i>{m}</i></span>' for k, t, m, c in [
            ('1', 'sftp://cakes@universe.local/srv/media', 'key &middot; mounted', 'on'), ('2', 'smb://nas/media', 'asks for a password', ''),
            ('3', 'davs://cloud.haiiro.moe/remote.php/dav', 'keyring', ''), ('4', 'ftp://192.168.1.40', 'anonymous', '')]) + \
        '<span class="h">schemes</span><span><b>sftp://</b>ssh, keys from the agent</span><span><b>smb://</b>windows shares</span><span><b>dav:// davs://</b>webdav</span><span><b>ftp:// mtp:// afc://</b>ftp, phones, apple devices</span></div>'
    cask = f'''<div class="ask"><div class="q"><span class="c3">connect</span><span class="fld on" style="flex: 1 1 auto;">sftp://cakes@uni<span class="sub">verse.local/srv/media</span>{CARET}</span>{chip("remember", True)}</div>
      <p class="note">Mounted by GVfs under /run/user/1000/gvfs and shown as a drive in goto. On remotes, thumbnails and content sniffing are off unless you turn them on.</p></div>'''
    page('SatchelConnect', 'Satchel: connect to server', frame(
        satchel('satchel: ~/pictures/wallpapers', '~/pictures/wallpapers', parent(), listing(cur='tarn.png'), pv_image(dith=True), cask, over=conn),
        text='g n asks for an address in the prompt line, with the saved ones above it. A password, when the server wants one, is the next question in the same line; "remember" hands it to the keyring.'))

    # 11. Mouse: context menu, select markers, rubber band --------------------------------------------
    menu = f'''<div class="menu" style="left: 420px; top: 236px; width: 330px;">
      <div class="mi on">{ic("play")}<span class="grow">open in scry</span>{kbd("enter")}</div>
      <div class="mi">{ic("search")}<span class="grow">open with&hellip;</span>{kbd("O")}</div>
      <div class="mi">{app("scribe")}<span class="grow">open in scribe</span>{kbd("e")}</div>
      <div class="hr"></div>
      <div class="mi">{ic("copy")}<span class="grow">yank</span>{kbd("y")}</div>
      <div class="mi">{ic("copy", 16, "love")}<span class="grow">cut</span>{kbd("x")}</div>
      <div class="mi">{ic("paste")}<span class="grow">paste <span class="sub">1 file</span></span>{kbd("p")}</div>
      <div class="mi">{ic("link")}<span class="grow">copy path</span>{kbd("c c")}</div>
      <div class="hr"></div>
      <div class="mi">{ic("file-text")}<span class="grow">rename 3</span>{kbd("r")}</div>
      <div class="mi">{ic("archive")}<span class="grow">compress&hellip;</span>{kbd("; z")}</div>
      <div class="mi">{ic("image")}<span class="grow">set as wallpaper</span></div>
      <div class="mi">{ic("trash")}<span class="grow">trash</span>{kbd("d")}</div>
      <div class="hr"></div>
      <div class="mi">{ic("settings")}<span class="grow">checksums</span></div>
      <div class="mi">{ic("file")}<span class="grow">properties <span class="sub">the spot</span></span>{kbd("tab")}</div>
      <div class="mi"><span style="width: 16px;"></span><span class="grow c7">dither to haiiro <span class="sub">your [[action]]</span></span></div>
    </div><span class="ptr" style="left: 410px; top: 226px;"></span>
    <div class="band" style="left: 300px; top: 78px; width: 250px; height: 78px;"></div>'''
    tick = {'aurora.png': True, 'credits.odt': True, 'crescent.png': True, 'current.png': False}
    page('SatchelMenu', 'Satchel: mouse, context menu', frame(
        satchel('satchel: ~/pictures/wallpapers', '~/pictures/wallpapers', parent(), listing(cur='crescent.png', marks={'aurora.png': 'sel', 'credits.odt': 'sel', 'crescent.png': 'sel'}, ticks=tick),
                pv_image('crescent', cap='crescent.png &middot; 3840&times;2400 &middot; png &middot; 1.2 MiB'),
                sline(mid='<span class="c3">3 selected &middot; 3.3 MiB</span>', pos='6/22', left=f'{perm("-rw-r--r--")}<span>1.2 MiB</span><span class="sub">9 dec 22:14</span>'), over=menu),
        text='The mouse does everything the keys do. A marker under the pointer selects without modifiers, a drag on empty space draws a band, right click lists the same actions with their keys, so the menu teaches them. Entries are Satchel&rsquo;s own; yours come from [[action]] in its config.'))

    # 12. Drag and drop: the drop menu ----------------------------------------------------------------
    drag = f'''<div style="position: absolute; left: 96px; top: 150px; display: flex; flex-direction: column; gap: 4px; padding: 6px; background: var(--color-overlay); border: 1px solid var(--color-rose);">
        <span style="display: flex; gap: 4px;">{img("aurora-t", 60, 38)}{img("crescent-t", 60, 38)}{img("dusk-t", 60, 38)}</span><span class="note">3 files &middot; 4.1 MiB</span></div>
      <span class="ptr" style="left: 84px; top: 138px;"></span>
      <div class="menu" style="left: 250px; top: 120px; min-width: 300px;">
        <div class="mi" style="color: var(--color-subtle);"><span class="grow">3 files to SANDISK <span class="c3">(another drive)</span></span></div><div class="hr"></div>
        <div class="mi on">{ic("copy")}<span class="grow">copy here</span>{kbd("ctrl")}</div>
        <div class="mi">{ic("paste")}<span class="grow">move here</span>{kbd("shift")}</div>
        <div class="mi">{ic("link")}<span class="grow">link here</span>{kbd("ctrl shift")}</div>
        <div class="hr"></div><div class="mi"><span style="width: 16px;"></span><span class="grow sub">cancel</span>{kbd("esc")}</div></div>'''
    usb = [('folder', 'SANDISK', 'dir par'), ('folder', '~', 'dir')]
    usbl = ''.join(fr(i, n, s, c + (' hot cur' if n == 'wallpapers' else '')) for i, n, c, s in [('folder', 'documents', 'dir', '6 items'), ('folder', 'wallpapers', 'dir', '212 items'), ('disk-image', 'cakeos-2026.12.iso', '', '3.4 GiB'), ('text', 'readme.txt', '', '380 B')])
    page('SatchelDrop', 'Satchel: drag and drop, the drop menu', frame(
        satchel('satchel: /run/media/cakes/SANDISK', 'SANDISK', ''.join(fr("drive-usb" if n == "SANDISK" else i, n, '', c) for i, n, c in usb), usbl,
                ''.join(fr('image', n, s) for n, s in [('2024-08-14_2231.png', '2.2 MiB'), ('2024-08-14_2240.png', '2.4 MiB'), ('2024-09-02_0107.png', '1.9 MiB')]),
                sline(left=f'<span>{ft("drive-usb")} SANDISK &middot; exfat</span>', right='24 GiB free of 29', pos='2/4', mid='<span class="c4">drop: copy, move or link?</span>'),
                tab=['wallpapers', 'src/hecate', 'SANDISK'], tab_on=2, tab_hot=None, over=drag),
        'satchel: /run/media/cakes/SANDISK',
        text='Files dragged in from Zen, Dolphin or another Satchel window. Same drive: move. Another drive with no modifier: this menu. Hovering a folder, a tab or a path part for 700 ms opens it. Dragging out works the same way, with the thumbnails as the drag icon.'))

    # 13. Help -------------------------------------------------------------------------------------------
    groups = [('move', [('h j k l', 'left, down, up, right'), ('g g &middot; G', 'top, bottom'), ('H &middot; L', 'back, forward'), ('J &middot; K', 'scroll the preview'), ('z &middot; Z', 'jump (zoxide), fuzzy')]),
              ('find', [('/ &middot; ?', 'find next, previous'), ('f', 'filter this folder'), ('s &middot; S', 'search name, content'), ("' a", 'jump to mark a'), ('M a', 'set mark a')]),
              ('select', [('space', 'select and move on'), ('v &middot; V', 'visual, unselect'), ('ctrl a', 'all'), ('ctrl r', 'invert'), ('esc', 'clear')]),
              ('do', [('y &middot; x &middot; p', 'yank, cut, paste'), ('P', 'paste over'), ('d &middot; D', 'trash, delete'), ('a', 'create (name/ = folder)'), ('r', 'rename'), ('u &middot; U', 'undo, redo'), ('- &middot; _', 'link here')]),
              ('open', [('enter &middot; o', 'open'), ('O', 'open with'), ('e', 'scribe'), ('T', 'terminal here'), ('; &middot; :', 'run a command')]),
              ('look', [('.', 'hidden files'), (', &hellip;', 'sort'), ('m &hellip;', 'linemode'), ('tab', 'the spot'), ('w', 'tasks'), ('t &middot; 1-9', 'tabs')])]
    cols = ''.join(f'<div><p class="lab" style="padding-bottom: 4px;">{g}</p>' + ''.join(f'<p style="display: flex; gap: 1ch; white-space: nowrap;"><span class="c3" style="width: 11ch; flex: none;">{k}</span><span>{t}</span></p>' for k, t in items) + '</div>' for g, items in groups)
    helpsheet = f'''<div class="sheet" style="left: 40px; top: 90px; right: 40px; gap: 12px; padding-bottom: 16px;">
      <div class="hd"><span><span class="c3">~</span> &middot; keys <span class="sub">from ~/.config/hecate-satchel/keymap.toml, yazi&rsquo;s format</span></span><span class="fld on" style="min-width: 28ch;"><span class="c1">filter &raquo; </span>{CARET}</span></div>
      <div class="hr" style="margin: 0;"></div>
      <div style="display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 16px 32px;">{cols}</div>
      <div class="hr" style="margin: 0;"></div>
      <p><span class="lab">also, for hands that know dolphin</span> &nbsp; {kbd("ctrl c")} {kbd("ctrl x")} {kbd("ctrl v")} {kbd("ctrl z")} {kbd("f2")} {kbd("del")} {kbd("ctrl l")} {kbd("ctrl t")} {kbd("alt &larr;")} {kbd("f5")}</p>
      <div class="info"><span><span class="c3">3 lines of your keymap do nothing here</span> <span class="sub">&middot; plugin smart-enter &middot; plugin git &middot; shell --block lazygit</span></span><span class="push"><span class="sub">plugins aren&rsquo;t supported yet</span></span></div>
    </div>'''
    page('SatchelHelp', 'Satchel: help (~)', frame(
        satchel('satchel: ~/pictures/wallpapers', '~/pictures/wallpapers', parent(), listing(cur='tarn.png'), pv_image(dith=True), sline('HELP'), over=helpsheet),
        text='~ or F1 lists every key from the keymap in use, filtered as you type. A yazi keymap carries over; commands that don&rsquo;t exist here are listed, not fatal.'))

    # 14. Inside an archive ---------------------------------------------------------------------------
    arow = ''.join(fr(i, n, s, c + (' cur' if n == 'ridge-full.png' else '')) for i, n, c, s in [
        ('folder', 'raw', 'dir', '9 items'), ('image', 'aurora-full.png', '', '18 MiB'), ('image', 'moonlake-full.png', '', '22 MiB'), ('image', 'ridge-full.png', '', '14 MiB'),
        ('archive', 'layers.zip', '', '310 MiB'), ('text', 'notes.txt', '', '2.2 KiB')])
    ap = ''.join(fr(i, n, '', c) for i, n, c in [('folder', '2024', 'dir'), ('folder', '2025', 'dir par'), ('text', 'index.md', '')])
    page('SatchelArchive', 'Satchel: inside an archive', frame(
        satchel('satchel: originals.tar.zst/2025', '~/pictures/wallpapers/originals.tar.zst/2025', ap, arow,
                pv_image('ridge', cap='ridge-full.png &middot; 7680&times;4800 &middot; read from the archive, nothing unpacked'),
                sline('NOR', left=f'<span>{ft("archive")} inside originals.tar.zst</span><span class="sub">tar + zstd &middot; 2.1 GiB packed &middot; writable</span>',
                      mid=f'<span class="sub">{kbd("y")} then {kbd("p")} elsewhere extracts just those &middot; {kbd("; e")} extract here</span>', right='', pos='4/6'),
                head=f'<div class="pline"><span class="c2">@</span><span class="path"><span>~</span><i>/</i><span>pictures</span><i>/</i><span>wallpapers</span><i>/</i><span class="c3">{ft("archive")} originals.tar.zst</span><i>/</i><span class="here">2025</span></span><span class="c4">&raquo;</span>{tabs(TABS, 0)}</div>'),
        'satchel: originals.tar.zst/2025',
        text='An archive is a folder you walk into. Columns, linemodes, the spot and previews work inside; a zip inside a tar opens in place. Paste into it or delete inside it rewrites the archive; rar and iso stay read-only. No Ark.'))

def chooser():
    # The portal's file chooser: the same browser as a dialog of the asking app, with one more row
    APPWIN = lambda title, inner: f'''<section class="window" style="position: absolute; left: 40px; top: 64px; width: 1360px; height: 770px;"><span class="section-header">{title}</span>
        <div class="dith lo" style="position: absolute; inset: 10px; opacity: .5;"></div>{inner}</section><div class="veil" style="top: 40px;"></div>'''
    DLG = 'position: absolute; left: 170px; top: 110px; width: 1100px; height: 640px;'
    DCOLS = 'grid-template-columns: 170px minmax(0, 1fr) 380px;'
    def places(on):
        return ''.join(fr(i, n, '', 'dir' + (' par' if n == on else '')) for i, n in [('folder', 'home'), ('folder', 'downloads'), ('folder', 'documents'), ('folder', 'pictures'), ('folder', 'icloud drive'), ('drive-usb', 'SANDISK'), ('drive-network', 'universe')])
    plc = places('pictures')
    imgs = [f for f in WALL if f[0] in ('folder', 'image')]
    def bottom(rows): return f'<div class="ask" style="gap: 8px;">{rows}</div>'
    # open
    b = bottom(f'''<div class="q"><span class="c1" style="width: 7ch;">show</span>{seg(["images", "all files"], 0)}<span class="sub">*.png *.jpg *.webp *.avif</span>
          <span style="margin-left: 4ch;" class="c1">discord asks</span>{chip("compress", True)}{chip("mark as spoiler", False)}</div>
        <div class="q"><span class="c3">2 selected</span><span class="sub">aurora.png, tarn.png &middot; 3.7 MiB</span><span style="margin-left: auto; display: flex; gap: 8px;">{btn("cancel", "c1", "esc")}{btn("open 2", "c3", "enter")}</span></div>''')
    dlg = satchel('satchel: open for discord', '~/pictures/wallpapers', plc, listing(imgs, cur='tarn.png', marks={'aurora.png': 'sel', 'tarn.png': 'sel'}), pv_image('tarn', 360, 225, 'tarn.png &middot; 3840&times;2400 &middot; 1.6 MiB'), b, tab=None, style=DLG, cols=DCOLS, cls='gold')
    page('ChooserOpen', 'File chooser: open', bar('discord: #screenshots') + APPWIN('discord: #screenshots', '') + dlg +
         note('The file chooser is Satchel itself, opened as a dialog of the app that asked (a gold frame, like everything that speaks for another program). All its keys work; the row above the buttons holds the app&rsquo;s filters and its own choices.', 'left: 40px; right: 40px; bottom: 14px;'))
    # save
    b = bottom(f'''<div class="q"><span class="c3" style="width: 7ch;">save as</span><span class="fld on" style="flex: 1 1 auto;"><span class="selx">hecate-portal-plan</span>.pdf{CARET}</span>{seg(["pdf", "all files"], 0)}</div>
        <div class="q"><span class="c3">zine.pdf is in this folder</span><span class="sub">a name that exists asks before it is replaced</span><span style="margin-left: auto; display: flex; gap: 8px;">{btn("cancel", "c1", "esc")}{btn("save", "c3", "enter")}</span></div>''')
    docs = [('folder', 'tax', 'dir', '12 items'), ('folder', 'letters', 'dir', '4 items'), ('pdf', 'hecate-portal-plan.pdf', '', '412 KiB'), ('pdf', 'zine.pdf', '', '4.4 MiB'), ('document', 'notes.odt', '', '18 KiB')]
    drows = ''.join(fr(i, n, s, c + (' hot' if n == 'hecate-portal-plan.pdf' else '')) for i, n, c, s in docs)
    over = f'''<div class="ask gold" style="position: absolute; left: 0; right: 0; bottom: 0; background: var(--color-surface); padding: 8px 10px;"><div class="q"><span class="c3">replace</span><span>hecate-portal-plan.pdf?</span><span class="sub">412 KiB &middot; today 18:02</span><span style="margin-left: auto; display: flex; gap: 8px;">{btn("replace", "c2", "y")}{btn("no", "c1", "n")}</span></div></div>'''
    dlg = satchel('satchel: save from zen', '~/documents', places('documents'),
                  drows, f'<div class="pv">{ft("pdf", 48)}<p>hecate-portal-plan.pdf</p><p class="cap">pdf &middot; 38 pages &middot; 412 KiB &middot; today 18:02</p><p class="note">The file that would be replaced.</p></div>', b, tab=None, style=DLG, cols=DCOLS, cls='gold', over=over)
    page('ChooserSave', 'File chooser: save', bar('zen: cakeos pull request #23') + APPWIN('zen: cakeos pull request #23', '') + dlg +
         note('Saving adds a name field (the stem is selected, the extension follows the filter). Replacing a file is asked in the prompt line, inside the dialog. It starts in the last folder this app used.', 'left: 40px; right: 40px; bottom: 14px;'))
    # folder
    b = bottom(f'''<div class="q"><span class="c3">this folder</span><span class="c6">/mnt/games/library</span><span class="sub">&middot; 412 GiB free &middot; you can write here</span>
          <span style="margin-left: auto; display: flex; gap: 8px;">{btn("new folder", "c6", "a")}{btn("cancel", "c1", "esc")}{btn("choose this folder", "c3", "enter")}</span></div>''')
    g = ''.join(fr('folder', n, s, 'dir' + (' cur' if n == 'library' else '')) for n, s in [('compatdata', '41 items'), ('library', '18 items'), ('shadercache', '12 items'), ('screenshots', '208 items')]) + fr('text', 'libraryfolders.vdf', '1.4 KiB', 'dim') + fr('unknown', 'steam.dll', '412 KiB', 'dim')
    gp = ''.join(fr(i, n, '', c) for i, n, c in [('folder', 'home', 'dir'), ('drive-internal', 'games', 'dir par'), ('drive-usb', 'SANDISK', 'dir'), ('drive-network', 'universe', 'dir')])
    lib = ''.join(fr('folder', n, '', 'dir') for n in ['steamapps', 'common', 'downloading', 'workshop'])
    dlg = satchel('satchel: a folder for steam', '/mnt/games', gp, g, lib, b, tab=None, style=DLG, cols=DCOLS, cls='gold')
    page('ChooserFolder', 'File chooser: pick a folder', bar('steam: storage') + APPWIN('steam: storage', '') + dlg +
         note('Folder mode lists files greyed out and chooses the folder you are in. Places are the XDG folders, the shared bookmarks and the mounted drives.', 'left: 40px; right: 40px; bottom: 14px;'))

ALL = [boards, chooser]
ROWS = [
    ('portal-satchel', 'Satchel, the file manager', [n + '.dc.html' for n in
        ['SatchelBrowse', 'SatchelLinemodes', 'SatchelSpot', 'SatchelGoto', 'SatchelPrompt', 'SatchelTasks', 'SatchelTrash']]),
    ('portal-satchel2', 'Satchel: search, rename, servers, mouse, archives', [n + '.dc.html' for n in
        ['SatchelSearch', 'SatchelRename', 'SatchelConnect', 'SatchelMenu', 'SatchelDrop', 'SatchelHelp', 'SatchelArchive']]),
    ('portal-chooser', 'File chooser (Crossroads asks Satchel)', [n + '.dc.html' for n in ['ChooserOpen', 'ChooserSave', 'ChooserFolder']]),
]
