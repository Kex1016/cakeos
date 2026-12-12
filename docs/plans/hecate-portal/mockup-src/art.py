# Placeholder pictures for the boards (photos, a video frame, album covers): original, procedural
# night scenes in haiiro's inks. Each is drawn small and shown at whole multiples.
# usage: python3 art.py <out dir>   -> <name>.png (colour), <name>-d.png (two-tone dither)
import sys, os, math, random
import numpy as np
from PIL import Image

HX = lambda h: np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], float)
PAL = {k: HX(v) for k, v in dict(base='#191724', surface='#1f1d2e', overlay='#26233a', hlm='#403d52', hlh='#524f67',
       muted='#6e6a86', subtle='#908caa', text='#e0def4', love='#eb6f92', gold='#f6c177', rose='#ebbcba',
       pine='#31748f', foam='#9ccfd8', iris='#c4a7e7', deep='#12101b', ink='#0d0c14').items()}
BAYER = np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]) / 16.0

def ridge(w, r, base, amp, rough):
    xs = np.arange(w) / w
    y = np.zeros(w)
    for k in range(1, rough + 1):
        y += math.sin(r.random() * 9) * np.sin(xs * math.pi * 2 * k * r.uniform(.6, 1.6) + r.random() * 9) / k
    return base + amp * y / 1.6

def scene(seed, w, h, sky=('deep', 'overlay'), glow='iris', land=('hlm', 'overlay', 'ink'), moon='text',
          water=False, trees=True, aurora=None, crescent=False):
    r = random.Random(seed)
    im = np.zeros((h, w, 3))
    yy, xx = np.mgrid[0:h, 0:w]
    t = (yy / (h - 1))[..., None]
    im[:] = PAL[sky[0]] * (1 - t) + PAL[sky[1]] * t
    mx, my, mr = w * r.uniform(.2, .8), h * r.uniform(.18, .36), h * r.uniform(.07, .12)
    d = np.hypot(xx - mx, yy - my)
    halo = np.clip(1 - (d - mr) / (mr * 4.5), 0, 1)[..., None] ** 2
    im = im * (1 - .45 * halo) + PAL[glow] * .45 * halo
    if aurora:
        for i, tok in enumerate(aurora):
            band = h * (.2 + .13 * i) + np.sin(xx / w * math.pi * (2 + i) + seed + i) * h * .07
            a = np.clip(1 - np.abs(yy - band) / (h * .09), 0, 1)[..., None] * .55
            im = im * (1 - a) + PAL[tok] * a
    for _ in range(w * h // 260):
        x, y = r.randrange(w), r.randrange(int(h * .62))
        im[y, x] = PAL['text'] if r.random() < .3 else PAL['subtle']
    disc = d <= mr
    if crescent: disc &= np.hypot(xx - mx - mr * .45, yy - my + mr * .15) > mr * .95
    im[disc] = PAL[moon]
    horizon = h * (.72 if water else 1.0)
    for i, tok in enumerate(land):
        line = ridge(w, r, h * (.5 + .1 * i if not water else .46 + .09 * i), h * (.16 - .03 * i), 3 + i)
        line = np.minimum(line, horizon - 2) if water else line
        mask = (yy >= line[None, :]) & (yy < horizon)
        im[mask] = PAL[tok]
        if trees and i == len(land) - 1:
            x = r.randint(0, 5)
            while x < w:
                th = r.randint(h // 9, h // 4); base = int(min(line[min(x, w - 1)], horizon - 2))
                for k in range(th):
                    half = int(k * .28) + (1 if k % 3 == 0 and k > 2 else 0)
                    y = base - th + k
                    if 0 <= y < h: im[y, max(0, x - half):min(w, x + half + 1)] = PAL[tok]
                x += r.randint(4, 13)
    if water:
        hz = int(horizon)
        for y in range(hz, h):
            src = max(0, hz - 1 - (y - hz))
            shift = int(round(math.sin(y * 1.7) * (y - hz) * .12))
            row = np.roll(im[src], shift, axis=0)
            im[y] = row * .62 + PAL['deep'] * .38
    return np.clip(im, 0, 255)

def quant(im, toks, strength=1.0):
    """ordered dither to a small palette: per pixel the two nearest inks, mixed by the Bayer threshold"""
    h, w, _ = im.shape
    pal = np.array([PAL[k] for k in toks])
    d = ((im[:, :, None, :] - pal[None, None]) ** 2).sum(-1)
    order = np.argsort(d, axis=-1)
    a, b = order[..., 0], order[..., 1]
    da, db = np.take_along_axis(d, a[..., None], -1)[..., 0] ** .5, np.take_along_axis(d, b[..., None], -1)[..., 0] ** .5
    mix = da / np.maximum(da + db, 1e-6)
    th = np.tile(BAYER, (h // 4 + 1, w // 4 + 1))[:h, :w]
    pick = np.where(mix * strength > th * .98 + .01, b, a)
    return pal[pick].astype(np.uint8)

def two_tone(im):
    """the design system's photo treatment: two tones (base, muted), contrast pushed, ordered dither"""
    lum = im @ np.array([.3, .59, .11]) / 255
    lo, hi = np.percentile(lum, 2), np.percentile(lum, 99.5)
    lum = np.clip((lum - lo) / max(hi - lo, 1e-6), 0, 1) ** .55
    lum = 1 / (1 + np.exp(-(lum - .42) * 7))
    h, w = lum.shape
    th = np.tile(BAYER, (h // 4 + 1, w // 4 + 1))[:h, :w]
    out = np.where((lum > th * .92 + .04)[..., None], PAL['muted'], PAL['base'])
    return out.astype(np.uint8)

FULL = ['deep', 'ink', 'base', 'surface', 'overlay', 'hlm', 'hlh', 'muted', 'subtle', 'text', 'pine', 'foam', 'iris', 'rose', 'gold', 'love']
SCENES = {
    # name: (seed, kwargs)
    'moonlake':  (11, dict(water=True, glow='foam', land=('hlm', 'overlay', 'ink'))),
    'pines':     (23, dict(glow='iris', land=('hlh', 'hlm', 'ink'), sky=('deep', 'overlay'))),
    'dusk':      (37, dict(glow='gold', moon='gold', sky=('overlay', 'love'), land=('pine', 'overlay', 'ink'), trees=False)),
    'aurora':    (41, dict(glow='foam', aurora=('foam', 'iris'), land=('overlay', 'ink'), crescent=True)),
    'tarn':      (58, dict(water=True, glow='rose', moon='rose', sky=('deep', 'hlm'), land=('hlm', 'ink'))),
    'crescent':  (64, dict(glow='iris', crescent=True, sky=('ink', 'surface'), land=('pine', 'hlm', 'ink'))),
    'ridge':     (72, dict(glow='gold', sky=('deep', 'pine'), land=('hlh', 'overlay', 'ink'), trees=False)),
    'hollow':    (85, dict(glow='love', moon='rose', sky=('ink', 'overlay'), land=('hlm', 'ink'))),
}
# size name -> (w, h) in art pixels
SIZES = {'': (240, 150), '-t': (60, 38), '-sq': (96, 96), '-v': (256, 144)}

def main(out):
    os.makedirs(out, exist_ok=True)
    for name, (seed, kw) in SCENES.items():
        for suf, (w, h) in SIZES.items():
            im = scene(seed, w, h, **kw)
            Image.fromarray(quant(im, FULL)).save(f'{out}/{name}{suf}.png')
            Image.fromarray(two_tone(im)).save(f'{out}/{name}{suf}-d.png')

if __name__ == '__main__':
    main(sys.argv[1])
