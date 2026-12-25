#!/usr/bin/env python3
"""Defending Earth — DEM1 v1 compact binary model & animation exporter (`export_dem.py`).

Usable both inside Blender (`import bpy` guarded) to export triangulated LOD0/LOD1 meshes,
topological `<= 48`-bone armatures, and `24 Hz` `3x4` affine animation clips, and standalone
from Python 3 CLI (`--self-check`, `--write-sample <path.dem> [--skinned]`).

Real models, in background Blender (everything after `--` is for this script):

    flatpak run org.blender.Blender -b file.blend --python export_dem.py -- \\
        --export <object or collection> --out file.dem [--scale-id <id in scale_sheet.json>] \\
        [--armature <armature object>] [--action <action>]... [--decimate 0.35] \\
        [--lod1 <object or collection> | --lod1-ratio 0.25] [--tint <material>]...

Wire layout matches `src/model.rs` byte-for-byte:
  - 96-byte little-endian `DEM1` v1 header
  - 32-byte `DemStaticVertex` or 40-byte `DemSkinnedVertex` records (`<= 60,000` vertices)
  - `u16` triangle index buffer (`LOD0` scene + `LOD1` shadow/far submesh slices)
  - Optional bone table (`1 B` signed parent + `48 B` `3x4` rest matrix per bone)
  - Optional `24 Hz` clip table (`24 B` ASCII name + `u16` frame_count + `u16` pad + `frame_count * bone_count` `3x4` matrices)
"""

from __future__ import annotations

import argparse
import json
import math
import re
import struct
import sys
import traceback
from dataclasses import dataclass, field, replace
from pathlib import Path
from typing import Any, Callable, Dict, List, Optional, Sequence, Set, Tuple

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
DEM_MAX_CLIPS = 64
DEM_MAX_FRAMES_PER_CLIP = 2_400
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
            raise ValueError(
                f"{vcount} corners is over the limit of {DEM_MAX_VERTS} (DEM_MAX_VERTS); make the model lighter (--decimate)"
            )
        if len(self.indices) > DEM_MAX_INDICES or len(self.indices) % 3 != 0:
            raise ValueError(f"invalid index buffer length {len(self.indices)}")
        if len(self.bones) > DEM_MAX_BONES:
            raise ValueError(f"bone_count {len(self.bones)} exceeds DEM_MAX_BONES={DEM_MAX_BONES}")
        if len(self.clips) > DEM_MAX_CLIPS:
            raise ValueError(f"clip_count {len(self.clips)} exceeds DEM_MAX_CLIPS={DEM_MAX_CLIPS}")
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
            if not 1 <= c.frame_count <= DEM_MAX_FRAMES_PER_CLIP:
                raise ValueError(f"clip {c.name!r} has {c.frame_count} frames; the limit is {DEM_MAX_FRAMES_PER_CLIP}")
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


# ---------------------------------------------------------------------------
# Shared corners (no Blender needed)
# ---------------------------------------------------------------------------

WELD_POS_M = 1e-5  # two corners closer than this (0.01 mm) are at the same place


class CornerPool:
    """Collects triangle corners and writes each distinct one once.

    Corners are shared when they sit at the same place and agree, within one or two storage steps,
    on normal, texture coordinate and colour, and agree exactly on material, tint, glow and bone
    weights. A hard edge keeps separate corners because its normals differ.
    """

    def __init__(self) -> None:
        self.verts: List[SkinnedVert] = []
        self._by_key: Dict[tuple, List[int]] = {}

    @staticmethod
    def _near(a: Sequence[int], b: Sequence[int], step: int) -> bool:
        return all(abs(x - y) <= step for x, y in zip(a, b))

    def add(self, sv: SkinnedVert) -> int:
        b = sv.base
        place = tuple(int(round(c / WELD_POS_M)) for c in b.pos)
        key = (place, b.ao, b.mat, b.tint_mask, b.emissive_gain_u16, sv.joints, sv.weights)
        same_place = self._by_key.setdefault(key, [])
        for i in same_place:
            o = self.verts[i].base
            if (
                self._near(o.normal_i8, b.normal_i8, 1)
                and self._near(o.uv, b.uv, 2)
                and self._near(o.color_rgba, b.color_rgba, 1)
            ):
                return i
        same_place.append(len(self.verts))
        self.verts.append(sv)
        return len(self.verts) - 1

    def add_triangles(self, corners: Sequence[SkinnedVert]) -> List[int]:
        """Adds corners three at a time; triangles that collapse to a line or point are dropped."""
        out: List[int] = []
        for t in range(0, len(corners), 3):
            tri = [self.add(c) for c in corners[t:t + 3]]
            if len(set(tri)) == 3:
                out.extend(tri)
        return out


