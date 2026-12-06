"""Every icon file of the app, from the few shapes below (our own drawing, no font): python editor/scripts/make-icon.py

The letter is one polygon (LETTER) and one dot (DOT) on a 16 x 16 grid. To change the letter, change these two and run again.
Small sizes are drawn on whole pixels: no border, a square dot. `--check` draws again and compares with the files (nothing is written).
"""
import io
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

# ---- the letter: corners on the 16 x 16 grid, and the center of its dot (None = no dot)
LETTER = [(3, 6), (5, 6), (5, 11), (11, 11), (11, 6), (13, 6), (13, 13), (3, 13)]
DOT = (8, 5)
# ---- colors
PAPER, EDGE, INK, RED = "#f4ead7", "#cdb98f", "#1d2a3a", "#d8442f"

ROOT = Path(__file__).resolve().parents[2]
TAURI, PLAY = ROOT / "editor/src-tauri/icons", ROOT / "playground"


def draw(n):
    s = max(4, 2048 // n)
    k = n * s / 16  # one grid unit
    im = Image.new("RGBA", (n * s, n * s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    small = n <= 24
    m = 0 if small else max(1, round(n / 32)) * s  # the margin, in whole pixels
    edge = 0 if small else max(1, round(n * 6 / 256)) * s
    d.rounded_rectangle((m, m, n * s - m - 1, n * s - m - 1), radius=2.5 * k, fill=EDGE if edge else PAPER)
    if edge:
        d.rounded_rectangle((m + edge, m + edge, n * s - m - edge - 1, n * s - m - edge - 1), radius=2.5 * k - edge, fill=PAPER)

    def snap(v):  # to a whole pixel of the result
        return round(v * n / 16) * s

    # rectangles between whole pixels (ImageDraw includes the last pixel, so the polygon is filled by a mask of half-open spans)
    mask = Image.new("L", im.size, 0)
    ImageDraw.Draw(mask).polygon([(snap(x), snap(y)) for x, y in LETTER], fill=255)
    im.paste(INK, mask=mask)
    if DOT:
        x, y = DOT
        if small:
            r = max(1, round(n / 16)) * s
            cx, cy = snap(x), snap(y)
            d.rectangle((cx - r, cy - r, cx + r - 1, cy + r - 1), fill=RED)
        else:
            cx, cy, r = x * k, y * k, 1.63 * k
            d.polygon([(cx, cy - r), (cx + r, cy), (cx, cy + r), (cx - r, cy)], fill=RED)
    return im.resize((n, n), Image.BOX)


def mark(w, h, size, bg=None, snap=False, ink=INK):
    """The letter and its dot alone (no plate), `size` px per 16 grid units, centered on a w x h canvas: MSIX tiles, splash, unplated icons.
    bg: the tile color (full bleed: Windows rounds the tile itself), or None = transparent.
    snap: whole pixels per grid unit and a whole-pixel offset, so the small unplated icons stay sharp (size must be a multiple of 16)."""
    s = max(2, 4096 // max(w, h))
    im = Image.new("RGBA", (w * s, h * s), bg or (0, 0, 0, 0))
    k = size * s / 16
    # the drawing spans x 3..13 and y (dot top) ~3.4..13 on the grid: its middle (8, 8.2) goes to the canvas middle
    ox, oy = w * s / 2 - 8 * k, h * s / 2 - 8.2 * k
    if snap:
        ox, oy = round(ox / s) * s, round(oy / s) * s
    ImageDraw.Draw(im).polygon([(ox + x * k, oy + y * k) for x, y in LETTER], fill=ink)
    if DOT:
        cx, cy, r = ox + DOT[0] * k, oy + DOT[1] * k, 1.63 * k
        ImageDraw.Draw(im).polygon([(cx, cy - r), (cx + r, cy), (cx, cy + r), (cx - r, cy)], fill=RED)
    return im.resize((w, h), Image.BOX)


def save(im):
    b = io.BytesIO()
    im.save(b, "PNG", optimize=True)
    return b.getvalue()


def png(n):
    return save(draw(n))


def store_assets():
    """MSIX images (editor/store-msix.ps1 packs this folder with resources.pri). Names are MRT qualifiers: scale-100/200/400 and targetsize."""
    out = ROOT / "editor/store-assets"
    scales = (100, 200, 400)
    for sc in scales:  # the plated icon itself: app list, store
        yield out / f"Square44x44Logo.scale-{sc}.png", png(44 * sc // 100)
        yield out / f"StoreLogo.scale-{sc}.png", png(50 * sc // 100)
    for n in (16, 24, 32, 48, 256):  # taskbar, Start, file icons
        yield out / f"Square44x44Logo.targetsize-{n}.png", png(n)
        # unplated: the letter and its dot alone on transparent (no paper plate, no border), as large as fits, on whole pixels.
        # Windows shows «unplated» on a dark taskbar (so a paper-colored letter) and «lightunplated» on a light one (the ink letter)
        k = max(1, int(n * 1.25 / 16 + 0.5))  # pixels per grid unit: the letter is 10 units wide, so about 80% of the icon
        yield out / f"Square44x44Logo.targetsize-{n}_altform-unplated.png", save(mark(n, n, 16 * k, snap=True, ink=PAPER))
        yield out / f"Square44x44Logo.targetsize-{n}_altform-lightunplated.png", save(mark(n, n, 16 * k, snap=True))
    tiles = {"Square71x71Logo": (71, 71), "Square150x150Logo": (150, 150), "Wide310x150Logo": (310, 150), "Square310x310Logo": (310, 310)}
    for name, (w, h) in tiles.items():
        for sc in scales:
            W, H = w * sc // 100, h * sc // 100
            yield out / f"{name}.scale-{sc}.png", save(mark(W, H, round(min(W, H) * 0.62), PAPER))
    for sc in scales:  # the splash: transparent, its background color (PAPER) is in the manifest
        W, H = 620 * sc // 100, 300 * sc // 100
        yield out / f"SplashScreen.scale-{sc}.png", save(mark(W, H, round(H * 0.6)))


def ico(sizes):
    b = io.BytesIO()
    ims = [draw(n) for n in sizes]
    ims[-1].save(b, "ICO", sizes=[(n, n) for n in sizes], append_images=ims[:-1])
    return b.getvalue()


def icns():
    b = io.BytesIO()
    draw(1024).save(b, "ICNS", append_images=[draw(n) for n in (16, 32, 64, 128, 256, 512)])
    return b.getvalue()


def files():
    for name, n in {"32x32": 32, "64x64": 64, "128x128": 128, "128x128@2x": 256, "icon": 512, "StoreLogo": 50}.items():
        yield TAURI / f"{name}.png", png(n)
    for n in (30, 44, 71, 89, 107, 142, 150, 284, 310):
        yield TAURI / f"Square{n}x{n}Logo.png", png(n)
    yield TAURI / "icon.ico", ico([16, 24, 32, 48, 64, 128, 256])
    yield TAURI / "icon.icns", icns()
    yield PLAY / "icon.ico", ico([16, 32, 48, 64, 128, 256])
    yield PLAY / "icon.png", png(256)  # editor/scripts/build.mjs copies it to dist/icon.png
    yield from store_assets()


bad = 0
for path, data in files():
    if "--check" in sys.argv:
        a, b = Image.open(path).convert("RGBA"), Image.open(io.BytesIO(data)).convert("RGBA")
        same = a.size == b.size and not ImageChops.difference(a, b).getbbox()
        bad += not same
        print("ok " if same else "DIFFERENT ", path.relative_to(ROOT))
    else:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
print(f"{bad} different" if "--check" in sys.argv else "written")
sys.exit(bool(bad))
