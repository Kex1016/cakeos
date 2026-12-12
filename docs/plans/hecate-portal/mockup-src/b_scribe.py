# Scribe, the editor: a small modal editor for config files. The same widget is Satchel's text
# preview (read-only) and its bulk rename.
from kit import *
from b_satchel import tabs, crumb, WIN
from b_services import foot_note, COL

KEYMAP = '''# Satchel reads yazi's keymap format. Scribe reads [editor] from the same file.

[mgr]
prepend_keymap = [
    { on = "T", run = "shell --orphan kitty", desc = "terminal here" },
    { on = ["g", "w"], run = "cd ~/pictures/wallpapers", desc = "wallpapers" },
    { on = ["g", "c"], run = "cd /etc/cakeos", desc = "the CakeOS source" },
    { on = ["c", "d"], run = "copy dirname", desc = "copy the folder's path" },
    { on = "<C-n>", run = "shell 'dither.sh "$@"' --confirm", desc = "dither to haiiro" },
]

[input]
prepend_keymap = [
    { on = "<Esc>", run = "close", desc = "one Esc closes a prompt" },
]

[editor]
modal = true
wrap = false
whitespace = "trailing"
prepend_keymap = [
    { on = "<C-s>", run = "write", desc = "save" },
    { on = ["g", "l"], run = "goto-line", desc = "go to line" },
    { on = "<Space>", run = "find-next", desc = "next match" },
]

[viewer]
prepend_keymap = [
    { on = "D", run = "dither", desc = "the haiiro dither view" },
]'''

def sl(mode, cls, left, right, pos):
    return f'<div class="sline"><span class="mode {cls}">{mode}</span>{left}<span class="push"></span>{right}<span>{pos}</span></div>'
def scribe(title, path, tab, tab_on, codehtml, status, top='', bottom='', style=WIN, cls=''):
    hd = f'<div class="pline"><span class="c2">@</span>{crumb(path)}<span class="c4">&raquo;</span>{tabs(tab, tab_on)}</div>'
    return win(title, f'''<div class="body">{hd}{top}
      <div style="flex: 1 1 auto; min-height: 0; overflow: hidden; position: relative; border-top: 1px solid var(--ink-hairline); border-bottom: 1px solid var(--ink-hairline); padding: 6px 0;">{codehtml}</div>
      {bottom}{status}</div>''', style, 'app ' + cls)
TABS = ['keymap.toml', 'cakeos.nix', 'config.toml']
def frame(title, body, text):
    return bar(title) + body + foot_note(text)

def normal():
    c = code('toml', KEYMAP, cur=9)
    c = c.replace('<span class="k-p">{</span> <span class="k-k">on</span> <span class="k-p">=</span> <span class="k-s">&quot;&lt;C-n&gt;&quot;</span>', '<span class="k-p bk">{</span> <span class="k-k">on</span> <span class="k-p">=</span> <span class="k-s">&quot;&lt;C-n&gt;&quot;</span>', 1)
    c = c.replace('desc = "dither to haiiro"', 'DESC', 1)
    st = sl('NOR', '', '<span>toml</span><span class="sub">utf-8 &middot; lf &middot; 4 spaces from .editorconfig</span>',
            f'<span class="sub">{kbd("i")} insert &middot; {kbd("v")} select &middot; {kbd("/")} find &middot; {kbd(":")} command &middot; {kbd("~")} keys</span>', '9:5')
    page('ScribeNormal', 'Scribe: normal mode', frame('scribe: keymap.toml', scribe('scribe: ~/.config/hecate-satchel/keymap.toml', '~/.config/hecate-satchel/keymap.toml', TABS, 0, c, st),
         'Scribe is Satchel&rsquo;s shape with a file in it: the prompt-line header, tabs at its right, one status line. Normal mode moves and edits with the file manager&rsquo;s keys. Colours come from the haiiro tokens, the same in every preview.'))

def insert():
    src = KEYMAP.replace('{ on = ["g", "l"], run = "goto-line", desc = "go to line" },', '{ on = ["g", "l"], run = "goto-line", desc = "go to line" },\n    { on = "<C-f>", run = "find, desc = "find" },')
    c = code('toml', src, start=1, err=(26,), post={26: f'{CARET.replace("car", "car bar")}'})
    info = f'''<div class="info love" style="margin-top: 6px;"><span><span class="c2">toml</span> line 26, column 34: expected a comma or the end of the table</span>
        <span class="sub">checked as you save &middot; saved anyway</span><span class="push">{btn("go there", "c1", "g e")}</span></div>'''
    st = sl('INS', 'ins', '<span>toml</span><span class="c3">[+] changed</span><span class="sub">2 changes since the last save</span>',
            f'<span class="sub">{kbd("esc")} normal &middot; {kbd("ctrl s")} save</span>', '26:47')
    page('ScribeInsert', 'Scribe: insert mode, a failed check', frame('scribe: keymap.toml [+]', scribe('scribe: ~/.config/hecate-satchel/keymap.toml', '~/.config/hecate-satchel/keymap.toml', ['keymap.toml <span class="c3">[+]</span>', 'cakeos.nix', 'config.toml'], 0, c, st, bottom=info),
         'Insert mode turns the mode block gold and the caret into a bar. TOML, JSON, YAML, Nix and hecate&rsquo;s own config are checked on save: a failed check marks the line and says why, and never refuses the save.'))

