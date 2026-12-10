"""The CakeOS logo (assets/logo/, The Cake tarot card) as pixels, and everything
built from it outside the hecate shell: the hicolor icons that os-release's
LOGO names, fastfetch's logo, the Plymouth theme and the card for the boot
menus.

The SVGs are whole-pixel rects (`M x y h w v 1 h -w z` runs), so they are read
back as pixels here rather than rasterized: every size is a whole multiple of
the 1x drawing, and nothing is ever smoothed.

    python3 logo.py OUT ASSETS_DIR PALETTE.json
"""

import json
import os
import re
import sys

from PIL import Image

RUN = re.compile(r"M(\d+) (\d+)h(\d+)v(\d+)")


def _hex(code):
    code = code.lstrip("#")
    return tuple(int(code[i : i + 2], 16) for i in (0, 2, 4)) + (255,)


def load(path):
    """An SVG from assets/logo/ as a 1x RGBA image, in its dark colours (the
    default of `cakeos.svg`; the light ones only apply under
    prefers-color-scheme: light)."""
    src = open(path).read()
    w, h = (int(v) for v in re.search(r'viewBox="0 0 (\d+) (\d+)"', src).groups())
    style = re.search(r"<style>(.*?)(@media|</style>)", src, re.S)
    classes = dict(re.findall(r"\.([\w-]+)\{fill:(#[0-9a-fA-F]{6})\}", style.group(1))) if style else {}
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    for tag in re.finditer(r"<(rect|path)\b([^>]*)/?>", src):
        attrs = dict(re.findall(r'([\w-]+)="([^"]*)"', tag.group(2)))
        fill = attrs.get("fill") or classes.get(attrs.get("class", ""))
        if not fill:
            continue
        colour = _hex(fill)
        if tag.group(1) == "rect":
            x, y = int(attrs.get("x", 0)), int(attrs.get("y", 0))
            img.paste(colour, (x, y, x + int(attrs["width"]), y + int(attrs["height"])))
            continue
        for x, y, rw, rh in RUN.findall(attrs["d"]):
            x, y, rw, rh = int(x), int(y), int(rw), int(rh)
            img.paste(colour, (x, y, x + rw, y + rh))
    return img


def scale(img, n):
    return img.resize((img.width * n, img.height * n), Image.NEAREST)


def ansi(img):
    """Truecolor half blocks, two pixel rows per text row, transparent where
    the picture is (so the terminal's own background shows through)."""
    px = img.load()
    lines = []
    for y in range(0, img.height, 2):
        line = ""
        for x in range(img.width):
            top = px[x, y]
            bot = px[x, y + 1] if y + 1 < img.height else (0, 0, 0, 0)
            t, b = top[3] > 127, bot[3] > 127
            if t and b:
                line += f"\x1b[38;2;{top[0]};{top[1]};{top[2]}m\x1b[48;2;{bot[0]};{bot[1]};{bot[2]}m▀"
            elif t:
                line += f"\x1b[49m\x1b[38;2;{top[0]};{top[1]};{top[2]}m▀"
            elif b:
                line += f"\x1b[49m\x1b[38;2;{bot[0]};{bot[1]};{bot[2]}m▄"
            else:
                line += "\x1b[49m "
        lines.append(line + "\x1b[0m")
    return "\n".join(lines) + "\n"


