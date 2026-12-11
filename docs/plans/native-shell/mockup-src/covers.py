# Original placeholder game art for the controller-home mockup (fictional games).
# Art is drawn at low resolution, then scaled with nearest-neighbour.
import math, random
from PIL import Image, ImageDraw, ImageFont
import os
OUT = os.environ.get("ART_OUT", "assets")
UF = "/usr/share/fonts/opentype/unifont/unifont.otf"
def font(px): return ImageFont.truetype(UF, px)

PAL = {"base":"#191724","surface":"#1f1d2e","overlay":"#26233a","muted":"#6e6a86","subtle":"#908caa",
       "text":"#e0def4","love":"#eb6f92","gold":"#f6c177","rose":"#ebbcba","pine":"#31748f",
       "foam":"#9ccfd8","iris":"#c4a7e7","hlm":"#403d52","hlh":"#524f67"}
def hx(h): h=h.lstrip('#'); return tuple(int(h[i:i+2],16) for i in (0,2,4))
PALRGB = [hx(v) for v in PAL.values()]
BAYER = [[0,8,2,10],[12,4,14,6],[3,11,1,9],[15,7,13,5]]

def grad(d, w, h, top, bot, y0=0, y1=None):
    y1 = h if y1 is None else y1
    a, b = hx(top), hx(bot)
    for y in range(y0, y1):
        t = (y-y0)/max(1,(y1-y0-1))
        d.line([(0,y),(w,y)], fill=tuple(int(a[i]+(b[i]-a[i])*t) for i in range(3)))

def title(d, w, y, text, fill, shadow="#0b0a12", size=16, x=None):
    f = font(size)
    tw = d.textlength(text, font=f)
    x = (w-tw)//2 if x is None else x
    d.text((x+1,y+1), text, font=f, fill=shadow)
    d.text((x,y), text, font=f, fill=fill)

def stars(d, w, h, n, seed, col="#e0def4"):
    r = random.Random(seed)
    for _ in range(n): d.point((r.randrange(w), r.randrange(h)), fill=col)

