#!/usr/bin/env python3
"""Defending Earth — DEM1 v1 compact binary model & animation exporter (`export_dem.py`).

Usable both inside Blender (`import bpy` guarded) to export triangulated LOD0/LOD1 meshes,
topological `<= 48`-bone armatures, and `24 Hz` `3x4` affine animation clips, and standalone
from Python 3 CLI (`--self-check`, `--write-sample <path.dem> [--skinned]`).

Wire layout matches `src/model.rs` byte-for-byte:
  - 96-byte little-endian `DEM1` v1 header
  - 32-byte `DemStaticVertex` or 40-byte `DemSkinnedVertex` records (`<= 60,000` vertices)
  - `u16` triangle index buffer (`LOD0` scene + `LOD1` shadow/far submesh slices)
  - Optional bone table (`1 B` signed parent + `48 B` `3x4` rest matrix per bone)
  - Optional `24 Hz` clip table (`24 B` ASCII name + `u16` frame_count + `u16` pad + `frame_count * bone_count` `3x4` matrices)
"""

from __future__ import annotations

import argparse
import math
import struct
import sys
from dataclasses import dataclass, field
from pathlib import Path
from typing import Dict, List, Optional, Sequence, Tuple

try:
    import bpy  # type: ignore
    from mathutils import Matrix  # type: ignore
except ImportError:
    bpy = None
    Matrix = None

DEM_MAGIC = b"DEM1"
DEM_VERSION = 1
DEM_HEADER_BYTES = 96
DEM_MAX_VERTS = 60_000
DEM_MAX_INDICES = 400_000
DEM_MAX_BONES = 48
DEM_ANIM_HZ = 24.0
DEM_FLAG_SKINNED = 0x0001

DEM_HEADER_PACK = struct.Struct("<4sIH2B32s6f4III2BH")
STATIC_VERT_PACK = struct.Struct("<3f4b2HBBH4BHH")
SKINNED_TAIL_PACK = struct.Struct("<4B4B")
MAT3X4_PACK = struct.Struct("<12f")
CLIP_HDR_PACK = struct.Struct("<24sHH")

assert DEM_HEADER_PACK.size == DEM_HEADER_BYTES, f"header size {DEM_HEADER_PACK.size} != 96"
assert STATIC_VERT_PACK.size == 32, f"static vertex size {STATIC_VERT_PACK.size} != 32"
assert STATIC_VERT_PACK.size + SKINNED_TAIL_PACK.size == 40


def quantize_normal(nx: float, ny: float, nz: float, handedness: int = 1) -> Tuple[int, int, int, int]:
    length = math.sqrt(nx * nx + ny * ny + nz * nz)
    if length > 1e-8:
        nx, ny, nz = nx / length, ny / length, nz / length
    else:
        nx, ny, nz = 0.0, 1.0, 0.0
    q = lambda v: max(-127, min(127, int(round(max(-1.0, min(1.0, v)) * 127.0))))
    h = max(-127, min(127, int(handedness)))
    return (q(nx), q(ny), q(nz), h)


def quantize_uv(u: float, v: float) -> Tuple[int, int]:
    q = lambda x: max(0, min(65535, int(round(max(0.0, min(1.0, x)) * 65535.0))))
    return (q(u), q(v))


def encode_ascii_fixed(text: str, size: int) -> bytes:
    raw = text.encode("ascii")
    if len(raw) > size or any(b < 0x20 or b > 0x7E for b in raw):
        raise ValueError(f"Invalid fixed ASCII ({size}B): {text!r}")
    return raw + b"\x00" * (size - len(raw))


