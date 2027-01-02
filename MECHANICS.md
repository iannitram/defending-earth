# DEFENDING EARTH — RULES REFERENCE

Version 1.0 (synchronized through Waves 33–42 on 2027-01-01). This is the readable statement of the rules as the code runs
them. Every table and number here is this project's own. Where a rule is marked
**under review for 2.0** it works as written today and will be redesigned in
the 2.0 rules sheet (see `docs/ROADMAP.md`).

Code locations are given as file and function so they survive edits.

On 2026-11-13 several on-screen words were renamed (SPINE, GLOW, REACH,
BREACHER BATTERY, the far side of the Moon). This file uses the new words.
The numbers did not change. Rules that are decided in `docs/LORE.md` but not
built yet are listed in section 26, so nobody mistakes them for working rules.

## 1. Terms

| Term | Meaning |
|---|---|
| HEARTH | Joint Task Force HEARTH, the player's organisation |
| Charter Assembly | The funding body. Members are Charter states (land) and sea-lane groups (sea) |
| LANDFALL | The land-and-air campaign. Starts 2027 |
| UNDERTOW | The sea-floor campaign. Starts 2027 |
| Situation map | The world-map screen |
| Field view | The tactical screen |
| City raid | An enemy attack on a city |
| TU | Time units: what a unit spends to act during its turn |
| Issue / Adapted / enemy tool / Derived | The four design steps of equipment: what armies have today; the same thing rebuilt around a captured part (*cored* on land, *cav* at sea); the enemy's own tools; our own designs built their way |

## 2. Random numbers

`src/dice.rs` `Dice`, `Roll`; `src/data.rs` `Rng`.

* **Three separate streams (built 2026-11-13):** `Game.dice` logs campaign rule
  rolls, `Battle.dice` (`Dice::for_battle(campaign_seed, battle_number)`) logs
  tactical rule rolls (`who`, `what`, `odds`, `roll`, `passed`), and `Game.fx` /
  `Battle.fx` (`Rng`) drive visual-only particles without touching rule dice.
* **Percent checks (`Dice::check` / `Dice::check_roll`):** draws uniformly on
  `0..=99` and passes when `roll < odds`. `0%` never passes and `100%` never
  fails.
* Plain `Rng` (`seed = seed × 214013 + 2531011`, 15-bit steps; `Dice::generator`
  seeds child `Rng`s from one logged 30-bit draw) is still used inside legacy
  campaign helpers and map/weather generation.

## 3. Field view: time units and movement

`src/tactical.rs`. The map is 26×26 tiles. A squad is up to 8 soldiers against
up to 8 hostiles. **All TU costs are under review for 2.0.**

