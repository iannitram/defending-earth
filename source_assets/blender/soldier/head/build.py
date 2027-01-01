"""Builds the neutral H2 soldier head from MPFB2 CC0 data and saves model.blend.

Run from anywhere:
  blender -b --python "<full path>/build.py"
"""
import os
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import bpy

import head_lib as hl


def reset_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def main():
    reset_scene()
    coll = bpy.data.collections.new("head")
    bpy.context.scene.collection.children.link(coll)

    hl.build_head(
        values={},
        skin_tone=3,
        iris="brown",
        collection=coll,
        include_cap=True,
        cut_y_dm=4.55,
        name_prefix="head",
    )

    out_blend = os.path.join(HERE, "model.blend")
    bpy.ops.wm.save_as_mainfile(filepath=out_blend)
    print(f"Saved {out_blend}")


if __name__ == "__main__":
    main()