def normalize_weights_u8(
    bone_weight_pairs: Sequence[Tuple[int, float]],
    bone_count: int,
) -> Tuple[Tuple[int, int, int, int], Tuple[int, int, int, int]]:
    """Quantizes up to 4 bone influences to normalized `u8` lanes summing to exact `255` (`252..=256`)."""
    merged: Dict[int, float] = {}
    for bi, w in bone_weight_pairs:
        if 0 <= bi < bone_count and math.isfinite(w) and w > 1e-6:
            merged[bi] = merged.get(bi, 0.0) + float(w)
    if not merged:
        return (0, 0, 0, 0), (255, 0, 0, 0)

    top = sorted(merged.items(), key=lambda kv: (-kv[1], kv[0]))[:4]
    total = sum(w for _, w in top)
    if total <= 1e-8:
        return (top[0][0], 0, 0, 0), (255, 0, 0, 0)

    raw_w = [max(0, min(255, int(round(255.0 * w / total)))) for _, w in top]
    # Keep only non-zero lanes so zero-weight lanes always have joint=0 cleanly
    active = [(bi, qw) for (bi, _), qw in zip(top, raw_w) if qw > 0]
    if not active:
        return (top[0][0], 0, 0, 0), (255, 0, 0, 0)

    diff = 255 - sum(qw for _, qw in active)
    active[0] = (active[0][0], max(1, min(255, active[0][1] + diff)))

    joints = [0, 0, 0, 0]
    weights = [0, 0, 0, 0]
    for lane, (bi, qw) in enumerate(active[:4]):
        joints[lane] = int(bi)
        weights[lane] = int(qw)
    return (joints[0], joints[1], joints[2], joints[3]), (weights[0], weights[1], weights[2], weights[3])


IDENTITY_3X4: Tuple[float, ...] = (
    1.0, 0.0, 0.0, 0.0,
    0.0, 1.0, 0.0, 0.0,
    0.0, 0.0, 1.0, 0.0,
)


@dataclass
class StaticVert:
    pos: Tuple[float, float, float]
    normal_i8: Tuple[int, int, int, int]
    uv: Tuple[int, int]
    ao: int = 255
    mat: int = 0
    tint_mask: int = 0
    color_rgba: Tuple[int, int, int, int] = (255, 255, 255, 255)
    emissive_gain_u16: int = 0
    reserved: int = 0

    def pack(self) -> bytes:
        return STATIC_VERT_PACK.pack(
            self.pos[0], self.pos[1], self.pos[2],
            self.normal_i8[0], self.normal_i8[1], self.normal_i8[2], self.normal_i8[3],
            self.uv[0], self.uv[1],
            self.ao & 0xFF,
            self.mat & 0xFF,
            self.tint_mask & 0xFFFF,
            self.color_rgba[0] & 0xFF,
            self.color_rgba[1] & 0xFF,
            self.color_rgba[2] & 0xFF,
            self.color_rgba[3] & 0xFF,
            self.emissive_gain_u16 & 0xFFFF,
            self.reserved & 0xFFFF,
        )


@dataclass
class SkinnedVert:
    base: StaticVert
    joints: Tuple[int, int, int, int] = (0, 0, 0, 0)
    weights: Tuple[int, int, int, int] = (255, 0, 0, 0)

    def pack(self) -> bytes:
        return self.base.pack() + SKINNED_TAIL_PACK.pack(*self.joints, *self.weights)


@dataclass
class BoneRec:
    parent: int = -1
    rest_matrix: Tuple[float, ...] = IDENTITY_3X4


@dataclass
class ClipRec:
    name: str
    frame_count: int
    bone_frames: List[Tuple[float, ...]] = field(default_factory=list)


