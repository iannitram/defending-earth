"""Shared Blender rigging, vertex-skinning, and 24 Hz clip baking library (`rig_lib.py`).

Builds topological `<= 48`-bone Blender `ARMATURE` objects from either:
  1. Hierarchical joint-origin creature part trees (`rig_collection_and_export_dem`), or
  2. Anatomical human joint coordinates,
merges evaluated geometry into a single clean rigged mesh with 4-lane vertex groups and
optional organic joint-boundary smoothing, authors `24 Hz` procedural pose clips, and exports
validated `DEM1` v1 `.dem` binaries via `export_dem.py`.
"""

from __future__ import annotations

import math
from pathlib import Path
from typing import Dict, List, Optional, Sequence, Tuple

import bmesh
import bpy
from mathutils import Vector

import export_dem as ed

JOINT_KEYWORDS = (
    "root", "pelvis", "hip", "spine", "torso", "trunk", "body", "chest",
    "neck", "head", "jaw", "mandible", "mouth", "dome", "lobe", "core",
    "collar", "ring", "spike", "blade", "plate", "wing", "membrane",
    "shoulder", "clavicle", "arm", "upper_arm", "forearm", "elbow", "hand", "claw",
    "thigh", "leg", "shin", "knee", "meta", "ankle", "foot", "toe",
    "tail", "feeler", "tentacle", "thread", "sac", "gas", "crust", "cinder",
    "rifle", "gun", "weapon", "pack", "helmet",
)

RIGID_KEYWORDS = (
    "hardware", "plate", "ring", "core", "cube", "sphere", "collar", "spike",
    "blade", "dome", "lens", "plug", "rifle", "carbine", "weapon", "helmet", "kevlar", "crust",
)


def _priority_score(obj, depth: int) -> Tuple[int, int, str]:
    low = obj.name.lower()
    is_joint_empty = 1 if obj.type == "EMPTY" else 0
    has_children = 1 if len(obj.children) > 0 else 0
    kw_hit = 1 if any(k in low for k in JOINT_KEYWORDS) else 0
    return (-is_joint_empty * 4 - has_children * 2 - kw_hit * 2, depth, obj.name)


def select_articulated_bones(
    objs: Sequence[bpy.types.Object],
    max_bones: int = 40,
) -> Tuple[List[bpy.types.Object], Dict[str, str]]:
    """Selects up to `max_bones` (`<= 48`) objects in strict topological parent-before-child order
    and maps every object name in `objs` to its owning bone name."""
    max_bones = min(max_bones, ed.DEM_MAX_BONES)
    obj_set = set(objs)
    roots = sorted(
        [o for o in objs if o.parent is None or o.parent not in obj_set],
        key=lambda x: x.name,
    )

    topo: List[Tuple[bpy.types.Object, int]] = []
    visited = set()

    def walk(o, d: int):
        if o.name in visited:
            return
        visited.add(o.name)
        topo.append((o, d))
        for ch in sorted([c for c in o.children if c in obj_set], key=lambda x: x.name):
            walk(ch, d + 1)

    for r in roots:
        walk(r, 0)
    for o in sorted(objs, key=lambda x: x.name):
        walk(o, 0)

    if len(topo) <= max_bones:
        kept = {o.name for o, _ in topo}
    else:
        kept = {r.name for r in roots[:max_bones]}
        candidates = [(o, d) for o, d in topo if o.name not in kept]
        candidates.sort(key=lambda item: _priority_score(item[0], item[1]))
        for o, _ in candidates:
            if len(kept) >= max_bones:
                break
            kept.add(o.name)

    bone_objs = [o for o, _ in topo if o.name in kept]
    fallback_bone = bone_objs[0].name
    owner_map: Dict[str, str] = {}
    for o, _ in topo:
        cur = o
        chosen = fallback_bone
        while cur is not None and cur in obj_set:
            if cur.name in kept:
                chosen = cur.name
                break
            cur = cur.parent
        owner_map[o.name] = chosen

    return bone_objs, owner_map


