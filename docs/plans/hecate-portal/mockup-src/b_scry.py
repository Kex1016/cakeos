# Scry, the viewer: stills drawn natively, video and audio through mpv, one set of chrome.
from kit import *
from b_satchel import WIN, crumb
from b_services import foot_note, COL, PX

NAMES = ['aurora', 'crescent', 'dusk', 'hollow', 'moonlake', 'pines', 'ridge', 'tarn']
EXT = {'dusk': 'jpg', 'ridge': 'jpg'}
fn = lambda n: f'{n}.{EXT.get(n, "png")}'
def sl(mode, left, right, pos, cls=''):
    return f'<div class="sline"><span class="mode {cls}">{mode}</span>{left}<span class="push"></span>{right}<span>{pos}</span></div>'
def head(path, right=''):
    return f'<div class="pline"><span class="c2">@</span>{crumb(path)}<span class="c4">&raquo;</span><span style="margin-left: auto; display: flex; gap: 2ch;">{right}</span></div>'
def strip(on, sel=()):
    out = ''
    for n in NAMES:
        out += f'<div class="th{" on" if n == on else ""}{" sel" if n in sel else ""}">{img(n + "-t", 60, 38, "width: 90px; height: 57px;")}</div>'
    vid = f'<div class="th" style="position: relative;">{img("pines-t-d", 60, 38, "width: 90px; height: 57px;")}<span style="position: absolute; left: 6px; bottom: 6px;">{ic("play", 16, "text")}</span></div>'
    return f'<div class="strip">{out}{vid}<span class="sub" style="margin-left: auto; white-space: nowrap;">9 of 22 shown &middot; sorted as satchel sorts</span></div>'
def scry(title, body, style=WIN):
    return win(title, f'<div class="body">{body}</div>', style, 'app')

def single():
    info = f'''<div style="width: 300px; flex: none; border-left: 1px solid var(--ink-hairline); padding: 8px 12px; {COL} gap: 6px;">
        <p style="display: flex; align-items: center; gap: 10px;">{ft('image', 32)}<span>tarn.png<br><span class="note">png image &middot; 1.6 MiB</span></span></p>
        <dl class="kvs" style="margin: 0; grid-template-columns: 9ch minmax(0, 1fr);">
        <dt class="h">picture</dt><dt>pixels</dt><dd>3840 &times; 2400</dd><dt>colour</dt><dd>8-bit rgb, srgb</dd><dt>shown</dt><dd>fit &middot; 25%</dd><dt>drawn by</dt><dd>scry <span class="sub">(a still)</span></dd>
        <dt class="h">file</dt><dt>modified</dt><dd>9 dec 2026, 22:41</dd><dt>folder</dt><dd class="c6">~/pictures/wallpapers</dd>
        <dt class="h">exif</dt><dt>camera</dt><dd class="sub">none</dd>
        <dt class="h">yours</dt><dt>tags</dt><dd><span class="tagc">lake</span><span class="tagc">current</span></dd><dt>rating</dt><dd class="c3">&#9733;&#9733;&#9733;&#9733;<span class="c1">&#9733;</span></dd></dl>
        <p class="note" style="margin-top: auto;">The same facts as Satchel&rsquo;s spot. {kbd('i')} hides this.</p></div>'''
    stage = f'<div class="stage">{img("tarn", 240, 150, "width: 960px; height: 600px;")}</div>'
    body = (head('~/pictures/wallpapers/tarn.png', f'<span class="sub">background</span>{seg(["black", "checker", "haiiro"], 0)}')
            + f'<div style="flex: 1 1 auto; min-height: 0; display: flex; border-top: 1px solid var(--ink-hairline);">{stage}{info}</div>' + strip('tarn', ('aurora',))
            + sl('VIEW', '<span>fit</span><span class="sub">3840&times;2400 &middot; 25%</span>', f'<span class="sub">{kbd("h l")} previous, next &middot; {kbd("+ -")} zoom &middot; {kbd("1")} 1:1 &middot; {kbd("r")} rotate &middot; {kbd("D")} dither &middot; {kbd("f")} fullscreen &middot; {kbd("g")} gallery</span>', '20/22'))
    page('ScrySingle', 'Scry: one image', bar('scry: tarn.png') + scry('scry: tarn.png', body) +
         foot_note('One picture, the folder as a strip under it, the facts at the side. Stills are drawn by Scry itself, so flipping through a folder is instant and never starts mpv.'))