@dataclass
class DemAsset:
    scale_id: str
    footprint: Tuple[int, int]
    aabb_min: Tuple[float, float, float]
    aabb_max: Tuple[float, float, float]
    skinned: bool
    static_verts: List[StaticVert] = field(default_factory=list)
    skinned_verts: List[SkinnedVert] = field(default_factory=list)
    indices: List[int] = field(default_factory=list)
    lod0: Tuple[int, int] = (0, 0)
    lod1: Tuple[int, int] = (0, 0)
    bones: List[BoneRec] = field(default_factory=list)
    clips: List[ClipRec] = field(default_factory=list)

    def to_bytes(self) -> bytes:
        vcount = len(self.skinned_verts) if self.skinned else len(self.static_verts)
        if vcount > DEM_MAX_VERTS:
            raise ValueError(f"vertex_count {vcount} exceeds DEM_MAX_VERTS={DEM_MAX_VERTS}")
        if len(self.indices) > DEM_MAX_INDICES or len(self.indices) % 3 != 0:
            raise ValueError(f"invalid index buffer length {len(self.indices)}")
        if len(self.bones) > DEM_MAX_BONES:
            raise ValueError(f"bone_count {len(self.bones)} exceeds DEM_MAX_BONES={DEM_MAX_BONES}")
        for idx in self.indices:
            if idx < 0 or idx >= vcount:
                raise ValueError(f"triangle index {idx} out of range 0..{vcount}")

        flags = DEM_FLAG_SKINNED if self.skinned else 0
        hdr = DEM_HEADER_PACK.pack(
            DEM_MAGIC,
            DEM_VERSION,
            flags,
            self.footprint[0],
            self.footprint[1],
            encode_ascii_fixed(self.scale_id, 32),
            self.aabb_min[0], self.aabb_min[1], self.aabb_min[2],
            self.aabb_max[0], self.aabb_max[1], self.aabb_max[2],
            self.lod0[0], self.lod0[1],
            self.lod1[0], self.lod1[1],
            vcount,
            len(self.indices),
            len(self.bones),
            len(self.clips),
            0,
        )
        chunks = [hdr]
        if self.skinned:
            for sv in self.skinned_verts:
                chunks.append(sv.pack())
        else:
            for v in self.static_verts:
                chunks.append(v.pack())

        if self.indices:
            chunks.append(struct.pack(f"<{len(self.indices)}H", *self.indices))

        for b in self.bones:
            chunks.append(struct.pack("<b", b.parent))
            chunks.append(MAT3X4_PACK.pack(*b.rest_matrix))

        for c in self.clips:
            expected = c.frame_count * len(self.bones)
            if len(c.bone_frames) != expected:
                raise ValueError(f"clip {c.name!r} has {len(c.bone_frames)} mats, expected {expected}")
            chunks.append(CLIP_HDR_PACK.pack(encode_ascii_fixed(c.name, 24), c.frame_count, 0))
            for m in c.bone_frames:
                chunks.append(MAT3X4_PACK.pack(*m))

        return b"".join(chunks)


def _lin_to_srgb_u8(c: float) -> int:
    c = max(0.0, min(1.0, float(c)))
    s = 12.92 * c if c <= 0.0031308 else 1.055 * (c ** (1.0 / 2.4)) - 0.055
    return max(0, min(255, int(round(s * 255.0))))


def _extract_blender_material_props(mat) -> Tuple[Tuple[int, int, int, int], int, int]:
    """Extracts `(srgb_rgba_u8, mat_id, emissive_gain_u16)` from a Blender Principled BSDF material."""
    if mat is None:
        return (196, 196, 196, 255), 0, 0
    rgb_lin = [0.5, 0.5, 0.5]
    metallic = 0.0
    roughness = 0.7
    em_col = [0.0, 0.0, 0.0]
    em_str = 0.0

    if getattr(mat, "use_nodes", False) and mat.node_tree is not None:
        bsdf = next((n for n in mat.node_tree.nodes if n.bl_idname == "ShaderNodeBsdfPrincipled"), None)
        if bsdf is not None:
            bc = bsdf.inputs.get("Base Color")
            if bc is not None:
                if bc.is_linked and bc.links:
                    from_node = bc.links[0].from_node
                    if from_node.bl_idname == "ShaderNodeMix":
                        ia = next((s for s in from_node.inputs if s.name == "A" and s.type == "RGBA"), None)
                        ib = next((s for s in from_node.inputs if s.name == "B" and s.type == "RGBA"), None)
                        if ia is not None and ib is not None and not ia.is_linked and not ib.is_linked:
                            rgb_lin = [0.5 * (ia.default_value[k] + ib.default_value[k]) for k in range(3)]
                        elif ib is not None and not ib.is_linked:
                            rgb_lin = [ib.default_value[k] for k in range(3)]
                    else:
                        rgb_lin = [bc.default_value[0], bc.default_value[1], bc.default_value[2]]
                else:
                    rgb_lin = [bc.default_value[0], bc.default_value[1], bc.default_value[2]]
            if "Metallic" in bsdf.inputs and not bsdf.inputs["Metallic"].is_linked:
                metallic = float(bsdf.inputs["Metallic"].default_value)
            if "Roughness" in bsdf.inputs and not bsdf.inputs["Roughness"].is_linked:
                roughness = float(bsdf.inputs["Roughness"].default_value)
            if "Emission Color" in bsdf.inputs:
                ec = bsdf.inputs["Emission Color"].default_value
                em_col = [float(ec[0]), float(ec[1]), float(ec[2])]
            if "Emission Strength" in bsdf.inputs:
                es = bsdf.inputs["Emission Strength"]
                em_str = 1.25 if es.is_linked else float(es.default_value)
    else:
        dc = getattr(mat, "diffuse_color", (0.5, 0.5, 0.5, 1.0))
        rgb_lin = [float(dc[0]), float(dc[1]), float(dc[2])]

    gain_u16 = 0
    if em_str > 0.05 and max(em_col) > 0.01:
        rgb_lin = [max(rgb_lin[k], em_col[k]) for k in range(3)]
        gain_u16 = max(32, min(4096, int(round(min(16.0, em_str) * 256.0))))

    rgba = (_lin_to_srgb_u8(rgb_lin[0]), _lin_to_srgb_u8(rgb_lin[1]), _lin_to_srgb_u8(rgb_lin[2]), 255)
    mat_id = 2 if metallic >= 0.5 else (1 if roughness <= 0.42 else 0)
    return rgba, mat_id, gain_u16