def quantize_weights(pairs: Sequence[Tuple[int, float]]) -> Tuple[Tuple[int, ...], Tuple[int, ...]]:
    """Keeps the four strongest `(bone, weight)` pairs as bytes that add up to exactly 255."""
    top = sorted((p for p in pairs if p[1] > 0.0), key=lambda p: (-p[1], p[0]))[:4]
    total = sum(w for _, w in top)
    if total <= 0.0:
        raise ValueError("a corner has no bone weight")
    exact = [w / total * 255.0 for _, w in top]
    whole = [int(e) for e in exact]
    by_remainder = sorted(range(len(top)), key=lambda i: whole[i] - exact[i])
    for i in by_remainder[: 255 - sum(whole)]:
        whole[i] += 1
    kept = [(b, w) for (b, _), w in zip(top, whole) if w > 0]
    kept += [(0, 0)] * (4 - len(kept))
    return tuple(b for b, _ in kept), tuple(w for _, w in kept)


# ---------------------------------------------------------------------------
# Axes. Blender is Z-up in metres and models face -Y. The game is Y-up in metres
# and a model at yaw 0 faces +Z. (x, y, z) -> (x, z, -y): a turn, not a mirror, so
# triangle winding is unchanged.
# ---------------------------------------------------------------------------


def to_game(v: Sequence[float]) -> Tuple[float, float, float]:
    return (float(v[0]), float(v[2]), float(-v[1]))


def matrix_to_game(m: Sequence[Sequence[float]]) -> Tuple[float, ...]:
    """Re-expresses a Blender-space affine matrix in game axes (C * M * C^-1), as 3 rows of 4."""
    # row picks: game x = x, game y = z, game z = -y; columns likewise
    pick = ((0, 1.0), (2, 1.0), (1, -1.0))
    out: List[float] = []
    for r, rs in pick:
        for c, cs in pick:
            out.append(float(m[r][c]) * rs * cs)
        out.append(float(m[r][3]) * rs)
    return tuple(out)


# ---------------------------------------------------------------------------
# Materials: `mod mat` in src/gfx.rs
# ---------------------------------------------------------------------------

MAT_GROUND, MAT_BUILT, MAT_FOLIAGE, MAT_METAL, MAT_SKIN, MAT_EMISSIVE, MAT_WATER, MAT_HULL = range(8)

# First match wins; compared against whole words of the material's name.
MAT_WORDS = (
    (MAT_HULL, {"hull"}),
    (MAT_WATER, {"water"}),
    (MAT_FOLIAGE, {"foliage", "leaf", "leaves"}),
    (MAT_SKIN, {"skin", "cloth", "leather", "gear", "webbing", "strap", "hair", "flesh"}),
    (MAT_METAL, {"metal", "steel", "iron", "rifle", "gun", "barrel", "blade"}),
    (MAT_GROUND, {"ground", "soil", "grass"}),
)
EMISSIVE_SHADER_SCALE = 40.0  # SCENE_FS in src/gfx.rs: `col = alb * 40.0` for material 5
EMISSIVE_MIN_RADIANCE = 0.5  # a triangle glowing more than this on average is written as EMISSIVE


def material_number(name: str, metallic: float = 0.0) -> int:
    words = set(re.split(r"[^a-z]+", name.lower()))
    for number, hints in MAT_WORDS:
        if words & hints:
            return number
    return MAT_METAL if metallic >= 0.5 else MAT_BUILT


def linear_to_byte(c: float) -> int:
    """The game's shaders undo vertex colours with pow(c, 2.2), so they are stored with 1/2.2."""
    return max(0, min(255, int(round(max(0.0, min(1.0, c)) ** (1.0 / 2.2) * 255.0))))


def _num(v: Any) -> float:
    return float(v) if isinstance(v, (int, float)) else sum(float(c) for c in v[:3]) / 3.0


def _rgb(v: Any) -> Tuple[float, float, float]:
    return (float(v),) * 3 if isinstance(v, (int, float)) else (float(v[0]), float(v[1]), float(v[2]))


