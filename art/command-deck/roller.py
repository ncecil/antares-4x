"""Render the steel turn roller. Run with numpy and Pillow from any directory."""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ASSETS = Path(__file__).resolve().parents[2] / "crates/antares-app/assets"
SCALE = 2
WIDTH, HEIGHT = 256, 148
STEPS = 16  # Orientations per inscription, see chrome/roller.rs.
LABELS = ("RESEARCH", "PRODUCTION", "END TURN")
SIZE = (WIDTH * SCALE, HEIGHT * SCALE)
y, x = (np.indices(SIZE[::-1]) + 0.5) / SCALE


def bounds(coords):
    return tuple(round(value * SCALE) for value in coords)


def housing():
    image = Image.new("RGB", SIZE, (31, 33, 39))
    draw = ImageDraw.Draw(image)
    for inset, radius, color in [(1, 7, "#575b61"), (3, 7, "#23272d"),
                                 (9, 7, "#444950"), (11, 6, "#30353d"),
                                 (17, 8, "#757980"), (18, 8, "#0a0d12")]:
        draw.rounded_rectangle(bounds((inset, inset, WIDTH-inset, HEIGHT-inset)),
                               radius * SCALE, fill=color)
    for cx in (12, WIDTH - 12):
        for cy in (12, HEIGHT - 12):
            draw.ellipse(bounds((cx-3, cy-3, cx+3, cy+3)), fill="#15181c",
                         outline="#727780", width=SCALE)
            draw.line(bounds((cx-1, cy+1, cx+1, cy-1)), fill="#737982", width=SCALE)
    return image


def inscriptions():
    pitch = 114
    sheet = Image.new("L", (WIDTH*SCALE, len(LABELS)*pitch*SCALE))
    draw = ImageDraw.Draw(sheet)
    for face, label in enumerate(LABELS):
        center = pitch * (face + 0.5)
        lines = [(label, center, 23)] if face == 2 else [
            ("CHOOSE", center-12, 14), (label, center+10, 21)]
        for text, baseline, size in lines:
            font = ImageFont.truetype(str(ASSETS / "fonts/AntaresEngraved.ttf"), size*SCALE)
            draw.text((WIDTH*SCALE/2, baseline*SCALE), text, fill=255, font=font, anchor="mm")
    return np.asarray(sheet)/255, pitch


MOUNT = housing()
INK, PITCH = inscriptions()
GRAIN = np.random.default_rng(52).normal(0, 0.9, y.shape)


def render(face, hover=0, press=0):
    center = 74 + 3*press
    v = (y-center)/(43-2*press)
    normal = np.sqrt(np.maximum(0, 1-v*v))
    phase = np.arcsin(np.clip(v, -1, 1)) + face*2*np.pi/3
    visible = (abs(v)<1) & (x>32-2*normal) & (x<224+2*normal)
    # Two reflected strips from above and a cool, dim fill below the shaft.
    steel = (31 + 91*normal + 7*np.cos((x-94)/32)
             + 73*np.exp(-((v+0.56)/0.19)**2) + 36*np.exp(-((v+0.63)/0.055)**2)
             - 31*np.exp(-((v+0.84)/0.08)**2) - 28*np.maximum(v, 0)
             + 28*np.exp(-((v-0.79)/0.072)**2)
             + hover*33*np.exp(-((x-160)/65)**2-((v+0.13)/0.30)**2))
    steel += 2*np.sin(phase*146) + GRAIN
    # Two opposing helical cuts. The broad lands and their sloping facets stay
    # legible after the roller has been reduced to a normal-size galaxy key.
    right = np.mod(phase*24 + x*0.48, 2*np.pi) / (2*np.pi)
    left = np.mod(phase*24 - x*0.48, 2*np.pi) / (2*np.pi)
    cut = np.minimum(np.minimum(right, 1-right), np.minimum(left, 1-left))
    flank = np.where(right < left, right, 1-left)
    grip = (steel*0.70 + 35*np.clip(cut*5, 0, 1)
            - 58*np.exp(-(cut/0.080)**2) + 62*np.exp(-((flank-0.13)/0.079)**2))
    steel = np.where((x<55) | (x>201), grip, steel)
    for collar in (55, 201):
        steel += 75*np.exp(-((x-collar)/0.85)**2) - 44*np.exp(-((abs(x-collar)-1.9)/0.72)**2)
    # Engraving follows the material around its circumference. Lighting stays fixed.
    u = np.minimum((x*SCALE).astype(int), INK.shape[1]-1)
    row = np.rint((phase/(2*np.pi/3)+0.5)*PITCH*SCALE).astype(int) % INK.shape[0]
    ink = INK[row, u]
    steel += 53*np.maximum(0, INK[(row-2)%INK.shape[0], u]-ink)
    metal = np.stack([steel*.91, steel*.99+2, steel*1.06+4], axis=-1)
    engraving = np.array([8, 13, 19])*(1-press) + np.array([255, 203, 112])*press
    metal = metal*(1-ink[..., None]) + engraving*ink[..., None]
    pixels = np.array(MOUNT)
    pixels[visible] = np.clip(metal[visible], 0, 255)
    image = Image.fromarray(pixels)
    draw = ImageDraw.Draw(image)
    for axle in (28, 228):
        draw.rounded_rectangle(bounds((axle-5, center-15, axle+5, center+15)),
                               4*SCALE, fill="#242930", outline="#59616c", width=SCALE)
        draw.ellipse(bounds((axle-2, center-3, axle+2, center+3)), fill="#13171b")
    return image.resize((WIDTH, HEIGHT), Image.Resampling.LANCZOS)


if __name__ == "__main__":
    frames = [render(i/STEPS) for i in range(3*STEPS)]
    frames.extend(render(i, hover=1) for i in range(3))
    frames.extend(render(i, press=depth/3) for i in range(3) for depth in (1, 2, 3))
    atlas = Image.new("RGB", (8*WIDTH, ((len(frames)+7)//8)*HEIGHT))
    for i, frame in enumerate(frames):
        atlas.paste(frame, (i%8*WIDTH, i//8*HEIGHT))
    atlas.save(ASSETS / "keys/turn-roller.png", optimize=True)