def blender_to_game_mat3x4(m_bl: "Matrix") -> Tuple[float, ...]:
    """Conjugates a Blender Z-up (`-Y` forward) 4x4 affine transform into game Y-up (`+Z` forward) `3x4`."""
    c_mat = Matrix((
        (1.0, 0.0, 0.0, 0.0),
        (0.0, 0.0, 1.0, 0.0),
        (0.0, -1.0, 0.0, 0.0),
        (0.0, 0.0, 0.0, 1.0),
    ))
    c_inv = Matrix((
        (1.0, 0.0, 0.0, 0.0),
        (0.0, 0.0, -1.0, 0.0),
        (0.0, 1.0, 0.0, 0.0),
        (0.0, 0.0, 0.0, 1.0),
    ))
    g = c_mat @ m_bl @ c_inv
    return (
        float(g[0][0]), float(g[0][1]), float(g[0][2]), float(g[0][3]),
        float(g[1][0]), float(g[1][1]), float(g[1][2]), float(g[1][3]),
        float(g[2][0]), float(g[2][1]), float(g[2][2]), float(g[2][3]),
    )


def _topological_bone_order(arm_obj) -> List[str]:
    """Returns armature bone names in strict parent-before-child topological DAG order (`<= 48`)."""
    bones = list(arm_obj.data.bones)
    ordered: List[str] = []
    visited = set()

    def visit(b):
        if b.name in visited:
            return
        if b.parent is not None:
            visit(b.parent)
        visited.add(b.name)
        ordered.append(b.name)

    for b in bones:
        if b.parent is None:
            visit(b)
    for b in bones:
        visit(b)
    if len(ordered) > DEM_MAX_BONES:
        raise ValueError(f"Armature {arm_obj.name!r} has {len(ordered)} bones > DEM_MAX_BONES={DEM_MAX_BONES}")
    return ordered


