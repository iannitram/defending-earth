"""Shared MPFB2 CC0 head builder for H2 (head), H3 (portraits), and R2 (dress).

Reads verified CC0 data from `source_assets/mpfb2_cc0/`:
  - 3dobjs/base.obj (19,158 verts, 18,486 quad faces, decimetres)
  - mesh_metadata/basemesh_vertex_groups.json
  - targets/<folder>/<name>.target.gz

Coordinate transform from base.obj (x, y, z) in decimetres (+X left, +Y up, +Z front)
to Blender Z-up metres facing -Y standing on Z = 0:
  X_bl = s * x
  Y_bl = -s * z
  Z_bl = s * (y - GROUND_Y_OBJ)
Determinant is +1, preserving quad face winding and outward normals.
"""
import gzip
import json
import math
import os
import random
from typing import Dict, List, Optional, Sequence, Tuple

import bpy
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
MPFB2_ROOT = os.path.normpath(os.path.join(HERE, "..", "..", "..", "mpfb2_cc0"))
BASE_OBJ_PATH = os.path.join(MPFB2_ROOT, "3dobjs", "base.obj")
VGROUPS_PATH = os.path.join(MPFB2_ROOT, "mesh_metadata", "basemesh_vertex_groups.json")
TARGETS_DIR = os.path.join(MPFB2_ROOT, "targets")
SLIDERS_PATH = os.path.join(HERE, "sliders.json")

GROUND_Y_OBJ = -8.1676
BODY_SCALE = 0.1045  # bare head top ~1.741 m; with helmet cover total height = 1.800 m

SKIN_TONES = [
    "#e8c9b0",  # 1: very light
    "#d4a888",  # 2: light
    "#b98a66",  # 3: medium-light
    "#96694a",  # 4: medium
    "#6f4a33",  # 5: deep
    "#4a3122",  # 6: very deep
]

IRIS_COLOURS = {
    "dark_brown": "#2b1d14",
    "brown": "#4e331f",
    "hazel": "#6f5d34",
    "grey": "#6d767d",
    "blue": "#48657f",
}
_IRIS_KEYS = list(IRIS_COLOURS.keys())

_CACHE_BASE: Optional[dict] = None
_CACHE_SLIDERS: Optional[List[dict]] = None
_CACHE_TARGETS: Dict[str, List[Tuple[int, float, float, float]]] = {}


def _hex_to_linear(hex_str: str) -> Tuple[float, float, float, float]:
    h = hex_str.strip().lstrip("#")
    if len(h) != 6:
        raise ValueError(f"Invalid hex colour: {hex_str}")
    def srgb_to_lin(c: float) -> float:
        return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4
    r = srgb_to_lin(int(h[0:2], 16) / 255.0)
    g = srgb_to_lin(int(h[2:4], 16) / 255.0)
    b = srgb_to_lin(int(h[4:6], 16) / 255.0)
    return (r, g, b, 1.0)


def _scale_rgba(rgba: Tuple[float, float, float, float], factor: float) -> Tuple[float, float, float, float]:
    return (
        max(0.0, min(1.0, rgba[0] * factor)),
        max(0.0, min(1.0, rgba[1] * factor)),
        max(0.0, min(1.0, rgba[2] * factor)),
        rgba[3],
    )


def _mix_rgba(
    a: Tuple[float, float, float, float],
    b: Tuple[float, float, float, float],
    t: float,
) -> Tuple[float, float, float, float]:
    t = max(0.0, min(1.0, t))
    return (
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    )


def load_slider_specs() -> List[dict]:
    global _CACHE_SLIDERS
    if _CACHE_SLIDERS is None:
        with open(SLIDERS_PATH, "r", encoding="utf-8") as f:
            data = json.load(f)
        _CACHE_SLIDERS = data["sliders"]
    return _CACHE_SLIDERS


SLIDER_SPECS = load_slider_specs()
_SLIDER_BY_KEY = {s["key"]: s for s in SLIDER_SPECS}
_SLIDER_BY_NAME = {s["name"].lower(): s for s in SLIDER_SPECS}


def resolve_skin_tone(skin_tone=3) -> str:
    """Accept 1..6 (1-based index), 0 (clamped to 1), or a #rrggbb hex string."""
    if isinstance(skin_tone, str):
        if skin_tone.startswith("#") and len(skin_tone) == 7:
            return skin_tone
        if skin_tone.isdigit():
            skin_tone = int(skin_tone)
        else:
            raise ValueError(f"Unrecognised skin_tone: {skin_tone!r}")
    if isinstance(skin_tone, int):
        idx = max(1, min(len(SKIN_TONES), skin_tone)) - 1
        return SKIN_TONES[idx]
    raise ValueError(f"Invalid skin_tone type: {type(skin_tone)}")


def resolve_iris(iris="brown", seed: Optional[int] = None) -> Tuple[str, str]:
    """Return (iris_name, hex_colour). Accepts key, int index, #hex, or None (from seed)."""
    if iris is None:
        rng = random.Random(0 if seed is None else seed + 7919)
        key = rng.choice(_IRIS_KEYS)
        return key, IRIS_COLOURS[key]
    if isinstance(iris, int):
        if 1 <= iris <= len(_IRIS_KEYS):
            key = _IRIS_KEYS[iris - 1]
        else:
            key = _IRIS_KEYS[iris % len(_IRIS_KEYS)]
        return key, IRIS_COLOURS[key]
    if isinstance(iris, str):
        low = iris.strip().lower().replace(" ", "_")
        if low.startswith("#") and len(low) == 7:
            return "custom", low
        if low in IRIS_COLOURS:
            return low, IRIS_COLOURS[low]
        for k, v in IRIS_COLOURS.items():
            if low in k or k in low:
                return k, v
    return "brown", IRIS_COLOURS["brown"]


