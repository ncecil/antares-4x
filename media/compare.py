# /// script
# requires-python = ">=3.11"
# dependencies = ["Pillow==12.2.0"]
# ///
"""Render a pair of game captures using a TOML recipe."""
import argparse
from dataclasses import dataclass
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib

from PIL import Image, ImageChops, ImageDraw, ImageFont, ImageStat

MEDIA = Path(__file__).resolve().parent
FONTS = MEDIA.parent / "crates/antares-app/assets/fonts"
STILLS = {".png", ".jpg", ".jpeg", ".bmp"}
MAX_BYTES = 5_000_000


def ffmpeg(*args):
    subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", *args], check=True)


@dataclass
class Capture:
    path: Path
    crop: tuple[int, int, int, int]
    start: float
    detail: str
    still: bool

    @classmethod
    def read(cls, base, spec, seconds):
        path = (base / spec["file"]).resolve()
        if not path.is_file():
            raise ValueError(f"Missing capture: {path}")
        probe = subprocess.check_output([
            "ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries",
            "stream=width,height,sample_aspect_ratio,duration:format=duration", "-of", "json", path,
        ])
        info = json.loads(probe)
        if not info["streams"]:
            raise ValueError(f"No video or image stream in {path}")
        stream = info["streams"][0]
        if stream.get("sample_aspect_ratio", "1:1") not in ("1:1", "N/A", "0:1"):
            raise ValueError(f"Convert {path.name} to square pixels before cropping.")
        width, height = stream["width"], stream["height"]
        x, y, w, h = spec.get("crop", [0, 0, width, height])
        if (not all(type(v) is int for v in (x, y, w, h)) or min(x, y) < 0
                or min(w, h) < 1 or x + w > width or y + h > height):
            raise ValueError(f"Crop {x,y,w,h} exceeds or does not fit {path.name} ({width}×{height}).")
        start = float(spec.get("start", 0))
        still = path.suffix.lower() in STILLS
        if not math.isfinite(start) or start < 0 or (still and start != 0):
            raise ValueError(f"Invalid start time for {path.name}.")
        if not still and float(stream.get("duration", info["format"].get("duration", 0))) + 0.001 < start + seconds:
            raise ValueError(f"{path.name} is too short for start={start} and seconds={seconds}.")
        return cls(path, (x, y, w, h), start, spec.get("detail", ""), still)


