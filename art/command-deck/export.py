"""Rebuild the embedded chrome atlas with Python (Pillow) and Blender on PATH."""
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
SCALE = 4
NAMES = ("COLONIES", "PLANETS", "FLEETS", "LEADERS", "RACES", "INFO", "TURN")
# Authored coordinates in the 960 x 60 camera frame.
PATCH_LEFT = (173, 257, 341, 425, 509, 593, 857)
PATCH_WIDTH = (90,) * 6 + (103,)


def render_poses(folder):
    import bpy

    scene = bpy.context.scene
    scene.frame_set(1)
    # FLEETS has a demonstration animation on its custom property. Mute only that
    # action, leaving each switch's travel and illumination drivers enabled.
    bpy.data.objects["FLEETS | pressure switch"].animation_data.action = None
    cycles = bpy.context.preferences.addons["cycles"].preferences
    try:
        cycles.compute_device_type = "OPTIX"
        cycles.refresh_devices()
        for device in cycles.devices:
            device.use = device.type == "OPTIX"
        if any(device.use for device in cycles.devices):
            scene.cycles.device = "GPU"
    except TypeError:
        scene.cycles.device = "CPU"
    scene.cycles.samples = 40
    scene.render.resolution_x, scene.render.resolution_y = 960 * SCALE, 60 * SCALE

    def render(name):
        scene.render.filepath = str(folder / (name + ".png"))
        bpy.context.view_layer.update()
        bpy.ops.render.render(write_still=True)

    for name in NAMES:
        bpy.data.objects[name + " | inset legend"].hide_render = True
    # The client typesets legends on the moving faces at display resolution.
    for housing in ("full", "low"):
        low = housing == "low"
        bpy.data.collections["Full sill"].hide_render = low
        bpy.data.collections["Low sill"].hide_render = not low
        scene.render.film_transparent = low
        for phase in range(4):
            for name in NAMES:
                switch = bpy.data.objects[name + " | pressure switch"]
                switch["Press"] = phase / 3
                switch.update_tag()
            render(housing if phase == 0 else f"{housing}-{phase}")

    switch = bpy.data.objects["TURN | pressure switch"]
    for phase in range(4):
        switch["Press"] = phase / 3
        switch.update_tag()
        render(f"blank-{phase}")

    bed = bpy.data.scenes["Production switch plate"]
    bed.cycles.device = scene.cycles.device
    bed.render.filepath = str(folder / "bed.png")
    bpy.ops.render.render(scene=bed.name, write_still=True)


def export():
    from PIL import Image

    def crop(im, left, top, right, bottom):
        return im.crop(tuple(v * SCALE for v in (left, top, right, bottom)))

    with tempfile.TemporaryDirectory() as directory:
        folder = Path(directory)
        subprocess.run(["blender", "-b", str(HERE / "command-deck.blend"),
                        "--python-exit-code", "1", "-P", __file__, "--", directory], check=True)
        atlas = Image.new("RGBA", (960 * SCALE, 480 * SCALE))
        for i, name in enumerate(("full", "low")):
            with Image.open(folder / (name + ".png")) as im:
                atlas.paste(im, (0, i * 60 * SCALE))
        for style, housing in enumerate(("full", "low")):
            for phase in (1, 2, 3):
                y = (1 + style * 3 + phase) * 60 * SCALE
                for i, (left, width) in enumerate(zip(PATCH_LEFT, PATCH_WIDTH)):
                    with Image.open(folder / f"{housing}-{phase}.png") as im:
                        atlas.paste(crop(im, left, 0, left + width, 60), (i * 94 * SCALE, y))
        switches = Image.new("RGBA", (78 * SCALE, 4 * 41 * SCALE))
        for phase in range(4):
            with Image.open(folder / f"blank-{phase}.png") as im:
                switches.paste(crop(im, 869, 10, 947, 51), (0, phase * 41 * SCALE))
        with Image.open(folder / "bed.png") as bed:
            atlas.paste(bed, (792 * SCALE, 120 * SCALE))
        target = HERE.parents[1] / "crates/antares-app/assets/command-deck.png"
        switches.save(target.parent / "keys" / "switch.png", optimize=True)
        temporary = target.with_suffix(".tmp.png")
        atlas.save(temporary, optimize=True)
        temporary.replace(target)


if __name__ == "__main__":
    if "--" in sys.argv:
        render_poses(Path(sys.argv[-1]))
    else:
        export()