def random_values(seed: int, binary_extremes: bool = False) -> Dict[str, float]:
    """Deterministic slider dictionary in [-1.0, +1.0] for all 26 sliders."""
    rng = random.Random(seed)
    out: Dict[str, float] = {}
    for spec in SLIDER_SPECS:
        if binary_extremes:
            out[spec["key"]] = -1.0 if rng.random() < 0.5 else 1.0
        else:
            v = rng.triangular(-1.0, 1.0, 0.0)
            out[spec["key"]] = round(max(-1.0, min(1.0, v)), 4)
    return out


def _expand_ranges(ranges: Sequence[Sequence[int]]) -> List[int]:
    out: List[int] = []
    for a, b in ranges:
        out.extend(range(int(a), int(b) + 1))
    return out


def load_base_obj() -> dict:
    """Load and cache base.obj vertices, UVs, group faces, and vertex group indices."""
    global _CACHE_BASE
    if _CACHE_BASE is not None:
        return _CACHE_BASE

    verts: List[Tuple[float, float, float]] = []
    uvs: List[Tuple[float, float]] = []
    group_faces: Dict[str, List[List[int]]] = {}
    group_face_uvs: Dict[str, List[List[int]]] = {}
    cur_g = "default"

    with open(BASE_OBJ_PATH, "r", encoding="utf-8") as f:
        for line in f:
            if line.startswith("v "):
                parts = line.split()
                verts.append((float(parts[1]), float(parts[2]), float(parts[3])))
            elif line.startswith("vt "):
                parts = line.split()
                uvs.append((float(parts[1]), float(parts[2])))
            elif line.startswith("g "):
                cur_g = line.strip().split(None, 1)[1]
            elif line.startswith("f "):
                v_idxs: List[int] = []
                uv_idxs: List[int] = []
                for tok in line.split()[1:]:
                    segs = tok.split("/")
                    v_idxs.append(int(segs[0]) - 1)
                    if len(segs) >= 2 and segs[1]:
                        uv_idxs.append(int(segs[1]) - 1)
                    else:
                        uv_idxs.append(-1)
                group_faces.setdefault(cur_g, []).append(v_idxs)
                group_face_uvs.setdefault(cur_g, []).append(uv_idxs)

    with open(VGROUPS_PATH, "r", encoding="utf-8") as f:
        raw_vg = json.load(f)

    vgroups: Dict[str, List[int]] = {k: _expand_ranges(v) for k, v in raw_vg.items()}

    def _center(gname: str) -> Tuple[float, float, float]:
        idxs = vgroups[gname]
        n = float(len(idxs))
        return (
            sum(verts[i][0] for i in idxs) / n,
            sum(verts[i][1] for i in idxs) / n,
            sum(verts[i][2] for i in idxs) / n,
        )

    joint_centers = {
        k: _center(k)
        for k in vgroups
        if k.startswith("joint-") or k in ("helper-l-eye", "helper-r-eye")
    }

    _CACHE_BASE = {
        "verts": verts,
        "uvs": uvs,
        "group_faces": group_faces,
        "group_face_uvs": group_face_uvs,
        "vgroups": vgroups,
        "joint_centers": joint_centers,
    }
    return _CACHE_BASE


def load_target_deltas(rel_path: str) -> List[Tuple[int, float, float, float]]:
    """Load and cache sparse (vi, dx, dy, dz) morph deltas from a .target.gz file."""
    if rel_path in _CACHE_TARGETS:
        return _CACHE_TARGETS[rel_path]
    full_path = os.path.join(TARGETS_DIR, rel_path)
    deltas: List[Tuple[int, float, float, float]] = []
    with gzip.open(full_path, "rt", encoding="utf-8") as f:
        for line in f:
            s = line.strip()
            if not s or s.startswith("#"):
                continue
            parts = s.split()
            if len(parts) < 4:
                continue
            vi = int(parts[0])
            deltas.append((vi, float(parts[1]), float(parts[2]), float(parts[3])))
    _CACHE_TARGETS[rel_path] = deltas
    return deltas


def obj_to_blender(
    x: float,
    y: float,
    z: float,
    scale: float = BODY_SCALE,
    ground_y_obj: float = GROUND_Y_OBJ,
) -> Vector:
    """Right-handed transform: base.obj (dm, +X left, +Y up, +Z front) -> Blender (m, Z-up, -Y front)."""
    return Vector((scale * x, -scale * z, scale * (y - ground_y_obj)))


def normalise_values(values: Optional[dict]) -> Dict[str, float]:
    """Convert display names or keys into a clean {snake_key: clamped_float} dict for all 26 sliders."""
    out = {s["key"]: 0.0 for s in SLIDER_SPECS}
    if not values:
        return out
    for k, raw in values.items():
        if raw is None:
            continue
        spec = _SLIDER_BY_KEY.get(k)
        if spec is None:
            spec = _SLIDER_BY_NAME.get(str(k).strip().lower())
        if spec is None:
            continue
        out[spec["key"]] = max(-1.0, min(1.0, float(raw)))
    return out


