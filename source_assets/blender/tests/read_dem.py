#!/usr/bin/env python3
"""Reads and checks `.dem` files the way `DemModel::from_bytes` + `validate` in src/model.rs do.

    python3 -P read_dem.py [--scale] file.dem [more.dem ...]

Same order of checks, same limits, same error names. Prints a summary per file. For a skinned file
with clips it also poses the model at frame 0 and at a middle frame, as `evaluate_clip_palette` and
`emit_to_geo` would, and calls the file EXPLODED if the posed model is far bigger than at rest.
`--scale` also runs the checks of `validate_against_scale_sheet` (5%). Exit code 1 if any file fails.
Needs only the Python standard library.
"""

from __future__ import annotations

import argparse
import json
import math
import struct
import sys
from dataclasses import dataclass, field
from pathlib import Path
from typing import List, Optional, Sequence, Tuple

MAX_VERTS = 60_000
MAX_INDICES = 400_000
MAX_BONES = 48
MAX_CLIPS = 64
MAX_FRAMES = 2_400
ANIM_HZ = 24.0
FLAG_SKINNED = 1
EXPLODED_RATIO = 1.6  # posed size over rest size

VERT = struct.Struct("<3f4b2H2BH4B2H")
TAIL = struct.Struct("<4B4B")
MAT = struct.Struct("<12f")

Mat = Tuple[float, ...]


class DemError(Exception):
    pass


@dataclass
class Clip:
    name: str
    frame_count: int
    mats: List[Mat]


@dataclass
class Model:
    size: int
    scale_id: str = ""
    footprint: Tuple[int, int] = (0, 0)
    lo: Tuple[float, ...] = ()
    hi: Tuple[float, ...] = ()
    lod0: Tuple[int, int] = (0, 0)
    lod1: Tuple[int, int] = (0, 0)
    skinned: bool = False
    verts: List[tuple] = field(default_factory=list)  # VERT fields, in file order
    joints: List[Tuple[int, ...]] = field(default_factory=list)
    weights: List[Tuple[int, ...]] = field(default_factory=list)
    indices: Sequence[int] = ()
    parents: List[int] = field(default_factory=list)
    rests: List[Mat] = field(default_factory=list)
    clips: List[Clip] = field(default_factory=list)


class Reader:
    def __init__(self, data: bytes) -> None:
        self.data, self.pos = data, 0

    def take(self, n: int) -> bytes:
        if self.pos + n > len(self.data):
            raise DemError("UnexpectedEof")
        self.pos += n
        return self.data[self.pos - n:self.pos]

    def get(self, fmt: str) -> tuple:
        return struct.unpack("<" + fmt, self.take(struct.calcsize("<" + fmt)))

    def mat(self) -> Mat:
        m = MAT.unpack(self.take(48))
        if not all(map(math.isfinite, m)):
            raise DemError("NonFiniteFloat (matrix)")
        return m


def fixed_ascii(raw: bytes) -> str:
    text, _, rest = raw.partition(b"\0")
    if any(rest) or not all(0x20 <= b <= 0x7E for b in text):
        raise DemError(f"InvalidAsciiText {raw!r}")
    return text.decode("ascii")