def build_armature_from_specs(
    name: str,
    bone_specs: Sequence[Tuple[str, Optional[str], Tuple[float, float, float], Tuple[float, float, float]]],
    target_collection: bpy.types.Collection,
) -> bpy.types.Object:
    """Creates a Blender `ARMATURE` from `(bone_name, parent_name, head_xyz, tail_xyz)` specs."""
    arm_data = bpy.data.armatures.new(f"{name}_armature_data")
    arm_obj = bpy.data.objects.new(f"{name}_rig", arm_data)
    bpy.context.scene.collection.objects.link(arm_obj)
    bpy.context.view_layer.update()
    bpy.context.view_layer.objects.active = arm_obj
    arm_obj.select_set(True)
    bpy.ops.object.mode_set(mode="EDIT")

    for bn, _, h_xyz, t_xyz in bone_specs:
        eb = arm_data.edit_bones.new(bn)
        eb.head = h_xyz
        dx, dy, dz = t_xyz[0] - h_xyz[0], t_xyz[1] - h_xyz[1], t_xyz[2] - h_xyz[2]
        if dx * dx + dy * dy + dz * dz < 1e-4:
            eb.tail = (h_xyz[0], h_xyz[1], h_xyz[2] + 0.10)
        else:
            eb.tail = t_xyz

    for bn, pname, _, _ in bone_specs:
        if pname is not None and pname in arm_data.edit_bones:
            arm_data.edit_bones[bn].parent = arm_data.edit_bones[pname]
            arm_data.edit_bones[bn].use_connect = False

    bpy.ops.object.mode_set(mode="OBJECT")
    if arm_obj.name not in target_collection.objects:
        target_collection.objects.link(arm_obj)
    if arm_obj.name in bpy.context.scene.collection.objects and target_collection != bpy.context.scene.collection:
        bpy.context.scene.collection.objects.unlink(arm_obj)
    bpy.context.view_layer.update()
    return arm_obj


