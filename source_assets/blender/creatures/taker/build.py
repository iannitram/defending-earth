"""Builds the Taker (on-screen name: BROODER) and writes model.blend and size.json.

  flatpak run org.blender.Blender -b --python "<full path>/build.py"

Collections saved into model.blend:
  - model  (Form 1: travel — closed 12-plate shell, 3 orbiting ring segments)
  - scout  (Form 2: scout  — flat swept dart wing, trailing ring segments)
  - spit   (Form 3: spit   — forward 12-petal funnel, Glow stream & small pool)
  - melt   (Form 4: melt   — downward flat conical ring, exposed core, Glow pool & helmet)
  - dead   (Wreck          — shut-down scattered parts inside one 2 m x 2 m square)

Every form instances the exact same shared mesh datablocks:
  1 core cube (core_cube_m), 12 flat triangular plates (0.75 m long edge, 0.02 m thick),
  and 3 broken-ring arcs (ring_diameter_m). No flesh, no arcs, no wrong repairs.
"""
import math
import os
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.normpath(os.path.join(HERE, "..", "..", "..", "scale")))

import bmesh
import bpy
from mathutils import Euler, Matrix, Vector

import scale_lib as sl

NAME = "taker"
SHEET = sl.thing(NAME)

# Dimensions pulled from scale_sheet.json (never hardcoded)
FOOTPRINT = tuple(SHEET["footprint"])
CLOSED_SIZE = float(SHEET["closed_size_m"])
CORE_SIZE = float(SHEET["core_cube_m"])
RING_DIAMETER = float(SHEET["ring_diameter_m"])
HOVER_H = float(SHEET["hover_height_m"])
SCOUT_SPAN = float(SHEET["scout_span_m"])
SCOUT_HOVER_H = float(SHEET["scout_hover_height_m"])

# Shared structural constants derived from the brief & scale sheet
SHELL_R = 0.58 * (CLOSED_SIZE / 1.2)
SHELL_H = 0.58 * (CLOSED_SIZE / 1.2)
PLATE_THICK = 0.02
PLATE_BASE = SHELL_R
PLATE_ALTITUDE = math.sqrt(SHELL_H ** 2 + (SHELL_R * math.sqrt(3.0) / 2.0) ** 2)
RING_OUTER_R = RING_DIAMETER / 2.0
RING_RADIAL_W = 0.035
RING_INNER_R = RING_OUTER_R - RING_RADIAL_W
RING_THICK = 0.022
RING_ARC_DEG = 88.0

# Exact palette hex values
HEX_METAL = "#0b0b0c"
HEX_GOLD = "#8a6a2a"
HEX_AMBER = "#ffa01e"
HEX_SEAM_OFF = "#1c1206"
HEX_GLOW = "#c8e61e"
HEX_HELMET = "#5c6455"

AMBER_STRENGTH = 6.0
GLOW_STRENGTH = 5.0


# ---------------------------------------------------------------------------
# Collections & parenting helpers
# ---------------------------------------------------------------------------
def make_collection(name):
    col = bpy.data.collections.new(name)
    bpy.context.scene.collection.children.link(col)
    return col


def link_to(obj, col):
    for c in list(obj.users_collection):
        c.objects.unlink(obj)
    col.objects.link(obj)


def make_empty(name, col, location=(0.0, 0.0, 0.0)):
    obj = bpy.data.objects.new(name, None)
    obj.empty_display_type = "PLAIN_AXES"
    obj.empty_display_size = 0.15
    obj.location = Vector(location)
    col.objects.link(obj)
    return obj


def spawn_part(name, mesh, mats, col, parent, matrix=None):
    obj = bpy.data.objects.new(name, mesh)
    obj.parent = parent
    if matrix is not None:
        obj.matrix_local = matrix
    if len(obj.data.materials) == 0:
        for m in mats:
            obj.data.materials.append(m)
    col.objects.link(obj)
    # Per-object material slot overrides so dead shares identical mesh datablocks
    for idx, m in enumerate(mats):
        obj.material_slots[idx].link = "OBJECT"
        obj.material_slots[idx].material = m
    return obj


def shift_collection_min_z(root, target_min_z):
    bpy.context.view_layer.update()
    objs = [o for o in root.children_recursive if o.type == "MESH"]
    lo, _ = sl.bounds(objs)
    dz = target_min_z - lo.z
    for o in root.children:
        o.location.z += dz
    bpy.context.view_layer.update()


