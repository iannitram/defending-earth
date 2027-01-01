# BROODER (`C09_taker`)

## What it is

A silent, hovering metal machine made of the same 16 rigid pieces rearranged into four working shapes, plus a scattered wreck when shut down. It has no flesh, no face, no spine, no electrical arcs, and no patched repairs. It moves quietly across a single ground square, scouts from above, spits a wet yellow-green Glow ahead of itself, and hovers low to melt gear in a pool below.

## Shared parts (built once, instanced in every form)

- **Core (`core`)**: One solid black cube (`0.4 m` on each side, bevelled sharp edges, completely still). Recessed hairline amber seams divide each of its six faces into four equal squares. The cube never glows as a whole. On the wreck, those seams are dark and unlit.
- **Plates (`plate_01`..`plate_12`)**: Twelve flat triangular plates of dark metal, `0.02 m` thick with bevelled sharp edges (matching a closed hexagonal bipyramid shell of radius `0.58 m` and half-height `0.58 m`). Fine non-glowing dull gold measuring circles and radial lines are etched on the outer face only.
- **Ring segments (`ring_01`..`ring_03`)**: Three separate broken-ring arcs (`1.4 m` outer diameter, `0.035 m` radial width, `0.022 m` thick, `88°` span each). Each carries hairline amber seams inlaid along its inner and outer rims (dark and unlit on the wreck) and floats free of the plates on its own tilted axis.
- **The Glow (Spit and Melt only)**: Wet yellow-green liquid (`#c8e61e`) kept strictly separate from the amber machine seams.

## Forms in `model.blend`

| Collection | Root object | Role | Layout |
| --- | --- | --- | --- |
| `model` | `taker` | Travel | 12 plates closed edge-to-edge into a faceted shell hiding the core; lowest point at `1.0 m`, total height `~1.18 m`; 3 tilted ring arcs orbit closely without touching. |
| `scout` | `taker_scout` | Scout | 12 plates laid flat edge-to-edge in a thin swept dart wing (`1.8 m` span) facing `-Y`; core hangs below the middle; lowest body point at `4.0 m`; 3 ring arcs trail in a staggered line behind (`+Y`). |
| `spit` | `taker_spit` | Spit | 12 plates opened forward (`-Y`) into a faceted funnel `1.0 m` wide at the mouth, hovering at `1.0 m` and exposing the core at the back; a stream of Glow runs forward and drips into a `0.45 m` starting pool on the ground. |
| `melt` | `taker_melt` | Melt | 12 plates spread into a downward-facing flat conical ring `1.6 m` across; core hangs fully exposed with its bottom at `0.5 m`; below sits a `1.6 m` feathered Glow pool with a half-sunk tilted covered helmet dissolving at its lower rim. |
| `dead` | `dead_taker` | Wreck | Shut down inside one `2.0 m x 2.0 m` square on `Z = 0`: 12 plates scattered flat or slightly tilted, 3 dark ring arcs resting on them, intact black cube resting with unlit seams. |

## Sizes (from `source_assets/scale/scale_sheet.json`)

| Key | Value |
| --- | --- |
| `footprint` | `[1, 1]` squares (`2.0 m x 2.0 m`) |
| `closed_size_m` | `1.2 m` |
| `core_cube_m` | `0.4 m` |
| `ring_diameter_m` | `1.4 m` |
| `hover_height_m` | `1.0 m` |
| `scout_span_m` | `1.8 m` |
| `scout_hover_height_m` | `4.0 m` |

The turning ring segments reach `0.1 m` past the `1 x 1` square edge, matching the scale sheet note.

## Colours and lights

| Part | Hex | Roughness | Metallic | Light / Emission |
| --- | --- | --- | --- | --- |
| Core and ring metal | `#0b0b0c` | `0.35` | `1.0` | None |
| Plate base metal | `#0b0b0c` | `0.35` | `1.0` | None |
| Plate gold etch (outer face) | `#8a6a2a` | `0.45` | `0.7` | None |
| Live hairline seams (core & rings) | `#ffa01e` | `0.25` | `0.2` | `#ffa01e` at strength `6.0` |
| Dead seams (wreck) | `#1c1206` | `0.55` | `0.3` | None |
| The Glow (Spit & Melt only) | `#c8e61e` | `0.12` | `0.0` | `#c8e61e` at strength `5.0` |
| Covered helmet cloth (Melt prop) | `#5c6455` | `0.88` | `0.0` | None |

## Rig and export hook

The primary `model` collection uses clean unprefixed child names (`core`, `plate_01`..`plate_12`, `ring_01`..`ring_03`) parented directly under the `taker` empty so `rig_lib.py` can map them straight to a 17-bone `DEM1` v1 armature (`taker` root + 1 core + 12 plates + 3 ring segments). Alternate forms (`scout`, `spit`, `melt`, `dead`) prefix their child names for uniqueness while sharing the exact same mesh datablocks.
