"""Builds the builder (on screen: LATHE) from nothing and saves model.blend.

  flatpak run org.blender.Blender -b --python "<full path>/build.py"

Five collections. Every one has the same parts: one sphere core, six blade
legs, one collar. Only their places differ.
  model   form 2, repair: blades spread wide, core lowered (root "builder")
  travel  form 1: blades closed round the core as a bud (root "builder_travel")
  cover   form 3: four blades planted, two reaching to a low wall
  taker   form 4: blades in a cage round a half-built taker
  dead    the wreck (root "dead_builder")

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

NAME = "builder"
B = sl.thing(NAME)
SPREAD = float(B["spread_m"])               # feet circle, repair form
LEG = float(B["leg_length_m"])              # along the blade's curve
CORE = float(B["core_sphere_m"])
BUD = float(B["closed_diameter_m"])
TK = sl.thing("taker")
TK_CORE = float(TK["core_cube_m"])
TK_CLOSED = float(TK["closed_size_m"])

# ---- sizes and facts from the job text (not in the sheet) -----------------
BLADE_WIDE = 0.35
BLADE_THICK = 0.03
BLADE_COUNT = 6
COLLAR = 0.7                 # across
STAND_BELOW = 0.4            # travel: three points reach this far below the bud
REPAIR_CORE = 0.6            # core height above the ground, form 2
COVER_CORE = 1.2             # form 3
COVER_AHEAD = 1.5            # wall this far in front
BLOCK = (0.5, 0.25, 0.25)
WALL_WIDE, WALL_HIGH = 2.0, 1.0
CAGE = 1.6                   # form 4, feet circle
TAKER_CORE_HEIGHT = 2.0      # the builder's core in form 4
POOL = 1.2
TAKER_PLATE_LONG = 0.75

# ---- choices this script makes inside those sizes --------------------------
# A blade is a strip of a cylinder: straight across its width, curved along
# its length on a radius of half the closed bud. So six of them lie on the
# bud's ball in the travel form.
BLADE_R = BUD / 2.0
BLADE_ARC = LEG / BLADE_R                    # radians
HALF = BLADE_ARC / 2.0
CHORD = 2.0 * BLADE_R * math.sin(HALF)       # top to point, straight
COLLAR_BAR = 0.018
GAP = 0.03                                   # blade top to collar

REG = "#0b0b0c"
GOLD = "#8a6a2a"
AMBER = "#ffa01e"
GLOW = "#c8e61e"


# ----------------------------------------------------------------------------
def make_materials():
    m = {}
    m["reg"] = sl.new_material("registrar_metal", REG, roughness=0.35, metallic=1.0)[0]
    m["core"] = sl.new_material("core_sphere", REG, roughness=0.12, metallic=1.0)[0]
    m["gold"] = sl.new_material("etched_gold", GOLD, roughness=0.55, metallic=1.0)[0]
    m["amber"] = sl.new_material("amber_seam", AMBER, roughness=0.4,
                                 emission_hex=AMBER, emission_strength=6.0)[0]
    m["beam"] = sl.new_material("amber_beam", AMBER, roughness=0.4,
                                emission_hex=AMBER, emission_strength=14.0)[0]
    m["dark"] = sl.new_material("seam_dark", "#050505", roughness=0.6)[0]
    # the wall blocks: the same black, but matt, so the courses read
    m["block"] = sl.new_material("registrar_block", REG, roughness=0.62, metallic=0.6)[0]
    m["pool"] = pool_material()
    return m


def pool_material():
    """The Glow on the ground, as in the taker's file: yellow-green, veined,
    breaking up to nothing at a soft ragged edge."""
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


# ----------------------------------------------------------------------------
# parts
# ----------------------------------------------------------------------------
def blade_width(s):
    """Leaf outline. s runs 0 at the blunt top to 1 at the point."""
    if s < 0.28:
        t = s / 0.28
        return 0.13 + (BLADE_WIDE - 0.13) * math.sin(t * math.pi / 2)
    t = (s - 0.28) / 0.72
    return BLADE_WIDE * (1.0 - t) ** 0.85


def blade_mesh(mats, lit=True):
    """One blade. Local frame: the centre of its curve is the origin. The
    blade lies at radius BLADE_R in the XZ plane, top at +Z side, point at
    -Z side, bulging toward +X. Its width runs along Y. The outer (etched)
    face is the +X side; the inner face looks at the origin."""
    n = 72
    ro, ri = BLADE_R + BLADE_THICK / 2, BLADE_R - BLADE_THICK / 2
    bm = bmesh.new()
    rows = []
    for i in range(n + 1):
        s = i / n
        a = HALF - BLADE_ARC * s
        w = max(blade_width(s), 0.0015) / 2.0
        c, sn = math.cos(a), math.sin(a)
        rows.append([bm.verts.new((ro * c, -w, ro * sn)), bm.verts.new((ro * c, w, ro * sn)),
                     bm.verts.new((ri * c, w, ri * sn)), bm.verts.new((ri * c, -w, ri * sn))])
    for i in range(n):
        for k in range(4):
            j = (k + 1) % 4
            bm.faces.new([rows[i][k], rows[i][j], rows[i + 1][j], rows[i + 1][k]]).material_index = 0
    bm.faces.new(list(reversed(rows[0]))).material_index = 0
    bm.faces.new(rows[n]).material_index = 0

    lift = 0.0009

    def outer(s, y):
        a = HALF - BLADE_ARC * s
        r = ro + lift
        return Vector((r * math.cos(a), y, r * math.sin(a)))

    def strip(pairs, mat=1):
        for p, q in zip(pairs[:-1], pairs[1:]):
            bm.faces.new([bm.verts.new(p[0]), bm.verts.new(p[1]),
                          bm.verts.new(q[1]), bm.verts.new(q[0])]).material_index = mat

    # etched marks on the outer face: a centre line, and circles along it
    strip([(outer(s, -0.0015), outer(s, 0.0015)) for s in [0.04 + 0.86 * k / 60 for k in range(61)]])
    for s0, rad in ((0.10, 0.045), (0.28, 0.11), (0.28, 0.06), (0.50, 0.07), (0.68, 0.04)):
        ring = []
        for k in range(49):
            t = 2 * math.pi * k / 48
            ds = math.cos(t) / LEG
            dy = math.sin(t)
            ring.append((outer(s0 + ds * (rad - 0.0015), dy * (rad - 0.0015)),
                         outer(s0 + ds * (rad + 0.0015), dy * (rad + 0.0015))))
        strip(ring)
    for k in range(9):                               # tick marks across, near the top
        s = 0.16 + 0.012 * k
        half = 0.03 if k % 4 == 0 else 0.018
        strip([(outer(s - 0.0006, -half), outer(s + 0.0006, -half)),
               (outer(s - 0.0006, half), outer(s + 0.0006, half))])
    # the seam: one thin line of light along one edge of the inner face
    seam = []
    for k in range(61):
        s = 0.05 + 0.80 * k / 60
        a = HALF - BLADE_ARC * s
        y = blade_width(s) / 2.0 - 0.012
        r = ri - lift
        seam.append((Vector((r * math.cos(a), y - 0.003, r * math.sin(a))),
                     Vector((r * math.cos(a), y + 0.003, r * math.sin(a)))))
    strip(seam, mat=2)
    bm.normal_update()
    me = bpy.data.meshes.new("blade_mesh" if lit else "blade_mesh_dark")
    bm.to_mesh(me)
    bm.free()
    me.materials.append(mats["reg"])
    me.materials.append(mats["gold"])
    me.materials.append(mats["amber"] if lit else mats["dark"])
    return me


def core_mesh(mats, lit=True):
    """The sphere: black, exact, perfectly smooth, with three hairline seams
    round it like lines of latitude."""
    r = CORE / 2.0
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=64, v_segments=32, radius=r)
    for f in bm.faces:
        f.smooth = True
        f.material_index = 0
    for lat in (-28.0, 0.0, 28.0):
        la = math.radians(lat)
        rr, z = r * math.cos(la) + 0.0006, r * math.sin(la)
        hw = 0.0022
        prev = None
        for k in range(97):
            t = 2 * math.pi * k / 96
            c, s = math.cos(t), math.sin(t)
            cur = (bm.verts.new((rr * c, rr * s, z - hw)), bm.verts.new((rr * c, rr * s, z + hw)))
            if prev:
                bm.faces.new([prev[0], cur[0], cur[1], prev[1]]).material_index = 1
            prev = cur
    bm.normal_update()
    me = bpy.data.meshes.new("core_mesh" if lit else "core_mesh_dark")
    bm.to_mesh(me)
    bm.free()
    me.materials.append(mats["core"])
    me.materials.append(mats["amber"] if lit else mats["dark"])
    return me


def collar_mesh(mats):
    bm = bmesh.new()
    R, hb, n = COLLAR / 2.0, COLLAR_BAR / 2.0, 96
    rows = []
    for i in range(n):
        t = 2 * math.pi * i / n
        d = Vector((math.cos(t), math.sin(t), 0))
        rows.append([bm.verts.new(d * (R - hb) + Vector((0, 0, -hb))), bm.verts.new(d * (R + hb) + Vector((0, 0, -hb))),
                     bm.verts.new(d * (R + hb) + Vector((0, 0, hb))), bm.verts.new(d * (R - hb) + Vector((0, 0, hb)))])
    for i in range(n):
        a, b = rows[i], rows[(i + 1) % n]
        for k in range(4):
            j = (k + 1) % 4
            bm.faces.new([a[k], a[j], b[j], b[k]])
    bm.normal_update()
    me = bpy.data.meshes.new("collar_mesh")
    bm.to_mesh(me)
    bm.free()
    me.materials.append(mats["reg"])
    return me


def box_mesh(name, size, mat):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0, matrix=Matrix.Diagonal((size[0], size[1], size[2], 1.0)))
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    me.materials.append(mat)
    return me


def taker_plate_mesh(mats, piece=None):
    """A plain taker plate: short edge on X, tip at +Y, 2 cm thick. With
    piece 0 or 1 it is one half of a plate cracked in two."""
    base = TK_CLOSED / 2.0
    h = math.sqrt(TAKER_PLATE_LONG ** 2 - (base / 2) ** 2)
    a, b, c = Vector((-base / 2, 0, 0)), Vector((base / 2, 0, 0)), Vector((0, h, 0))
    if piece is None:
        pts = [a, b, c]
    else:
        p, q = a.lerp(c, 0.55), b.lerp(a, 0.42)      # the crack, corner to corner of the break
        k = Vector((0.004, 0.003, 0))
        pts = [a, q - k, p - k] if piece == 0 else [q + k, b, c, p + k]
    bm = bmesh.new()
    top = [bm.verts.new(v) for v in pts]
    bot = [bm.verts.new(v + Vector((0, 0, -0.02))) for v in pts]
    bm.faces.new(top)
    bm.faces.new(list(reversed(bot)))
    for i in range(len(pts)):
        j = (i + 1) % len(pts)
        bm.faces.new([top[j], top[i], bot[i], bot[j]])
    bm.normal_update()
    me = bpy.data.meshes.new("taker_plate_mesh" if piece is None else "broken_plate_%d" % piece)
    bm.to_mesh(me)
    bm.free()
    me.materials.append(mats["reg"])
    return me, base, h


# ----------------------------------------------------------------------------
# placing
# ----------------------------------------------------------------------------
def blade_matrix(top, point, bulge):
    """Put a blade with its blunt top at `top` and its point at `point`,
    bulging toward `bulge` (a direction)."""
    top, point = Vector(top), Vector(point)
    z = (top - point).normalized()
    x = Vector(bulge)
    x = (x - z * x.dot(z)).normalized()
    y = z.cross(x)
    mid = (top + point) / 2.0
    centre = mid - x * (BLADE_R * math.cos(HALF))
    m = Matrix((x, y, z)).transposed().to_4x4()
    m.translation = centre
    return m


def reach(top, horizontal_dir, z_point):
    """Where a blade's point lands if its top is at `top`, it heads along
    `horizontal_dir`, and the point must be at height `z_point`."""
    top = Vector(top)
    dz = top.z - z_point
    run = math.sqrt(max(CHORD ** 2 - dz ** 2, 0.0))
    d = Vector((horizontal_dir[0], horizontal_dir[1], 0)).normalized()
    return top + d * run - Vector((0, 0, dz))


def new_collection(name):
    c = bpy.data.collections.new(name)
    bpy.context.scene.collection.children.link(c)
    return c


def put(coll, name, mesh, matrix, parent=None):
    ob = bpy.data.objects.new(name, mesh)
    coll.objects.link(ob)
    if parent:
        ob.parent = parent
    ob.matrix_world = matrix
    return ob


def new_root(coll, name):
    e = bpy.data.objects.new(name, None)
    e.empty_display_size = 0.15
    coll.objects.link(e)
    return e


def assemble(coll, root_name, meshes, blades, core_at, collar_at, prefix, dark=False):
    assert len(blades) == BLADE_COUNT
    root = new_root(coll, root_name)
    put(coll, prefix + "core", meshes["core_dark" if dark else "core"], core_at, root)
    put(coll, prefix + "collar", meshes["collar"], collar_at, root)
    for i, m in enumerate(blades):
        put(coll, "%sblade_%d" % (prefix, i + 1), meshes["blade_dark" if dark else "blade"], m, root)
    return root


def beam(coll, name, a, b, mat, parent=None):
    a, b = Vector(a), Vector(b)
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=10, radius1=0.004, radius2=0.004, depth=(a - b).length)
    me = bpy.data.meshes.new(name + "_mesh")
    bm.to_mesh(me)
    bm.free()
    me.materials.append(mat)
    ob = bpy.data.objects.new(name, me)
    coll.objects.link(ob)
    ob.matrix_world = Matrix.Translation((a + b) / 2) @ (a - b).to_track_quat("Z", "Y").to_matrix().to_4x4()
    ob.visible_shadow = False
    if parent:
        ob.parent = parent
        ob.matrix_parent_inverse = parent.matrix_world.inverted()
    return ob


def pool(coll, name, across, at, mat):
    bm = bmesh.new()
    bmesh.ops.create_circle(bm, cap_ends=True, radius=0.75, segments=64)
    me = bpy.data.meshes.new(name + "_mesh")
    bm.to_mesh(me)
    bm.free()
    me.materials.append(mat)
    ob = bpy.data.objects.new(name, me)
    coll.objects.link(ob)
    ob.scale = (across, across, 1.0)
    ob.location = (at[0], at[1], 0.004)
    ob.visible_shadow = False
    return ob


def ring_points(radius, z, start_deg=0.0, count=6):
    return [Vector((radius * math.cos(math.radians(start_deg + 60 * i)),
                    radius * math.sin(math.radians(start_deg + 60 * i)), z)) for i in range(count)]


# ----------------------------------------------------------------------------
# the forms
# ----------------------------------------------------------------------------
TOP_R = COLLAR / 2.0 + GAP + 0.07            # blade tops stand on this circle round the collar


def planted(collar_z, feet_r, start_deg=0.0, lean=0.0):
    """Six blades with tops round the collar and points on the ground."""
    out = []
    for i in range(6):
        t = math.radians(start_deg + 60 * i)
        d = Vector((math.cos(t), math.sin(t), 0))
        tan = Vector((-math.sin(t), math.cos(t), 0))
        top = d * TOP_R + Vector((0, 0, collar_z))
        point = d * feet_r
        bulge = d * math.cos(lean) + Vector((0, 0, 1)) * 0.9 * math.cos(lean) + tan * math.sin(lean) * 1.6
        out.append(blade_matrix(top, point, bulge))
    return out


def collar_height(feet_r):
    """Height of the blade tops when the points stand on a circle of feet_r."""
    return math.sqrt(CHORD ** 2 - (feet_r - TOP_R) ** 2)


def form_repair():
    feet = SPREAD / 2.0 - 0.01
    cz = collar_height(feet)
    blades = planted(cz, feet, start_deg=30.0)
    return blades, Matrix.Translation((0, 0, REPAIR_CORE)), Matrix.Translation((0, 0, cz)), cz


def form_travel():
    """A bud: the six blades lie on a ball 1.8 m across. Three hang point
    down and stand on their points; three clasp point up over the top."""
    centre_z = STAND_BELOW + BLADE_R
    c = Vector((0, 0, centre_z))
    blades = []
    for i in range(6):
        t = math.radians(60 * i)
        d = Vector((math.cos(t), math.sin(t), 0))
        if i % 2 == 0:                          # standing: point down, slid down by STAND_BELOW
            lat_top = math.radians(90.0 - 21.0)
            top = c + d * (BLADE_R * math.cos(lat_top)) + Vector((0, 0, BLADE_R * math.sin(lat_top) - STAND_BELOW))
            a = lat_top - BLADE_ARC
            point = c + d * (BLADE_R * math.cos(a)) + Vector((0, 0, BLADE_R * math.sin(a) - STAND_BELOW))
        else:                                   # clasping: point up over the top
            lat_pt = math.radians(90.0 - 3.5)
            point = c + d * (BLADE_R * math.cos(lat_pt)) + Vector((0, 0, BLADE_R * math.sin(lat_pt)))
            a = lat_pt - BLADE_ARC
            top = c + d * (BLADE_R * math.cos(a)) + Vector((0, 0, BLADE_R * math.sin(a)))
        blades.append(blade_matrix(top, point, d))
    return blades, Matrix.Translation(c), Matrix.Translation(c)


def form_cover():
    """Four blades planted, two reaching forward to the ends of the wall."""
    cz = COVER_CORE
    feet = TOP_R + math.sqrt(CHORD ** 2 - cz ** 2)
    blades = []
    wall_y = -COVER_AHEAD
    for deg in (35.0, 145.0, 215.0, 325.0):      # planted, clear of the front
        t = math.radians(deg + 90.0)
        d = Vector((math.cos(t), math.sin(t), 0))
        top = d * TOP_R + Vector((0, 0, cz))
        blades.append(blade_matrix(top, d * feet, d + Vector((0, 0, 0.9))))
    for sx in (-1, 1):                           # the two that work
        top = Vector((sx * 0.20, -TOP_R * 0.92, cz))
        target = Vector((sx * (WALL_WIDE / 2 + 0.36), wall_y, 0.62))
        aim = (target - top)
        point = top + aim.normalized() * CHORD
        blades.append(blade_matrix(top, point, Vector((sx * 0.5, -0.2, 1.0))))
    return blades, Matrix.Translation((0, 0, cz)), Matrix.Translation((0, 0, cz)), cz, feet


def form_taker():
    """A cage: points on a circle 1.6 m across, blades leaning round it."""
    feet = CAGE / 2.0
    cz = collar_height(feet)
    blades = planted(cz, feet, start_deg=0.0, lean=math.radians(68.0))
    return blades, Matrix.Translation((0, 0, TAKER_CORE_HEIGHT)), Matrix.Translation((0, 0, cz)), cz


def wall(coll, mats, y, parent=None):
    """Exact black blocks stacked into a low wall, top row half finished."""
    me = box_mesh("block_mesh", (BLOCK[0] - 0.014, BLOCK[1] - 0.004, BLOCK[2] - 0.014), mats["block"])
    cols = int(round(WALL_WIDE / BLOCK[0]))
    rows = int(round(WALL_HIGH / BLOCK[2]))
    last = None
    for r in range(rows):
        for c in range(cols):
            if r == rows - 1 and c >= cols // 2:
                continue
            x = -WALL_WIDE / 2 + BLOCK[0] * (c + 0.5)
            last = put(coll, "block_%d_%d" % (r, c), me,
                       Matrix.Translation((x, y, BLOCK[2] * (r + 0.5))))
    # one more block on its way down to the row
    x = -WALL_WIDE / 2 + BLOCK[0] * (cols // 2 + 0.5)
    put(coll, "block_coming", me, Matrix.Translation((x, y, BLOCK[2] * (rows - 0.5) + 0.16)))
    return last


def half_taker(coll, mats, at):
    """A taker half built: its cube, seven plates hanging in place round it,
    five more stacked on the ground."""
    me, base, h = taker_plate_mesh(mats)
    cube = put(coll, "new_taker_cube", box_mesh("new_cube_mesh", (TK_CORE,) * 3, mats["reg"]),
               Matrix.Translation(at))
    r = TK_CLOSED / 2.0 * 1.12                   # held a little open
    hh = math.sqrt(h ** 2 - (TK_CLOSED / 2.0 * math.cos(math.pi / 6)) ** 2) * 1.12
    eq = [Vector((r * math.cos(math.radians(60 * i + 30)), r * math.sin(math.radians(60 * i + 30)), 0))
          for i in range(6)]
    k = 0
    for sgn in (-1, 1):
        for i in range(6):
            if sgn == 1 and i in (0, 1, 2, 4, 5):     # upper ring mostly not yet hung
                continue
            a, b = eq[i], eq[(i + 1) % 6]
            tip = Vector((0, 0, sgn * hh))
            mid = (a + b) / 2
            x = (b - a).normalized()
            y = (tip - mid)
            y = (y - x * y.dot(x)).normalized()
            z = x.cross(y)
            if z.dot(mid) < 0:
                x = -x
                z = x.cross(y)
            m = Matrix((x, y, z)).transposed().to_4x4()
            m.translation = Vector(at) + mid
            put(coll, "new_taker_plate_%d" % (k + 1), me, m)
            k += 1
    assert k == 7
    for j in range(5):                                # the other five, stacked
        put(coll, "spare_plate_%d" % (j + 1), me,
            Matrix.Translation((1.15, -0.55, 0.021 + 0.0215 * j))
            @ Matrix.Rotation(math.radians(8 + 1.5 * j), 4, "Z") @ Matrix.Translation((0, -h / 3, 0)))
    return cube


def build_wreck(coll, meshes):
    """Shut down. The blades have fallen outward and lie on their edges like
    the petals of a dead flower. The collar has dropped. The sphere rests in
    the middle, whole, its seams dark."""
    rng = random.Random(1010)
    root = new_root(coll, "dead_" + NAME)
    put(coll, "dead_core", meshes["core_dark"],
        Matrix.Translation((0.06, -0.04, CORE / 2.0)) @ Matrix.Rotation(math.radians(17), 4, "X"), root)
    put(coll, "dead_collar", meshes["collar"],
        Matrix.Translation((-0.22, 0.18, COLLAR_BAR / 2 + 0.001)) @ Matrix.Rotation(math.radians(2.0), 4, "X"), root)
    for i in range(6):
        t = math.radians(60 * i + rng.uniform(-9, 9))
        d = Vector((math.cos(t), math.sin(t), 0))
        tan = Vector((-math.sin(t), math.cos(t), 0))
        inner = 0.34 + rng.uniform(0.0, 0.14)
        tilt = math.radians(rng.uniform(4, 13))
        top = d * inner + Vector((0, 0, 0.19))
        swing = d * math.cos(math.radians(38)) + tan * math.sin(math.radians(38))
        point = top + swing * CHORD
        point.z = 0.19
        m = blade_matrix(top, point, tan * -1.0)
        # lean it over on its lower edge
        m = Matrix.Translation(top) @ Matrix.Rotation(tilt, 4, (point - top).normalized()) @ Matrix.Translation(-top) @ m
        put(coll, "dead_blade_%d" % (i + 1), meshes["blade_dark"], m, root)
    return root


def settle(coll):
    """Drop everything in the collection so its lowest point rests on the ground."""
    bpy.context.view_layer.update()
    for o in [o for o in coll.objects if o.type == "MESH" and "blade" in o.name]:
        z = min((o.matrix_world @ v.co).z for v in o.data.vertices)
        m = o.matrix_world.copy()
        m.translation.z -= z - 0.001
        o.matrix_world = m


# ----------------------------------------------------------------------------
def main():
    sl.reset_scene()
    mats = make_materials()
    meshes = {"blade": blade_mesh(mats), "blade_dark": blade_mesh(mats, lit=False),
              "core": core_mesh(mats), "core_dark": core_mesh(mats, lit=False),
              "collar": collar_mesh(mats)}

    # form 2: repair (the main model)
    c2 = new_collection("model")
    blades, core, collar, cz = form_repair()
    r2 = assemble(c2, NAME, meshes, blades, core, collar, "")
    for piece in (0, 1):
        me, base, h = taker_plate_mesh(mats, piece)
        put(c2, "broken_plate_%d" % (piece + 1), me,
            Matrix.Translation((0.02 * (piece * 2 - 1), -h / 2.4, 0.021))
            @ Matrix.Rotation(math.radians(-14 + 3 * piece), 4, "Z"))
    beam(c2, "beam", (0, 0, REPAIR_CORE - CORE / 2), (0, 0, 0.022), mats["beam"])

    # form 1: travel
    c1 = new_collection("travel")
    blades, core, collar = form_travel()
    assemble(c1, NAME + "_travel", meshes, blades, core, collar, "travel_")

    # form 3: make cover
    c3 = new_collection("cover")
    blades, core, collar, cz3, feet3 = form_cover()
    assemble(c3, NAME + "_cover", meshes, blades, core, collar, "cover_")
    wall(c3, mats, -COVER_AHEAD)
    cols = int(round(WALL_WIDE / BLOCK[0]))
    rows = int(round(WALL_HIGH / BLOCK[2]))
    bx = -WALL_WIDE / 2 + BLOCK[0] * (cols // 2 + 0.5)
    beam(c3, "cover_beam", (0, 0, COVER_CORE - CORE / 2),
         (bx, -COVER_AHEAD, BLOCK[2] * rows + 0.16 + BLOCK[2] / 2), mats["beam"])

    # form 4: build a taker
    c4 = new_collection("taker")
    blades, core, collar, cz4 = form_taker()
    assemble(c4, NAME + "_taker", meshes, blades, core, collar, "taker_")
    cube_at = (0.0, 0.0, 0.95)
    half_taker(c4, mats, cube_at)
    beam(c4, "taker_beam", (0, 0, TAKER_CORE_HEIGHT - CORE / 2), (0, 0, cube_at[2] + TK_CORE / 2), mats["beam"])
    pool(c4, "taker_pool", POOL, (-1.55, -0.75), mats["pool"])

    # the wreck
    c5 = new_collection("dead")
    build_wreck(c5, meshes)
    settle(c5)

    for c in (c2, c1, c3, c4):
        bpy.context.view_layer.update()
        low = min((o.matrix_world @ v.co).z for o in c.objects if o.type == "MESH" and "blade" in o.name
                  for v in o.data.vertices)
        print("BUILDER", c.name, "lowest blade point", round(low, 3))
    body = [o for o in c2.objects if o.type == "MESH" and o.parent is not None]
    sl.write_size_json(os.path.join(HERE, "size.json"), NAME, body)
    for c in (c2, c1, c3, c4, c5):
        print("BUILDER", c.name, sl.measure(list(c.objects)))
    print("BUILDER chord", round(CHORD, 3), "arc deg", round(math.degrees(BLADE_ARC), 1), "repair collar z", round(cz, 3),
          "cover feet r", round(feet3, 3), "cage collar z", round(cz4, 3))
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(HERE, "model.blend"))


main()
