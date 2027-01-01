"""Build script for C10_builder ("LATHE") — Blender 4.3.2.

Creates source_assets/blender/creatures/builder/model.blend containing
five top-level collections built from the same parts:
  - travel      (Form 1: Travel, root: builder_travel)
  - model       (Form 2: Repair, primary 2x2 form, root: builder)
  - make_cover  (Form 3: Make cover, root: builder_make_cover)
  - build_taker (Form 4: Build a taker, root: builder_build_taker)
  - dead        (Wreck, root: dead_builder)

All dimensions are read from source_assets/scale/scale_sheet.json via scale_lib.
Run headless:
    blender --background --python source_assets/blender/creatures/builder/build.py
"""

import math
import os
import sys

sys.dont_write_bytecode = True

HERE = os.path.dirname(os.path.abspath(__file__))
SCALE_DIR = os.path.normpath(os.path.join(HERE, "..", "..", "..", "scale"))
if SCALE_DIR not in sys.path:
    sys.path.insert(0, SCALE_DIR)

import bmesh
import bpy
from mathutils import Matrix, Vector

import scale_lib as sl

# ---------------------------------------------------------------------------
# Scale sheet parameters
# ---------------------------------------------------------------------------
SHEET = sl.thing("builder")
FOOTPRINT = tuple(SHEET["footprint"])                # (2, 2) -> 4.0 m x 4.0 m
SPREAD_M = float(SHEET["spread_m"])                  # 3.6 m
LEG_LENGTH_M = float(SHEET["leg_length_m"])          # 2.6 m
CORE_SPHERE_M = float(SHEET["core_sphere_m"])        # 0.5 m
CLOSED_DIAMETER_M = float(SHEET["closed_diameter_m"])  # 1.8 m

R_CORE = CORE_SPHERE_M * 0.5                         # 0.25 m
R_COLLAR_OUT = 0.350                                 # 0.7 m outer diameter
R_COLLAR_IN = 0.312
COLLAR_HEIGHT = 0.036

BLADE_MAX_WIDTH = 0.35
BLADE_MAX_THICK = 0.030
BEAM_RADIUS = 0.0038                                 # 3.8 mm hairline beam


# ---------------------------------------------------------------------------
# Materials
# ---------------------------------------------------------------------------
def make_materials():
    m_core, _ = sl.new_material(
        "mat_core_metal", "#0b0b0c", roughness=0.30, metallic=1.0
    )
    m_blade, _ = sl.new_material(
        "mat_blade_metal", "#0b0b0c", roughness=0.35, metallic=1.0
    )
    m_collar, _ = sl.new_material(
        "mat_collar_metal", "#0b0b0c", roughness=0.35, metallic=1.0
    )
    m_gold, _ = sl.new_material(
        "mat_blade_gold", "#8a6a2a", roughness=0.42, metallic=0.85
    )
    m_amber, _ = sl.new_material(
        "mat_amber_glow", "#ffa01e", roughness=0.25, metallic=0.0,
        emission_hex="#ffa01e", emission_strength=6.0,
    )
    m_amber_dark, _ = sl.new_material(
        "mat_amber_dark", "#1c1206", roughness=0.45, metallic=0.20
    )
    m_glow_pool, _ = sl.new_material(
        "mat_glow_pool", "#c8e61e", roughness=0.18, metallic=0.0,
        emission_hex="#c8e61e", emission_strength=5.0,
    )
    m_work, _ = sl.new_material(
        "mat_work_metal", "#0b0b0c", roughness=0.38, metallic=1.0
    )
    return {
        "core": m_core,
        "blade": m_blade,
        "collar": m_collar,
        "gold": m_gold,
        "amber": m_amber,
        "amber_dark": m_amber_dark,
        "glow_pool": m_glow_pool,
        "work": m_work,
    }


# ---------------------------------------------------------------------------
# Collection & object helpers
# ---------------------------------------------------------------------------
def new_collection(name):
    col = bpy.data.collections.new(name)
    bpy.context.scene.collection.children.link(col)
    return col


def link_to_collection(obj, col):
    for c in list(obj.users_collection):
        c.objects.unlink(obj)
    col.objects.link(obj)


def new_empty(name, col, location=(0.0, 0.0, 0.0)):
    obj = bpy.data.objects.new(name, None)
    obj.location = Vector(location)
    link_to_collection(obj, col)
    return obj