def _collect_indexed_mesh(
    eval_obj,
    world_xf: "Matrix",
    bone_name_to_idx: Optional[Dict[str, int]],
    orig_vgroups,
    base_vert_offset: int = 0,
) -> Tuple[List[StaticVert], List[SkinnedVert], List[int], List[float], List[float], List[float]]:
    """Extracts deduplicated indexed vertices (with optional 4-lane bone weights) from an evaluated object."""
    mesh = eval_obj.to_mesh()
    mesh.calc_loop_triangles()
    uv_layer = mesh.uv_layers.active.data if mesh.uv_layers.active else None

    mat_cache: Dict[int, Tuple[Tuple[int, int, int, int], int, int]] = {}
    for mi, slot_mat in enumerate(mesh.materials):
        mat_cache[mi] = _extract_blender_material_props(slot_mat)
    if not mat_cache:
        mat_cache[0] = ((196, 196, 196, 255), 0, 0)

    vg_idx_to_bone: Dict[int, int] = {}
    bone_count = len(bone_name_to_idx) if bone_name_to_idx else 0
    if bone_name_to_idx and orig_vgroups is not None:
        for vg in orig_vgroups:
            if vg.name in bone_name_to_idx:
                vg_idx_to_bone[vg.index] = bone_name_to_idx[vg.name]

    vert_skin_cache: Dict[int, Tuple[Tuple[int, int, int, int], Tuple[int, int, int, int]]] = {}
    if bone_count > 0:
        for vi, mv in enumerate(mesh.vertices):
            pairs = [(vg_idx_to_bone[g.group], float(g.weight)) for g in mv.groups if g.group in vg_idx_to_bone]
            vert_skin_cache[vi] = normalize_weights_u8(pairs, bone_count)

    rot_xf = world_xf.to_3x3()
    sverts_static: List[StaticVert] = []
    sverts_skinned: List[SkinnedVert] = []
    indices: List[int] = []
    dedup: Dict[Tuple, int] = {}
    xs: List[float] = []
    ys: List[float] = []
    zs: List[float] = []

    for tri in mesh.loop_triangles:
        rgba, mat_id, gain = mat_cache.get(tri.material_index, mat_cache[0])
        for li in tri.loops:
            loop = mesh.loops[li]
            vi = loop.vertex_index
            co_w = world_xf @ mesh.vertices[vi].co
            no_w = (rot_xf @ loop.normal).normalized()
            px, py, pz = float(co_w.x), float(co_w.z), float(-co_w.y)
            nx, ny, nz = float(no_w.x), float(no_w.z), float(-no_w.y)
            qn = quantize_normal(nx, ny, nz, 1)
            u, v = (float(uv_layer[li].uv.x), float(uv_layer[li].uv.y)) if uv_layer else (0.0, 0.0)
            quv = quantize_uv(u, v)
            key = (vi, qn, quv, mat_id, rgba, gain)
            idx = dedup.get(key)
            if idx is None:
                idx = base_vert_offset + (len(sverts_skinned) if bone_count > 0 else len(sverts_static))
                dedup[key] = idx
                xs.append(px)
                ys.append(py)
                zs.append(pz)
                sv_base = StaticVert(
                    pos=(px, py, pz),
                    normal_i8=qn,
                    uv=quv,
                    ao=240,
                    mat=mat_id,
                    tint_mask=0,
                    color_rgba=rgba,
                    emissive_gain_u16=gain,
                )
                if bone_count > 0:
                    j4, w4 = vert_skin_cache.get(vi, ((0, 0, 0, 0), (255, 0, 0, 0)))
                    sverts_skinned.append(SkinnedVert(base=sv_base, joints=j4, weights=w4))
                else:
                    sverts_static.append(sv_base)
            indices.append(idx)

    eval_obj.to_mesh_clear()
    return sverts_static, sverts_skinned, indices, xs, ys, zs


def bake_armature_clips(
    arm_obj,
    bone_names: Sequence[str],
    clip_specs: Sequence[Tuple[str, int, int]],
) -> List[ClipRec]:
    """Samples `24 Hz` pose frames across `(clip_name, frame_start, frame_count)`."""
    if bpy is None:
        raise RuntimeError("Blender bpy required")
    sc = bpy.context.scene
    arm_mw = arm_obj.matrix_world.copy()
    rest_world_inv: List[Matrix] = [
        (arm_mw @ arm_obj.data.bones[bname].matrix_local).inverted_safe()
        for bname in bone_names
    ]

    clips: List[ClipRec] = []
    saved_frame = sc.frame_current
    for cname, f_start, f_count in clip_specs:
        frames: List[Tuple[float, ...]] = []
        for fi in range(f_count):
            sc.frame_set(f_start + fi)
            bpy.context.view_layer.update()
            cur_arm_mw = arm_obj.matrix_world
            for bi, bname in enumerate(bone_names):
                pb = arm_obj.pose.bones[bname]
                m_pose = cur_arm_mw @ pb.matrix
                m_delta_bl = m_pose @ rest_world_inv[bi]
                frames.append(blender_to_game_mat3x4(m_delta_bl))
        clips.append(ClipRec(name=cname, frame_count=f_count, bone_frames=frames))
    sc.frame_set(saved_frame)
    bpy.context.view_layer.update()
    return clips


