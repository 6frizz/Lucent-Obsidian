"""Device-battery glyphs cut from the user's render (design/device-icons.webp): the mouse, keyboard, headset and
gamepad in the middle of each ring, turned into white alpha masks (the dock tints them with the theme's text colour).

Run: python -P scripts/gen_device_icons.py
"""
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "design" / "device-icons.webp"
OUT = ROOT / "crates" / "lucent-app" / "assets" / "devices"
# name, centre, half box, glyph lighter than its tile?
GLYPHS = [
    ("mouse", (293, 290), 88, True),
    ("keyboard", (730, 290), 92, True),
    ("audio", (293, 735), 92, True),
    ("controller", (730, 735), 92, False),
]
SIZE = 128


def smooth(v, lo, hi):
    t = min(1.0, max(0.0, (v - lo) / (hi - lo)))
    return t * t * (3 - 2 * t)


def main():
    im = Image.open(SRC).convert("L")
    OUT.mkdir(parents=True, exist_ok=True)
    for name, (cx, cy), h, light in GLYPHS:
        crop = im.crop((cx - h, cy - h, cx + h, cy + h))
        # The tile behind the glyph: the median of the crop's border.
        w = crop.width
        edge = sorted([crop.getpixel((x, 0)) for x in range(w)] + [crop.getpixel((x, w - 1)) for x in range(w)])
        bg = edge[len(edge) // 2] / 255
        if light:
            lo, hi = bg + 0.18, bg + 0.45
            alpha = crop.point(lambda v: round(255 * smooth(v / 255, lo, min(hi, 0.97))))
        else:
            lo, hi = bg - 0.18, bg - 0.55
            alpha = crop.point(lambda v: round(255 * smooth(bg - v / 255, bg - lo, bg - hi)))
        # Only the glyph: the disc's bright rim sits in the corners of the box.
        disc = Image.new("L", alpha.size, 0)
        from PIL import ImageDraw
        r = h * 0.9
        ImageDraw.Draw(disc).ellipse((h - r, h - r, h + r, h + r), fill=255)
        alpha = Image.composite(alpha, disc, disc)
        box = alpha.getbbox()
        alpha = alpha.crop(box)
        side = max(alpha.size)
        square = Image.new("L", (side, side), 0)
        square.paste(alpha, ((side - alpha.width) // 2, (side - alpha.height) // 2))
        mask = square.resize((SIZE, SIZE), Image.LANCZOS)
        out = Image.new("RGBA", (SIZE, SIZE), (255, 255, 255, 0))
        out.putalpha(mask)
        out.save(OUT / f"{name}.png")
        print(name, "bg", round(bg, 2), "box", box)


if __name__ == "__main__":
    main()