def mesh_object(name, bm, mat, col, parent=None, smooth=False, location=(0.0, 0.0, 0.0)):
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    if smooth:
        for p in me.polygons:
            p.use_smooth = True
    me.materials.append(mat)
    obj = bpy.data.objects.new(name, me)
    obj.location = Vector(location)
    if parent is not None:
        obj.parent = parent
    link_to_collection(obj, col)
    return obj


# ---------------------------------------------------------------------------
# Curve helpers (cubic Bezier resampled by arc length)
# ---------------------------------------------------------------------------
def _bezier_eval(p0, p1, p2, p3, t):
    mt = 1.0 - t
    r = (
        mt**3 * p0[0]
        + 3.0 * mt**2 * t * p1[0]
        + 3.0 * mt * t**2 * p2[0]
        + t**3 * p3[0]
    )
    z = (
        mt**3 * p0[1]
        + 3.0 * mt**2 * t * p1[1]
        + 3.0 * mt * t**2 * p2[1]
        + t**3 * p3[1]
    )
    return (r, z)


def resample_bezier_rz(p0, p1, p2, p3, n_samples=48, dense=320):
    """Return uniformly arc-length-spaced (r, z) points along a cubic Bezier."""
    pts = [_bezier_eval(p0, p1, p2, p3, i / dense) for i in range(dense + 1)]
    cum = [0.0]
    for i in range(1, len(pts)):
        cum.append(cum[-1] + math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]))
    total = cum[-1]
    out = []
    idx = 0
    for k in range(n_samples + 1):
        target = total * (k / n_samples)
        while idx < len(cum) - 2 and cum[idx + 1] < target:
            idx += 1
        span = cum[idx + 1] - cum[idx]
        frac = 0.0 if span <= 1e-9 else (target - cum[idx]) / span
        r = pts[idx][0] + (pts[idx + 1][0] - pts[idx][0]) * frac
        z = pts[idx][1] + (pts[idx + 1][1] - pts[idx][1]) * frac
        out.append((r, z))
    return out, total


def _curve_frames(pts_rz, outward_sign=1.0):
    """Compute local 3D frame (pos, tangent, outward_normal, side) in XZ plane."""
    n = len(pts_rz)
    frames = []
    for i in range(n):
        r0, z0 = pts_rz[max(0, i - 1)]
        r1, z1 = pts_rz[min(n - 1, i + 1)]
        dr, dz = r1 - r0, z1 - z0
        ln = math.hypot(dr, dz) or 1.0
        tr, tz = dr / ln, dz / ln
        # Perpendicular in (r, z): (-tz, tr). For arch going from crown (+r, +z)
        # up and out to foot (+r, 0), (-tz, tr) points inward when descending, so
        # flip with outward_sign to keep the outer face facing away from the axis.
        nr, nz = -tz * outward_sign, tr * outward_sign
        pos = Vector((pts_rz[i][0], 0.0, pts_rz[i][1]))
        tangent = Vector((tr, 0.0, tz))
        normal = Vector((nr, 0.0, nz))
        side = Vector((0.0, 1.0, 0.0))
        frames.append((pos, tangent, normal, side))
    return frames


# ---------------------------------------------------------------------------
# Shared core, collar, beam, and blade builders
# ---------------------------------------------------------------------------
def build_core(prefix, center_z, col, parent, mats, lit=True):
    """Exact smooth 0.5 m black sphere with 3 hairline latitude seams."""
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=48, v_segments=32, radius=R_CORE)
    core_obj = mesh_object(
        f"{prefix}_core", bm, mats["core"], col, parent=parent,
        smooth=True, location=(0.0, 0.0, center_z),
    )

    seam_mat = mats["amber"] if lit else mats["amber_dark"]
    lat_degs = (-28.0, 0.0, 28.0)
    n_seg = 64
    half_h = 0.0032
    proud = 0.0014
    depth = 0.0030
    bm_s = bmesh.new()
    for deg in lat_degs:
        phi = math.radians(deg)
        r_surf = (R_CORE + proud) * math.cos(phi)
        z_mid = R_CORE * math.sin(phi)
        rings = []
        for s in range(n_seg):
            ang = 2.0 * math.pi * s / n_seg
            ca, sa = math.cos(ang), math.sin(ang)
            v0 = bm_s.verts.new(((r_surf - depth) * ca, (r_surf - depth) * sa, z_mid - half_h))
            v1 = bm_s.verts.new((r_surf * ca, r_surf * sa, z_mid - half_h))
            v2 = bm_s.verts.new((r_surf * ca, r_surf * sa, z_mid + half_h))
            v3 = bm_s.verts.new(((r_surf - depth) * ca, (r_surf - depth) * sa, z_mid + half_h))
            rings.append((v0, v1, v2, v3))
        for s in range(n_seg):
            a = rings[s]
            b = rings[(s + 1) % n_seg]
            for k in range(4):
                k2 = (k + 1) % 4
                bm_s.faces.new((a[k], b[k], b[k2], a[k2]))
    mesh_object(
        f"{prefix}_core_seams", bm_s, seam_mat, col, parent=core_obj, smooth=True
    )
    return core_obj