def export_blender_object_to_dem(
    obj_name: str,
    out_path: Path,
    scale_id: str,
    footprint: Tuple[int, int] = (1, 1),
    lod1_obj_name: Optional[str] = None,
    armature_name: Optional[str] = None,
    clip_specs: Optional[Sequence[Tuple[str, int, int]]] = None,
    prebaked_clips: Optional[List[ClipRec]] = None,
) -> bytes:
    """Exports a Blender mesh object (with optional Armature skinning, LOD1, and 24 Hz clips) into `DEM1` v1."""
    if bpy is None:
        raise RuntimeError("Blender `bpy` module is not available; use --write-sample or run inside Blender.")
    obj = bpy.data.objects[obj_name]
    arm_obj = bpy.data.objects[armature_name] if armature_name and armature_name in bpy.data.objects else None
    if arm_obj is None:
        for mod in obj.modifiers:
            if mod.type == "ARMATURE" and mod.object is not None:
                arm_obj = mod.object
                break

    bones: List[BoneRec] = []
    bone_name_to_idx: Optional[Dict[str, int]] = None
    bone_names: List[str] = []
    arm_mod_states: List[Tuple[object, bool, bool]] = []
    if arm_obj is not None:
        bone_names = _topological_bone_order(arm_obj)
        bone_name_to_idx = {bn: i for i, bn in enumerate(bone_names)}
        for bn in bone_names:
            b = arm_obj.data.bones[bn]
            p_idx = bone_name_to_idx[b.parent.name] if b.parent is not None else -1
            bones.append(BoneRec(parent=p_idx, rest_matrix=IDENTITY_3X4))
        for target_o in [obj] + ([bpy.data.objects[lod1_obj_name]] if lod1_obj_name and lod1_obj_name in bpy.data.objects else []):
            for mod in target_o.modifiers:
                if mod.type == "ARMATURE":
                    arm_mod_states.append((mod, mod.show_viewport, mod.show_render))
                    mod.show_viewport = False
                    mod.show_render = False

    bpy.context.view_layer.update()
    depsgraph = bpy.context.evaluated_depsgraph_get()
    eval_obj = obj.evaluated_get(depsgraph)

    static_v, skinned_v, indices, xs, ys, zs = _collect_indexed_mesh(
        eval_obj, obj.matrix_world.copy(), bone_name_to_idx, obj.vertex_groups, base_vert_offset=0
    )

    lod0_count = len(indices)
    vcount_now = len(skinned_v) if bone_name_to_idx else len(static_v)

    if lod1_obj_name and lod1_obj_name in bpy.data.objects:
        lod1_obj = bpy.data.objects[lod1_obj_name]
        lod1_eval = lod1_obj.evaluated_get(depsgraph)
        lod1_start = len(indices)
        sv1, skv1, idx1, _, _, _ = _collect_indexed_mesh(
            lod1_eval, lod1_obj.matrix_world.copy(), bone_name_to_idx, lod1_obj.vertex_groups, base_vert_offset=vcount_now
        )
        if vcount_now + (len(skv1) if bone_name_to_idx else len(sv1)) <= DEM_MAX_VERTS and len(idx1) <= lod0_count:
            static_v.extend(sv1)
            skinned_v.extend(skv1)
            indices.extend(idx1)
            lod1_range = (lod1_start, len(idx1))
        else:
            tri_total = lod0_count // 3
            lod1_start = len(indices)
            for ti in range(0, tri_total, 2):
                indices.extend(indices[ti * 3 : ti * 3 + 3])
            lod1_range = (lod1_start, len(indices) - lod1_start)
    else:
        tri_total = lod0_count // 3
        if tri_total >= 4:
            lod1_start = len(indices)
            for ti in range(0, tri_total, 2):
                indices.extend(indices[ti * 3 : ti * 3 + 3])
            lod1_range = (lod1_start, len(indices) - lod1_start)
        else:
            lod1_range = (0, lod0_count)

    for mod, svp, srn in arm_mod_states:
        mod.show_viewport = svp
        mod.show_render = srn
    bpy.context.view_layer.update()

    clips: List[ClipRec] = []
    if prebaked_clips is not None:
        clips = list(prebaked_clips)
    elif arm_obj is not None and clip_specs:
        clips = bake_armature_clips(arm_obj, bone_names, clip_specs)

    is_skinned = arm_obj is not None and len(bones) > 0
    asset = DemAsset(
        scale_id=scale_id,
        footprint=footprint,
        aabb_min=(min(xs, default=0.0), min(ys, default=0.0), min(zs, default=0.0)),
        aabb_max=(max(xs, default=0.0), max(ys, default=0.0), max(zs, default=0.0)),
        skinned=is_skinned,
        static_verts=[] if is_skinned else static_v,
        skinned_verts=skinned_v if is_skinned else [],
        indices=indices,
        lod0=(0, lod0_count),
        lod1=lod1_range,
        bones=bones,
        clips=clips,
    )
    payload = asset.to_bytes()
    out_path = Path(out_path)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_bytes(payload)
    return payload


