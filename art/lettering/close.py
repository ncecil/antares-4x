"""Bake the reviewed CLOSE optical sizes. Requires Pillow, NumPy and SciPy."""

from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import distance_transform_edt as distance

OUT = Path(__file__).resolve().parents[2] / "crates/antares-app/assets/keys"

# Cutter centerlines, in the face plane. The illuminated core is slimmer and
# has round terminals inside the broad, blackened cut.
LETTERS = [
    [[(12, 2), (4, 2), (1, 5), (1, 13), (4, 16), (12, 16)]],
    [[(1, 2), (1, 16), (12, 16)]],
    [[(4, 2), (10, 2), (13, 5), (13, 13), (10, 16), (4, 16), (1, 13), (1, 5), (4, 2)]],
    [
        [
            (13, 2),
            (4, 2),
            (1, 5),
            (1, 7),
            (3, 9),
            (11, 9),
            (13, 11),
            (13, 13),
            (10, 16),
            (1, 16),
        ]
    ],
    [[(13, 2), (1, 2), (1, 16), (13, 16)], [(1, 9), (11, 9)]],
]
CORE = [
    [[(11, 2), (4, 2), (1, 5), (1, 12), (4, 15), (11, 15)]],
    [[(1, 2), (1, 15), (11, 15)]],
    [[(4, 2), (10, 2), (13, 5), (13, 12), (10, 15), (4, 15), (1, 12), (1, 5), (4, 2)]],
    [
        [
            (12, 2),
            (4, 2),
            (1, 5),
            (1, 7),
            (3, 8.5),
            (10, 8.5),
            (12, 10.5),
            (12, 12),
            (9, 15),
            (1, 15),
        ]
    ],
    [[(12, 2), (1, 2), (1, 15), (12, 15)], [(1, 8.5), (10, 8.5)]],
]


def bake(width, lit=False):
    scale = 12 if lit else 16
    stroke = 2.75 if lit else 5.05 if width == 56 else 4.55
    mask = Image.new("L", (98 * scale, 24 * scale))
    pen = ImageDraw.Draw(mask)
    starts = [1, 17.6, 32.7, 51.7, 69.3] if lit else [2, 21, 39, 59, 79]
    for start, glyph in zip(starts, CORE if lit else LETTERS):
        for line in glyph:
            quantize = round if lit else int
            pts = [
                (
                    quantize((start + x) * scale),
                    quantize((y + (1.25 if lit else 2)) * scale),
                )
                for x, y in line
            ]
            pen.line(pts, fill=255, width=quantize(stroke * scale), joint="curve")
            half = (stroke * scale - (0 if lit else 1)) / 2
            for x, y in (pts[0], pts[-1]):
                bounds = (x - half, y - half, x + half, y + half)
                if lit:
                    pen.ellipse(bounds, fill=255)
                else:
                    pen.rounded_rectangle(bounds, radius=scale * 0.52, fill=255)
    size = (82, 15) if lit else (83, 16)
    glyph = mask.crop(mask.getbbox()).resize(
        tuple(n * scale for n in size), Image.Resampling.LANCZOS
    )
    face = Image.new("L", (88 * scale, 21 * scale))
    pad = int((3 if lit else 2.5) * scale)
    face.paste(glyph, (pad, pad))
    inside = np.array(face) > 127
    rgba = np.empty((*inside.shape, 4), dtype=np.uint8)
    dist = distance(inside) / scale
    if lit:
        dy, dx = np.gradient(np.minimum(dist, 1.18), 1 / scale)
        rgba[:, :, :3] = np.where(
            (0.50 * dx + 0.86 * dy > 0.2)[:, :, None], [159, 101, 48], [255, 208, 130]
        )
        rgba[:, :, 3] = np.rint(
            (0.78 + 0.19 * np.minimum(dist / 0.7, 1)) * inside * 255
        )
    else:
        dist -= distance(~inside) / scale
        dy, dx = np.gradient(dist, 1 / scale)
        floor = np.clip((dist + 0.06) / 0.32, 0, 1) * 0.96
        lip = (
            np.clip(-0.5 * dx - 0.86 * dy, 0, 1)
            * np.exp(-(((dist + 0.18) / 0.45) ** 2))
            * 0.81
        )
        alpha = lip + floor * (1 - lip)
        for channel, (shadow, glint) in enumerate(zip([7, 8, 12], [206, 207, 209])):
            rgba[:, :, channel] = np.rint(
                (lip * glint + floor * (1 - lip) * shadow) / np.maximum(alpha, 1e-9)
            )
        rgba[:, :, 3] = np.rint(alpha * 255)
    name = "lit" if lit else str(width)
    Image.fromarray(rgba).resize(
        (width, round(width * 21 / 88)), Image.Resampling.LANCZOS
    ).save(OUT / f"close-{name}.png")


if __name__ == "__main__":
    for width in (56, 88, 176):
        bake(width)
    bake(88, lit=True)