def build_collar(prefix, location, col, parent, mats, tilt_euler=(0.0, 0.0, 0.0)):
    """Thin black floating ring, 0.7 m outer diameter."""
    bm = bmesh.new()
    n_seg = 64
    hh = COLLAR_HEIGHT * 0.5
    cham = 0.005
    profile = [
        (R_COLLAR_IN + cham, -hh),
        (R_COLLAR_OUT - cham, -hh),
        (R_COLLAR_OUT, -hh + cham),
        (R_COLLAR_OUT, hh - cham),
        (R_COLLAR_OUT - cham, hh),
        (R_COLLAR_IN + cham, hh),
        (R_COLLAR_IN, hh - cham),
        (R_COLLAR_IN, -hh + cham),
    ]
    rings = []
    for s in range(n_seg):
        ang = 2.0 * math.pi * s / n_seg
        ca, sa = math.cos(ang), math.sin(ang)
        rings.append([bm.verts.new((r * ca, r * sa, z)) for (r, z) in profile])
    m = len(profile)
    for s in range(n_seg):
        a = rings[s]
        b = rings[(s + 1) % n_seg]
        for k in range(m):
            k2 = (k + 1) % m
            bm.faces.new((a[k], b[k], b[k2], a[k2]))
    obj = mesh_object(
        f"{prefix}_collar", bm, mats["collar"], col, parent=parent,
        smooth=True, location=location,
    )
    obj.rotation_euler = tilt_euler
    return obj


def build_beam(prefix, p_start, p_end, col, parent, mats):
    """Hair-thin steady amber beam from core bottom to work target."""
    v0 = Vector(p_start)
    v1 = Vector(p_end)
    delta = v1 - v0
    length = delta.length
    if length < 1e-4:
        return None
    mid = (v0 + v1) * 0.5
    bm = bmesh.new()
    bmesh.ops.create_cone(
        bm,
        cap_ends=True,
        cap_tris=False,
        segments=12,
        radius1=BEAM_RADIUS,
        radius2=BEAM_RADIUS,
        depth=length,
    )
    obj = mesh_object(
        f"{prefix}_beam", bm, mats["amber"], col, parent=parent,
        smooth=True, location=mid,
    )
    quat = Vector((0.0, 0.0, 1.0)).rotation_difference(delta.normalized())
    obj.rotation_mode = "QUATERNION"
    obj.rotation_quaternion = quat
    return obj


def _blade_width(u):
    """Scythe/leaf width profile: narrow crown, 0.35 m max belly, sharp tip."""
    bell = math.sin(math.pi * (u ** 0.72))
    raw = 0.055 * ((1.0 - u) ** 2.6) + 0.350 * (bell ** 0.85)
    # Normalize softly so peak stays exactly <= BLADE_MAX_WIDTH
    return min(BLADE_MAX_WIDTH, raw)


def _blade_thick(u):
    """Thickness profile: 0.03 m along the spine, tapering at crown and tip."""
    return BLADE_MAX_THICK * (0.62 + 0.38 * math.sin(math.pi * min(1.0, u * 1.1))) * (
        1.0 - 0.72 * (u ** 2.2)
    )