def _plymouth(out, card, c):
    """A two-step theme: the card at 4x a little above the middle, three pixel
    dots under it that light up in turn, and two-step's own password prompt
    (box, bullets) drawn in haiiro."""
    os.makedirs(out, exist_ok=True)
    scale(card, 4).save(os.path.join(out, "watermark.png"))

    dim, lit = _hex(c["highlight_med"]), _hex(c["foam"])
    dot, gap = 8, 8
    frames = 3
    for i in range(frames * 4):
        img = Image.new("RGBA", (3 * dot + 2 * gap, dot), (0, 0, 0, 0))
        for d in range(3):
            on = d == (i // 4) % frames
            img.paste(lit if on else dim, (d * (dot + gap), 0, d * (dot + gap) + dot, dot))
        img.save(os.path.join(out, f"throbber-{i + 1:04d}.png"))
        img.save(os.path.join(out, f"animation-{i + 1:04d}.png"))

    # the password prompt: a haiiro text field (pine frame, surface fill)
    box = Image.new("RGBA", (320, 40), _hex(c["pine"]))
    box.paste(_hex(c["surface"]), (2, 2, 318, 38))
    box.save(os.path.join(out, "box.png"))
    entry = Image.new("RGBA", (300, 24), _hex(c["surface"]))
    entry.save(os.path.join(out, "entry.png"))
    Image.new("RGBA", (8, 8), _hex(c["text"])).save(os.path.join(out, "bullet.png"))
    lock = Image.new("RGBA", (16, 24), (0, 0, 0, 0))
    lock.paste(_hex(c["gold"]), (4, 0, 12, 2))
    lock.paste(_hex(c["gold"]), (2, 2, 4, 10))
    lock.paste(_hex(c["gold"]), (12, 2, 14, 10))
    lock.paste(_hex(c["gold"]), (0, 10, 16, 24))
    lock.save(os.path.join(out, "lock.png"))
    Image.new("RGBA", (1, 1), (0, 0, 0, 0)).save(os.path.join(out, "capslock.png"))
    Image.new("RGBA", (1, 1), (0, 0, 0, 0)).save(os.path.join(out, "keyboard.png"))
    Image.new("RGBA", (1, 1), (0, 0, 0, 0)).save(os.path.join(out, "keymap-render.png"))

    base = c["base"].lstrip("#")
    open(os.path.join(out, "cakeos.plymouth"), "w").write(f"""\
[Plymouth Theme]
Name=CakeOS
Description=The Cake on the haiiro night sky
ModuleName=two-step

[two-step]
ImageDir=@out@
DialogHorizontalAlignment=.5
DialogVerticalAlignment=.72
TitleHorizontalAlignment=.5
TitleVerticalAlignment=.30
HorizontalAlignment=.5
VerticalAlignment=.60
WatermarkHorizontalAlignment=.5
WatermarkVerticalAlignment=.44
Transition=none
TransitionDuration=0.0
BackgroundStartColor=0x{base}
BackgroundEndColor=0x{base}
ProgressBarBackgroundColor=0x{base}
ProgressBarForegroundColor=0x{base}
MessageBelowAnimation=true

[boot-up]
UseEndAnimation=false
UseFirmwareBackground=false

[shutdown]
UseEndAnimation=false
UseFirmwareBackground=false

[reboot]
UseEndAnimation=false
UseFirmwareBackground=false

[updates]
SuppressMessages=true
ProgressBarShowPercentComplete=true
UseProgressBar=false
Title=Installing updates...
SubTitle=Do not turn off your computer

[system-upgrade]
SuppressMessages=true
UseProgressBar=false
Title=Upgrading system...
SubTitle=Do not turn off your computer

[firmware-upgrade]
SuppressMessages=true
UseProgressBar=false
Title=Upgrading firmware...
SubTitle=Do not turn off your computer
""")


def main():
    out, assets, palette = sys.argv[1:4]
    c = json.load(open(palette))
    card = load(os.path.join(assets, "cakeos.svg"))
    icon = load(os.path.join(assets, "cakeos-icon-dark.svg"))
    icon16 = load(os.path.join(assets, "cakeos-icon-16-dark.svg"))
    lockup = load(os.path.join(assets, "cakeos-lockup-dark.svg"))

    share = os.path.join(out, "share")
    hicolor = os.path.join(share, "icons", "hicolor")
    # whole multiples of the 16px drawing below 32, of the 32px one from 32 up
    sizes = {16: (icon16, 1), 32: (icon, 1), 48: (icon16, 3), 64: (icon, 2),
             96: (icon, 3), 128: (icon, 4), 256: (icon, 8), 512: (icon, 16)}
    for size, (src, n) in sizes.items():
        d = os.path.join(hicolor, f"{size}x{size}", "apps")
        os.makedirs(d, exist_ok=True)
        scale(src, n).save(os.path.join(d, "cakeos.png"))
    pix = os.path.join(share, "pixmaps")
    os.makedirs(pix, exist_ok=True)
    scale(icon, 8).save(os.path.join(pix, "cakeos.png"))

    logo = os.path.join(share, "cakeos", "logo")
    os.makedirs(logo, exist_ok=True)
    card.save(os.path.join(logo, "card.png"))
    lockup.save(os.path.join(logo, "lockup.png"))
    # GDM's login-screen logo is drawn at its own size, never scaled up
    scale(lockup, 2).save(os.path.join(logo, "lockup@2x.png"))
    open(os.path.join(logo, "fastfetch.txt"), "w").write(ansi(card))

    _plymouth(os.path.join(share, "plymouth", "themes", "cakeos"), card, c)


if __name__ == "__main__":
    main()
