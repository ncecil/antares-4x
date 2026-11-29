"""Bake silver hover light from the resting Antares metal renders (Pillow)."""
from math import exp
from pathlib import Path
from PIL import Image

ASSETS = Path(__file__).resolve().parents[2] / "crates/antares-app/assets"
SCALE = 4


def smooth(x):
    x = min(1, max(0, x))
    return x * x * (3 - 2 * x)


def bell(x, width):
    return exp(-0.5 * (x / width) ** 2)


def reflection(source, crop, face, ridges):
    # Coordinates are in Blender camera units. Dark cavities receive no light.
    src = source.crop(tuple(v * SCALE for v in crop)).convert("RGBA")
    left, top, right, bottom = face
    rows = []
    for py in range(src.height):
        y = (py + 0.5) / SCALE
        v = (y - top) / (bottom - top)
        body = smooth((v + 0.09) / 0.16) * smooth((1.05 - v) / 0.17)
        edge = sum(strength * bell(y - center, width) for center, strength, width in ridges)
        rows.append((body * (15 + 13 * bell(v - 0.23, 0.35)) + edge, body))
    cols = []
    for px in range(src.width):
        x = (px + 0.5) / SCALE
        u = (x - left) / (right - left)
        rolloff = smooth((x - left) / 1.6) * smooth((right - x) / 2.1)
        cols.append((rolloff * (0.34 + 0.66 * bell(u - 0.37, 0.34)), bell(x - left - 1, 0.6)))
    mask = Image.new("L", src.size)
    values = bytearray()
    pixels = src.load()
    for y, (amount, body) in enumerate(rows):
        for x, (falloff, side) in enumerate(cols):
            r, g, b, a = pixels[x, y]
            metal = smooth(((r + g + b) / 3 - 20) / 74)
            values.append(round(metal * falloff * (amount + 17 * side * body) * a / 255))
    mask.frombytes(bytes(values))
    return mask


def export():
    deck = Image.open(ASSETS / "command-deck.png")
    game = Image.open(ASSETS / "galaxy-console.png")
    switch = Image.open(ASSETS / "keys/switch.png")
    # Each patch uses the same bounds as its resting texture in the client.
    patches = [
        reflection(switch, (0, 0, 78, 41), (8, 7.5, 74, 31.5), [(7.5, 42, 0.56)]),
        reflection(deck, (173, 0, 263, 60), (4.8, 16.8, 85.5, 32.5),
                   [(16.8, 42, 0.56), (5.1, 32, 0.67), (12, 18, 0.6), (33.5, 10, 1.6)]),
        reflection(deck, (857, 0, 960, 60), (19.5, 17.5, 86, 42), [(17.5, 42, 0.56)]),
        reflection(game, (112, 152, 188, 173), (4.5, 2.3, 71.5, 17.6), [(2.3, 42, 0.56)]),
    ]
    sheet = Image.new("L", (sum(p.width for p in patches), max(p.height for p in patches)))
    x = 0
    for patch in patches:
        sheet.paste(patch, (x, 0))
        x += patch.width
    sheet.save(ASSETS / "keys/reflections.png", optimize=True)


if __name__ == "__main__":
    export()
