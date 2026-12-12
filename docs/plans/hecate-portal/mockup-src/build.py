#!/usr/bin/env python3
# Writes every "Portal and services" board into a copy of the canvas's project folder and lays
# them out in canvas.json below the rows that are already there.
# usage: build.py <canvas project dir> [--index]     (--index also rewrites canvas.json)
import os, sys, json, shutil, importlib
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import kit

OUT = sys.argv[1]
kit.OUT = OUT
MODULES = ['b_satchel', 'b_services', 'b_portal', 'b_scribe', 'b_wisp', 'b_ley', 'b_scry', 'b_pad']
for m in MODULES:
    if os.path.exists(os.path.join(HERE, m + '.py')):
        mod = importlib.import_module(m)
        for fn in mod.ALL: fn()
shutil.copy(os.path.join(HERE, 'portal.css'), os.path.join(OUT, 'portal.css'))
print(len(kit.BOARDS), 'boards')

# rows of the canvas: (note id, title, [board files in order]); filled from each module's ROWS
ROWS = []
for m in MODULES:
    if m in sys.modules: ROWS += sys.modules[m].ROWS
DATE = '2026-12-12'
TOP = 18280          # first row's y: 240 below the logo row, plus room for the title
GAP, ROWGAP, TITLE = 80, 240, 260

if '--index' in sys.argv:
    path = os.path.join(OUT, 'canvas.json')
    c = json.load(open(path))
    size = {f: (t, w, h) for f, t, w, h in kit.BOARDS}
    mine = set(size)
    # drop what an earlier run placed, then place again
    for f in list(c['boards']):
        if f in mine: del c['boards'][f]
    c['order'] = [f for f in c['order'] if f not in mine]
    for k in [k for k in c['notes'] if k.startswith('portal')]:
        del c['notes'][k]
    c['noteOrder'] = [k for k in c.get('noteOrder', []) if not k.startswith('portal')]
    # the canvas page wrote the last entry of noteOrder itself, and a publish that changes a
    # line the page wrote is refused: keep that entry last and put this row's notes before it
    last_note = c['noteOrder'].pop() if c['noteOrder'] else None
    y = TOP
    placed = set()
    for i, (nid, title, files) in enumerate(ROWS):
        x = 0; hmax = 0
        for f in files:
            t, w, h = size[f]
            c['boards'][f] = {'x': x, 'y': y, 'w': w, 'h': h, 'title': t}
            c['order'].append(f); placed.add(f)
            x += w + GAP; hmax = max(hmax, h)
        c['notes'][nid] = {'kind': 'title1', 'maxW': x - GAP, 'w': 240, 'x': 0, 'y': y - TITLE,
                           'text': f'{title} (proposal, {DATE})'}
        c['noteOrder'].append(nid)
        y += hmax + ROWGAP + TITLE - 20
    assert placed == mine, mine - placed
    note = open(os.path.join(HERE, 'note.txt')).read().strip()
    c['notes']['portal'] = {'fill': 'teal', 'size': 24, 'w': 680, 'x': -800, 'y': TOP, 'text': note}
    c['noteOrder'].append('portal')
    if last_note: c['noteOrder'].append(last_note)
    json.dump(c, open(path, 'w'), ensure_ascii=False, indent=1)
    print('index: rows to y =', y)