def parse(data: bytes) -> Model:
    r = Reader(data)
    m = Model(size=len(data))
    magic = r.take(4)
    if magic != b"DEM1":
        raise DemError(f"BadMagic {magic!r}")
    (version,) = r.get("I")
    if version != 1:
        raise DemError(f"UnsupportedVersion {version}")
    (flags,) = r.get("H")
    if flags & ~FLAG_SKINNED:
        raise DemError(f"InvalidFlags {flags}")
    m.skinned = bool(flags & FLAG_SKINNED)
    m.footprint = r.get("2B")
    if not all(1 <= f <= 8 for f in m.footprint):
        raise DemError(f"InvalidFootprint {m.footprint}")
    m.scale_id = fixed_ascii(r.take(32))
    m.lo, m.hi = r.get("3f"), r.get("3f")
    if not all(math.isfinite(a) and math.isfinite(b) and a <= b for a, b in zip(m.lo, m.hi)):
        raise DemError("InvalidAabb")
    m.lod0, m.lod1 = r.get("2I"), r.get("2I")
    vcount, icount, nb, nclips, _reserved = r.get("2I2BH")
    if vcount > MAX_VERTS:
        raise DemError(f"TooManyVertices {vcount}")
    if icount > MAX_INDICES:
        raise DemError(f"TooManyIndices {icount}")
    if icount % 3:
        raise DemError(f"IndicesNotTriangles {icount}")
    if nb > MAX_BONES:
        raise DemError(f"TooManyBones {nb}")
    if nclips > MAX_CLIPS:
        raise DemError(f"TooManyClips {nclips}")
    if m.skinned and nb == 0 and vcount:
        raise DemError("SkinnedWithoutBones")

    for _ in range(vcount):
        v = VERT.unpack(r.take(32))
        if not all(map(math.isfinite, v[:3])):
            raise DemError("NonFiniteFloat (vertex)")
        m.verts.append(v)
        if m.skinned:
            tail = TAIL.unpack(r.take(8))
            m.joints.append(tail[:4])
            m.weights.append(tail[4:])
    m.indices = r.get(f"{icount}H")
    for _ in range(nb):
        m.parents.append(r.get("b")[0])
        m.rests.append(r.mat())
    for _ in range(nclips):
        name = fixed_ascii(r.take(24))
        frames, _pad = r.get("2H")
        if not 1 <= frames <= MAX_FRAMES:
            raise DemError(f"InvalidClipFrameCount {frames}")
        m.clips.append(Clip(name, frames, [r.mat() for _ in range(frames * nb)]))
    if r.pos != len(data):
        raise DemError(f"TrailingBytes {len(data) - r.pos}")

    # validate()
    for i in m.indices:
        if i >= vcount:
            raise DemError(f"IndexOutOfRange {i} of {vcount}")
    for first, count in (m.lod0, m.lod1):
        if count % 3 or first + count > icount:
            raise DemError(f"InvalidLodRange {first}+{count} of {icount}")
    for i, p in enumerate(m.parents):
        if p < -1 or p >= i:
            raise DemError(f"InvalidBoneParent bone {i} parent {p}")
    for vi, (js, ws) in enumerate(zip(m.joints, m.weights)):
        for j, w in zip(js, ws):
            if w and j >= nb:
                raise DemError(f"JointOutOfRange vertex {vi} joint {j} of {nb}")
    return m


def clip_palette(m: Model, clip_index: int, time_sec: float, looping: bool) -> List[Mat]:
    """`evaluate_clip_palette`: blend of two frames, no parent chain; `rests` if there is no such clip."""
    nb = len(m.parents)
    if not 0 <= clip_index < len(m.clips) or not math.isfinite(time_sec):
        return list(m.rests)
    clip = m.clips[clip_index]
    n = clip.frame_count
    t = max(time_sec, 0.0) * ANIM_HZ
    if looping:
        t %= n
        f0 = int(t) % n
        f1 = (f0 + 1) % n
    else:
        t = min(t, n - 1)
        f0 = int(t)
        f1 = min(f0 + 1, n - 1)
    a = t - int(t)
    return [
        tuple(x + (y - x) * a for x, y in zip(clip.mats[f0 * nb + b], clip.mats[f1 * nb + b]))
        for b in range(nb)
    ]


def skin(m: Model, palette: Sequence[Mat]) -> List[Tuple[float, float, float]]:
    """`emit_to_geo`'s position maths, before the model is placed on the map."""
    out = []
    for v, js, ws in zip(m.verts, m.joints, m.weights):
        x, y, z = v[:3]
        total = sum(ws)
        if not total:
            out.append((x, y, z))
            continue
        px = py = pz = 0.0
        for j, w in zip(js, ws):
            if w:
                a = palette[j]
                px += w * (a[0] * x + a[1] * y + a[2] * z + a[3])
                py += w * (a[4] * x + a[5] * y + a[6] * z + a[7])
                pz += w * (a[8] * x + a[9] * y + a[10] * z + a[11])
        out.append((px / total, py / total, pz / total))
    return out


def bounds(points: Sequence[Sequence[float]]) -> Tuple[Tuple[float, ...], Tuple[float, ...]]:
    axes = list(zip(*points))
    return tuple(min(a) for a in axes), tuple(max(a) for a in axes)


def extent(lo: Sequence[float], hi: Sequence[float]) -> float:
    return max(b - a for a, b in zip(lo, hi))


def fmt(v: Sequence[float]) -> str:
    return "(" + ", ".join(f"{x:.3f}" for x in v) + ")"


