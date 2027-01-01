"""Render script for C10_builder ("LATHE") — Blender 4.3.2.

Opens source_assets/blender/creatures/builder/model.blend and renders all
check views into renders/:
  01_front.png       Form 2 (Repair), front, day
  02_side.png        Form 2 (Repair), side, day
  03_threequarter.png Form 2 (Repair), three-quarter, day
  04_aerial.png      Form 2 (Repair), aerial with 2x2 footprint outline
  05_size.png        Form 2 (Repair), side with soldier stand-in and 1 m bar
  06_night.png       Form 4 (Build a taker), night lighting
  07_detail.png      Form 2 (Repair), close detail of core + collar + crowns
  08_dead.png        Wreck (dead), day, three-quarter elevation 35 deg
  09_travel.png      Form 1 (Travel), day, three-quarter
  10_make_cover.png  Form 3 (Make cover), day, three-quarter framing wall
  11_build_taker.png Form 4 (Build a taker), day, three-quarter framing pool
  12_forms_row.png   All four active forms in a row, ortho side + soldier + bar
  contact.png        4-column contact sheet of all renders

Run headless:
    blender --background --python source_assets/blender/creatures/builder/render.py
"""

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

SHEET = sl.thing("builder")
FOOTPRINT = tuple(SHEET["footprint"])                # (2, 2)
RENDERS_DIR = os.path.join(HERE, "renders")


def _show_only(names):
    """Set hide_render so only collections in `names` are visible."""
    allowed = set(names)
    for col in bpy.data.collections:
        col.hide_render = col.name not in allowed


def _remove_objects(objs):
    for obj in objs:
        if obj is not None and obj.name in bpy.data.objects:
            bpy.data.objects.remove(obj, do_unlink=True)


def _col_objects(col_name):
    col = bpy.data.collections.get(col_name)
    return list(col.objects) if col else []


def _get(name):
    return bpy.data.objects.get(name)


def main():
    blend_path = os.path.join(HERE, "model.blend")
    bpy.ops.wm.open_mainfile(filepath=blend_path)
    os.makedirs(RENDERS_DIR, exist_ok=True)

    # Make sure render engine settings use Cycles CPU safely
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    sc.cycles.samples = int(os.environ.get("DE_RENDER_SAMPLES", "48"))
    sc.render.resolution_x = 1280
    sc.render.resolution_y = 720
    sc.render.resolution_percentage = 100

    # Ground plane scaled for the 2x2 footprint
    sl.make_ground(size_m=60, footprint=FOOTPRINT)

    root_travel = _get("builder_travel")
    root_repair = _get("builder")
    root_cover = _get("builder_make_cover")
    root_bt = _get("builder_build_taker")
    root_dead = _get("dead_builder")

    prop_repair = _get("repair_workpiece")
    prop_wall = _get("make_cover_wall")
    prop_taker = _get("build_taker_target")
    prop_pool = _get("build_taker_glow_pool")

    paths = []

    def snap(fname):
        p = os.path.join(RENDERS_DIR, fname)
        sl.render(p)
        paths.append(p)
        return p

    # --- Form 2 (Repair / model) standard check pictures ---
    sl.day_light()
    _show_only(["model"])
    repair_objs = [o for o in (root_repair, prop_repair) if o]

    sl.cam_front(repair_objs)
    snap("01_front.png")

    sl.cam_side(repair_objs)
    snap("02_side.png")

    sl.cam_threequarter(repair_objs, elevation_deg=14.0)
    snap("03_threequarter.png")

    outline = sl.footprint_outline(FOOTPRINT[0] * sl.square(), FOOTPRINT[1] * sl.square())
    sl.cam_aerial(repair_objs)
    snap("04_aerial.png")
    _remove_objects([outline] if isinstance(outline, bpy.types.Object) else list(outline))

    soldier = sl.add_soldier(x=0.0, y=2.65)
    bar = sl.scale_bar(x=0.0, y=-2.50, length_m=1.0, axis="Y")
    size_objs = repair_objs + [soldier, bar]
    sl.cam_side(size_objs)
    snap("05_size.png")
    _remove_objects([soldier, bar])

    # --- 06_night.png: Form 4 (Build a taker) at night ---
    sl.night_light()
    _show_only(["build_taker"])
    bt_objs = [o for o in (root_bt, prop_taker, prop_pool) if o]
    sl.cam_threequarter(bt_objs, elevation_deg=20.0)
    snap("06_night.png")

    # --- 07_detail.png: close view of core + collar + blade crowns (Form 2) ---
    sl.day_light()
    _show_only(["model"])
    sl.cam_detail(Vector((0.0, 0.0, 0.88)), distance=1.55, lens=85.0, elevation_deg=14.0)
    snap("07_detail.png")

    # --- 08_dead.png: Wreck ---
    _show_only(["dead"])
    sl.cam_threequarter([root_dead], elevation_deg=35.0)
    snap("08_dead.png")

    # --- 09_travel.png: Form 1 (Travel) ---
    _show_only(["travel"])
    sl.cam_threequarter([root_travel], elevation_deg=14.0)
    snap("09_travel.png")

    # --- 10_make_cover.png: Form 3 (Make cover) ---
    _show_only(["make_cover"])
    cover_objs = [o for o in (root_cover, prop_wall) if o]
    sl.cam_threequarter(cover_objs, elevation_deg=18.0)
    snap("10_make_cover.png")

    # --- 11_build_taker.png: Form 4 (Build a taker), day ---
    _show_only(["build_taker"])
    sl.cam_threequarter(bt_objs, elevation_deg=20.0)
    snap("11_build_taker.png")

    # --- 12_forms_row.png: All 4 active forms in a row (ortho side along Y) ---
    _show_only(["travel", "model", "make_cover", "build_taker"])
    row_groups = [
        ([root_travel], -6.2),
        ([root_repair, prop_repair], -2.2),
        ([root_cover, prop_wall], 2.2),
        ([root_bt, prop_taker, prop_pool], 6.4),
    ]
    saved_locs = {}
    row_objs = []
    for grp, y_off in row_groups:
        for obj in grp:
            if obj is not None:
                saved_locs[obj.name] = obj.location.copy()
                obj.location.y += y_off
                row_objs.append(obj)

    soldier_row = sl.add_soldier(x=0.0, y=-8.4)
    bar_row = sl.scale_bar(x=0.0, y=8.8, length_m=1.0, axis="Y")
    row_objs.extend([soldier_row, bar_row])
    sl.cam_ortho_side(row_objs, margin=1.18)
    snap("12_forms_row.png")

    _remove_objects([soldier_row, bar_row])
    for name, loc in saved_locs.items():
        obj = _get(name)
        if obj is not None:
            obj.location = loc

    # --- contact.png: 4-column contact sheet ---
    sl.contact_sheet(paths, os.path.join(RENDERS_DIR, "contact.png"), columns=4)
    print(f"Rendered {len(paths)} check pictures + contact.png to {RENDERS_DIR}")


if __name__ == "__main__":
    main()