def gallery():
    files = [('aurora', 'image', ''), ('crescent', 'image', 'sel'), ('dusk', 'image', 'sel'), ('hollow', 'image', ''), ('moonlake', 'image', ''), ('pines', 'image', ''),
             ('ridge', 'image', 'on'), ('tarn', 'image', ''), ('timelapse.mkv', 'video', ''), ('rain-on-pines.flac', 'audio', '')] + [(n, 'image', 'd') for n in NAMES] + [('crescent', 'image', 'p'), ('hollow', 'image', 'p'), ('dusk', 'image', 'p'), ('pines', 'image', 'p')]
    cells = ''
    for n, kind, st in files:
        if kind == 'image':
            src = n + '-v' + ('-d' if st == 'd' else ''); name = {'d': f'dithered/{n}.png', 'p': f'phone/{n}-2.jpg'}.get(st, fn(n))
            pic = img(src, 256, 144, 'width: 100%; height: auto;')
        elif kind == 'video':
            pic = f'<span style="display: block; position: relative;">{img("pines-v-d", 256, 144, "width: 100%; height: auto;")}<span style="position: absolute; left: 8px; bottom: 8px; padding: 0 6px; background: var(--color-base);">{ic("play", 16, "text")} 4:12</span></span>'; name = n
        else:
            pic = f'<span style="display: flex; aspect-ratio: 16 / 9; align-items: center; justify-content: center; background: var(--color-base);">{img("moonlake-sq", 96, 96, "width: 96px; height: 96px;")}</span>'; name = n
        cls = 'th' + (' on' if st == 'on' else '') + (' sel' if st == 'sel' else '')
        cells += f'<div class="{cls}">{pic}<span class="nm">{ft(kind)} {name}</span></div>'
    grid = f'<div class="grid" style="display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 10px; padding: 12px 0; align-content: start; flex: 1 1 auto; border-top: 1px solid var(--ink-hairline); border-bottom: 1px solid var(--ink-hairline);">{cells}</div>'
    body = (head('~/pictures/wallpapers', f'<span class="sub">size</span>{seg(["small", "medium", "large"], 1)}<span class="sub">show</span>{seg(["everything", "pictures", "video", "audio"], 0)}')
            + grid + sl('GRID', '<span>ridge.jpg</span><span class="sub">910 KiB &middot; 2 dec 20:48</span><span class="c3">2 selected</span>',
                        f'<span class="sub">{kbd("h j k l")} move &middot; {kbd("space")} select &middot; {kbd("/")} filter &middot; {kbd("d")} trash &middot; {kbd("r")} rename &middot; {kbd("y")} copy path &middot; {kbd("s")} slideshow &middot; {kbd("enter")} open</span>', '7/24'))
    page('ScryGallery', 'Scry: gallery', bar('scry: ~/pictures/wallpapers') + scry('scry: ~/pictures/wallpapers', body) +
         foot_note('The folder as a grid, from the thumbnail cache Satchel uses, with Satchel&rsquo;s keys and marks: a gold corner is selected, the rose frame is the cursor. Pictures, video and audio share one grid.'))

def controls(pos, dur, pct, buf, extra='', chapters=(), ab=None, title=''):
    ch = ''.join(f'<span class="ch" style="left: {c}%;"></span>' for c in chapters)
    a = f'<span class="ab" style="left: {ab[0]}%; width: {ab[1] - ab[0]}%;"></span>' if ab else ''
    return f'''<div style="{COL} gap: 8px; padding: 10px 0 2px;">
        <div class="seek"><span class="buf" style="width: {buf}%;"></span><span class="fill" style="width: {pct}%;"></span>{ch}{a}<span class="thumb" style="left: {pct}%;"></span>{extra}</div>
        <div style="display: flex; align-items: center; gap: 2ch; white-space: nowrap;">
          <span style="display: inline-flex; gap: 10px; align-items: center;">{ic('pause', 16, 'text')}<span>{pos}</span><span class="sub">/ {dur}</span></span>{title}
          <span style="margin-left: auto; display: inline-flex; gap: 2ch; align-items: center;"><span class="sub">speed</span><span>1&times;</span><span class="sub">vol</span><span class="slider" style="width: 100px; display: inline-block;"><span class="progress_fill" style="display: block; width: 64%;"></span><span class="thumb" style="left: 64%;"></span></span><span>64</span></span></div></div>'''

