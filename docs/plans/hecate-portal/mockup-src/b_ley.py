# Ley: Settings > network and Settings > bluetooth. The full manager behind the quick panel's lists.
from kit import *
from b_services import foot_note, COL, PX, content, li, grow

def qr(seed=7, n=25, px=5):
    import random
    r = random.Random(seed); d = ''
    def finder(x, y): return 0 <= x < 7 and 0 <= y < 7 and (x in (0, 6) or y in (0, 6) or (2 <= x <= 4 and 2 <= y <= 4))
    for y in range(n):
        for x in range(n):
            f = None
            for ox, oy in ((0, 0), (n - 7, 0), (0, n - 7)):
                if ox <= x < ox + 7 and oy <= y < oy + 7: f = finder(x - ox, y - oy)
                elif ox - 1 <= x < ox + 8 and oy - 1 <= y < oy + 8 and f is None: f = False
            if f if f is not None else r.random() < .48: d += f'M{x} {y}h1v1h-1z'
    return f'<svg viewBox="-2 -2 {n + 4} {n + 4}" width="{(n + 4) * px}" height="{(n + 4) * px}" shape-rendering="crispEdges" style="background: var(--color-text); display: block;"><path d="{d}" style="fill: var(--color-base)"></path></svg>'

NSUB = lambda on: [('wi-fi', 'home-5g', on == 0), ('ethernet', 'no cable', on == 1), ('vpn', 'tailscale', on == 2), ('saved', '14', on == 3)]
def net(ssid, s, sec, band, right='', cls='', sub=''):
    su = f' <span class="sub">{sub}</span>' if sub else ''
    return f'''<div class="tr {cls}" style="--cols: 2ch 4ch minmax(0, 1fr) 15ch 8ch 16ch; height: 26px;"><span class="c4">{"&raquo;" if "cur" in cls else ""}</span><span>{sig(s)}</span><span>{ssid}{su}</span><span class="sub">{sec}</span><span class="sub">{band}</span><span class="r">{right}</span></div>'''

def wifi():
    here = f'''<div class="box" style="padding: 14px 14px 10px;"><span class="bt">{ic('wifi')} home-5g</span><span class="br">connected 3 h 12 min</span>
        <div style="display: grid; grid-template-columns: 22ch 34ch minmax(0, 1fr); gap: 4px 3ch; white-space: nowrap;">
          <span><span class="sub">signal</span> {sig(3)} -58 dBm</span><span><span class="sub">link</span> 866 Mbit/s &middot; 5 GHz ch 44</span><span><span class="sub">address</span> 192.168.1.24 <span class="sub">&middot; fd7a:&hellip;:4e21</span></span>
          <span><span class="sub">security</span> wpa3</span><span><span class="sub">dns</span> 100.100.100.100, 1.1.1.1</span><span><span class="sub">internet</span> <span class="c6">reachable</span> <span class="sub">&middot; seen as</span> 84.2.118.40</span></div>
        <p style="display: flex; gap: 8px; padding-top: 8px;">{btn("edit", "c5", "e")}{btn("share as a code", "c1", "s")}{btn("disconnect", "c1", "d")}{btn("forget", "c2", "D")}</p></div>'''
    rows = (f'<div class="tr h" style="--cols: 2ch 4ch minmax(0, 1fr) 15ch 8ch 16ch;"><span></span><span></span><span>network</span><span>security</span><span>band</span><span class="r"></span></div>'
            + net('home-5g', 3, 'wpa3', '5 GHz', '<span class="c6">connected</span>')
            + net('home', 4, 'wpa2 / wpa3', '2.4 GHz', '<span class="sub">saved</span>')
            + net('eduroam', 2, 'wpa2 enterprise', '5 GHz', '<span class="c3">needs sign-in</span>', 'cur')
            + net('pixel 9', 3, 'wpa3', '5 GHz', '<span class="sub">saved &middot; metered</span>')
            + net('Telekom-8f2c', 2, 'wpa2', '2.4 GHz')
            + net('cafe guest', 1, '<span class="c2">open</span>', '2.4 GHz', '', '', 'has a sign-in page')
            + net('DIRECT-roku-412', 1, 'wpa2', '2.4 GHz', '', 'dim')
            + net('<span class="sub">a hidden network&hellip;</span>', 0, '', '', kbd('h')))
    share = f'''<section class="window foam" style="position: absolute; right: 70px; top: 290px; width: 300px;"><span class="section-header">share: home-5g</span>
        <div class="content" style="{COL} gap: 8px; align-items: center;">{qr()}<p class="note" style="text-align: center;">A phone&rsquo;s camera joins from this. The password is in it: show it to people you trust.</p>
        <p style="display: flex; gap: 8px;">{btn("copy the password", "c1", "y")}{btn("close", "c1", "esc")}</p></div></section>'''
    body = f'''<div class="body" style="gap: 14px; padding: 16px 14px 8px;">{here}
        <div style="display: flex; align-items: baseline; gap: 2ch; max-width: 670px;"><p class="h6" style="padding: 0;">nearby</p><span class="note">scanned 4 s ago</span>{bar8(60, 'foam', 64)}<span style="margin-left: auto; display: flex; gap: 12px; align-items: center;"><span>wi-fi</span>{seg(['off', 'on'], 1)}</span></div>
        <div style="{COL} max-width: 670px;">{rows}</div></div>'''
    page('LeyWifi', 'Ley: Settings &rsaquo; network, Wi-Fi', settings('<span class="c3">scan</span>', 'network', 'cat network/wi-fi', body,
         keys([('j k', 'network'), ('enter', 'connect'), ('e', 'edit'), ('s', 'share'), ('r', 'scan again')]), sub=NSUB(0)) + share +
         foot_note('The full list behind the quick panel&rsquo;s Wi-Fi toggle. Strength is four pixel steps. Share shows the network as a code a phone can scan.', 4))

