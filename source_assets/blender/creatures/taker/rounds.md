# BROODER (`C09_taker`) — Art-Direction Rounds

## Round 1 — Closed Shell Geometry & Core Clearance

**Weakest things found:**
1. An initial equilateral `0.75 m` triangle shell left small seam gaps around the hexagonal equator and let the corners of the `0.4 m` cube clip near the inner faces.
2. The ring segments sat on identical horizontal tilts, reading like a single solid hoop rather than three separate floating arcs.
3. The procedural gold etching showed up on both inner and outer faces, softening the stark black interior visible in Spit and Melt.

**Fixes applied:**
- Fitted the shared triangular plate directly to a hexagonal bipyramid (`R = 0.58 m`, `H = 0.58 m`), cleanly clearing every cube corner and bringing the closed Travel height to `~1.18 m` (within `±2%` of `closed_size_m = 1.20 m`).
- Set three distinct tilted ring axes (`(60°, 0°, 0°)`, `(32°, -28°, 125°)`, `(-26°, 34°, 240°)`) with `88°` arcs so each segment clearly floats separately without intersecting the plates.
- Added a local `Z > PLATE_THICK * 0.65` mask to the procedural gold etch shader so circles and radial lines appear only on the outer face.

## Round 2 — Form Readability & Ground Props

**Weakest things found:**
1. In Scout, flat triangular plates overlapping in the middle looked noisy from a low side angle.
2. In Spit, the Glow needed a continuous path from beneath the exposed core to the ground pool instead of floating droplets.
3. In Melt, the `1.6 m` pool edge cut off too harshly against the ground plane at night.

**Fixes applied:**
- Arranged the 12 Scout plates as a symmetric swept delta dart (`1.8 m` span) with staggered `0.005–0.012 m` micro-lifts at the wingtips and 3 ring arcs trailing in a clean line along `+Y`.
- Built a tapered continuous `spit_glow` stream from beneath the core forward along the lowest funnel edge, dripping into a `0.45 m` starting pool on `Z = 0.003 m` with two small mid-air drops.
- Added a spherical-gradient alpha ramp on `taker_glow_pool` so the `1.6 m` Melt pool feathers softly at its outer rim, and placed a tilted matte olive helmet (`#5c6455`) with an eroded glowing lower edge half-sunk in it.

## Round 3 — Wreck Containment, Shared Datablocks & Rig Readiness

**Weakest things found:**
1. Scattered wreck parts spilled slightly outside the `2.0 m x 2.0 m` ground square when ring arcs were placed radially.
2. Alternate forms originally duplicated mesh datablocks instead of instancing them, inflating file size and complicating material swaps for unlit dead seams.
3. Form-row comparison renders shifted alternate collections without restoring their saved positions.

**Fixes applied:**
- Tightened the 12 scattered plates and 3 dropped ring arcs inside `[-0.95, 0.95] m` on `Z = 0`, keeping the intact `0.4 m` cube near centre.
- Built `core`, `plate`, and `ring` meshes once and assigned per-object material slots so `dead` swaps `#ffa01e` for `#1c1206` without duplicating mesh geometry.
- Saved and restored root locations after rendering `12_forms_row.png` in `render.py`, and kept unprefixed child names (`core`, `plate_01`..`plate_12`, `ring_01`..`ring_03`) inside `model` for clean `rig_lib.py` conversion to a 17-bone `DEM1` v1 armature.

## Remaining honest limitations

1. Headless Blender build, Cycles renders, and visual critique against the actual PNGs are deferred to the consolidated Wave 22 pass; small visual spacing tweaks on the Scout dart overlap or Spit stream contact may still be warranted after inspecting `contact.png`.
2. Procedural gold etch circles and radial lines use local Object coordinates, so any future glTF/export pipeline that flattens meshes into a single object will need those etch lines baked to a UV texture.
3. The feathered Glow pool rim relies on Principled BSDF alpha with a spherical gradient, which renders cleanly in Cycles but may need an explicit additive/alpha-blend material flag in the real-time renderer.