def _box_vertices_and_indices(
    hx: float,
    height: float,
    hz: float,
    color_rgba: Tuple[int, int, int, int],
    mat: int = 1,
    glow_top: int = 0,
) -> Tuple[List[StaticVert], List[int]]:
    faces = [
        ((0.0, 0.0, 1.0), [(-hx, 0.0, hz), (hx, 0.0, hz), (hx, height, hz), (-hx, height, hz)]),
        ((0.0, 0.0, -1.0), [(hx, 0.0, -hz), (-hx, 0.0, -hz), (-hx, height, -hz), (hx, height, -hz)]),
        ((1.0, 0.0, 0.0), [(hx, 0.0, hz), (hx, 0.0, -hz), (hx, height, -hz), (hx, height, hz)]),
        ((-1.0, 0.0, -1.0)[0:1] + (0.0, 0.0), [(-hx, 0.0, -hz), (-hx, 0.0, hz), (-hx, height, hz), (-hx, height, -hz)]),
        ((0.0, 1.0, 0.0), [(-hx, height, hz), (hx, height, hz), (hx, height, -hz), (-hx, height, -hz)]),
        ((0.0, -1.0, 0.0), [(-hx, 0.0, -hz), (hx, 0.0, -hz), (hx, 0.0, hz), (-hx, 0.0, hz)]),
    ]
    uvs = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
    verts: List[StaticVert] = []
    lod0_idx: List[int] = []
    for fi, (nrm, corners) in enumerate(faces):
        base_i = len(verts)
        qn = quantize_normal(*nrm, 1)
        gain = glow_top if fi == 4 else 0
        for ci, pos in enumerate(corners):
            verts.append(
                StaticVert(
                    pos=pos,
                    normal_i8=qn,
                    uv=quantize_uv(*uvs[ci]),
                    ao=235,
                    mat=mat,
                    tint_mask=1,
                    color_rgba=color_rgba,
                    emissive_gain_u16=gain,
                )
            )
        lod0_idx.extend([base_i, base_i + 1, base_i + 2, base_i, base_i + 2, base_i + 3])
    lod1_idx = lod0_idx[:18]
    return verts, lod0_idx + lod1_idx


def build_sample_static_cinder() -> DemAsset:
    s = 0.60
    h = s * 0.5
    verts, indices = _box_vertices_and_indices(
        h, s, h, color_rgba=(168, 196, 58, 255), mat=1, glow_top=384
    )
    return DemAsset(
        scale_id="cinder",
        footprint=(1, 1),
        aabb_min=(-h, 0.0, -h),
        aabb_max=(h, s, h),
        skinned=False,
        static_verts=verts,
        indices=indices,
        lod0=(0, 36),
        lod1=(36, 18),
    )


