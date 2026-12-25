"""Opens model.blend and writes the builder's check pictures into renders/.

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

import scale_lib as sl

NAME = "builder"
OUT = os.path.join(HERE, "renders")
FORMS = ["model", "travel", "cover", "taker", "dead"]
PICTURES = ["01_front", "02_side", "03_threequarter", "04_aerial", "05_size", "06_night",
            "07_detail", "08_dead", "09_travel", "10_make_cover", "11_build_taker", "12_forms_row"]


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
    foot = sl.thing(NAME)["footprint"]
    sl.make_ground(footprint=foot)

    def show(*names):
        for n, c in forms.items():
            c.hide_render = n not in names

    def meshes(name, skip=("pool",)):
        return [o for o in forms[name].objects
                if o.type == "MESH" and not any(s in o.name for s in skip)]

    def tops(name):
        return [o for o in forms[name].objects if o.parent is None]

    def drop(objs):
        for o in objs:
            bpy.data.objects.remove(o)

    sl.day_light()
    soldier = sl.add_soldier(2.6, 0.4)
    show("model")
    repair = meshes("model")
    if "01_front" in todo:
        sl.cam_front(repair + [soldier])
        sl.render(path("01_front"))
    if "02_side" in todo:
        soldier.location = (0.0, 2.7, 0.0)
        sl.cam_side(repair + [soldier])
        sl.render(path("02_side"))
        soldier.location = (2.6, 0.4, 0.0)
    if "03_threequarter" in todo:
        sl.cam_threequarter(repair + [soldier], elevation_deg=12.0)
        sl.render(path("03_threequarter"))
    if "04_aerial" in todo:
        extra = [sl.footprint_outline(*foot)]
        soldier.hide_render = True
        sl.cam_aerial(repair)
        sl.render(path("04_aerial"))
        soldier.hide_render = False
        drop(extra)
    if "05_size" in todo:
        soldier.location = (0.0, 2.7, 0.0)
        extra = [sl.scale_bar(0.0, -2.9, 1.0)]
        sl.cam_ortho_side(repair + [soldier] + extra)
        sl.render(path("05_size"))
        drop(extra)
        soldier.location = (2.6, 0.4, 0.0)
    if "07_detail" in todo:
        soldier.hide_render = True
        collar = bpy.data.objects["collar"]
        c = collar.matrix_world.translation
        sl.cam_detail((c.x, c.y, c.z - 0.32), 4.6, azimuth_deg=30.0, elevation_deg=24.0)
        sl.render(path("07_detail"))
        soldier.hide_render = False
    if "09_travel" in todo:
        show("travel")
        soldier.location = (1.6, 0.0, 0.0)
        sl.cam_threequarter(meshes("travel") + [soldier], elevation_deg=8.0)
        sl.render(path("09_travel"))
    if "10_make_cover" in todo:
        show("cover")
        soldier.location = (2.4, -1.9, 0.0)
        sl.cam_threequarter(meshes("cover") + [soldier], azimuth_deg=58.0, elevation_deg=14.0)
        sl.render(path("10_make_cover"))
    if "11_build_taker" in todo:
        show("taker")
        soldier.location = (2.2, 0.3, 0.0)
        sl.cam_threequarter(meshes("taker") + [soldier], elevation_deg=12.0)
        sl.render(path("11_build_taker"))
    if "08_dead" in todo:
        show("dead")
        soldier.hide_render = True
        extra = [sl.footprint_outline(*foot)]
        sl.cam_threequarter(meshes("dead"), elevation_deg=36.0, margin=1.2)
        sl.render(path("08_dead"))
        drop(extra)
        soldier.hide_render = False
    if "12_forms_row" in todo:
        show("model", "travel", "cover", "taker")
        offs = {"travel": 7.2, "model": 3.0, "cover": -2.2, "taker": -7.2}
        for n, dy in offs.items():
            for o in tops(n):
                o.location.y += dy
        soldier.location = (0.0, 9.2, 0.0)
        bar = sl.scale_bar(0.0, 9.8, 1.0)
        row = [o for n in offs for o in meshes(n)] + [soldier, bar]
        sl.cam_ortho_side(row, margin=1.06)
        bpy.context.scene.render.resolution_x = 2400
        sl.render(path("12_forms_row"))
        bpy.context.scene.render.resolution_x = 1600
        for n, dy in offs.items():
            for o in tops(n):
                o.location.y -= dy
        drop([bar])
    if "06_night" in todo:
        show("taker")
        sl.night_light()
        soldier.hide_render = True
        sl.cam_threequarter(meshes("taker", skip=()), elevation_deg=14.0, margin=1.1)
        sl.render(path("06_night"))
    sl.contact_sheet([path(p) for p in PICTURES if os.path.exists(path(p))],
                     os.path.join(OUT, "contact.png"), columns=4, cell_width=560)


main()
