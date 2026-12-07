"""Regenera icon.rgba y voicenest.ico. Misma geometría que `nest` en src/ui/style.rs.
Uso: python assets/make_icon.py   (requiere Pillow)"""
import math, pathlib
from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).parent
FLOOR, STRAW, DEEP, EGG, SHELL = (16, 23, 21), (228, 180, 94), (168, 118, 52), (128, 214, 205), (244, 238, 222)

def render(size, scale=8):
    n = size * scale
    img = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle((0, 0, n - 1, n - 1), radius=n * 0.23, fill=FLOOR)
    m, s = n * 0.12, n * 0.76
    at = lambda x, y: (m + x * s, m + y * s + n * 0.02)
    line = lambda a, b, w, c: (d.line((at(*a), at(*b)), fill=c, width=round(w * s)),
        [d.ellipse((p[0] - w * s / 2, p[1] - w * s / 2, p[0] + w * s / 2, p[1] + w * s / 2), fill=c) for p in (at(*a), at(*b))])
    for x, ry, c in ((0.32, 0.13, EGG), (0.5, 0.2, SHELL), (0.68, 0.155, EGG)):
        cx, cy = at(x, 0.54 - ry * 0.8)
        d.ellipse((cx - 0.088 * s, cy - ry * s, cx + 0.088 * s, cy + ry * s), fill=c)
    bowl = lambda k: [at(0.5 + 0.4 * k * math.cos(math.pi * i / 48), 0.54 + 0.33 * k * math.sin(math.pi * i / 48)) for i in range(49)]
    d.polygon(bowl(1.0), fill=STRAW)
    for k in (0.7, 0.4):
        d.line(bowl(k), fill=DEEP, width=round(0.035 * s), joint="curve")
    line((0.07, 0.54), (0.93, 0.54), 0.075, STRAW)
    line((0.13, 0.53), (0.03, 0.41), 0.06, STRAW)
    line((0.87, 0.53), (0.97, 0.41), 0.06, STRAW)
    return img.resize((size, size), Image.LANCZOS)

(HERE / "icon.rgba").write_bytes(render(64).tobytes())
render(256).save(HERE / "voicenest.ico", sizes=[(s, s) for s in (16, 24, 32, 48, 64, 128, 256)])