def build_blade(prefix, pts_rz, azimuth_deg, col, parent, mats,
                outward_sign=1.0, lit=True, roll_deg=0.0):
    """Create one curved scythe blade with gold etchings and inner amber seam."""
    frames = _curve_frames(pts_rz, outward_sign=outward_sign)
    # Orient outward normal consistently away from center axis for arches
    avg_n = sum((f[2] for f in frames), Vector((0.0, 0.0, 0.0)))
    if avg_n.x < 0.0 and outward_sign > 0.0:
        frames = _curve_frames(pts_rz, outward_sign=-1.0)

    n = len(frames)
    bm = bmesh.new()
    rings = []

    for i in range(n - 1):
        u = i / (n - 1)
        pos, _tan, nrm, side = frames[i]
        w = _blade_width(u)
        t = _blade_thick(u)
        hw = w * 0.5
        ht = t * 0.5

        # 6-vertex airfoil/scythe cross-section:
        # outer face (2 verts flat-bevelled), sharp side edges, inner chamfered ridge
        pts_sec = [
            pos + nrm * ht - side * (hw * 0.62),      # 0 outer left
            pos + nrm * ht + side * (hw * 0.62),      # 1 outer right
            pos + nrm * (ht * 0.15) + side * hw,      # 2 flank right
            pos - nrm * ht + side * (hw * 0.28),      # 3 inner right
            pos - nrm * ht - side * (hw * 0.28),      # 4 inner left
            pos + nrm * (ht * 0.15) - side * hw,      # 5 flank left
        ]
        rings.append([bm.verts.new(p) for p in pts_sec])

    # Cap crown (u = 0)
    bm.faces.new(rings[0][::-1])
    # Stitch side quads
    k_len = 6
    for i in range(len(rings) - 1):
        a = rings[i]
        b = rings[i + 1]
        for k in range(k_len):
            k2 = (k + 1) % k_len
            bm.faces.new((a[k], a[k2], b[k2], b[k]))

    # Sharp pointed tip at u = 1
    tip_v = bm.verts.new(frames[-1][0])
    last = rings[-1]
    for k in range(k_len):
        k2 = (k + 1) % k_len
        bm.faces.new((last[k], last[k2], tip_v))

    blade_obj = mesh_object(
        f"{prefix}_blade", bm, mats["blade"], col, parent=parent, smooth=False
    )
    blade_obj.rotation_euler = (math.radians(roll_deg), 0.0, math.radians(azimuth_deg))

    # Hairline amber seam along inner edge (u in [0.05, 0.94])
    seam_mat = mats["amber"] if lit else mats["amber_dark"]
    bm_s = bmesh.new()
    i0 = max(1, int(0.05 * (n - 1)))
    i1 = min(n - 2, int(0.94 * (n - 1)))
    s_hw = 0.0040
    s_ht = 0.0038
    s_rings = []
    for i in range(i0, i1 + 1):
        u = i / (n - 1)
        pos, _tan, nrm, side = frames[i]
        ht = _blade_thick(u) * 0.5
        c = pos - nrm * (ht + 0.0012)
        s_rings.append([
            bm_s.verts.new(c - side * s_hw - nrm * s_ht),
            bm_s.verts.new(c + side * s_hw - nrm * s_ht),
            bm_s.verts.new(c + side * s_hw + nrm * s_ht),
            bm_s.verts.new(c - side * s_hw + nrm * s_ht),
        ])
    bm_s.faces.new(s_rings[0][::-1])
    bm_s.faces.new(s_rings[-1])
    for i in range(len(s_rings) - 1):
        a = s_rings[i]
        b = s_rings[i + 1]
        for k in range(4):
            k2 = (k + 1) % 4
            bm_s.faces.new((a[k], a[k2], b[k2], b[k]))
    mesh_object(
        f"{prefix}_seam", bm_s, seam_mat, col, parent=blade_obj, smooth=False
    )

    # Procedural dull gold measuring markings on the outer spine face
    bm_g = bmesh.new()
    proud = 0.0015
    # Longitudinal thin measuring line
    g_hw = 0.0022
    g_ht = 0.0012
    g_i0 = max(2, int(0.08 * (n - 1)))
    g_i1 = min(n - 4, int(0.86 * (n - 1)))
    g_rings = []
    for i in range(g_i0, g_i1 + 1):
        u = i / (n - 1)
        pos, _tan, nrm, side = frames[i]
        ht = _blade_thick(u) * 0.5
        c = pos + nrm * (ht + proud)
        g_rings.append([
            bm_g.verts.new(c - side * g_hw),
            bm_g.verts.new(c + side * g_hw),
            bm_g.verts.new(c + side * g_hw + nrm * g_ht),
            bm_g.verts.new(c - side * g_hw + nrm * g_ht),
        ])
    for i in range(len(g_rings) - 1):
        a, b = g_rings[i], g_rings[i + 1]
        bm_g.faces.new((a[3], a[2], b[2], b[3]))
        bm_g.faces.new((a[0], b[0], b[3], a[3]))
        bm_g.faces.new((a[2], b[2], b[1], a[1]))

    # Three etched measuring circles on the outer face
    circle_us = (0.24, 0.42, 0.62)
    circle_rads = (0.042, 0.056, 0.036)
    c_seg = 24
    ring_w = 0.0045
    for cu, cr in zip(circle_us, circle_rads):
        ci = int(round(cu * (n - 1)))
        pos, tan, nrm, side = frames[ci]
        ht = _blade_thick(cu) * 0.5
        center = pos + nrm * (ht + proud + 0.0005)
        r_in = cr - ring_w
        r_out = cr
        verts_in = []
        verts_out = []
        for s in range(c_seg):
            ang = 2.0 * math.pi * s / c_seg
            offs = tan * math.cos(ang) + side * math.sin(ang)
            verts_in.append(bm_g.verts.new(center + offs * r_in))
            verts_out.append(bm_g.verts.new(center + offs * r_out))
        for s in range(c_seg):
            s2 = (s + 1) % c_seg
            bm_g.faces.new((verts_in[s], verts_out[s], verts_out[s2], verts_in[s2]))

    # Transverse ruler tick lines
    for tu in (0.16, 0.33, 0.52, 0.72):
        ti = int(round(tu * (n - 1)))
        pos, tan, nrm, side = frames[ti]
        ht = _blade_thick(tu) * 0.5
        tw = _blade_width(tu) * 0.28
        th = 0.0028
        c = pos + nrm * (ht + proud + 0.0005)
        v0 = bm_g.verts.new(c - side * tw - tan * th)
        v1 = bm_g.verts.new(c + side * tw - tan * th)
        v2 = bm_g.verts.new(c + side * tw + tan * th)
        v3 = bm_g.verts.new(c - side * tw + tan * th)
        bm_g.faces.new((v0, v1, v2, v3))

    mesh_object(
        f"{prefix}_gold", bm_g, mats["gold"], col, parent=blade_obj, smooth=False
    )
    return blade_obj