class SlotShader:
    """Reads one material slot's colour, glow and metalness at a vertex.

    Follows the few node types the project's materials use. Fine noise becomes its middle value 0.5
    (the game's shader adds its own grain); a node it does not know leaves the socket's own value.
    Custom properties on the material override everything: `dem_mat` (0..7), `dem_tint` (0/1),
    `dem_glow` (glow gain, 1.0 = colour as is), `dem_color` (linear r, g, b).
    """

    def __init__(self, material: Any, tint_names: Set[str]) -> None:
        self.name = material.name if material else "(no material)"
        self.props = {k: material[k] for k in material.keys() if k.startswith("dem_")} if material else {}
        self.tint = int(bool(self.props.get("dem_tint", self.name in tint_names)))
        self.gain = max(0, min(65535, int(round(float(self.props.get("dem_glow", 0.0)) * 256.0))))
        self.flat = tuple(material.diffuse_color[:3]) if material else (0.8, 0.8, 0.8)
        nodes = material.node_tree.nodes if material and material.node_tree else []
        self.shader = next((n for n in nodes if n.type == "BSDF_PRINCIPLED"), None)
        self.varies = False
        self.fixed: Optional[tuple] = None
        self.metal = 0.0
        self.attribute: Callable[[str], Any] = lambda _name: None
        self.position: Tuple[float, float, float] = (0.0, 0.0, 0.0)

    def sample(self, attribute: Callable[[str], Any], position: Tuple[float, float, float]) -> tuple:
        """Returns `(albedo rgb, radiance rgb)`, both linear."""
        if self.fixed is None:
            self.attribute, self.position = attribute, position
            radiance: Tuple[float, ...]
            if self.shader is None:
                albedo, radiance = _rgb(self.flat), (0.0, 0.0, 0.0)
            else:
                inputs = self.shader.inputs
                albedo = _rgb(self.read(inputs["Base Color"]))
                strength = max(0.0, _num(self.read(inputs["Emission Strength"])))
                radiance = tuple(c * strength for c in _rgb(self.read(inputs["Emission Color"])))
                self.metal = _num(self.read(inputs["Metallic"]))
            if "dem_color" in self.props:
                albedo = _rgb(list(self.props["dem_color"]))
            result = (albedo, radiance)
            if not self.varies:
                self.fixed = result
            return result
        return self.fixed

    def number(self, samples: Sequence[tuple]) -> int:
        """One number for a whole triangle: the shader blends it between corners, so it must not vary.

        A slot can be part glowing and part not (hot cracks in cold rock), so this is per triangle.
        """
        if "dem_mat" in self.props:
            return max(0, min(7, int(self.props["dem_mat"])))
        if sum(max(radiance) for _, radiance in samples) / len(samples) > EMISSIVE_MIN_RADIANCE:
            return MAT_EMISSIVE
        return material_number(self.name, self.metal)

    def color(self, sample: tuple, number: int) -> Tuple[int, int, int, int]:
        source, radiance = sample
        # (a slot set to emissive by dem_mat but with no emission of its own glows in its base colour)
        if number == MAT_EMISSIVE and ("dem_mat" not in self.props or max(radiance) > 0.0):
            source = tuple(c / EMISSIVE_SHADER_SCALE for c in radiance)
        return (linear_to_byte(source[0]), linear_to_byte(source[1]), linear_to_byte(source[2]), 255)

    def read(self, socket: Any) -> Any:
        if socket.is_linked:
            link = socket.links[0]
            value = self.node(link.from_node, link.from_socket)
            if value is not None:
                return value
        value = socket.default_value
        return value if isinstance(value, (int, float)) else tuple(value)

    def node(self, n: Any, out: Any) -> Any:
        kind = n.type
        if kind == "REROUTE":
            return self.read(n.inputs[0])
        if kind in ("RGB", "VALUE"):
            v = out.default_value
            return v if isinstance(v, (int, float)) else tuple(v)
        if kind in ("TEX_NOISE", "TEX_VORONOI", "TEX_WAVE", "TEX_MUSGRAVE"):
            return 0.5
        if kind == "ATTRIBUTE":
            self.varies = True
            return self.attribute(n.attribute_name)
        if kind == "NEW_GEOMETRY" and out.name == "Position":
            self.varies = True
            return self.position
        if kind == "SEPARATE_XYZ":
            v = self.read(n.inputs[0])
            return v["XYZ".index(out.name)] if isinstance(v, tuple) else None
        if kind == "COMBINE_COLOR" and n.mode == "RGB":
            return tuple(_num(self.read(i)) for i in n.inputs[:3])
        if kind == "VALTORGB":
            return tuple(n.color_ramp.evaluate(_num(self.read(n.inputs[0]))))
        if kind == "MAP_RANGE" and n.data_type == "FLOAT":
            v, a, b, lo, hi = (_num(self.read(n.inputs[k])) for k in ("Value", "From Min", "From Max", "To Min", "To Max"))
            t = (v - a) / (b - a) if b != a else 0.0
            if n.clamp:
                t = max(0.0, min(1.0, t))
            return lo + (hi - lo) * t
        if kind in ("MIX", "MIX_RGB"):
            f, a, b = (self.read(i) for i in [i for i in n.inputs if i.enabled][:3])
            f = max(0.0, min(1.0, _num(f)))
            if kind == "MIX" and n.data_type == "FLOAT":
                return _num(a) + (_num(b) - _num(a)) * f
            blend = {
                "MULTIPLY": lambda x, y: x * y,
                "ADD": lambda x, y: x + y,
                "SUBTRACT": lambda x, y: x - y,
                "DARKEN": min,
                "LIGHTEN": max,
                "SCREEN": lambda x, y: 1.0 - (1.0 - x) * (1.0 - y),
            }.get(n.blend_type, lambda _x, y: y)
            return tuple(x + (blend(x, y) - x) * f for x, y in zip(_rgb(a), _rgb(b)))
        if kind == "MATH":
            v = [_num(self.read(i)) for i in n.inputs]
            v += [0.0] * (3 - len(v))
            ops: Dict[str, Callable[[], float]] = {
                "ADD": lambda: v[0] + v[1],
                "SUBTRACT": lambda: v[0] - v[1],
                "MULTIPLY": lambda: v[0] * v[1],
                "DIVIDE": lambda: v[0] / v[1] if v[1] else 0.0,
                "MULTIPLY_ADD": lambda: v[0] * v[1] + v[2],
                "POWER": lambda: max(v[0], 0.0) ** v[1] if v[0] > 0.0 else 0.0,
                "MAXIMUM": lambda: max(v[0], v[1]),
                "MINIMUM": lambda: min(v[0], v[1]),
                "ABSOLUTE": lambda: abs(v[0]),
            }
            if n.operation not in ops:
                return None
            r = ops[n.operation]()
            return max(0.0, min(1.0, r)) if n.use_clamp else r
        return None


