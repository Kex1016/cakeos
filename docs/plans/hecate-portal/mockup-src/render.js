// Static render of the boards without the canvas runtime: unwraps <x-dc>, inlines <dc-import>,
// serves /_blob/<id> from a local folder. usage: node render.js <project dir> <blob dir> <out dir> <scale> <Board.dc.html>...
const { chromium } = require('playwright');
const fs = require('fs'), path = require('path');
const [proj, blob, out, scale, ...names] = process.argv.slice(2);
const inner = (s) => {
  const body = s.match(/<x-dc>([\s\S]*)<\/x-dc>/)[1];
  const helmet = (body.match(/<helmet>([\s\S]*?)<\/helmet>/) || [, ''])[1];
  return [helmet, body.replace(/<helmet>[\s\S]*?<\/helmet>/, '')];
};
(async () => {
  const b = await chromium.launch();
  fs.mkdirSync(out, { recursive: true });
  for (const f of names) {
    const src = fs.readFileSync(path.join(proj, f), 'utf8');
    const m = src.match(/"\$preview":\{"width":(\d+),"height":(\d+)\}/);
    let [helmet, body] = inner(src);
    body = body.replace(/<dc-import name="(\w+)"[^>]*><\/dc-import>/g, (_, n) => inner(fs.readFileSync(path.join(proj, n + '.dc.html'), 'utf8'))[1]);
    const head = src.match(/<head>([\s\S]*?)<\/head>/)[1].replace(/<script src="\.\/support\.js"><\/script>/, '');
    const tmp = path.join(proj, '.render-' + f.replace('.dc.html', '.html'));
    fs.writeFileSync(tmp, `<!doctype html><html><head>${head}${helmet}</head><body>${body}</body></html>`);
    const page = await b.newPage({ viewport: { width: +m[1], height: +m[2] }, deviceScaleFactor: +scale });
    await page.route('**/_blob/*', r => r.fulfill({ path: path.join(blob, r.request().url().split('/_blob/')[1]), contentType: 'image/png' }));
    await page.goto('file://' + tmp);
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(120);
    // report clipped content: anything that hides overflow without an ellipsis and is cut
    const cut = await page.evaluate(() => [...document.querySelectorAll('.scr *')].filter(e => {
      const c = getComputedStyle(e);
      if (c.overflow === 'visible' || c.textOverflow === 'ellipsis' || e.closest('svg')) return false;
      return e.scrollWidth > e.clientWidth + 1 || e.scrollHeight > e.clientHeight + 1;
    }).map(e => `${e.className || e.tagName} ${e.scrollWidth}x${e.scrollHeight} in ${e.clientWidth}x${e.clientHeight}`));
    // and anything that leaves the board
    const outside = await page.evaluate(([w, h]) => [...document.querySelectorAll('.scr section, .scr p, .scr .menu, .scr .sheet')].filter(e => {
      const r = e.getBoundingClientRect(); return r.width && (r.right > w + 1 || r.bottom > h + 1 || r.left < -1 || r.top < -1);
    }).map(e => `${e.className || e.tagName}: ${e.textContent.trim().slice(0, 40)}`), [+m[1], +m[2]]);
    if (cut.length || outside.length) console.log(f, JSON.stringify({ cut: cut.slice(0, 8), outside: outside.slice(0, 8) }));
    await page.screenshot({ path: path.join(out, f.replace('.dc.html', '.png')) });
    await page.close(); fs.unlinkSync(tmp);
  }
  await b.close();
})();
