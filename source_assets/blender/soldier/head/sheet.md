# Head (H2)

A neutral, reusable human head built from the verified CC0 base mesh and morph targets in `source_assets/mpfb2_cc0/` (`MPFB2 v2.0.18`). Hair is intentionally omitted here and is a separate later job; the upper skull wears a close-fitting matte dark grey cloth cap (`#343739`) so head shape reads cleanly without clipping skin.

## Base Setup
- **Scale**: `BODY_SCALE = 0.1045` metres per decimetre, so the bare head top sits at `~1.741 m` and a soldier wearing the covered helmet reaches exact `1.800 m`.
- **Orientation**: Blender Z-up, facing `-Y`, character left on `+X`.
- **Eyes**: `helper-l-eye` and `helper-r-eye` translated by the mean delta of their surrounding socket rim vertices after every morph so eyeballs never clip or sink. Procedural sclera, dark limbus ring, iris fibres, pupil, and cornea sheen.
- **Skin tones (1–6)**: `#e8c9b0`, `#d4a888`, `#b98a66`, `#96694a`, `#6f4a33`, `#4a3122`.
- **Iris colours**: `dark_brown` (`#2b1d14`), `brown` (`#4e331f`), `hazel` (`#6f5d34`), `grey` (`#6d767d`), `blue` (`#48657f`).
- **Non-geometric wear hooks** (used by H3 portraits and R2 dress without altering any of the 26 sliders): `wear_stage`, `scar`, `stubble`, `lid_open_delta`, `gaze_yaw_deg`, `gaze_focus_m`.

## The 26 Sliders

| # | Group | Slider | Key | Limits (`-` / `+`) | What you see |
|---|-------|--------|-----|--------------------|--------------|
| 1 | Head shape | Head width | `head_width` | `0.65 / 0.65` | Narrower temples and cheeks at `-1`; broader, wider skull at `+1`. |
| 2 | Head shape | Head height | `head_height` | `0.65 / 0.65` | Shorter, more compact face at `-1`; taller, longer head at `+1`. |
| 3 | Head shape | Head depth | `head_depth` | `0.65 / 0.65` | Flatter front-to-back skull at `-1`; deeper cranium and profile at `+1`. |
| 4 | Head shape | Head taper | `head_taper` | `0.65 / 0.65` | Wider jaw relative to brow at `-1`; wider brow tapering to a narrower chin at `+1`. |
| 5 | Brow and eyes | Brow height | `brow_height` | `0.70 / 0.70` | Lower, heavier-set brows at `-1`; lifted, more open brows at `+1`. |
| 6 | Brow and eyes | Brow ridge | `brow_ridge` | `0.70 / 0.70` | Softer, flatter brow bone at `-1`; more pronounced forward brow ridge at `+1`. |
| 7 | Brow and eyes | Eye size | `eye_size` | `0.65 / 0.65` | Smaller, tighter eye openings at `-1`; larger, wider eyes at `+1`. |
| 8 | Brow and eyes | Eye spacing | `eye_spacing` | `0.65 / 0.65` | Eyes set closer to the nose bridge at `-1`; wider-set eyes at `+1`. |
| 9 | Nose | Nose length | `nose_length` | `0.70 / 0.70` | Shorter nose from bridge to tip at `-1`; longer nose at `+1`. |
| 10 | Nose | Nose width | `nose_width` | `0.70 / 0.70` | Narrower nostrils and bridge at `-1`; broader nose and nostrils at `+1`. |
| 11 | Nose | Nose bridge | `nose_bridge` | `0.70 / 0.70` | Straighter, slightly scooped bridge at `-1`; convex hump on the bridge at `+1`. |
| 12 | Nose | Nose tip | `nose_tip` | `0.70 / 0.70` | Down-turned nose tip at `-1`; slightly upturned nose tip at `+1`. |
| 13 | Mouth and lips | Mouth width | `mouth_width` | `0.70 / 0.70` | Narrower mouth corners at `-1`; wider mouth line at `+1`. |
| 14 | Mouth and lips | Mouth height | `mouth_height` | `0.70 / 0.70` | Mouth sits lower toward the chin at `-1`; higher toward the nose at `+1`. |
| 15 | Mouth and lips | Upper lip | `upper_lip` | `0.70 / 0.70` | Thinner upper lip at `-1`; fuller upper lip at `+1`. |
| 16 | Mouth and lips | Lower lip | `lower_lip` | `0.70 / 0.70` | Thinner lower lip at `-1`; fuller lower lip at `+1`. |
| 17 | Jaw and chin | Jaw width | `jaw_width` | `0.65 / 0.65` | Narrower, lighter jaw at `-1`; broader, stronger jaw at `+1`. |
| 18 | Jaw and chin | Jaw angle | `jaw_angle` | `0.65 / 0.65` | Softer, rounder jaw corners at `-1`; squarer, more defined jaw angles at `+1`. |
| 19 | Jaw and chin | Chin length | `chin_length` | `0.65 / 0.65` | Shorter chin at `-1`; taller, longer chin at `+1`. |
| 20 | Jaw and chin | Chin forward | `chin_forward` | `0.65 / 0.65` | Slightly recessed chin at `-1`; stronger forward-projecting chin at `+1`. |
| 21 | Cheeks and ears | Cheekbones | `cheekbones` | `0.65 / 0.65` | Softer mid-face contour at `-1`; higher, more prominent cheekbones at `+1`. |
| 22 | Cheeks and ears | Cheek fullness | `cheek_fullness` | `0.65 / 0.65` | Leaner, slightly hollow cheeks at `-1`; fuller, rounder cheeks at `+1`. |
| 23 | Cheeks and ears | Ear size | `ear_size` | `0.65 / 0.65` | Smaller ears at `-1`; larger ears at `+1`. |
| 24 | Cheeks and ears | Ear angle | `ear_angle` | `0.65 / 0.65` | Ears swept closer to the head at `-1`; angled further forward at `+1`. |
| 25 | Whole head | Age | `age` | `0.70 / 0.70` | Younger, smoother facial proportions at `-1`; older, weathered facial structure at `+1`. |
| 26 | Whole head | Weight | `weight` | `0.65 / 0.65` | Leaner face and neck at `-1`; heavier, fuller face and neck at `+1`. |

## Extreme Damping
When more than 8 sliders are pushed simultaneously (such as `12_extremes.png` where every slider is `-1` or `+1`), gentle L2-norm damping keeps total displacement natural so facial skin and eye sockets do not self-intersect.
