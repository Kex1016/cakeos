# App icons: 24x24 (shown 24/48/72/96) and a hand-tuned 16x16 (bar, launcher rows, 16px text line).
from draw import G, from_ascii

def satchel24():
    g = G(24)
    g.rect(7, 1, 16, 4)            # handle
    g.vline(7, 4, 4, '.') ; g.hline(8, 15, 4, '.')
    g.rect(1, 4, 22, 21)           # body
    g.hline(2, 21, 4, '#')
    # flap: dithered, with a pointed lower edge down to the buckle
    g.line(1, 9, 9, 13); g.line(22, 9, 14, 13)
    for y in range(5, 13):
        for x in range(2, 22):
            if g.get(x, y) == '.': g.px(x, y, 'd')
    # clear dither under the diagonals
    for y in range(9, 14):
        for x in range(2, 22):
            if g.get(x, y) == 'd' and ((x < 12 and y > 9 + (x - 1) // 2 ) or (x >= 12 and y > 9 + (22 - x) // 2)):
                g.px(x, y, '.')
    g.frect(9, 12, 14, 16, 'a'); g.frect(11, 13, 12, 15, '.')   # buckle
    g.hline(2, 21, 18, 'm')       # seam
    return g

def satchel16():
    return from_ascii("""
................
.....######.....
.....#....#.....
.##############.
.#dddddddddddd#.
.#dddddddddddd#.
.##dddddddddd##.
.#.##dddddd##.#.
.#...##aa##...#.
.#.....aa.....#.
.#............#.
.#............#.
.#mmmmmmmmmmmm#.
.#............#.
.##############.
................""")

def scribe24():
    g = G(24)
    g.rect(1, 3, 14, 22)                      # page
    for y, w in ((7, 9), (10, 10), (13, 8), (16, 6)): g.hline(3, 3 + w - 1, y, 'm')
    # quill: knock out a halo, then the vane
    vane = [(21, 1), (20, 2), (19, 3), (18, 4), (17, 5), (16, 6), (15, 7), (14, 8), (13, 9), (12, 10), (11, 11), (10, 12)]
    for (x, y) in vane:
        for a in range(-3, 4):
            for b in range(-3, 4):
                if abs(a) + abs(b) <= 3 and g.get(x + a, y + b) in '#m': g.px(x + a, y + b, '.')
    g.ascii("""
....................##
..................##a#
.................#aad#
................#aad#.
...............#aad#.
..............#aad#..
.............#aad#...
............#aad#....
...........#aad#.....
..........#aa##......
.........#a##........
........###..........
.......##............
.......#.............
......#..............
.....##..............""", 0, 0)
    g.hline(3, 5, 19, 'a'); g.px(6, 18, 'a')  # the stroke it just wrote
    return g

def scribe16():
    return from_ascii("""
.............##.
...........##a#.
..........#aa#..
.#######.#aa#...
.#.....##aa#....
.#.mmm#aa##.....
.#...#a##.#.....
.#.m.##...#.....
.#..##....#.....
.#..#.....#.....
.#.#......#.....
.#aa......#.....
.#........#.....
.#........#.....
.##########.....
................""")

def scry24():
    g = G(24)
    g.circle(11.5, 9.5, 8.5, '#', 'd')        # the ball
    # hills inside, pine solid
    g.ascii("""
.....pp.......
....pppp...pp.
...pppppp.pppp
..pppppppppppp""", 5, 11)
    for x in range(24):
        for y in range(24):
            if g.get(x, y) == 'p':
                # keep hills inside the ball
                if ((x - 11.5) ** 2 + (y - 9.5) ** 2) ** .5 > 8: g.px(x, y, '.')
    g.frect(6, 15, 17, 16, 'p'); g.circle(11.5, 9.5, 8.5, '#')
    g.ascii("""
..aa
.a..
.a..""", 13, 3)                                 # glint / crescent
    g.ascii("""
....############....
...#............#...
..################..
..#..............#..
..################..""", 2, 18)
    return g

def scry16():
    return from_ascii("""
................
.....######.....
...##dddddd##...
..#dddddd.aadd#.
..#ddddddda.dd#.
.#dddddddda.ddd#
.#dddpddddddddd#
.#ddpppddppdddd#
.#dppppppppppdd#
..#pppppppppppp#
..##pppppppppp##
....##########..
...#..........#.
..############..
..#..........#..
..############..""")

def ley24():
    g = G(24)
    nodes = [(4, 5), (19, 4), (12, 18), (20, 15)]
    for a, b in ((0, 1), (0, 2), (1, 2), (1, 3), (2, 3)):
        (x0, y0), (x1, y1) = nodes[a], nodes[b]
        g.line(x0, y0, x1, y1, 'm')
    for i, (x, y) in enumerate(nodes):
        r = 3 if i != 3 else 2
        g.frect(x - r, y - r, x + r, y + r, '.')
        g.rect(x - r, y - r, x + r, y + r, '#')
        g.frect(x - r + 2, y - r + 2, x + r - 2, y + r - 2, 'a')
    g.ascii("""
.a.
aaa
.a.""", 10, 6)                                  # a small star where the lines cross
    return g

def ley16():
    return from_ascii("""
................
.#####....#####.
.#...#mmmm#...#.
.#.a.#....#.a.#.
.#...#....#...#.
.#####m..m#####.
...m...mm.....m.
....m..mm....m..
.....m.m....m...
......mm...m....
.....#####m.....
.....#...#......
.....#.a.#......
.....#...#......
.....#####......
................""")

def memento24():
    g = G(24)
    g.rect(9, 0, 14, 4)            # bail / ring
    g.circle(11.5, 13, 9.5, '#')
    g.circle(11.5, 13, 7.5, 'm')
    g.circle(11.5, 13, 4.5, 'a', 'a')   # solid: it means live
    g.hline(10, 13, 4, '#')
    return g

def memento16():
    return from_ascii("""
......####......
......#..#......
.....######.....
...##......##...
..#..mmmmmm..#..
.#..m......m..#.
.#.m..aaaa..m.#.
.#.m.aaaaaa.m.#.
.#.m.aaaaaa.m.#.
.#.m..aaaa..m.#.
.#..m......m..#.
..#..mmmmmm..#..
...##......##...
.....######.....
................
................""")

def lens24():
    g = G(24)
    for (x, y, sx, sy) in ((1, 1, 1, 1), (22, 1, -1, 1), (1, 22, 1, -1), (22, 22, -1, -1)):
        g.hline(x, x + 4 * sx, y); g.vline(x, y, y + 4 * sy)
    g.circle(11.5, 11.5, 6.5, '#', 'd')
    g.circle(11.5, 11.5, 2.5, 'p', 'p')
    g.ascii("""
ww
w.""", 8, 8)
    return g

def lens16():
    return from_ascii("""
................
.###........###.
.#............#.
.#....####....#.
.....#dddd#.....
....#dddddd#....
....#ddppdd#....
....#dpppp.#....
....#dpppp.#....
....#ddpp.d#....
.....#dddd#.....
.#....####....#.
.#............#.
.###........###.
................
................""")

def orrery24():
    g = G(24)
    g.rect(0, 2, 23, 18)                       # monitor
    g.hline(9, 14, 19); g.rect(6, 21, 17, 22); g.vline(10, 19, 20); g.vline(13, 19, 20)
    g.ellipse(11.5, 10, 8.5, 4.5, 'm')         # orbit
    g.circle(11.5, 10, 1.5, 'g', 'g')          # sun
    g.circle(19, 7.5, 1.5, 'a', 'a')           # planet on the orbit
    for (x, y) in ((19, 7), (20, 7), (18, 8)): pass
    g.px(3, 12, 'w'); g.px(5, 14, 'm')
    return g

def orrery16():
    return from_ascii("""
................
################
#..............#
#....mmmmmmm...#
#..mm......aa..#
#.m....gg..aam.#
#.m...gggg...m.#
#..m...gg...m..#
#...mm....mm...#
#.....mmmm.....#
#..............#
################
......#..#......
....########....
....#......#....
....########....""")

def wisp24():
    g = G(24)
    g.rect(0, 3, 23, 21)
    g.hline(1, 22, 6, 'm')
    g.px(2, 4, 'm'); g.px(4, 4, 'm'); g.px(6, 4, 'm')
    pts = [(1, 17), (5, 15), (8, 16), (11, 11), (14, 14), (17, 9), (20, 12), (22, 12)]
    for (a, b) in zip(pts, pts[1:]): g.line(*a, *b)
    for x in range(1, 23):                   # dither under the line
        top = max(y for y in range(24) if g.get(x, y) == '#' and 7 <= y < 21) if any(g.get(x, y) == '#' for y in range(7, 21)) else 21
        for y in range(top + 1, 21): g.px(x, y, 'd')
    g.ascii("""
.a.
aaa
.a.""", 16, 7)                                  # the spark at the peak
    g.px(17, 6, 'a')
    return g

def wisp16():
    return from_ascii("""
................
################
#.m.m.m........#
#mmmmmmmmmmmmmm#
#...........a..#
#..........aaa.#
#...........#..#
#.......#..#d#.#
#......#d##ddd##
#.....#ddddddddd
##...#ddddddddd#
#d###dddddddddd#
#ddddddddddddddd
#ddddddddddddddd
################
................""")

def reliquary24():
    g = G(24)
    g.rect(2, 4, 21, 23)                          # board
    g.ascii("""
....######....
...#......#...
..#...aa...#..
.#...a..a...#.
.#....aa....#.
.############.""", 5, 0)                         # arched clip with a gem
    g.hline(7, 16, 4, '#')
    for y in range(6, 23):
        for x in range(3, 21):
            if g.get(x, y) == '.': g.px(x, y, 'd')
    for y, w in ((9, 12), (12, 14), (15, 10), (18, 12)):
        g.hline(5, 5 + w - 1, y, '.') ; g.hline(5, 5 + w - 1, y, '#')
        g.hline(5, 5 + w, y - 1, '.'); g.hline(5, 5 + w, y + 1, '.')
    return g

def reliquary16():
    return from_ascii("""
.....######.....
....#..aa..#....
...#..a..a..#...
.###...aa...###.
.#############d#
.#dddddddddddd#.
.#d.........dd#.
.#d.#######..d#.
.#d.........dd#.
.#d.#########d#.
.#d.........dd#.
.#d.######...d#.
.#d.........dd#.
.#dddddddddddd#.
.##############.
................""")

def crossroads24():
    g = G(24)
    g.vline(11, 0, 23); g.vline(12, 0, 23)          # the post
    g.ascii("""
..###############....
.#aaaaaaaaaaaaaaa#...
#aaaaaaaaaaaaaaaaa#..
.#aaaaaaaaaaaaaaa#...
..###############....""", 3, 3)                   # sign pointing right
    g.ascii("""
....###############..
...#aaaaaaaaaaaaaaa#.
..#aaaaaaaaaaaaaaaaa#
...#aaaaaaaaaaaaaaa#.
....###############..""", 0, 10)                  # sign pointing left
    for y in (4, 5, 6, 11, 12, 13):
        for x in (11, 12):
            g.px(x, y, 'a')
    g.hline(7, 16, 22, 'm'); g.hline(5, 18, 23, 'm')
    g.ascii("""
.g.
ggg
.g.""", 18, 17)
    return g

def crossroads16():
    return from_ascii("""
.......##.......
..##########....
.#aaaaaaaaaa#...
#aaaaaaaaaaaa#..
.#aaaaaaaaaa#...
..##########....
.......##.......
....##########..
...#aaaaaaaaaa#.
..#aaaaaaaaaaaa#
...#aaaaaaaaaa#.
....##########..
.......##.......
.......##.......
....mmmmmmmm....
................""")

# name -> (role, accent token, 24 builder, 16 builder, what it is)
APPS = [
    ('satchel', 'file manager', 'gold', satchel24, satchel16, 'a satchel: where your files are carried'),
    ('scribe', 'text editor', 'iris', scribe24, scribe16, 'a quill on a page'),
    ('scry', 'image and media viewer', 'foam', scry24, scry16, 'a scrying ball showing a landscape'),
    ('ley', 'network and Bluetooth', 'foam', ley24, ley16, 'ley lines: nodes joined, a star where they cross'),
    ('memento', 'screen recorder', 'love', memento24, memento16, 'a locket whose stone is the record dot'),
    ('lens', 'capture and cast', 'rose', lens24, lens16, 'a lens in the capture corners'),
    ('orrery', 'displays', 'iris', orrery24, orrery16, 'an orrery on a monitor'),
    ('wisp', 'process monitor', 'gold', wisp24, wisp16, 'a load graph with a spark at its peak'),
    ('reliquary', 'clipboard history', 'rose', reliquary24, reliquary16, 'a clipboard with a reliquary arch and a gem'),
    ('crossroads', 'portal service', 'pine', crossroads24, crossroads16, 'a signpost at the crossroads'),
]
