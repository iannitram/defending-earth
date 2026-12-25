"""Checks an exported skinned `.dem` against Blender's own posing of the same model.

    flatpak run org.blender.Blender -b file.blend --python check_skinning_in_blender.py -- \
        file.dem <collection> <armature object> <action>

The `.dem` must be a `--export <collection>` of this file made without `--decimate`. For a few frames
it poses the `.dem` with `read_dem.py`, lets Blender pose the original, and prints how far each
`.dem` corner is from Blender's nearest vertex. Exit code 1 if any is more than 10 mm off.
A few millimetres are expected where Blender uses more than four bones on a vertex: DEM1 holds four.
"""

import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

import bpy  # noqa: E402
import read_dem  # noqa: E402
from mathutils import kdtree  # noqa: E402

LIMIT_M = 0.010


def main() -> int:
    dem, collection, armature, action = sys.argv[sys.argv.index("--") + 1:]
    model = read_dem.parse(Path(dem).read_bytes())
    clip_index = [c.name for c in model.clips].index(action)
    frames = model.clips[clip_index].frame_count
    arm = bpy.data.objects[armature]
    arm.data.pose_position = "POSE"
    arm.animation_data.action = bpy.data.actions[action]
    start, count = model.lod0
    near = sorted(set(model.indices[start:start + count]))  # LOD1 is decimated, so it cannot match
    first = int(bpy.data.actions[action].frame_range[0])
    scene = bpy.context.scene
    assert scene.render.fps == 24, "this check compares whole 24 fps frames"
    worst = 0.0
    for f in sorted({0, frames // 4, frames // 2, frames - 1}):
        scene.frame_set(first + f)
        depsgraph = bpy.context.evaluated_depsgraph_get()
        points = []
        for obj in bpy.data.collections[collection].all_objects:
            if obj.type != "MESH" or obj.hide_render:
                continue
            ev = obj.evaluated_get(depsgraph)
            points += [ev.matrix_world @ v.co for v in ev.to_mesh().vertices]
            ev.to_mesh_clear()
        tree = kdtree.KDTree(len(points))
        for i, p in enumerate(points):
            tree.insert(p, i)
        tree.balance()
        # game (x, y, z) back to Blender (x, -z, y)
        posed = read_dem.skin(model, read_dem.clip_palette(model, clip_index, f / 24.0, True))
        off = sorted(tree.find((x, -z, y))[2] for x, y, z in (posed[i] for i in near))
        worst = max(worst, off[-1])
        low = min(p.z for p in points)
        print(f"check: frame {f}: Blender's lowest point {low:.3f} m; median {off[len(off) // 2] * 1000:.3f} mm, worst {off[-1] * 1000:.3f} mm,"
              f" {sum(d > 0.001 for d in off)} of {len(off)} corners over 1 mm")
    print(f"check: {'PASS' if worst <= LIMIT_M else 'FAIL'}: worst {worst * 1000:.3f} mm")
    return 0 if worst <= LIMIT_M else 1


try:
    code = main()
except Exception:
    import traceback

    traceback.print_exc()
    code = 1
sys.exit(code)
