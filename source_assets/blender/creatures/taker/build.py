"""Builds the taker (on screen: BROODER) from nothing and saves model.blend.

  flatpak run org.blender.Blender -b --python "<full path>/build.py"

The file holds five collections. Every one has the same parts: one cube
core, twelve triangular plates, three ring segments. Only their places differ.
  model   form 1, travel: plates closed into one faceted solid (root "taker")
  scout   form 2: plates laid flat as a dart (root "taker_scout")
  spit    form 3: plates opened forward as a funnel (root "taker_spit")
  melt    form 4: plates spread in a flat cone over a pool (root "taker_melt")
  dead    the wreck: parts fallen in one square (root "dead_taker")

Sizes the scale sheet gives are read from the sheet. Sizes that only the job
text gives are named below.
"""
import math
import os
import random
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.normpath(os.path.join(HERE, "..", "..", "..", "scale")))

import bpy
import bmesh
from mathutils import Matrix, Vector

import scale_lib as sl

NAME = "taker"
T = sl.thing(NAME)
CLOSED = float(T["closed_size_m"])          # travel form, across
CORE = float(T["core_cube_m"])              # the cube
RING_D = float(T["ring_diameter_m"])        # the broken ring
HOVER = float(T["hover_height_m"])          # lowest point, travel and spit
SCOUT_SPAN = float(T["scout_span_m"])       # flat wing, across
SCOUT_HOVER = float(T["scout_hover_height_m"])

# ---- sizes and facts from the job text (not in the sheet) -----------------
PLATE_LONG = 0.75        # a plate's long edge
PLATE_THICK = 0.02
PLATE_COUNT = 12
RING_COUNT = 3
SPIT_MOUTH = 1.0         # funnel mouth, across
MELT_ACROSS = 1.6        # flat cone, across; the pool is the same
MELT_CORE_LOW = 0.5      # lowest point of the core above the ground in form 4
HELMET_HEX = "#5c6455"

# ---- choices this script makes inside those sizes --------------------------
# Twelve equal plates close into a six-sided double pyramid: six above, six
# below. Its width is the sheet's closed size, so the plate's short edge is
# half of that and its two long edges are the job's 0.75 m.
PLATE_BASE = CLOSED / 2.0
PLATE_H = math.sqrt(PLATE_LONG ** 2 - (PLATE_BASE / 2.0) ** 2)   # base to tip
GAP = 0.006              # even hairline gap round every plate
RING_BAR = 0.045         # square bar of a ring segment
RING_ARC_DEG = 78.0
SEAM = 0.004             # hairline seam in the cube
SPIT_FLARE_DEG = 30.0    # how far the six petals of form 3 swing open

REG = "#0b0b0c"
GOLD = "#8a6a2a"
AMBER = "#ffa01e"
GLOW = "#c8e61e"


# ----------------------------------------------------------------------------
# materials
# ----------------------------------------------------------------------------
def make_materials():
    m = {}
    m["reg"] = sl.new_material("registrar_metal", REG, roughness=0.35, metallic=1.0)[0]
    m["gold"] = sl.new_material("etched_gold", GOLD, roughness=0.55, metallic=1.0)[0]
    m["amber"] = sl.new_material("amber_seam", AMBER, roughness=0.4,
                                 emission_hex=AMBER, emission_strength=6.0)[0]
    m["dark_seam"] = sl.new_material("seam_dark", "#050505", roughness=0.6)[0]
    m["glow"] = sl.new_material("glow_fluid", "#6f8410", roughness=0.08,
                                emission_hex=GLOW, emission_strength=2.6)[0]
    m["helmet"] = sl.new_material("helmet_cloth", HELMET_HEX, roughness=0.9)[0]
    m["pool"] = pool_material()
    m["helmet_melt"] = helmet_material()
    return m


