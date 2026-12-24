"""Small synthetic images plus Pillow's output for each operation, used by parity.rs.

Run with Pillow and numpy available; files are written next to this script.
"""
import random
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

HERE = Path(__file__).parent
SIZE = (48, 32)


def save(image, name):
    image.save(HERE / f"{name}.png", optimize=True)


def photo():
    """Gradients, hard-edged shapes and noise."""
    rng = random.Random(1)
    image = Image.new("RGB", SIZE)
    image.putdata([(x * 5, y * 8, (x + y) * 3) for y in range(SIZE[1]) for x in range(SIZE[0])])
    draw = ImageDraw.Draw(image)
    draw.rectangle((6, 5, 17, 20), fill=(250, 240, 10))
    draw.ellipse((24, 8, 44, 30), fill=(15, 30, 200))
    for _ in range(200):
        xy = rng.randrange(SIZE[0]), rng.randrange(SIZE[1])
        image.putpixel(xy, tuple(rng.randrange(256) for _ in range(3)))
    return image


def shapes():
    """A soft-edged grey mask, with pixels touching the borders."""
    mask = Image.new("L", SIZE, 0)
    draw = ImageDraw.Draw(mask)
    draw.ellipse((10, 4, 30, 28), fill=255)
    draw.rectangle((0, 0, 3, 3), fill=180)
    draw.rectangle((40, 20, 47, 31), fill=90)
    draw.point((35, 6), fill=255)
    draw.point((20, 15), fill=0)
    return mask.filter(ImageFilter.BoxBlur(1))


CURVES = {
    "haze": ([0, 40, 128, 220, 255], [0, 26, 122, 205, 246]),
    "glare": ([0, 60, 130, 190, 255], [0, 50, 92, 126, 168]),
    "natural": ([0, 64, 128, 200, 255], [6, 66, 118, 170, 220]),
    "calm": ([0, 128, 255], [28, 124, 222]),
}

POLYGONS = [
    [(2, 2), (14, 2), (14, 12), (2, 12)],
    [(20, 3), (45, 9), (30, 14), (44, 29), (18, 25)],
    [(0, 31), (9, 17), (16, 31)],
    [(48, 0), (48, 7), (37, 0)],
]

image, mask = photo(), shapes()
save(image, "input")
save(mask, "mask")
for name, (xs, ys) in CURVES.items():
    table = [round(v) for v in np.interp(range(256), xs, ys)]
    save(image.point(table * 3), f"curve_{name}")
save(image.point([round(255 * (v / 255) ** 0.9) for v in range(256)] * 3), "gamma")
save(image.point([round(v * 0.86) for v in range(256)] * 3), "dim")
for radius in (1.2, 2, 4.7, 14, 42):
    save(image.filter(ImageFilter.GaussianBlur(radius)), f"gaussian_{radius}")
save(mask.filter(ImageFilter.GaussianBlur(2.5)), "gaussian_mask")
for radius, percent, threshold in ((1.2, 70, 2), (2, 90, 2)):
    save(image.filter(ImageFilter.UnsharpMask(radius, percent, threshold)), f"unsharp_{radius}")
for size in (5, 9):
    save(mask.filter(ImageFilter.MaxFilter(size)), f"max_{size}")
save(mask.filter(ImageFilter.MinFilter(7)), "min_7")
save(Image.composite(image, image.filter(ImageFilter.GaussianBlur(4)), mask), "composite")
layer = Image.new("L", SIZE, 0)
for points in POLYGONS:
    ImageDraw.Draw(layer).polygon(points, fill=255)
save(layer, "polygons")