def build_combined_skinned_mesh(
    name: str,
    mesh_objs: Sequence[bpy.types.Object],
    bone_objs: Sequence[bpy.types.Object],
    owner_map: Dict[str, str],
    target_collection: bpy.types.Collection,
    joint_blend_radius: float = 0.08,
) -> Tuple[bpy.types.Object, bpy.types.Object]:
    """Builds a topological Blender `ARMATURE` + combined skinned `MESH` from `mesh_objs`."""
    bpy.context.view_layer.update()

    bone_name_set = {b.name for b in bone_objs}
    bone_names_ordered = [str(bo.name) for bo in bone_objs]
    bone_parent_map: Dict[str, Optional[str]] = {}
    bone_pivots: Dict[str, Vector] = {}
    bone_axes: Dict[str, Vector] = {}
    for bo in bone_objs:
        bn = str(bo.name)
        bone_pivots[bn] = bo.matrix_world.translation.copy()
        ax = bo.matrix_world.to_3x3() @ Vector((0.0, 0.0, 0.10))
        bone_axes[bn] = ax if ax.length >= 0.05 else Vector((0.0, 0.0, 0.10))
        cur = bo.parent
        p_name = None
        while cur is not None:
            if cur.name in bone_name_set:
                p_name = str(cur.name)
                break
            cur = cur.parent
        bone_parent_map[bn] = p_name

    children_of: Dict[str, List[str]] = {bn: [] for bn in bone_names_ordered}
    for bname, pname in bone_parent_map.items():
        if pname is not None and pname in children_of:
            children_of[pname].append(bname)

    bone_specs: List[Tuple[str, Optional[str], Tuple[float, float, float], Tuple[float, float, float]]] = []
    for bn in bone_names_ordered:
        head = bone_pivots[bn]
        ch_names = children_of[bn]
        if ch_names:
            avg_ch = sum((bone_pivots[c] for c in ch_names), Vector((0.0, 0.0, 0.0))) / float(len(ch_names))
            delta = avg_ch - head
            if delta.length < 0.05:
                delta = bone_axes[bn]
        else:
            delta = bone_axes[bn]
        tail = head + delta
        bone_specs.append((
            bn,
            bone_parent_map[bn],
            (float(head.x), float(head.y), float(head.z)),
            (float(tail.x), float(tail.y), float(tail.z)),
        ))

    mesh_obj_names = [str(mo.name) for mo in mesh_objs]
    arm_obj = build_armature_from_specs(name, bone_specs, target_collection)

    bpy.context.view_layer.update()
    dg = bpy.context.evaluated_depsgraph_get()
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")
    mat_list: List[bpy.types.Material] = []
    mat_index_map: Dict[str, int] = {}
    vert_weights: List[List[Tuple[str, float]]] = []

    def get_mat_idx(mat) -> int:
        key = mat.name if mat is not None else "__default__"
        if key not in mat_index_map:
            if mat is None:
                mat = bpy.data.materials.get("__rig_default__") or bpy.data.materials.new("__rig_default__")
            mat_index_map[key] = len(mat_list)
            mat_list.append(mat)
        return mat_index_map[key]

    for mo_name in mesh_obj_names:
        mo = bpy.data.objects.get(mo_name)
        if mo is None or mo.type not in {"MESH", "CURVE", "SURFACE", "META"}:
            continue
        if mo.hide_render:
            continue
        ev = mo.evaluated_get(dg)
        try:
            me = ev.to_mesh()
        except RuntimeError:
            continue
        if me is None or len(me.vertices) == 0 or len(me.polygons) == 0:
            if me is not None:
                ev.to_mesh_clear()
            continue

        mw = ev.matrix_world.copy()
        owner_bone = owner_map.get(mo_name, bone_names_ordered[0])
        parent_bone = bone_parent_map.get(owner_bone)
        pivot = bone_pivots[owner_bone]
        low_name = mo_name.lower()
        is_rigid = any(rk in low_name for rk in RIGID_KEYWORDS) or parent_bone is None or joint_blend_radius <= 1e-5

        src_uv = me.uv_layers.active.data if me.uv_layers.active else None
        local_mats = list(me.materials) if len(me.materials) > 0 else [None]
        slot_remap = [get_mat_idx(m) for m in local_mats]

        bm_verts = []
        for mv in me.vertices:
            pw = mw @ mv.co
            bv = bm.verts.new(pw)
            bm_verts.append(bv)
            if is_rigid:
                vert_weights.append([(owner_bone, 1.0)])
            else:
                d_piv = (pw - pivot).length
                if d_piv < joint_blend_radius and parent_bone is not None:
                    t = d_piv / joint_blend_radius
                    w_parent = 0.35 * (1.0 - t)
                    vert_weights.append([(owner_bone, 1.0 - w_parent), (parent_bone, w_parent)])
                else:
                    vert_weights.append([(owner_bone, 1.0)])

        for poly in me.polygons:
            p_verts = [bm_verts[vi] for vi in poly.vertices]
            try:
                bf = bm.faces.new(p_verts)
            except ValueError:
                continue
            bf.smooth = poly.use_smooth
            mi = poly.material_index if 0 <= poly.material_index < len(slot_remap) else 0
            bf.material_index = slot_remap[mi]
            if src_uv is not None:
                for lp, li in zip(bf.loops, poly.loop_indices):
                    lp[uv_layer].uv = src_uv[li].uv

        ev.to_mesh_clear()

    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    out_me = bpy.data.meshes.new(f"{name}_skinned_mesh")
    bm.to_mesh(out_me)
    bm.free()
    for m in mat_list:
        out_me.materials.append(m)

    skinned_obj = bpy.data.objects.new(f"{name}_skinned", out_me)
    target_collection.objects.link(skinned_obj)

    vgroups = {bn: skinned_obj.vertex_groups.new(name=bn) for bn in bone_names_ordered}
    for vi, pairs in enumerate(vert_weights):
        for bname, w in pairs:
            if w > 1e-5 and bname in vgroups:
                vgroups[bname].add([vi], float(w), "REPLACE")

    arm_mod = skinned_obj.modifiers.new("Armature", "ARMATURE")
    arm_mod.object = arm_obj
    arm_mod.use_vertex_groups = True
    bpy.context.view_layer.update()

    return arm_obj, skinned_obj