NIX = '''# Written by the installer. Yours to edit; update-cakeos never touches gen/.
{ lib, pkgs, ... }:
{
    cakeos.desktop = "hecate";
    cakeos.groups = [ "gaming" "creative" "development" "media" ];
    cakeos.hardware = [ "airpods" "vpn" ];
    cakeos.kernel = "cachyos";
    cakeos.primaryUser = "cakes";
    cakeos.autoLogin = false;
    cakeos.timeZone = "Europe/Budapest";
    cakeos.keyboardLayouts = [ "us" "hu" ];

    cakeos.hecate.defaultApps = {
        fileManager = "moe.haiiro.satchel.desktop";
        textEditor = "nvim.desktop";
        imageViewer = "moe.haiiro.scry.desktop";
        videoPlayer = "moe.haiiro.scry.desktop";
        mimeTypes."application/x-shellscript" = "moe.haiiro.scribe.desktop";
    };

    cakeos.affinity.enable = true;
    networking.hostName = "universe";
    boot.loader.grub.devices = [ "/dev/disk/by-id/nvme-WD_BLACK_SN850X_2TB" ];
}'''
def find():
    c = code('nix', NIX, cur=14, find=[('moe.haiiro.satchel', 'at'), ('moe.haiiro.scry', ''), ('moe.haiiro.scribe', '')])
    ask = f'''<div class="ask"><div class="q"><span class="c3" style="width: 8ch;">find</span><span class="fld on" style="flex: 1 1 auto;">moe\\.haiiro\\.(\\w+){CARET}</span>{chip("regex", True)}{chip("case", False)}{chip("word", False)}<span class="c3">1 of 4</span></div>
        <div class="q"><span class="c3" style="width: 8ch;">replace</span><span class="fld" style="flex: 1 1 auto;">hecate-$1</span>
          <span style="display: flex; gap: 8px;">{btn("this one", "c3", "enter")}{btn("all 4", "c6", "a")}{btn("skip", "c1", "n")}</span></div>
        <div class="q"><span class="sub">line 14 would read</span><span>fileManager = <span class="k-s">"<span class="match at">hecate-satchel</span>.desktop"</span>;</span><span class="sub" style="margin-left: auto;">{kbd("u")} undoes a replace &middot; {kbd("esc")} closes</span></div></div>'''
    st = sl('FIND', '', '<span>nix</span><span class="sub">root owns this file</span>', '<span class="sub">matches stay lit until esc</span>', '14:24')
    page('ScribeFind', 'Scribe: find and replace', frame('scribe: cakeos.nix', scribe('scribe: /etc/cakeos/gen/cakeos.nix', '/etc/cakeos/gen/cakeos.nix', TABS, 1, c, st, bottom=ask),
         '/ finds, and the line grows a second row to replace. Regex with groups, the current match in gold, the others lit, and the line as it would read before anything changes. Asked in the prompt line, as everything is.'))

CONF = '''# hecate's config. Home Manager writes this file from the Nix options.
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
paste = false
ignore = ["org.keepassxc.KeePassXC", "com.bitwarden.desktop"]'''
def nix():
    c = code('toml', CONF, cur=3)
    info = f'''<div class="info" style="margin-bottom: 6px;"><span><span class="c3">read-only</span> this file is a link into the Nix store</span>
        <span class="sub">written by Home Manager from <span class="c6">programs.hecate.settings</span></span>
        <span class="push">{btn("open the CakeOS source", "c3", "g s")}{btn("copy to a draft", "c1", "g d")}</span></div>'''
    st = sl('RO', 'ro', '<span>toml</span><span class="sub">/nix/store/7hq2&hellip;-hm_config.toml</span>', f'<span class="sub">{kbd("/")} find &middot; {kbd("v")} select &middot; {kbd("y")} copy</span>', '3:1')
    top = scribe('scribe: ~/.config/hecate/config.toml', '~/.config/hecate/config.toml', TABS, 2, c, st, top=info,
                 style='position: absolute; left: 40px; top: 64px; width: 1360px; height: 430px;')
    c2 = code('nix', NIX, start=1, cur=7, add=(7,)).split('</div>')
    c2 = '</div>'.join(c2[:8]) + '</div></div>'
    root = f'''<div class="info" style="margin-top: 6px;"><span><span class="c3">you can&rsquo;t write this file</span> root owns it, mode 0644</span>
        <span class="sub">saving asks for your password once; owner and mode stay as they are</span>
        <span class="push">{btn("save as root", "c3", ":w!")}{btn("save a copy", "c1", ":w ~/")}</span></div>'''
    guard = f'''<div class="ask love"><div class="q"><span class="c2">leave</span><span>2 files have changes that aren&rsquo;t saved: <span class="c7">keymap.toml</span>, <span class="c7">cakeos.nix</span></span>
        <span style="margin-left: auto; display: flex; gap: 8px;">{btn("save both", "c3", "s")}{btn("leave them", "c2", "d")}{btn("stay", "c1", "esc")}</span></div></div>'''
    st2 = sl('NOR', '', '<span>nix</span><span class="c3">[+] changed</span><span class="sub">root owns this file</span>', '', '7:27')
    bot = scribe('scribe: /etc/cakeos/gen/cakeos.nix', '/etc/cakeos/gen/cakeos.nix', ['keymap.toml <span class="c3">[+]</span>', 'cakeos.nix <span class="c3">[+]</span>', 'config.toml'], 1, c2, st2, bottom=root + guard,
                 style='position: absolute; left: 40px; top: 514px; width: 1360px; height: 322px;')
    page('ScribeNix', 'Scribe: Nix-owned files, root files, leaving', bar('scribe: config.toml') + top + bot +
         foot_note('A file that lives in the Nix store opens read-only and says which option wrote it. A file you can&rsquo;t write offers &ldquo;save as root&rdquo;. Leaving with unsaved files asks once, in the prompt line.'))

ALL = [normal, insert, find, nix]
ROWS = [('portal-scribe', 'Scribe, the editor', ['ScribeNormal.dc.html', 'ScribeInsert.dc.html', 'ScribeFind.dc.html', 'ScribeNix.dc.html'])]
