# Art-direction rounds — `LATHE` (`C10_builder`)

## Round 1 — Proportions, air gaps, and part reuse
- Built the shared part generators directly from `scale_sheet.json` (`spread_m = 3.6`, `leg_length_m = 2.6`, `core_sphere_m = 0.5`, `closed_diameter_m = 1.8`).
- Locked the core to a high-segment smooth black sphere (`48 × 32`) with three hairline latitude seams (`-28°`, `0°`, `+28°`) so it reads cleanly as a sphere from every angle and never resembles a cube.
- Set the floating collar outer diameter to 0.70 m (inner 0.624 m), giving a clear air gap around the 0.50 m sphere. Placed blade crowns at `r = 0.42–0.44 m` so all six blades hover around the collar without touching it.
- Noted the geometric trade-off on Form 2 (Repair): spanning from a 0.44 m crown up to a 1.80 m crest and down to a 1.80 m foot radius produces a smooth arch length of ~3.1 m while keeping `spread_m = 3.60 m` and `height_m ≈ 1.80 m` strictly inside the `2 × 2` squares. Kept the 3.60 m × 1.80 m silhouette for exact scale-sheet compliance.

## Round 2 — Etching, seams, and workpiece framing
- Added procedural dull gold (`#8a6a2a`, non-glowing) measuring marks on each blade's outer spine face: one longitudinal index line, three concentric etched rings, and four transverse ruler ticks raised 1.5 mm proud to prevent surface flicker.
- Added a hairline amber seam (`#ffa01e`, emission 6.0) along each blade's inner edge and kept the core dark except for its three latitude seams. In `dead`, switched every seam to unlit `#1c1206`.
- Built separate unparented workpiece props for Forms 2, 3, and 4 so `size.json` measures only the `builder` machine itself while check renders frame the full action: cracked 0.75 m triangle beneath Form 2, 2.0 m × 1.0 m block wall with half-finished top row in front of Form 3, and hovering 0.40 m cube with seven hanging plates, five stacked plates, and a 1.20 m yellow-green Glow pool beside Form 4.

## Round 3 — Night readability, forms row, and verification handoff
- Wired `render.py` to generate all twelve check pictures plus a four-column `contact.png` sheet.
- Positioned `06_night.png` on Form 4 (`build_taker`) under night sky lighting so the amber seams, vertical working beam, and 1.20 m yellow-green Glow pool carry the frame clearly.
- Added `12_forms_row.png` showing `travel`, `model` (Repair), `make_cover`, and `build_taker` lined up in orthographic side view beside the soldier stand-in and 1 m scale bar, restoring original object coordinates afterward without altering `model.blend`.
- Verified Python syntax for both `build.py` and `render.py`. Headless Blender 4.3.2 build, Cycles renders, and visual critique are queued for Wave 22.
