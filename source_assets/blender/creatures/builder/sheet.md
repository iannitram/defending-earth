# The builder (on screen: LATHE)

## What it is

A machine, not a fighter. It mends other machines, breaks wreckage down into
parts, raises cover for the enemy and, left alone beside a pool of the
taker's fluid, builds a new taker. It is one of a pair with the taker: one
takes apart, one builds. At its centre is a sphere, the enemy machine's sign
for making.

## Its parts

The same parts are in every form. Nothing is added or removed.

- **Core.** One black sphere, 0.5 m across, perfectly smooth. Three hairline
  amber seams run round it like lines of latitude. It never glows as a whole.
- **Blade legs.** Six curved blades of dark Registrar metal. Each is 2.6 m
  long along its curve, 0.35 m wide at its widest and 3 cm thick, shaped like
  a long thin leaf and pointed at the foot. The outer face is etched with a
  fine dull gold centre line, circles and tick marks. One amber seam runs
  along one edge of the inner face.
- **Collar.** A thin black ring 0.7 m across. The tops of the blades stand
  round it with an even gap and do not touch it.
- **Beam.** In the working forms, a hair-thin amber beam runs from the bottom
  of the core to the work.

## Sizes (from the scale sheet)

| Thing | Size |
|---|---|
| Spread, repair form | 3.6 m across the feet |
| Blade length | 2.6 m |
| Core sphere | 0.5 m |
| Closed bud | 1.8 m across |
| Footprint | 2 by 2 squares |

Sizes from the job text: blade 0.35 m wide and 3 cm thick; collar 0.7 m; core
heights 0.6 m (repair), 1.2 m (make cover) and 2.0 m (build a taker); wall
blocks 0.5 by 0.25 by 0.25 m, wall 2.0 m wide and 1.0 m high, 1.5 m ahead;
cage 1.6 m across; pool 1.2 m across.

## How the blade is curved

Each blade is curved on a radius of 0.9 m, half the closed bud. So six of
them lie on the bud's ball in the travel form, and the same rigid blade is
used in every other form. Its top and its point are 1.79 m apart in a
straight line.

## The four forms

1. **Travel** (collection `travel`). The blades close round the core as a bud
   1.8 m across. Three hang point down and stand on their points, which reach
   0.4 m below the bud. The other three clasp point up over the top.
2. **Repair** (collection `model`, root `builder`). The blades arch out and
   down to feet planted on a circle 3.6 m across. The collar sits at 1.18 m.
   The core is lowered through it to 0.6 m and exposed. Under it lies a taker
   plate cracked in two, with the beam on the crack.
3. **Make cover** (collection `cover`). Four blades are planted. Two reach
   forward and clasp the ends of a low wall of exact black blocks, 2.0 m wide
   and 1.0 m high, its top row half finished and one block on its way down.
   The core is at 1.2 m, exposed, with the beam on that block.
4. **Build a taker** (collection `taker`). The blades stand with their points
   on a circle 1.6 m across and lean round it as a cage. Inside is a taker
   half built: its cube, seven plates hanging in place, five more stacked on
   the ground. The core is directly above at 2.0 m with the beam on the cube.
   Beside the cage is a pool of the Glow 1.2 m across.

## Colours and lights

- Registrar metal `#0b0b0c`, roughness 0.35, fully metallic. The sphere is
  the same black, polished (roughness 0.12). The wall blocks are the same
  black, matt, so their courses read.
- Etched marks `#8a6a2a`, dull gold, never glowing.
- Amber seams `#ffa01e`, emission 6. The beam is the same amber, emission 14,
  8 mm thick.
- The Glow `#c8e61e`, at the same lowered strength as in the taker's
  pictures, so it stays yellow-green in daylight.
- No living signs: no flesh, no frame, no electrical arcs.

## The wreck

Collection `dead`, root `dead_builder`. Shut down. The six blades have fallen
outward and lie on their edges, curving the same way, like the petals of a
dead flower. The collar has dropped. The sphere rests in the middle, whole,
its seams dark. The sphere is what the player recovers.

## Honest notes

- **The travel form is a cage, not a closed shell.** Six blades 0.35 m wide
  cannot cover a ball 1.8 m across, so the core can be seen between them.
  The job asked for the core to be hidden. A wider blade, or more blades,
  would be needed to close it. This is for the owner to decide.
- **A curved blade cannot lie flat.** In the wreck the blades lie on their
  edges, leaning over. The job said "lying flat".
- **The wreck is larger than the footprint.** It is about 3.9 by 4.2 m. The
  footprint of two squares by two is 4.0 by 4.0 m.
- In the repair form the collar is at 1.18 m and the core hangs below it at
  0.6 m. A rigid 2.6 m blade cannot reach from 0.6 m to a foot 1.8 m away.
- In the make-cover form the feet stand on a circle 3.5 m across, a little
  inside the repair form's 3.6 m, because the collar is at 1.2 m.
- In the build-a-taker form the collar is at 1.75 m and the core floats above
  it at 2.0 m.
- `size.json` measures the repair form: the blades, collar and core.

## Left for later

A rig, the motions between forms, baked textures, and a low-detail game
model.