def apply_sliders(
    base_verts: Sequence[Tuple[float, float, float]],
    values: Optional[dict],
    damping_threshold: int = 8,
) -> Tuple[List[List[float]], Dict[str, float]]:
    """Apply the 26 slider morph deltas in base.obj space.

    When more than `damping_threshold` sliders are simultaneously active at high
    magnitude (for example all 26 at +-1 in extremes), apply gentle L2 norm damping
    so the combined displacement stays natural and avoids self-intersection.
    """
    norm = normalise_values(values)
    active = [v for v in norm.values() if abs(v) > 1e-4]
    damp = 1.0
    if len(active) > damping_threshold:
        l2 = math.sqrt(sum(v * v for v in active))
        target_l2 = 2.65
        if l2 > target_l2:
            damp = max(0.52, target_l2 / l2)

    out = [list(v) for v in base_verts]
    n_verts = len(out)

    for spec in SLIDER_SPECS:
        val = norm[spec["key"]]
        if abs(val) < 1e-5:
            continue
        if val < 0.0:
            w = (-val) * float(spec.get("limit_neg", 0.70)) * damp
            files = spec["neg_files"]
        else:
            w = val * float(spec.get("limit_pos", 0.70)) * damp
            files = spec["pos_files"]
        for rel in files:
            for vi, dx, dy, dz in load_target_deltas(rel):
                if 0 <= vi < n_verts:
                    out[vi][0] += w * dx
                    out[vi][1] += w * dy
                    out[vi][2] += w * dz

    return out, norm


def _find_socket_neighbors(
    base_verts: Sequence[Tuple[float, float, float]],
    body_verts_set: set,
    eye_center: Tuple[float, float, float],
    radius_dm: float = 0.24,
) -> List[int]:
    ex, ey, ez = eye_center
    r2 = radius_dm * radius_dm
    nbrs: List[int] = []
    for vi in body_verts_set:
        vx, vy, vz = base_verts[vi]
        if vz < ez - 0.05:
            continue
        d2 = (vx - ex) ** 2 + (vy - ey) ** 2 + (vz - ez) ** 2
        if d2 <= r2:
            nbrs.append(vi)
    return nbrs


