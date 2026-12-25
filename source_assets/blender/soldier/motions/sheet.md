# The soldier's motions

## What is here

- `walk.py`: makes the patrol walk on the skeleton from `../body_kit/` and
  writes two check strips.
- `motions.blend`: the soldier with the action `walk`.
- `renders/walk_side_strip.png`, `renders/walk_front_strip.png`: eight evenly
  spaced frames of the cycle.

## The walk

| Thing | Value |
|---|---|
| Frames | 26, at 24 a second (a little over one second) |
| One cycle | two steps |
| Distance in one cycle | 1.30 m, so about 1.2 m a second |
| Each foot on the ground | 62 percent of the cycle |
| Highest the ankle lifts | 11.5 cm |
| Hips rise and fall | 3.2 cm |
| Hips move toward the standing leg | 2 cm |
| Hips turn with the leading leg | 5 degrees each way |

The walk is made in place. The game moves the soldier. One cycle must carry
the soldier 1.30 m, or the feet will slide.

The rifle is carried low across the body in both hands, so the arms do not
swing. The chest turns a little against the hips.

## How it is made

Each ankle follows a path: flat on the ground and moving straight back while
it carries the weight, then lifted and swung forward. The hip and knee angles
are worked out from that path, so the planted foot stays planted. The foot
lands heel first with the toes up 16 degrees, rolls flat, then the heel rises
to 38 degrees as the foot pushes off.

## Reference

The timing and the shape of each pose were checked against one plate of
Eadweard Muybridge's photographs of a man walking, taken in 1887: "A man
walking. Photogravure after Eadweard Muybridge, 1887", Wellcome Collection,
on Wikimedia Commons (file `Wellcome V0048750`). It shows twelve frames from
the side and twelve from the front.

The plate was looked at only. No part of it is in this repository or in the
game. What was taken from it: the heel lands first with the leg nearly
straight; the standing leg is straight as the other passes it; the swinging
knee bends to about 60 degrees; the body leans a few degrees forward; the hips
shift toward the standing leg.

## Judging rounds

**Round 1.** Weakest: the check pictures cut off the head and feet. The
motion itself already showed a clear heel strike and a bent swinging knee.
Changed: reframed the pictures.

**Round 2.** Weakest: both knees stayed bent through the whole step, a
crouching walk. In the reference the standing leg is straight. Changed:
shortened the stride from 1.36 m to 1.30 m and raised the hips' low point.

**Round 3.** Weakest three: the upper body is stiff; the knee pads slide on
the knee as it bends; the side strip has no ground line. Left for the next
pass.

## Left for later

Run, crouch walk, kneel, aim, fire, reload, throw, hit and death motions;
finger poses; exporting the skeleton and clips to the game's model file; and
blending between motions in the game.