| Action | Cost |
|---|---|
| Walk one tile | 4 TU |
| Diagonal step | ×1.5 (6 TU on flat ground) |
| Each level climbed | +4 TU |
| Each level descended | +2 TU |
| Polar ground | +3 TU per tile |
| Kneel | 4 TU |
| Stand up | 8 TU |
| Reload | 15 TU |
| Fire | weapon's TU% for the mode × the unit's maximum TU ÷ 100 |
| Sidearm knife (`F` / `KNIFE [F]`) | 14% of maximum TU (adjacent hostile `≤ 1.7` squares with clear line of fire; `24` `CUT` power; spends `0` firearm ammo) |
| Throw a grenade | 25% of maximum TU; range 12 tiles on Earth/sea (`gravity = 1.0`), scaling up to 22 tiles in lunar low gravity (`MissionKind::Moon`, `gravity = 0.166`) |
| Trauma kit action | 10 TU |
| Reach action | 25 TU |
| Handheld Radar / Sonar scan (`C` / `SCAN [C]`) | 15 TU (unburies buried creatures within `9` squares and reveals their squares; draws zero dice) |
| Withdraw (`X` / `WITHDRAW [X]`) | 0 TU (two-press confirmation during HEARTH's turn; evacuates living, non-taken soldiers inside the Heron/Gannet bay and ramp `x: 2..=8, y: 11..=14`) |

Polar ground means ice-sheet tiles (terrain 9 on the world map). Snow lying on
other terrain is drawing only and costs nothing extra.

The terrain of a mission comes from where its site is on the world map
(`src/data.rs` `terrain_at`, read from `assets/earth_data.png`). There are
seven land terrains: temperate, farmland, mountain, rain forest, desert, ice
and northern forest. Until 2026-11-13 this lookup was 180° of longitude off, so
every site got the terrain of the far side of the planet. It is fixed in
`world_index`; sites now get the terrain of where they really are.

Weather, season and time of day (`src/tactical.rs` `compute_environment`) are
picked from the site's terrain, latitude, month and local time. In 0.9 they
change only how the field looks. They do not change movement, sight or
shooting.

Inventory (`I`):

| Action | Cost |
|---|---|
| Draw a magazine from a shoulder slot | 3 TU |
| Take from the belt | 4 TU |
| Take from the backpack | 8 TU |
| Stow the weapon to the backpack | 12 TU |
| Set a grenade fuse | 14 TU |
| Trauma kit: treat wound, adrenaline, analgesic | 10 TU each |

A soldier carrying more weight than their Strength is shown as overburdened.

Four tactical sides exist (`Side::Player`, `Side::Alien`, `Side::Wild`, `Side::Civilian`). Only units with `orig_side == Side::Player` (`Unit::is_hearth_soldier()`) map back to `Game.soldiers`. At the end of `Side::Alien`'s phase, any living or Reach-taken `Side::Wild` creatures run their own `resolve_turn_start(Side::Wild)` and wild AI phase, hunting the nearest living non-`Side::Wild` unit (`Player`, `Alien`, or `Civilian`). Battle victory (`Phase::Victory`) triggers once zero `Side::Alien` units remain alive; living `Side::Wild` Cinders or broken-spike Mauls and `Side::Civilian` bystanders do not block victory (to settle).

Start of each side's turn, in order: expired Reach mind control restores `u.side = u.orig_side` (`Player`, `Alien`, or `Wild`, `−30` morale); on `Side::Alien`'s turn `marked_by_kite` clears on non-`Alien` units; TU refills; each open wound bleeds 1 HP; burning tiles deal fire damage (skipping buried units and molten Maul/Cinder species); Bloat choking clouds (`Tile::choke() > 0`) add `6 + choke ÷ 5` non-lethal stun (`TurnEvent::Choked`, knocking unconscious at `stun ≥ max_hp`); on the HEARTH turn fire, smoke, and choking clouds decay and spread; morale recovers `+15`; `CreatureStatus` hooks run (`melt` wears `1` point per stack off front/left/right/rear armour and decrements by `1`; `dazed` halves TU, suppresses overwatch, and decrements by `1`), followed by fear and bond hooks; panic check (`morale < 50`).

## 4. Shooting, cover, strays and friendly fire

`src/data.rs` `hit_chance`, `tu_cost`, `roll_damage`; `src/tactical.rs`
`Battle::shot_odds`, `line_of_fire`, `walk_line`, `resolve_shot`, `fly_stray`,
`round_outcome`. **Starting numbers tuned with the test bench.**

Modes: Auto fires 3 rounds; Snap and Aimed fire 1 (except `SHOTGUN`, where Snap and Aimed spend 1 shell and fire 5 pellets simultaneously downrange). A mode with accuracy 0 does
not exist for that weapon. A blocked line of fire is refused (`NO LINE OF FIRE.`)
before spending TU or ammunition.

Hit chance (`ShotOdds`, identical on screen and when rolled):

1. `acc` = the shooter's firing accuracy. Kneeling: `acc × 115 ÷ 100`.
2. `health_mod` = `75 + 25 × HP ÷ max HP − 10 × open wounds`, never below 10.
3. `base` = `(health_mod × acc ÷ 100) × weapon accuracy for the mode ÷ 100`.
4. `height` = +10 from higher ground, −10 from lower ground.
5. `range` = −2 per square past the weapon category's comfortable range
   (Pistol 8, Rifle 16, Cannon 14, Heavy 14, Launcher 18 squares; `SHOTGUN` comfortable range 5 squares at −6 per square beyond 5 and 5-square stray reach; straight-line
   rounded distance; Grenade, Melee and Heal have no range modifier).
6. `cover` along `walk_line` (skipping shooter square, first square after
   shooter, and target square): −10 per light cover (any smoke; crystal
   obstacle), −25 per heavy cover (rock, stone block, living unit of the
   shooter's own side). Trees, walls, craft hulls, power plants, ground two
   levels up, or cumulative smoke ≥ 18 block the line completely.
7. `percent` = `base + height + range + cover`, clamped to **`0..=100`** (no
   5–95 clamp). `p0` = `base + height + range` clamped to `0..=100` (odds before
   cover).

One roll per round (`0..=99` on `Battle.dice`, `round_outcome`):

* `roll < percent`: **aimed hit** on the target.
* `percent ≤ roll < p0`: **cover caused the miss**. The `[percent, p0)` band is
  allocated along the cover list from the shooter outward (10 or 25 points
  each). Landing in an obstacle's share strikes that rock, block, or crystal;
  landing in a friendly unit's share hits that friend; landing in smoke passes
  through as an ordinary stray.
  * **Settled `1.0` single-square cover tie-break (`Q73`):** When one square along `walk_line` contains more than one cover source, its share inside `[percent, p0)` is ordered strictly **`obstacle -> friend -> smoke`** (`things[0]` rock/block/crystal, `things[1]` living unburied friendly unit, `things[2]` smoke/choke cloud).
* `roll ≥ p0` (or smoke share): **stray shot** (`fly_stray`). Walks from the
  shooter through the scattered aim point out to the weapon's comfortable range
  (never hitting shooter or intended target): full blockers and ground two
  levels up stop it; cumulative smoke ≥ 18 stops it harmlessly; otherwise each
  square rolls on `Battle.dice` to strike a living unit (`50%` standing, `25%`
  kneeling), rock/stone block (`25%`), or crystal (`10%`).

Damage roll (`roll_damage` on `Battle.dice`, every hit and blast alike):

* **50%–150% of weapon power** (`dice.range(.., lo, hi)` where `lo = power ÷ 2`
  and `hi = power + power ÷ 2`). Breakable obstacles take the same roll (`40` HP
  trees, `80` HP walls dropping to low cover at `≤ 40` and clearing at `≤ 0`;
  craft hulls and power plants do not break from shots).

Friendly fire and incidents:

* Hitting your own side awards no kill credit and no morale bonus. If the
  friendly victim survives, every other living teammate takes **25%** of the
  death morale loss when unhurt or **50%** when hurt (`100%` if killed). Every
  friendly-fire hit and stray enemy kill is recorded in `Battle.incidents`.

## 5. Taking damage

`src/tactical.rs` `damage_unit`.

1. `modified` = roll × damage-table percent ÷ 100 (section 6).
2. Facing is chosen from the direction of the hit relative to the way the
   target faces: front, left, right or rear.
3. `damage` = `modified` − armour on that facing, never below 0.
4. That facing's armour wears by `modified ÷ 10 + 1`.
5. Stun damage (type 5) adds to the stun total; everything else comes off HP.
6. Morale loss = `(bravery_mod × damage ÷ 10) × 100 ÷ leadership`.
7. If damage is above 0, the target is still up and `rand(10) < damage`, the
   target gains `rand(2) + 1` open wounds (maximum 6).
8. A unit is down when HP ≤ 0 or stun ≥ maximum HP. A hostile that goes down
   to stun is a live captive if the mission is won.

`bravery_mod` is `11 − bravery ÷ 10` for soldiers and 3 for every hostile.

## 6. Damage types and armour classes

`src/data.rs` `DAMAGE_MODS`, `DAMAGE_MODS_WATER`, `damage_modifier`.

| Id | On land | At sea | What it is |
|---|---|---|---|
| 0 | KIN | KIN | Bullets and bolts |
| 1 | HEAT | HEAT | Fire and burning |
| 2 | BLAST | BLAST | Explosive overpressure and fragments |
| 3 | CORE | CAV | Our Adapted weapons: core discharge on land, cavitating slug at sea |
| 4 | ARC | PRES | Enemy tools: arc on land, pressure at sea |
| 5 | STUN | STUN | Shock, and smoke |
| 6 | CUT | CUT | Blades, claws, teeth |
| 7 | ACID | ACID | Corrosive spit (reserved) |

| Class | Name | Who has it |
|---|---|---|
| 0 | Bare | Reserved |
| 1 | Soft | Soldier in combat uniform; Tender; Fathom |
| 2 | Plated | Spine Carrier, Dive Rig |
| 3 | Sealed shell | Sealed Frame, Nacre Dive Rig, Deep Frame |
| 4 | Membrane | Kite, Bloat, Wreath |
| 5 | Scaled | Lash, Wader |
| 6 | Insulated | Regent, Cinder, Deacon |
| 7 | Heavy build | Maul, Mantle |
| 8 | Mineral | Reserved mineral column |
| 9 | Slick | Brooder, Silt |
| 10 | Beast hide | Gorger, Hulk |
| 11 | Machine plate | Reserved (former Trestle; kept so column indices stay fixed, see section 14) |
| 12 | Drone casing | Lathe, Lamp |
| 13 | Pressure shell | Bell |

Percent of damage that gets through, **on land**:

| Type | Bare | Soft | Plat | Seal | Memb | Scal | Insu | Heav | Mine | Slik | Hide | Mach | Dron | Pres |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| KIN | 100 | 100 | 90 | 80 | 110 | 90 | 100 | 80 | 50 | 100 | 90 | 60 | 80 | 70 |
| HEAT | 120 | 110 | 90 | 50 | 150 | 100 | 60 | 90 | 20 | 130 | 110 | 40 | 70 | 80 |
| BLAST | 120 | 110 | 100 | 80 | 130 | 100 | 100 | 80 | 120 | 100 | 90 | 70 | 110 | 60 |
| CORE | 100 | 100 | 100 | 90 | 100 | 110 | 70 | 100 | 80 | 110 | 100 | 130 | 140 | 90 |
| ARC | 110 | 110 | 100 | 80 | 100 | 90 | 60 | 90 | 70 | 100 | 100 | 80 | 90 | 80 |
| STUN | 110 | 100 | 90 | 70 | 110 | 100 | 80 | 80 | 40 | 90 | 90 | 0 | 0 | 60 |
| CUT | 120 | 110 | 80 | 60 | 140 | 90 | 100 | 80 | 30 | 110 | 90 | 40 | 60 | 50 |
| ACID | 130 | 120 | 110 | 90 | 120 | 90 | 100 | 90 | 140 | 70 | 100 | 120 | 110 | 80 |

**Under water**:

| Type | Bare | Soft | Plat | Seal | Memb | Scal | Insu | Heav | Mine | Slik | Hide | Mach | Dron | Pres |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| KIN | 100 | 100 | 90 | 70 | 100 | 80 | 100 | 70 | 60 | 110 | 80 | 70 | 80 | 40 |
| HEAT | 100 | 90 | 80 | 40 | 120 | 90 | 70 | 80 | 30 | 110 | 90 | 50 | 70 | 60 |
| BLAST | 130 | 120 | 110 | 90 | 140 | 110 | 100 | 90 | 110 | 120 | 100 | 80 | 120 | 50 |
| CAV | 100 | 100 | 100 | 90 | 110 | 100 | 90 | 90 | 90 | 110 | 100 | 110 | 120 | 80 |
| PRES | 120 | 110 | 100 | 80 | 120 | 100 | 90 | 90 | 80 | 110 | 90 | 90 | 100 | 30 |
| STUN | 110 | 100 | 90 | 80 | 110 | 100 | 70 | 90 | 40 | 100 | 90 | 0 | 0 | 70 |
| CUT | 120 | 110 | 80 | 60 | 150 | 90 | 100 | 80 | 30 | 120 | 90 | 40 | 60 | 40 |
| ACID | 110 | 100 | 90 | 80 | 100 | 80 | 90 | 80 | 120 | 60 | 90 | 100 | 90 | 70 |

How to read them: values move in steps of 10 around 100. Membranes tear,
mineral bodies and machines shrug off most things except blast, core and acid,
stun does nothing to machines and drones, and soldiers always sit close to 100
so that the suit's armour values decide survival.

## 7. Soldier armour

`src/data.rs` `ARMORS`.

| # | Suit | Step | Front | Side | Rear | Under | Class | Weight | Where |
|---|---|---|---|---|---|---|---|---|---|
| 0 | COMBAT UNIFORM | Issue | 8 | 6 | 5 | 2 | 1 Soft | 0 | Land |
| 1 | SPINE CARRIER | Adapted | 46 | 30 | 36 | 20 | 2 Plated | 9 | Land |
| 2 | SEALED FRAME | Derived | 90 | 72 | 64 | 50 | 3 Sealed | 18 | Land |
| 3 | DIVE RIG | Issue | 40 | 28 | 24 | 16 | 2 Plated | 14 | Sea |
| 4 | NACRE DIVE RIG | Adapted | 84 | 60 | 56 | 40 | 3 Sealed | 17 | Sea |
| 5 | DEEP FRAME | Derived | 118 | 88 | 80 | 60 | 3 Sealed | 22 | Sea |
| 6 | TENDER HARNESS | Adapted | 22 | 18 | 14 | 10 | 1 Soft | 4 | Land (freed Tender) |
| 7 | LASH HARNESS | Adapted | 36 | 28 | 24 | 18 | 2 Plated | 7 | Land (freed Lash) |
| 8 | REGENT HARNESS | Derived | 32 | 26 | 22 | 16 | 2 Plated | 6 | Land (freed Regent) |

Land suits are not worn under water and dive suits are not worn on land: a
squad sent under water is put into dive gear with dive weapons on deployment.

## 8. Soldiers

`src/data.rs` `Stats::recruit`, `RANKS`, `evaluate_force_promotions`.

Ranks, lowest first: RECRUIT, PRIVATE, CORPORAL, SERGEANT, LIEUTENANT, CAPTAIN,
MAJOR.

A new recruit rolls:

| Attribute | Range |
|---|---|
| Time units | 48–62 |
| Stamina | 45–75 |
| Health | 32–44 |
| Bravery | 20–70 |
| Reactions | 32–58 |
| Firing accuracy | 38–66 |
| Throwing accuracy | 45–75 |
| Strength | 25–55 |
| Reach skill | 0 |
| Reach strength | 5–95 |

Promotion happens at the monthly review (**under review for 2.0**):

* A Recruit with at least one mission becomes a Private.
* With N living soldiers the force may hold N÷5 Corporals, N÷11 Sergeants,
  N÷23 Lieutenants, N÷30 Captains, and one Major once N reaches 30.
* Open places go to the highest merit: `(missions + kills) × 10` plus the sum
  of TU, health, stamina, reactions, firing, throwing, strength and bravery.

Each soldier also carries a persistent `SoldierHistory` (`missions`, `times_wounded`, `times_panicked`, `friends_lost`, `kills_by_kind`). After a mission, `recovery_days_for_soldier` assigns `1..=21` days of sickbay rest (`ceil(missing_hp / 5) + wounds * 3`, capped at `21`; tuning constants marked to settle) whenever a survivor took health loss or open wounds, and `daily_tick` counts `wounded_days` down to `0` and restores full health.

Ways to lose a soldier alive (`LostKind`, `LostSoldier`, `Game.lost_soldiers`, `Game.story_flags`):

* **Victory:** every non-KIA HEARTH soldier (`hp > 0`, including stun-unconscious soldiers on the secured field) returns to `Game.soldiers`.
* **Withdraw (`WITHDRAW [X]`):** only living, conscious, non-taken HEARTH soldiers standing inside the open Heron/Gannet bay and rear ramp (`x: 2..=8, y: 11..=14`, `obstacle == 0`) evacuate to `Game.soldiers`. Any soldier with `hp > 0` under enemy Reach control moves to `Game.lost_soldiers` as `LostKind::Taken`; any living soldier outside the evac zone or stun-unconscious on the field moves to `Game.lost_soldiers` as `LostKind::LeftBehind`.
* **Defeat without withdrawing:** any HEARTH soldier with `hp > 0` under enemy Reach control moves to `Game.lost_soldiers` as `LostKind::Taken`, and any stun-unconscious soldier (`hp > 0 && stun >= max_hp`) moves to `Game.lost_soldiers` as `LostKind::Abducted` instead of KIA.
* Soldiers moved to `Game.lost_soldiers` are not marked `dead = true`; each entry records `+1` mission and preserves `id`, `name`, `look`, `stats`, `rank`, `missions`, `kills`, `SoldierHistory`, `kind`, and `mission_name`, and counts toward `friends_lost` for the squadmates who returned.

## 9. Morale, panic and leadership

`src/tactical.rs` `team_leadership`, `check_unit_panic`. **Under review for 2.0.**

Leadership is set by the highest rank alive on the side:

| Highest rank | Leadership |
|---|---|
| Recruit, Private | 100 |
| Corporal | 110 |
| Sergeant, Lieutenant | 115 |
| Captain | 125 |
| Major | 150 |

* When a unit dies, each teammate loses about `bravery_mod × 2` morale (at
  least 1). The side that made the kill gains `20 × leadership ÷ 100`.
* Panic check: if morale is below 50 and `rand(100) ≤ 100 − morale × 2`, roll
  `rand(3)`: 0 the unit freezes; 1 or 2 it panics and loses its TU; 3 it goes
  berserk (TU to 0, morale +20).
* **Settled `1.0` fear-of-the-dark & light steadying (`Q70`):** On surface night/storm missions when sky luminance falls below the `FLASH_SUN_DEG` threshold, a soldier with `Fear::Dark` suffers a turn-start fear-of-the-dark morale loss (`FEAR_DARK_MORALE_LOSS = 8`), modified by tiered light steadying (`evaluate_light_steadying`):
  * **Full suppression (`0%` loss / `0` morale lost):** daylight above `FLASH_SUN_DEG`, an active **sky flare**, or standing within `7` squares (`14 m`) with clear LOS of a burning **hand flare**.
  * **Half suppression (`50%` loss / `4` morale lost):** standing in a living HEARTH teammate's active weapon **flashlight** cone (`<= 32 m`) or close spill (`<= 2 m`) with LOS, OR within `6` squares (`12 m`) with LOS of a **burning fire tile** *provided* the unit does **not** fear fire (`unit_fear != Some(Fear::Fire) && !fears_fire`). Units that fear fire receive `0%` steadying reduction from firelight.
  * **Unsteadied darkness (`100%` loss / `8` morale lost):** outside all steadying light (revealing `fear_seen = true` post-battle).

## 10. Reach

Reach is what a Regent does when it reaches into another mind. Until
2026-11-13 the game called it psi. Only the on-screen word changed; the rules
below are the same.

`src/tactical.rs`. Three actions, 25 TU each, against a hostile in sight.
**Under review for 2.0.**

* **READ** shows the target's HP, TU, morale, Reach strength and weapon.
* **ROUT** attacks morale.
* **TAKE** turns the target to your side until the start of the enemy turn.

Attack = `rand(55) + Reach strength × Reach skill ÷ 50 − distance ÷ 2`.

Soldier using Reach on a hostile: defence = target Reach strength + 10 for
ROUT, or + 25 for TAKE, plus a rank bonus (Corporal 10, Sergeant or
Lieutenant 15, Captain 25, Major 40). ROUT succeeds when attack beats defence and drains
`max(attack − defence, 25) + 15` morale, capped at 75, followed by a panic
check. A taken unit loses 30 morale when it is released.

Hostile using Reach on a soldier (only Regent and Deacon have the skill):
defence = Reach strength + 10 + (Reach skill ÷ 5 if skill is above 4). On success
the soldier loses `bravery_mod × 10` morale and takes a panic check. A
successful attempt costs the hostile 25 TU and is its action for the turn.
A failed attempt costs nothing and the hostile goes on to the next step in
section 13.

## 11. Reaction fire

`src/tactical.rs`. **Under review for 2.0.**

* Reaction score = `reactions × current TU ÷ maximum TU`.
* Checked each time a non-buried hostile mover enters a tile (`Side::Player` on `OVERWATCH` reacts to `Side::Alien` and `Side::Wild`; `Side::Alien` on `OVERWATCH` reacts to `Side::Player` and `Side::Wild`; `Side::Wild` and `Side::Civilian` never fire firearm overwatch and `Side::Civilian` movers do not trigger overwatch).
* The highest-scoring opposing reactor on `OVERWATCH` whose score beats the mover's, who can see the mover and has the TU and ammunition for a snap shot, fires one.
* At most 2 reaction shots per step.

## 12. Explosions, smoke, fire and cover

`src/tactical.rs` `explode`, and the smoke and fire tick.

Radius in tiles:

| Kind | Radius |
|---|---|
| Blast | power ÷ 20, between 2.0 and 5.5 |
| Smoke | power ÷ 20, between 2.5 and 6.0 |
| Heat | power ÷ 30, between 2.0 and 5.0 |

Power falls off in a straight line from the centre to the edge.

Hand grenades: FRAG GRENADE power 64 blast; SMOKE GRENADE power 48.

Units in the radius:

* Smoke: stun = a damage roll on half the tile's power.
* Otherwise: damage roll × table percent ÷ 100 − under-armour ÷ 2, at least 1.
  *Known quirk:* blast against units always reads the land table, even under
  water.

Cover in the radius:

| Obstacle | Armour | HP |
|---|---|---|
| High wall | 35 | 80 |
| Low wall | 25 | 60 |
| Tree | 10 | 40 |
| Boulder | 20 | 50 |
| HEARTH craft hull | 15 | 300 |
| Enemy craft hull | 15 | 400 |
| Enemy power plant | 15 | 500 |

Damage to cover = `(tile power − armour) × 2`, at least 15. A high wall at 40
HP or less becomes a low wall; at 0 it is gone and the sightline opens.

Smoke and fire left behind: a smoke burst adds up to 14 smoke per tile, a blast
up to 8, heat up to 12 fire, each scaled by falloff. Smoke is capped at 15 per
tile.

Each turn:

* Fire burns a unit standing in it for `max(2, fire ÷ 2) − under-armour ÷ 3`
  (at least 1) and costs 8 morale. The tile gains 3 smoke and loses 1 fire.
* Smoke and Bloat choking gas (`choke`, `0..=15`) each lose 1 independently; any tile above 3 spreads 1 to each of the 4 neighbouring tiles unless a high wall is in the way. Ordinary smoke grenades and fire smoke keep `choke == 0`.

Sight: about 12 tiles. Trees, high walls, craft hulls and ground 2 or more
levels higher block it. Combined cloud density (`smoke + choke`) adds light cover (`−10`) on any positive square and blocks sight and line of fire once the sum along the line reaches `18`.

**Settled `1.0` dynamic lamp & shadow arbitration (`Q71`):** Out of `24` moving lamps (`gfx::MAX_LAMPS`) and `4` `1024×1024` shadow tiles, the **nearest burning hand flare** (tie-broken deterministically by `(distance_squared, tile_x, tile_y, entity_id)`) claims the **4-way horizontal round shadow budget** (`round = Some(idx)`). Merged **fire-group lamps (`<= 6`)** and **Glow pool lamps (`<= 8`)** remain **strictly unshadowed point lamps** (`round = None` when no hand flare burns), leaving all `4` shadow tiles to weapon flashlight cones whenever no hand flare is burning.

## 13. Enemy behaviour

`src/tactical.rs` `CreatureStatus`, `apply_creature_turn_hook`, `is_spotted_by_kite`, `resolve_bloat_burst`, `spawn_cinders_from_maul`; `src/tactical/actions.rs` `resolve_creature_ai_step`, `resolve_wild_unit_step`, `resolve_eat_corpse`, `resolve_maul_magma_blast`, `update_ai`.

Each unit carries a `CreatureStatus` block (`dazed`, `dazed_turn`, `marked_by_kite`, `melt`, `buried`, `fullness`, `work_turns`, `spike_intact`, `spike_hp`, `growth`, `burst_done`, `consumed`). Package 4b Slice 1 surface species rules:

* **Kite (`kind 1`):** paints the closest visible unclouded `Side::Player` unit (`marked_by_kite = true`, zero dice), then fires a non-lethal daze pulse (`0` HP damage, `status.dazed = 1`, halving TU and suppressing overwatch on the victim's next turn).
* **Lash (`kind 2`):** fires direct-LOS Aimed/Snap shots, or — when direct LOF is blocked — fires an indirect spotted shot (`LASH_SPOTTED_PENALTY = −15`, range `≤ 20` squares) at any target where `is_spotted_by_kite(target)` is true (target unclouded and seen right now by a living `Side::Alien` Kite; killing the Kite or popping smoke/choke breaks the spot immediately).
* **Maul (`kind 3`):** starts with `spike_intact = true`, `spike_hp = 18`, and `64` natural melee; cannot be captured alive (even stun-KO counts as slain Slag/corpse salvage). Rear-arc hits (`location == 3`, minimum `6` spike damage) and explosions deplete `spike_hp`; at `0` the spike shatters and the Maul flips permanently to `Side::Wild`. AI priority: adjacent melee → devour unconsumed organic corpse within `3` squares (`8` TU, `fullness += 1`, eaten stun-KO soldiers become KIA) → magma blast (`range ≤ 7`, `44` `HEAT` blast, `28` TU) → advance. When lethally slain (`hp ≤ 0`) with `fullness ≥ 1`, calves `1` (`fullness ≥ 3` → `2`) living `Side::Wild` Cinders (`tu = 38`).
* **Gorger (`kind 7`):** starts with `buried = true` and `85` natural melee. While buried it cannot be targeted by shots, melee, Reach, or stray rounds; unburies with zero dice when an opposing unit steps within `2` squares, a blast lands within `1` square, a soldier sweeps within `9` squares using `HANDHELD RADAR` (`15` TU), or the Gorger erupts to bite. Killing or knocking out a HEARTH soldier in melee increments `fullness += 1`.
* **Bloat (`kind 9`):** closes on foes and ruptures once (`burst_done = true`) either on lethal death (`hp ≤ 0`, not stun-KO) or adjacent suicide burst, blanketing radius `2.5` squares with `+10..=15` smoke and `+10..=15` choking gas.
* **Cinder (`kind 10`):** always spawns as `Side::Wild` (never Registrar-controlled and never capturable alive), leaves `Tile.fire ≥ 3` as it rolls and fights, is immune to fire tiles alongside Maul, and devours non-Maul organic corpses to grow (`fullness += 1`, `growth += 1`, `+8` max/current HP, `+6` natural melee power while remaining `kind 10`).

Remaining species (`Tender`, `Regent`, `Brooder`, `Lathe`, and all sea species) use the standard turn routine:

1. Reach, if the kind has both Reach strength and Reach skill.
2. Natural melee (`ak.melee`, `CUT`), if `melee > 0` and a foe is within `1.7` tiles.
3. Frag grenade (if carried) or 40% advance up to 3 tiles; else 78% shoot (snap, auto, or aimed).
4. With no target in sight: move up to 4 tiles toward the nearest foe.

The mission is won when every `Side::Alien` hostile is down and lost when every `Side::Player` unit is down.

## 14. Creatures

`src/tactical.rs` `alien_def`. Armour is front / left / right / rear / under.
"Melee" above 25 means the kind fights hand to hand.

Land:

| # | Name | HP | TU | React | Acc | Armour | Class | Reach str | Reach skill | Weapon | Melee | Floats |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | Tender | 24 | 62 | 52 | 45 | 2/2/2/1/0 | 1 | 55 | 0 | ARC STYLUS | 0 | no |
| 1 | Kite | 30 | 66 | 68 | 48 | 5/4/4/3/8 | 4 | 20 | 0 | ARC CUTTER | 0 | yes |
| 2 | Lash | 52 | 48 | 55 | 55 | 16/14/14/12/8 | 5 | 30 | 0 | ARC CUTTER | 0 | no |
| 3 | Maul | 110 | 52 | 50 | 62 | 24/20/20/16/8 | 7 | 25 | 0 | NATURAL WEAPON | 64 | no |
| 4 | Regent | 48 | 60 | 70 | 55 | 30/26/26/22/18 | 6 | 60 | 38 | ARC CUTTER | 0 | no |
| 5 | Brooder | 84 | 96 | 66 | 100 | 30/26/26/22/14 | 9 | 40 | 0 | NATURAL WEAPON | 75 | no |
| 6 | Lathe | 105 | 58 | 58 | 76 | 32/28/28/24/20 | 12 | 95 | 0 | ARC TORCH | 0 | yes |
| 7 | Gorger | 150 | 70 | 55 | 95 | 26/24/24/20/6 | 10 | 15 | 0 | NATURAL WEAPON | 85 | no |
| 8 | Trestle *(reserved, not spawned)* | 115 | 50 | 52 | 78 | 120/100/100/70/60 | 11 | 95 | 0 | ARC TORCH | 0 | no |
| 9 | Bloat | 60 | 64 | 38 | 60 | 14/14/14/14/14 | 4 | 35 | 0 | ARC STYLUS | 0 | yes |
| 10 | Cinder *(spawns `Side::Wild`)* | 34 + 4×tier | 76 | 58 | 62 | 22/20/20/18/12 | 6 | 80 | 0 | NATURAL WEAPON | 46 | no |

Sea:

| # | Name | HP | TU | React | Acc | Armour | Class | Reach str | Reach skill | Weapon | Melee | Floats |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | Fathom | 38 | 50 | 50 | 50 | 8/6/6/4/2 | 1 | 25 | 0 | PRESSURE AWL | 0 | no |
| 1 | Wader | 46 | 60 | 52 | 54 | 14/10/10/8/6 | 5 | 20 | 0 | PRESSURE BORE | 0 | no |
| 2 | Mantle | 98 | 54 | 48 | 66 | 30/24/24/18/10 | 7 | 35 | 0 | PRESSURE RAM | 0 | no |
| 3 | Deacon | 70 | 62 | 72 | 60 | 22/20/20/18/12 | 6 | 55 | 42 | PRESSURE BORE | 0 | no |
| 4 | Bell | 90 | 44 | 40 | 90 | 70/60/60/50/20 | 13 | 70 | 0 | NATURAL WEAPON (DEEP) | 80 | no |
| 5 | Silt | 30 | 72 | 60 | 85 | 6/5/5/4/10 | 9 | 30 | 0 | NATURAL WEAPON (DEEP) | 65 | no |
| 6 | Lamp | 100 | 66 | 48 | 82 | 28/22/22/18/12 | 12 | 95 | 0 | PRESSURE RAM | 0 | yes |
| 7 | Wreath | 78 | 88 | 74 | 95 | 18/16/16/14/10 | 4 | 85 | 0 | NATURAL WEAPON (DEEP) | 85 | yes |
| 8 | Hulk | 165 | 58 | 50 | 88 | 80/70/70/60/12 | 10 | 90 | 0 | PRESSURE RAM | 0 | no |

Which kinds appear depends on how far the campaign has gone
(`src/main.rs` `roll_alien`). Cinder is in no spawn pool yet.

The land table keeps fixed kind indices `0..=10`: land kind `8` (`Trestle`) is removed from `roll_alien` spawn pools and kept only as a reserved row (along with `SURFACE_ITEMS` slots `58` and `69`) so no fixed index shifts. Maul, Kite, Lash, Bloat, Cinder, and Gorger run their Package 4b Slice 1 tactical rules (section 13); Brooder and Lathe await Package 4b Slice 2. See section 26.

**Settled `1.0` `kind = 11` Human Worker casualty & debrief routing (`Q72`):** Surface `kind = 11` (`Human Worker`, `Package 7b`) represents early unarmed clingers and late armed civilian-disguised batches. Fallen or stunned `kind = 11` human workers grant **no warehouse specimen item (`None`)** in either `corpse_item_name` or `captive_item_name` (preventing fixed-order `SURFACE_ITEMS` slot collisions with `61 LIVE TENDER` and `72 SPINE`, and yielding zero organic Spine salvage), routing instead to `lost_soldiers` (`worker_stunned_recovery`) and post-mission debrief worker tallies (`workers_stunned`, `workers_killed`).

## 15. Weapons

`src/data.rs` `SURFACE_ITEMS`, `WATER_ITEMS` and the weapon list in
`GameData::load`. Accuracy and TU% come from the weapon; damage, type and
magazine size come from its ammunition when it has any. A dash in a mode
column means the mode does not exist; a dash under Clip means the weapon does
not use magazines.

Land:

| Weapon | Step | Dmg | Type | Acc auto/snap/aimed | TU% auto/snap/aimed | Clip | Wt | Ammunition |
|---|---|---|---|---|---|---|---|---|
| SERVICE PISTOL | Issue | 22 | KIN | —/58/74 | —/16/28 | 15 | 3 | 9MM MAGAZINE |
| SERVICE RIFLE | Issue | 27 | KIN | 42/65/100 | 40/22/65 | 30 | 5 | 5.56 MAGAZINE |
| HEAVY RIFLE | Issue | 62 | KIN | —/55/115 | —/34/78 | 10 | 15 | .50 MAGAZINE |
| MACHINE GUN | Issue | 34 | KIN | 48/52/78 | 38/30/72 | 50 | 14 | 7.62 BELT |
| AT LAUNCHER | Issue | 90 | BLAST | —/50/108 | —/42/74 | 1 | 10 | HE ROCKET |
| CORED PISTOL | Adapted | 42 | CORE | 30/62/82 | 26/18/46 | — | 3 | none |
| CORED RIFLE | Adapted | 56 | CORE | 44/64/98 | 32/24/52 | — | 5 | none |
| CORED HEAVY GUN | Adapted | 78 | CORE | —/48/88 | —/32/72 | — | 12 | none |
| ARC STYLUS | enemy tool | 48 | ARC | 45/62/82 | 28/20/48 | 24 | 3 | STYLUS CELL |
| ARC CUTTER | enemy tool | 72 | ARC | 52/78/96 | 34/28/58 | 30 | 7 | CUTTER CELL |
| ARC TORCH | enemy tool | 104 | ARC | 46/70/108 | 36/30/62 | 36 | 11 | TORCH CELL |
| FRAG GRENADE | Issue | 64 | BLAST | —/65/85 | —/24/50 | — | 1 | — |
| DEMO CHARGE | Issue | 105 | BLAST | —/55/75 | —/30/55 | — | 3 | — |
| STUN BATON | Issue | 60 | STUN | —/100/— | —/28/— | — | 2 | — |
| NATURAL WEAPON | creatures only | 58 | CUT | —/90/— | —/22/— | — | 0 | — |

Sea:

| Weapon | Step | Dmg | Type | Acc auto/snap/aimed | TU% auto/snap/aimed | Clip | Wt | Ammunition |
|---|---|---|---|---|---|---|---|---|
| DIVE PISTOL | Issue | 20 | KIN | —/54/70 | —/17/30 | 5 | 3 | PISTOL BOLTS |
| DIVE RIFLE | Issue | 30 | KIN | 36/58/92 | 38/24/66 | 26 | 6 | RIFLE BOLTS |
| HEAVY DIVE RIFLE | Issue | 54 | KIN | —/52/105 | —/35/76 | 8 | 14 | HEAVY BOLTS |
| DIVE MG | Issue | 36 | KIN | 44/48/72 | 40/30/70 | 40 | 15 | BOLT BELT |
| TORPEDO TUBE | Issue | 96 | BLAST | —/48/100 | —/44/76 | 1 | 12 | MINI TORPEDO |
| DIVE CHARGE | Issue | 70 | BLAST | —/60/80 | —/26/52 | — | 2 | — |
| STUN PROD | Issue | 66 | STUN | —/100/— | —/30/— | — | 2 | — |
| DIVE KNIFE | Issue | 24 | CUT | —/110/— | —/14/— | — | 1 | — |
| CAV PISTOL | Adapted | 44 | CAV | 28/60/80 | 28/19/44 | 12 | 4 | CAV PISTOL MAG |
| CAV RIFLE | Adapted | 60 | CAV | 40/62/96 | 34/25/54 | 18 | 7 | CAV RIFLE MAG |
| CAV HEAVY GUN | Adapted | 82 | CAV | —/46/90 | —/33/74 | 10 | 15 | CAV HEAVY MAG |
| PRESSURE AWL | enemy tool | 50 | PRES | —/60/84 | —/21/50 | 20 | 3 | AWL CHARGE |
| PRESSURE BORE | enemy tool | 76 | PRES | 40/74/98 | 36/29/60 | 24 | 8 | BORE CHARGE |
| PRESSURE RAM | enemy tool | 112 | PRES | —/66/104 | —/32/64 | 16 | 12 | RAM CHARGE |
| SNARE PROJECTOR | Adapted | 90 | STUN | —/55/95 | —/40/70 | 1 | 11 | SNARE CHARGE |
| IMPLOSION POD | Derived | 100 | BLAST | —/62/82 | —/26/52 | — | 2 | — |
| NATURAL WEAPON (DEEP) | creatures only | 62 | CUT | —/90/— | —/22/— | — | 0 | — |

Weight is the weapon plus one load of ammunition.

Other field items: SMOKE GRENADE (power 48), TRAUMA KIT (treat wound: +12 HP
and one wound closed; adrenaline: clears stun; analgesic: +25 morale), HANDHELD RADAR and HANDHELD SONAR (`C` / `SCAN [C]`, `15` TU: unburies any buried creature within `9` squares and reveals its square with zero dice rolls), plus TRIP MINE (stocked; field rule not built yet).

## 16. Situation map and contacts

`src/main.rs`.

* A new contact appears every 600–1,600 game minutes.
* A site that is not answered before it expires costs 30 score.
* Enemy craft classes: SPORE (light scout), BURR (collector), THORN (city
  raider), RHIZOME (undersea runner), TAPROOT (capital craft).
* Research THE FARSIDE SIGNAL (still `SEED_LOCATION` inside the code) puts
  the lunar far side assault on the map; VERITY DEEP puts the Verity Deep
  assault on the map. The first needs an
  Albatross, the second an Emperor.

Score:

| Event | Score |
|---|---|
| Mission won | +100, +20 per hostile down, −15 per soldier lost |
| Mission lost | −60 |
| Site went cold | −30 |
| Live study completed | +150 |

## 17. Interception

`src/dogfight.rs`. Real time. Distances are in km.

| Key | Stance | Holds at | Fires |
|---|---|---|---|
| 1 | SHADOW | 65 | no |
| 2 | LONG SHOT | longest weapon range (60 at most) | yes |
| 3 | PRESS | 22 | yes |
| 4 | CLOSE IN | 7.5 | yes |
| Esc | BREAK OFF | opens to 85; contact is broken at 75 | no |

Closing speed scales with the craft's speed ÷ 2000, between 0.6 and 2.5.

Our shot: `half = accuracy ÷ 2`; effective accuracy =
`half + (half ÷ divisor) × 3`, clamped 5–100, where the divisor is 4 for LONG
SHOT, 3 for PRESS and 2 for CLOSE IN. It hits if `rand(100)` is below that.
Damage = `(rand(damage) + damage) ÷ 2`, at least 1. A contact brought to 0 by
a single hit of 140 or more breaks up and leaves nothing; otherwise it comes
down and a crash site is marked.

Their shot hits when `rand(100) > 40`, for `rand(damage)`, at least 10.

Reload time by weapon group, in seconds: gun pod and bolt cannon 0.35; cored
lance and cav cannon 1.8; arc and pressure projectors 2.0; short-range missile
and light torpedo 2.6; long-range missile and heavy torpedo 3.4; breachers 4.0.

Enemy craft:

| Class | Hull | Range | Damage | Accuracy | Weapon | Reload | Speed |
|---|---|---|---|---|---|---|---|
| SPORE | 110 | 14 | 22 | 50 | ARC NEEDLE | 2.4 | 3000 |
| BURR | 460 | 22 | 46 | 60 | ARC LANCE | 2.1 | 2600 |
| THORN | 1100 | 32 | 80 | 68 | ARC VOLLEY | 1.9 | 3600 |
| RHIZOME | 600 | 25 | 55 | 62 | PRESSURE LANCE | 2.1 | 3200 |
| TAPROOT | 2600 | 42 | 130 | 76 | MAIN DISCHARGE | 1.6 | 4400 |

Craft weapons (`src/data.rs` `CRAFT_WEAPONS`). Ammo "∞" means it does not run out.

| Weapon | Where | Step | Range | Damage | Accuracy | Ammo | Cost |
|---|---|---|---|---|---|---|---|
| SHORT-RANGE MISSILE | Land | Issue | 28 | 65 | 72 | 6 | $18,000 |
| LONG-RANGE MISSILE | Land | Issue | 58 | 95 | 78 | 4 | $24,000 |
| GUN POD (20MM) | Land | Issue | 9 | 12 | 30 | 250 | $11,000 |
| CORED LANCE | Land | Adapted | 24 | 75 | 40 | ∞ | $170,000 |
| ARC PROJECTOR | Land | enemy tool | 48 | 130 | 82 | 80 | $240,000 |
| BREACHER MISSILE | Land | Derived | 62 | 215 | 95 | 2 | $310,000 |
| LIGHT TORPEDO | Sea | Issue | 30 | 62 | 68 | 8 | $17,000 |
| HEAVY TORPEDO | Sea | Issue | 52 | 105 | 76 | 4 | $25,000 |
| BOLT CANNON | Sea | Issue | 7 | 14 | 28 | 240 | $12,000 |
| CAV CANNON | Sea | Adapted | 22 | 85 | 42 | 60 | $175,000 |
| PRESSURE PROJECTOR | Sea | enemy tool | 50 | 140 | 80 | 90 | $250,000 |
| BREACHER TORPEDO | Sea | Derived | 58 | 205 | 94 | 2 | $320,000 |

## 18. Craft

`src/data.rs` `CRAFT_CATALOG`. Land craft are named for land birds, sea craft
for diving seabirds.

| Craft | Where | Step | Speed | Fuel | Fuel type | Seats | Mounts | Hull | Cost | Upkeep / month |
|---|---|---|---|---|---|---|---|---|---|---|
| HERON | Land | Issue | 700 | 1600 | JET FUEL | 12 | 0 | 140 | $550,000 | $36,000 |
| SWIFT | Land | Issue | 1900 | 900 | JET FUEL | 0 | 2 | 110 | $650,000 | $12,000 |
| PEREGRINE | Land | Adapted | 3800 | 24 | GLOW | 0 | 2 | 240 | $1,300,000 | $18,000 |
| IBIS | Land | Adapted | 2900 | 32 | GLOW | 10 | 1 | 280 | $1,500,000 | $24,000 |
| ALBATROSS | Land | Derived | 5000 | 64 | GLOW | 20 | 2 | 480 | $2,800,000 | $34,000 |
| GANNET | Sea | Issue | 720 | 1500 | DIESEL-ELECTRIC | 12 | 0 | 150 | $550,000 | $36,000 |
| SKUA | Sea | Issue | 2200 | 850 | DIESEL-ELECTRIC | 0 | 2 | 125 | $650,000 | $12,000 |
| CORMORANT | Sea | Adapted | 4100 | 28 | LIVE BRINE | 0 | 2 | 260 | $1,400,000 | $18,000 |
| RAZORBILL | Sea | Adapted | 3600 | 40 | LIVE BRINE | 10 | 1 | 320 | $1,600,000 | $24,000 |
| EMPEROR | Sea | Derived | 5000 | 64 | LIVE BRINE | 20 | 2 | 520 | $2,900,000 | $38,000 |

The HERON is a twin-rotor transport helicopter with a rear ramp, and the
SWIFT is a jet fighter: ordinary present-day types, our own designs. The
ALBATROSS is the only craft that can reach the far side of the Moon.

A LANDFALL campaign starts with SWIFT-1 (short-range and long-range missiles)
and HERON-1. An UNDERTOW campaign starts with SKUA-1 (light and heavy
torpedoes) and GANNET-1.

## 19. Bases

`src/data.rs` `FACILITY_CATALOG`. A base is a 6×6 grid. Every module must
connect back to the entry, which cannot be dismantled.

| Module (land / sea) | Step | Cost | Build days | Upkeep / month | Gives |
|---|---|---|---|---|---|
| ENTRY SHAFT / MOON POOL | Issue | $250,000 | 2 | $5,000 | Way in and out |
| BARRACKS / BERTHING | Issue | $350,000 | 14 | $8,000 | Room for 48 people |
| RESEARCH LAB / WET LAB | Issue | $700,000 | 28 | $28,000 | 40 scientists |
| MACHINE SHOP | Issue | $750,000 | 28 | $32,000 | 40 engineers |
| SEARCH RADAR / SEARCH SONAR | Issue | $450,000 | 14 | $9,000 | Detection to 750 nm |
| LONG-RANGE RADAR / TOWED ARRAY | Issue | $850,000 | 21 | $17,000 | Detection to 1,500 nm |
| SAM BATTERY / TORPEDO BATTERY | Issue | $250,000 | 14 | $6,000 | Defence 450 |
| SUPPLY BAY | Issue | $200,000 | 7 | $4,000 | 60 units of storage |
| HOLDING BLOCK / HOLDING TANK | Issue | $450,000 | 21 | $14,000 | 8 live captives |
| CORED BATTERY / CAV BATTERY | Adapted | $450,000 | 21 | $9,000 | Defence 650 |
| ARC BATTERY / PRESSURE BATTERY | enemy tool | $650,000 | 28 | $13,000 | Defence 950 |
| BREACHER BATTERY | Derived | $900,000 | 35 | $18,000 | Defence 1300 |
| FARADAY SCREEN / BAFFLE SCREEN | Adapted | $1,100,000 | 35 | $16,000 | Defence 350 |
| REACH DAMPER | Adapted | $1,250,000 | 35 | $18,000 | Hides the base from scouts |
| REACH WING | Adapted | $800,000 | 21 | $16,000 | Reach testing and training |
| SIGINT STATION | Adapted | $1,500,000 | 28 | $32,000 | Detection to 2,600 nm with class, crew and heading |
| HANGAR / WET DOCK | Issue | $250,000 | 21 | $22,000 | One craft; takes 2×2 |

Live captives beyond holding capacity (8 per finished holding module,
`src/main.rs` `holding_cap`) are lost.

## 20. Materials

| Material | Short | Campaign | What it is |
|---|---|---|---|
| SPINE | SPINE | LANDFALL | The printed frame under every creature and hull, cut from wrecks and bodies |
| GLOW | GLOW | LANDFALL | The glowing charged fluid the frame runs on |
| NACRE PLATE | NACRE | UNDERTOW | The layered shell sea-going builds grow |
| LIVE BRINE | BRINE | UNDERTOW | Their power fluid; live only while cold and dark |

On land the structure material is SPINE and the power material is GLOW. Cored
weapons are filled with Glow, and Adapted and Derived craft burn it as fuel.

A campaign starts with 30 structure material and 15 power material. A won
mission brings back 25 structure and 10 power material, plus enemy tools and
bodies. (**Counts under review for 2.0.**) These are flat amounts today. The
decided rule, not built yet, is that loot comes from the battlefield (section
26). Full stores names for the materials are in `docs/NAMES.md` section 5.

## 21. Research

`src/data.rs` `RESEARCH_SURFACE`, `RESEARCH_WATER`. Each scientist on a topic
adds 24 points per day.

LANDFALL:

| Topic | Points | Needs | Opens |
|---|---|---|---|
| CORED WEAPONS | 140 | — | Cored pistol, rifle, heavy gun topics |
| CORED PISTOL | 90 | Cored Weapons | Cored Pistol |
| CORED RIFLE | 180 | Cored Weapons | Cored Rifle |
| CORED HEAVY GUN | 240 | Cored Weapons | Cored Heavy Gun |
| CORED LANCE | 320 | Cored Heavy Gun | Aircraft weapon: Cored Lance |
| SPINE | 220 | — | Spine Carrier, enemy craft studies |
| SPINE CARRIER | 160 | Spine | Spine Carrier |
| SEALED FRAME | 320 | Spine Carrier, Glow | Sealed Frame |
| ARC TOOLS | 380 | — | Arc Stylus, Arc Cutter, Arc Torch |
| GLOW | 260 | — | Sealed Frame, enemy power plant |
| ENEMY POWER PLANT | 340 | Glow | Enemy airframe |
| ENEMY GUIDANCE | 310 | Spine | SIGINT Station, enemy airframe |
| ENEMY AIRFRAME | 440 | Enemy Power Plant, Enemy Guidance | Peregrine |
| SIGINT STATION | 420 | Enemy Guidance | SIGINT Station module |
| REACH STUDIES | 360 | — | Reach Wing module |
| THE FARSIDE SIGNAL | 520 | Enemy Airframe | Far side of the Moon objective, Albatross |
| LIVE STUDY: TENDER | 140 | a live Tender | Tender file |
| LIVE STUDY: LASH | 170 | a live Lash | Lash file |
| LIVE STUDY: MAUL | 190 | a live Maul | Maul file |
| LIVE STUDY: REGENT | 310 | a live Regent | Regent file |

UNDERTOW:

| Topic | Points | Needs | Opens |
|---|---|---|---|
| NACRE PLATE | 230 | — | Nacre Dive Rig, enemy sea guidance |
| NACRE DIVE RIG | 190 | Nacre | Nacre Dive Rig |
| DEEP FRAME | 330 | Nacre Dive Rig, Live Brine | Deep Frame |
| DEEP FRAME THRUST PACK | 410 | Deep Frame, Enemy Sea Guidance | Deep Frame Thrust Pack |
| CAV WEAPONS | 170 | — | Cav pistol, rifle, heavy gun |
| CAV RIFLE | 140 | Cav Weapons | Cav Rifle |
| CAV HEAVY GUN | 230 | Cav Weapons | Cav Heavy Gun |
| PRESSURE TOOLS | 400 | — | Pressure Awl, Bore, Ram |
| LIVE BRINE | 260 | — | Deep Frame, brine drive |
| ENEMY SEA GUIDANCE | 310 | Nacre | SIGINT Station, enemy pressure hull |
| BRINE DRIVE | 370 | Live Brine | Enemy pressure hull |
| ENEMY PRESSURE HULL | 470 | Brine Drive, Enemy Sea Guidance | Cormorant |
| SIGINT STATION | 420 | Enemy Sea Guidance | SIGINT Station module |
| REACH STUDIES | 370 | — | Reach Wing module |
| THE ROOT SIGNAL | 460 | Enemy Pressure Hull | Verity Deep study |
| VERITY DEEP | 560 | The Root Signal, Enemy Pressure Hull | Verity Deep objective, Emperor |
| LIVE STUDY: FATHOM | 150 | a live Fathom | Fathom file |
| LIVE STUDY: WADER | 170 | a live Wader | Wader file |
| LIVE STUDY: MANTLE | 230 | a live Mantle | Mantle file |
| LIVE STUDY: DEACON | 330 | a live Deacon | Deacon file |

A live study uses up the captive and removes it from `Base.captured_aliens`, freeing its holding cell.

## 22. Workshop

`src/data.rs` `WORKSHOP_BLUEPRINTS`. Each engineer on a job adds 24 hours per
day. "Structure" and "power" are the campaign's two materials.

| Blueprint | Campaign | Needs research | Engineer hours | Cost | Structure | Power |
|---|---|---|---|---|---|---|
| SPINE CARRIER | LANDFALL | Spine Carrier | 700 | $20,000 | 4 | 0 |
| SEALED FRAME | LANDFALL | Sealed Frame | 1,100 | $48,000 | 6 | 4 |
| CORED PISTOL | LANDFALL | Cored Pistol | 250 | $9,000 | 1 | 0 |
| CORED RIFLE | LANDFALL | Cored Rifle | 450 | $18,000 | 2 | 0 |
| CORED HEAVY GUN | LANDFALL | Cored Heavy Gun | 750 | $36,000 | 4 | 0 |
| CORED LANCE | LANDFALL | Cored Lance | 1,100 | $170,000 | 6 | 0 |
| PEREGRINE INTERCEPTOR | LANDFALL | Enemy Airframe | 4,200 | $1,300,000 | 22 | 14 |
| ALBATROSS TRANSPORT | LANDFALL | The Farside Signal | 8,500 | $2,800,000 | 42 | 32 |
| NACRE DIVE RIG | UNDERTOW | Nacre Dive Rig | 750 | $22,000 | 4 | 0 |
| DEEP FRAME | UNDERTOW | Deep Frame | 1,150 | $50,000 | 6 | 4 |
| DEEP FRAME THRUST PACK | UNDERTOW | Deep Frame Thrust Pack | 1,500 | $62,000 | 8 | 7 |
| CAV RIFLE | UNDERTOW | Cav Rifle | 450 | $19,000 | 2 | 0 |
| CORMORANT ATTACK SUB | UNDERTOW | Enemy Pressure Hull | 4,400 | $1,400,000 | 24 | 14 |
| EMPEROR TRANSPORT SUB | UNDERTOW | Verity Deep | 9,200 | $2,900,000 | 46 | 36 |

## 23. Money

`src/main.rs` `monthly_tick`; `src/base.rs` market and sale lists.
**The funding rules are under review for 2.0.**

* Starting fund: $6,000,000.
* Hiring: soldier $40,000, scientist $60,000, engineer $50,000.
* Monthly salaries: soldier $20,000, scientist $30,000, engineer $25,000.
* Monthly upkeep: every module and every craft, from the tables above.

Each month, for each funding state or group:

* If HEARTH activity there beat alien activity by more than 30, or
  satisfaction is 80 or more: funding rises by 5–21%, satisfaction +8,
  panic −15.
* If alien activity led by more than 30, or panic is above 50: funding falls by
  5–21%, satisfaction −15, panic +18.
* Otherwise no change. Funding never drops below $40,000 while the member
  stays.
* A member with satisfaction below 15 and panic of 70 or more signs SEPARATE
  TERMS, recording `-old_funding` as that month's `last_delta` before zeroing funding (`0` thereafter).

Assembly rating from the running score: above 500 EXCELLENT, above 0 GOOD,
above −300 SATISFACTORY, above −600 POOR, otherwise TERRIBLE. Debt beyond
$1,000,000 draws a deficit notice.

Market prices:

| Item | Price |
|---|---|
| SERVICE RIFLE | $2,600 |
| 5.56 MAGAZINE | $300 |
| HEAVY RIFLE | $7,200 |
| DIVE RIFLE | $2,900 |
| RIFLE BOLTS | $340 |
| HEAVY DIVE RIFLE | $7,600 |
| FRAG GRENADE | $250 |
| DIVE CHARGE | $280 |
| TRAUMA KIT | $800 |
| HANDHELD RADAR / HANDHELD SONAR | $1,500 |
| SWIFT INTERCEPTOR / SKUA ATTACK SUB | $650,000 |
| HERON TRANSPORT / GANNET TRANSPORT SUB | $550,000 |

Sale prices:

| Item | Price |
|---|---|
| SPINE | $6,000 |
| GLOW | $5,500 |
| NACRE PLATE | $7,000 |
| LIVE BRINE | $6,500 |
| LIVE ALIEN CAPTIVE | $45,000 |
| ARC TORCH | $160,000 |
| ARC CUTTER | $115,000 |
| CUTTER CELL | $8,000 |
| PRESSURE RAM | $175,000 |
| PRESSURE BORE | $130,000 |
| ALIEN CORPSE | $18,000 |
| SERVICE RIFLE | $1,300 |
| DIVE RIFLE | $1,450 |
| Anything else | $700 |

## 24. Sea-lane groups

The 13 funding members of UNDERTOW: North Atlantic Compact, European Shelf
Group, East Asia Sea Lanes, Coral Sea Group, South Atlantic Compact, Gulf of
Guinea Group, Arabian Sea Group, Red Sea Authority, North Pacific Compact,
Nordic and Baltic Group, Arctic Route Authority, Tasman Group, Caribbean and
Canal Authority. The 16 Charter states of LANDFALL are real countries.

## 25. Known quirks in 0.9

* A melee creature's adjacent strike deals weapon 0's damage, not its own.
* Blast against units always reads the land damage table.
* The weapon panel shows a fallback ammunition label for weapons that use none.
* The Moon is not drawn; the LANDFALL finale marker sits on Earth, and the
  finale is fought as an ordinary battle.

## 26. Decided, not yet in the rules

Decided with the user in `docs/LORE.md` on 2026-11-13. None of this runs in
the game yet. The build order is the game systems track in `docs/ROADMAP.md`.

* **Materials.** A third land material, SLAG, from Maul remains. Glow is
  collected from the pools the Brooder's fluid leaves. Spine is cut from
  wrecks and bodies.
* **Weapons.** Two more starting weapons for close range: SHOTGUN and KNIFE.
* **Base modules.** MESS HALL, SCRUB ROOM and REFUGEE QUARTERS.
* **Creatures.**
  * The Trestle is removed from land spawn pools (Package 1b built: land kind `8` and item slots `58`/`69` remain reserved in place). Its job is folded into the Brooder.
  * Maul: an animal with no weapon. It blasts magma, eats bodies and dropped
    kit, and its corpse gives more SLAG the fuller it was. A Registrar
    control spike sits in its core. Destroy the spike and the Maul turns
    wild and attacks whoever is nearest, the enemy included.
  * Brooder (the taker): a hovering machine that spits glowing fluid. One
    hit melts a civilian; a soldier's armour takes several. It leaves pools
    that hurt.
  * Lathe (the builder): repairs machines, makes cover and can build one new
    Brooder. Both machines are heavily armoured while moving and exposed
    while working.
  * Kite: marks a soldier for the Lash, and its shot dazes (half TU and no
    reaction fire for one turn).
  * Bloat: bursts into a cloud that blocks sight and chokes.
  * Cinder: the Maul's young. Wild: nothing controls it, and it eats the
    enemy's dead as readily as ours. Sets fires, eats and grows bigger and
    stronger. It becomes a full Maul only between battles, never during one.
  * Gorger: a buried ambusher. Its meat feeds refugees. A buried one shows
    shifting ground and dust that a careful soldier can spot from a few
    tiles away. The HANDHELD RADAR finds one reliably.
* **Soldiers.** Each recruit has one strength and one fear, hidden until
  something in battle shows it.
  * The eight strengths are BRAVE, COLD, EMPATH, PROTECTIVE, RECKLESS,
    STEADY, SUPERSTITIOUS and LONER. Each has a built-in catch.
  * The fears are the dark, fire, tight spaces, the Glow, water and sharks.
    A fear only bites where the thing is present. Water and sharks do
    nothing on land.
  * More traits are earned in service.
  * Portraits have six stages, from new recruit to the thousand-yard stare,
    plus marks from events: scars from wounds, and changes that come with
    earned traits.
* **The soldier pool.** A page reached from the starting screen where the
  player makes soldiers once (name, look and 3D head slider values — no picture is stored). They are mixed at
  random into the recruits of every later campaign. A "start with me" tick
  guarantees a place in the starting squad. Strength and fear are dealt
  fresh each campaign and hidden like anyone else's. Pool names and slider values
  stay on the player's machine and are never put in the public repository.
* **Refugees.** Freed Regents, Tenders and Lashes can serve as soldiers.
  Once freed they are clean: no relapse, and no added infection risk.
  * Regent: uses Reach. Cannot use human weapons.
  * Tender: small and frail. A scout that senses Reach and enemy machines.
  * Lash: the best marksman the player can have. Its first shot at any
    target costs extra time.
  * None can wear human armour. The workshop makes each kind its own
    harness.
* **Mess hall and hunger.** Soldiers must be fed. Gorger corpses stock the
  mess for refugees. Unfed soldiers lose morale and recover more slowly.
  Unfed refugees weaken, then leave. Nobody starves to death on screen.
* **Infection tax and scrubbing.** Alien-derived equipment raises a risk
  inside the base; scrubbing lowers it and never brings it to zero.
  * Low risk brings sabotage: a module goes dark, research is lost, or a
    craft is grounded.
  * High risk brings a battle that starts inside the base with no warning.
  * The SCRUB ROOM pushes the risk back down.
* **The human worker.** It first appears after the Registrar has read one of
  the player's soldiers. Early batches carry no weapon: they run at the
  squad, cling and call out in broken recorded lines ("duck calls"). Late
  batches hide among civilians, speak clearly and use human weapons.
* **Signpost missions.** Fixed story moments set off by what the player has
  done. Five so far: THE SAME FACE, FIRST WORDS, THE SPLIT VOTE, ROLL CALL
  and THE OPEN DOOR.
* **The Moon finale.** Low gravity, ground made from real lunar surface maps,
  a fight on the dark side lit by the enemy's own lights, and an ending
  decided by the freed Tenders' vote. There is no pass mark: every living
  freed Tender brought to the Moon weakens the Seed's defences.
* **Numbers.** None of the figures for the above are set. They are set by
  playing once the systems exist.
* **Multiplayer.** A player who loses may join the Registrar's side or be
  wiped out.


## 27. Settled & Active Rules Added in Waves 23–32

- **Brooder (`kind = 5`, `src/machines_and_footprints.rs`):** 4 forms (`Travel`, `Scout`, `Spit`, `MeltCorpse`); exposed core imposes `-12` directional armor while `work_turns > 0`; spits `1.6 m` Glow pool (`20 TU`, range `8` sq, `+2` melt) or melts corpse within `2` sq into `2.4 m` Glow pool (`16 TU`, `5` turns). `Fear::Glow` inflicts `-18` morale within `10` sq LOS of a Glow pool or melting unit.
- **Lathe (`kind = 6`, `src/machines_and_footprints.rs`):** 4 forms (`Travel`, `Repair`, `MakeCover`, `BuildTaker`); exposed core sphere imposes `-14` directional armor while `work_turns > 0`; repairs damaged machines / restores broken Maul control spikes (`18 TU`, `+20 HP`), prints `60 HP` stone-block cover (`22 TU`), and fabricates a fresh `Brooder` (`alien_def` `kind = 5`) every `3`rd work turn.
- **Step B `2.0 m` multi-square footprints (`src/machines_and_footprints.rs`, `src/tactical.rs`):** Surface Lash `1x2`, Maul `2x2`, working Lathe `2x2`, surfaced/dead Gorger `1x5` (`1x1` while buried), Brooder `1x1`, underwater always `1x1`. Full footprint validation in `can_step_between_for` / `path_to` / `path_toward` / `reachable` with self-footprint exclusion, `u64`-bitset friendly-cover deduplication, single-hit `min_explosion_distance_to_unit`, and single-tick `hottest_fire_under_unit`.
- **Indoor `BaseDefense` & surface place recipes (`src/base_interior.rs`, `src/map_recipes.rs`):** `6x6` facility grid converts to a `26x26` indoor battlefield (`4x4` rooms, `8x8` Hangar, `2`-tile doorways, BFS spine, breach spawns in `Machine Shop` & `Supply Bay`, `suppress_landing_craft = true`). Surface raids stamp `RoadsideFuelStation`, `Farmstead`, `ResearchOutpost`, or `TownCrossroads`; `damage_obstacle` drives `breakable::step_breakable_damage` with `OnBreak::Burn` and iterative `OnBreak::Explode` chains (`max_depth = 4`).
- **Freed alien refugees (`src/refugees.rs`):** After researching `CONTROL_REMOVAL` (`260` pts, prereqs `STUDY_TENDER` + `LATTICE`), unstudied `Tender`, `Lash`, and `Regent` captives can be freed in `HoldingBlock` up to `RefugeeQuarters` berth capacity. `Regent` carries `NO_WEAPON_SLOT` (`psi_strength = 60, psi_skill = 38`, Reach-only), `Tender` senses Reach-capable and machine hostiles (`kind 4..=6`) within `10` sq through walls, and `Lash` pays `+12 TU` pardon on its first shot against each distinct target.
- **26-slider character heads & `SaveEnvelope` `roster_meta` (`src/head_sliders.rs`, `src/saves.rs`):** 26 morph sliders match `source_assets/blender/soldier/head/sliders.json` 1-to-1, persist in external OS `pool.json` and `SaveEnvelope` `payload.roster_meta` (`species` + `face_sliders`, zero stored photos), and grant `2` starting points toward a Pool operative's favoured ribbon (`favoured_ribbon_head_start`).
- **Five signposts & Batch `1..=3` Human Workers (`src/signposts.rs`, `src/worker_voice_and_ui.rs`):** `FIRST WORDS`, `THE SPLIT VOTE`, `THE SAME FACE` (respecting Soldier Pool face privacy via `is_pool_private`), `ROLL CALL` (`MissionGoal::Rescue { min_saved: 3 }`), and `THE OPEN DOOR`. Batch `1..=2` workers rush and cling (`WORKER_BREAK_FREE_TU = 14`); Batch `3` workers wear civilian disguise until attacking or revealed within `10` sq LOS by `Strength::Empath`; `[V]` orders visible civilians toward the craft (`ORDER_CIVILIAN_TO_CRAFT_TU = 8`).
- **Lunar Far-Side finale (`src/moon.rs`):** Requires `SEED_LOCATION` research (no unresearched 8-win shortcut); `26x26` far-side crater with `4` destructible `obstacle = 13` core pylons at `(10,13), (16,13), (13,10), (13,16)`, `LUNAR_CLIMB_TU_COST = 2`, no-pass-mark `lunar_seed_force_for_tenders` (`16` tier-`6` down to `7` tier-`4`), and once-per-turn 2-turn core Tender override vote in `resolve_turn_start(Side::Player)`.
- **Active citation perks, bonds, footprints & `--agent-play` (`src/stories_and_agent.rs`, `src/bench.rs`):** `Ranger` (`+3` sight sq + 1 free overwatch shot/turn), `Breacher` (1 free snap shot after crossing a doorway/breached wall), `Guardian` (immediate protective snap shot when a healed squadmate is fired upon), `Ghost` (no reaction fire while unspotted + zero rain/snow tracks), `-25` friendly-cover `ShieldingRecord`, `BondTable` (`+6` morale within `3` sq & isolated child-RNG `IronNerve`/`ShellShocked` on partner loss), debrief `Moment of the Battle`, window-free `--agent-play` CLI, and 3 calibration auditors.


## 28. Settled & Active Rules Added in Waves 33–42

- **Dynamic weather, night, underwater & lunar sight radii (`src/sight_and_detection.rs`, `src/tactical.rs`, `src/tactical/actions.rs`):** Clear daytime sight radius is `18` squares; light rain/snow/dust reduces sight (`15`–`16`), heavy storm/blizzard/duststorm reduces sight further (`11`–`12`), night (`solar elevation < -2 deg`) clamps unlit sight to `9` squares (restored to `18` inside active flare/fire/pylon illumination), underwater clamps to `13` squares, and airless Lunar Far Side clamps unlit sight to `10` squares (`18` on lit pylon/core squares). Overwatch reaction fire (`overwatch_within_effective_sight`) obeys the same effective sight radius when `weather_sight_rules_enabled` is active.
- **Dogfight accuracy return fire, `Dive Rig` underwater start & complete salvage table (`src/sight_and_detection.rs`, `src/dogfight.rs`, `src/lib.rs`):** Enemy craft return-fire hit probability scales smoothly from craft weapon accuracy (`clamp(20, 88)`), `Operation Undertow` squads start equipped in `DIVE RIG` (`ARMORS[3]`), and `complete_salvage_sell_price` assigns explicit market values to all cores, ordnance, harnesses, and recovered items.
- **Tactical ordnance & intact machine cores (`src/ordnance_and_cores.rs`, `src/data.rs`):** `SKY FLARE` (`SURFACE_ITEMS[27]`, `WORKSHOP_BLUEPRINTS[18]`, `18 TU`) illuminates a `13`-square radius for `4` turns; `NEUTRALISING SPRAY` (`SURFACE_ITEMS[14]`, `RESEARCH_SURFACE[22]`, `WORKSHOP_BLUEPRINTS[17]`, `14 TU`) quenches Glow pools, fire, and live Registrar Husks on the target and 4 cardinal squares; `TRIP MINE` (`16 TU` to arm, `72` blast power) detonates on hostile proximity entry; `BROODER CUBE CORE` (`SURFACE_ITEMS[15]`) and `LATHE SPHERE CORE` (`SURFACE_ITEMS[21]`) are recovered intact when a working machine (`work_turns > 0`) is destroyed without explosive overkill (`overkill <= 30`).
- **Refugee Gorger-meat upkeep & `COMBAT STIM` (`src/refugee_upkeep_and_stims.rs`, `src/data.rs`):** Freed non-Human operatives (`Tender`, `Lash`, `Regent`) consume `1` `gorger_meat` per day after `ALIEN_FOOD` (`REFUGEE RATIONS`), auto-butchering stored `GORGER CORPSE` items (`+6` meat each) and accruing `-6/day` morale penalty when unfed (capped at `-24`, never lethal). `COMBAT STIM` (`SURFACE_ITEMS[29]`, `RESEARCH_SURFACE[23]`, `WORKSHOP_BLUEPRINTS[19]`, `8 TU`) restores `+24 TU`, clears `-22` stun, and grants `+12` morale for up to `2` doses per battle (refusing a toxic 3rd dose).
- **Registrar Husks & raid civilian evacuation AI (`src/husks_and_civilians.rs`):** Static `HuskNode` pods (`32 HP`, `10` armor) burst on adjacent unsealed movement (`armor_class < 3`) for `+18` choke-spore stun unless destroyed at range or quenched by `NEUTRALISING SPRAY` / fire. Living `Side::Civilian` raid bystanders run deterministic zero-dice evacuation/flee steps toward the transport bay (`x <= 8, 11 <= y <= 14`).
- **Optional zero-retention photo slider fit (`src/photo_fit_10c.rs`):** Pure Rust standalone PNG/JPEG decoder (`fit_photo_bytes_to_sliders`) maps facial proportions onto the 26 MPFB2 head sliders while `ZeroizeBuf` zeroes all intermediate pixel/Huffman buffers on `Drop` and writes zero files or bytes to disk, saves, or `pool.json`.
- **Phases 6–8 procedural 3D visuals & `Q68` cleanup (`src/gear_and_base_visuals.rs`, `src/biome_props_and_dress.rs`, `src/craft_and_lunar_scene.rs`):** Procedural 3D meshes & 2D vector icons across all 4 design steps (`Issue`, `Adapted`, `EnemyTool`, `Derived`), retirement of the legacy `--lights off` glowing ground square (`Q68`), living base interior activities + emergency-amber sabotage state, 7×4 biome/season palettes with `AD-07` NaN-safe low-sun foliage specular clamp (`<= 12 deg -> 0.0`), 30 clutter props, `#c8e61e` civilian Glow-melt overlay, 12 regional world dress palettes (`DriveSide` + 6 geometric street-sign script rhythms), 10 player craft + 5 botanical enemy craft + 8 civilian vehicles, `AD-08` dark-side Lunar lighting rig (`0.166 g` dust), and 3-variant `LunarFinaleScene` (`0`, `1`, `2+` surviving freed Tenders).
- **Phase 9 four-tier player-skill calibration bots (`src/skill_bots.rs`, `src/bench.rs`):** `--bench [N] --skill <rookie|regular|veteran|commander|all>` runs deterministic Slice 1–9 calibration matrices with `weather_sight_rules_enabled = true`, solar-elevation night flares, radar scans, neutralising spray, combat stims, and `>= 6`-square friendly-stand-off trip mines without altering the default `--bench` zero-dice-drift roll stream.

## 29. Live Wiring & Reconciled Values (Waves 43–52, `1.0.0-rc.2`)

The following live controls and exact constant values are wired directly into gameplay, AI, `--agent-play`, and `tests/soak_1_0.rs` (superseding earlier draft estimates in Section 28 where noted):

- **Live tactical ordnance & stim hotkeys (`src/tactical/actions.rs`, `src/ordnance_and_cores.rs`, `src/refugee_upkeep_and_stims.rs`):**
  - `[Y]` **Sky Flare** (`SKY_FLARE_TU = 14`, `SKY_FLARE_RADIUS_SQ = 13`, `SKY_FLARE_DURATION_TURNS = 4`) — spawns a `SkyFlareZone` and drives live `SkyLamp` illumination in `src/tactical/lighting.rs`.
  - `[U]` **Neutralising Spray** (`SPRAY_TU = 8`) — 5-tile cross quenching Glow pools, burning fire tiles, and live `HuskNode`s.
  - `[M]` **Trip Mine** (`TRIP_MINE_PLACE_TU = 12`, `TRIP_MINE_POWER = 70` HE) — arms a proximity `ArmedTripMine` with 3D battlefield rendering.
  - `[J]` **Combat Stim** (`COMBAT_STIM_TU_COST = 10.0`, `COMBAT_STIM_NET_TU = 16.0`, `COMBAT_STIM_STUN_CLEAR = 24`, `COMBAT_STIM_MORALE_GAIN = 12`, `COMBAT_STIM_OVERDOSE_STUN = 6` from dose 2+, `COMBAT_STIM_MAX_DOSES = 3`) — persists dose count per unit in `CreatureStatus::stim_doses_used` via `Battle::resolve_use_combat_stim`.
- **`--agent-play` CLI extensions (`src/bench.rs`):** Adds `flare`, `spray`, `mine`, `stim`, and `evac` orders plus extended `look` telemetry.
- **Registrar `HuskNode` lifecycle & raid evacuation payout (`src/husks_and_civilians.rs`, `src/tactical.rs`, `src/tactical/actions.rs`, `src/lib.rs`):**
  - `Battle::spawn_deterministic_husks` places static zero-dice `HuskNode` pods (`HUSK_HP = 32`, `HUSK_ARMOR = 10`, `HUSK_BURST_RADIUS_SQ = 2`, `HUSK_CHOKE_STUN = 18`) on raids, `BaseDefense`, and tier `2+` missions.
  - Ranged (`fly_stray`) and blast (`resolve_explosion`) hits call `damage_husk`; fire tiles quench live husks during `resolve_turn_start`.
  - End-of-turn `step_all_civilians_raid_ai` advances `Side::Civilian` units toward the landing-craft boarding zone (`x <= 4, 11 <= y <= 15`).
  - Post-battle `apply_raid_evac_satisfaction_bonus` awards `evac_raid_nation_bonus(evacuated_civilians)` (`+15` per evacuated civilian, clamped to `satisfaction <= 100`) to the nearest surface Charter nation (`game == 0`).
- **Workshop ordnance delivery & intact core credit (`src/lib.rs`):** `deliver_workshop_ordnance_item` credits `+2` units per completed order for `NEUTRALISING_SPRAY` (`"NEUTRALISING SPRAY"`), `SKY_FLARE` (`"SKY FLARE"`), and `COMBAT_STIM` (`"COMBAT STIM"`). `credit_battle_loot_to_base` credits recovered `BROODER CUBE CORE` and `LATHE SPHERE CORE` items directly to base stores.
- **Campaign bench auditors & Wave 34–45 counters (`src/campaign_bench.rs`):** `--bench-campaigns` runs `audit_shown_vs_rolled_dice` and `audit_event_coverage`, and reports `refugee_ration_days_fed`, `intact_cores_recovered`, `husks_neutralised`, and `ordnance_fielded`.
- **Package `10c` external-dir photo-fit UI (`src/pool.rs`, `src/base.rs`):** `default_photo_import_dir` and `fit_first_portrait_in_dir` scan the external OS user-data `<user_data>/import` folder with RAII `ZeroizeBytes` wipe, hard headless/debug guard, `head_sliders_26_to_face_sliders`, and `draw_head_morph_preview` — zero retained image bytes or filenames.
- **Second-pass `VERDICTS.md` creature visual rules (`src/creatures_vis.rs`):** `CreatureSecondPassRules` / `creature_second_pass_rules` enforces Regent `>= 0.10 m` limb read, Lash `>= 0.78` matte roughness + foliage clumps, Tender non-beak plate, Gorger beveled stone slabs, Kite curved spars, Bloat asymmetric non-eye seam, Maul asymmetric collar lens stake, and Cinder `<= 1.00 m` cap (`MB_MAX = 60,000` vertex budget).
