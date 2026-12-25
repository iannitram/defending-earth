# The starting soldier: body and issue kit

## What it is

The soldier the player starts with. Everything the player starts with looks
present-day: what armies have now, nothing near-future. It is our own design
of an ordinary type. One plain multinational kit, the same in every biome. No
flag, no real camouflage pattern, no maker's name or badge, no unit patch.

## The body

The body is the CC0 base mesh from the MakeHuman community
(`source_assets/mpfb2_cc0/3dobjs/base.obj`), read directly by the build
script. No add-on is used. It is the neutral average adult build as it comes,
scaled so the top of the helmet is 1.8 m above the ground in boots.

The mesh file marks where the joints are. The build script makes a plain
skeleton of 22 bones from those marks and binds the body to it with
Blender's automatic weights. The skeleton puts the soldier in the standing
pose, and it stays in the file for the later rig and motion jobs.

## The pose

Standing relaxed and alert, weight on both feet, feet 0.3 m apart, rifle held
low across the body in both hands, muzzle down to the left, head level.

## The kit

- **Fatigues:** jacket and trousers in one plain muted grey-green
  (`#5c6455`), no pattern, matte, paler with dust below the knee. The trousers
  gather into the boots.
- **Plate carrier:** a slightly darker green-grey (`#4b5245`), front and back,
  with straps over the shoulders and a row of five webbing loops across the
  front. It is cut from the body's own surface, so it fits and bends with it.
- **Pouches:** three magazine pouches in a row on the front, a square medical
  pouch on the left hip, a small utility pouch on the right hip, a radio pouch
  high on the back of the left shoulder with a short stub aerial.
- **Helmet:** an ordinary modern shape with a wrinkled cloth cover in the
  fatigue colour, a plain strap under the chin, and a short empty rail stub on
  each side. No goggles, no visor.
- **Pack:** about 25 litres, green-grey, with a lid, a front pocket and a
  rolled mat strapped under it.
- **Belt:** wide, dark, with a plain canteen on the right rear.
- **Gloves** and **knee pads:** dark grey. **Boots:** dark brown-black
  (`#2a2622`).
- **Face:** plain skin with no features beyond the base mesh. The head and
  face are designed in another job.
- **Rifle:** a **placeholder**. A plain dark grey rifle-shaped block 0.85 m
  long with a stock, grip, magazine and barrel. Weapons are designed in a
  later phase.

## Sizes

| Thing | Target | Built |
|---|---|---|
| Height, helmet top | 1.8 m | 1.82 m |
| Width with kit | 0.70 m | see `size.json` (without the rifle) |
| Depth with pack | about 0.45 m | see `size.json` (without the rifle) |

The rifle is held across the body and is wider than the soldier. It is left
out of `size.json` because it is a placeholder.

## Honest notes

- The fatigues are the body's own surface pushed outward by 1 to 2 cm. They
  have no folds, pockets, collar or seams yet.
- The carrier's and knee pads' edges follow the body mesh and are a little
  ragged close up.
- The hands grip the rifle as open mitts. The fingers are not posed.
- The skeleton has no finger, face or twist bones.

## Left for later

Baked textures with folds and wear, the head and face (job H2), the six
portrait stages (job H3), posed fingers, a low-detail game model, and motions.
