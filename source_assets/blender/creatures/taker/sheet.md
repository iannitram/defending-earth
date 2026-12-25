# The taker (on screen: BROODER)

## What it is

A hovering machine, not a creature. The enemy machine (the Registrar) sends
it into the field to read living things. It spits a glowing fluid that takes
bodies apart, and melts bodies and wreckage into pools. It is one of a pair
with the builder: one takes apart, one builds. At its centre is a cube, the
Registrar's sign for reading and taking apart.

## Its parts

The same parts are in every form. Nothing is added or removed.

- **Core.** One black cube, 0.4 m across. Flat faces, sharp edges. A hairline
  amber seam divides each face into four. It never glows as a whole.
- **Plates.** Twelve flat triangles of dark Registrar metal, 2 cm thick. Each
  has a short edge of 0.6 m and two long edges of 0.75 m. The outer face is
  etched with fine dull gold measuring circles, lines and tick marks.
- **Ring segments.** Three arcs of a broken ring 1.4 m across. Each is a
  square black bar with one amber seam on its outer face.
- Nothing joins the parts. They hang in the air. Every plate has the same
  6 mm gap round it.

## Sizes (from the scale sheet)

| Thing | Size |
|---|---|
| Closed, across | 1.2 m |
| Core cube | 0.4 m |
| Ring, across | 1.4 m |
| Hover height, travel and spit | 1.0 m to the lowest plate |
| Scout wing, across | 1.8 m |
| Scout hover height | 4.0 m to the core's lowest point |
| Footprint | 1 by 1 squares |

Sizes from the job text: plate long edge 0.75 m and thickness 2 cm; spit
mouth 1.0 m; melt cone and pool 1.6 m; the core 0.5 m above the ground in the
melt form.

## The four forms

1. **Travel** (collection `model`, root `taker`). The twelve plates close
   edge to edge into a six-sided double pyramid: six plates above, six below.
   It is 1.2 m across its corners and 0.88 m tall. The core is hidden inside.
   The ring segments turn close around it. This is its armoured form.
2. **Scout** (collection `scout`). The plates lie flat, edge to edge, as a
   dart with its nose forward: rows of one, three and five plates, then three
   more trailing from the back edge. The core hangs just below the middle.
   The ring segments trail behind in a line.
3. **Spit** (collection `spit`). A six-sided tube on its side, opened like a
   flower. Six plates stand edge to edge round the mouth, which is 1.04 m
   across its flat sides. The other six sit between them the other way round
   and swing their tips outward 30 degrees as petals. The core sits exposed in
   the open back. The Glow runs from the core down and forward along the
   lowest plate, drips from its lip, and starts a small pool below.
4. **Melt** (collection `melt`). The plates spread in a flat cone facing
   down, 1.6 m across, short edges at the rim and tips in at the centre. The
   core hangs at the lowest point, 0.5 m above the ground. Below it is a pool
   of the Glow 1.6 m across with a soft, ragged edge, and a soldier's helmet
   half sunk in it, its lower edge dissolving.

## Colours and lights

- Registrar metal `#0b0b0c`, roughness 0.35, fully metallic.
- Etched marks `#8a6a2a`, dull gold, never glowing.
- Amber seams `#ffa01e`, emission 6. Amber is its only light of its own.
- The Glow `#c8e61e`. In these pictures its emission is 2.6 on the stream
  and 0.5 to 2.4 across the pool, not the shared 5. At 5 it washed out to
  cream in daylight and stopped reading as yellow-green.
- No living signs: no flesh, no frame, no electrical arcs.

## The wreck

Collection `dead`, root `dead_taker`. Shut down and fallen apart inside one
square. Plates lie scattered and overlapping, two leaning on the cube. The
ring segments have dropped across them. The cube lies whole at one side with
its seams dark. The cube is what the player recovers.

## Honest notes

- `size.json` measures the travel form's plates and core. The ring segments
  reach 0.1 m past the closed shape on each side, which the scale sheet lists
  as an allowed overhang.
- The scout dart is 1.8 m across, as the sheet says, and 2.75 m long. With
  the ring segments trailing it is about 4.6 m long. It flies 4 m up, above
  its square, and blocks nothing.
- The spit form's petals reach 1.84 m across at their tips.
- The spit form is a six-sided tube that opens as a flower, not a plain
  cone. Twelve plates with a 0.6 m short edge cannot stand edge to edge round
  a 1.0 m mouth, so six make the mouth and six make the petals.

## Left for later

A rig, the motions between forms (plates sliding, turning and folding through
each other), baked textures, and a low-detail game model.