def _build_skin_material(
    name: str,
    skin_hex: str,
    wear_stage: Optional[int] = None,
    scar: bool = False,
    stubble: bool = False,
    head_center_obj_bl: Vector = Vector((0.0, -0.05, 1.60)),
    scale: float = BODY_SCALE,
) -> bpy.types.Material:
    mat = bpy.data.materials.new(name=name)
    mat.use_nodes = True
    nt = mat.node_tree
    nodes = nt.nodes
    links = nt.links
    nodes.clear()

    out = nodes.new("ShaderNodeOutputMaterial")
    out.location = (900, 0)

    bsdf = nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.location = (560, 0)
    bsdf.inputs["Subsurface Weight"].default_value = 0.28
    bsdf.inputs["Subsurface Scale"].default_value = 0.008
    bsdf.inputs["Specular IOR Level"].default_value = 0.48
    bsdf.inputs["Roughness"].default_value = 0.48
    links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    base_lin = _hex_to_linear(skin_hex)
    flush_lin = _mix_rgba(base_lin, (0.42, 0.12, 0.09, 1.0), 0.34)
    lip_lin = _mix_rgba(base_lin, (0.34, 0.10, 0.09, 1.0), 0.45)

    tex_coord = nodes.new("ShaderNodeTexCoord")
    tex_coord.location = (-980, 0)

    sep = nodes.new("ShaderNodeSeparateXYZ")
    sep.location = (-740, -140)
    links.new(tex_coord.outputs["Object"], sep.inputs["Vector"])

    noise_pore = nodes.new("ShaderNodeTexNoise")
    noise_pore.location = (-560, -420)
    noise_pore.inputs["Scale"].default_value = 260.0
    noise_pore.inputs["Detail"].default_value = 5.0
    noise_pore.inputs["Roughness"].default_value = 0.62
    links.new(tex_coord.outputs["Object"], noise_pore.inputs["Vector"])

    noise_var = nodes.new("ShaderNodeTexNoise")
    noise_var.location = (-560, 220)
    noise_var.inputs["Scale"].default_value = 18.0
    noise_var.inputs["Detail"].default_value = 3.0
    links.new(tex_coord.outputs["Object"], noise_var.inputs["Vector"])

    mix_base = nodes.new("ShaderNodeMix")
    mix_base.data_type = "RGBA"
    mix_base.location = (-260, 260)
    mix_base.inputs["A"].default_value = _scale_rgba(base_lin, 0.96)
    mix_base.inputs["B"].default_value = _scale_rgba(base_lin, 1.05)
    links.new(noise_var.outputs["Fac"], mix_base.inputs["Factor"])

    eye_z = head_center_obj_bl.z
    nose_z = eye_z - 0.38 * scale
    lip_z = eye_z - 0.72 * scale

    sub_nose = nodes.new("ShaderNodeMath")
    sub_nose.operation = "SUBTRACT"
    sub_nose.location = (-500, -40)
    sub_nose.inputs[1].default_value = nose_z
    links.new(sep.outputs["Z"], sub_nose.inputs[0])

    abs_nose = nodes.new("ShaderNodeMath")
    abs_nose.operation = "ABSOLUTE"
    abs_nose.location = (-320, -40)
    links.new(sub_nose.outputs["Value"], abs_nose.inputs[0])

    map_flush = nodes.new("ShaderNodeMapRange")
    map_flush.location = (-140, -40)
    map_flush.inputs["From Min"].default_value = 0.0
    map_flush.inputs["From Max"].default_value = 0.65 * scale
    map_flush.inputs["To Min"].default_value = 0.32
    map_flush.inputs["To Max"].default_value = 0.0
    map_flush.clamp = True
    links.new(abs_nose.outputs["Value"], map_flush.inputs["Value"])

    map_front = nodes.new("ShaderNodeMapRange")
    map_front.location = (-320, 120)
    map_front.inputs["From Min"].default_value = head_center_obj_bl.y + 0.02
    map_front.inputs["From Max"].default_value = head_center_obj_bl.y - 0.05
    map_front.inputs["To Min"].default_value = 0.0
    map_front.inputs["To Max"].default_value = 1.0
    map_front.clamp = True
    links.new(sep.outputs["Y"], map_front.inputs["Value"])

    flush_fac = nodes.new("ShaderNodeMath")
    flush_fac.operation = "MULTIPLY"
    flush_fac.location = (40, 60)
    links.new(map_flush.outputs["Result"], flush_fac.inputs[0])
    links.new(map_front.outputs["Result"], flush_fac.inputs[1])

    mix_flush = nodes.new("ShaderNodeMix")
    mix_flush.data_type = "RGBA"
    mix_flush.location = (200, 220)
    mix_flush.inputs["B"].default_value = flush_lin
    links.new(flush_fac.outputs["Value"], mix_flush.inputs["Factor"])
    links.new(mix_base.outputs["Result"], mix_flush.inputs["A"])

    cur_color_socket = mix_flush.outputs["Result"]

    sub_lip = nodes.new("ShaderNodeMath")
    sub_lip.operation = "SUBTRACT"
    sub_lip.location = (-500, -220)
    sub_lip.inputs[1].default_value = lip_z
    links.new(sep.outputs["Z"], sub_lip.inputs[0])

    abs_lip = nodes.new("ShaderNodeMath")
    abs_lip.operation = "ABSOLUTE"
    abs_lip.location = (-320, -220)
    links.new(sub_lip.outputs["Value"], abs_lip.inputs[0])

    map_lip_z = nodes.new("ShaderNodeMapRange")
    map_lip_z.location = (-140, -220)
    map_lip_z.inputs["From Min"].default_value = 0.0
    map_lip_z.inputs["From Max"].default_value = 0.14 * scale
    map_lip_z.inputs["To Min"].default_value = 0.42
    map_lip_z.inputs["To Max"].default_value = 0.0
    map_lip_z.clamp = True
    links.new(abs_lip.outputs["Value"], map_lip_z.inputs["Value"])

    abs_x = nodes.new("ShaderNodeMath")
    abs_x.operation = "ABSOLUTE"
    abs_x.location = (-320, -340)
    links.new(sep.outputs["X"], abs_x.inputs[0])

    map_lip_x = nodes.new("ShaderNodeMapRange")
    map_lip_x.location = (-140, -340)
    map_lip_x.inputs["From Min"].default_value = 0.0
    map_lip_x.inputs["From Max"].default_value = 0.28 * scale
    map_lip_x.inputs["To Min"].default_value = 1.0
    map_lip_x.inputs["To Max"].default_value = 0.0
    map_lip_x.clamp = True
    links.new(abs_x.outputs["Value"], map_lip_x.inputs["Value"])

    lip_mul1 = nodes.new("ShaderNodeMath")
    lip_mul1.operation = "MULTIPLY"
    lip_mul1.location = (30, -240)
    links.new(map_lip_z.outputs["Result"], lip_mul1.inputs[0])
    links.new(map_lip_x.outputs["Result"], lip_mul1.inputs[1])

    lip_mul2 = nodes.new("ShaderNodeMath")
    lip_mul2.operation = "MULTIPLY"
    lip_mul2.location = (180, -200)
    links.new(lip_mul1.outputs["Value"], lip_mul2.inputs[0])
    links.new(map_front.outputs["Result"], lip_mul2.inputs[1])

    mix_lip = nodes.new("ShaderNodeMix")
    mix_lip.data_type = "RGBA"
    mix_lip.location = (330, 200)
    mix_lip.inputs["B"].default_value = lip_lin
    links.new(lip_mul2.outputs["Value"], mix_lip.inputs["Factor"])
    links.new(cur_color_socket, mix_lip.inputs["A"])
    cur_color_socket = mix_lip.outputs["Result"]

    bump_strength = 0.055
    if wear_stage is not None and wear_stage > 0:
        w = max(0.0, min(1.0, float(wear_stage) / 4.0))
        dust_noise = nodes.new("ShaderNodeTexNoise")
        dust_noise.location = (-120, 420)
        dust_noise.inputs["Scale"].default_value = 28.0
        dust_noise.inputs["Detail"].default_value = 6.0
        links.new(tex_coord.outputs["Object"], dust_noise.inputs["Vector"])

        dust_ramp = nodes.new("ShaderNodeMapRange")
        dust_ramp.location = (80, 420)
        dust_ramp.inputs["From Min"].default_value = 0.45
        dust_ramp.inputs["From Max"].default_value = 0.85
        dust_ramp.inputs["To Min"].default_value = 0.0
        dust_ramp.inputs["To Max"].default_value = 0.34 * w
        dust_ramp.clamp = True
        links.new(dust_noise.outputs["Fac"], dust_ramp.inputs["Value"])

        mix_wear = nodes.new("ShaderNodeMix")
        mix_wear.data_type = "RGBA"
        mix_wear.location = (430, 260)
        mix_wear.inputs["B"].default_value = _mix_rgba(base_lin, (0.20, 0.17, 0.14, 1.0), 0.72)
        links.new(dust_ramp.outputs["Result"], mix_wear.inputs["Factor"])
        links.new(cur_color_socket, mix_wear.inputs["A"])
        cur_color_socket = mix_wear.outputs["Result"]
        bump_strength = 0.055 + 0.06 * w

    if stubble:
        stb_noise = nodes.new("ShaderNodeTexNoise")
        stb_noise.location = (-120, -560)
        stb_noise.inputs["Scale"].default_value = 520.0
        stb_noise.inputs["Detail"].default_value = 4.0
        links.new(tex_coord.outputs["Object"], stb_noise.inputs["Vector"])

        map_stb_z = nodes.new("ShaderNodeMapRange")
        map_stb_z.location = (-120, -720)
        map_stb_z.inputs["From Min"].default_value = lip_z + 0.02 * scale
        map_stb_z.inputs["From Max"].default_value = lip_z - 0.12 * scale
        map_stb_z.inputs["To Min"].default_value = 0.0
        map_stb_z.inputs["To Max"].default_value = 0.42
        map_stb_z.clamp = True
        links.new(sep.outputs["Z"], map_stb_z.inputs["Value"])

        stb_mul = nodes.new("ShaderNodeMath")
        stb_mul.operation = "MULTIPLY"
        stb_mul.location = (120, -600)
        links.new(map_stb_z.outputs["Result"], stb_mul.inputs[0])
        links.new(stb_noise.outputs["Fac"], stb_mul.inputs[1])

        stb_mul2 = nodes.new("ShaderNodeMath")
        stb_mul2.operation = "MULTIPLY"
        stb_mul2.location = (270, -560)
        links.new(stb_mul.outputs["Value"], stb_mul2.inputs[0])
        links.new(map_front.outputs["Result"], stb_mul2.inputs[1])

        mix_stb = nodes.new("ShaderNodeMix")
        mix_stb.data_type = "RGBA"
        mix_stb.location = (450, 80)
        mix_stb.inputs["B"].default_value = _scale_rgba(base_lin, 0.34)
        links.new(stb_mul2.outputs["Value"], mix_stb.inputs["Factor"])
        links.new(cur_color_socket, mix_stb.inputs["A"])
        cur_color_socket = mix_stb.outputs["Result"]

    if scar:
        sx = head_center_obj_bl.x + 0.048
        sz = eye_z + 0.026
        sub_sx = nodes.new("ShaderNodeMath")
        sub_sx.operation = "SUBTRACT"
        sub_sx.location = (-360, 560)
        sub_sx.inputs[1].default_value = sx
        links.new(sep.outputs["X"], sub_sx.inputs[0])

        abs_sx = nodes.new("ShaderNodeMath")
        abs_sx.operation = "ABSOLUTE"
        abs_sx.location = (-180, 560)
        links.new(sub_sx.outputs["Value"], abs_sx.inputs[0])

        map_sx = nodes.new("ShaderNodeMapRange")
        map_sx.location = (-20, 560)
        map_sx.inputs["From Min"].default_value = 0.0025
        map_sx.inputs["From Max"].default_value = 0.0045
        map_sx.inputs["To Min"].default_value = 1.0
        map_sx.inputs["To Max"].default_value = 0.0
        map_sx.clamp = True
        links.new(abs_sx.outputs["Value"], map_sx.inputs["Value"])

        sub_sz = nodes.new("ShaderNodeMath")
        sub_sz.operation = "SUBTRACT"
        sub_sz.location = (-360, 720)
        sub_sz.inputs[1].default_value = sz
        links.new(sep.outputs["Z"], sub_sz.inputs[0])

        abs_sz = nodes.new("ShaderNodeMath")
        abs_sz.operation = "ABSOLUTE"
        abs_sz.location = (-180, 720)
        links.new(sub_sz.outputs["Value"], abs_sz.inputs[0])

        map_sz = nodes.new("ShaderNodeMapRange")
        map_sz.location = (-20, 720)
        map_sz.inputs["From Min"].default_value = 0.012
        map_sz.inputs["From Max"].default_value = 0.016
        map_sz.inputs["To Min"].default_value = 1.0
        map_sz.inputs["To Max"].default_value = 0.0
        map_sz.clamp = True
        links.new(abs_sz.outputs["Value"], map_sz.inputs["Value"])

        sc_mul1 = nodes.new("ShaderNodeMath")
        sc_mul1.operation = "MULTIPLY"
        sc_mul1.location = (160, 640)
        links.new(map_sx.outputs["Result"], sc_mul1.inputs[0])
        links.new(map_sz.outputs["Result"], sc_mul1.inputs[1])

        sc_mul2 = nodes.new("ShaderNodeMath")
        sc_mul2.operation = "MULTIPLY"
        sc_mul2.location = (310, 600)
        links.new(sc_mul1.outputs["Value"], sc_mul2.inputs[0])
        links.new(map_front.outputs["Result"], sc_mul2.inputs[1])

        mix_scar = nodes.new("ShaderNodeMix")
        mix_scar.data_type = "RGBA"
        mix_scar.location = (470, 420)
        mix_scar.inputs["B"].default_value = _mix_rgba(base_lin, (0.78, 0.70, 0.64, 1.0), 0.55)
        links.new(sc_mul2.outputs["Value"], mix_scar.inputs["Factor"])
        links.new(cur_color_socket, mix_scar.inputs["A"])
        cur_color_socket = mix_scar.outputs["Result"]

    links.new(cur_color_socket, bsdf.inputs["Base Color"])

    map_rough = nodes.new("ShaderNodeMapRange")
    map_rough.location = (220, -400)
    map_rough.inputs["From Min"].default_value = 0.25
    map_rough.inputs["From Max"].default_value = 0.75
    map_rough.inputs["To Min"].default_value = 0.42
    map_rough.inputs["To Max"].default_value = 0.55
    map_rough.clamp = True
    links.new(noise_pore.outputs["Fac"], map_rough.inputs["Value"])
    links.new(map_rough.outputs["Result"], bsdf.inputs["Roughness"])

    bump = nodes.new("ShaderNodeBump")
    bump.location = (320, -520)
    bump.inputs["Strength"].default_value = bump_strength
    bump.inputs["Distance"].default_value = 0.0012
    links.new(noise_pore.outputs["Fac"], bump.inputs["Height"])
    links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])

    return mat