# ---------------------------------------------------------------------------
# Materials (created once, reused everywhere)
# ---------------------------------------------------------------------------
def make_materials():
    # Core dark metal (flat black, sharp reflections)
    mat_core, _ = sl.new_material(
        "taker_core_metal", HEX_METAL, roughness=0.35, metallic=1.0
    )

    # Amber hairline seam (live vs dead)
    mat_amber, _ = sl.new_material(
        "taker_amber_seam",
        HEX_AMBER,
        roughness=0.25,
        metallic=0.2,
        emission_hex=HEX_AMBER,
        emission_strength=AMBER_STRENGTH,
    )
    mat_seam_off, _ = sl.new_material(
        "taker_seam_off",
        HEX_SEAM_OFF,
        roughness=0.55,
        metallic=0.3,
        emission_hex=None,
        emission_strength=0.0,
    )

    # Plate metal with procedural fine dull gold measuring circles & radial lines
    mat_plate = make_etched_plate_material("taker_plate_metal")

    # Ring dark metal
    mat_ring, _ = sl.new_material(
        "taker_ring_metal", HEX_METAL, roughness=0.35, metallic=1.0
    )

    # Wet yellow-green Glow (Forms 3 & 4 only)
    mat_glow, _ = sl.new_material(
        "taker_glow",
        HEX_GLOW,
        roughness=0.12,
        metallic=0.0,
        emission_hex=HEX_GLOW,
        emission_strength=GLOW_STRENGTH,
    )

    # Feathered Glow pool rim (Forms 3 & 4 ground pools)
    mat_glow_pool = make_feathered_glow_pool_material("taker_glow_pool")

    # Plain matte cloth helmet cover (Form 4)
    mat_helmet, _ = sl.new_material(
        "taker_helmet_cloth", HEX_HELMET, roughness=0.88, metallic=0.0
    )

    return {
        "core": mat_core,
        "amber": mat_amber,
        "seam_off": mat_seam_off,
        "plate": mat_plate,
        "ring": mat_ring,
        "glow": mat_glow,
        "glow_pool": mat_glow_pool,
        "helmet": mat_helmet,
    }


def make_etched_plate_material(name):
    """Dark Registrar metal with fine non-glowing dull gold measuring circles
    and radial tick lines etched on the outer face (+Z local) via Object coords.
    """
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    tex = nt.nodes.new("ShaderNodeTexCoord")
    sep = nt.nodes.new("ShaderNodeSeparateXYZ")
    nt.links.new(tex.outputs["Object"], sep.inputs["Vector"])

    # Shift origin to plate centroid (0, PLATE_ALTITUDE / 3.0)
    cy = nt.nodes.new("ShaderNodeMath")
    cy.operation = "SUBTRACT"
    cy.inputs[1].default_value = PLATE_ALTITUDE / 3.0
    nt.links.new(sep.outputs["Y"], cy.inputs[0])

    # Distance r from plate centroid in XY plane
    x2 = nt.nodes.new("ShaderNodeMath")
    x2.operation = "MULTIPLY"
    nt.links.new(sep.outputs["X"], x2.inputs[0])
    nt.links.new(sep.outputs["X"], x2.inputs[1])

    y2 = nt.nodes.new("ShaderNodeMath")
    y2.operation = "MULTIPLY"
    nt.links.new(cy.outputs["Value"], y2.inputs[0])
    nt.links.new(cy.outputs["Value"], y2.inputs[1])

    r2 = nt.nodes.new("ShaderNodeMath")
    r2.operation = "ADD"
    nt.links.new(x2.outputs["Value"], r2.inputs[0])
    nt.links.new(y2.outputs["Value"], r2.inputs[1])

    r = nt.nodes.new("ShaderNodeMath")
    r.operation = "SQRT"
    nt.links.new(r2.outputs["Value"], r.inputs[0])

    # Concentric measuring circles at fine pitch
    r_scaled = nt.nodes.new("ShaderNodeMath")
    r_scaled.operation = "MULTIPLY"
    r_scaled.inputs[1].default_value = 38.0
    nt.links.new(r.outputs["Value"], r_scaled.inputs[0])

    r_mod = nt.nodes.new("ShaderNodeMath")
    r_mod.operation = "PINGPONG"
    r_mod.inputs[1].default_value = 0.5
    nt.links.new(r_scaled.outputs["Value"], r_mod.inputs[0])

    circle_line = nt.nodes.new("ShaderNodeMath")
    circle_line.operation = "LESS_THAN"
    circle_line.inputs[1].default_value = 0.035
    nt.links.new(r_mod.outputs["Value"], circle_line.inputs[0])

    # Keep circles within inner measuring disc (r < 0.19 m)
    r_mask = nt.nodes.new("ShaderNodeMath")
    r_mask.operation = "LESS_THAN"
    r_mask.inputs[1].default_value = 0.185
    nt.links.new(r.outputs["Value"], r_mask.inputs[0])

    circle_masked = nt.nodes.new("ShaderNodeMath")
    circle_masked.operation = "MULTIPLY"
    nt.links.new(circle_line.outputs["Value"], circle_masked.inputs[0])
    nt.links.new(r_mask.outputs["Value"], circle_masked.inputs[1])

    # 3 crisp radial lines from centroid (atan2 angle)
    atan = nt.nodes.new("ShaderNodeMath")
    atan.operation = "ARCTAN2"
    nt.links.new(cy.outputs["Value"], atan.inputs[0])
    nt.links.new(sep.outputs["X"], atan.inputs[1])

    ang_mul = nt.nodes.new("ShaderNodeMath")
    ang_mul.operation = "MULTIPLY"
    ang_mul.inputs[1].default_value = 6.0 / (2.0 * math.pi)
    nt.links.new(atan.outputs["Value"], ang_mul.inputs[0])

    ang_pp = nt.nodes.new("ShaderNodeMath")
    ang_pp.operation = "PINGPONG"
    ang_pp.inputs[1].default_value = 0.5
    nt.links.new(ang_mul.outputs["Value"], ang_pp.inputs[0])

    radial_line = nt.nodes.new("ShaderNodeMath")
    radial_line.operation = "LESS_THAN"
    radial_line.inputs[1].default_value = 0.022
    nt.links.new(ang_pp.outputs["Value"], radial_line.inputs[0])

    radial_masked = nt.nodes.new("ShaderNodeMath")
    radial_masked.operation = "MULTIPLY"
    nt.links.new(radial_line.outputs["Value"], radial_masked.inputs[0])
    nt.links.new(r_mask.outputs["Value"], radial_masked.inputs[1])

    # Combine circles + radial lines
    etch = nt.nodes.new("ShaderNodeMath")
    etch.operation = "MAXIMUM"
    nt.links.new(circle_masked.outputs["Value"], etch.inputs[0])
    nt.links.new(radial_masked.outputs["Value"], etch.inputs[1])

    # Only etch the outer face (local Z > PLATE_THICK * 0.65)
    z_mask = nt.nodes.new("ShaderNodeMath")
    z_mask.operation = "GREATER_THAN"
    z_mask.inputs[1].default_value = PLATE_THICK * 0.65
    nt.links.new(sep.outputs["Z"], z_mask.inputs[0])

    fac = nt.nodes.new("ShaderNodeMath")
    fac.operation = "MULTIPLY"
    nt.links.new(etch.outputs["Value"], fac.inputs[0])
    nt.links.new(z_mask.outputs["Value"], fac.inputs[1])

    # Base colour mix: dark metal -> dull gold
    mix_col = nt.nodes.new("ShaderNodeMix")
    mix_col.data_type = "RGBA"
    mix_col.inputs["A"].default_value = sl.rgb(HEX_METAL)
    mix_col.inputs["B"].default_value = sl.rgb(HEX_GOLD)
    nt.links.new(fac.outputs["Value"], mix_col.inputs["Factor"])
    nt.links.new(mix_col.outputs["Result"], bsdf.inputs["Base Color"])

    # Metallic mix: 1.0 -> 0.7
    mix_met = nt.nodes.new("ShaderNodeMapRange")
    mix_met.inputs["To Min"].default_value = 1.0
    mix_met.inputs["To Max"].default_value = 0.7
    nt.links.new(fac.outputs["Value"], mix_met.inputs["Value"])
    nt.links.new(mix_met.outputs["Result"], bsdf.inputs["Metallic"])

    # Roughness mix: 0.35 -> 0.45
    mix_rgh = nt.nodes.new("ShaderNodeMapRange")
    mix_rgh.inputs["To Min"].default_value = 0.35
    mix_rgh.inputs["To Max"].default_value = 0.45
    nt.links.new(fac.outputs["Value"], mix_rgh.inputs["Value"])
    nt.links.new(mix_rgh.outputs["Result"], bsdf.inputs["Roughness"])

    bsdf.inputs["Emission Strength"].default_value = 0.0
    return mat