def fld(v, w=None, on=False, mask=False):
    st = f' style="width: {w}px;"' if w else ''
    return f'<span class="fld{" on" if on else ""}"{st}>{("&bull;" * 12) if mask else v}{CARET if on else ""}</span>'
def edit():
    left = ''.join([
        '<p class="h6">sign-in</p>',
        setrow('security', spin('wpa2 enterprise (802.1x)')),
        setrow('method', seg(['peap', 'ttls', 'tls'], 0), 'tls asks for a certificate and key instead of a password'),
        setrow('inner method', spin('mschapv2')),
        setrow('identity', fld('cakes@uni.example', 260)),
        setrow('anonymous identity', fld('anonymous@uni.example', 260), 'what the network sees before the tunnel is up'),
        setrow('password', fld('', 260, True, True), 'kept in the keyring'),
        setrow('ca certificate', '<span><span class="c6">~/documents/uni-ca.pem</span> ' + kbd('enter') + '</span>', '<span class="c3">without one, anyone can pretend to be this network</span>'),
        setrow('server name', fld('radius.uni.example', 260)),
    ])
    right = ''.join([
        '<p class="h6">connection</p>',
        setrow('connect by itself', seg(['off', 'on'], 1)),
        setrow('priority', spin('0'), 'higher wins when several are in reach'),
        setrow('metered', seg(['no', 'yes', 'guess'], 2), 'updates wait on metered networks'),
        setrow('mac address', seg(['real', 'random', 'stable'], 2), 'stable: one random address per network'),
        '<p class="h6" style="padding-top: 12px;">addresses</p>',
        setrow('ipv4', seg(['auto', 'manual', 'off'], 0)),
        setrow('dns', fld('auto', 200), 'comma separated to set your own'),
        setrow('ipv6', seg(['auto', 'manual', 'off'], 0)),
        setrow('proxy', seg(['none', 'auto', 'manual'], 0)),
    ])
    body = f'''<div class="body" style="padding: 12px 14px 8px;"><div style="display: grid; grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr); gap: 32px; flex: 1 1 auto;">
        <div style="{COL}">{left}</div><div style="{COL}">{right}</div></div>
        <p style="display: flex; gap: 8px; align-items: center; padding: 8px 0 4px;">{btn("save and connect", "c3", "enter")}{btn("save", "c1", "ctrl s")}{btn("cancel", "c1", "esc")}<span class="note" style="margin-left: auto;">a manual address adds rows for address, prefix, gateway and routes</span></p></div>'''
    page('LeyEdit', 'Ley: connection editor, WPA enterprise', settings('<span class="c3">edit</span> eduroam', 'network', 'edit network/eduroam', body,
         keys([('j k', 'row'), ('h l', 'change'), ('enter', 'type or pick a file'), ('tab', 'the other column')]), sub=NSUB(0)) +
         foot_note('Every saved connection opens in this editor: Wi-Fi, ethernet and the NetworkManager VPNs. Only the sign-in block changes with the kind of network.', 4))