def _build_eye_material(name: str, iris_hex: str) -> bpy.types.Material:
    """Procedural eyeball shader oriented along local -Y (front)."""
    mat = bpy.data.materials.new(name=name)
    mat.use_nodes = True
    nt = mat.node_tree
    nodes = nt.nodes
    links = nt.links
    nodes.clear()

    out = nodes.new("ShaderNodeOutputMaterial")
    out.location = (760, 0)

    bsdf = nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.location = (460, 0)
    bsdf.inputs["Roughness"].default_value = 0.06
    bsdf.inputs["Specular IOR Level"].default_value = 0.65
    bsdf.inputs["Coat Weight"].default_value = 0.85
    bsdf.inputs["Coat Roughness"].default_value = 0.03
    links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    tc = nodes.new("ShaderNodeTexCoord")
    tc.location = (-780, 0)

    sep = nodes.new("ShaderNodeSeparateXYZ")
    sep.location = (-560, 0)
    links.new(tc.outputs["Normal"], sep.inputs["Vector"])

    x2 = nodes.new("ShaderNodeMath")
    x2.operation = "MULTIPLY"
    x2.location = (-360, 120)
    links.new(sep.outputs["X"], x2.inputs[0])
    links.new(sep.outputs["X"], x2.inputs[1])

    z2 = nodes.new("ShaderNodeMath")
    z2.operation = "MULTIPLY"
    z2.location = (-360, -20)
    links.new(sep.outputs["Z"], z2.inputs[0])
    links.new(sep.outputs["Z"], z2.inputs[1])

    r2 = nodes.new("ShaderNodeMath")
    r2.operation = "ADD"
    r2.location = (-190, 60)
    links.new(x2.outputs["Value"], r2.inputs[0])
    links.new(z2.outputs["Value"], r2.inputs[1])

    rad = nodes.new("ShaderNodeMath")
    rad.operation = "SQRT"
    rad.location = (-20, 60)
    links.new(r2.outputs["Value"], rad.inputs[0])

    fib_noise = nodes.new("ShaderNodeTexNoise")
    fib_noise.location = (-360, -240)
    fib_noise.inputs["Scale"].default_value = 42.0
    fib_noise.inputs["Detail"].default_value = 4.0
    links.new(tc.outputs["Normal"], fib_noise.inputs["Vector"])

    iris_lin = _hex_to_linear(iris_hex)
    iris_dark = _scale_rgba(iris_lin, 0.42)
    limbus_lin = _scale_rgba(iris_lin, 0.22)
    sclera_lin = (0.76, 0.72, 0.69, 1.0)
    pupil_lin = (0.015, 0.015, 0.018, 1.0)

    mix_iris_fib = nodes.new("ShaderNodeMix")
    mix_iris_fib.data_type = "RGBA"
    mix_iris_fib.location = (-20, -220)
    mix_iris_fib.inputs["A"].default_value = iris_dark
    mix_iris_fib.inputs["B"].default_value = _scale_rgba(iris_lin, 1.25)
    links.new(fib_noise.outputs["Fac"], mix_iris_fib.inputs["Factor"])

    ramp = nodes.new("ShaderNodeValToRGB")
    ramp.location = (180, 120)
    elems = ramp.color_ramp.elements
    elems[0].position = 0.16
    elems[0].color = pupil_lin
    elems[1].position = 0.50
    elems[1].color = sclera_lin
    e_iris = ramp.color_ramp.elements.new(0.22)
    e_iris.color = iris_lin
    e_limbus = ramp.color_ramp.elements.new(0.45)
    e_limbus.color = limbus_lin
    links.new(rad.outputs["Value"], ramp.inputs["Fac"])

    iris_band = nodes.new("ShaderNodeMapRange")
    iris_band.location = (120, -140)
    iris_band.inputs["From Min"].default_value = 0.46
    iris_band.inputs["From Max"].default_value = 0.20
    iris_band.inputs["To Min"].default_value = 0.0
    iris_band.inputs["To Max"].default_value = 0.55
    iris_band.clamp = True
    links.new(rad.outputs["Value"], iris_band.inputs["Value"])

    front_mask = nodes.new("ShaderNodeMapRange")
    front_mask.location = (-20, 260)
    front_mask.inputs["From Min"].default_value = 0.0
    front_mask.inputs["From Max"].default_value = -0.15
    front_mask.inputs["To Min"].default_value = 0.0
    front_mask.inputs["To Max"].default_value = 1.0
    front_mask.clamp = True
    links.new(sep.outputs["Y"], front_mask.inputs["Value"])

    fib_mul = nodes.new("ShaderNodeMath")
    fib_mul.operation = "MULTIPLY"
    fib_mul.location = (270, -160)
    links.new(iris_band.outputs["Result"], fib_mul.inputs[0])
    links.new(front_mask.outputs["Result"], fib_mul.inputs[1])

    mix_final = nodes.new("ShaderNodeMix")
    mix_final.data_type = "RGBA"
    mix_final.location = (300, 120)
    links.new(fib_mul.outputs["Value"], mix_final.inputs["Factor"])
    links.new(ramp.outputs["Color"], mix_final.inputs["A"])
    links.new(mix_iris_fib.outputs["Result"], mix_final.inputs["B"])

    links.new(mix_final.outputs["Result"], bsdf.inputs["Base Color"])
    return mat


