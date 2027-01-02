"""Builds the Linux console font: Cantrip 8x16 as a PSF2 with a Unicode table.

The 256 glyphs of code page 437, then the rest of Latin-1, Latin Extended-A (so ő, ű and the rest of
Hungarian and Central Europe), Ș and Ț, then a few more the installer's TUI
draws (rounded box corners, bullets, quotes, a check mark). Each comes from
Cantrip where it has it and from GNU Unifont where not (Greek, the card suits,
maths signs). Glyphs Unifont only has 16 pixels wide are skipped; their
codepoints are mapped onto the nearest narrow glyph instead (a check mark onto
the square-root sign). The kernel takes up to 512, so some mixed light and heavy box joints are left
out.

The second file is the first 256 glyphs as a PSF1, in code page 437 order, for
syslinux's `FONT`.

    python3 console-font.py OUT.psf OUT-CP437.psf CANTRIP.ttf UNIFONT.otf
"""

import struct
import sys
import unicodedata

from fontTools.ttLib import TTFont
from PIL import Image, ImageDraw, ImageFont
from pixel import Cantrip

out, cp437_out, cantrip_path, unifont_path = sys.argv[1:5]

LOW = "\0☺☻♥♦♣♠•◘○◙♂♀♪♫☼►◄↕‼¶§▬↨↑↓→←∟↔▲▼"
cp437 = list(LOW) + [chr(i) for i in range(0x20, 0x7F)] + ["⌂"]
cp437 += list(bytes(range(0x80, 0x100)).decode("cp437"))
assert len(cp437) == 256

# Latin-1 too: code page 437 has only some of its letters (no Á, Í, Ó or Ú).
latin_1 = [chr(i) for i in range(0xA0, 0x100) if i != 0xAD]
latin_ext_a = [chr(i) for i in range(0x100, 0x180)]
# The quotes and dashes of Hungarian, Polish and their neighbours, and of German
# and French (« » are in Latin-1).
marks = list("„‚“”‘’‹›–—…")
# Box drawing last, and of it the mixed light and heavy joints at the very end:
# they are what the limit of 512 leaves out.
box = sorted(
    (chr(i) for i in range(0x2500, 0x2580)),
    key=lambda c: {"LIGHT", "HEAVY"} <= set(unicodedata.name(c).split()),
)
extras = list("ȘșȚț╭╮╯╰┏┓┗┛━┃‰€№™●◦▪▫✗") + box
# Narrow stand-ins for codepoints no glyph is drawn for.
aliases = {"✓": "√", "✔": "√", "❯": "›", "❮": "‹", "—": "—", "‐": "-", "−": "-"}

cantrip = Cantrip(cantrip_path)
uni = ImageFont.truetype(unifont_path, 16)
uni_cmap = set(TTFont(unifont_path, lazy=True).getBestCmap())


def bitmap(ch):
    """The glyph as 16 rows of 8 bits, or None if there is none 8 pixels wide."""
    if cantrip.has(ch):
        img = cantrip.mask(ch)
    elif ord(ch) in uni_cmap and uni.getlength(ch) <= 8:
        img = Image.new("1", (8, 16), 0)
        d = ImageDraw.Draw(img)
        d.fontmode = "1"
        d.text((0, 0), ch, font=uni, fill=1, anchor="la")
    else:
        return None
    return bytes(
        sum(1 << (7 - x) for x in range(8) if img.getpixel((x, y))) for y in range(16)
    )


glyphs, table, seen = [], [], {}


def add(ch, bits):
    seen[ch] = len(glyphs)
    glyphs.append(bits)
    table.append([ch])


for ch in cp437:
    if ch == "\0":
        add(ch, bytes(16))  # glyph 0 is blank, not .notdef
    else:
        bits = bitmap(ch)
        assert bits is not None, f"no narrow glyph for U+{ord(ch):04X}"
        add(ch, bits)
for ch in latin_1 + latin_ext_a + marks + extras:
    if len(glyphs) >= 512 or ch in seen:
        continue
    bits = bitmap(ch)
    if bits is not None and any(bits):
        add(ch, bits)
for ch, target in aliases.items():
    if ch not in seen and target in seen:
        table[seen[target]].append(ch)

body = b"".join(glyphs)
unicode_table = b"".join(
    b"".join(c.encode("utf-8") for c in chars) + b"\xff" for chars in table
)
header = struct.pack("<4s7I", b"\x72\xb5\x4a\x86", 0, 32, 1, len(glyphs), 16, 16, 8)
with open(out, "wb") as f:
    f.write(header + body + unicode_table)
# PSF1: magic, mode (0: 256 glyphs, no table), height.
with open(cp437_out, "wb") as f:
    f.write(struct.pack("<2s2B", b"\x36\x04", 0, 16) + b"".join(glyphs[:256]))
missed = [c for c in latin_1 + latin_ext_a + marks if c not in seen]
assert not missed, f"letters or marks without a glyph: {missed}"
print(f"{len(glyphs)} glyphs", file=sys.stderr)