# ---------------------------------------------------------------------------
# Workpieces (not parented to machine root so size.json measures builder only)
# ---------------------------------------------------------------------------
def build_cracked_taker_triangle(col, mats):
    """Flat black 0.75 m taker triangle cracked into two halves at Z = 0.01 m."""
    parent = new_empty("repair_workpiece", col)
    side_len = 0.75
    h = side_len * math.sqrt(3.0) * 0.5
    thick = 0.020
    gap = 0.026
    z0, z1 = 0.002, 0.002 + thick

    # Left half (shifted slightly -X)
    bm = bmesh.new()
    top_l = (-gap * 0.5, h * (2.0 / 3.0) - 0.02)
    mid_l = (-gap * 0.5 - 0.012, 0.05)
    bot_l = (-gap * 0.5 + 0.008, -h * (1.0 / 3.0))
    corner_l = (-side_len * 0.5 - gap * 0.5, -h * (1.0 / 3.0))
    pts_l = [top_l, mid_l, bot_l, corner_l]
    bot_vs = [bm.verts.new((x, y, z0)) for (x, y) in pts_l]
    top_vs = [bm.verts.new((x, y, z1)) for (x, y) in pts_l]
    bm.faces.new(bot_vs[::-1])
    bm.faces.new(top_vs)
    for k in range(len(pts_l)):
        k2 = (k + 1) % len(pts_l)
        bm.faces.new((bot_vs[k], bot_vs[k2], top_vs[k2], top_vs[k]))
    mesh_object("repair_tri_left", bm, mats["work"], col, parent=parent, smooth=False)

    # Right half (shifted slightly +X)
    bm = bmesh.new()
    top_r = (gap * 0.5, h * (2.0 / 3.0) - 0.02)
    corner_r = (side_len * 0.5 + gap * 0.5, -h * (1.0 / 3.0))
    bot_r = (gap * 0.5 + 0.008, -h * (1.0 / 3.0))
    mid_r = (gap * 0.5 - 0.012, 0.05)
    pts_r = [top_r, corner_r, bot_r, mid_r]
    bot_vs = [bm.verts.new((x, y, z0)) for (x, y) in pts_r]
    top_vs = [bm.verts.new((x, y, z1)) for (x, y) in pts_r]
    bm.faces.new(bot_vs[::-1])
    bm.faces.new(top_vs)
    for k in range(len(pts_r)):
        k2 = (k + 1) % len(pts_r)
        bm.faces.new((bot_vs[k], bot_vs[k2], top_vs[k2], top_vs[k]))
    mesh_object("repair_tri_right", bm, mats["work"], col, parent=parent, smooth=False)
    return parent


