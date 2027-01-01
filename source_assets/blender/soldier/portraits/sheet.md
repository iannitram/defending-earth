# Soldier Portraits Wear Stages Sheet (H3)

Plain summary of the six cumulative portrait wear stages and the healed scar mark.
Every stage uses the exact same face geometry and slider values from `head_lib.py`.
Wear builds by adding shading, surface roughness, grime, line overlays, eye gaze, lighting, and backdrop changes.

## Framing and Render Setup

| Setting | Value |
| --- | --- |
| Output size | `768 x 960` px (4:5) |
| Lens | `85 mm` |
| Camera level | Level at `Z = eye_z` (no pitch up or down) |
| Eye line | Exact `1/3` down from top of frame via `cam.data.shift_y` |
| Render engine | Cycles CPU, `64` default / `96` final samples, OIDN denoising |
| Colour view | `AgX`, exposure `0.0` |
| Cap colour | `#343739` (plain dark grey close-fitting cap) |
| Collar colour | `#5c6455` (grey-green fatigues collar) |

## Example Soldiers

| ID | Seed | Skin tone | Base tint | Stubble at Stage 4+ |
| --- | --- | --- | --- | --- |
| `s11` | `11` | `2` | `#d4a888` | Yes (`0.42`) |
| `s23` | `23` | `5` | `#6f4a33` | No (`0.00`) |

## Six Cumulative Stages

| Stage | Name | Key azimuth | Key size | Fill ratio | Backdrop | Lid open | Gaze yaw | Focus dist | Mouth part | New cumulative wear |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | New | `10°` | `1.20 m` | `0.55` | `#9a9d9e` | `+0.15` | `-6.0°` | Camera | `2.0 mm` | Clean skin, clean collar |
| 2 | Blooded | `10°` | `1.20 m` | `0.55` | `#9a9d9e` | `0.00` | `0.0°` | Camera | `0.0 mm` | Left-cheek smudge (`0.45`), brow dust (`0.40`) |
| 3 | Seasoned | `20°` | `0.95 m` | `0.42` | `#9a9d9e` | `0.00` | `0.0°` | Camera | `0.0 mm` | Weather redness (`0.35`), roughness `+0.08`, eye-corner lines (`0.45`), collar dust (`0.45`) |
| 4 | Worn | `20°` | `0.90 m` | `0.38` | `#747779` | `0.00` | `0.0°` | Camera | `0.0 mm` | Under-eye dark (`0.48`), cheek hollow shading (`0.45`), jaw stubble (`0.42` on `s11` only) |
| 5 | Hard | `70°` | `0.22 m` | `0.10` | `#747779` | `0.00` | `0.0°` | Camera | `0.0 mm` | Eye-corner lines (`0.80`), vertical brow frown lines (`0.75`), hard side light |
| 6 | The stare | `70°` | `0.22 m` | `0.10` | `#45484b` | `-0.10` | `0.0°` | `100.0 m` | `0.0 mm` | Parallel stare far past camera, saturation `0.55` (cut `45%`), cool tint `[0.96, 0.99, 1.04]` |

## Event Mark

| File | Base | Length | Width | Angle | Colour | Brow gap |
| --- | --- | --- | --- | --- | --- | --- |
| `s11_stage4_scar.png` | `s11`, Stage 4 | `0.03 m` (`3 cm`) | `0.0026 m` | `-28°` | `#dfc7b6` | Yes, clean gap at outer left eyebrow |

## Game Integration Rules

- Never alter any of the 26 face slider values when stepping between stages.
- Pass `stages.json` directly into other portrait scenes (for example, `dress/` reads Stage 3 directly from `../portraits/stages.json`).
- Control stubble per soldier via `has_stubble`; do not apply stubble globally.
- Hollow cheek depth in Stages 4 to 6 is shading only with zero mesh change.
