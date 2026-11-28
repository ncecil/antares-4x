"""Render the orbital viewer. Run blender -b -P art/galaxy-console/orbital.py."""

from pathlib import Path
import sys
import bpy

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from workshop import open_workshop


def instrument():
    shop = open_workshop()
    scene, slab = shop.scene, shop.slab
    iron, steel, seal, oxide = shop.iron, shop.steel, shop.rubber, shop.oxide
    slab("Chassis shadow", 0, 0, 347, 273, 0, 6, 2, seal, 9)
    slab("Cast instrument body", 0.7, 0.6, 345.6, 271.8, 3, 6, 1.7, iron, 8)

    # Independent lips and gaskets let the glass sit visibly below the bridge.
    def window(name, x, y, w, h, mat):
        slab(name + " outer rim", x, y, w, h, 4.9, 3, 0.85, steel, 3)
        slab(
            name + " inner bevel",
            x + 1.35,
            y + 1.35,
            w - 2.7,
            h - 2.7,
            5.35,
            2.5,
            0.8,
            oxide,
            2.2,
        )
        slab(
            name + " seal",
            x + 2.45,
            y + 2.45,
            w - 4.9,
            h - 4.9,
            5.6,
            1.2,
            0.5,
            seal,
            1.5,
        )
        slab(name + " face", x + 3.6, y + 3.6, w - 7.2, h - 7.2, 5.7, 1, 0.38, mat, 1)

    window("Title glass", 10, 7, 327, 31, shop.glass)

    # An emissive, fine-grained star field stays fixed to the viewing surface.
    field = bpy.data.materials.new("Orbital glass | distant stars")
    field.use_nodes = True
    nt = field.node_tree
    coord = nt.nodes.new("ShaderNodeTexCoord")
    cells = nt.nodes.new("ShaderNodeTexVoronoi")
    cells.voronoi_dimensions = "2D"
    cells.inputs["Scale"].default_value = 0.23
    nt.links.new(coord.outputs["Object"], cells.inputs["Vector"])
    ramp = nt.nodes.new("ShaderNodeValToRGB")
    ramp.color_ramp.interpolation = "EASE"
    ramp.color_ramp.elements[0].color = (0.23, 0.30, 0.42, 1)
    ramp.color_ramp.elements[1].position = 0.047
    ramp.color_ramp.elements[1].color = (0.0025, 0.006, 0.009, 1)
    nt.links.new(cells.outputs["Distance"], ramp.inputs[0])
    emit = nt.nodes.new("ShaderNodeEmission")
    nt.links.new(ramp.outputs[0], emit.inputs[0])
    nt.links.new(emit.outputs[0], nt.nodes["Material Output"].inputs["Surface"])
    window("Orbital display", 8, 39, 331, 192, field)
    window("Fleet dock", 9, 233, 248, 31, seal)
    for i in range(9):
        slab("Dock fluting", 14, 238 + 2.55 * i, 237, 0.75, 5.94, 0.8, 0.3, oxide)
    slab("Switch carriage", 258, 231.8, 80, 32.5, 4.7, 3, 0.95, oxide, 3)
    slab("Switch socket", 261, 234.5, 71, 26.5, 5.2, 2.3, 0.85, seal, 2.4)
    for x in (2.2, 340.2):
        slab("Side runner", x, 9, 4.7, 254, 4.4, 3, 1.0, steel, 1.4)
        for y in (24, 126, 239):
            slab("Runner clamp", x - 0.95, y, 6.6, 6, 5.3, 2.6, 0.7, oxide, 1.0)
    for x in (7.5, 322):
        for y in (1.1, 265.8):
            slab("Corner clamp", x, y, 17.5, 6.1, 4.9, 3, 0.9, steel, 1.9)
            shop.screw(x + 8.75, y + 3, 4.92, 1.30)
    for x in (32, 230):
        slab("Lower edge rail", x, 266.6, 84, 3, 4.0, 2.4, 0.7, oxide, 0.8)
    shop.light("Bench strip", (-93, 72, 205), (120, -80, 0), 455000, 85, 425)
    shop.light("Return strip", (364, -265, 140), (200, -155, 0), 199000, 70, 325)
    bpy.ops.object.camera_add(location=(173.5, -136.5, 520), rotation=(0, 0, 0))
    scene.camera = bpy.context.object
    (
        scene.camera.data.type,
        scene.camera.data.ortho_scale,
        scene.camera.data.clip_end,
    ) = "ORTHO", 347, 700
    scene.render.resolution_x, scene.render.resolution_y = 1388, 1092
    scene.render.resolution_percentage = 100
    target = HERE.parents[1] / "crates/antares-app/assets/orbital-console.png"
    stage = target.with_suffix(".tmp.png")
    scene.render.filepath = str(stage)
    bpy.ops.render.render(write_still=True)
    stage.replace(target)


if __name__ == "__main__":
    instrument()