def vpn():
    def peer(name, ip, os, st, exit_=False, cls=''):
        dot = 'foam' if st == 'online' else 'off'
        e = ' <span class="c3">exit node</span>' if exit_ else ''
        return f'<div class="tr {cls}" style="--cols: 2ch minmax(0, 1.2fr) 15ch minmax(0, 1.4fr) 8ch 9ch; height: 24px;"><span><span class="dot {dot}"></span></span><span>{name}{e}</span><span class="c6">{ip}</span><span class="sub">{name.split(" ")[0]}.tail4c1e.ts.net</span><span class="sub">{os}</span><span class="r sub">{st}</span></div>'
    peers = (peer('universe <span class="sub">this pc</span>', '100.84.12.3', 'nixos', 'online')
             + peer('attic', '100.84.12.9', 'nixos', 'online', True, 'cur') + peer('thinkpad', '100.84.12.7', 'nixos', 'online')
             + peer('pixel-9', '100.84.12.14', 'android', 'online') + peer('deck', '100.84.12.21', 'steamos', '3 d ago') + peer('old-mac', '100.84.12.30', 'macos', '41 d ago'))
    ts = f'''<div class="box" style="padding: 14px 10px 8px;"><span class="bt">tailscale</span><span class="br">cakes@ &middot; tail4c1e.ts.net</span>
        <div style="display: flex; gap: 3ch; align-items: center; padding: 0 4px 8px;"><span>{seg(['down', 'up'], 1)}</span><span><span class="sub">this pc</span> <span class="c6">100.84.12.3</span></span>
          <span><span class="sub">exit node</span> attic {kbd('x')}</span><span><span class="sub">lan access</span> {seg(['off', 'on'], 1)}</span><span class="sub" style="margin-left: auto;">{kbd('y')} copies the address &middot; {kbd('Y')} the name</span></div>
        {peers}</div>'''
    def nm(icon, name, kind, state, right, cls=''):
        return f'<div class="tr {cls}" style="--cols: 3ch minmax(0, 1fr) 12ch minmax(0, 1.3fr) 18ch; height: 26px;"><span>{icon}</span><span>{name}</span><span class="sub">{kind}</span><span class="sub">{state}</span><span class="r">{right}</span></div>'
    others = f'''<div class="box" style="padding: 14px 10px 8px;"><span class="bt">wireguard and openvpn</span><span class="br">through networkmanager</span>
        {nm(ic('lock'), 'haiiro-wg', 'wireguard', '1 peer &middot; 10.8.0.2/24 &middot; last handshake 40 s ago', seg(['off', 'on'], 1))}
        {nm(ic('lock'), 'work', 'openvpn', 'on with <span class="c6">eduroam</span> &middot; asks for a one-time code', seg(['off', 'on'], 0))}
        <p style="display: flex; gap: 8px; align-items: center; padding: 8px 4px 0;">{btn("import a .conf or .ovpn", "c5", "i")}{btn("new wireguard tunnel", "c1", "a")}<span class="note" style="margin-left: auto;">a new tunnel makes its keys here and shows the public one to copy</span></p></div>'''
    login = f'''<div class="info foam"><span>tailscale needs a sign-in on <span class="c6">thinkpad</span></span><span class="sub">its key ran out 2 days ago</span><span class="push">{btn("open the login link", "c6")}</span></div>'''
    body = f'<div class="body" style="gap: 18px; padding: 18px 14px 8px;">{ts}{others}<div style="margin-top: auto;">{login}</div></div>'
    page('LeyVpn', 'Ley: VPN, Tailscale first', settings('<span class="c3">cat</span> vpn', 'network', 'cat network/vpn', body,
         keys([('j k', 'row'), ('enter', 'up / down'), ('x', 'exit node'), ('i', 'import'), ('e', 'edit')]), sub=NSUB(2)) +
         foot_note('Tailscale through its own socket: up and down, the exit node, every machine with its address and name. WireGuard and OpenVPN are imported files.', 4))