def pool_material():
    """The Glow on the ground: bright in the middle, breaking up to nothing at
    a soft ragged edge. The disc is one unit across in its own UV (object
    coordinates), so the same material fits any pool size."""
    mat = bpy.data.materials.new("glow_pool")
    mat.use_nodes = True
    nt = mat.node_tree
    for n in list(nt.nodes):
        nt.nodes.remove(n)
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    mix = nt.nodes.new("ShaderNodeMixShader")
    clear = nt.nodes.new("ShaderNodeBsdfTransparent")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Base Color"].default_value = sl.rgb("#6f8410")
    bsdf.inputs["Roughness"].default_value = 0.06
    bsdf.inputs["Emission Color"].default_value = sl.rgb(GLOW)
    coord = nt.nodes.new("ShaderNodeTexCoord")
    length = nt.nodes.new("ShaderNodeVectorMath")
    length.operation = "LENGTH"
    nt.links.new(coord.outputs["Object"], length.inputs[0])
    noise = nt.nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = 5.0
    noise.inputs["Detail"].default_value = 5.0
    nt.links.new(coord.outputs["Object"], noise.inputs["Vector"])
    # radius + noise wobble, then a soft step: 1 inside, 0 outside
    wob = nt.nodes.new("ShaderNodeMath")
    wob.operation = "MULTIPLY_ADD"
    nt.links.new(noise.outputs["Fac"], wob.inputs[0])
    wob.inputs[1].default_value = 0.34
    nt.links.new(length.outputs["Value"], wob.inputs[2])
    ramp = nt.nodes.new("ShaderNodeMapRange")
    ramp.inputs["From Min"].default_value = 0.56
    ramp.inputs["From Max"].default_value = 0.70
    ramp.inputs["To Min"].default_value = 1.0
    ramp.inputs["To Max"].default_value = 0.0
    nt.links.new(wob.outputs[0], ramp.inputs["Value"])
    # veins: the fluid is not one even colour
    vein = nt.nodes.new("ShaderNodeTexNoise")
    vein.inputs["Scale"].default_value = 11.0
    vein.inputs["Detail"].default_value = 8.0
    nt.links.new(coord.outputs["Object"], vein.inputs["Vector"])
    strength = nt.nodes.new("ShaderNodeMapRange")
    strength.inputs["From Min"].default_value = 0.35
    strength.inputs["From Max"].default_value = 0.7
    strength.inputs["To Min"].default_value = 0.5
    strength.inputs["To Max"].default_value = 2.4
    nt.links.new(vein.outputs["Fac"], strength.inputs["Value"])
    nt.links.new(strength.outputs["Result"], bsdf.inputs["Emission Strength"])
    nt.links.new(ramp.outputs["Result"], mix.inputs["Fac"])
    nt.links.new(clear.outputs[0], mix.inputs[1])
    nt.links.new(bsdf.outputs[0], mix.inputs[2])
    nt.links.new(mix.outputs[0], out.inputs["Surface"])
    return mat


def helmet_material():
    """Cloth-covered helmet whose lower part is being taken apart: the cloth
    gives way to the Glow in a ragged band, then to nothing."""
    mat = bpy.data.materials.new("helmet_dissolving")
    mat.use_nodes = True
    nt = mat.node_tree
    for n in list(nt.nodes):
        nt.nodes.remove(n)
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    cloth = nt.nodes.new("ShaderNodeBsdfPrincipled")
    cloth.inputs["Base Color"].default_value = sl.rgb(HELMET_HEX)
    cloth.inputs["Roughness"].default_value = 0.9
    glow = nt.nodes.new("ShaderNodeBsdfPrincipled")
    glow.inputs["Base Color"].default_value = sl.rgb(GLOW)
    glow.inputs["Roughness"].default_value = 0.1
    glow.inputs["Emission Color"].default_value = sl.rgb(GLOW)
    glow.inputs["Emission Strength"].default_value = 5.0
    clear = nt.nodes.new("ShaderNodeBsdfTransparent")
    geo = nt.nodes.new("ShaderNodeNewGeometry")
    sep = nt.nodes.new("ShaderNodeSeparateXYZ")
    nt.links.new(geo.outputs["Position"], sep.inputs[0])
    noise = nt.nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = 22.0
    noise.inputs["Detail"].default_value = 6.0
    nt.links.new(geo.outputs["Position"], noise.inputs["Vector"])
    h = nt.nodes.new("ShaderNodeMath")          # world height, made ragged
    h.operation = "MULTIPLY_ADD"
    nt.links.new(noise.outputs["Fac"], h.inputs[0])
    h.inputs[1].default_value = 0.09
    nt.links.new(sep.outputs["Z"], h.inputs[2])
    to_glow = nt.nodes.new("ShaderNodeMapRange")    # 0 = cloth, 1 = glow
    to_glow.inputs["From Min"].default_value = 0.155
    to_glow.inputs["From Max"].default_value = 0.115
    nt.links.new(h.outputs[0], to_glow.inputs["Value"])
    gone = nt.nodes.new("ShaderNodeMapRange")       # 1 = gone
    gone.inputs["From Min"].default_value = 0.085
    gone.inputs["From Max"].default_value = 0.065
    nt.links.new(h.outputs[0], gone.inputs["Value"])
    m1 = nt.nodes.new("ShaderNodeMixShader")
    nt.links.new(to_glow.outputs["Result"], m1.inputs["Fac"])
    nt.links.new(cloth.outputs[0], m1.inputs[1])
    nt.links.new(glow.outputs[0], m1.inputs[2])
    m2 = nt.nodes.new("ShaderNodeMixShader")
    nt.links.new(gone.outputs["Result"], m2.inputs["Fac"])
    nt.links.new(m1.outputs[0], m2.inputs[1])
    nt.links.new(clear.outputs[0], m2.inputs[2])
    nt.links.new(m2.outputs[0], out.inputs["Surface"])
    return mat