def build_cover_wall(col, mats, y_wall=-1.50):
    """Exact black blocks 0.50 x 0.25 x 0.25 m stacked into 2.0 x 1.0 m wall.

    Rows 0, 1, 2 have 4 blocks each; row 3 (top) is half-finished (2 blocks).
    """
    parent = new_empty("make_cover_wall", col)
    bw, bd, bh = 0.50, 0.25, 0.25
    gap = 0.004
    last_top_center = (-0.25, y_wall, 4 * bh)

    for row in range(4):
        count = 4 if row < 3 else 2
        for col_i in range(count):
            cx = -0.75 + col_i * bw
            cz = (row + 0.5) * bh
            bm = bmesh.new()
            bmesh.ops.create_cube(bm, size=1.0)
            bmesh.ops.scale(bm, vec=(bw - gap, bd - gap, bh - gap), verts=bm.verts)
            bmesh.ops.bevel(
                bm, geom=list(bm.edges), offset=0.006, segments=1,
                affect="EDGES", clamp_overlap=True,
            )
            mesh_object(
                f"wall_block_r{row}_c{col_i}", bm, mats["work"], col,
                parent=parent, smooth=False, location=(cx, y_wall, cz),
            )
    return parent, last_top_center


def _make_taker_plate(name, size, thick, col, parent, mat, location, rotation_euler):
    """Flat triangular taker armour plate."""
    h = size * math.sqrt(3.0) * 0.5
    pts = [
        (0.0, h * (2.0 / 3.0)),
        (-size * 0.5, -h * (1.0 / 3.0)),
        (size * 0.5, -h * (1.0 / 3.0)),
    ]
    z0, z1 = -thick * 0.5, thick * 0.5
    bm = bmesh.new()
    bot = [bm.verts.new((x, y, z0)) for (x, y) in pts]
    top = [bm.verts.new((x, y, z1)) for (x, y) in pts]
    bm.faces.new(bot[::-1])
    bm.faces.new(top)
    for k in range(3):
        k2 = (k + 1) % 3
        bm.faces.new((bot[k], bot[k2], top[k2], top[k]))
    obj = mesh_object(name, bm, mat, col, parent=parent, smooth=False, location=location)
    obj.rotation_euler = rotation_euler
    return obj


def build_taker_workpiece(col, mats):
    """Half-built taker: 0.4 m cube at Z = 0.9 m, 7 hanging plates, 5 stacked below."""
    parent = new_empty("build_taker_target", col)
    cube_z = 0.90
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=0.40)
    bmesh.ops.bevel(
        bm, geom=list(bm.edges), offset=0.008, segments=1,
        affect="EDGES", clamp_overlap=True,
    )
    mesh_object(
        "taker_core_cube", bm, mats["work"], col, parent=parent,
        smooth=False, location=(0.0, 0.0, cube_z),
    )

    # 7 triangular plates hanging in place around the hovering cube
    ring_r = 0.48
    hanging_specs = [
        (0.0, 0.14, 72.0),
        (52.0, -0.04, 108.0),
        (104.0, 0.16, 70.0),
        (156.0, -0.08, 112.0),
        (208.0, 0.12, 74.0),
        (262.0, -0.05, 106.0),
        (312.0, 0.15, 72.0),
    ]
    for idx, (az_deg, dz, tilt_deg) in enumerate(hanging_specs):
        az = math.radians(az_deg)
        loc = (ring_r * math.cos(az), ring_r * math.sin(az), cube_z + dz)
        rot = (math.radians(tilt_deg), 0.0, az + math.pi * 0.5)
        _make_taker_plate(
            f"taker_plate_hang_{idx}", 0.44, 0.016, col, parent, mats["work"], loc, rot
        )

    # 5 triangular plates stacked neatly on the ground below
    for idx in range(5):
        pz = 0.009 + idx * 0.019
        yaw = math.radians(idx * 4.5 - 8.0)
        _make_taker_plate(
            f"taker_plate_stack_{idx}", 0.44, 0.016, col, parent, mats["work"],
            (0.0, 0.0, pz), (0.0, 0.0, yaw),
        )
    return parent


