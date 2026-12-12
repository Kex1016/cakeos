# Crossroads: the dialogs the portal asks the shell to show. Each speaks for another program, so
# each wears the gold frame; none of them is drawn by the portal itself.
from kit import *
from b_services import content, li, num, grow, foot_note, COL, PX, mon

def who(appname, verb, what, sub=''):
    s = f'<br><span class="note">{sub}</span>' if sub else ''
    return f'<p><span class="c7">{appname}</span> {verb} <span class="c3">{what}</span>.{s}</p>'
def yn(yes, no, extra=''):
    return f'<p style="display: flex; gap: 8px; align-items: center;">{btn(yes, "c3", "y")}{btn(no, "c2", "n")}{extra}</p>'

def dialogs():
    access = win('access: zen asks', content(
        '<p class="c4">A program asks for something only you can give.</p>'
        + who('zen', 'wants to use', 'the camera', 'Logitech Brio &middot; for meet.haiiro.moe')
        + setrow('remember for zen', seg(['off', 'on'], 1), 'asked once per program; Settings &rsaquo; services lists what was granted')
        + yn('allow', 'deny'), 12), 'position: absolute; left: 60px; top: 90px; width: 600px;', 'gold')
    apps = ''.join([
        li(ft('pdf'), grow('okular <span class="sub">document viewer</span>'), 'the default', 'sel'),
        li(app('scry'), grow('scry <span class="sub">viewer</span>'), 'used last for pdf'),
        li(ft('code'), grow('zen <span class="sub">browser</span>')),
        li(app('scribe'), grow('scribe <span class="sub">editor</span>')),
        li(ic('search'), grow('<span class="sub">another program&hellip;</span>'), 'opens the launcher'),
    ])
    openw = win('open: zine.pdf', content(
        '<p class="c4">Which program should open this?</p>'
        + f'<p>{ft("pdf")} <span class="c7">zine.pdf</span> <span class="sub">pdf document &middot; discord asks</span></p>'
        + f'<div class="list">{apps}</div>'
        + setrow('always use this for pdf', seg(['off', 'on'], 0), 'kept in ~/.config/hecate-mimeapps.list; the Nix defaults stay as they are')
        + f'<p style="display: flex; gap: 8px;">{btn("open", "c3", "enter")}{btn("cancel", "c1", "esc")}</p>', 10),
        'position: absolute; left: 720px; top: 90px; width: 660px;', 'gold', keys([('j k', 'row'), ('1-9', 'pick'), ('a', 'always')]))
    bg = win('background: discord', content(
        '<p class="c4">A program is still running with no window.</p>'
        + who('discord', 'closed its last window and', 'keeps running', 'to ring for calls and show messages &middot; 412 MiB')
        + setrow('remember for discord', seg(['off', 'on'], 1))
        + f'<p style="display: flex; gap: 8px;">{btn("let it run", "c3", "y")}{btn("close it", "c2", "n")}</p>', 12),
        'position: absolute; left: 60px; top: 396px; width: 600px;', 'gold')
    wall = win('wallpaper: zen asks', content(
        '<p class="c4">A program wants to change your background.</p>'
        + f'''<div style="display: flex; gap: 14px;">{img('aurora-d', 240, 150, PX + ' flex: none; border: 1px solid var(--ink-hairline);')}
          <div style="{COL} gap: 8px; flex: 1 1 auto; min-width: 0;">{who('zen', 'wants to set', 'aurora-borealis.jpg', '5120&times;2880 &middot; shown dithered to haiiro, as it would be')}
          {setrow('where', seg(['every screen', 'DP-1'], 0))}{setrow('dither to haiiro', seg(['off', 'on'], 1))}</div></div>'''
        + '<div class="info iris"><span>your background is the blobs</span><span class="sub">this switches it to wallpaper mode</span></div>'
        + f'<p style="display: flex; gap: 8px;">{btn("set it", "c3", "y")}{btn("keep mine", "c1", "n")}</p>', 12),
        'position: absolute; left: 720px; top: 466px; width: 660px;', 'gold')
    refused = win('notify: <span class="c6">crossroads</span>', content(
        '<p><span class="c6">zen</span> asked for the camera while the screen was locked.</p><p class="note">It waited for the unlock; answer it now, or it gives up in 40 s.</p>', 6),
        'position: absolute; left: 60px; top: 690px; width: 600px;')
    page('PortalDialogs', 'Portal dialogs: access, open with, background, wallpaper', bar('zen: meet') + '<div class="veil heavy" style="top: 40px;"></div>' + access + openw + bg + wall + refused +
         foot_note('One shape for every question a program asks through the portal: who asks, for what, remember or not, and two answers on y and n. Gold frame, as polkit. One at a time on a real desktop.'))

