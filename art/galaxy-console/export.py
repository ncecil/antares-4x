"""Rebuild the strategic console from the packed Blender study and machined parts.

Run python art/galaxy-console/export.py with Blender and Pillow installed.
Atlas coordinates use the same logical points as the client, at four pixels per point.
"""

from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
SCALE = 4


def render(folder):
    import bpy
    from mathutils import Vector

    scene = bpy.context.scene
    scene.render.resolution_x, scene.render.resolution_y = 444, 2240
    scene.render.filepath = str(folder / "tubes.png")
    bpy.ops.render.render(write_still=True)

    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 24
    scene.cycles.use_denoising = True
    scene.render.film_transparent = True
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene.world = bpy.data.worlds.new("Instrument shop")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs[0].default_value = (
        0.29,
        0.30,
        0.36,
        1,
    )
    scene.world.node_tree.nodes["Background"].inputs[1].default_value = 0.23

    # Cast and machine these parts using the same material library and lettering as the deck.
    names = [
        "Cast manganese • frame",
        "Cut steel • exposed trim",
        "Blackened metal • cavity",
        "Brushed nickel • pressure faces",
        "Black inlaid legend",
        "Oxidized keycap walls",
    ]
    with bpy.data.libraries.load(
        str(HERE.parent / "command-deck" / "command-deck.blend")
    ) as (_, data):
        data.materials = names
        data.fonts = ["Liberation Sans Bold"]
        data.objects = ["High left key"]
    iron, steel, rubber, nickel, ink, oxide = data.materials
    font = data.fonts[0]
    scene.collection.objects.link(data.objects[0])
    glass = bpy.data.materials.new("Date glass")
    glass.use_nodes = True
    surface = glass.node_tree.nodes["Principled BSDF"]
    surface.inputs["Base Color"].default_value = (0.014, 0.023, 0.03, 1)
    surface.inputs["Metallic"].default_value = 0.48
    surface.inputs["Roughness"].default_value = 0.21

    def slab(name, x, y, w, h, z, depth, bevel, mat, cut=0):
        cut = min(cut, w / 2.1, h / 2.1)
        if cut:
            rim = [
                (cut, 0),
                (w - cut, 0),
                (w, cut),
                (w, h - cut),
                (w - cut, h),
                (cut, h),
                (0, h - cut),
                (0, cut),
            ]
        else:
            rim = [(0, 0), (w, 0), (w, h), (0, h)]
        # Counterclockwise top ring in world coordinates; origin sits on the workbench.
        ring = [(x + u, -y - v) for u, v in reversed(rim)]
        n = len(ring)
        verts = [(u, v, b) for b in (z - depth, z) for u, v in ring]
        faces = [tuple(reversed(range(n))), tuple(range(n, 2 * n))]
        faces.extend((i, (i + 1) % n, (i + 1) % n + n, i + n) for i in range(n))
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(verts, [], faces)
        ob = bpy.data.objects.new(name, mesh)
        scene.collection.objects.link(ob)
        mesh.materials.append(mat)
        if bevel:
            mod = ob.modifiers.new("Rounded milled edges", "BEVEL")
            mod.width, mod.segments = bevel, 3
            ob.modifiers.new("Face normals", "WEIGHTED_NORMAL")
        return ob

    def screw(x, y, z, radius=1.6):
        bpy.ops.mesh.primitive_uv_sphere_add(
            segments=20, ring_count=8, location=(x, -y, z)
        )
        ob = bpy.context.object
        ob.name = "Slotted fastener"
        ob.scale = (radius, radius, 0.58)
        ob.data.materials.append(steel)
        slab(
            "Recess",
            x - radius * 0.66,
            y - 0.19,
            radius * 1.32,
            0.38,
            z + 0.54,
            0.18,
            0.06,
            rubber,
        )

    # Complete right-hand tower. Five equal sockets occupy y=46..416.
    slab("Outer rail", 0, 0, 103, 420, 0, 5, 1.6, oxide)
    slab("Service cover", 1.4, 0.6, 100.2, 419, 2, 4, 1.3, iron, 4)
    for x in (3.5, 94.5):
        slab("Recessed cable chase", x, 10, 5, 400, 3, 3, 1, rubber, 1.4)
        slab("Conduit", x + 1.1, 12, 2.8, 397, 4.3, 2.4, 1.1, steel)
        for y in (24, 116, 225, 334, 400):
            slab("Conduit collar", x - 0.65, y, 6.3, 3, 5.1, 3.1, 0.6, oxide)
    slab("Monitor socket rim", 11.9, 43, 79.2, 375.8, 3.6, 3, 1.2, steel, 1.8)
    slab("Recess under instruments", 13.4, 44.4, 76.2, 373.5, 4, 1.6, 0.6, rubber)
    slab("Date hood", 17, 12, 69, 25.5, 5, 4, 1, steel, 2)
    slab("Date seal", 18.7, 13.6, 65.6, 22.3, 5.4, 1.8, 0.65, rubber, 1.6)
    slab("Date display", 20.2, 15.1, 62.6, 19.3, 5.65, 1.5, 0.65, glass, 1)
    for x in (10.2, 92.8):
        screw(x, 6.4, 2.1)
        screw(x, 414, 2.1)

    # These trim profiles are sliced at the straight sections when the window changes size.
    slab("Top extrusion", 112, 0, 132, 12, 0, 4.2, 1, iron)
    slab("Top spine", 112, 2, 132, 6.8, 1.6, 3.4, 0.9, steel)
    slab("Longitudinal slot", 112, 4.3, 132, 2.7, 1.85, 0.7, 0.33, oxide)
    slab("Inner gasket", 112, 10.2, 132, 1.65, 0.2, 1, 0.3, rubber)
    for x in (150, 196):
        slab("Expansion joint", x, 2, 3, 6.8, 2.3, 2.4, 0.42, oxide)
    for x in (112, 228):
        slab("Corner saddle", x, 0, 16, 13.8, 3.8, 3.9, 0.9, iron, 2)
        screw(x + 7.8, 5.8, 3.8, 1.25)
    slab("Vertical seal", 112, 24, 9, 120, 0, 3, 0.6, rubber)
    slab("Side backbone", 112, 24, 7.4, 120, 1, 3.2, 1, oxide)
    slab("Polished edge", 113.4, 24, 3.4, 120, 1.9, 2, 0.85, steel)
    for y in (24, 137):
        slab("Side clamp", 112, y, 8.6, 7, 2.5, 2.6, 0.8, iron, 1.2)

    # Extra upright casting exposed between instrument bays on tall windows.
    slab("Tower extension", 112, 253, 103, 110, 0, 5, 1.3, oxide)
    slab("Extension service plate", 113.4, 253, 100.2, 110, 2, 4, 1.1, iron)
    for x in (115.5, 206.5):
        slab("Extension chase", x, 253, 5, 110, 3, 3, 0.85, rubber)
        slab("Continuous conduit", x + 1.1, 253, 2.8, 110, 4.3, 2.4, 1.1, steel)
    slab("Recessed ventilation bed", 128, 256, 71, 104, 2.5, 1.8, 0.9, rubber, 2)
    for n in range(18):
        slab("Vent louver", 130, 257 + 5.7 * n, 67, 3.8, 3.6, 2.2, 0.85, oxide, 0.8)

    for phase in range(4):
        y = 152 + phase * 23
        travel = phase / 3
        slab("Game key mount", 112, y, 76, 21, 1, 4, 1.1, iron, 4)
        slab("Key well", 114, y + 1.3, 72, 18.5, 2.4, 2.7, 0.8, rubber, 3)
        sy = y + 2.2 + travel * 1.45
        slab("Metal cap", 116.4, sy, 67.2, 15.7, 5 - travel, 3.3, 1.45, nickel, 2.2)
        for x in (119, 176):
            for i in range(3):
                slab(
                    "Grip flute",
                    x + i * 1.4,
                    sy + 4,
                    0.62,
                    7.5,
                    5.04 - travel,
                    0.4,
                    0.16,
                    oxide,
                )
        legend = bpy.data.curves.new("Game legend", "FONT")
        legend.body, legend.align_x, legend.align_y = "GAME", "CENTER", "CENTER"
        legend.font = font
        legend.size, legend.space_character, legend.shear = 11.8, 1.06, 0.105
        ob = bpy.data.objects.new("GAME", legend)
        scene.collection.objects.link(ob)
        ob.location = (150, -sy - 7.7, 5.08 - travel)
        if phase:
            backlit = ink.copy()
            backlit.name = "Game legend backlight"
            bs = backlit.node_tree.nodes["Principled BSDF"]
            bs.inputs["Emission Color"].default_value = (1, 0.67, 0.33, 1)
            bs.inputs["Emission Strength"].default_value = travel
            legend.materials.append(backlit)
        else:
            legend.materials.append(ink)

    def light(name, location, aim, power, w, h):
        data = bpy.data.lights.new(name, "AREA")
        data.energy, data.shape, data.size, data.size_y = power, "RECTANGLE", w, h
        ob = bpy.data.objects.new(name, data)
        scene.collection.objects.link(ob)
        ob.location = location
        ob.rotation_euler = (
            (Vector(aim) - Vector(location)).to_track_quat("-Z", "Y").to_euler()
        )

    light("Port strip", (-125, 46, 225), (48, -110, 0), 480000, 75, 490)
    light("Edge return", (265, -310, 170), (60, -200, 0), 220000, 75, 350)
    bpy.ops.object.camera_add(location=(124, -210, 510), rotation=(0, 0, 0))
    scene.camera = bpy.context.object
    (
        scene.camera.data.type,
        scene.camera.data.ortho_scale,
        scene.camera.data.clip_end,
    ) = "ORTHO", 420, 700
    scene.render.resolution_x, scene.render.resolution_y = 248 * SCALE, 420 * SCALE
    scene.render.resolution_percentage = 100
    scene.render.filepath = str(folder / "parts.png")
    bpy.ops.render.render(write_still=True)


def export():
    from PIL import Image

    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run(
            [
                "blender",
                "-b",
                str(HERE / "instruments.blend"),
                "-t",
                "16",
                "--python-exit-code",
                "1",
                "-P",
                __file__,
                "--",
                tmp,
            ],
            check=True,
        )
        folder = Path(tmp)
        with (
            Image.open(folder / "parts.png") as parts,
            Image.open(folder / "tubes.png") as tubes,
        ):
            atlas = parts.convert("RGBA")
            # Keep the five glass faces square and the socket edges registered with the casting.
            towers = tubes.convert("RGBA").resize(
                (74 * SCALE, 370 * SCALE), Image.Resampling.LANCZOS
            )
            atlas.alpha_composite(towers, (round(14.5 * SCALE), 46 * SCALE))
            target = HERE.parents[1] / "crates/antares-app/assets/galaxy-console.png"
            staged = target.with_suffix(".tmp.png")
            atlas.save(staged, optimize=True)
            staged.replace(target)


if __name__ == "__main__":
    if "--" in sys.argv:
        render(Path(sys.argv[-1]))
    else:
        export()