def build_glow_pool(col, mats, center=(1.35, -0.20, 0.004), diameter=1.20):
    """Shallow 1.2 m yellow-green Glow pool beside the build_taker cage."""
    bm = bmesh.new()
    segs = 48
    rad = diameter * 0.5
    top_vs = []
    bot_vs = []
    for s in range(segs):
        ang = 2.0 * math.pi * s / segs
        wobble = 1.0 + 0.055 * math.sin(3.0 * ang + 0.4) + 0.03 * math.cos(5.0 * ang)
        r = rad * wobble
        x = r * math.cos(ang)
        y = r * math.sin(ang)
        bot_vs.append(bm.verts.new((x, y, -0.003)))
        top_vs.append(bm.verts.new((x * 0.985, y * 0.985, 0.005)))
    bm.faces.new(top_vs)
    bm.faces.new(bot_vs[::-1])
    for s in range(segs):
        s2 = (s + 1) % segs
        bm.faces.new((bot_vs[s], bot_vs[s2], top_vs[s2], top_vs[s]))
    obj = mesh_object(
        "build_taker_glow_pool", bm, mats["glow_pool"], col,
        smooth=True, location=center,
    )
    return obj


# ---------------------------------------------------------------------------
# Five forms of LATHE (C10_builder)
# ---------------------------------------------------------------------------
def build_form_travel(mats):
    """Form 1: closed armoured bud (1.8 m dia), standing on 3 alternating blades."""
    col = new_collection("travel")
    root = new_empty("builder_travel", col)
    core_z = 1.30
    build_core("travel", core_z, col, root, mats, lit=True)
    build_collar("travel", (0.0, 0.0, core_z), col, root, mats)

    # 3 standing blades (0, 2, 4): reach 0.4 m below bud bottom down to Z = 0.0
    pts_stand, len_stand = resample_bezier_rz(
        (0.42, 2.15), (1.06, 2.22), (1.10, 0.95), (0.54, 0.00), n_samples=48
    )
    # 3 clasping blades (1, 3, 5): enclose the upper bud cleanly
    pts_clasp, len_clasp = resample_bezier_rz(
        (0.42, 0.42), (1.14, 0.38), (1.16, 1.98), (0.14, 2.24), n_samples=48
    )
    for i in range(6):
        az = i * 60.0
        if i % 2 == 0:
            build_blade(f"travel_stand_{i}", pts_stand, az, col, root, mats, outward_sign=1.0, lit=True)
        else:
            build_blade(f"travel_clasp_{i}", pts_clasp, az, col, root, mats, outward_sign=1.0, lit=True)
    print(f"[travel] stand_len={len_stand:.3f} m  clasp_len={len_clasp:.3f} m")
    return col, root


def build_form_repair(mats):
    """Form 2 (primary `model` collection): wide 3.6 m spread, ~1.8 m high."""
    col = new_collection("model")
    root = new_empty("builder", col)
    core_z = 0.85   # bottom at Z = 0.60 m
    build_core("repair", core_z, col, root, mats, lit=True)
    build_collar("repair", (0.0, 0.0, core_z), col, root, mats)

    r_foot = SPREAD_M * 0.5   # 1.80 m
    pts, arc_l = resample_bezier_rz(
        (0.44, 0.94), (0.58, 2.24), (1.42, 2.20), (r_foot, 0.00), n_samples=48
    )
    for i in range(6):
        build_blade(f"repair_{i}", pts, i * 60.0, col, root, mats, outward_sign=1.0, lit=True)

    # Hair-thin amber beam descending straight from core bottom into the crack
    build_beam("repair", (0.0, 0.0, core_z - R_CORE), (0.0, 0.0, 0.015), col, root, mats)

    # Workpiece kept unparented from `builder` so size.json measures the machine only
    build_cracked_taker_triangle(col, mats)
    print(f"[model/repair] blade_len={arc_l:.3f} m  spread_r={r_foot:.3f} m")
    return col, root