# ----------------------------------------------------------------------------
# the three kinds of part, each built once
# ----------------------------------------------------------------------------
def plate_mesh(mats):
    """One triangular plate. Local frame: the short edge lies on X, centred on
    the origin (the hinge). The tip is at +Y. The outer, etched face is at
    Z = 0 and the plate's thickness goes to -Z."""
    half = PLATE_BASE / 2.0
    a, b, c = Vector((-half, 0, 0)), Vector((half, 0, 0)), Vector((0, PLATE_H, 0))
    area = 0.5 * PLATE_BASE * PLATE_H
    per = PLATE_BASE + 2 * PLATE_LONG
    inr = 2 * area / per
    inc = Vector((0.0, inr, 0.0))                   # incentre
    k = (inr - GAP) / inr
    tri = [inc + (p - inc) * k for p in (a, b, c)]  # inset by the hairline gap
    bm = bmesh.new()
    top = [bm.verts.new(p) for p in tri]
    bot = [bm.verts.new(p + Vector((0, 0, -PLATE_THICK))) for p in tri]
    bm.faces.new(top)
    bm.faces.new(list(reversed(bot)))
    for i in range(3):
        j = (i + 1) % 3
        bm.faces.new([top[j], top[i], bot[i], bot[j]])
    for f in bm.faces:
        f.material_index = 0

    lift = 0.0009

    def annulus(centre, r, w, seg=56, a0=0.0, a1=2 * math.pi):
        n = max(3, int(seg * (a1 - a0) / (2 * math.pi)))
        ring = []
        for i in range(n + 1):
            t = a0 + (a1 - a0) * i / n
            d = Vector((math.cos(t), math.sin(t), 0))
            ring.append((bm.verts.new(centre + d * (r - w / 2) + Vector((0, 0, lift))),
                         bm.verts.new(centre + d * (r + w / 2) + Vector((0, 0, lift)))))
        for i in range(n):
            f = bm.faces.new([ring[i][0], ring[i][1], ring[i + 1][1], ring[i + 1][0]])
            f.material_index = 1

    def line(p, q, w):
        d = (q - p).normalized()
        s = Vector((-d.y, d.x, 0)) * (w / 2)
        up = Vector((0, 0, lift))
        f = bm.faces.new([bm.verts.new(p - s + up), bm.verts.new(p + s + up),
                          bm.verts.new(q + s + up), bm.verts.new(q - s + up)])
        f.material_index = 1

    # Etched measuring marks: fine, dull, exact. Never glowing.
    annulus(inc, inr * 0.80, 0.0035)
    annulus(inc, inr * 0.46, 0.0025)
    annulus(inc, inr * 0.62, 0.0025, a0=math.radians(200), a1=math.radians(340))
    tip_c = Vector((0.0, PLATE_H * 0.74, 0.0))
    annulus(tip_c, 0.034, 0.0025, seg=32)
    line(Vector((0, inr * 1.80 + 0.01, 0)), Vector((0, PLATE_H * 0.74 - 0.034, 0)), 0.0025)
    line(Vector((0, GAP + 0.012, 0)), Vector((0, inr * 0.20, 0)), 0.0025)
    for sx in (-1, 1):
        line(Vector((sx * half * 0.80, 0.03, 0)), Vector((sx * inr * 0.80 * 0.72, inr * 0.45, 0)), 0.002)
        for i in range(5):                          # tick marks along the short edge
            x = sx * (0.05 + 0.04 * i)
            line(Vector((x, 0.018, 0)), Vector((x, 0.018 + (0.022 if i % 2 == 0 else 0.012), 0)), 0.002)
    bm.normal_update()
    me = bpy.data.meshes.new("plate_mesh")
    bm.to_mesh(me)
    bm.free()
    me.materials.append(mats["reg"])
    me.materials.append(mats["gold"])
    return me


