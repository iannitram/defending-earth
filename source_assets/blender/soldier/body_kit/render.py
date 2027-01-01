"""Opens model.blend and writes H1 soldier check pictures into renders/.

  blender -b --python "<full path>/render.py"

Outputs:
  01_front.png, 02_side.png, 03_threequarter.png
  04_aerial.png (with 1x1 footprint outline)
  05_size.png (beside reference soldier, 1 m scale bar, and 1.0 x 2.1 m door frame)
  06_back.png (straight from behind, azimuth 180 deg, day light)
  07_detail.png (chest, plate carrier, webbing, 3 mag pouches close-up)
  08_aerial_squad.png (6 copies in loose tactical order across adjacent 2.0 m squares)
  contact.png
"""
import math
import os
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
SCALE_DIR = os.path.normpath(os.path.join(HERE, "..", "..", "..", "scale"))
if SCALE_DIR not in sys.path:
    sys.path.insert(0, SCALE_DIR)

import bpy
from mathutils import Vector

import scale_lib as sl

NAME = "soldier"
OUT = os.path.join(HERE, "renders")
PICTURES = [
    "01_front",
    "02_side",
    "03_threequarter",
    "04_aerial",
    "05_size",
    "06_back",
    "07_detail",
    "08_aerial_squad",
]


def wanted():
    args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    if not args:
        return PICTURES, True
    return [p for p in PICTURES if any(p.startswith(a) for a in args)], True


def load_model():
    sl.reset_scene()
    path = os.path.join(HERE, "model.blend")
    with bpy.data.libraries.load(path, link=False) as (src, dst):
        dst.collections = ["model"]
    for c in dst.collections:
        bpy.context.scene.collection.children.link(c)
    return bpy.data.collections["model"]


def path(name):
    return os.path.join(OUT, name + ".png")


def _make_door_frame(x, y, width_m, height_m, thickness=0.04):
    mat, _ = sl.new_material("door_frame_mat", "#d8d4c8", roughness=0.7)
    objs = []

    def _bar(name, sx, sy, sz, lx, ly, lz):
        bpy.ops.mesh.primitive_cube_add(size=1.0)
        o = bpy.context.active_object
        o.name = name
        o.scale = (sx, sy, sz)
        o.location = (lx, ly, lz)
        o.data.materials.append(mat)
        objs.append(o)

    _bar("door_post_l", thickness, thickness, height_m, x, y - width_m * 0.5, height_m * 0.5)
    _bar("door_post_r", thickness, thickness, height_m, x, y + width_m * 0.5, height_m * 0.5)
    _bar("door_lintel", thickness, width_m + thickness, thickness, x, y, height_m)
    return objs


def _duplicate_hierarchy(root, offset, yaw_deg):
    created = []
    new_root = root.copy()
    new_root.location = root.location + Vector(offset)
    new_root.rotation_euler = (0.0, 0.0, math.radians(yaw_deg))
    bpy.context.scene.collection.objects.link(new_root)
    created.append(new_root)

    def _copy_children(src_parent, dst_parent):
        for ch in src_parent.children:
            nc = ch.copy()
            nc.parent = dst_parent
            bpy.context.scene.collection.objects.link(nc)
            created.append(nc)
            _copy_children(ch, nc)

    _copy_children(root, new_root)
    return created


def main():
    os.makedirs(OUT, exist_ok=True)
    todo, sheet = wanted()
    load_model()
    root = bpy.data.objects[NAME]
    info = sl.thing(NAME)
    foot = info["footprint"]
    sl.make_ground(footprint=foot)
    sl.day_light()

    def drop(objs):
        for o in objs:
            if o.name in bpy.data.objects:
                bpy.data.objects.remove(o, do_unlink=True)

    if "01_front" in todo:
        sl.cam_front([root])
        sl.render(path("01_front"))
    if "02_side" in todo:
        sl.cam_side([root])
        sl.render(path("02_side"))
    if "03_threequarter" in todo:
        sl.cam_threequarter([root])
        sl.render(path("03_threequarter"))
    if "04_aerial" in todo:
        extra = [sl.footprint_outline(*foot)]
        sl.cam_aerial([root])
        sl.render(path("04_aerial"))
        drop(extra)
    if "05_size" in todo:
        door_w = float(sl.derived("door_width_m"))
        door_h = float(sl.derived("door_height_m"))
        extra = [
            sl.add_soldier(0.0, 1.0),
            sl.scale_bar(0.0, -1.0, 1.0),
        ] + _make_door_frame(0.0, 2.25, door_w, door_h)
        sl.cam_ortho_side([root] + extra)
        sl.render(path("05_size"))
        drop(extra)
    if "06_back" in todo:
        sl._framed("cam_back", [root], 180.0, 0.0, 85.0, 1.18)
        sl.render(path("06_back"))
    if "07_detail" in todo:
        sl.cam_detail((0.0, -0.18, 1.24), 1.45)
        sl.render(path("07_detail"))
    if "08_aerial_squad" in todo:
        extra = []
        placements = [
            (2.0, -0.15, 14.0),
            (-2.0, 0.20, -18.0),
            (0.15, 2.0, 8.0),
            (2.10, 1.85, -12.0),
            (-1.90, 2.15, 22.0),
        ]
        for x, y, yaw in placements:
            extra.extend(_duplicate_hierarchy(root, (x, y, 0.0), yaw))
        for cx, cy in ((0.0, 0.0), (2.0, 0.0), (-2.0, 0.0), (0.0, 2.0), (2.0, 2.0), (-2.0, 2.0)):
            fp = sl.footprint_outline(1, 1)
            fp.location = (cx, cy, 0.002)
            extra.append(fp)
        sl.cam_aerial([root] + extra)
        sl.render(path("08_aerial_squad"))
        drop(extra)
    if sheet:
        sl.contact_sheet([path(p) for p in PICTURES if os.path.exists(path(p))], os.path.join(OUT, "contact.png"))


if __name__ == "__main__":
    main()