# ---------------------------------------------------------------------------
# Inside Blender
# ---------------------------------------------------------------------------

LOOP_SEAM_TOLERANCE = 1e-3
SCALE_SHEET = Path(__file__).resolve().parent.parent / "scale" / "scale_sheet.json"


def scale_sheet_footprint(scale_id: str) -> Tuple[int, int]:
    """Looks an id up the way `validate_against_scale_sheet` in src/model.rs does."""
    sheet = json.loads(SCALE_SHEET.read_text())
    for group in ("things", "creatures", "props", "humans"):
        entry = sheet.get(group, {}).get(scale_id)
        if entry is not None:
            fp = entry.get("footprint", (1, 1))
            return (int(fp[0]), int(fp[1]))
    raise ValueError(f"scale id {scale_id!r} is not in {SCALE_SHEET}")


def resolve_export(name: str) -> Tuple[List[Any], Any]:
    """Finds what `name` means: `(mesh objects, root object or None for a collection)`.

    A collection gives every mesh in it, in world space. A mesh object gives itself. An empty gives
    every mesh parented under it. Objects are written around the named object's own origin.
    """
    collection = bpy.data.collections.get(name)
    root = bpy.data.objects.get(name)
    if collection is not None and root is not None:
        raise ValueError(f"{name!r} is both a collection and an object; rename one of them")
    if collection is not None:
        found, root = list(collection.all_objects), None
    elif root is None:
        raise ValueError(
            f"no collection or object called {name!r}. Collections: {sorted(c.name for c in bpy.data.collections)}; "
            f"objects: {sorted(o.name for o in bpy.data.objects)}"
        )
    elif root.type == "MESH":
        found = [root]
    else:
        found = list(root.children_recursive)
    meshes = []
    for o in sorted(found, key=lambda o: o.name):
        if o.type != "MESH":
            if o.type not in ("EMPTY", "ARMATURE", "CAMERA", "LIGHT"):
                print(f"export_dem: warning: {o.name!r} is a {o.type}, not a mesh; left out")
        elif o.hide_render:
            print(f"export_dem: {o.name!r} is hidden from renders; left out")
        else:
            meshes.append(o)
    if not meshes:
        raise ValueError(f"{name!r} holds no mesh to export")
    return meshes, root


def ordered_bones(armature: Any) -> List[Any]:
    """Parents before children, as `DemModel::validate` requires (`parent < own index`)."""
    out: List[Any] = []

    def visit(bone: Any) -> None:
        out.append(bone)
        for child in bone.children:
            visit(child)

    for bone in armature.data.bones:
        if bone.parent is None:
            visit(bone)
    if len(out) > DEM_MAX_BONES:
        raise ValueError(f"armature {armature.name!r} has {len(out)} bones; the limit is {DEM_MAX_BONES}")
    if not out:
        raise ValueError(f"armature {armature.name!r} has no bones")
    return out


def carrying_bone(obj: Any, armature: Any) -> Optional[str]:
    """The bone a rigid piece hangs from, directly or through the things it is parented to."""
    while obj is not None:
        if obj.parent == armature:
            return obj.parent_bone if obj.parent_type == "BONE" else None
        obj = obj.parent
    return None