def core_mesh(mats, lit=True):
    """The cube: exact, flat, sharp. A hairline seam divides each face into
    four. Built as eight blocks round an inner cube that carries the light."""
    bm = bmesh.new()
    q = (CORE - SEAM) / 2.0                     # one block
    off = q / 2.0 + SEAM / 2.0
    for sx in (-1, 1):
        for sy in (-1, 1):
            for sz in (-1, 1):
                bmesh.ops.create_cube(bm, size=1.0,
                                      matrix=Matrix.Translation((sx * off, sy * off, sz * off))
                                      @ Matrix.Diagonal((q, q, q, 1.0)))
    for f in bm.faces:
        f.material_index = 0
    inner = bmesh.ops.create_cube(bm, size=CORE - 0.012)
    for v in inner["verts"]:
        for f in v.link_faces:
            f.material_index = 1
    bm.normal_update()
    me = bpy.data.meshes.new("core_mesh" if lit else "core_mesh_dark")
    bm.to_mesh(me)
    bm.free()
    me.materials.append(mats["reg"])
    me.materials.append(mats["amber"] if lit else mats["dark_seam"])
    return me


def ring_mesh(mats, lit=True):
    """One arc of the broken ring, lying in its own XY plane, centred on the
    origin of the ring. Square bar, black, with one amber seam on the outside."""
    r = RING_D / 2.0
    half = math.radians(RING_ARC_DEG) / 2.0
    n = 40
    hb = RING_BAR / 2.0
    bm = bmesh.new()
    rows = []
    for i in range(n + 1):
        t = -half + 2 * half * i / n
        d = Vector((math.cos(t), math.sin(t), 0))
        rows.append([bm.verts.new(d * (r - hb) + Vector((0, 0, -hb))),
                     bm.verts.new(d * (r + hb) + Vector((0, 0, -hb))),
                     bm.verts.new(d * (r + hb) + Vector((0, 0, hb))),
                     bm.verts.new(d * (r - hb) + Vector((0, 0, hb)))])
    for i in range(n):
        for k in range(4):
            j = (k + 1) % 4
            bm.faces.new([rows[i][k], rows[i][j], rows[i + 1][j], rows[i + 1][k]]).material_index = 0
    bm.faces.new(list(reversed(rows[0]))).material_index = 0
    bm.faces.new(rows[n]).material_index = 0
    # the seam: a thin strip just proud of the outer face
    sw, sp = 0.006, 0.0012
    prev = None
    for i in range(n + 1):
        t = -half * 0.96 + 2 * half * 0.96 * i / n
        d = Vector((math.cos(t), math.sin(t), 0))
        cur = (bm.verts.new(d * (r + hb + sp) + Vector((0, 0, -sw / 2))),
               bm.verts.new(d * (r + hb + sp) + Vector((0, 0, sw / 2))))
        if prev:
            bm.faces.new([prev[0], cur[0], cur[1], prev[1]]).material_index = 1
        prev = cur
    bm.normal_update()
    me = bpy.data.meshes.new("ring_mesh" if lit else "ring_mesh_dark")
    bm.to_mesh(me)
    bm.free()
    me.materials.append(mats["reg"])
    me.materials.append(mats["amber"] if lit else mats["dark_seam"])
    return me


# ----------------------------------------------------------------------------
# placing parts
# ----------------------------------------------------------------------------
def plate_matrix(a, b, tip, outward):
    """Matrix that puts a plate with its short edge on a-b and its tip toward
    `tip`, etched face toward `outward` (a point on the outer side)."""
    a, b, tip = Vector(a), Vector(b), Vector(tip)
    mid = (a + b) / 2.0
    x = (b - a).normalized()
    y = tip - mid
    y = (y - x * y.dot(x)).normalized()
    z = x.cross(y)
    if z.dot(Vector(outward) - mid) < 0:
        x = -x
        z = x.cross(y)
    m = Matrix((x, y, z)).transposed().to_4x4()
    m.translation = mid
    return m


def ring_matrix(centre, axis, spin_deg=0.0):
    """A ring segment whose ring is centred on `centre` with its plane normal
    to `axis`, the arc turned `spin_deg` round that axis."""
    z = Vector(axis).normalized()
    m = z.to_track_quat("Z", "Y").to_matrix().to_4x4()
    m = m @ Matrix.Rotation(math.radians(spin_deg), 4, "Z")
    m.translation = Vector(centre)
    return m


def new_collection(name):
    c = bpy.data.collections.new(name)
    bpy.context.scene.collection.children.link(c)
    return c


def new_empty(coll, name, parent=None):
    e = bpy.data.objects.new(name, None)
    e.empty_display_size = 0.1
    coll.objects.link(e)
    if parent:
        e.parent = parent
    return e


