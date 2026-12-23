"""Рисует значок программы: линза с искрой на графитовой плитке.

Пишет crates/app/assets/icon.png (256 точек, для окна и README) и icon.ico (для файла программы).
Нужен Pillow.
"""
import math
import os

from PIL import Image, ImageChops, ImageDraw, ImageFilter

S = 1024  # рисуем крупно и уменьшаем: края выходят гладкими
ROOT = os.path.join(os.path.dirname(__file__), "..", "crates", "app", "assets")


def star(cx, cy, long, short, turn=0.0):
    """Четырёхлучевая искра: длинные лучи по осям, впадины между ними."""
    pts = []
    for i in range(8):
        r = long if i % 2 == 0 else short
        a = turn + math.pi / 4 * i - math.pi / 2
        pts.append((cx + r * math.cos(a), cy + r * math.sin(a)))
    return pts


def main():
    # Плитка: тёмный графит, чуть светлее сверху.
    tile = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    grad = Image.new("RGBA", (S, S))
    px = ImageDraw.Draw(grad)
    for y in range(S):
        t = y / S
        c = tuple(round(a + (b - a) * t) for a, b in zip((0x1e, 0x1e, 0x22), (0x0b, 0x0b, 0x0c)))
        px.line([(0, y), (S, y)], fill=c + (255,))
    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).rounded_rectangle([40, 40, S - 40, S - 40], radius=220, fill=255)
    tile.paste(grad, (0, 0), mask)
    edge = ImageDraw.Draw(tile)
    edge.rounded_rectangle([40, 40, S - 40, S - 40], radius=220, outline=(0x3a, 0x3a, 0x40, 255), width=10)

    cx = cy = S / 2
    ink = (0xf3, 0xf3, 0xf1, 255)
    warm = (0xf0, 0xd9, 0x8c, 255)

    # Мягкое свечение искры под линзой.
    glow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    ImageDraw.Draw(glow).ellipse([cx - 210, cy - 210, cx + 210, cy + 210], fill=(0xf0, 0xd9, 0x8c, 70))
    glow = glow.filter(ImageFilter.GaussianBlur(90))
    glow.putalpha(ImageChops.multiply(glow.getchannel("A"), mask))
    tile = Image.alpha_composite(tile, glow)

    d = ImageDraw.Draw(tile)
    # Оправа линзы.
    r = 300
    d.ellipse([cx - r, cy - r, cx + r, cy + r], outline=ink, width=54)
    # Искра внутри.
    d.polygon(star(cx, cy, 190, 46), fill=warm)

    os.makedirs(ROOT, exist_ok=True)
    big = tile.resize((256, 256), Image.LANCZOS)
    big.save(os.path.join(ROOT, "icon.png"))
    sizes = [16, 24, 32, 48, 64, 128, 256]
    big.save(os.path.join(ROOT, "icon.ico"), sizes=[(s, s) for s in sizes])
    print("icon written to", os.path.normpath(ROOT))


if __name__ == "__main__":
    main()