def decimated(mesh: Any, ratio: float) -> Any:
    """Returns a new mesh with a collapse decimate applied; vertex groups and attributes survive."""
    scene = bpy.context.scene
    temp = bpy.data.objects.new("dem_decimate_temp", mesh)
    scene.collection.objects.link(temp)
    try:
        mod = temp.modifiers.new("dem_decimate", "DECIMATE")
        mod.decimate_type = "COLLAPSE"
        mod.ratio = ratio
        depsgraph = bpy.context.evaluated_depsgraph_get()
        return bpy.data.meshes.new_from_object(
            temp.evaluated_get(depsgraph), preserve_all_data_layers=True, depsgraph=depsgraph
        )
    finally:
        bpy.data.objects.remove(temp)


def mesh_corners(
    mesh: Any,
    to_model: Any,
    slots: List[SlotShader],
    joints: Callable[[Any], Tuple[Tuple[int, ...], Tuple[int, ...]]],
) -> List[Tuple[SkinnedVert, SlotShader, tuple]]:
    """One entry per triangle corner; colour and material number are filled in afterwards."""
    mesh.calc_loop_triangles()
    uv_layer = mesh.uv_layers.active.data if mesh.uv_layers.active else None
    normal_matrix = to_model.to_3x3().inverted_safe().transposed()
    mirrored = to_model.determinant() < 0.0

    def attribute_at(vertex_index: int) -> Callable[[str], Any]:
        def get(name: str) -> Any:
            a = mesh.attributes.get(name)
            if a is None or a.domain != "POINT" or a.data_type not in ("FLOAT", "FLOAT_COLOR", "BYTE_COLOR"):
                return None
            d = a.data[vertex_index]
            return float(d.value) if a.data_type == "FLOAT" else tuple(d.color)
        return get

    placed = [to_model @ v.co for v in mesh.vertices]
    bones = [joints(v) for v in mesh.vertices]
    looks: Dict[Tuple[int, int], tuple] = {}
    out = []
    for tri in mesh.loop_triangles:
        slot = slots[min(tri.material_index, len(slots) - 1)]
        loops = tuple(tri.loops)
        for li in (loops[::-1] if mirrored else loops):
            vi = mesh.loops[li].vertex_index
            look = looks.get((vi, tri.material_index))
            if look is None:
                look = slot.sample(attribute_at(vi), tuple(placed[vi]))
                looks[(vi, tri.material_index)] = look
            normal = to_game(normal_matrix @ mesh.corner_normals[li].vector)
            uv = uv_layer[li].uv if uv_layer else (0.0, 0.0)
            base = StaticVert(
                pos=to_game(placed[vi]),
                normal_i8=quantize_normal(*normal, 1),
                uv=quantize_uv(float(uv[0]), float(uv[1])),
                tint_mask=slot.tint,
                emissive_gain_u16=slot.gain,
            )
            out.append((SkinnedVert(base, *bones[vi]), slot, look))
    return out


def sample_action(armature: Any, bones: List[Any], action: Any, space: Any, rest_world: Any) -> ClipRec:
    """Samples an action at 24 Hz into skinning matrices.

    Convention, read from `evaluate_clip_palette` and `emit_to_geo` in src/model.rs: the palette
    entry for a bone is applied straight to the rest-pose vertex, with no parent chain and no
    inverse-bind step in the game. So each stored matrix is the finished one, in model space:
        space * armature_world(frame) * pose_bone * rest_bone^-1 * armature_world(rest)^-1 * space^-1
    turned into game axes (`space` moves the exported object's origin to zero). In the rest pose
    that is the identity.
    """
    scene = bpy.context.scene
    data = armature.animation_data or armature.animation_data_create()
    data.use_nla = False
    for pb in armature.pose.bones:
        pb.matrix_basis.identity()  # a bone this action does not key must not keep the last action's pose
    data.action = action
    if data.action_slot is None:
        if not data.action_suitable_slots:
            raise ValueError(f"action {action.name!r} has no motion for armature {armature.name!r}")
        data.action_slot = data.action_suitable_slots[0]

    first, last = (float(f) for f in action.frame_range)
    fps = scene.render.fps / scene.render.fps_base
    step = fps / DEM_ANIM_HZ
    count = int(math.floor((last - first) / step + 1e-6)) + 1
    unrest = [b.matrix_local.inverted() for b in bones]
    to_rest = (space @ rest_world).inverted()
    frames: List[List[Tuple[float, ...]]] = []
    for k in range(count):
        at = first + k * step
        scene.frame_set(int(math.floor(at)), subframe=at - math.floor(at))
        posed = armature.evaluated_get(bpy.context.evaluated_depsgraph_get())
        moved = space @ posed.matrix_world
        frames.append([
            matrix_to_game(moved @ posed.pose.bones[b.name].matrix @ unrest[i] @ to_rest)
            for i, b in enumerate(bones)
        ])
    # The game's looping playback blends the last frame into frame 0 by itself, so a closing copy of
    # the first pose would make the loop stand still for 1/24 s.
    seam = max((abs(a - b) for m, n in zip(frames[0], frames[-1]) for a, b in zip(m, n)), default=1.0)
    if len(frames) > 2 and seam < LOOP_SEAM_TOLERANCE:
        frames.pop()
        print(f"export_dem: {action.name!r} ends on a copy of its first pose; that last frame is left out")
    return ClipRec(action.name, len(frames), [m for f in frames for m in f])