def put(coll, name, mesh, matrix, parent):
    ob = bpy.data.objects.new(name, mesh)
    coll.objects.link(ob)
    ob.parent = parent
    ob.matrix_world = matrix
    return ob


def assemble(coll, root_name, meshes, plates, core_m, rings, prefix):
    """One form: a root empty, the core, twelve plates, three ring segments."""
    assert len(plates) == PLATE_COUNT and len(rings) == RING_COUNT
    root = new_empty(coll, root_name)
    put(coll, prefix + "core", meshes["core"], core_m, root)
    for i, m in enumerate(plates):
        put(coll, "%splate_%02d" % (prefix, i + 1), meshes["plate"], m, root)
    for i, m in enumerate(rings):
        put(coll, "%sring_%d" % (prefix, i + 1), meshes["ring"], m, root)
    return root


def lowest(coll):
    bpy.context.view_layer.update()
    z = 1e9
    for o in coll.objects:
        if o.type != "MESH":
            continue
        for v in o.data.vertices:
            z = min(z, (o.matrix_world @ v.co).z)
    return z


def lift_to(coll, root, height, only=None):
    """Move the whole form so its lowest point (or the lowest point of the
    objects whose names contain `only`) is `height` above the ground."""
    bpy.context.view_layer.update()
    z = 1e9
    for o in coll.objects:
        if o.type != "MESH" or (only and only not in o.name):
            continue
        for v in o.data.vertices:
            z = min(z, (o.matrix_world @ v.co).z)
    root.location.z += height - z
    bpy.context.view_layer.update()


# ----------------------------------------------------------------------------
# the four forms and the wreck
# ----------------------------------------------------------------------------
def form_travel():
    """Six plates above and six below close into one faceted solid."""
    r = CLOSED / 2.0
    h = math.sqrt(PLATE_H ** 2 - (r * math.cos(math.pi / 6)) ** 2)
    eq = [Vector((r * math.cos(math.radians(60 * i + 30)), r * math.sin(math.radians(60 * i + 30)), 0))
          for i in range(6)]
    plates = []
    for sgn in (1, -1):
        for i in range(6):
            a, b = eq[i], eq[(i + 1) % 6]
            tip = Vector((0, 0, sgn * h))
            out = (a + b + tip) / 3.0 * 2.0
            plates.append(plate_matrix(a, b, tip, out))
    core = Matrix.Identity(4)
    rings = [ring_matrix((0, 0, 0), (0.25, 0.10, 1.0), 20),
             ring_matrix((0, 0, 0), (1.0, 0.35, 0.30), 150),
             ring_matrix((0, 0, 0), (-0.30, 1.0, 0.45), 265)]
    return plates, core, rings


def form_scout():
    """Flat dart, nose at -Y. Rows of 1, 3 and 5 plates make the head; three
    more trail from the back edge. Etched faces up."""
    b, h = PLATE_BASE, PLATE_H
    up = Vector((0, 0, 10.0))
    plates = []
    y0 = -2.0 * h                       # nose tip; rows go back (+Y) from here
    for row, count in enumerate((1, 3, 5)):
        ya, yb = y0 + row * h, y0 + (row + 1) * h          # front, back of the row
        ups = (count + 1) // 2                              # tips forward
        x_left = -(ups * b) / 2.0
        for i in range(ups):
            xa = x_left + i * b
            plates.append(plate_matrix((xa, yb, 0), (xa + b, yb, 0), (xa + b / 2, ya, 0), up))
        for i in range(ups - 1):                            # tips back, between them
            xa = x_left + b / 2 + i * b
            plates.append(plate_matrix((xa, ya, 0), (xa + b, ya, 0), (xa + b / 2, yb, 0), up))
    yb = y0 + 3 * h
    for i in range(3):                                      # the trailing three
        xa = -1.5 * b + i * b
        plates.append(plate_matrix((xa, yb, 0), (xa + b, yb, 0), (xa + b / 2, yb + h, 0), up))
    assert abs(3 * b - SCOUT_SPAN) < 1e-6, "the dart's span must be the sheet's scout span"
    core = Matrix.Translation((0, -0.25 * h, -(CORE / 2 + 0.07)))
    rings = []
    for i in range(3):          # trailing behind in a line, each on its own axis
        rings.append(ring_matrix((0, yb + h + 0.55 + i * 0.62, 0.0),
                                 [(0.0, 1.0, 0.25), (0.35, 1.0, -0.15), (-0.3, 1.0, 0.1)][i],
                                 [90, 200, 320][i]))
    return plates, core, rings


