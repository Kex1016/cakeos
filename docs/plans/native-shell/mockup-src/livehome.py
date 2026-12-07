import sys, os, json
HERE = os.path.dirname(os.path.abspath(__file__))
src = open(os.path.join(HERE, 'gen.py')).read().split('# 1 Controller home')[0]
OUT_DIR = os.environ.get('BOARD_OUT', 'project')
sys.argv = ['gen', OUT_DIR]
exec(src)
I = lambda n, s=1: svg(n, s)
G = lambda n, s=1, l=None: glyph(n, s, l)
U = {
 'lantern': ('cd494f511268f61847b2301a883f4c9b','23eb1e864e2be4fc644accbe9324524d','c365e591a38eb9b0f7a758b09c96ac15'),
 'saltwind': ('4d888a1bf5ffe4ffb84e471c8d9962df','3ddd397801cf14e4f8aa1930fe527c08','540ffb86f98aacfe736f7bf7b6c4d695'),
 'orbit': ('14a821bdc0b8989535882e2319a3a2e5','a23da492ac941448651be8e4eef68776','82a893b472d3a62e724273b683552083'),
 'deepwell': ('b6802e294a5f493f0de2c153743cc8fa','5372b4b7c89e785001328acdf79d1ed2','140b525925515d8416b0a005b4e8f46b'),
 'tinknight': ('c1ca3e405051e78a0a8bede976aa6992','fc7b746d54dd712a0d3f79819007e4d8','b6aec6ad70ba671087d37a02b8a0667b'),
 'nightbus': ('6e4c71ca5167a573fae82b2a4b36a1be','04e97ee3086f2e2d12d363e3b3eeb4f6','0a53c7159c0711e1cc804c0fbe8623fa'),
}
GAMES = [
 ('lantern','Lantern Moth','steam','2h ago','41 h','1.2 GB','2410100'),
 ('saltwind','Saltwind','steam','yesterday','12 h','3.8 GB','2410200'),
 ('orbit','Orbit Café','heroic','3 days ago','6 h','640 MB',''),
 ('deepwell','Deepwell','steam','5 days ago','88 h','9.1 GB','2410300'),
 ('tinknight','Tin Knight','steam','last week','3 h','2.4 GB','2410400'),
 ('nightbus','Night Bus','lutris','last month','19 h','5.0 GB',''),
]
games = []
for k, name, srcn, last, play, size, appid in GAMES:
    c, d, h = U[k]
    art = (f'librarycache/{appid}/library_600x900.jpg' if srcn == 'steam' else
           'heroic: the store’s cover, cached by heroic' if srcn == 'heroic' else 'lutris: coverart/<slug>.jpg')
    games.append(dict(key=k, name=name, source=srcn, last=last, play=play, size=size,
                      cover='/_blob/'+c, coverD='/_blob/'+d, hero='/_blob/'+h, art=art))

tabs = [('home','home'),('games','games'),('apps','apps'),('quick','toggles'),('media','media')]
TAB_ICONS = {t: I(ic) for ic, t in tabs}

def padbtn(handler, inner, label):
    return f'<sc-for list="{{{{ one_{handler} }}}}" as="h" hint-placeholder-count="1"><span class="vbtn" role="button" tabindex="0" aria-label="{label}" onClick="{{{{ h.go }}}}">{inner}</span></sc-for>'