def _classify_bone_roles(bone_names: Sequence[str]) -> Dict[str, List[str]]:
    roles: Dict[str, List[str]] = {
        "root": [],
        "spine": [],
        "head": [],
        "leg_l": [],
        "leg_r": [],
        "arm_l": [],
        "arm_r": [],
        "wing_l": [],
        "wing_r": [],
        "plate": [],
        "ring": [],
        "tail": [],
    }
    for idx, bn in enumerate(bone_names):
        low = bn.lower()
        if idx == 0:
            roles["root"].append(bn)
            continue
        is_left = low.endswith("_l") or ".l" in low or "left" in low or "_l_" in low
        is_right = low.endswith("_r") or ".r" in low or "right" in low or "_r_" in low
        if any(k in low for k in ("wing", "membrane", "fin")):
            roles["wing_l" if is_left else ("wing_r" if is_right else "plate")].append(bn)
        elif any(k in low for k in ("thigh", "shin", "meta", "foot", "ankle", "knee", "leg", "blade")):
            if is_left:
                roles["leg_l"].append(bn)
            elif is_right:
                roles["leg_r"].append(bn)
            else:
                digits = [int(ch) for ch in low if ch.isdigit()]
                roles["leg_l" if (digits and digits[-1] % 2 == 0) else "leg_r"].append(bn)
        elif any(k in low for k in ("arm", "forearm", "hand", "claw", "shoulder", "clavicle", "rifle", "weapon")):
            roles["arm_l" if is_left else "arm_r"].append(bn)
        elif any(k in low for k in ("head", "neck", "jaw", "dome", "lobe", "helmet")):
            roles["head"].append(bn)
        elif any(k in low for k in ("ring", "collar")):
            roles["ring"].append(bn)
        elif any(k in low for k in ("plate", "crust", "shard", "petal")):
            roles["plate"].append(bn)
        elif any(k in low for k in ("tail", "feeler", "tentacle", "thread")):
            roles["tail"].append(bn)
        elif any(k in low for k in ("pelvis", "torso", "spine", "trunk", "chest", "sac", "body", "core")):
            roles["spine"].append(bn)
    return roles


