"""Shared orthographic modeling tools and materials for Antares console castings."""

from pathlib import Path
from types import SimpleNamespace


def open_workshop():
    import bpy
    from mathutils import Vector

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
        str(Path(__file__).resolve().parents[1] / "command-deck" / "command-deck.blend")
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

    def light(name, location, aim, power, w, h):
        data = bpy.data.lights.new(name, "AREA")
        data.energy, data.shape, data.size, data.size_y = power, "RECTANGLE", w, h
        ob = bpy.data.objects.new(name, data)
        scene.collection.objects.link(ob)
        ob.location = location
        ob.rotation_euler = (
            (Vector(aim) - Vector(location)).to_track_quat("-Z", "Y").to_euler()
        )

    return SimpleNamespace(
        scene=scene,
        slab=slab,
        screw=screw,
        light=light,
        iron=iron,
        steel=steel,
        rubber=rubber,
        nickel=nickel,
        ink=ink,
        oxide=oxide,
        font=font,
        glass=glass,
    )