def _build_cap_material(name: str = "head_cap_mat") -> bpy.types.Material:
    mat = bpy.data.materials.new(name=name)
    mat.use_nodes = True
    nt = mat.node_tree
    nodes = nt.nodes
    links = nt.links
    nodes.clear()

    out = nodes.new("ShaderNodeOutputMaterial")
    out.location = (520, 0)
    bsdf = nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.location = (220, 0)
    bsdf.inputs["Base Color"].default_value = _hex_to_linear("#343739")
    bsdf.inputs["Roughness"].default_value = 0.88
    bsdf.inputs["Specular IOR Level"].default_value = 0.25
    links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    tc = nodes.new("ShaderNodeTexCoord")
    tc.location = (-360, -140)
    noise = nodes.new("ShaderNodeTexNoise")
    noise.location = (-160, -140)
    noise.inputs["Scale"].default_value = 420.0
    noise.inputs["Detail"].default_value = 3.0
    links.new(tc.outputs["Object"], noise.inputs["Vector"])

    bump = nodes.new("ShaderNodeBump")
    bump.location = (20, -140)
    bump.inputs["Strength"].default_value = 0.08
    bump.inputs["Distance"].default_value = 0.001
    links.new(noise.outputs["Fac"], bump.inputs["Height"])
    links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])

    return mat


