"""CPU / GPU / RAM / network tile icons cut from the user's render (design/metric-icons.jpg: white icons on black)
into white alpha masks the dock tints with each tile's colour.

Run: python -P scripts/gen_metric_icons.py
"""
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "design" / "metric-icons.jpg"
OUT = ROOT / "crates" / "lucent-app" / "assets" / "metrics"
# name -> box around the icon (labels left out)
BOXES = {
    "cpu": (600, 140, 920, 440),
    "gpu": (1090, 140, 1390, 440),
    "ram": (600, 710, 920, 880),
    "network": (1090, 650, 1395, 945),
}
SIZE = 128


def main():
    im = Image.open(SRC).convert("L")
    OUT.mkdir(parents=True, exist_ok=True)
    for name, box in BOXES.items():
        # White on black: brightness is coverage (JPEG noise under 24 dropped).
        alpha = im.crop(box).point(lambda v: 0 if v < 24 else min(255, round((v - 24) * 255 / 200)))
        alpha = alpha.crop(alpha.getbbox())
        side = max(alpha.size)
        square = Image.new("L", (side, side), 0)
        square.paste(alpha, ((side - alpha.width) // 2, (side - alpha.height) // 2))
        out = Image.new("RGBA", (SIZE, SIZE), (255, 255, 255, 0))
        out.putalpha(square.resize((SIZE, SIZE), Image.LANCZOS))
        out.save(OUT / f"{name}.png")
        print(name, alpha.size)


if __name__ == "__main__":
    main()