def form_spit():
    """A six-sided tube on its side, mouth facing -Y, opened like a flower.
    Six plates stand with their short edges edge to edge round the mouth and
    their tips at the back. The other six sit the other way round between
    them, short edges round the back, and swing their tips outward at the
    front as petals. The core sits exposed in the open back."""
    r = PLATE_BASE                              # a hexagon whose side is the short edge
    depth = math.sqrt(PLATE_H ** 2 - (r - r * math.cos(math.pi / 6)) ** 2)
    front = [Vector((r * math.cos(math.radians(60 * i)), 0.0, r * math.sin(math.radians(60 * i))))
             for i in range(6)]
    back = [Vector((r * math.cos(math.radians(60 * i + 30)), depth, r * math.sin(math.radians(60 * i + 30))))
            for i in range(6)]
    plates = []
    for i in range(6):                          # the mouth ring
        a, b = front[i], front[(i + 1) % 6]
        tip = back[i]
        plates.append(plate_matrix(a, b, tip, (a + b + tip) / 3 * 2 - Vector((0, depth, 0))))
    flare = math.radians(SPIT_FLARE_DEG)
    for i in range(6):                          # the petals
        a, b = back[i], back[(i + 1) % 6]
        mid = (a + b) / 2
        v = front[(i + 1) % 6] - mid
        axis = (b - a).normalized()
        best = None
        for sgn in (1, -1):
            w = Matrix.Rotation(sgn * flare, 3, axis) @ v
            tip = mid + w
            rad = math.hypot(tip.x, tip.z)
            if best is None or rad > best[0]:
                best = (rad, tip)
        tip = best[1]
        out = Vector((mid.x * 3, mid.y, mid.z * 3))
        plates.append(plate_matrix(a, b, tip, out))
    core = Matrix.Translation((0, depth + 0.04, 0)) @ Matrix.Rotation(math.radians(45), 4, "Y")
    rings = [ring_matrix((0, depth * 0.30, 0), (0.0, 1.0, 0.10), 100),
             ring_matrix((0, depth * 0.62, 0), (0.18, 1.0, -0.12), 215),
             ring_matrix((0, depth * 0.94, 0), (-0.12, 1.0, 0.2), 330)]
    return plates, core, rings, depth


def form_melt():
    """Flat cone facing down: short edges at the rim, tips in at the core,
    which hangs at the lowest point."""
    rim = MELT_ACROSS / 2.0
    plates = []
    rise = 0.20
    for layer in (0, 1):
        for i in range(6):
            t = math.radians(60 * i + layer * 30)
            rr = rim - 0.004
            half = math.asin(PLATE_BASE / 2 / rr)
            z_rim = rise + layer * 0.03
            a = Vector((rr * math.cos(t - half), rr * math.sin(t - half), z_rim))
            b = Vector((rr * math.cos(t + half), rr * math.sin(t + half), z_rim))
            mid_r = rr * math.cos(half)
            tip_r = mid_r - math.sqrt(PLATE_H ** 2 - rise ** 2)
            tip = Vector((tip_r * math.cos(t), tip_r * math.sin(t), layer * 0.03))
            plates.append(plate_matrix(a, b, tip, Vector((0, 0, -10.0))))
    core = Matrix.Translation((0, 0, -CORE / 2 - 0.02))
    rings = [ring_matrix((0, 0, 0.40), (0.0, 0.10, 1.0), 30),
             ring_matrix((0, 0, 0.47), (0.12, -0.06, 1.0), 150),
             ring_matrix((0, 0, 0.54), (-0.10, 0.08, 1.0), 270)]
    return plates, core, rings


def glow_strip(coll, name, pts, width, mat, parent):
    """A thin ribbon of fluid along a list of points (world), facing up/out."""
    bm = bmesh.new()
    prev = None
    for i, p in enumerate(pts):
        p = Vector(p)
        d = (Vector(pts[min(i + 1, len(pts) - 1)]) - Vector(pts[max(i - 1, 0)])).normalized()
        s = d.cross(Vector((0, 0, 1)))
        if s.length < 1e-4:
            s = Vector((1, 0, 0))
        s = s.normalized() * (width[i] if isinstance(width, (list, tuple)) else width) / 2
        cur = (bm.verts.new(p - s), bm.verts.new(p + s))
        if prev:
            bm.faces.new([prev[0], prev[1], cur[1], cur[0]])
        prev = cur
    me = bpy.data.meshes.new(name + "_mesh")
    bm.to_mesh(me)
    bm.free()
    me.materials.append(mat)
    ob = bpy.data.objects.new(name, me)
    coll.objects.link(ob)
    ob.parent = parent
    m = ob.modifiers.new("thick", "SOLIDIFY")
    m.thickness = 0.012
    m.offset = 0.0
    return ob


