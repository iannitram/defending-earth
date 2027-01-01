"""Opens model.blend and writes the Taker's (BROODER) check pictures into renders/.

  flatpak run org.blender.Blender -b --python "<full path>/render.py"

To draw only some pictures, name them after `--`, for example:
  ... render.py -- 03 07 12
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
PICTURES = [
    "01_front",
    "02_side",
    "03_threequarter",
    "04_aerial",
    "05_size",
    "06_night",
    "07_detail",
    "08_dead",
    "09_scout",
    "10_spit",
    "11_melt",
    "12_forms_row",
]


def wanted():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    if not args:
        return PICTURES, True
    if args == ["contact"]:
        return [], True
    return [p for p in PICTURES if any(p.startswith(a) for a in args)], True


def load_model():
    sl.reset_scene()
    blend_path = os.path.join(HERE, "model.blend")
    names = ["model", "scout", "spit", "melt", "dead"]
    with bpy.data.libraries.load(blend_path, link=False) as (src, dst):
        dst.collections = [n for n in names if n in src.collections]
    for c in dst.collections:
        bpy.context.scene.collection.children.link(c)
    return {n: bpy.data.collections[n] for n in names}


def path(name):
    return os.path.join(OUT, name + ".png")


def main():
    todo, sheet = wanted()
    cols = load_model()
    travel_root = bpy.data.objects[NAME]
    scout_root = bpy.data.objects["taker_scout"]
    spit_root = bpy.data.objects["taker_spit"]
    melt_root = bpy.data.objects["taker_melt"]
    dead_root = bpy.data.objects["dead_taker"]

    info = sl.thing(NAME)
    foot = info["footprint"]
    sl.make_ground(footprint=foot)

    def show_only(*active_names):
        for n, c in cols.items():
            c.hide_render = n not in active_names

    def drop(objs):
        for o in objs:
            bpy.data.objects.remove(o, do_unlink=True)

    sl.day_light()
    show_only("model")

    if "01_front" in todo:
        sl.cam_front([travel_root])
        sl.render(path("01_front"))

    if "02_side" in todo:
        sl.cam_side([travel_root])
        sl.render(path("02_side"))

    if "03_threequarter" in todo:
        sl.cam_threequarter([travel_root])
        sl.render(path("03_threequarter"))

    if "04_aerial" in todo:
        extra = [sl.footprint_outline(*foot)]
        sl.cam_aerial([travel_root])
        sl.render(path("04_aerial"))
        drop(extra)

    if "05_size" in todo:
        extra = [sl.add_soldier(0.0, 1.3), sl.scale_bar(0.0, -1.3, 1.0)]
        sl.cam_ortho_side([travel_root] + extra)
        sl.render(path("05_size"))
        drop(extra)

    if "06_night" in todo:
        show_only("melt")
        sl.night_light()
        sl.cam_threequarter([melt_root], elevation_deg=18.0, margin=1.18)
        sl.render(path("06_night"))
        sl.day_light()

    if "07_detail" in todo:
        show_only("spit")
        spit_core = bpy.data.objects["spit_core"]
        pt = spit_core.matrix_world.translation
        sl.cam_detail((pt.x, pt.y - 0.08, pt.z), 1.65, azimuth_deg=24.0, elevation_deg=8.0)
        sl.render(path("07_detail"))

    if "08_dead" in todo:
        show_only("dead")
        sl.cam_threequarter([dead_root], elevation_deg=35.0, margin=1.16)
        sl.render(path("08_dead"))

    if "09_scout" in todo:
        show_only("scout")
        sl.cam_threequarter([scout_root], elevation_deg=15.0, margin=1.18)
        sl.render(path("09_scout"))

    if "10_spit" in todo:
        show_only("spit")
        sl.cam_threequarter([spit_root], elevation_deg=18.0, margin=1.18)
        sl.render(path("10_spit"))

    if "11_melt" in todo:
        show_only("melt")
        sl.cam_threequarter([melt_root], elevation_deg=22.0, margin=1.18)
        sl.render(path("11_melt"))

    if "12_forms_row" in todo:
        roots = [travel_root, scout_root, spit_root, melt_root]
        saved = [r.location.copy() for r in roots]
        offsets = [-3.6, -1.2, 1.4, 4.0]
        show_only("model", "scout", "spit", "melt")
        for r, y_off in zip(roots, offsets):
            r.location.y = y_off
        bpy.context.view_layer.update()
        extra = [sl.add_soldier(0.0, -5.2), sl.scale_bar(0.0, -6.2, 1.0)]
        sl.cam_ortho_side(roots + extra, margin=1.12)
        sl.render(path("12_forms_row"))
        drop(extra)
        for r, loc in zip(roots, saved):
            r.location = loc
        bpy.context.view_layer.update()

    if sheet:
        sl.contact_sheet(
            [path(p) for p in PICTURES],
            os.path.join(OUT, "contact.png"),
            columns=4,
        )


if __name__ == "__main__":
    main()
