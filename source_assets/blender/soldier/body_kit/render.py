"""Opens model.blend and writes the soldier's check pictures into renders/.

  flatpak run org.blender.Blender -b --python "<full path>/render.py"

To draw only some pictures, name them after `--`, for example
  ... render.py -- 03 07
The contact sheet is always rebuilt from the pictures that exist.
"""
import os
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.normpath(os.path.join(HERE, "..", "..", "..", "scale")))

import bpy
import bmesh
from mathutils import Matrix

import scale_lib as sl

NAME = "soldier"
OUT = os.path.join(HERE, "renders")
PICTURES = ["01_front", "02_side", "03_threequarter", "04_aerial", "05_size", "06_back",
            "07_detail", "08_aerial_squad"]


def wanted():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    if not args:
        return PICTURES
    return [p for p in PICTURES if any(p.startswith(a) for a in args)]


def path(name):
    return os.path.join(OUT, name + ".png")


def door_outline(x, y):
    """A door frame 1.0 m wide by 2.1 m tall, as a thin black outline."""
    w, h, t = sl.derived("door_width_m"), sl.derived("door_height_m"), 0.03
    bm = bmesh.new()
    for cx, cz, sx, sz in ((-w / 2, h / 2, t, h), (w / 2, h / 2, t, h), (0, h, w + t, t)):
        bmesh.ops.create_cube(bm, size=1.0, matrix=Matrix.Translation((x, y + cx, cz))
                              @ Matrix.Diagonal((t, sx if sx > t else t, sz, 1.0)))
    me = bpy.data.meshes.new("door_outline_mesh")
    bm.to_mesh(me)
    bm.free()
    me.materials.append(sl.new_material("door_black", "#0a0a0a", roughness=0.8)[0])
    ob = bpy.data.objects.new("door_outline", me)
    bpy.context.scene.collection.objects.link(ob)
    return ob


def main():
    todo = wanted()
    sl.reset_scene()
    with bpy.data.libraries.load(os.path.join(HERE, "model.blend"), link=False) as (src, dst):
        dst.collections = ["model"]
    model = dst.collections[0]
    bpy.context.scene.collection.children.link(model)
    root = bpy.data.objects[NAME]
    parts = [o for o in model.objects if o.type == "MESH"]
    sl.make_ground(footprint=(1, 1))
    sl.day_light()

    def drop(objs):
        for o in objs:
            bpy.data.objects.remove(o)

    if "01_front" in todo:
        sl.cam_front(parts)
        sl.render(path("01_front"))
    if "02_side" in todo:
        sl.cam_side(parts)
        sl.render(path("02_side"))
    if "03_threequarter" in todo:
        sl.cam_threequarter(parts)
        sl.render(path("03_threequarter"))
    if "06_back" in todo:
        sl._framed("cam_back", parts, 180.0, 0.0, 85.0, 1.18)
        sl.render(path("06_back"))
    if "07_detail" in todo:
        sl.cam_detail((0.0, -0.1, 1.22), 1.5, azimuth_deg=20.0, elevation_deg=6.0)
        sl.render(path("07_detail"))
    if "04_aerial" in todo:
        extra = [sl.footprint_outline(1, 1)]
        sl.cam_aerial(parts)
        sl.render(path("04_aerial"))
        drop(extra)
    if "05_size" in todo:
        stand = sl.add_soldier(0.0, 1.1)
        extra = [sl.scale_bar(0.0, -1.9, 1.0), door_outline(0.0, -1.1), stand]
        sl.cam_ortho_side(parts + extra)
        sl.render(path("05_size"))
        drop(extra)
    if "08_aerial_squad" in todo:
        # six copies in loose order on six squares
        spots = [(-2.0, -2.2, 12), (0.3, -2.6, -8), (2.4, -1.8, 20), (-2.6, 0.4, -15), (-0.2, 0.2, 5), (2.1, 1.0, -30)]
        root.location.x, root.location.y = root.location.x + spots[0][0], root.location.y + spots[0][1]
        copies = []
        import math
        for x, y, turn in spots[1:]:
            inst = bpy.data.objects.new("squad_copy", None)
            inst.instance_type = "COLLECTION"
            inst.instance_collection = model
            bpy.context.scene.collection.objects.link(inst)
            inst.location = (x - spots[0][0], y - spots[0][1], 0.0)
            inst.rotation_euler = (0, 0, math.radians(turn))
            copies.append(inst)
        sl.cam_aerial(None)
        sl.render(path("08_aerial_squad"))
        drop(copies)
    sl.contact_sheet([path(p) for p in PICTURES if os.path.exists(path(p))],
                     os.path.join(OUT, "contact.png"), columns=4, cell_width=560)


main()