def _create_mesh_from_group(
    name: str,
    verts_obj: Sequence[Sequence[float]],
    faces_raw: Sequence[Sequence[int]],
    scale: float,
    collection: bpy.types.Collection,
    keep_vert_pred=None,
    origin_bl: Optional[Vector] = None,
    normal_offset_m: float = 0.0,
    smooth: bool = True,
) -> bpy.types.Object:
    """Create a Blender mesh object from a subset of base.obj faces."""
    kept_faces = []
    if keep_vert_pred is None:
        kept_faces = list(faces_raw)
    else:
        for f in faces_raw:
            if all(keep_vert_pred(vi) for vi in f):
                kept_faces.append(f)

    remap: Dict[int, int] = {}
    new_verts: List[Vector] = []
    new_faces: List[List[int]] = []

    for f in kept_faces:
        nf = []
        for vi in f:
            idx = remap.get(vi)
            if idx is None:
                idx = len(new_verts)
                remap[vi] = idx
                v_bl = obj_to_blender(verts_obj[vi][0], verts_obj[vi][1], verts_obj[vi][2], scale=scale)
                if origin_bl is not None:
                    v_bl = v_bl - origin_bl
                new_verts.append(v_bl)
            nf.append(idx)
        new_faces.append(nf)

    mesh = bpy.data.meshes.new(name + "_mesh")
    mesh.from_pydata([tuple(v) for v in new_verts], [], new_faces)
    mesh.update()

    if normal_offset_m != 0.0:
        for v in mesh.vertices:
            v.co = v.co + v.normal * normal_offset_m
        mesh.update()

    if smooth:
        mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))

    obj = bpy.data.objects.new(name, mesh)
    if origin_bl is not None:
        obj.location = origin_bl
    collection.objects.link(obj)
    return obj