def make_feathered_glow_pool_material(name):
    """Wet yellow-green Glow pool with a soft feathered radial edge."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Base Color"].default_value = sl.rgb(HEX_GLOW)
    bsdf.inputs["Roughness"].default_value = 0.12
    bsdf.inputs["Metallic"].default_value = 0.0
    bsdf.inputs["Emission Color"].default_value = sl.rgb(HEX_GLOW)
    bsdf.inputs["Emission Strength"].default_value = GLOW_STRENGTH
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    tex = nt.nodes.new("ShaderNodeTexCoord")
    grad = nt.nodes.new("ShaderNodeTexGradient")
    grad.gradient_type = "SPHERICAL"
    nt.links.new(tex.outputs["Object"], grad.inputs["Vector"])

    ramp = nt.nodes.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].position = 0.0
    ramp.color_ramp.elements[0].color = (0.0, 0.0, 0.0, 1.0)
    ramp.color_ramp.elements[1].position = 0.35
    ramp.color_ramp.elements[1].color = (1.0, 1.0, 1.0, 1.0)
    nt.links.new(grad.outputs["Fac"], ramp.inputs["Fac"])
    nt.links.new(ramp.outputs["Color"], bsdf.inputs["Alpha"])
    return mat


# ---------------------------------------------------------------------------
# Shared Mesh Datablocks (built ONCE, instanced across all 5 forms)
# ---------------------------------------------------------------------------
def build_core_mesh():
    """Exact core_cube_m black cube with sharp bevels and cross hairline seams
    dividing each of its 6 faces into 4 equal squares.
    Slot 0 = core dark metal; Slot 1 = amber seam (swapped to seam_off on dead).
    """
    mesh = bpy.data.meshes.new("taker_core_mesh")
    bm = bmesh.new()

    h = CORE_SIZE / 2.0
    bmesh.ops.create_cube(bm, size=CORE_SIZE)
    bmesh.ops.bevel(
        bm,
        geom=list(bm.edges),
        offset=0.004,
        segments=2,
        affect="EDGES",
        clamp_overlap=True,
    )
    for f in bm.faces:
        f.material_index = 0
        f.smooth = False

    # Add inlaid hairline cross seams on all 6 faces (0.004 m wide, proud 0.001 m)
    seam_w = 0.004
    seam_d = 0.0025
    seam_len = CORE_SIZE - 0.010

    def add_bar(size_vec, center_vec):
        res = bmesh.ops.create_cube(bm, size=1.0)
        verts = res["verts"]
        scale_mat = Matrix.Diagonal((size_vec[0], size_vec[1], size_vec[2], 1.0))
        bmesh.ops.transform(bm, matrix=scale_mat, verts=verts)
        bmesh.ops.translate(bm, vec=Vector(center_vec), verts=verts)
        vert_set = set(verts)
        for f in bm.faces:
            if all(v in vert_set for v in f.verts):
                f.material_index = 1
                f.smooth = False

    for sign in (-1.0, 1.0):
        # ±Z faces
        add_bar((seam_len, seam_w, seam_d), (0.0, 0.0, sign * h))
        add_bar((seam_w, seam_len, seam_d), (0.0, 0.0, sign * h))
        # ±Y faces
        add_bar((seam_len, seam_d, seam_w), (0.0, sign * h, 0.0))
        add_bar((seam_w, seam_d, seam_len), (0.0, sign * h, 0.0))
        # ±X faces
        add_bar((seam_d, seam_len, seam_w), (sign * h, 0.0, 0.0))
        add_bar((seam_d, seam_w, seam_len), (sign * h, 0.0, 0.0))

    bm.normal_update()
    bm.to_mesh(mesh)
    bm.free()
    mesh.update()
    return mesh


def build_plate_mesh():
    """Flat isosceles triangular plate matching the closed hexagonal bipyramid:
      base along X = [-PLATE_BASE/2, +PLATE_BASE/2], y = 0
      apex at (0, PLATE_ALTITUDE)
      thickness along +Z = [0, PLATE_THICK] (0.02 m)
    Outer face is at z = PLATE_THICK so procedural gold etch sits on top.
    Slot 0 = etched plate metal.
    """
    mesh = bpy.data.meshes.new("taker_plate_mesh")
    bm = bmesh.new()

    hb = PLATE_BASE / 2.0
    v0 = bm.verts.new((-hb, 0.0, 0.0))
    v1 = bm.verts.new((hb, 0.0, 0.0))
    v2 = bm.verts.new((0.0, PLATE_ALTITUDE, 0.0))
    base_face = bm.faces.new((v0, v2, v1))

    res = bmesh.ops.extrude_face_region(bm, geom=[base_face])
    ext_verts = [g for g in res["geom"] if isinstance(g, bmesh.types.BMVert)]
    bmesh.ops.translate(bm, vec=Vector((0.0, 0.0, PLATE_THICK)), verts=ext_verts)
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))

    bmesh.ops.bevel(
        bm,
        geom=list(bm.edges),
        offset=0.002,
        segments=1,
        affect="EDGES",
        clamp_overlap=True,
    )
    for f in bm.faces:
        f.material_index = 0
        f.smooth = False

    bm.normal_update()
    bm.to_mesh(mesh)
    bm.free()
    mesh.update()
    return mesh


def build_ring_segment_mesh():
    """Single broken-ring arc of outer diameter ring_diameter_m (1.4 m),
    rectangular cross-section (RING_RADIAL_W x RING_THICK), spanning RING_ARC_DEG,
    centred on +X in the XY plane.
    Slot 0 = dark ring metal; Slot 1 = amber seam strip on inner & outer rim.
    """
    mesh = bpy.data.meshes.new("taker_ring_mesh")
    bm = bmesh.new()

    segs = 28
    half_ang = math.radians(RING_ARC_DEG / 2.0)
    hz = RING_THICK / 2.0

    def add_arc_band(r_in, r_out, z_lo, z_hi, mat_idx):
        rings = []
        for i in range(segs + 1):
            t = i / segs
            ang = -half_ang + t * (2.0 * half_ang)
            ca, sa = math.cos(ang), math.sin(ang)
            v0 = bm.verts.new((r_in * ca, r_in * sa, z_lo))
            v1 = bm.verts.new((r_out * ca, r_out * sa, z_lo))
            v2 = bm.verts.new((r_out * ca, r_out * sa, z_hi))
            v3 = bm.verts.new((r_in * ca, r_in * sa, z_hi))
            rings.append((v0, v1, v2, v3))

        created = []
        for i in range(segs):
            a0, a1, a2, a3 = rings[i]
            b0, b1, b2, b3 = rings[i + 1]
            created.append(bm.faces.new((a0, b0, b1, a1)))  # bottom
            created.append(bm.faces.new((a3, a2, b2, b3)))  # top
            created.append(bm.faces.new((a1, b1, b2, a2)))  # outer
            created.append(bm.faces.new((a0, a3, b3, b0)))  # inner
        created.append(bm.faces.new((rings[0][0], rings[0][1], rings[0][2], rings[0][3])))
        created.append(bm.faces.new((rings[-1][0], rings[-1][3], rings[-1][2], rings[-1][1])))
        for f in created:
            f.material_index = mat_idx
            f.smooth = False

    # Main black structural arc
    add_arc_band(RING_INNER_R, RING_OUTER_R, -hz, hz, 0)
    # Inlaid hairline amber seam along outer rim & inner rim
    add_arc_band(RING_OUTER_R - 0.001, RING_OUTER_R + 0.0012, -0.0025, 0.0025, 1)
    add_arc_band(RING_INNER_R - 0.0012, RING_INNER_R + 0.001, -0.0025, 0.0025, 1)

    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    bm.normal_update()
    bm.to_mesh(mesh)
    bm.free()
    mesh.update()
    return mesh


# ---------------------------------------------------------------------------
# Environment / Glow props (Forms 3 & 4 only)
# ---------------------------------------------------------------------------
def build_glow_pool_mesh(name, diameter_m):
    mesh = bpy.data.meshes.new(name)
    bm = bmesh.new()
    segs = 48
    r = diameter_m / 2.0
    center = bm.verts.new((0.0, 0.0, 0.0))
    ring_inner = []
    ring_outer = []
    for i in range(segs):
        ang = 2.0 * math.pi * i / segs
        wobble = 1.0 + 0.03 * math.sin(ang * 3.0) + 0.02 * math.cos(ang * 5.0)
        ca, sa = math.cos(ang), math.sin(ang)
        ring_inner.append(bm.verts.new((0.62 * r * wobble * ca, 0.62 * r * wobble * sa, 0.002)))
        ring_outer.append(bm.verts.new((r * wobble * ca, r * wobble * sa, 0.0)))
    for i in range(segs):
        j = (i + 1) % segs
        bm.faces.new((center, ring_inner[i], ring_inner[j]))
        bm.faces.new((ring_inner[i], ring_outer[i], ring_outer[j], ring_inner[j]))
    for f in bm.faces:
        f.smooth = True
    bm.normal_update()
    bm.to_mesh(mesh)
    bm.free()
    mesh.update()
    return mesh


def build_spit_stream_mesh():
    """Stream of Glow running forward (-Y) from beneath core along the lowest
    two funnel plates and dripping down into a small 0.45 m starting pool.
    """
    mesh = bpy.data.meshes.new("taker_spit_glow_mesh")
    bm = bmesh.new()

    # Tapered stream tube from (0, -0.10, 1.38) -> (0, -0.78, 1.05) -> drip to Z=0.003
    pts = [
        (Vector((0.0, -0.05, 1.44)), 0.048),
        (Vector((0.0, -0.32, 1.31)), 0.040),
        (Vector((0.0, -0.60, 1.16)), 0.034),
        (Vector((0.0, -0.78, 1.02)), 0.028),
        (Vector((0.0, -0.82, 0.72)), 0.020),
        (Vector((0.0, -0.84, 0.36)), 0.017),
        (Vector((0.0, -0.85, 0.02)), 0.032),
    ]
    segs = 14
    rings = []
    for p, rad in pts:
        ring = []
        for i in range(segs):
            ang = 2.0 * math.pi * i / segs
            ring.append(bm.verts.new((p.x + rad * math.cos(ang), p.y + rad * math.sin(ang), p.z)))
        rings.append(ring)
    for k in range(len(rings) - 1):
        for i in range(segs):
            j = (i + 1) % segs
            bm.faces.new((rings[k][i], rings[k][j], rings[k + 1][j], rings[k + 1][i]))
    bm.faces.new(list(reversed(rings[0])))
    bm.faces.new(rings[-1])

    # Small 0.45 m starting Glow pool on Z = 0.003
    pr = 0.45 / 2.0
    p_segs = 32
    pc = bm.verts.new((0.0, -0.85, 0.005))
    pring = [
        bm.verts.new((
            pr * math.cos(2.0 * math.pi * i / p_segs),
            -0.85 + pr * math.sin(2.0 * math.pi * i / p_segs),
            0.003,
        ))
        for i in range(p_segs)
    ]
    for i in range(p_segs):
        j = (i + 1) % p_segs
        bm.faces.new((pc, pring[i], pring[j]))

    # Two small mid-air drips
    for dz, dy, dr in [(0.52, -0.83, 0.022), (0.20, -0.84, 0.018)]:
        bmesh.ops.create_icosphere(
            bm, subdivisions=2, radius=dr, matrix=Matrix.Translation((0.0, dy, dz))
        )

    for f in bm.faces:
        f.smooth = True
    bm.normal_update()
    bm.to_mesh(mesh)
    bm.free()
    mesh.update()
    return mesh


def build_dissolving_helmet_mesh():
    """Plain covered soldier's helmet with an eroded/dissolving lower rim
    resting tilted in the Melt Glow pool.
    Slot 0 = matte olive cloth cover; Slot 1 = glowing dissolving lower edge.
    """
    mesh = bpy.data.meshes.new("taker_melt_helmet_mesh")
    bm = bmesh.new()

    segs = 28
    rings_n = 10
    rx, ry, rz = 0.125, 0.145, 0.155
    rings = []
    for j in range(rings_n + 1):
        v = j / rings_n
        phi = v * (math.pi * 0.54)  # slightly past hemisphere
        row = []
        for i in range(segs):
            ang = 2.0 * math.pi * i / segs
            flare = 1.0 + 0.10 * max(0.0, v - 0.72) / 0.28
            # Eroded scallop along the dissolving lower rim
            erode = 0.0
            if j == rings_n:
                erode = 0.022 * math.sin(ang * 5.0 + 0.4) + 0.014 * math.cos(ang * 9.0)
            x = rx * flare * math.sin(phi) * math.cos(ang)
            y = ry * flare * math.sin(phi) * math.sin(ang)
            z = rz * math.cos(phi) + erode
            row.append(bm.verts.new((x, y, z)))
        rings.append(row)

    for j in range(rings_n):
        for i in range(segs):
            k = (i + 1) % segs
            f = bm.faces.new((rings[j][i], rings[j + 1][i], rings[j + 1][k], rings[j][k]))
            f.material_index = 1 if j >= rings_n - 1 else 0
            f.smooth = True

    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    bm.normal_update()
    bm.to_mesh(mesh)
    bm.free()
    mesh.update()
    return mesh


# ---------------------------------------------------------------------------
# Placement helpers
# ---------------------------------------------------------------------------
def plate_matrix_from_triangle(p0, p1, apex, center_ref=Vector((0.0, 0.0, 0.0))):
    """Returns a 4x4 matrix placing the local plate (base on X centred at 0,
    apex at (0, PLATE_ALTITUDE), outer face +Z) onto the triangle (p0, p1, apex)
    with its outer normal pointing away from center_ref.
    """
    base_mid = (p0 + p1) * 0.5
    x_axis = (p1 - p0).normalized()
    y_vec = apex - base_mid
    y_axis = (y_vec - x_axis * y_vec.dot(x_axis)).normalized()
    z_axis = x_axis.cross(y_axis).normalized()
    # Ensure +Z points away from center_ref
    if z_axis.dot(base_mid - center_ref) < 0.0:
        x_axis = -x_axis
        z_axis = x_axis.cross(y_axis).normalized()
    rot = Matrix((
        (x_axis.x, y_axis.x, z_axis.x, 0.0),
        (x_axis.y, y_axis.y, z_axis.y, 0.0),
        (x_axis.z, y_axis.z, z_axis.z, 0.0),
        (0.0, 0.0, 0.0, 1.0),
    ))
    return Matrix.Translation(base_mid) @ rot


def ring_matrix(rot_euler_deg, offset=(0.0, 0.0, 0.0)):
    rot = Euler([math.radians(a) for a in rot_euler_deg], "XYZ").to_matrix().to_4x4()
    return Matrix.Translation(Vector(offset)) @ rot


# ---------------------------------------------------------------------------
# Form 1: model (Travel — closed 12-plate shell, 3 orbiting ring segments)
# ---------------------------------------------------------------------------
def build_travel(meshes, mats):
    col = make_collection("model")
    root = make_empty(NAME, col)

    spawn_part("core", meshes["core"], [mats["core"], mats["amber"]], col, root)

    # Hexagonal bipyramid: 6 upper + 6 lower triangular plates edge-to-edge
    eq = [
        Vector((SHELL_R * math.cos(i * math.pi / 3.0), SHELL_R * math.sin(i * math.pi / 3.0), 0.0))
        for i in range(6)
    ]
    top = Vector((0.0, 0.0, SHELL_H))
    bot = Vector((0.0, 0.0, -SHELL_H))

    idx = 1
    for i in range(6):
        p0, p1 = eq[i], eq[(i + 1) % 6]
        m = plate_matrix_from_triangle(p0, p1, top, Vector((0.0, 0.0, 0.0)))
        spawn_part(f"plate_{idx:02d}", meshes["plate"], [mats["plate"]], col, root, m)
        idx += 1
    for i in range(6):
        p0, p1 = eq[(i + 1) % 6], eq[i]
        m = plate_matrix_from_triangle(p0, p1, bot, Vector((0.0, 0.0, 0.0)))
        spawn_part(f"plate_{idx:02d}", meshes["plate"], [mats["plate"]], col, root, m)
        idx += 1

    # 3 ring segments on distinct tilted axes, staggered azimuths so they never touch
    ring_poses = [
        (60.0, 0.0, 0.0),
        (32.0, -28.0, 125.0),
        (-26.0, 34.0, 240.0),
    ]
    for i, rdeg in enumerate(ring_poses, start=1):
        spawn_part(
            f"ring_{i:02d}",
            meshes["ring"],
            [mats["ring"], mats["amber"]],
            col,
            root,
            ring_matrix(rdeg),
        )

    shift_collection_min_z(root, HOVER_H)
    return col, root


# ---------------------------------------------------------------------------
# Form 2: scout (flat swept dart/wing, span scout_span_m facing -Y)
# ---------------------------------------------------------------------------
def build_scout(meshes, mats):
    col = make_collection("scout")
    root = make_empty("taker_scout", col)

    # Core hangs just below the middle of the swept wing
    spawn_part(
        "scout_core",
        meshes["core"],
        [mats["core"], mats["amber"]],
        col,
        root,
        Matrix.Translation((0.0, 0.12, -CORE_SIZE * 0.56)),
    )

    # 12 plates laid flat edge-to-edge in a swept symmetric dart facing -Y
    scale_x = SCOUT_SPAN / 1.8
    # 6 left + 6 right triangles arranged as a crisp delta dart
    half_specs = [
        # (base_x0, base_y0), (base_x1, base_y1), (apex_x, apex_y), z_lift
        ((0.00, -0.78), (0.30, -0.26), (0.00, -0.10), 0.00),
        ((0.00, -0.10), (0.30, -0.26), (0.30, 0.36), 0.00),
        ((0.30, -0.26), (0.60, 0.16), (0.30, 0.36), 0.005),
        ((0.30, 0.36), (0.60, 0.16), (0.62, 0.68), 0.005),
        ((0.60, 0.16), (0.90, 0.58), (0.62, 0.68), 0.012),
        ((0.00, -0.10), (0.30, 0.36), (0.00, 0.62), 0.00),
    ]

    idx = 1
    for side in (1.0, -1.0):
        for (x0, y0), (x1, y1), (ax, ay), zl in half_specs:
            p0 = Vector((side * x0 * scale_x, y0, zl))
            p1 = Vector((side * x1 * scale_x, y1, zl))
            ap = Vector((side * ax * scale_x, ay, zl))
            m = plate_matrix_from_triangle(p0, p1, ap, Vector((side * x0 * scale_x, y0, -1.0)))
            spawn_part(f"scout_plate_{idx:02d}", meshes["plate"], [mats["plate"]], col, root, m)
            idx += 1

    # 3 ring segments trailing behind (+Y) in a staggered line
    trail_poses = [
        ((0.0, 0.0, -90.0), (0.0, 0.85, 0.06)),
        ((10.0, 0.0, -90.0), (0.0, 1.18, 0.14)),
        ((-10.0, 0.0, -90.0), (0.0, 1.50, 0.22)),
    ]
    for i, (rdeg, off) in enumerate(trail_poses, start=1):
        spawn_part(
            f"scout_ring_{i:02d}",
            meshes["ring"],
            [mats["ring"], mats["amber"]],
            col,
            root,
            ring_matrix(rdeg, off),
        )

    shift_collection_min_z(root, SCOUT_HOVER_H)
    return col, root


# ---------------------------------------------------------------------------
# Form 3: spit (12-petal faceted funnel facing -Y, exposed core, Glow stream)
# ---------------------------------------------------------------------------
def build_spit(meshes, mats):
    col = make_collection("spit")
    root = make_empty("taker_spit", col)

    # Core exposed at the back of the funnel
    spawn_part(
        "spit_core",
        meshes["core"],
        [mats["core"], mats["amber"]],
        col,
        root,
        Matrix.Translation((0.0, 0.16, 0.0)),
    )

    # 12 plates forming an open forward funnel facing -Y, mouth ~1.0 m across
    mouth_r = 0.50
    rear_r = 0.28
    mouth_y = -0.64
    rear_y = 0.10
    center_ref = Vector((0.0, -1.2, 0.0))

    for i in range(12):
        a0 = 2.0 * math.pi * i / 12.0
        a1 = 2.0 * math.pi * (i + 1) / 12.0
        am = 0.5 * (a0 + a1)
        p0 = Vector((mouth_r * math.cos(a0), mouth_y, mouth_r * math.sin(a0)))
        p1 = Vector((mouth_r * math.cos(a1), mouth_y, mouth_r * math.sin(a1)))
        ap = Vector((rear_r * math.cos(am), rear_y, rear_r * math.sin(am)))
        m = plate_matrix_from_triangle(p0, p1, ap, center_ref)
        spawn_part(f"spit_plate_{i + 1:02d}", meshes["plate"], [mats["plate"]], col, root, m)

    # 3 ring segments orbiting calmly around the rear half of the funnel
    ring_poses = [
        ((72.0, 0.0, 15.0), (0.0, 0.18, 0.0)),
        ((72.0, 0.0, 135.0), (0.0, 0.24, 0.0)),
        ((72.0, 0.0, 255.0), (0.0, 0.20, 0.0)),
    ]
    for i, (rdeg, off) in enumerate(ring_poses, start=1):
        spawn_part(
            f"spit_ring_{i:02d}",
            meshes["ring"],
            [mats["ring"], mats["amber"]],
            col,
            root,
            ring_matrix(rdeg, off),
        )

    shift_collection_min_z(root, HOVER_H)

    # Separate environment/Glow prop resting on ground Z = 0.003 m
    glow_mesh = build_spit_stream_mesh()
    glow_obj = bpy.data.objects.new("spit_glow", glow_mesh)
    glow_obj.parent = root
    glow_obj.data.materials.append(mats["glow"])
    col.objects.link(glow_obj)

    return col, root


# ---------------------------------------------------------------------------
# Form 4: melt (downward flat conical ring 1.6 m, core bottom Z = 0.5 m, pool & helmet)
# ---------------------------------------------------------------------------
def build_melt(meshes, mats):
    col = make_collection("melt")
    root = make_empty("taker_melt", col)

    # Core hangs fully exposed at the lowest point: bottom of cube at Z = 0.5 m
    core_center_z = 0.5 + CORE_SIZE / 2.0
    spawn_part(
        "melt_core",
        meshes["core"],
        [mats["core"], mats["amber"]],
        col,
        root,
        Matrix.Translation((0.0, 0.0, core_center_z)),
    )

    # 12 plates spread in a downward-facing flat conical ring 1.6 m across
    outer_r = 0.80
    inner_r = 0.28
    outer_z = core_center_z + 0.34
    inner_z = core_center_z + 0.54
    center_ref = Vector((0.0, 0.0, 0.0))

    for i in range(12):
        a0 = 2.0 * math.pi * i / 12.0
        a1 = 2.0 * math.pi * (i + 1) / 12.0
        am = 0.5 * (a0 + a1)
        p0 = Vector((outer_r * math.cos(a0), outer_r * math.sin(a0), outer_z))
        p1 = Vector((outer_r * math.cos(a1), outer_r * math.sin(a1), outer_z))
        ap = Vector((inner_r * math.cos(am), inner_r * math.sin(am), inner_z))
        m = plate_matrix_from_triangle(p0, p1, ap, center_ref)
        spawn_part(f"melt_plate_{i + 1:02d}", meshes["plate"], [mats["plate"]], col, root, m)

    # 3 ring segments hovering around the outer edge of the cone
    ring_poses = [
        ((8.0, 6.0, 10.0), (0.0, 0.0, outer_z + 0.12)),
        ((-8.0, 6.0, 130.0), (0.0, 0.0, outer_z + 0.18)),
        ((4.0, -9.0, 250.0), (0.0, 0.0, outer_z + 0.10)),
    ]
    for i, (rdeg, off) in enumerate(ring_poses, start=1):
        spawn_part(
            f"melt_ring_{i:02d}",
            meshes["ring"],
            [mats["ring"], mats["amber"]],
            col,
            root,
            ring_matrix(rdeg, off),
        )

    # 1.6 m diameter Glow pool on Z = 0.003 m with soft feathered rim
    pool_mesh = build_glow_pool_mesh("taker_melt_pool_mesh", 1.6)
    pool_obj = bpy.data.objects.new("melt_glow_pool", pool_mesh)
    pool_obj.parent = root
    pool_obj.location = Vector((0.0, 0.0, 0.003))
    pool_obj.data.materials.append(mats["glow_pool"])
    col.objects.link(pool_obj)

    # Half-sunk tilted covered soldier's helmet dissolving into the pool
    helmet_mesh = build_dissolving_helmet_mesh()
    helmet_obj = bpy.data.objects.new("melt_helmet", helmet_mesh)
    helmet_obj.parent = root
    helmet_obj.location = Vector((0.18, -0.22, -0.015))
    helmet_obj.rotation_euler = Euler((math.radians(24.0), math.radians(-18.0), math.radians(38.0)), "XYZ")
    helmet_obj.data.materials.append(mats["helmet"])
    helmet_obj.data.materials.append(mats["glow"])
    col.objects.link(helmet_obj)

    return col, root


# ---------------------------------------------------------------------------
# Form 5: dead (Wreck — shut down inside one 2 m x 2 m square on Z = 0)
# ---------------------------------------------------------------------------
def build_dead(meshes, mats):
    col = make_collection("dead")
    root = make_empty("dead_taker", col)

    # Intact 0.4 m black cube resting slightly tilted on Z = 0 with dark unlit seams
    core_m = Matrix.Translation((-0.08, 0.05, CORE_SIZE * 0.5)) @ Euler(
        (0.0, 0.0, math.radians(22.0)), "XYZ"
    ).to_matrix().to_4x4()
    spawn_part("dead_core", meshes["core"], [mats["core"], mats["seam_off"]], col, root, core_m)

    # 12 plates scattered flat/overlapping inside [-0.95, 0.95] square
    plate_layouts = [
        # (x, y, z, rx_deg, ry_deg, rz_deg)
        (-0.48, -0.58, 0.002, 0.0, 0.0, 18.0),
        (0.28, -0.62, 0.002, 0.0, 0.0, 112.0),
        (0.62, -0.18, 0.002, 0.0, 0.0, 205.0),
        (-0.62, 0.14, 0.002, 0.0, 0.0, 285.0),
        (-0.22, 0.58, 0.002, 0.0, 0.0, 46.0),
        (0.36, 0.52, 0.002, 0.0, 0.0, 152.0),
        (-0.32, -0.28, 0.024, 3.0, -4.0, 68.0),
        (0.40, -0.22, 0.026, -2.5, 3.5, 240.0),
        (0.10, 0.34, 0.024, 4.0, 2.0, 315.0),
        (-0.46, 0.32, 0.025, -3.5, -2.0, 95.0),
        (0.56, 0.22, 0.026, 2.0, -3.0, 182.0),
        (-0.08, -0.52, 0.026, -3.0, 2.5, 272.0),
    ]
    for i, (px, py, pz, rx, ry, rz) in enumerate(plate_layouts, start=1):
        m = Matrix.Translation((px, py, pz)) @ Euler(
            (math.radians(rx), math.radians(ry), math.radians(rz)), "XYZ"
        ).to_matrix().to_4x4()
        spawn_part(f"dead_plate_{i:02d}", meshes["plate"], [mats["plate"]], col, root, m)

    # 3 ring arcs dropped flat / resting on plates with dark unlit seams
    dead_rings = [
        ((0.0, 0.0, 32.0), (-0.12, -0.10, 0.015)),
        ((4.0, -3.0, 165.0), (0.05, 0.14, 0.038)),
        ((-3.0, 4.0, 275.0), (0.14, -0.06, 0.048)),
    ]
    for i, (rdeg, off) in enumerate(dead_rings, start=1):
        spawn_part(
            f"dead_ring_{i:02d}",
            meshes["ring"],
            [mats["ring"], mats["seam_off"]],
            col,
            root,
            ring_matrix(rdeg, off),
        )

    return col, root


def main():
    sl.reset_scene()
    mats = make_materials()
    meshes = {
        "core": build_core_mesh(),
        "plate": build_plate_mesh(),
        "ring": build_ring_segment_mesh(),
    }

    col_travel, travel_root = build_travel(meshes, mats)
    col_scout, _ = build_scout(meshes, mats)
    col_spit, _ = build_spit(meshes, mats)
    col_melt, _ = build_melt(meshes, mats)
    col_dead, _ = build_dead(meshes, mats)

    # Write size.json measured from Form 1 (travel)
    sl.write_size_json(os.path.join(HERE, "size.json"), NAME, [travel_root])

    # Hide alternate forms and wreck by default before saving
    col_scout.hide_render = True
    col_spit.hide_render = True
    col_melt.hide_render = True
    col_dead.hide_render = True

    out_blend = os.path.join(HERE, "model.blend")
    bpy.ops.wm.save_as_mainfile(filepath=out_blend)
    print(f"Saved {out_blend}")


if __name__ == "__main__":
    main()