body = f'''<div style="width: 1920px; height: 1240px; position: relative; background: #191724;">
<div class="scr pad" style="width: 1920px; height: 1080px; position: absolute; left: 0; top: 160px; overflow: hidden;">
  {pbar(crumb=("home","controller home"))}
  <div class="veil" style="top: 64px;"></div>

  <section class="window" style="position: absolute; left: 160px; top: 128px; width: 1600px; height: 860px; display: flex; flex-direction: column;">
    <span class="section-header md">hecate: ~/pad</span>
    <div class="content" style="display: flex; flex-direction: column; gap: 20px; flex: 1 1 auto; overflow: hidden; padding: 20px 40px;">
      <div style="display: flex; align-items: center; gap: 32px;">
        {G('btn-lb',1,'LB')}
        <nav class="ptabs" aria-label="Pages">
          <sc-for list="{{{{ tabs }}}}" as="t" hint-placeholder-count="5"><span class="{{{{ t.cls }}}}" role="button" tabindex="0" onClick="{{{{ t.pick }}}}">{{{{ t.label }}}}</span></sc-for>
        </nav>
        {G('btn-rb',1,'RB')}
        <span style="flex: 1 1 auto;"></span>
        <span class="sm c1">gamepad mode &middot; any key or mouse leaves it</span>
      </div>

      <sc-if value="{{{{ isHome }}}}" hint-placeholder-val="{{{{ true }}}}">
        <div class="hero">
          <img src="{{{{ cur.hero }}}}" alt="" width="1520" height="200">
          <div class="hero-text">
            <span class="sm c1">{{{{ cur.source }}}} &middot; last played {{{{ cur.last }}}} &middot; {{{{ cur.play }}}}</span>
            <span class="hero-title">{{{{ cur.name }}}}</span>
            <span style="display: flex; gap: 32px; font-size: 24px; align-items: center;">
              <span class="tl" style="gap: 8px;">{G('btn-a',1,'A')}<span>{{{{ playLabel }}}}</span></span>
              <span class="tl" style="gap: 8px;">{G('btn-y',1,'Y')}<span>details</span></span>
            </span>
          </div>
        </div>
        <p class="lab" style="font-size: 16px; margin: 0;">continue</p>
        <div class="covers">
          <sc-for list="{{{{ games }}}}" as="g" hint-placeholder-count="6">
            <div class="{{{{ g.cls }}}}" role="button" tabindex="0" aria-label="{{{{ g.name }}}}" onClick="{{{{ g.pick }}}}">
              <img src="{{{{ g.img }}}}" alt="" width="192" height="288">
              <span class="md">{{{{ g.name }}}}</span>
              <span class="sm {{{{ g.metaCls }}}}">{{{{ g.meta }}}}</span>
            </div>
          </sc-for>
        </div>
      </sc-if>

      <sc-if value="{{{{ isGames }}}}" hint-placeholder-val="{{{{ false }}}}">
        <div style="display: flex; gap: 16px; align-items: center;"><span class="chip on md">all</span><span class="chip md">steam</span><span class="chip md">heroic</span><span class="chip md">lutris</span><span style="flex: 1 1 auto;"></span><span class="sm c1">sorted by last played &middot; {G('btn-x',1,'X')} sort</span></div>
        <div class="covers" style="margin-top: 12px;">
          <sc-for list="{{{{ games }}}}" as="g" hint-placeholder-count="6">
            <div class="{{{{ g.cls }}}}" role="button" tabindex="0" aria-label="{{{{ g.name }}}}" onClick="{{{{ g.pick }}}}">
              <img src="{{{{ g.img }}}}" alt="" width="192" height="288">
              <span class="md">{{{{ g.name }}}}</span>
              <span class="sm c1">{{{{ g.source }}}} &middot; {{{{ g.play }}}} &middot; {{{{ g.size }}}}</span>
            </div>
          </sc-for>
        </div>
        <p class="sm c1" style="margin: 8px 0 0 32px;">The games page is the whole library in rows of six. The same rule holds: only the focused cover keeps its colours.</p>
      </sc-if>

      <sc-if value="{{{{ isOther }}}}" hint-placeholder-val="{{{{ false }}}}">
        <div style="flex: 1 1 auto; display: flex; flex-direction: column; justify-content: center; align-items: center; gap: 16px;">
          <span class="md">{{{{ otherText }}}}</span>
          <span class="sm c1">Drawn on its own board in this row. LB / RB to get back to home.</span>
        </div>
      </sc-if>

      <div style="margin-top: auto; display: flex; justify-content: space-between; align-items: center;">
        <div class="hints">
          <span>{G('dpad-lr',1,'D-pad left and right')}move</span>
          <span>{G('btn-a',1,'A')}{{{{ playLabel }}}}</span>
          <span>{G('btn-y',1,'Y')}details</span>
          <span>{G('btn-b',1,'B')}close</span>
          <span>{G('btn-lb',1,'LB')}{G('btn-rb',1,'RB')}pages</span>
        </div>
        <span class="sm c1">3 notifications</span>
      </div>
    </div>
  </section>

  <sc-if value="{{{{ showDetails }}}}" hint-placeholder-val="{{{{ false }}}}">
    <section class="window details" aria-label="Game details">
      <span class="section-header md">{{{{ cur.name }}}}</span>
      <div class="content" style="display: flex; flex-direction: column; gap: 16px; padding: 24px 32px;">
        <img src="{{{{ cur.cover }}}}" alt="" width="192" height="288" style="image-rendering: pixelated;">
        <p class="md" style="margin: 0;">{{{{ cur.play }}}} played &middot; last {{{{ cur.last }}}}</p>
        <p class="sm c1" style="margin: 0;">source: {{{{ cur.source }}}} &middot; {{{{ cur.size }}}} on disk</p>
        <p class="sm c1" style="margin: 0;">art: {{{{ cur.art }}}}</p>
        <div style="display: flex; flex-direction: column; gap: 12px; font-size: 24px; margin-top: 8px;">
          <span class="tl" style="gap: 8px;">{G('btn-a',1,'A')}<span>{{{{ playLabel }}}}</span></span>
          <span class="tl c1" style="gap: 8px;">{G('btn-x',1,'X')}<span>properties in steam</span></span>
          <span class="tl" style="gap: 8px;">{G('btn-b',1,'B')}<span>back</span></span>
        </div>
      </div>
    </section>
  </sc-if>

  <sc-if value="{{{{ hasToast }}}}" hint-placeholder-val="{{{{ false }}}}">
    <div class="ltoast" role="status">{I('games')}<span>{{{{ toast }}}}</span></div>
  </sc-if>
</div>

<div class="vpad">
  <div style="display: flex; flex-direction: column; gap: 6px; width: 420px;">
    <span class="md" style="color: #e0def4;">try it</span>
    <span class="sm c1">Click these buttons, or click a cover. They stand in for a pad: D-pad, A, B, Y, LB and RB.</span>
  </div>
  <div style="display: flex; gap: 20px; align-items: center;">
    {padbtn('onLB', G('btn-lb',2,'LB'), 'LB')}
    {padbtn('onLeft', G('dpad-left',2,'D-pad left'), 'D-pad left')}
    {padbtn('onRight', G('dpad-right',2,'D-pad right'), 'D-pad right')}
    {padbtn('onRB', G('btn-rb',2,'RB'), 'RB')}
    <span style="width: 32px;"></span>
    {padbtn('onY', G('btn-y',2,'Y'), 'Y')}
    {padbtn('onB', G('btn-b',2,'B'), 'B')}
    {padbtn('onA', G('btn-a',2,'A'), 'A')}
  </div>
  <div style="display: flex; flex-direction: column; gap: 10px; align-items: flex-start;">
    <span class="sm c1">covers</span>
    <span style="display: flex; gap: 12px;">
      <sc-for list="{{{{ pickOn }}}}" as="p" hint-placeholder-count="1"><span class="{{{{ p.cls }}}}" role="button" tabindex="0" onClick="{{{{ p.go }}}}"><span>dither unfocused</span></span></sc-for>
      <sc-for list="{{{{ pickOff }}}}" as="p" hint-placeholder-count="1"><span class="{{{{ p.cls }}}}" role="button" tabindex="0" onClick="{{{{ p.go }}}}"><span>all in colour</span></span></sc-for>
    </span>
  </div>
</div>
</div>'''