def video():
    tip = f'''<span class="tip" style="left: calc(61% - 70px); bottom: 20px;">{img('pines-t', 60, 38, 'width: 128px; height: 80px; ' + PX)}<span>2:34 &middot; <span class="c6">the ridge</span></span></span>'''
    side = f'''<div style="width: 300px; flex: none; border-left: 1px solid var(--ink-hairline); padding: 8px 12px; {COL} gap: 6px;">
        <dl class="kvs" style="margin: 0; grid-template-columns: 9ch minmax(0, 1fr);">
        <dt class="h">chapters {kbd('c')}</dt><dt>0:00</dt><dd>dusk</dd><dt>1:10</dt><dd class="c6">&raquo; the lake</dd><dt>2:20</dt><dd>the ridge</dd><dt>3:25</dt><dd>stars out</dd>
        <dt class="h">sound {kbd('a')}</dt><dt class="c6">&raquo; 1</dt><dd>stereo &middot; opus</dd><dt>2</dt><dd class="sub">commentary &middot; en</dd>
        <dt class="h">subtitles {kbd('s')}</dt><dt class="c6">&raquo; off</dt><dd></dd><dt>1</dt><dd class="sub">english &middot; srt</dd><dt>2</dt><dd class="sub">magyar &middot; ass</dd>
        <dt class="h">picture</dt><dt>video</dt><dd>3840&times;2160 &middot; av1 &middot; 60</dd><dt>decoded</dt><dd>by the gpu <span class="sub">(va-api)</span></dd><dt>drawn by</dt><dd>mpv</dd></dl>
        <p class="note" style="margin-top: auto;">{kbd('S')} saves this frame to ~/pictures/screenshots.</p></div>'''
    stage = f'<div class="stage">{img("pines-v", 256, 144, "width: 1008px; height: 567px;")}</div>'
    body = (head('~/pictures/wallpapers/timelapse.mkv')
            + f'<div style="flex: 1 1 auto; min-height: 0; display: flex; border-top: 1px solid var(--ink-hairline);">{stage}{side}</div>'
            + controls('1:48', '4:12', 43, 70, tip, (27.8, 55.5, 81.3), (35, 50), '<span class="c6">the lake</span><span class="c3">a&ndash;b loop 1:28 &ndash; 2:06</span>')
            + sl('PLAY', '<span>timelapse.mkv</span><span class="sub">312 MiB</span>', f'<span class="sub">{kbd("space")} pause &middot; {kbd("h l")} 5 s &middot; {kbd("H L")} chapter &middot; {kbd("[ ]")} speed &middot; {kbd("A B")} loop &middot; {kbd("m")} mute &middot; {kbd("f")} fullscreen</span>', '21/22'))
    page('ScryVideo', 'Scry: video with controls', bar('scry: timelapse.mkv') + scry('scry: timelapse.mkv', body) +
         foot_note('mpv draws the picture, Scry draws everything around it. The seek bar carries the buffer, chapter cuts, the a&ndash;b loop in gold and a thumbnail where the pointer is. The media panel and the media keys control it.'))

def audio():
    tracks = [('1', 'rain on pines', '6:12', True), ('2', 'tarn at night', '4:40', False), ('3', 'the hollow', '5:02', False), ('4', 'aurora (slow)', '8:31', False), ('5', 'ridge wind', '3:48', False), ('6', 'dusk, again', '4:15', False)]
    rows = ''.join(f'<div class="tr{" cur" if on else ""}" style="--cols: 2ch 3ch minmax(0, 1fr) 6ch; height: 26px;"><span class="c4">{"&raquo;" if on else ""}</span><span class="sub r">{n}</span><span class="{"c6" if on else ""}">{t}</span><span class="r sub">{d}</span></div>' for n, t, d, on in tracks)
    left = f'''<div style="flex: 1 1 auto; display: flex; gap: 32px; align-items: center; justify-content: center; padding: 20px;">
        {img('moonlake-sq', 96, 96, 'width: 384px; height: 384px; flex: none; border: 1px solid var(--ink-hairline); ' + PX)}
        <div style="{COL} gap: 8px; min-width: 0;"><p style="font-size: 32px; line-height: 1.1;">rain on pines</p><p class="c7">field recordings, autumn</p><p class="sub">cakes &middot; 2026</p>
          <dl class="kvs" style="margin: 12px 0 0; grid-template-columns: 9ch minmax(0, 1fr);"><dt>track</dt><dd>1 of 6</dd><dt>format</dt><dd>flac &middot; 48 kHz, 24 bit</dd><dt>size</dt><dd>28 MiB</dd><dt>gain</dt><dd>-6.2 dB <span class="sub">(album)</span></dd></dl></div></div>'''
    side = f'''<div style="width: 420px; flex: none; border-left: 1px solid var(--ink-hairline); padding: 8px 4px; {COL} gap: 4px;">
        <span class="lab" style="padding: 0 8px;">this folder, as a playlist</span>{rows}
        <p class="note" style="margin-top: auto; padding: 0 8px;">Shows in the shell&rsquo;s media panel like any player. Spotify and Cider still win the bar&rsquo;s slot when they play.</p></div>'''
    body = (head('~/music/field/rain-on-pines.flac')
            + f'<div style="flex: 1 1 auto; min-height: 0; display: flex; border-top: 1px solid var(--ink-hairline);">{left}{side}</div>'
            + controls('2:41', '6:12', 43, 100, title='<span class="c6">rain on pines</span>')
            + sl('PLAY', '<span>rain-on-pines.flac</span>', f'<span class="sub">{kbd("space")} pause &middot; {kbd("h l")} 5 s &middot; {kbd("j k")} track &middot; {kbd("z")} shuffle &middot; {kbd("R")} repeat &middot; {kbd("m")} mute</span>', '1/6'))
    page('ScryAudio', 'Scry: audio with cover', bar('scry: rain-on-pines.flac', music='&#9834; rain on pines &middot; scry') + scry('scry: rain-on-pines.flac', body, 'position: absolute; left: 140px; top: 110px; width: 1160px; height: 640px;') +
         foot_note('An audio file is its cover and its tags; a folder of them plays as a list. Same seek bar and keys as video.'))

ALL = [single, gallery, video, audio]
ROWS = [('portal-scry', 'Scry, the viewer', ['ScrySingle.dc.html', 'ScryGallery.dc.html', 'ScryVideo.dc.html', 'ScryAudio.dc.html'])]
