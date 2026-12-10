"""The « no cover » note of the media tiles, cut from the user's glass render (design/music-note.webp) into a white
alpha mask: its reflections stay bright, its clear body keeps a light veil so the shape reads at 20 px.

Run: python -P scripts/gen_music_icon.py
"""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
SIZE = 128
BODY = 0.26

im = Image.open(ROOT / "design" / "music-note.webp").convert("L")
# The outline: whatever a flood from the corner over the dark backdrop cannot reach.
walls = im.point(lambda v: 255 if v > 84 else 0)
ImageDraw.floodfill(walls, (0, 0), 128)
inside = np.asarray(walls) != 128
light = np.clip((np.asarray(im, dtype=np.float32) - 50) / 150, 0, 1)
alpha = Image.fromarray(np.uint8(np.where(inside, BODY + (1 - BODY) * light, 0) * 255))
alpha = alpha.crop(alpha.getbbox())
side = max(alpha.size)
square = Image.new("L", (side, side), 0)
square.paste(alpha, ((side - alpha.width) // 2, (side - alpha.height) // 2))
out = Image.new("RGBA", (SIZE, SIZE), (255, 255, 255, 0))
out.putalpha(square.resize((SIZE, SIZE), Image.LANCZOS))
out.save(ROOT / "crates" / "lucent-app" / "assets" / "metrics" / "music.png")
print(alpha.size)