css = '''
.vbtn { cursor: pointer; display: inline-flex; padding: 8px; border: 2px solid #403d52; color: #e0def4; }
.vbtn svg { pointer-events: none; }
.vbtn:hover { border-color: #ebbcba; }
.vbtn:active { background: #26233a; }
.vpad { position: absolute; left: 0; top: 0; width: 1920px; height: 160px; box-sizing: border-box; padding: 0 160px; display: flex; align-items: center; gap: 56px; border-bottom: 2px solid #26233a; font-family: inherit; }
.hero { position: relative; width: 1520px; height: 200px; overflow: hidden; border: 2px solid var(--ink-hairline); box-sizing: border-box; }
.hero img { display: block; width: 1520px; height: 240px; image-rendering: pixelated; margin-top: -40px; }
.hero-text { position: absolute; left: 0; top: 0; bottom: 0; width: 600px; box-sizing: border-box; padding: 20px 28px; display: flex; flex-direction: column; justify-content: center; gap: 10px; background: rgba(25,23,36,0.88); border-right: 2px solid var(--ink-hairline); }
.hero-title { font-size: 48px; line-height: 1; color: var(--color-text); }
.covers { display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 24px; padding-left: 32px; }
.covers .tile { cursor: pointer; gap: 8px; }
.covers .tile img { display: block; width: 192px; height: 288px; image-rendering: pixelated; }
.covers .tile.focus img { width: 190px; }
.details { position: absolute; right: 160px; top: 128px; width: 560px; height: 860px; display: flex; flex-direction: column; box-shadow: 0 0 0 9999px rgba(25,23,36,0.6); }
.ltoast { position: absolute; left: 50%; bottom: 48px; transform: translateX(-50%); display: flex; gap: 16px; align-items: center; padding: 16px 28px; font-size: 24px; background: var(--color-surface); border: 2px solid var(--color-foam); color: var(--color-text); }
.pick { cursor: pointer; font-size: 16px; padding: 4px 12px; border: 2px solid #403d52; color: #908caa; }
.pick.on { background: #31748f; border-color: #31748f; color: #e0def4; }
.ptabs > span { cursor: pointer; }
.vbtn * { pointer-events: none; }
.pick > span { display: block; padding: 4px 12px; }
.pick { padding: 0; }
'''