def export_blender_object_to_dem(
    obj_name: str,
    out_path: Path,
    scale_id: str,
    footprint: Tuple[int, int] = (1, 1),
    lod1_obj_name: Optional[str] = None,
    armature_name: Optional[str] = None,
    action_names: Sequence[str] = (),
    decimate: Optional[float] = None,
    lod1_ratio: Optional[float] = None,
    tint_materials: Sequence[str] = (),
) -> bytes:
    """Exports a Blender object, or every mesh of a collection, into one `DEM1` v1 file."""
    if bpy is None:
        raise RuntimeError("Blender `bpy` module is not available; use --write-sample or run inside Blender.")
    from mathutils import Matrix  # type: ignore

    if lod1_obj_name and lod1_ratio is not None:
        raise ValueError("give --lod1 or --lod1-ratio, not both")
    if action_names and armature_name is None:
        raise ValueError("--action needs --armature")
    armature = None
    bones: List[Any] = []
    if armature_name is not None:
        armature = bpy.data.objects.get(armature_name)
        if armature is None or armature.type != "ARMATURE":
            known = sorted(o.name for o in bpy.data.objects if o.type == "ARMATURE")
            raise ValueError(f"no armature object called {armature_name!r}; this file has {known}")
        bones = ordered_bones(armature)
    actions = []
    for name in action_names:
        if name not in bpy.data.actions:
            raise ValueError(f"no action called {name!r}; this file has {sorted(a.name for a in bpy.data.actions)}")
        actions.append(bpy.data.actions[name])

    lod0_meshes, root = resolve_export(obj_name)
    lod1_meshes, lod1_root = resolve_export(lod1_obj_name) if lod1_obj_name else ([], None)

    # Vertices are written in the rest pose: skeletons at rest (so pieces hung on bones sit where the
    # rest pose puts them too) and Armature modifiers off.
    for data in bpy.data.armatures:
        data.pose_position = "REST"
    for obj in lod0_meshes + lod1_meshes:
        for mod in obj.modifiers:
            if mod.type == "ARMATURE":
                if armature is None:
                    print(f"export_dem: warning: {obj.name!r} is skinned but no --armature was given; written still")
                elif mod.use_deform_preserve_volume:
                    print(f"export_dem: warning: {obj.name!r} uses Preserve Volume; the game does not")
                mod.show_viewport = False
    bpy.context.view_layer.update()
    rest_world = armature.matrix_world.copy() if armature else None

    index_of = {b.name: i for i, b in enumerate(bones)}
    shaders: Dict[str, SlotShader] = {}
    used_materials = {s.material.name for o in lod0_meshes + lod1_meshes for s in o.material_slots if s.material}
    for name in tint_materials:
        if name not in used_materials:
            raise ValueError(f"--tint {name!r}: not a material of this model; it has {sorted(used_materials)}")

    def slots_of(obj: Any) -> List[SlotShader]:
        out = []
        for material in [s.material for s in obj.material_slots] or [None]:
            key = material.name if material else ""
            if key not in shaders:
                shaders[key] = SlotShader(material, set(tint_materials))
            out.append(shaders[key])
        return out

    def bones_of(obj: Any) -> Callable[[Any], tuple]:
        if armature is None:
            return lambda _v: ((0, 0, 0, 0), (0, 0, 0, 0))
        held_by = carrying_bone(obj, armature)
        if held_by:
            rigid = ((index_of[held_by], 0, 0, 0), (255, 0, 0, 0))
            return lambda _v: rigid
        group_bone = {g.index: index_of[g.name] for g in obj.vertex_groups if g.name in index_of}
        if not group_bone:
            raise ValueError(f"{obj.name!r} has no vertex groups named after bones and hangs from no bone")
        missed = [0]

        def weights(v: Any) -> tuple:
            pairs = [(group_bone[g.group], g.weight) for g in v.groups if g.group in group_bone and g.weight > 0.0]
            if not pairs:
                missed[0] += 1
                if missed[0] == 1:
                    print(f"export_dem: warning: {obj.name!r} has vertices without weights; they follow {bones[0].name!r}")
                pairs = [(0, 1.0)]
            return quantize_weights(pairs)

        return weights

    def collect(objects: List[Any], around: Any, ratio: Optional[float], further: Optional[float]) -> tuple:
        """Triangle corners of the objects, and again after a further decimate if one is asked for."""
        offset = Matrix.Translation(-around.matrix_world.translation) if around else Matrix.Identity(4)
        near: List[tuple] = []
        far: List[tuple] = []
        for obj in objects:
            depsgraph = bpy.context.evaluated_depsgraph_get()
            evaluated = obj.evaluated_get(depsgraph)
            mesh = bpy.data.meshes.new_from_object(evaluated, preserve_all_data_layers=True, depsgraph=depsgraph)
            made = [mesh]
            place, slots, joints = offset @ evaluated.matrix_world, slots_of(obj), bones_of(obj)
            if ratio is not None and ratio < 1.0:
                mesh = decimated(mesh, ratio)
                made.append(mesh)
            near += mesh_corners(mesh, place, slots, joints)
            if further is not None:
                mesh = decimated(mesh, further)
                made.append(mesh)
                far += mesh_corners(mesh, place, slots, joints)
            for m in made:
                bpy.data.meshes.remove(m)
        return near, far, offset

    near, far, space = collect(lod0_meshes, root, decimate, lod1_ratio)
    if lod1_meshes:
        far = collect(lod1_meshes, lod1_root, decimate, None)[0]

    written: Dict[str, Set[int]] = {}
    corners = near + far
    for t in range(0, len(corners), 3):
        tri = corners[t:t + 3]
        shader = tri[0][1]
        number = shader.number([look for _, _, look in tri])
        written.setdefault(shader.name, set()).add(number)
        for sv, _, look in tri:
            sv.base.mat = number
            sv.base.color_rgba = shader.color(look, number)
    for name in sorted(written):
        tinted = any(s.tint for s in shaders.values() if s.name == name)
        print(f"export_dem: material {name!r} -> gfx::mat {sorted(written[name])}{', tinted' if tinted else ''}")

    pool = CornerPool()
    indices = pool.add_triangles([c[0] for c in near])
    lod0 = (0, len(indices))
    lod1 = lod0
    if far:
        indices += pool.add_triangles([c[0] for c in far])
        lod1 = (lod0[1], len(indices) - lod0[1])
    if not lod0[1]:
        raise ValueError(f"{obj_name!r} came out with no triangles")

    clips: List[ClipRec] = []
    if armature is not None:
        armature.data.pose_position = "POSE"
        clips = [sample_action(armature, bones, a, space, rest_world) for a in actions]

    parent_of = [index_of[b.parent.name] if b.parent else -1 for b in bones]
    axes = list(zip(*(sv.base.pos for sv in pool.verts)))
    asset = DemAsset(
        scale_id=scale_id,
        footprint=footprint,
        aabb_min=tuple(min(a) for a in axes),
        aabb_max=tuple(max(a) for a in axes),
        skinned=armature is not None,
        static_verts=[] if armature else [sv.base for sv in pool.verts],
        skinned_verts=pool.verts if armature else [],
        indices=indices,
        lod0=lod0,
        lod1=lod1,
        # `evaluate_clip_palette` in src/model.rs hands `rest_matrix` out as a finished skinning matrix
        # when there is no clip to play, so the only value that leaves the model standing in its rest
        # pose is the identity. The bone's own place at rest has no field in DEM1.
        bones=[BoneRec(parent=p) for p in parent_of],
        clips=clips,
    )
    payload = asset.to_bytes()
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_bytes(payload)
    print(
        f"export_dem: wrote {out_path}: {len(pool.verts)} corners, {lod0[1] // 3} triangles"
        f" + {lod1[1] // 3 if far else 0} in LOD1, {len(bones)} bones,"
        f" clips {[(c.name, c.frame_count) for c in clips]}, {len(payload)} bytes"
    )
    return payload


