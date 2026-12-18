# Judging and Refinement Rounds (`R1_ribbons`)

Every round generated all 55 bars (`bars/<name>_<level>.png`), `sheet_all.png`,
`board_full.png`, `board_example_a.png`, `board_example_b.png`, and the 96-pixel
`board_small.png`, and each set of pictures was inspected directly by eye.

## Round 1 — First full pass

**What was built:**
- All 11 ribbons at 700 by 200 pixels with 20 pixels of clear margin (active bar
  660 by 160 pixels), vertical warp threads at a 3.5-pixel pitch crossed by
  2.6-pixel weft threads, upper-left soft lighting, 2.2 mm `#7d776c` low-dome
  studs, and the 0.6 mm `#7d776c` square-corner frame for level 5.
- `sheet_all.png`, `board_full.png`, `board_example_a.png`, `board_example_b.png`
  (sorted into table order: `RIFLE 2`, `SCOUT 3`, `OVERWATCH 5`, `CREATURES 2`,
  `CHARMED 1`), and `board_small.png` (96 by 19 pixels).

**Flaws found on inspection:**
1. **Outer edge bleed on Level 5 end-striped bars:** On `overwatch_5.png` and
   `survivor_5.png`, the semi-transparent anti-aliased outer pixel of the metal
   frame blended 50 percent of the underlying cloth colour, making the outer
   edge of the metal frame look brighter over the pale end stripes than over the
   dark middle.
2. **Weak Level 4 vs Level 5 contrast on mid-tone cloth:** On `KNIFE 5`
   (`#6d7378` steel grey) and `SCOUT 5` (`#a8946a` sand), the `#7d776c` metal
   frame had nearly the same brightness as the cloth and too soft an inner
   shadow, so the frame barely stood out on `sheet_all.png`.
3. **Weave pitch too fine at half scale:** At 3.5 pixels per rib and gentle
   groove shading, the vertical ribbed weave looked convincing at 700 pixels
   wide but flattened out almost completely on `sheet_all.png`.
4. **Small-board stud contrast and sRGB downsampling:** Resizing `board_example_b`
   in gamma-encoded sRGB darkened thin pale features, and the two studs on
   `SCOUT 3` blended into the outer green stripes at 96 pixels wide.

## Round 2 — Bezel masking, deeper frame recess, bolder weave, linear downsample

**Changes made:**
- Tucked the cloth mask underneath the Level 5 metal bezel so the outer edge of
  every Level 5 bar is pure `#7d776c` metal with zero underlying stripe bleed.
- Strengthened the 3D bevel normals on the 0.6 mm square-corner frame and
  deepened the inner contact shadow cast onto the recessed cloth, separating
  Level 5 from Level 4 on `KNIFE` and `SCOUT`.
- Widened the vertical rib pitch to 4.75 pixels (~0.25 mm) with sharper groove
  shading and slight organic warp wave so the ribbed weave reads at both full
  size and half size.
- Changed `sheet_all.png` column headings to plain `1`..`5` as specified in the
  brief, and switched `board_small.png` to linear-light area (`BOX`) downsampling.

**Flaws found on inspection:**
1. **Faint blotches on pale cloth:** Multiplying two random 1D yarn noise fields
   created occasional darker vertical smudges on the off-white `MEDIC` bars
   (`medic_4.png`, `medic_5.png`).
2. **Studs on `SCOUT 3` at 96 pixels wide:** Because `SCOUT`'s two Level 3 studs
   sit directly on the outer 1.5 mm green lines and `#7d776c` is close in tone
   to `#a8946a` sand, the two studs at 96 pixels still read partly like gaps in
   the green lines rather than round metal beads.
3. **Dark cloth bars on dark board backing:** `EXPLOSIVES` (`#1c1c1c` black) on
   the `#23272a` board backing needed a slightly clearer top rolled-cloth edge
   catchlight so its silhouette stands off the board cleanly.

## Round 3 — Clean pale yarn, stamped stud collar + cloth dimple, rolled top selvedge

**Changes made:**
- Removed the multiplicative broad smudge term and clamped per-thread warp and
  weft yarn variation so pale ribbons (`MEDIC`, `SCOUT`) stay clean and even
  while keeping crisp vertical ribbed cloth texture.
- Added a dark burnished rim collar around the base of each 2.2 mm stud dome,
  a tighter 360-degree cloth pinch dimple where the stud presses into the
  ribbon, and slightly stronger matte upper-left dome shading (still dull grey-brown,
  never glossy).
- Added a subtle upper-left catchlight along the top and left rolled selvedge
  fold of every cloth bar so dark bars (`EXPLOSIVES`, `OVERWATCH`, `SURVIVOR`)
  sit clearly off the `#23272a` backing board.

**Final check:**
- Checked all 55 PNGs in `bars/` programmatically (every file 700 by 200 RGBA,
  all four 20-pixel margins strictly alpha 0, interior opaque) and inspected
  `sheet_all.png`, `board_full.png`, `board_example_a.png`, `board_example_b.png`,
  `board_small.png`, `medic_5.png`, and `scout_3.png`.
- All 11 ribbons tell apart immediately at 96 pixels wide, and Levels 1 through 5
  (bare cloth, 1, 2, 3 studs, and 3 studs inside the square metal frame) read
  cleanly across dark, mid-grey, sand and off-white cloth.