def author_procedural_clips(
    arm_obj: bpy.types.Object,
    bone_names: Sequence[str],
    kind: str = "creature",
    floating: bool = False,
) -> List[ed.ClipRec]:
    """Authors `24 Hz` procedural animation clips on `arm_obj` and returns baked `DEM1` `ClipRec` records."""
    for pb in arm_obj.pose.bones:
        pb.rotation_mode = "XYZ"

    roles = _classify_bone_roles(bone_names)
    root_bn = bone_names[0]
    arm_mw = arm_obj.matrix_world.copy()
    rest_world_inv = [
        (arm_mw @ arm_obj.data.bones[bn].matrix_local).inverted_safe()
        for bn in bone_names
    ]

    if kind == "soldier":
        clip_defs = [
            ("idle", 24, True),
            ("run", 16, True),
            ("kneel", 14, False),
            ("aim", 12, False),
            ("hit", 10, False),
            ("death", 20, False),
        ]
    else:
        clip_defs = [
            ("idle", 24, True),
            ("move", 18, True),
            ("attack", 16, False),
            ("hit", 10, False),
            ("death", 20, False),
        ]

    baked_clips: List[ed.ClipRec] = []
    for cname, nframes, is_loop in clip_defs:
        frames_mats: List[Tuple[float, ...]] = []
        for fi in range(nframes):
            u = (fi / float(nframes)) if is_loop else (fi / float(max(1, nframes - 1)))
            ph = 2.0 * math.pi * u

            for pb in arm_obj.pose.bones:
                pb.location = (0.0, 0.0, 0.0)
                pb.rotation_euler = (0.0, 0.0, 0.0)
                pb.scale = (1.0, 1.0, 1.0)

            root_pb = arm_obj.pose.bones[root_bn]

            if cname == "idle":
                bob = (0.035 if floating else 0.012) * math.sin(ph)
                root_pb.location = (0.0, 0.0, bob)
                for si, bn in enumerate(roles["spine"]):
                    arm_obj.pose.bones[bn].rotation_euler = (0.025 * math.sin(ph + si * 0.4), 0.0, 0.015 * math.cos(ph))
                for bn in roles["head"]:
                    arm_obj.pose.bones[bn].rotation_euler = (-0.02 * math.sin(ph), 0.0, 0.035 * math.sin(ph))
                for ri, bn in enumerate(roles["ring"]):
                    arm_obj.pose.bones[bn].rotation_euler = (0.04 * math.sin(ph + ri), 0.04 * math.cos(ph), 0.12 * math.sin(ph))
                for pi, bn in enumerate(roles["plate"]):
                    arm_obj.pose.bones[bn].rotation_euler = (0.03 * math.sin(ph + pi * 0.5), 0.0, 0.0)
                for wi, bn in enumerate(roles["wing_l"]):
                    arm_obj.pose.bones[bn].rotation_euler = (0.0, -0.10 * math.sin(ph + wi * 0.3), 0.0)
                for wi, bn in enumerate(roles["wing_r"]):
                    arm_obj.pose.bones[bn].rotation_euler = (0.0, 0.10 * math.sin(ph + wi * 0.3), 0.0)

            elif cname in ("move", "run"):
                stride = 0.42 if cname == "run" else 0.32
                bob = (0.05 if floating else 0.03) * abs(math.sin(ph))
                root_pb.location = (0.0, 0.0, bob if not floating else 0.04 * math.sin(ph))
                root_pb.rotation_euler = (0.08 if cname == "run" else 0.05, 0.0, 0.03 * math.sin(ph))
                for li, bn in enumerate(roles["leg_l"]):
                    k = 0.65 if li > 0 else 1.0
                    arm_obj.pose.bones[bn].rotation_euler = (stride * k * math.sin(ph - li * 0.4), 0.0, 0.0)
                for li, bn in enumerate(roles["leg_r"]):
                    k = 0.65 if li > 0 else 1.0
                    arm_obj.pose.bones[bn].rotation_euler = (-stride * k * math.sin(ph - li * 0.4), 0.0, 0.0)
                for ai, bn in enumerate(roles["arm_l"]):
                    arm_obj.pose.bones[bn].rotation_euler = (-0.22 * math.sin(ph), 0.0, 0.0)
                for ai, bn in enumerate(roles["arm_r"]):
                    arm_obj.pose.bones[bn].rotation_euler = (0.22 * math.sin(ph), 0.0, 0.0)
                for wi, bn in enumerate(roles["wing_l"]):
                    arm_obj.pose.bones[bn].rotation_euler = (0.0, -0.28 * math.sin(ph), 0.0)
                for wi, bn in enumerate(roles["wing_r"]):
                    arm_obj.pose.bones[bn].rotation_euler = (0.0, 0.28 * math.sin(ph), 0.0)
                for ri, bn in enumerate(roles["ring"]):
                    arm_obj.pose.bones[bn].rotation_euler = (0.0, 0.0, ph if is_loop else u * 3.14)
                for ti, bn in enumerate(roles["tail"]):
                    arm_obj.pose.bones[bn].rotation_euler = (0.08 * math.sin(ph - ti * 0.5), 0.0, 0.14 * math.cos(ph - ti * 0.5))

            elif cname == "kneel":
                s = math.sin(0.5 * math.pi * min(1.0, u * 1.25))
                root_pb.location = (0.0, 0.0, -0.34 * s)
                for bn in roles["spine"][:1]:
                    arm_obj.pose.bones[bn].rotation_euler = (0.14 * s, 0.0, 0.0)
                for li, bn in enumerate(roles["leg_l"][:2]):
                    arm_obj.pose.bones[bn].rotation_euler = ((-0.75 if li == 0 else 1.15) * s, 0.0, 0.0)
                for li, bn in enumerate(roles["leg_r"][:2]):
                    arm_obj.pose.bones[bn].rotation_euler = ((0.25 if li == 0 else 1.35) * s, 0.0, 0.0)

            elif cname == "aim":
                s = math.sin(0.5 * math.pi * u)
                for bn in roles["spine"][:2]:
                    arm_obj.pose.bones[bn].rotation_euler = (0.04 * s, 0.0, -0.10 * s)
                for ai, bn in enumerate(roles["arm_l"][:2]):
                    arm_obj.pose.bones[bn].rotation_euler = ((0.22 if ai == 0 else 0.14) * s, 0.06 * s, 0.0)
                for ai, bn in enumerate(roles["arm_r"][:2]):
                    arm_obj.pose.bones[bn].rotation_euler = ((0.24 if ai == 0 else 0.16) * s, -0.06 * s, 0.0)
                for bn in roles["head"][:1]:
                    arm_obj.pose.bones[bn].rotation_euler = (-0.04 * s, 0.0, 0.14 * s)

            elif cname == "attack":
                if u < 0.35:
                    k = -0.5 * math.sin(math.pi * (u / 0.35))
                else:
                    k = math.sin(math.pi * ((u - 0.35) / 0.65))
                root_pb.location = (0.0, -0.14 * max(0.0, k), 0.03 * abs(k))
                for bn in roles["spine"][:2]:
                    arm_obj.pose.bones[bn].rotation_euler = (0.22 * k, 0.0, 0.0)
                for bn in roles["head"][:1]:
                    arm_obj.pose.bones[bn].rotation_euler = (0.18 * k, 0.0, 0.0)
                for bn in roles["arm_l"]:
                    arm_obj.pose.bones[bn].rotation_euler = (-0.55 * k, -0.12 * k, 0.0)
                for bn in roles["arm_r"]:
                    arm_obj.pose.bones[bn].rotation_euler = (-0.55 * k, 0.12 * k, 0.0)
                for pi, bn in enumerate(roles["plate"]):
                    arm_obj.pose.bones[bn].rotation_euler = (0.32 * k * (1 if pi % 2 == 0 else -1), 0.18 * k, 0.0)
                for ri, bn in enumerate(roles["ring"]):
                    arm_obj.pose.bones[bn].rotation_euler = (0.35 * k, -0.25 * k, 0.45 * k)

            elif cname == "hit":
                s = math.sin(math.pi * u) * (1.0 - 0.35 * u)
                root_pb.location = (0.0, 0.08 * s, 0.0)
                for bn in roles["spine"][:2]:
                    arm_obj.pose.bones[bn].rotation_euler = (-0.24 * s, 0.06 * s, 0.08 * s)
                for bn in roles["head"][:1]:
                    arm_obj.pose.bones[bn].rotation_euler = (-0.28 * s, 0.0, -0.10 * s)

            elif cname == "death":
                s = u * u * (3.0 - 2.0 * u)
                drop = -0.55 * s if not floating else -0.85 * s
                root_pb.location = (0.0, 0.12 * s, drop)
                root_pb.rotation_euler = (1.22 * s, 0.18 * s, 0.22 * s)
                for li, bn in enumerate(roles["leg_l"][:2]):
                    arm_obj.pose.bones[bn].rotation_euler = (-0.45 * s, 0.0, 0.15 * s)
                for li, bn in enumerate(roles["leg_r"][:2]):
                    arm_obj.pose.bones[bn].rotation_euler = (-0.35 * s, 0.0, -0.15 * s)
                for pi, bn in enumerate(roles["plate"]):
                    arm_obj.pose.bones[bn].rotation_euler = (0.40 * s, 0.20 * s * ((pi % 3) - 1), 0.0)

            bpy.context.view_layer.update()
            cur_arm_mw = arm_obj.matrix_world
            for bi, bn in enumerate(bone_names):
                pb = arm_obj.pose.bones[bn]
                m_pose = cur_arm_mw @ pb.matrix
                m_delta_bl = m_pose @ rest_world_inv[bi]
                frames_mats.append(ed.blender_to_game_mat3x4(m_delta_bl))

        baked_clips.append(ed.ClipRec(name=cname, frame_count=nframes, bone_frames=frames_mats))

    for pb in arm_obj.pose.bones:
        pb.location = (0.0, 0.0, 0.0)
        pb.rotation_euler = (0.0, 0.0, 0.0)
        pb.scale = (1.0, 1.0, 1.0)
    bpy.context.view_layer.update()
    return baked_clips