def layout(path, sides, width):
    """Make a header and two equal viewports. All geometry scales with export width."""
    def px(n):
        return round(n * width / 1280)

    canvas = Image.new("RGB", (width, px(640)), "#10151b")
    draw = ImageDraw.Draw(canvas)
    title = ImageFont.truetype(str(FONTS / "ChakraPetch-Bold.ttf"), px(35))
    detail = ImageFont.truetype(str(FONTS / "BarlowSemiCondensed-Medium.ttf"), px(25))
    pane_w, pane_h = px(610), px(504)
    regions = []
    for i, (source, name) in enumerate(zip(sides, ["Master of Orion II", "Antares 4X"])):
        left, top = px(22 + i * 626), px(77)
        accent = "#baab90" if i == 0 else "#92bddb"
        draw.rectangle((left, px(14), left + px(44), px(17)), fill=accent)
        draw.text((left, px(27)), name, font=title, fill="#f2efe9")
        draw.rectangle((left, top, left + pane_w - 1, top + pane_h - 1), fill="#080b0f")
        _, _, w, h = source.crop
        scale = min(pane_w / w, pane_h / h)
        sw, sh = max(1, round(w * scale)), max(1, round(h * scale))
        regions.append((left + (pane_w - sw) // 2, top + (pane_h - sh) // 2, sw, sh))
        text = source.detail
        if sides[0].still != sides[1].still:
            text = "  ·  ".join(filter(None, [text, "Still frame" if source.still else "Gameplay"]))
        if draw.textlength(text, font=detail) > pane_w:
            raise ValueError(f"Shorten the panel detail to fit: {text}")
        draw.text((left, px(593)), text, font=detail, fill="#c0cbd5")
    canvas.save(path)
    return regions


def check_sync(gif, beats, sides, regions, poster, shot_start):
    """Find the first frame showing each marked part of the settled poster."""
    if not beats:
        return
    with Image.open(gif) as animation:
        animation.seek(poster)
        reference = animation.convert("RGB")
        for beat in beats:
            patches = []
            for key, side, region in zip(("original", "antares"), sides, regions):
                x, y, w, h = beat[key]
                cx, cy, cw, ch = side.crop
                if min(w, h) <= 0 or x < cx or y < cy or x + w > cx + cw or y + h > cy + ch:
                    raise ValueError(f"{beat['name']}: {key} sync patch falls outside its crop.")
                dx, dy, dw, dh = region
                box = (dx + (x - cx) * dw / cw, dy + (y - cy) * dh / ch,
                       dx + (x + w - cx) * dw / cw, dy + (y + h - cy) * dh / ch)
                box = tuple(round(edge) for edge in box)
                if box[0] >= box[2] or box[1] >= box[3]:
                    raise ValueError(f"{beat['name']}: {key} sync patch is too small at this export size.")
                patches.append((box, reference.crop(box)))
            first = [None, None]
            for frame in range(shot_start, poster + 1):
                animation.seek(frame)
                image = animation.convert("RGB")
                for i, (box, target) in enumerate(patches):
                    if first[i] is None:
                        diff = ImageChops.difference(image.crop(box), target)
                        if max(ImageStat.Stat(diff).mean) < 4:
                            first[i] = frame
                if None not in first:
                    break
            if shot_start in first or first[0] != first[1]:
                raise ValueError(f"{beat['name']}: first visible frames {first}. "
                                 "Review the patches and align the actions before exporting.")
            print(f"{beat['name']}: both visible at frame {first[0]} (zero-based).")


def render_shot(master, sides, frames, fps, width):
    canvas = master.with_suffix(".png")
    regions = layout(canvas, sides, width)
    args = ["-loop", "1", "-framerate", str(fps), "-i", canvas]
    filters = ["[0:v]format=rgb24[bg]"]
    for i, (s, (dx, dy, sw, sh)) in enumerate(zip(sides, regions), 1):
        args += ["-loop", "1", "-framerate", str(fps)] if s.still else ["-ss", str(s.start)]
        args += ["-i", s.path]
        x, y, w, h = s.crop
        resample = "neighbor" if i == 1 and sw >= w else "lanczos"
        filters.append(f"[{i}:v:0]setpts=PTS-STARTPTS,fps={fps},format=rgb24,"
                       f"crop={w}:{h}:{x}:{y},scale={sw}:{sh}:flags={resample},setsar=1[p{i}]")
        base = "bg" if i == 1 else "layer1"
        filters.append(f"[{base}][p{i}]overlay=x={dx}:y={dy}:format=rgb:shortest=1[layer{i}]")
    ffmpeg(*args, "-filter_complex", ";".join(filters), "-map", "[layer2]", "-an",
           "-frames:v", str(frames), "-c:v", "ffv1", master)
    return regions


def render(recipe, out, width, fps):
    with recipe.open("rb") as file:
        spec = tomllib.load(file)
    seconds, poster = float(spec.get("seconds", 4)), float(spec.get("poster_at", 0))
    if not 0 <= poster < seconds or not math.isfinite(seconds):
        raise ValueError("Use a positive seconds value and a poster_at inside the clip.")
    sides = [Capture.read(recipe.parent, spec[key], seconds) for key in ("original", "antares")]
    animated = any(not s.still for s in sides)
    beats = spec.get("sync", [])
    if beats and any(side.still for side in sides):
        raise ValueError("Sync checks need two gameplay clips.")
    frames = max(1, round(seconds * fps)) if animated else 1
    if animated and frames < 2:
        raise ValueError("Increase seconds or --fps to export at least two GIF frames.")
    out.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=out) as folder:
        work = Path(folder)
        master = work / "master.mkv"
        index = min(round(poster * fps), frames - 1)
        shot_start = 0
        if "closeup" in spec:
            close = spec["closeup"]
            at = float(close["at"])
            if not 0 < at < seconds:
                raise ValueError("Set closeup.at inside the selected interval.")
            cut = round(at * fps)
            if not 0 < cut < frames:
                raise ValueError("The close-up cut must leave frames on both sides.")
            detail = []
            for key, side in zip(("original", "antares"), sides):
                source = dict(spec[key], crop=close[key])
                if not side.still:
                    source["start"] = side.start + cut / fps
                detail.append(Capture.read(recipe.parent, source, seconds - cut / fps))
            wide_file, close_file = work / "wide.mkv", work / "close.mkv"
            wide_regions = render_shot(wide_file, sides, cut, fps, width)
            close_regions = render_shot(close_file, detail, frames - cut, fps, width)
            playlist = work / "shots.txt"
            playlist.write_text("file wide.mkv\nfile close.mkv\n")
            ffmpeg("-f", "concat", "-i", playlist, "-c", "copy", master)
            if index >= cut:
                sides, regions, shot_start = detail, close_regions, cut
            else:
                regions = wide_regions
        else:
            regions = render_shot(master, sides, frames, fps, width)
        packets = subprocess.check_output([
            "ffprobe", "-v", "error", "-count_packets", "-select_streams", "v:0",
            "-show_entries", "stream=nb_read_packets", "-of", "csv=p=0", master,
        ])
        if int(packets) != frames:
            raise ValueError("A clip ended before the selected interval. Shorten seconds or start earlier.")
        png = work / "comparison.png"
        ffmpeg("-i", master, "-vf", f"select=eq(n\\,{index})", "-frames:v", "1", png)
        outputs = [png]
        if animated:
            gif = work / "comparison.gif"
            palette = work / "palette.png"
            ffmpeg("-i", master, "-vf", "palettegen", "-frames:v", "1", palette)
            ffmpeg("-i", master, "-i", palette, "-lavfi",
                   "paletteuse=dither=bayer:bayer_scale=3:diff_mode=rectangle", "-loop", "0", gif)
            check_sync(gif, beats, sides, regions, index, shot_start)
            outputs.append(gif)
        for item in outputs:
            if item.stat().st_size > MAX_BYTES:
                raise ValueError(f"{item.name} exceeds 5 MB. Reduce --width, --fps or seconds.")
        for item in outputs:
            os.replace(item, out / item.name)
            print(f"{out / item.name}  ({(out / item.name).stat().st_size:,} bytes)")
        if not animated:
            (out / "comparison.gif").unlink(missing_ok=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("recipe", type=Path)
    parser.add_argument("--width", type=int, choices=(800, 960, 1280), default=1280)
    parser.add_argument("--fps", type=int, choices=range(1, 31), default=15)
    args = parser.parse_args()
    try:
        render(args.recipe, MEDIA / "exports" / args.recipe.stem, args.width, args.fps)
    except (OSError, ValueError, KeyError, TypeError, subprocess.CalledProcessError) as exc:
        sys.exit(f"Comparison failed: {exc}")


if __name__ == "__main__":
    main()