def build_form_make_cover(mats):
    """Form 3: 4 rear/side blades planted, 2 front blades reaching toward 2x1 m wall."""
    col = new_collection("make_cover")
    root = new_empty("builder_make_cover", col)
    core_z = 1.20
    build_core("cover", core_z, col, root, mats, lit=True)
    build_collar("cover", (0.0, 0.0, core_z), col, root, mats)

    pts_rear, len_rear = resample_bezier_rz(
        (0.44, 1.25), (0.68, 2.08), (1.38, 1.90), (1.44, 0.00), n_samples=48
    )
    pts_front, len_front = resample_bezier_rz(
        (0.44, 1.18), (0.85, 2.38), (1.68, 2.15), (1.50, 0.98), n_samples=48
    )

    # Front in Blender scene is -Y (azimuth -90 deg in XZ -> Y rotation = -90)
    rear_azs = (15.0, 65.0, 115.0, 165.0)
    front_azs = (-62.0, -118.0)
    for idx, az in enumerate(rear_azs):
        build_blade(f"cover_rear_{idx}", pts_rear, az, col, root, mats, outward_sign=1.0, lit=True)
    for idx, az in enumerate(front_azs):
        build_blade(f"cover_front_{idx}", pts_front, az, col, root, mats, outward_sign=1.0, lit=True)

    _wall, last_top = build_cover_wall(col, mats, y_wall=-1.50)
    build_beam("cover", (0.0, 0.0, core_z - R_CORE), last_top, col, root, mats)
    print(f"[make_cover] rear_len={len_rear:.3f} m  front_len={len_front:.3f} m")
    return col, root


def build_form_build_taker(mats):
    """Form 4: 6 blades in a 1.6 m vertical cage around a half-built taker + Glow pool."""
    col = new_collection("build_taker")
    root = new_empty("builder_build_taker", col)
    core_z = 2.00
    build_core("bt", core_z, col, root, mats, lit=True)
    build_collar("bt", (0.0, 0.0, core_z), col, root, mats)

    pts_cage, len_cage = resample_bezier_rz(
        (0.44, 2.06), (0.98, 2.48), (0.92, 1.35), (0.80, 0.00), n_samples=48
    )
    for i in range(6):
        build_blade(f"bt_{i}", pts_cage, i * 60.0 + 30.0, col, root, mats, outward_sign=1.0, lit=True)

    # Beam descends straight from core bottom onto top of hovering 0.4 m cube (Z = 1.10)
    build_beam("bt", (0.0, 0.0, core_z - R_CORE), (0.0, 0.0, 1.10), col, root, mats)

    build_taker_workpiece(col, mats)
    build_glow_pool(col, mats, center=(1.35, -0.20, 0.004), diameter=1.20)
    print(f"[build_taker] cage_len={len_cage:.3f} m")
    return col, root


def build_form_dead(mats):
    """Wreck: 6 blades fallen flat outward like petals, collar dropped, dark core."""
    col = new_collection("dead")
    root = new_empty("dead_builder", col)
    build_core("dead", R_CORE, col, root, mats, lit=False)
    build_collar(
        "dead", (0.09, -0.06, COLLAR_HEIGHT * 0.5 + 0.002), col, root, mats,
        tilt_euler=(math.radians(2.5), math.radians(-1.8), 0.0),
    )

    pts_flat, len_flat = resample_bezier_rz(
        (0.36, 0.03), (1.10, 0.14), (2.06, 0.09), (2.95, 0.02), n_samples=48
    )
    jitters = (3.0, -4.0, 5.0, -2.5, 4.0, -3.5)
    for i in range(6):
        az = i * 60.0 + jitters[i]
        build_blade(
            f"dead_{i}", pts_flat, az, col, root, mats,
            outward_sign=1.0, lit=False, roll_deg=(2.0 if i % 2 == 0 else -2.0),
        )
    print(f"[dead] flat_len={len_flat:.3f} m")
    return col, root


# ---------------------------------------------------------------------------
# Entry point
# ---------------------------------------------------------------------------
def main():
    sl.reset_scene()
    mats = make_materials()

    col_travel, _root_travel = build_form_travel(mats)
    col_model, root_repair = build_form_repair(mats)
    col_cover, _root_cover = build_form_make_cover(mats)
    col_bt, _root_bt = build_form_build_taker(mats)
    col_dead, _root_dead = build_form_dead(mats)

    # Measure primary Form 2 (`builder`) only — excludes workpiece prop
    size_path = os.path.join(HERE, "size.json")
    info = sl.write_size_json(size_path, "builder", [root_repair])
    print("Measured builder (Form 2 Repair):", info)

    # Hide alternate collections for default render
    for col in (col_travel, col_cover, col_bt, col_dead):
        col.hide_render = True
    col_model.hide_render = False

    blend_path = os.path.join(HERE, "model.blend")
    bpy.ops.wm.save_as_mainfile(filepath=blend_path)
    print("Saved", blend_path)


if __name__ == "__main__":
    main()