def build_head(
    values: Optional[dict] = None,
    skin_tone=3,
    iris="brown",
    seed: Optional[int] = None,
    collection: Optional[bpy.types.Collection] = None,
    include_cap: bool = True,
    cut_y_dm: float = 4.55,
    wear_stage: Optional[int] = None,
    scar: bool = False,
    stubble: bool = False,
    lid_open_delta: float = 0.0,
    gaze_yaw_deg: float = 0.0,
    gaze_focus_m: Optional[Vector] = None,
    scale: float = BODY_SCALE,
    name_prefix: str = "head",
) -> dict:
    """Build a morphed MPFB2 CC0 head, neck, shoulders, eyeballs, and optional skull cap."""
    data = load_base_obj()
    base_verts = data["verts"]
    group_faces = data["group_faces"]
    vgroups = data["vgroups"]

    if collection is None:
        collection = bpy.context.scene.collection

    if values is None and seed is not None:
        values = random_values(seed)

    morphed_verts, norm_values = apply_sliders(base_verts, values)

    if abs(lid_open_delta) > 1e-5:
        body_vis = {vi for f in group_faces["body"] for vi in f}
        for side, sign_x in (("l", 1.0), ("r", -1.0)):
            ec = data["joint_centers"][f"helper-{side}-eye"]
            for vi in body_vis:
                vx, vy, vz = base_verts[vi]
                if vz < ec[2] + 0.02:
                    continue
                dx = vx - ec[0]
                dy = vy - ec[1]
                if abs(dx) < 0.22 and abs(dy) < 0.14:
                    falloff = max(0.0, 1.0 - abs(dx) / 0.22)
                    if dy > 0.01:
                        morphed_verts[vi][1] += lid_open_delta * falloff
                    elif dy < -0.01:
                        morphed_verts[vi][1] -= lid_open_delta * 0.45 * falloff

    body_set = {vi for f in group_faces["body"] for vi in f}
    eye_centers_morphed: Dict[str, Vector] = {}
    for side in ("l", "r"):
        gname = f"helper-{side}-eye"
        ec_base = data["joint_centers"][gname]
        nbrs = _find_socket_neighbors(base_verts, body_set, ec_base, radius_dm=0.25)
        if nbrs:
            mdx = sum(morphed_verts[i][0] - base_verts[i][0] for i in nbrs) / len(nbrs)
            mdy = sum(morphed_verts[i][1] - base_verts[i][1] for i in nbrs) / len(nbrs)
            mdz = sum(morphed_verts[i][2] - base_verts[i][2] for i in nbrs) / len(nbrs)
        else:
            mdx = mdy = mdz = 0.0
        for vi in vgroups.get(gname, []):
            morphed_verts[vi][0] += mdx
            morphed_verts[vi][1] += mdy
            morphed_verts[vi][2] += mdz
        eye_centers_morphed[side] = obj_to_blender(
            ec_base[0] + mdx, ec_base[1] + mdy, ec_base[2] + mdz, scale=scale
        )

    skin_hex = resolve_skin_tone(skin_tone)
    iris_name, iris_hex = resolve_iris(iris, seed=seed)

    eye_l_pos = eye_centers_morphed["l"]
    eye_r_pos = eye_centers_morphed["r"]
    eye_mid = (eye_l_pos + eye_r_pos) * 0.5

    root = bpy.data.objects.new(f"{name_prefix}_root", None)
    root.empty_display_type = "PLAIN_AXES"
    root.empty_display_size = 0.05
    collection.objects.link(root)

    def _keep_head(vi: int) -> bool:
        x_dm, y_dm, _ = base_verts[vi]
        if cut_y_dm > 5.0:
            return y_dm >= (cut_y_dm + 0.65 * max(0.0, abs(x_dm) - 0.60)) and abs(x_dm) <= 1.15
        return y_dm >= cut_y_dm

    head_obj = _create_mesh_from_group(
        f"{name_prefix}_mesh",
        morphed_verts,
        group_faces["body"],
        scale=scale,
        collection=collection,
        keep_vert_pred=_keep_head,
        smooth=True,
    )
    head_obj.parent = root

    skin_mat = _build_skin_material(
        f"{name_prefix}_skin_mat",
        skin_hex,
        wear_stage=wear_stage,
        scar=scar,
        stubble=stubble,
        head_center_obj_bl=eye_mid,
        scale=scale,
    )
    head_obj.data.materials.append(skin_mat)

    eye_mat = _build_eye_material(f"{name_prefix}_eye_mat", iris_hex)
    eye_objs: Dict[str, bpy.types.Object] = {}
    for side in ("l", "r"):
        gname = f"helper-{side}-eye"
        origin = eye_centers_morphed[side]
        eobj = _create_mesh_from_group(
            f"{name_prefix}_eye_{side}",
            morphed_verts,
            group_faces[gname],
            scale=scale,
            collection=collection,
            origin_bl=origin,
            smooth=True,
        )
        eobj.data.materials.append(eye_mat)
        eobj.parent = root
        yaw_rad = math.radians(gaze_yaw_deg)
        if gaze_focus_m is not None:
            dv = gaze_focus_m - origin
            if dv.length > 1e-4:
                yaw_rad = math.atan2(dv.x, -dv.y)
        eobj.rotation_euler = (0.0, 0.0, yaw_rad)
        eye_objs[side] = eobj

    cap_obj: Optional[bpy.types.Object] = None
    cap_mat: Optional[bpy.types.Material] = None
    if include_cap:
        def _keep_cap(vi: int) -> bool:
            vx, vy, vz = base_verts[vi]
            brow_line = 7.72 if vz >= 0.35 else (7.72 - 0.88 * ((0.35 - vz) / 0.85))
            if vy < brow_line:
                return False
            if abs(vx) > 0.72 and vy < 7.82 and vz < 0.70:
                return False
            return True

        cap_obj = _create_mesh_from_group(
            f"{name_prefix}_cap",
            morphed_verts,
            group_faces["body"],
            scale=scale,
            collection=collection,
            keep_vert_pred=_keep_cap,
            normal_offset_m=0.0022,
            smooth=True,
        )
        # Smooth boundary loop of head_cap so hairline is crisp instead of sawtooth
        import bmesh as _bmesh
        _bm_cap = _bmesh.new()
        _bm_cap.from_mesh(cap_obj.data)
        _bm_cap.verts.ensure_lookup_table()
        for _ in range(5):
            _updates = []
            for _v in _bm_cap.verts:
                _b_edges = [_e for _e in _v.link_edges if _e.is_boundary]
                if len(_b_edges) >= 2:
                    _nbrs = [_e.other_vert(_v) for _e in _b_edges]
                    _avg = sum((_n.co for _n in _nbrs), Vector((0.0, 0.0, 0.0))) / len(_nbrs)
                    _updates.append((_v, _v.co.lerp(_avg, 0.62)))
            for _v, _co in _updates:
                _v.co = _co
        _bmesh.ops.recalc_face_normals(_bm_cap, faces=_bm_cap.faces)
        _bm_cap.to_mesh(cap_obj.data)
        _bm_cap.free()
        cap_obj.data.update()

        cap_mat = _build_cap_material(f"{name_prefix}_cap_mat")
        cap_obj.data.materials.append(cap_mat)
        sol = cap_obj.modifiers.new("cap_thickness", "SOLIDIFY")
        sol.thickness = 0.0018
        sol.offset = 1.0
        cap_obj.parent = root

    jaw_vis = [
        vi for vi in body_set
        if 6.0 <= base_verts[vi][1] <= 6.65
        and abs(base_verts[vi][0]) < 0.22
        and base_verts[vi][2] > 1.15
    ]
    if jaw_vis:
        chin_vi = min(jaw_vis, key=lambda i: morphed_verts[i][1])
        chin_pos = obj_to_blender(*morphed_verts[chin_vi], scale=scale)
    else:
        chin_pos = eye_mid - Vector((0.0, 0.02, 0.118))

    head_top_vi = max(body_set, key=lambda i: morphed_verts[i][1])
    head_top_pos = obj_to_blender(*morphed_verts[head_top_vi], scale=scale)

    return {
        "root": root,
        "head": head_obj,
        "eye_l": eye_objs["l"],
        "eye_r": eye_objs["r"],
        "cap": cap_obj,
        "eye_l_pos": eye_l_pos,
        "eye_r_pos": eye_r_pos,
        "eye_mid": eye_mid,
        "chin": chin_pos,
        "head_top": head_top_pos,
        "values": norm_values,
        "skin_hex": skin_hex,
        "iris_name": iris_name,
        "iris_hex": iris_hex,
        "materials": {"skin": skin_mat, "eye": eye_mat, "cap": cap_mat},
    }


def get_eye_center_world(head_bundle: dict) -> Tuple[Vector, Vector, Vector, Vector]:
    """Return (eye_l, eye_r, mid_eye, chin_pos) in world coordinates."""
    mw = head_bundle["root"].matrix_world
    el = mw @ head_bundle["eye_l_pos"]
    er = mw @ head_bundle["eye_r_pos"]
    mid = mw @ head_bundle["eye_mid"]
    ch = mw @ head_bundle["chin"]
    return el, er, mid, ch