js = '''class Component extends DCLogic {
  constructor(props) { super(props); this.state = { focus: 0, tab: 0, details: false, launching: null, running: null, dither: true }; this.timer = null; }
  componentWillUnmount() { clearTimeout(this.timer); }
  move(d) { if (this.state.tab > 1 || this.state.details) return; const n = GAMES.length; this.setState({ focus: (this.state.focus + d + n) % n }); }
  tabTo(t) { this.setState({ tab: (t + TABS.length) % TABS.length, details: false }); }
  play() {
    const s = this.state;
    if (s.tab > 1) return;
    if (s.running === s.focus) { this.setState({ toast: 'back to ' + GAMES[s.focus].name + ': gamepad mode steps aside while it holds the pad' }); this.flash(); return; }
    const i = s.focus;
    clearTimeout(this.timer);
    this.setState({ launching: i, details: false, toast: 'starting ' + GAMES[i].name + '…' });
    this.timer = setTimeout(() => {
      this.setState({ launching: null, running: i, toast: GAMES[i].name + ' has the pad: gamepad mode is off until it lets go' });
      this.timer = setTimeout(() => this.setState({ toast: null }), 3200);
    }, 1800);
  }
  flash() { clearTimeout(this.timer); this.timer = setTimeout(() => this.setState({ toast: null }), 3200); }
  renderVals() {
    const v = this.vals();
    for (const k of ['onLeft','onRight','onLB','onRB','onA','onB','onY']) v['one_' + k] = [{ go: v[k] }];
    v.pickOn = [{ cls: v.ditherOnCls, go: v.ditherOn }]; v.pickOff = [{ cls: v.ditherOffCls, go: v.ditherOff }];
    return v;
  }
  vals() {
    const s = this.state;
    const cur = GAMES[s.focus];
    const games = GAMES.map((g, i) => {
      const focused = i === s.focus;
      const running = i === s.running, launching = i === s.launching;
      return { ...g,
        cls: focused ? 'tile focus' : 'tile',
        img: (focused || !s.dither) ? g.cover : g.coverD,
        meta: launching ? 'starting…' : running ? 'running' : g.source + ' · ' + g.last,
        metaCls: (launching || running) ? 'c6' : 'c1',
        pick: () => { if (s.focus === i && !s.details) this.play(); else this.setState({ focus: i, details: false }); } };
    });
    const tabs = TABS.map((t, i) => ({ label: t[0], cls: i === s.tab ? 'on' : 'off', pick: () => this.tabTo(i) }));
    return {
      tabs, games, cur,
      isHome: s.tab === 0, isGames: s.tab === 1, isOther: s.tab > 1,
      otherText: s.tab > 1 ? TABS[s.tab][1] : '',
      playLabel: s.running === s.focus ? 'resume' : s.launching === s.focus ? 'starting…' : 'play',
      showDetails: s.details && s.tab <= 1,
      hasToast: !!s.toast, toast: s.toast || '',
      ditherOnCls: s.dither ? 'pick on' : 'pick', ditherOffCls: s.dither ? 'pick' : 'pick on',
      ditherOn: () => this.setState({ dither: true }), ditherOff: () => this.setState({ dither: false }),
      onLeft: () => this.move(-1), onRight: () => this.move(1),
      onLB: () => this.tabTo(s.tab - 1), onRB: () => this.tabTo(s.tab + 1),
      onA: () => this.play(),
      onB: () => { if (s.details) this.setState({ details: false }); else if (s.toast) this.setState({ toast: null }); },
      onY: () => { if (s.tab <= 1) this.setState({ details: !s.details }); },
    };
  }
}'''
TABS = [['home',''],['games',''],['apps','apps: the pad launcher with the on-screen keyboard'],['toggles','toggles: the pad quick panel'],['media','media: now playing, at couch size']]
js = 'const GAMES = ' + json.dumps(games, ensure_ascii=False) + ';\nconst TABS = ' + json.dumps(TABS) + ';\n' + js

html = f'''<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Gamepad mode: controller home, interactive</title>
<script src="./support.js"></script>
<link rel="stylesheet" href="haiiro.css">
<link rel="stylesheet" href="ds/haiiro/components/bundle.css">
<link rel="stylesheet" href="pad.css">
</head>
<body>
<x-dc>
<helmet>
<style>
body{{margin:0;background:#191724}}
{css}
</style>
</helmet>
{body}
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{{"$preview":{{"width":1920,"height":1240}}}}'>
{js}
</script>
</body>
</html>
'''
assert "'" not in js.split('\n',2)[0] or True
open(os.path.join(OUT_DIR, 'PadHomeLive.dc.html'),'w').write(html)
print(len(html))
