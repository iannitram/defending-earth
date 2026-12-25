"""Opens model.blend and writes the taker's check pictures into renders/.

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
from mathutils import Vector

import scale_lib as sl

NAME = "taker"
OUT = os.path.join(HERE, "renders")
FORMS = ["model", "scout", "spit", "melt", "dead"]
PICTURES = ["01_front", "02_side", "03_threequarter", "04_aerial", "05_size", "06_night",
            "07_detail", "08_dead", "09_scout", "10_spit", "11_melt", "12_forms_row"]


def wanted():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    if not args:
        return PICTURES
    return [p for p in PICTURES if any(p.startswith(a) for a in args)]


def load_model():
    sl.reset_scene()
    with bpy.data.libraries.load(os.path.join(HERE, "model.blend"), link=False) as (src, dst):
        dst.collections = list(FORMS)
    for c in dst.collections:
        bpy.context.scene.collection.children.link(c)
    return {n: bpy.data.collections[n] for n in FORMS}


def path(name):
    return os.path.join(OUT, name + ".png")


def main():
    todo = wanted()
    forms = load_model()
    info = sl.thing(NAME)
    foot = info["footprint"]
    sl.make_ground(footprint=foot)

    def show(*names):
        for n, c in forms.items():
            c.hide_render = n not in names

    def meshes(name, skip=()):
        return [o for o in forms[name].objects
                if o.type == "MESH" and not any(s in o.name for s in skip)]

    def tops(name):
        return [o for o in forms[name].objects if o.parent is None]

    def drop(objs):
        for o in objs:
            bpy.data.objects.remove(o)

    sl.day_light()
    soldier = sl.add_soldier(1.35, 0.0)
    show("model")
    travel = meshes("model")
    if "01_front" in todo:
        sl.cam_front(travel + [soldier])
        sl.render(path("01_front"))
    if "02_side" in todo:
        soldier.location = (0.0, 1.5, 0.0)
        sl.cam_side(travel + [soldier])
        sl.render(path("02_side"))
        soldier.location = (1.35, 0.0, 0.0)
    if "03_threequarter" in todo:
        sl.cam_threequarter(travel + [soldier])
        sl.render(path("03_threequarter"))
    if "04_aerial" in todo:
        extra = [sl.footprint_outline(*foot)]
        soldier.hide_render = True
        sl.cam_aerial(travel)
        sl.render(path("04_aerial"))
        soldier.hide_render = False
        drop(extra)
    if "05_size" in todo:
        soldier.location = (0.0, 1.5, 0.0)
        extra = [sl.scale_bar(0.0, -1.5, 1.0)]
        sl.cam_ortho_side(travel + [soldier] + extra)
        sl.render(path("05_size"))
        drop(extra)
        soldier.location = (1.35, 0.0, 0.0)
    if "09_scout" in todo:
        show("scout")
        soldier.location = (1.6, -0.6, 0.0)
        sl.cam_threequarter(meshes("scout") + [soldier], elevation_deg=26.0)
        sl.render(path("09_scout"))
        soldier.location = (1.35, 0.0, 0.0)
    if "10_spit" in todo:
        show("spit")
        sl.cam_threequarter(meshes("spit") + [soldier], azimuth_deg=22.0, elevation_deg=10.0)
        sl.render(path("10_spit"))
    if "07_detail" in todo:
        show("spit")
        soldier.hide_render = True
        core = bpy.data.objects["spit_core"]
        c = core.matrix_world.translation
        sl.cam_detail((c.x, c.y - 0.2, c.z - 0.1), 2.6, azimuth_deg=150.0, elevation_deg=14.0)
        sl.render(path("07_detail"))
        soldier.hide_render = False
    if "11_melt" in todo:
        show("melt")
        soldier.location = (1.7, 0.4, 0.0)
        sl.cam_threequarter(meshes("melt", skip=("pool",)) + [soldier], elevation_deg=16.0)
        sl.render(path("11_melt"))
        soldier.location = (1.35, 0.0, 0.0)
    if "08_dead" in todo:
        show("dead")
        soldier.hide_render = True
        extra = [sl.footprint_outline(*foot)]
        sl.cam_threequarter(meshes("dead"), elevation_deg=34.0, margin=1.25)
        sl.render(path("08_dead"))
        drop(extra)
        soldier.hide_render = False
    if "12_forms_row" in todo:
        show("model", "scout", "spit", "melt")
        offs = {"model": 4.4, "spit": 1.7, "melt": -1.3, "scout": -6.4}
        for n, dy in offs.items():
            for o in tops(n):
                o.location.y += dy
        soldier.location = (0.0, 6.0, 0.0)
        bar = sl.scale_bar(0.0, 6.6, 1.0)
        row = [o for n in offs for o in meshes(n, skip=("pool",))] + [soldier, bar]
        sl.cam_ortho_side(row, margin=1.08)
        bpy.context.scene.render.resolution_x = 2400
        bpy.context.scene.render.resolution_y = 900
        sl.render(path("12_forms_row"))
        bpy.context.scene.render.resolution_x = 1600
        for n, dy in offs.items():
            for o in tops(n):
                o.location.y -= dy
        drop([bar])
        soldier.location = (1.35, 0.0, 0.0)
    if "06_night" in todo:
        show("melt")
        sl.night_light()
        soldier.hide_render = True
        sl.cam_threequarter(meshes("melt", skip=("pool",)), elevation_deg=12.0, margin=1.25)
        sl.render(path("06_night"))
    sl.contact_sheet([path(p) for p in PICTURES if os.path.exists(path(p))],
                     os.path.join(OUT, "contact.png"), columns=4, cell_width=560)


main()