def scale_problems(m: Model, tolerance: float = 0.05) -> List[str]:
    """`validate_against_scale_sheet`, but lists every problem instead of stopping at the first."""
    sheet_path = Path(__file__).resolve().parents[2] / "scale" / "scale_sheet.json"
    sheet = json.loads(sheet_path.read_text())
    entry = next((sheet[g][m.scale_id] for g in ("things", "creatures", "props", "humans")
                  if m.scale_id in sheet.get(g, {})), None)
    if entry is None:
        return [f"scale id {m.scale_id!r} is not in scale_sheet.json"]
    out = []
    fp = tuple(entry.get("footprint", m.footprint))
    if m.footprint not in (fp, fp[::-1], tuple(entry.get("footprint_head_out", fp))):
        out.append(f"footprint {m.footprint}, sheet says {fp}")
    size = [b - a for a, b in zip(m.lo, m.hi)]

    def check(label: str, actual: float, wanted: List[float]) -> None:
        if wanted and not any(abs(actual - w) <= w * tolerance + 0.02 for w in wanted):
            out.append(f"{label} {actual:.3f} m, sheet says {' or '.join(map(str, wanted))}")

    def first(*keys: str) -> List[float]:
        return next(([float(entry[k])] for k in keys if k in entry), [])

    check("height", size[1], first("height_m", "diameter_m", "closed_size_m", "closed_diameter_m") or entry.get("sizes_m", []))
    check("width", size[0], first("width_m", "span_m"))
    check("depth", size[2], first("depth_m"))
    return out


def report(path: Path, scale: bool) -> bool:
    try:
        m = parse(path.read_bytes())
    except (DemError, OSError) as e:
        print(f"{path}: REJECTED: {e}")
        return False
    ok = True
    print(f"{path}: {m.size} bytes")
    print(f"  {len(m.verts)} vertices, {len(m.indices) // 3} triangles in the file, {'skinned' if m.skinned else 'static'}")
    print(f"  LOD0 {m.lod0[1] // 3} triangles, LOD1 {m.lod1[1] // 3} triangles{' (the same ones)' if m.lod0 == m.lod1 else ''}")
    print(f"  scale id {m.scale_id!r}, footprint {m.footprint[0]} by {m.footprint[1]}")
    print(f"  AABB {fmt(m.lo)} to {fmt(m.hi)}")
    mats: dict = {}
    for v in m.verts:
        mats[v[10]] = mats.get(v[10], 0) + 1
    print(f"  vertices per material number {dict(sorted(mats.items()))}")
    if m.verts:
        lo, hi = bounds([v[:3] for v in m.verts])
        if any(abs(a - b) > 1e-4 for a, b in zip(lo + hi, m.lo + m.hi)):
            print(f"  PROBLEM: vertices span {fmt(lo)} to {fmt(hi)}, not the AABB in the header")
            ok = False
    # winding: with outward normals, a triangle's own normal agrees with its corners' normals
    against = 0
    for t in range(0, len(m.indices), 3):
        a, b, c = (m.verts[i] for i in m.indices[t:t + 3])
        u, w = [b[k] - a[k] for k in range(3)], [c[k] - a[k] for k in range(3)]
        face = (u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0])
        against += sum(face[k] * (a[3 + k] + b[3 + k] + c[3 + k]) for k in range(3)) < 0.0
    print(f"  {against} triangles wound against their normals")
    if m.parents:
        print(f"  {len(m.parents)} bones, parents {m.parents}")
        unweighted = sum(1 for ws in m.weights if not sum(ws))
        if unweighted:
            print(f"  PROBLEM: {unweighted} vertices have no weight and will not follow the skeleton")
            ok = False
    for ci, c in enumerate(m.clips):
        print(f"  clip {c.name!r}: {c.frame_count} frames, {c.frame_count / ANIM_HZ:.3f} s")
        if not m.skinned:
            continue
        for f in dict.fromkeys((0, c.frame_count // 2)):
            lo, hi = bounds(skin(m, clip_palette(m, ci, f / ANIM_HZ, True)))
            bad = extent(lo, hi) > EXPLODED_RATIO * extent(m.lo, m.hi)
            ok = ok and not bad
            print(f"    frame {f}: posed {fmt(lo)} to {fmt(hi)}{'  EXPLODED' if bad else ''}")
    if m.skinned:
        lo, hi = bounds(skin(m, m.rests))
        same = all(abs(a - b) < 1e-3 for a, b in zip(lo + hi, m.lo + m.hi))
        print(f"  with no clip playing: {'stands in its rest pose' if same else f'PROBLEM: {fmt(lo)} to {fmt(hi)}'}")
        ok = ok and same
    if scale:
        problems = scale_problems(m)
        print(f"  scale sheet: {'; '.join(problems) if problems else 'fits'}")
    print(f"  verdict: {'ACCEPTED' if ok else 'ACCEPTED BY THE LOADER, BUT SEE PROBLEMS ABOVE'}")
    return ok


def main(argv: Optional[Sequence[str]] = None) -> int:
    parser = argparse.ArgumentParser(description="Check .dem files as src/model.rs would")
    parser.add_argument("files", type=Path, nargs="+")
    parser.add_argument("--scale", action="store_true", help="also compare with scale_sheet.json (report only)")
    args = parser.parse_args(argv)
    return 0 if all([report(p, args.scale) for p in args.files]) else 1


if __name__ == "__main__":
    sys.exit(main())
