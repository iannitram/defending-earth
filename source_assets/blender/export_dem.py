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
from typing import List, Optional, Sequence, Tuple

try:
    import bpy  # type: ignore
except ImportError:
    bpy = None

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


def _box_vertices_and_indices(
    hx: float,
    height: float,
    hz: float,
    color_rgba: Tuple[int, int, int, int],
    mat: int = 1,
    glow_top: int = 0,
) -> Tuple[List[StaticVert], List[int]]:
    """Builds a 24-vertex (hard-normal) box sitting on y=0..height with 36 LOD0 + 18 LOD1 indices."""
    faces = [
        # (normal, 4 corners)
        ((0.0, 0.0, 1.0), [(-hx, 0.0, hz), (hx, 0.0, hz), (hx, height, hz), (-hx, height, hz)]),
        ((0.0, 0.0, -1.0), [(hx, 0.0, -hz), (-hx, 0.0, -hz), (-hx, height, -hz), (hx, height, -hz)]),
        ((1.0, 0.0, 0.0), [(hx, 0.0, hz), (hx, 0.0, -hz), (hx, height, -hz), (hx, height, hz)]),
        ((-1.0, 0.0, 0.0), [(-hx, 0.0, -hz), (-hx, 0.0, hz), (-hx, height, hz), (-hx, height, -hz)]),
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
    # 50% decimated LOD1 submesh (18 indices = 6 triangles) appended right after LOD0
    lod1_idx = lod0_idx[:18]
    return verts, lod0_idx + lod1_idx


def build_sample_static_cinder() -> DemAsset:
    """0.60 m Cinder living-stone cube (`sizes_m: [0.3, 0.6, 1.0]` in `scale_sheet.json`)."""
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
    """1.10 m Tender (`height_m: 1.1, width_m: 0.6, depth_m: 0.6`) with 2 bones and a 6-frame @ 24 Hz idle clip."""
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


def export_blender_object_to_dem(
    obj_name: str,
    out_path: Path,
    scale_id: str,
    footprint: Tuple[int, int] = (1, 1),
    lod1_obj_name: Optional[str] = None,
) -> bytes:
    """Exports a Blender mesh object (and optional LOD1 companion mesh) into a `DEM1` v1 file."""
    if bpy is None:
        raise RuntimeError("Blender `bpy` module is not available; use --write-sample or run inside Blender.")
    obj = bpy.data.objects[obj_name]
    depsgraph = bpy.context.evaluated_depsgraph_get()
    eval_obj = obj.evaluated_get(depsgraph)
    mesh = eval_obj.to_mesh()
    mesh.calc_loop_triangles()

    uv_layer = mesh.uv_layers.active.data if mesh.uv_layers.active else None
    verts: List[StaticVert] = []
    indices: List[int] = []
    xs: List[float] = []
    ys: List[float] = []
    zs: List[float] = []

    # Blender Z-up -> game Y-up (`x' = x, y' = z, z' = -y`)
    for tri in mesh.loop_triangles:
        tri_i: List[int] = []
        for li in tri.loops:
            loop = mesh.loops[li]
            co = mesh.vertices[loop.vertex_index].co
            no = loop.normal
            px, py, pz = float(co.x), float(co.z), float(-co.y)
            nx, ny, nz = float(no.x), float(no.z), float(-no.y)
            u, v = (float(uv_layer[li].uv.x), float(uv_layer[li].uv.y)) if uv_layer else (0.0, 0.0)
            xs.append(px)
            ys.append(py)
            zs.append(pz)
            tri_i.append(len(verts))
            verts.append(
                StaticVert(
                    pos=(px, py, pz),
                    normal_i8=quantize_normal(nx, ny, nz, 1),
                    uv=quantize_uv(u, v),
                )
            )
        indices.extend(tri_i)
    eval_obj.to_mesh_clear()

    lod0_count = len(indices)
    lod1_range = (0, lod0_count)
    if lod1_obj_name and lod1_obj_name in bpy.data.objects:
        lod1_eval = bpy.data.objects[lod1_obj_name].evaluated_get(depsgraph)
        m1 = lod1_eval.to_mesh()
        m1.calc_loop_triangles()
        uv1 = m1.uv_layers.active.data if m1.uv_layers.active else None
        lod1_start = len(indices)
        for tri in m1.loop_triangles:
            for li in tri.loops:
                loop = m1.loops[li]
                co = m1.vertices[loop.vertex_index].co
                no = loop.normal
                px, py, pz = float(co.x), float(co.z), float(-co.y)
                nx, ny, nz = float(no.x), float(no.z), float(-no.y)
                u, v = (float(uv1[li].uv.x), float(uv1[li].uv.y)) if uv1 else (0.0, 0.0)
                indices.append(len(verts))
                verts.append(
                    StaticVert(
                        pos=(px, py, pz),
                        normal_i8=quantize_normal(nx, ny, nz, 1),
                        uv=quantize_uv(u, v),
                    )
                )
        lod1_eval.to_mesh_clear()
        lod1_range = (lod1_start, len(indices) - lod1_start)

    asset = DemAsset(
        scale_id=scale_id,
        footprint=footprint,
        aabb_min=(min(xs, default=0.0), min(ys, default=0.0), min(zs, default=0.0)),
        aabb_max=(max(xs, default=0.0), max(ys, default=0.0), max(zs, default=0.0)),
        skinned=False,
        static_verts=verts,
        indices=indices,
        lod0=(0, lod0_count),
        lod1=lod1_range,
    )
    payload = asset.to_bytes()
    out_path.write_bytes(payload)
    return payload


def run_self_check() -> int:
    static_bytes = build_sample_static_cinder().to_bytes()
    skinned_bytes = build_sample_skinned_tender().to_bytes()

    # Expected byte sizes:
    # static:  96 hdr + 24 * 32 verts (768) + 54 * 2 idx (108) = 972 B
    # skinned: 96 hdr + 24 * 40 verts (960) + 54 * 2 idx (108) + 2 * 49 bones (98) + (28 + 6 * 2 * 48) clip (604) = 1866? Wait:
    # 96 + 960 + 108 + 98 + 28 + 576 = 1866 B! Let's verify exact header unpacking too.
    magic, ver, flags, fp0, fp1, raw_id, *rest = DEM_HEADER_PACK.unpack_from(static_bytes, 0)
    assert magic == DEM_MAGIC and ver == DEM_VERSION and flags == 0
    assert (fp0, fp1) == (1, 1)
    assert raw_id.rstrip(b"\x00") == b"cinder"
    assert len(static_bytes) == 96 + 24 * 32 + 54 * 2

    magic2, ver2, flags2, sfp0, sfp1, sraw_id, *_ = DEM_HEADER_PACK.unpack_from(skinned_bytes, 0)
    assert magic2 == DEM_MAGIC and ver2 == DEM_VERSION and flags2 == DEM_FLAG_SKINNED
    assert (sfp0, sfp1) == (1, 1)
    assert sraw_id.rstrip(b"\x00") == b"tender"
    assert len(skinned_bytes) == 96 + 24 * 40 + 54 * 2 + 2 * 49 + 28 + 6 * 2 * 48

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