def build_sample_skinned_tender() -> DemAsset:
    verts, indices = _box_vertices_and_indices(
        0.30, 1.10, 0.30, color_rgba=(186, 198, 152, 255), mat=2, glow_top=320
    )
    sverts: List[SkinnedVert] = []
    for v in verts:
        upper = 1.0 if v.pos[1] > 0.55 else 0.0
        w1 = int(round(upper * 200.0))
        w0 = 255 - w1
        sverts.append(SkinnedVert(base=v, joints=(0, 1, 0, 0), weights=(w0, w1, 0, 0)))

    bones = [BoneRec(parent=-1, rest_matrix=IDENTITY_3X4), BoneRec(parent=0, rest_matrix=IDENTITY_3X4)]
    frames: List[Tuple[float, ...]] = []
    for f in range(6):
        bob = 0.03 * math.sin(2.0 * math.pi * f / 6.0)
        frames.append(IDENTITY_3X4)
        frames.append((
            1.0, 0.0, 0.0, 0.0,
            0.0, 1.0, 0.0, bob,
            0.0, 0.0, 1.0, 0.0,
        ))
    clip = ClipRec(name="idle", frame_count=6, bone_frames=frames)
    return DemAsset(
        scale_id="tender",
        footprint=(1, 1),
        aabb_min=(-0.30, 0.0, -0.30),
        aabb_max=(0.30, 1.10, 0.30),
        skinned=True,
        skinned_verts=sverts,
        indices=indices,
        lod0=(0, 36),
        lod1=(36, 18),
        bones=bones,
        clips=[clip],
    )


def run_self_check() -> int:
    static_bytes = build_sample_static_cinder().to_bytes()
    skinned_bytes = build_sample_skinned_tender().to_bytes()

    magic, ver, flags, fp0, fp1, raw_id, *_ = DEM_HEADER_PACK.unpack_from(static_bytes, 0)
    assert magic == DEM_MAGIC and ver == DEM_VERSION and flags == 0
    assert (fp0, fp1) == (1, 1)
    assert raw_id.rstrip(b"\x00") == b"cinder"
    assert len(static_bytes) == 96 + 24 * 32 + 54 * 2

    magic2, ver2, flags2, sfp0, sfp1, sraw_id, *_ = DEM_HEADER_PACK.unpack_from(skinned_bytes, 0)
    assert magic2 == DEM_MAGIC and ver2 == DEM_VERSION and flags2 == DEM_FLAG_SKINNED
    assert (sfp0, sfp1) == (1, 1)
    assert sraw_id.rstrip(b"\x00") == b"tender"
    assert len(skinned_bytes) == 96 + 24 * 40 + 54 * 2 + 2 * 49 + 28 + 6 * 2 * 48

    j4, w4 = normalize_weights_u8([(0, 0.7), (1, 0.2), (2, 0.08), (3, 0.02), (4, 0.01)], 8)
    assert sum(w4) == 255 and len(j4) == 4

    print(
        f"export_dem.py self-check OK: static={len(static_bytes)}B (32B/vert), "
        f"skinned={len(skinned_bytes)}B (40B/vert, 2 bones, 6 frames @ 24Hz)"
    )
    return 0


def main(argv: Optional[Sequence[str]] = None) -> int:
    parser = argparse.ArgumentParser(description="Defending Earth DEM1 v1 binary model exporter")
    parser.add_argument("--self-check", action="store_true", help="Run standalone DEM1 binary layout self-check")
    parser.add_argument("--write-sample", type=Path, help="Write a sample DEM1 v1 fixture to the given path")
    parser.add_argument("--skinned", action="store_true", help="With --write-sample, emit 2-bone 24 Hz skinned Tender")
    args = parser.parse_args(argv)

    if args.self_check:
        return run_self_check()
    if args.write_sample is not None:
        asset = build_sample_skinned_tender() if args.skinned else build_sample_static_cinder()
        data = asset.to_bytes()
        args.write_sample.parent.mkdir(parents=True, exist_ok=True)
        args.write_sample.write_bytes(data)
        return 0

    return run_self_check()


if __name__ == "__main__":
    sys.exit(main())
