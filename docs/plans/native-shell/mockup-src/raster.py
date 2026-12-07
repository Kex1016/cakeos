import re, sys
def parse(d):
    toks=re.findall(r'[MmHhVvLlZz]|-?\d*\.?\d+', d)
    polys=[]; cur=[]; x=y=0; sx=sy=0; cmd=None; i=0
    def num():
        nonlocal i
        v=float(toks[i]); i+=1; return v
    while i<len(toks):
        t=toks[i]
        if re.match(r'[A-Za-z]',t): cmd=t; i+=1
        if cmd in 'Zz':
            if cur: polys.append(cur); cur=[]
            x,y=sx,sy; cmd=None; continue
        if cmd=='M': x=num(); y=num(); sx,sy=x,y; 
        elif cmd=='m': x+=num(); y+=num(); sx,sy=x,y
        elif cmd=='L': x=num(); y=num()
        elif cmd=='l': x+=num(); y+=num()
        elif cmd=='H': x=num()
        elif cmd=='h': x+=num()
        elif cmd=='V': y=num()
        elif cmd=='v': y+=num()
        else: raise ValueError(cmd)
        if cmd in 'Mm':
            if cur: polys.append(cur)
            cur=[(x,y)]; cmd='L' if cmd=='M' else 'l'
        else: cur.append((x,y))
    if cur: polys.append(cur)
    return polys
def inside(poly,px,py):
    c=False; n=len(poly)
    for k in range(n):
        x1,y1=poly[k]; x2,y2=poly[(k+1)%n]
        if (y1>py)!=(y2>py):
            xi=x1+(py-y1)*(x2-x1)/(y2-y1)
            if px<xi: c=not c
    return c
def raster(svgtext, n=24):
    ds=re.findall(r'<path[^>]*\sd="([^"]+)"', svgtext)
    polys=[p for d in ds for p in parse(d)]
    g=[[0]*n for _ in range(n)]
    for y in range(n):
        for x in range(n):
            # nonzero-ish union: any subpath containing the center
            if any(inside(p,x+.5,y+.5) for p in polys): g[y][x]=1
    return g
def show(g): return '\n'.join(''.join('#' if v else '.' for v in r) for r in g)
if __name__=='__main__':
    for f in sys.argv[1:]:
        print('==',f); print(show(raster(open(f).read())))