# Each scene draws on a w x h canvas; covers are 96x144, heroes 380x60 (drawn wide).
def lantern(w, h, hero=False):
    im = Image.new("RGB",(w,h)); d = ImageDraw.Draw(im)
    grad(d,w,h,"#0d1a2b","#1e3b3a")
    stars(d,w,h*2//3, w//6, 1, "#9fb8c9")
    cx, cy = (w*0.72 if hero else w/2), h*0.42
    for r,c in ((34,"#3c4a2f"),(24,"#6b6a35"),(15,"#c8a24a"),(8,"#ffe7a0")):
        rr = r*(0.6 if hero else 1)
        d.ellipse([cx-rr,cy-rr,cx+rr,cy+rr], fill=c)
    # lantern body
    d.rectangle([cx-3,cy-5,cx+3,cy+5], fill="#fff6d0"); d.line([(cx,cy-9),(cx,cy-5)], fill="#2a2a2a")
    # moth
    mx, my = cx-(30 if not hero else 50), cy-18
    d.polygon([(mx,my),(mx-10,my-6),(mx-12,my+3)], fill="#d9cfa8"); d.polygon([(mx,my),(mx+10,my-6),(mx+12,my+3)], fill="#d9cfa8")
    d.line([(mx,my-3),(mx,my+4)], fill="#4a3f2a")
    # trees
    r = random.Random(3)
    for i in range(0, w, 7):
        th = r.randint(h//5, h//3); x = i + r.randint(-2,2)
        d.polygon([(x, h-th-10), (x-6, h), (x+6, h)], fill="#08120f")
    d.rectangle([0,h-8,w,h], fill="#050b09")
    if not hero: title(d,w,h-40,"LANTERN",  "#ffe7a0"); title(d,w,h-24,"MOTH","#ffe7a0")
    return im

def saltwind(w, h, hero=False):
    im = Image.new("RGB",(w,h)); d = ImageDraw.Draw(im)
    hor = int(h*0.55)
    grad(d,w,h,"#2b1640","#f08a4b",0,hor)
    sx = w*0.5 if not hero else w*0.3
    d.ellipse([sx-14,hor-16,sx+14,hor+12], fill="#ffd27a")
    grad(d,w,h,"#2c4f6e","#0c1b2c",hor,h)
    r = random.Random(5)
    for y in range(hor+3, h, 4):
        for _ in range(w//12):
            x = r.randrange(w); d.line([(x,y),(x+r.randint(2,6),y)], fill="#5f86a8")
    bx = w*0.62 if not hero else w*0.62
    d.polygon([(bx,hor-34),(bx,hor-4),(bx+18,hor-4)], fill="#efe6d8")
    d.polygon([(bx-2,hor-28),(bx-2,hor-4),(bx-14,hor-4)], fill="#d8cbb8")
    d.polygon([(bx-16,hor-3),(bx+20,hor-3),(bx+14,hor+3),(bx-12,hor+3)], fill="#3b2418")
    for i in range(3):
        gx, gy = w*0.25+i*9, h*0.18+i*4
        d.line([(gx-3,gy),(gx,gy+2),(gx+3,gy)], fill="#2b1640")
    if not hero: title(d,w,10,"SALTWIND","#fff1d6", "#4a1f2a")
    return im

def orbit(w, h, hero=False):
    im = Image.new("RGB",(w,h)); d = ImageDraw.Draw(im)
    grad(d,w,h,"#140b2e","#3a1d5c")
    stars(d,w,h,w//3,7)
    px, py, pr = (w*0.5, h*0.4, 26) if not hero else (w*0.8, h*0.55, 20)
    d.ellipse([px-pr,py-pr,px+pr,py+pr], fill="#d47aa7")
    d.ellipse([px-pr+6,py-pr+4,px+pr-10,py+pr-12], fill="#e99bc0")
    d.arc([px-pr-14,py-8,px+pr+14,py+10], 0, 180, fill="#f6c177", width=2)
    d.arc([px-pr-14,py-8,px+pr+14,py+10], 180, 360, fill="#9b7a4a", width=1)
    # cup on the moon
    cx, cy = (w*0.28, h*0.72) if not hero else (w*0.15, h*0.55)
    d.rectangle([cx-7,cy-6,cx+7,cy+6], fill="#f4efe6"); d.arc([cx+4,cy-4,cx+12,cy+4], 270, 90, fill="#f4efe6", width=2)
    for i in range(3): d.line([(cx-4+i*4,cy-9),(cx-3+i*4,cy-14)], fill="#c4a7e7")
    if not hero: title(d,w,h-40,"ORBIT","#f6c177"); title(d,w,h-24,"CAFE","#f6c177")
    return im

def deepwell(w, h, hero=False):
    im = Image.new("RGB",(w,h)); d = ImageDraw.Draw(im)
    grad(d,w,h,"#0b2b2a","#020807")
    sl, sr = int(w*0.3), int(w*0.7)
    if hero: sl, sr = int(w*0.42), int(w*0.58)
    d.rectangle([0,0,sl,h], fill="#11302c"); d.rectangle([sr,0,w,h], fill="#11302c")
    r = random.Random(9)
    for y in range(0,h,6):
        for x in list(range(0,sl,10))+list(range(sr,w,10)):
            d.rectangle([x+(y//6%2)*5,y,x+(y//6%2)*5+8,y+4], outline="#0a221f")
    # light shaft
    for y in range(h):
        t = 1-y/h; c = (int(40+150*t), int(120+120*t), int(110+110*t))
        if r.random() < t*0.8: d.point((r.randint(sl+4,sr-4), y), fill=c)
    # ladder
    lx = sl+6
    d.line([(lx,0),(lx,h)], fill="#7a5c3a"); d.line([(lx+8,0),(lx+8,h)], fill="#7a5c3a")
    for y in range(4,h,8): d.line([(lx,y),(lx+8,y)], fill="#7a5c3a")
    # explorer with lamp
    ex, ey = (sl+sr)//2+6, int(h*0.6)
    d.rectangle([ex-2,ey-6,ex+2,ey+4], fill="#e0c9a0"); d.ellipse([ex+3,ey-4,ex+7,ey], fill="#fff1a0")
    if not hero: title(d,w,8,"DEEPWELL","#9ff0dc", "#02100e")
    return im

def tinknight(w, h, hero=False):
    im = Image.new("RGB",(w,h)); d = ImageDraw.Draw(im)
    grad(d,w,h,"#8fb6c9","#e8d9c0")
    # castle
    base = int(h*0.62) if not hero else h-12
    cx = w//2 if not hero else int(w*0.7)
    if hero:
        d.rectangle([cx-30,base-22,cx+30,base], fill="#6b6f80")
        for t in (-30,-10,10,24): d.rectangle([cx+t-6,base-32,cx+t+6,base-22], fill="#5a5d6c")
        d.polygon([(cx-2,base-44),(cx-2,base-34),(cx+12,base-39)], fill="#c0392b"); d.line([(cx-2,base-44),(cx-2,base-22)], fill="#2a2a2a")
    else:
      d.rectangle([cx-30,base-30,cx+30,base], fill="#6b6f80")
      for t in (-30,-10,10,30):
        d.rectangle([cx+t-6,base-48,cx+t+6 if t<30 else cx+t, base-30], fill="#5a5d6c")
      d.polygon([(cx-2,base-62),(cx-2,base-48),(cx+12,base-55)], fill="#c0392b")
      d.line([(cx-2,base-62),(cx-2,base-30)], fill="#2a2a2a")
    d.rectangle([0,base,w,h], fill="#5f8a4a")
    # knight
    kx, ky = (int(w*0.3), h-30) if not hero else (int(w*0.2), h-10)
    d.rectangle([kx-6,ky-14,kx+6,ky+4], fill="#c9ced8")
    d.rectangle([kx-5,ky-24,kx+5,ky-14], fill="#dfe3ea"); d.line([(kx-4,ky-19),(kx+4,ky-19)], fill="#1b1b1b")
    d.line([(kx+9,ky-26),(kx+9,ky+2)], fill="#e8e8e8"); d.line([(kx+7,ky-8),(kx+11,ky-8)], fill="#7a5c3a")
    d.polygon([(kx,ky-28),(kx+3,ky-24),(kx-3,ky-24)], fill="#c0392b")
    if not hero: title(d,w,8,"TIN KNIGHT","#2a2f3c", "#f2ead8")
    return im

def nightbus(w, h, hero=False):
    im = Image.new("RGB",(w,h)); d = ImageDraw.Draw(im)
    grad(d,w,h,"#0a0820","#2a1446")
    r = random.Random(11)
    x = 0
    while x < w:
        bw = r.randint(8,16); bh = r.randint(h//4, h//2 + (0 if hero else 10))
        d.rectangle([x,h-bh-16,x+bw,h], fill=r.choice(["#14112b","#1b1733","#100d22"]))
        for wy in range(h-bh-12, h-20, 4):
            for wx in range(x+2, x+bw-2, 3):
                if r.random()<0.3: d.point((wx,wy), fill=r.choice(["#f6c177","#9ccfd8","#eb6f92"]))
        x += bw+1
    d.rectangle([0,h-16,w,h], fill="#141020"); 
    for xx in range(0,w,10): d.line([(xx,h-8),(xx+5,h-8)], fill="#6e6a86")
    # bus
    bx = w//2-28 if not hero else int(w*0.55)
    d.rectangle([bx,h-34,bx+56,h-14], fill="#e2a83a"); d.rectangle([bx,h-22,bx+56,h-20], fill="#b5532a")
    for i in range(6): d.rectangle([bx+3+i*9,h-31,bx+9+i*9,h-25], fill="#fff4c2")
    d.ellipse([bx+6,h-17,bx+14,h-9], fill="#111"); d.ellipse([bx+42,h-17,bx+50,h-9], fill="#111")
    d.rectangle([bx+56,h-20,bx+58,h-17], fill="#fff7d6")
    if not hero: title(d,w,10,"NIGHT BUS","#ff7ab6", "#20062a")
    return im

GAMES = [("lantern",lantern),("saltwind",saltwind),("orbit",orbit),("deepwell",deepwell),("tinknight",tinknight),("nightbus",nightbus)]

def dither(im, spread=72):
    w,h = im.size; src = im.load(); out = Image.new("RGB",(w,h)); o = out.load()
    for y in range(h):
        for x in range(w):
            t = (BAYER[y%4][x%4]+0.5)/16-0.5
            c = tuple(v+t*spread for v in src[x,y])
            o[x,y] = min(PALRGB, key=lambda p: sum((p[i]-c[i])**2 for i in range(3)))
    return out

if __name__ == "__main__":
    for name, fn in GAMES:
        c = fn(96,144); h = fn(380,60,hero=True)
        c.resize((384,576), Image.NEAREST).save(f"{OUT}/{name}-cover.png")
        dither(c).resize((384,576), Image.NEAREST).save(f"{OUT}/{name}-cover-d.png")
        h.resize((1520,240), Image.NEAREST).save(f"{OUT}/{name}-hero.png")
        dither(h).resize((1520,240), Image.NEAREST).save(f"{OUT}/{name}-hero-d.png")
    # contact sheet for checking
    sheet = Image.new("RGB",(6*400, 1200), "#191724")
    for i,(name,_) in enumerate(GAMES):
        sheet.paste(Image.open(f"{OUT}/{name}-cover.png"), (i*400,0)); sheet.paste(Image.open(f"{OUT}/{name}-cover-d.png"), (i*400,600))
    sheet.resize((1200,600)).save(f"{OUT}/sheet.png")
    hs = Image.new("RGB",(1520, 6*250), "#191724")
    for i,(name,_) in enumerate(GAMES): hs.paste(Image.open(f"{OUT}/{name}-hero.png"), (0,i*250))
    hs.resize((760,750)).save(f"{OUT}/heroes.png")