def glow_drop(coll, name, at, r, mat, parent):
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=2, radius=r,
                               matrix=Matrix.Translation(at) @ Matrix.Diagonal((1, 1, 3.4, 1)))
    for f in bm.faces:
        f.smooth = True
    me = bpy.data.meshes.new(name + "_mesh")
    bm.to_mesh(me)
    bm.free()
    me.materials.append(mat)
    ob = bpy.data.objects.new(name, me)
    coll.objects.link(ob)
    ob.parent = parent
    return ob


def pool(coll, name, across, mat, parent, z=0.004):
    """A disc on the ground. The material makes its edge soft and ragged. The
    disc is bigger than the pool so the edge has room to break up."""
    bm = bmesh.new()
    bmesh.ops.create_circle(bm, cap_ends=True, radius=0.75, segments=64)
    me = bpy.data.meshes.new(name + "_mesh")
    bm.to_mesh(me)
    bm.free()
    me.materials.append(mat)
    ob = bpy.data.objects.new(name, me)
    coll.objects.link(ob)
    ob.scale = (across, across, 1.0)     # material radius 0.5..0.6 = the pool's edge
    ob.location = (0, 0, z)
    ob.visible_shadow = False
    return ob


def helmet(coll, mat, parent):
    """A plain cloth-covered helmet, half sunk and tilted."""
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=32, v_segments=16, radius=1.0)
    for v in list(bm.verts):
        if v.co.z < -0.25:
            bm.verts.remove(v)
    for v in bm.verts:
        v.co.x *= 0.125
        v.co.y *= 0.145
        v.co.z *= 0.115
        if v.co.z < 0.0:                    # a short brim, flared a little
            v.co.x *= 1.06
            v.co.y *= 1.06
    for f in bm.faces:
        f.smooth = True
    me = bpy.data.meshes.new("helmet_mesh")
    bm.to_mesh(me)
    bm.free()
    me.materials.append(mat)
    ob = bpy.data.objects.new("helmet", me)
    coll.objects.link(ob)
    ob.parent = parent
    sol = ob.modifiers.new("shell", "SOLIDIFY")
    sol.thickness = 0.008
    return ob


def build_wreck(coll, meshes):
    """Shut down and fallen apart inside one square. The cube lies whole
    among the plates with its seams dark."""
    rng = random.Random(909)
    root = new_empty(coll, "dead_" + NAME)
    core = put(coll, "dead_core", meshes["core_dark"],
               Matrix.Translation((0.50, -0.48, CORE / 2 + 0.001))
               @ Matrix.Rotation(math.radians(24), 4, "Z"), root)
    spots = [(-0.62, -0.45), (-0.15, -0.70), (0.20, 0.70), (0.70, 0.30), (0.62, 0.66),
             (-0.10, 0.45), (-0.60, 0.55), (-0.72, 0.05), (-0.30, -0.15), (0.40, 0.30),
             (-0.25, 0.20), (0.05, 0.10)]
    for i, (x, y) in enumerate(spots):
        flat = Matrix.Translation((x, y, PLATE_THICK + 0.002 + 0.0215 * (i % 4))) \
            @ Matrix.Rotation(rng.uniform(0, 2 * math.pi), 4, "Z") \
            @ Matrix.Rotation(math.radians(rng.uniform(-3.5, 3.5)), 4, "X") \
            @ Matrix.Translation((0, -PLATE_H / 3, 0))
        if i in (8, 9):                      # two lean against the cube
            lean = math.radians(52)
            ang = math.radians(175 if i == 8 else 95)
            flat = Matrix.Translation((0.50 + 0.34 * math.cos(ang), -0.48 + 0.34 * math.sin(ang), 0.012)) \
                @ Matrix.Rotation(ang + math.pi / 2, 4, "Z") @ Matrix.Rotation(lean, 4, "X")
        if i == 3:
            flat = flat @ Matrix.Rotation(math.pi, 4, "Y") @ Matrix.Translation((0, 0, -PLATE_THICK))
        put(coll, "dead_plate_%02d" % (i + 1), meshes["plate"], flat, root)
    hb = RING_BAR / 2
    r = RING_D / 2
    for i, (x, y, spin) in enumerate([(-0.35, 0.10, 250), (0.10, 0.30, 20), (-0.20, -0.30, 135)]):
        m = Matrix.Translation((x, y, 0.115 + hb + 0.047 * i)) @ Matrix.Rotation(math.radians(spin), 4, "Z") \
            @ Matrix.Rotation(math.radians(4 + 3 * i), 4, "X") @ Matrix.Translation((-r * 0.55, 0, 0))
        put(coll, "dead_ring_%d" % (i + 1), meshes["ring_dark"], m, root)
    return root