def rig_collection_and_export_dem(
    name: str,
    objs: Sequence[bpy.types.Object],
    out_dem_path: Path,
    footprint: Tuple[int, int],
    kind: str = "creature",
    floating: bool = False,
    max_bones: int = 40,
    joint_blend_radius: float = 0.08,
) -> Tuple[bpy.types.Object, bpy.types.Object, bytes]:
    """End-to-end helper: creates `<name>_rig` + `<name>_skinned` in a `rigged` collection,
    authors `24 Hz` procedural clips, and writes `<out_dem_path>` (`DEM1` v1)."""
    rig_coll = bpy.data.collections.get("rigged")
    if rig_coll is None:
        rig_coll = bpy.data.collections.new("rigged")
        bpy.context.scene.collection.children.link(rig_coll)

    bone_objs, owner_map = select_articulated_bones(objs, max_bones=max_bones)
    mesh_objs = [o for o in objs if o.type in {"MESH", "CURVE", "SURFACE", "META"}]
    arm_obj, skinned_obj = build_combined_skinned_mesh(
        name=name,
        mesh_objs=mesh_objs,
        bone_objs=bone_objs,
        owner_map=owner_map,
        target_collection=rig_coll,
        joint_blend_radius=joint_blend_radius,
    )
    bone_names = ed._topological_bone_order(arm_obj)
    clips = author_procedural_clips(arm_obj, bone_names, kind=kind, floating=floating)
    payload = ed.export_blender_object_to_dem(
        obj_name=skinned_obj.name,
        out_path=Path(out_dem_path),
        scale_id=name,
        footprint=footprint,
        armature_name=arm_obj.name,
        prebaked_clips=clips,
    )
    return arm_obj, skinned_obj, payload