def _check_shared_corners() -> None:
    def cube(smooth: bool) -> Tuple[CornerPool, List[int]]:
        verts, idx = _box_vertices_and_indices(0.5, 1.0, 0.5, (200, 200, 200, 255))
        corners = []
        for i in idx[:36]:  # LOD0 only, unshared: 36 corners as Blender hands them out
            v = replace(verts[i])
            if smooth:
                v = replace(v, normal_i8=quantize_normal(v.pos[0], v.pos[1] - 0.5, v.pos[2]), uv=(0, 0))
            corners.append(SkinnedVert(v))
        pool = CornerPool()
        return pool, pool.add_triangles(corners)

    pool, idx = cube(smooth=False)
    assert (len(pool.verts), len(idx) // 3) == (24, 12), "a cube must export as 24 corners and 12 triangles"
    pool, idx = cube(smooth=True)
    assert (len(pool.verts), len(idx) // 3) == (8, 12), "a smooth cube shares every corner"

    joints, weights = quantize_weights([(3, 0.1), (7, 0.5), (1, 0.1), (2, 0.2), (9, 0.05)])
    assert sum(weights) == 255 and joints[0] == 7 and 9 not in joints
    assert quantize_weights([(5, 0.4)]) == ((5, 0, 0, 0), (255, 0, 0, 0))

    # matrix_to_game must agree with to_game: moving then turning axes == turning axes then moving
    m = ((0.0, -1.0, 0.0, 0.3), (1.0, 0.0, 0.0, -0.2), (0.0, 0.0, 1.0, 1.5))
    p = (0.4, 0.7, -0.9)
    moved = to_game([sum(m[r][c] * p[c] for c in range(3)) + m[r][3] for r in range(3)])
    g, q = matrix_to_game(m), to_game(p)
    assert all(abs(sum(g[r * 4 + c] * q[c] for c in range(3)) + g[r * 4 + 3] - moved[r]) < 1e-9 for r in range(3))

    assert material_number("fatigue_cloth") == MAT_SKIN and material_number("oak_leaves") == MAT_FOLIAGE
    assert material_number("plain") == MAT_BUILT and material_number("plain", 0.9) == MAT_METAL

    v = _box_vertices_and_indices(0.5, 1.0, 0.5, (0, 0, 0, 255))[0][0]
    try:
        replace(build_sample_static_cinder(), static_verts=[v] * (DEM_MAX_VERTS + 1)).to_bytes()
    except ValueError as e:
        assert str(DEM_MAX_VERTS) in str(e)
    else:
        raise AssertionError("more than 60,000 corners must be refused")


def run_self_check() -> int:
    _check_shared_corners()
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


def _ratio(text: str) -> float:
    value = float(text)
    if not 0.0 < value <= 1.0:
        raise argparse.ArgumentTypeError("must be above 0 and at most 1")
    return value


def main(argv: Optional[Sequence[str]] = None) -> int:
    parser = argparse.ArgumentParser(description="Defending Earth DEM1 v1 binary model exporter")
    parser.add_argument("--self-check", action="store_true", help="Run standalone DEM1 binary layout self-check")
    parser.add_argument("--write-sample", type=Path, help="Write a sample DEM1 v1 fixture to the given path")
    parser.add_argument("--skinned", action="store_true", help="With --write-sample, emit 2-bone 24 Hz skinned Tender")
    parser.add_argument("--export", metavar="NAME", help="Object or collection to export (inside Blender)")
    parser.add_argument("--out", type=Path, help="With --export: the .dem file to write")
    parser.add_argument("--scale-id", help="Id in scale_sheet.json; also gives the footprint (default: the --export name)")
    parser.add_argument("--lod1", metavar="NAME", help="Object or collection to use as the far, lighter model")
    parser.add_argument("--lod1-ratio", type=_ratio, help="Or: make the far model by decimating the near one this much")
    parser.add_argument("--decimate", type=_ratio, help="Collapse-decimate every mesh to this share of its triangles")
    parser.add_argument("--armature", metavar="NAME", help="Armature object: write bones and per-corner weights")
    parser.add_argument("--action", metavar="NAME", action="append", default=[], help="Action to write as a clip; repeatable")
    parser.add_argument("--tint", metavar="MATERIAL", action="append", default=[],
                        help="Material the game may tint (same as dem_tint = 1 on it); repeatable")
    args = parser.parse_args(argv)

    if args.self_check:
        return run_self_check()
    if args.write_sample is not None:
        asset = build_sample_skinned_tender() if args.skinned else build_sample_static_cinder()
        data = asset.to_bytes()
        args.write_sample.parent.mkdir(parents=True, exist_ok=True)
        args.write_sample.write_bytes(data)
        return 0

    if args.export is not None:
        if bpy is None:
            parser.error("--export only works inside Blender (see the top of this file)")
        if args.out is None:
            parser.error("--export needs --out")
        try:
            if args.scale_id is None:
                print(f"export_dem: warning: no --scale-id; using {args.export!r} and a 1 by 1 footprint")
            export_blender_object_to_dem(
                args.export,
                args.out,
                args.scale_id or args.export,
                footprint=scale_sheet_footprint(args.scale_id) if args.scale_id else (1, 1),
                lod1_obj_name=args.lod1,
                armature_name=args.armature,
                action_names=args.action,
                decimate=args.decimate,
                lod1_ratio=args.lod1_ratio,
                tint_materials=args.tint,
            )
        except ValueError as e:
            print(f"export_dem: ERROR: {e}", file=sys.stderr)
            return 1
        except Exception:  # Blender would otherwise print this and still exit with 0
            traceback.print_exc()
            return 1
        return 0

    return run_self_check()


def _script_args() -> Optional[List[str]]:
    """Blender keeps its own arguments in sys.argv; ours follow `--`."""
    if bpy is None:
        return None
    return sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []


if __name__ == "__main__":
    sys.exit(main(_script_args()))