def control():
    def sc(what, asked, got, state, cls=''):
        return f'''<div class="tr {cls}" style="--cols: minmax(0, 1fr) 13ch 15ch minmax(0, 1.1fr); height: 28px;"><span>{what}</span><span class="sub">{asked}</span><span>{got}</span><span class="r">{state}</span></div>'''
    rows = ''.join([
        f'<div class="tr h" style="--cols: minmax(0, 1fr) 13ch 15ch minmax(0, 1.1fr);"><span>what</span><span>it asks for</span><span>you give</span><span class="r"></span></div>',
        sc('push to talk', 'ctrl `', '<span class="fld" style="min-height: 20px;">ctrl `</span>', '<span class="c6">free</span>'),
        sc('toggle mute', 'ctrl shift m', '<span class="fld" style="min-height: 20px;">ctrl shift m</span>', '<span class="c6">free</span>'),
        sc('toggle deafen', 'ctrl shift d', f'<span class="fld on" style="min-height: 20px;">mod F10{CARET}</span>', '<span class="c3">yours now</span>', 'cur'),
        sc('<span class="sub">answer a call</span>', 'ctrl shift a', '<span class="sub">none</span>', '<span class="sub">left unbound</span>'),
    ])
    keysd = win('shortcuts: discord asks', content(
        '<p class="c4">A program wants keys that work while it is in the background.</p>'
        + who('discord', 'asks for', '4 global shortcuts')
        + f'<div style="{COL}">{rows}</div>'
        + '<div class="info love"><span><span class="c2">ctrl shift d</span> is taken by hecate</span><span class="sub">press another chord in the field</span></div>'
        + f'<p style="display: flex; gap: 8px; align-items: center;">{btn("bind 3", "c3", "enter")}{btn("none of them", "c2", "esc")}<span class="note" style="margin-left: auto;">change them later in Settings &rsaquo; shortcuts</span></p>', 10),
        'position: absolute; left: 60px; top: 78px; width: 700px;', 'gold', keys([('j k', 'row'), ('enter', 'then press the chord'), ('del', 'leave unbound')]))
    def ck(on, what, sub=''):
        s = f' <span class="sub">{sub}</span>' if sub else ''
        return f'<div class="li" style="min-height: 26px; padding: 2px 8px;"><span class="mk">&raquo;</span><span class="tick{" on" if on else ""}">{"&#10003;" if on else ""}</span><span class="grow">{what}{s}</span></div>'
    remote = win('remote: rustdesk asks', content(
        '<p class="c4">A program wants to use this computer as if it were you.</p>'
        + who('rustdesk', 'wants to', 'control this pc', 'from thinkpad (100.84.12.7, tailscale)')
        + '<div class="list">' + ck(True, 'keyboard') + ck(True, 'pointer') + ck(False, 'touch', 'not asked') + ck(True, 'see the screen', 'DP-1 &middot; ' + kbd('s') + ' picks another') + ck(False, 'clipboard', 'through reliquary; off unless you tick it') + '</div>'
        + setrow('remember for rustdesk', seg(['off', 'on'], 0), 'a remembered grant still shows the gold dot every time')
        + f'<p style="display: flex; gap: 8px;">{btn("allow", "c3", "y")}{btn("deny", "c2", "n")}</p>'
        + f'<p class="note">While it runs: a gold dot and its name in the bar, a row in Lens with stop, and {kbd("mod esc")} takes the keyboard and pointer back at once. Refused while locked.</p>', 10),
        'position: absolute; left: 800px; top: 78px; width: 580px;', 'gold')
    lay = f'''<div class="lay" style="height: 150px; flex: none;">
        {mon('DP-1', 'this pc', 190, 22, 180, 100, '', '1')}
        {mon('universe', 'its screen', 40, 30, 130, 84, 'offx', '')}
        <span class="snap" style="left: 186px; top: 22px; width: 4px; height: 100px;"></span>
        <span class="note" style="position: absolute; left: 392px; top: 30px; width: 220px; white-space: normal;">The pointer leaves through the gold edge and drives the other computer. {kbd("mod esc")} brings it back.</span></div>'''
    capture = win('input: deskflow asks', content(
        '<p class="c4">A program wants your keyboard and pointer when you cross a screen edge.</p>'
        + who('deskflow', 'wants to take the input at', 'the left edge of DP-1', 'to share this keyboard and mouse with universe')
        + lay
        + f'<p style="display: flex; gap: 8px; align-items: center;">{btn("allow", "c3", "y")}{btn("deny", "c2", "n")}<span class="note" style="margin-left: auto;">asked once per program &middot; an edge that isn&rsquo;t on a real screen is refused</span></p>', 10),
        'position: absolute; left: 60px; top: 480px; width: 700px;', 'gold')
    page('PortalControl', 'Portal dialogs: global shortcuts, remote desktop, input capture', bar('discord: #voice') + '<div class="veil heavy" style="top: 40px;"></div>' + keysd + remote + capture +
         foot_note('The three requests that hand over control. Each lists exactly what is asked, lets you give less, and says how to take it back.'))

ALL = [dialogs, control]
ROWS = [('portal-crossroads', 'Crossroads: what the portal asks', ['PortalDialogs.dc.html', 'PortalControl.dc.html'])]
