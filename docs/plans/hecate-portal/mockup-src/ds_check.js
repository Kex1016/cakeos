// Renders every card ds.py wrote twice and compares them: once as the design system will show it
// (tokens.css made from its tokens.json, its fonts, its bundle.css with portal.ds.css appended) and
// once on the canvas's own stylesheets (<out>/check/<Comp>.html). Writes <out>/shots/<Comp>.{ds,cv}.png
// and prints how many pixels differ.
// usage: node ds_check.js <ds.py out dir> <dir with the system's bundle.css, tokens.json, fonts/> <blob dir> [Comp...]
const { chromium } = require('playwright');
const fs = require('fs'), path = require('path');
const [out, sys, blob, ...only] = process.argv.slice(2);
const tok = JSON.parse(fs.readFileSync(path.join(sys, 'tokens.json'), 'utf8'));
let vars = '';
for (const [fam, v] of Object.entries(tok)) {
  if (fam === 'type' || !v || !v.tokens) continue;
  for (const t of v.tokens) vars += `--${t.name}: ${typeof t.value === 'string' || typeof t.value === 'number' ? t.value : Object.values(t.value)[0]}; `;
}
for (const [k, v] of Object.entries(tok.type.families)) vars += `--font-${k}: ${v}; `;
// CANVAS_FONTS=1: the canvas's shorter font stack and no glyph-fallback face, so that what still differs
// is a real style difference and not a glyph the VGA face lacks coming from another fallback font
const plain = !!process.env.CANVAS_FONTS;
if (plain) vars += '--font-mono: IBM, ui-monospace, monospace; --font-display: "Jacquard 24", IBM, serif; ';
const faces = tok.type.fonts.filter(f => !(plain && f.unicodeRange)).map(f => `@font-face { font-family: ${f.family}; src: url("file://${path.resolve(sys, f.file)}"); font-weight: ${f.weight}; font-style: ${f.style || 'normal'};${f.unicodeRange ? ` unicode-range: ${f.unicodeRange};` : ''} }`).join('\n');
const css = `${faces}\n:root { ${vars} }\n` + fs.readFileSync(path.join(sys, 'bundle.css'), 'utf8') + '\n' + fs.readFileSync(path.join(out, 'portal.ds.css'), 'utf8');
(async () => {
  const b = await chromium.launch();
  const shots = path.join(out, 'shots'); fs.mkdirSync(shots, { recursive: true });
  const cards = JSON.parse(fs.readFileSync(path.join(out, 'cards.json'), 'utf8')).filter(c => !only.length || only.includes(c[0]));
  for (const [name, group, height, width] of cards) {
    const w = width || 1000;
    const pv = fs.readFileSync(path.join(out, 'project', 'components', name, 'preview.html'), 'utf8').replace('<head>', `<head><style>${css}</style>`);
    const tmp = path.join(out, 'check', name + '.ds.html'); fs.writeFileSync(tmp, pv);
    const res = {};
    for (const [kind, file] of [['ds', tmp], ['cv', path.join(out, 'check', name + '.html')]]) {
      const page = await b.newPage({ viewport: { width: w, height }, deviceScaleFactor: 1 });
      await page.route('**/_blob/*', r => { const p = path.join(blob, r.request().url().split('/_blob/')[1]); fs.existsSync(p) ? r.fulfill({ path: p, contentType: 'image/png' }) : r.abort(); });
      await page.goto('file://' + path.resolve(file));
      await page.evaluate(() => document.fonts.ready); await page.waitForTimeout(100);
      res[kind] = await page.evaluate(() => { const e = document.body.firstElementChild; const r = (e.classList.contains('scr') ? e.firstElementChild : e).getBoundingClientRect(); return [Math.ceil(r.width), Math.ceil(r.height)]; });
      await page.screenshot({ path: path.join(shots, `${name}.${kind}.png`) });
      await page.close();
    }
    console.log(name.padEnd(16), 'card', w + 'x' + height, 'content ds', res.ds.join('x'), 'cv', res.cv.join('x'), res.ds[1] > height ? ' TALLER THAN CARD' : '', res.ds[0] > w ? ' WIDER THAN CARD' : '');
  }
  await b.close();
})();