# ----------------------------------------------------------------------------
def main():
    sl.reset_scene()
    mats = make_materials()
    meshes = {"plate": plate_mesh(mats), "core": core_mesh(mats), "ring": ring_mesh(mats),
              "core_dark": core_mesh(mats, lit=False), "ring_dark": ring_mesh(mats, lit=False)}

    # form 1: travel
    c1 = new_collection("model")
    plates, core, rings = form_travel()
    r1 = assemble(c1, NAME, meshes, plates, core, rings, "")
    lift_to(c1, r1, HOVER, only="plate")

    # form 2: scout
    c2 = new_collection("scout")
    plates, core, rings = form_scout()
    r2 = assemble(c2, NAME + "_scout", meshes, plates, core, rings, "scout_")
    lift_to(c2, r2, SCOUT_HOVER, only="core")

    # form 3: spit
    c3 = new_collection("spit")
    plates, core, rings, depth = form_spit()
    r3 = assemble(c3, NAME + "_spit", meshes, plates, core, rings, "spit_")
    r3.location.y = -depth / 2
    lift_to(c3, r3, HOVER, only="plate")
    bpy.context.view_layer.update()
    cz = r3.location.z
    y0 = r3.location.y
    lip = PLATE_BASE * math.cos(math.pi / 6)       # mouth centre down to its lowest edge
    # the stream: from the core, down, then forward along the lowest plate to the lip
    for k, dx in enumerate((-0.16, 0.0, 0.17)):
        pts = [(dx * 0.4, y0 + depth - 0.10, cz - 0.24),
               (dx * 0.7, y0 + depth - 0.22, cz - lip - 0.02),
               (dx, y0 + depth * 0.45, cz - lip + 0.014),
               (dx, y0 + 0.012, cz - lip + 0.014)]
        w = [0.10, 0.13, 0.11, 0.07] if k == 1 else [0.05, 0.07, 0.06, 0.04]
        glow_strip(c3, "spit_stream_%d" % (k + 1), pts, w, mats["glow"], None)
        for j, dz in enumerate((0.07 + 0.05 * k, 0.30 + 0.11 * k, 0.62)):   # drips from the lip
            if k != 1 and j == 2:
                continue
            glow_drop(c3, "spit_drip_%d_%d" % (k + 1, j + 1), (dx, y0 - 0.005, cz - lip - dz),
                      0.019 - 0.004 * j, mats["glow"], None)
    p3 = pool(c3, "spit_pool", 0.55, mats["pool"], None)
    p3.location.y = r3.location.y - 0.02

    # form 4: melt
    c4 = new_collection("melt")
    plates, core, rings = form_melt()
    r4 = assemble(c4, NAME + "_melt", meshes, plates, core, rings, "melt_")
    lift_to(c4, r4, MELT_CORE_LOW, only="core")
    pool(c4, "melt_pool", MELT_ACROSS, mats["pool"], None)
    hm = helmet(c4, mats["helmet_melt"], None)
    hm.location = (0.22, -0.60, 0.045)
    hm.rotation_euler = (math.radians(24), math.radians(-14), math.radians(35))
    # a thread of fluid from the core down to the pool
    bpy.context.view_layer.update()
    glow_strip(c4, "melt_thread", [(0.0, 0.0, MELT_CORE_LOW), (0.004, 0.0, 0.3), (0.0, 0.003, 0.006)],
               [0.03, 0.016, 0.05], mats["glow"], None)

    # the wreck
    c5 = new_collection("dead")
    build_wreck(c5, meshes)

    body = [o for o in c1.objects if "ring" not in o.name and o.type == "MESH"]
    size_path = os.path.join(HERE, "size.json")
    sl.write_size_json(size_path, NAME, body)
    full = sl.measure([r1])
    print("TAKER travel body:", sl.measure(body))
    print("TAKER travel with rings:", full)
    for c in (c1, c2, c3, c4, c5):
        print("TAKER", c.name, sl.measure([o for o in c.objects if o.parent is None or True][:1] and list(c.objects)))
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(HERE, "model.blend"))


main()