def bluetooth():
    def dev(icon, name, kind, batt, right, cls='', sub=''):
        b = f'{bar8(batt, "gold" if batt < 25 else "", 48)} {batt}%' if batt is not None else ''
        su = f' <span class="sub">{sub}</span>' if sub else ''
        return f'<div class="tr {cls}" style="--cols: 2ch 3ch minmax(0, 1fr) 12ch 14ch 14ch; height: 26px;"><span class="c4">{"&raquo;" if "cur" in cls else ""}</span><span>{icon}</span><span>{name}{su}</span><span class="sub">{kind}</span><span>{b}</span><span class="r">{right}</span></div>'
    H = lambda t, r='': f'<div style="display: flex; align-items: baseline; gap: 2ch; padding-top: 6px;"><p class="h6" style="padding: 0;">{t}</p><span class="note">{r}</span></div>'
    adapter = f'''<div class="box" style="padding: 14px 14px 10px;"><span class="bt">{ic('bluetooth')} universe</span><span class="br">hci0 &middot; intel ax210</span>
        <div style="display: flex; gap: 4ch; align-items: center;"><span><span class="sub">power</span> {seg(['off', 'on'], 1)}</span><span><span class="sub">visible to others</span> {seg(['off', 'on'], 0)} <span class="note">on for 3 min while you pair from the other side</span></span><span style="margin-left: auto;">{btn("rename", "c1", "r")}</span></div></div>'''
    rows = (H('connected')
            + dev(ic('bluetooth'), 'AirPods Pro', 'audio', 82, '<span class="c6">a2dp</span> ' + kbd('p'), 'cur', 'case 64%')
            + dev(ic('bluetooth'), '8BitDo Ultimate', 'gamepad', 45, '<span class="c6">connected</span>')
            + H('paired')
            + dev(ic('bluetooth'), 'MX Master 3', 'mouse', 18, '<span class="sub">out of reach</span>')
            + dev(ic('bluetooth'), 'Keychron K2', 'keyboard', None, '<span class="sub">out of reach</span>')
            + dev(ic('bluetooth'), 'pixel 9', 'phone', None, '<span class="sub">trusted</span>')
            + H('nearby', 'looking&hellip;') 
            + dev(ic('bluetooth'), 'DualSense', 'gamepad', None, btn('pair', 'c3'))
            + dev(ic('bluetooth'), 'JBL Flip 6', 'audio', None, btn('pair', 'c3'))
            + dev(ic('bluetooth'), '<span class="sub">4C:87:5D:1A:02:9E</span>', '', None, '', 'dim'))
    body = f'''<div class="body" style="gap: 10px; padding: 16px 14px 8px;">{adapter}<div style="{COL}; max-width: 640px;">{rows}</div></div>'''
    dl = lambda title, inner, top, cls='gold', w=330: f'<section class="window {cls}" style="position: absolute; right: 70px; top: {top}px; width: {w}px;"><span class="section-header">{title}</span>{content(inner, 8)}</section>'
    d1 = dl('bluetooth: pair DualSense', '<p class="c4">Do both show the same number?</p><p style="font-size: 32px; line-height: 1; letter-spacing: 4px; text-align: center;" class="c3">482 913</p>'
            + f'<p style="display: flex; gap: 8px; justify-content: center;">{btn("they match", "c3", "y")}{btn("no", "c2", "n")}</p>', 258)
    d2 = dl('bluetooth: pair Keychron K2', '<p class="c4">Type this on the keyboard, then Enter.</p><p style="font-size: 32px; line-height: 1; letter-spacing: 4px; text-align: center;"><span class="c6">0 4 1</span> <span class="c1">7 7 2</span></p>'
            + f'<p class="note" style="text-align: center;">3 of 6 typed</p><p style="display: flex; justify-content: center;">{btn("cancel", "c1", "esc")}</p>', 420)
    d3 = dl('bluetooth: pixel 9 asks', '<p><span class="c7">pixel 9</span> wants to <span class="c3">send files</span> to this pc.</p>'
            + setrow('trust this device', seg(['off', 'on'], 0), 'trusted devices connect without asking')
            + f'<p style="display: flex; gap: 8px;">{btn("allow", "c3", "y")}{btn("deny", "c2", "n")}</p>', 610)
    page('LeyBluetooth', 'Ley: Settings &rsaquo; bluetooth and pairing', settings('<span class="c3">cat</span> bluetooth', 'bluetooth', 'cat bluetooth', body,
         keys([('j k', 'device'), ('enter', 'connect'), ('p', 'profile'), ('t', 'trust'), ('b', 'block'), ('r', 'rename'), ('D', 'forget')])) + d1 + d2 + d3 +
         foot_note('Pairing questions are shell dialogs, so they also show when Settings is closed: confirm a number, type a code, or let a device use a service.', 4))

ALL = [wifi, edit, vpn, bluetooth]
ROWS = [('portal-ley', 'Ley: Settings › network and bluetooth', ['LeyWifi.dc.html', 'LeyEdit.dc.html', 'LeyVpn.dc.html', 'LeyBluetooth.dc.html'])]
