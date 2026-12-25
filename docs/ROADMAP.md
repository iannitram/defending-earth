# DEFENDING EARTH — ROADMAP

Working draft 6, 2026-12-24; rule sheets added 2026-12-25. Rewritten after a full audit of the code
against this file, `CODE_MAP.md`, `STATUS.md`, `MECHANICS.md` and `LORE.md`.
Audited at commit `de28d23`.

Companions: `STATUS.md` (where the work stands), `CODE_MAP.md` (where things
are in the code), `LORE.md` (every decision), `NAMES.md` (every name),
`ART_BIBLE.md` (the look), `ROADMAP_ARCHIVE.md` (finished work orders and
old schedules, kept for the record).

This file has four parts:

1. **How to take the next wave.** The rules for whoever does the work.
2. **What the audit found.** The true state of the build.
3. **The wave queue and the wave cards.** The work, in order. Each card is
   one self-contained job.
4. **Reference.** The long-term plan the cards are cut from: versions,
   graphics phases, the design catalogue, the systems packages, the open
   questions, the ideas list.

---

## Part 1. How to take the next wave

A **wave** is one job, small enough to finish and check in one sitting. A
**card** is the write-up of a wave: what to change, where, and how to prove
it is done.

### Steps

1. Open the **wave queue** (Part 3). Take the first row whose status is
   `READY` and whose lane you are allowed to do (lanes are below).
2. Read that wave's card. Read nothing else in this file unless the card
   points to it. Then read the files named under "Read first".
3. Find each place by **symbol name**, not by line number:
   `grep -n "fn resolve_move" src/tactical/actions.rs`. Line numbers on the
   cards were right at commit `de28d23` and drift as the code moves. If a
   symbol is not found, stop and report. Do not guess.
4. Make only the changes listed. Write only the files listed.
5. Run the **gate** (below).
6. Update the docs the card lists. Then change the wave's row in the queue
   from `READY` to `DONE <date>`, and add one dated line to `STATUS.md`.
7. End with the report described under "How to finish".

### Rules for every wave

- **Do not ask questions.** If the card does not cover a choice that changes
  a rule, a name or a look, stop. Change nothing further. Start your report
  with `UNDECIDED:` and state the question. Small technical choices
  (variable names, helper functions) are yours.
- **Do not invent lore, rules or names.** Every on-screen name is in
  `NAMES.md`. Every rule is in `LORE.md` or on the card.
- **Never launch the game window.** `--self-test`, `--demo`, `--screenshot`
  and plain launches open a window on the owner's screen. Only the lead
  runs those. `--bench` and `cargo test` open no window and are yours.
- **Never commit, push, or touch git.** The lead does that when the owner
  asks.
- **Fixed-order tables.** Rows may be renamed. Rows may never be reordered,
  inserted in the middle, or removed. New rows go at the end. The tables and
  their free slots are listed in Part 2.
- **The repository is public.** No real names, photos, pool data, save
  files, keys or passwords in any file.
- **Keep the engine** (Rust, macroquad 0.4). The draw-call buffer in
  `src/main.rs` (`gl_set_drawcall_buffer_capacity`) stays at or below
  65,535.
- **New numbers are named constants** with a comment `// to settle (bench)`.
  Never a bare number inside a rule.
- **New dice.** A new roll in an existing battle path shifts every later
  roll. A card says when that is expected. If it does not say so, the bench
  baseline must not change.

### Lanes

| Lane | Who may do it | What it is |
|---|---|---|
| `code` | Any model that can pass the gate | Rules, records, file handling, tests. Checked by building and testing |
| `docs` | Any model | Keeping documents in step. Checked by reading |
| `eye` | Fable only | Anything judged by looking: models, textures, motion, shaders, screen layouts, screenshots |
| `owner` | The owner, asked by Fable | A design or lore decision. Asked as a question round |

A local model takes `code` and `docs` waves only.

### The gate (run after every `code` wave)

```bash
cargo build --release --all-targets          # must end with 0 warnings
cargo test --release                         # every test passes
./target/release/defending_earth --bench 6 --seed 2027 > /tmp/bench_now.txt
diff /tmp/bench_now.txt checks/bench_6_seed2027.txt   # no output = same
```

- **Test count** at `de28d23` is 117. It only goes up.
- **The bench baseline** is `checks/bench_6_seed2027.txt` (1,121 logged
  rolls). If a card says "bench drift: expected", re-make that file on
  purpose, and say in your report which lines moved and why. If the card
  says "bench drift: none" and the diff shows anything, the wave is wrong.
- **The self-test** needs a window, so the lead runs it:
  `./target/release/defending_earth --self-test /tmp/selftest_result.json`.
  Each card says whether the self-test is at risk. Never point it at a file
  in `checks/`.
- **No C linker on the host.** On the owner's machine the host has no `cc`,
  so `cargo` fails there with "linker `cc` not found". Run the same
  commands inside a container that has one, for example:
  `distrobox enter craft-build -- bash -lc 'cd "<project folder>" && cargo test --release'`.

### How to finish

End with a short plain report:
1. `DONE`, `PARTLY DONE` or `UNDECIDED:` on the first line.
2. Every file you changed, one per line.
3. The gate output: warning count, test count, bench diff result.
4. The three weakest things in the result.
5. Anything the lead or the owner must decide.

### Words used on the cards

- **Anchor:** a named function, struct or constant where a change goes.
- **Window-free:** code that takes `&GameData` and the `Battle`, not
  `&mut Game`, so it runs in the bench with no window.
- **Plumbing:** adding a field or a path with no change in behaviour.
- **Drift:** a change in the bench baseline or the self-test result.
- **Named value:** a constant with a name, kept in one place, so the bench
  can change it.

---

## Part 2. What the audit found (2026-12-24)

Checked by building, testing and reading the code. Build: 0 warnings. Tests:
117 pass. Bench: `--bench 6 --seed 2027` gives 1,121 logged rolls, the same
on every run.

### The headline

The documents had fallen behind the code, in both directions.

- **This roadmap was a week behind.** It still listed Waves 2 to 7 as
  future work. All of them were merged on 2026-12-18.
- **`STATUS.md` claims more than is built.** Several things it calls built
  are stored and shown but have no effect in play. They are listed below.
- **`CODE_MAP.md` points to the wrong places.** About 175 of 218 line
  references are wrong, mostly because `tactical.rs` was split into
  `src/tactical/{actions,scene,lighting,hud}.rs`. Its second half still
  says "none of it is built" about things that are built.

### Built and working

| Area | What works | Where |
|---|---|---|
| Dice | Seeded, logged rule dice; one battle stream per battle | `src/dice.rs` |
| Shot rules | One odds rule for shown and rolled; cover, strays, friendly fire, 50 to 150 percent damage | `resolve_shot`, `fly_stray` in `src/tactical/actions.rs`; `shot_detail`, `aim_odds` in `src/tactical.rs` |
| Movement | 8-direction paths, matching highlight, symmetric OVERWATCH | `resolve_move`, `can_overwatch` in `actions.rs`; `reachable`, `path_to` in `tactical.rs` |
| Turn start | Bleed, fire, choke, morale, panic, with no window | `resolve_turn_start` in `tactical.rs` |
| Reach, blasts, throws | One shared Reach roll; blasts and thrown items return events | `resolve_reach`, `resolve_explosion`, `resolve_throw`, `resolve_ground_shot` in `actions.rs` |
| Losing a soldier alive | Knocked out is not dead; WITHDRAW; lost soldiers are recorded | `is_stun_knockout`, `resolve_withdraw`, `resolve_post_battle_outcome`; `apply_post_battle_outcome_to_roster` in `main.rs` |
| Records | Missions, panics, kills by kind, wounds, rest days | `SoldierHistory` in `src/data.rs` |
| Weapons and loot | SHOTGUN, KNIFE, SLAG; loot read from the battlefield | `resolve_melee`, `BattleLoot` |
| Base | MESS HALL, SCRUB ROOM, REFUGEE QUARTERS; soldier meals; infection; low-risk sabotage | `run_daily_hunger_and_wounds`, `run_daily_scrub_and_infection` in `main.rs` |
| Creatures | Bloat burst and choke; Kite mark and daze; Lash indirect shot; Gorger buried, erupt, radar SCAN; Maul magma, eating, spike, going wild; Cinder birth, fire trail, growth | `resolve_creature_ai_step`, `resolve_wild_unit_step` in `actions.rs` |
| Soldier pool | Player file outside the repository; screen; typing; arrival | `src/pool.rs` |
| Bench | Battles with no window; text and JSON report | `src/bench.rs` |
| Debrief | ROLL LOG; CAMPAIGN SEED bar | `src/debrief_ui.rs` |
| Graphics | Phases 1 to 3 as looks; lamp arbitration | `src/gfx.rs`, `src/fx_lights.rs`, `src/tactical/lighting.rs` |
| Model file format | Reader, writer, checker for `.dem` | `src/model.rs` (not yet used by the game) |

### Stored and shown, but with no effect in play

`STATUS.md` lists each of these as built. Each needs a wave before it does
anything.

| Thing | What is true | Wave |
|---|---|---|
| Strengths (8) and fears (6) | Dealt and stored. No rule reads any of them. `apply_fear_turn_hook` is an empty function | W27, then W28 and W29 |
| Hidden until seen | The "seen" marks are only ever set in a test. Every soldier's file shows UNKNOWN for ever | W27 |
| Earned traits (7) | Checked after each battle and listed. They change nothing in battle | W29 |
| Citations (4) | Unlocked and listed in the book. None of the four abilities is built | W36 |
| Bonds | Do not exist. `apply_bond_turn_hook` is an empty function | W37 |
| SCOUT and OVERWATCH ribbons | Guessed from stand-ins (smoke used, reaction stat), not counted from events | W30 |
| Ribbon pace | Level 5 can be reached in 5 battles. The plan says it should take the whole campaign | W30 |
| Glow pools | Drawn and paid out as loot, but nothing in the rules ever makes one. Always zero | W43 |
| `melt` and `work_turns` | Fields exist. Nothing sets them | W43, W44 |
| Civilians | The side, the drawing and the safety rules exist. Nothing ever places one on a map | W42 |
| Alien "Take" | Only the player can use it. The alien side never does, so a soldier can never be "read" | W40 |
| REFUGEE QUARTERS, REFUGEE RATIONS | Capacity is displayed. Nothing uses either | W48 to W51 |
| High infection | Sets a flag nothing reads. High risk is safer than low risk today | W53 |
| Real fire in a battle | Still drawn as the old orange boxes. The new fire look only shows with `--fx fire` | W60 |
| Flares | Drawing only, behind `--fx`. No item, no throw | W61 |
| Taker and builder | A stat row each. They fight like any animal | W43, W44 |

### Bugs found by the audit

| Bug | Where | Wave |
|---|---|---|
| The campaign clock throws away fractions of a minute each frame. At the three slowest speeds time barely moves or does not move, and the speed of time depends on frame rate | `Game::update` in `src/main.rs`, the line `let mins = (dt * SPEEDS[self.speed] as f32) as i32;` | W09 |
| Enemy craft hit on a flat roll, ignoring their accuracy number. The fourth session decided otherwise | `update_combat` in `src/dogfight.rs`, the roll labelled `"contact shot"` | W10 |
| The bench runs its own copy of the general alien AI. This file's own rule is "never a copy" | `step_alien_ai_with_counter` in `src/bench.rs` against `update_ai` in `actions.rs` | W11 |
| The alien turn still waits on a frame timer | `update_ai` and `Battle.alien_timer` | W12 |
| Enemies are drawn on squares the squad cannot see, and can be shot at | the unit loop in `build_scene` (`src/tactical/scene.rs`); `handle_input` in `actions.rs` | W13 |
| A Lash listed before the Kite never gets a mark to use, because marks are wiped at the start of the alien turn | `resolve_turn_start` in `tactical.rs` | W38 |
| Every survivor gets ribbon credit for each capture, not the soldier who made it | `award_post_battle_ribbons` in `main.rs` | W30 |
| Ribbon counting matches soldiers by name, so two soldiers with one name would be mixed | same function | W30 |
| Breaking the last Maul's spike wins the battle at once, because wild units do not count | `check_end` in `actions.rs` | W39 (question 11) |
| `examples/lightlab.rs` still uses a 1.65 m square | `const TILE` in that file | W08 |

### Missing from the roadmap until now

None of these had a package, a phase or a wave. All are needed for 1.0.

| # | Missing thing | Why it matters | Wave |
|---|---|---|---|
| 1 | **A way to lose the campaign.** `game_over` is only ever set on a win. The "Earth has fallen" text cannot be reached | A game needs a losing condition | W54 (question 74) |
| 2 | **A way to train Reach.** Every recruit starts with Reach skill 0 and nothing raises it. The player's Reach buttons can never be used in a campaign. The REACH WING does nothing | A whole research line and a building are dead | W55 (question 75) |
| 3 | **Armour and weapons drawn from stock.** Armour is picked by how many missions are won, not by what the workshop made. There is no armour picker. Weapons are offered by missions won, not by what is in the stores | Workshop output has no use. Refugee harnesses (package 6) cannot be issued | W47 (question 76) |
| 4 | **Healing another soldier.** The trauma kit only treats its user | The MEDIC ribbon and the GUARDIAN citation depend on it | W31 |
| 5 | **Waking and carrying the unconscious.** Decided in package 1a-2, never built | A knocked-out soldier inside the craft is still left behind | W32 (question 80) |
| 6 | **Things lying on the ground.** No dropped weapon or kit exists in a battle | The Maul "eats dropped kit". Dropping a weapon on panic. Picking up a fallen friend's rifle | W45 (question 81) |
| 7 | **Doors.** The map has gaps in walls, not doors | BREACHER's rule is "the first shot after going through a door" | W36 (question 86) |
| 8 | **A map builder that reads the mission.** `gen_map` uses only the biome and the seed. A raid, a crash and the final mission get the same layout, always 26 by 26 | Package 5b, package 8 and the map recipes all need it | W52 |
| 9 | **The model path into the game.** The loader exists and nothing calls it. The exporter cannot fit seven of the eight creature models inside the vertex limit, and has no command line for a real model | Nothing from phases 4 to 9 can reach the screen | W62 to W66 |
| 10 | **Low-detail game models.** The Blender creatures are 23,000 to 36,000 triangles. The game needs about 1,500 to 3,500 each | Same | W65 |
| 11 | **Connecting real battle state to the phase 3 looks.** Fire and flares | See above | W60, W61 |
| 12 | **An options screen.** No volume, no full screen switch, no key list, no way back to the title from a battle | Needed before anyone else plays it | W56 (question 82) |
| 13 | **Controller play.** No gamepad code at all. The owner's own machine is a handheld | Same | W57 (question 82) |
| 14 | **Music.** Every sound is generated in code and there is no music | Same | W58 (question 83) |
| 15 | **Teaching the player.** No first-mission guidance of any kind | Same | W59 (question 84) |
| 16 | **Automatic checks on every push.** No CI. The gate is run by hand | Seven waves merged in one day with only a hand-run gate | W15 |
| 17 | **A licence file.** The repository is public and has none | Others cannot tell what they may do with it | question 85 |
| 18 | **How the alien side knows where the squad is.** With nobody in sight, each alien walks straight at the nearest soldier | Stealth, GHOST and the SCOUT ribbon mean nothing while the enemy always knows | question 78 |
| 19 | **A written rule sheet per creature and per trait** (first three rounds held 2026-12-24). Package 4 says Fable writes one with the owner where the lore leaves a gap. None exists, so the code filled the gaps with its own numbers marked "to settle" | A local model cannot build the taker from the lore text alone | W41 |

### Fixed-order tables (checked 2026-12-24)

| Table | Where | Length | Free or reserved |
|---|---|---|---|
| Land items `SURFACE_ITEMS` | `src/data.rs` | 80 slots, 55 used | Free: 11, 14, 15, 21, 27, 29 to 33, 40 to 49, 75 to 79. Reserved: 58, 69. **Slot 74 is SLAG** (older text calls it free) |
| Sea items `WATER_ITEMS` | `src/data.rs` | 80 slots, 51 used | Free: 6, 7, 10, 11, 14, 15, 20, 22, 23, 27, 30 to 33, 40, 41, 44 to 46, 59, 60, 70, 71, 74 to 79 |
| Weapon list | `GameData::load` in `src/data.rs` | 34 rows (0 to 33) | Add at the end only. 30 and 31 are the two NATURAL WEAPON rows; index 30 is also written as a bare number where a Cinder is born in `tactical.rs` |
| Creature kinds | `alien_def` in `src/tactical/actions.rs` | Land 0 to 10, sea 0 to 8 | Land 8 is reserved (the old Trestle). Kind 11 is free. An unknown kind silently becomes a Tender |
| Armour `ARMORS` | `src/data.rs` | exactly 6 | 0 to 2 land, 3 to 5 dive. The count is in the type |
| Buildings `FACILITY_CATALOG` | `src/data.rs` | exactly 20 | The count is in the type |
| Land research `RESEARCH_SURFACE` | `src/data.rs` | exactly 21 | The count is in the type. Ids are keys |
| Sea research `RESEARCH_WATER` | `src/data.rs` | exactly 20 | Same |
| Workshop `WORKSHOP_BLUEPRINTS` | `src/data.rs` | exactly 14 | Same. Found by id |

Corpse and captive items are found by name through `corpse_item_name` in
`src/tactical.rs`. There is no `50 + kind` arithmetic left in the code, so
the old warning about kind 11 colliding with slots 61 and 72 no longer
applies. `corpse_item_name` returns nothing for kind 11.

---

## Part 3. The wave queue

Waves 1 to 7 are done (see `STATUS.md`). The queue starts at wave 8.

**Status words.** `READY`: can start now. `AFTER Wnn`: ready once that wave
is done. `ASK Qnn`: waits for the owner's answer to that numbered question
(the questions are in Part 4, "Still to decide"). `SHEET`: waits for a rule
sheet (wave W41). `EYE`: Fable does it and judges it by looking.

Take them from the top. Waves in different stages can run side by side when
they touch different files; the card's "Files you may write" says which.

### Stage A. Make the documents and the checks true

| Wave | What | Lane | Size | Status |
|---|---|---|---|---|
| W08 | Bring `CODE_MAP.md`, `STATUS.md`, `MECHANICS.md` and the briefs list in step with the code | docs | medium | READY |
| W09 | The campaign clock keeps its fractions | code | small | DONE 2026-12-25 |
| W10 | Enemy craft hit by their accuracy | code | small | DONE 2026-12-25 |
| W11 | One alien AI: delete the bench's copy | code | medium | DONE 2026-12-25 |
| W12 | The alien turn resolves at once; the picture paces it | code | medium | DONE 2026-12-25 |
| W13 | Unseen enemies are not drawn and cannot be targeted | code | small | DONE 2026-12-25 |
| W14 | Bench reports: shown against rolled, and event coverage | code | medium | DONE 2026-12-25 |
| W15 | Automatic build and test on every push | code | small | DONE 2026-12-25 |
| W16 | Three scripted skill levels in the bench | code | medium | DONE 2026-12-25 |

### Stage B. Finish package 0: campaign state, saves, campaign bench

| Wave | What | Lane | Size | Status |
|---|---|---|---|---|
| W17 | A mission goal field (no change in play) | code | small | DONE 2026-12-25 |
| W18 | Enemy units stop pointing at soldier 0 | code | small | DONE 2026-12-25 |
| W19 | Separate dice for world, recruits, crews and spotting | code | medium | AFTER W09 |
| W20 | Pull campaign state out of `Game` | code | large | AFTER W19 |
| W21 | Campaign actions out of the drawing code | code | large | AFTER W20 |
| W22 | The campaign runs with no window | code | medium | AFTER W21 |
| W23 | The save file | code | medium | AFTER W20 |
| W24 | Save and load screens, autosave | eye, then code | medium | AFTER W23, ASK Q33 |
| W25 | IRON MAN MODE and FIXED DICE | code | medium | AFTER W24 |
| W26 | The campaign bench and agent play | code | medium | AFTER W22, W16 |

### Stage C. Soldiers (package 3 and the gaps in package 1)

| Wave | What | Lane | Size | Status |
|---|---|---|---|---|
| W27 | Traits travel into the battle and can be revealed | code | medium | DONE 2026-12-25 |
| W28 | The four land fears bite | code | medium | AFTER W27, ASK Q20 Q70 Q13 |
| W29 | The eight strengths and the earned traits take effect | code | large | DONE 2026-12-25 |
| W30 | Ribbons count real events; pace set with the bench | code | medium | READY |
| W31 | Heal another soldier | code | small | DONE 2026-12-25 |
| W32 | Wake and carry the unconscious | code | medium | ASK Q80 |
| W33 | The pool keeps a service record | code | small | READY |
| W34 | The battle screen shows the worn portrait | code | small | READY |
| W35 | Shielding is noticed and recorded | code | small | READY |
| W36 | The four citations take effect | code | large | AFTER W31, ASK Q36 Q86 |
| W37 | Bonds, the partner-loss roll, friendly-fire after-effects, moment of the battle, footprints | code | large | ASK Q41 Q42 Q43 Q50 Q59 Q37 |

### Stage D. Creatures and sides (package 4 and the gaps in package 1)

| Wave | What | Lane | Size | Status |
|---|---|---|---|---|
| W38 | The Kite's mark lasts while the Kite can see | code | small | READY |
| W39 | Whether wild units hold a battle open | code | small | ASK Q11 |
| W40 | The alien side can take a soldier | code | medium | READY |
| W41 | Rule sheets: taker, builder, strengths, earned traits, taking a soldier, close attacks | owner | 3 question rounds | DONE 2026-12-25 (`LORE.md`, eleventh session) |
| W42 | Civilians on the battlefield | code | medium | ASK Q77 |
| W43 | The taker: spit, pools, melting, spray, core | code | large | READY; civilian part AFTER W42 |
| W44 | The builder: repair, cover, build a taker, core | code | medium | AFTER W43 |
| W45 | Things on the ground; the Maul eats kit | code | medium | ASK Q81 |
| W46 | Gorger: drag below, and the spotting check | code | medium | drag READY; spotting ASK Q4 Q69 |
| W47 | Armour and weapons come from stock | code | medium | ASK Q76 |
| — | Units larger than one square (the "Step B" in the reference) | code | large | ASK Q64 |
| — | Darkness and sight (fourth-session fix) | code | medium | ASK Q29 Q30 |
| W67 | Each close-fighting creature gets its own attack | code | small | READY |

### Stage E. Refugees, base, missions, the ending (packages 5 to 8)

| Wave | What | Lane | Size | Status |
|---|---|---|---|---|
| W48 | A species on every soldier; units drawn by kind (no change in play) | code | medium | READY |
| W49 | "No weapon" becomes a real value | code | medium | AFTER W48 |
| W50 | Freeing a captive | code | medium | AFTER W48, ASK Q15 |
| W51 | Regent, Tender and Lash rules; harnesses; refugee meals | code | large | AFTER W49 W50 W47, ASK Q22 Q7 Q5 |
| W52 | The map builder takes a plan | code | medium | READY |
| W53 | The base-interior map and the battle that starts inside | code | large | AFTER W52 |
| W54 | Losing the campaign | code | small | ASK Q74 |
| W55 | Training Reach | code | small | ASK Q75 |
| — | Signposts and the human worker (package 7) | code | large | AFTER W40 W42 W53, ASK Q23 Q8 Q72 Q18 |
| — | The Moon finale (package 8) | code and eye | large | after package 7, ASK Q9 Q16 |

The two rows without a number are cut into cards when their questions are
answered. Their design is in Part 4.

### Stage F. Things every finished game needs

| Wave | What | Lane | Size | Status |
|---|---|---|---|---|
| W56 | Options screen and leaving a battle | eye, then code | medium | ASK Q82 |
| W57 | Controller play | code | medium | ASK Q82 |
| W58 | Music | eye | to measure | ASK Q83 |
| W59 | Teaching the player | eye | to measure | ASK Q84 |

### Stage G. Graphics and assets

| Wave | What | Lane | Size | Status |
|---|---|---|---|---|
| W60 | Real battle fire uses the phase 3 fire | eye | small | READY |
| W61 | Flares become things soldiers carry and throw | code, then eye | medium | ASK Q62 Q63 |
| W62 | The exporter: shared corners, a command line, skeletons and clips | code | medium | DONE 2026-12-25 |
| W63 | First model on the battlefield (the Cinder) | eye | medium | READY |
| W64 | The map is built once, not every frame | eye | medium | READY |
| W65 | Low-detail game models and baked surfaces | eye | large | AFTER W63, ASK Q65 Q66 |
| W66 | Bending models: the animation system | eye | large | AFTER W65 |
| P1 | Fetch the CC0 human base mesh | code | small | DONE 2026-12-25 (not committed: question 105) |
| C09, C10 | Taker and builder models | eye | medium each | DONE 2026-12-25 (first pass; owner to judge) |
| H1 | Soldier kit, with a skeleton and a first walk cycle | eye | medium | DONE 2026-12-25 (first pass) |
| H2 | The head from sliders | eye | medium | READY |
| H3, R2 | Portrait stages; dress uniform | eye | medium each | AFTER H2 |
| S1 | Size checks for the soldier, taker and builder | code | small | AFTER C09 C10 H1 |

P1, C09, C10, H1, H2, H3, R2 and S1 already have full briefs in
`docs/briefs/`. Run them from there. Graphics phases 5 to 9 beyond these
waves are in Part 4 and are cut into cards once W66 is done.

---

## The wave cards

Every card uses the same headings. "Bench drift" and "Self-test" say what
the gate should show.

---

### W08. Bring the documents in step with the code

**Lane:** docs. **Size:** medium. **Status:** READY.

**Why.** About 175 of 218 line references in `CODE_MAP.md` are wrong, and
its second half calls built things unbuilt. A model that trusts it is sent
to the wrong file.

**Files you may write.** `docs/CODE_MAP.md`, `docs/STATUS.md`,
`docs/HANDOFF.md`, `docs/DESIGN_AUDIT.md`, `docs/briefs/README.md`,
`MECHANICS.md`, `mechanics.json`, `tools/symbols.sh` (new),
`docs/SYMBOLS.md` (new, generated), `examples/lightlab.rs` (one constant),
and comments only in `src/main.rs` and `src/fx_lights.rs`.

**Change.**
1. Write `tools/symbols.sh`. It prints, for every file in `src/` and
   `examples/`, each line that starts a function, struct, enum, constant or
   test module, with its line number. One command is enough:
   `grep -n -E "^\s*(pub(\([a-z]+\))? )?(fn|struct|enum|const|static|mod|impl) " <file>`.
   It writes the result to `docs/SYMBOLS.md` under one heading per file,
   with the commit id and date at the top. This file is re-made after every
   wave, so line numbers are never typed by hand again.
2. `CODE_MAP.md`, "Source files" table: correct the line counts
   (`wc -l src/*.rs src/tactical/*.rs examples/*.rs`).
3. `CODE_MAP.md`, "tactical.rs in detail" and the line-numbered parts of
   "gfx.rs in detail": replace every typed line number with the symbol name
   and its file. Regroup the tactical section under five headings, one per
   file: `tactical.rs` (types, sight, paths, turn start), `actions.rs`
   (shooting, melee, Reach, blasts, AI, movement, input, end of battle),
   `scene.rs` (mesh builder and all 3D drawing), `lighting.rs` (flashlights,
   flares), `hud.rs` (frame order and 2D).
4. `CODE_MAP.md`, "Commands": add `cargo test --release`, the `--bench`
   flags (`--bench [N]`, `--seed`, `--bench-tier`, `--bench-sea`,
   `--bench-max-turns`, `--bench-out`) and `--give-slag <N>`. Add the note
   about the missing C linker from Part 1 of this file.
5. `CODE_MAP.md`, "Where the planned systems will go": delete the
   "How things stand today" list and the per-package plans for packages 0,
   1, 2, 5 and 10a. Replace them with one line each pointing to Part 2 of
   this file. Keep the plans for packages 6, 7, 8, 9, 10b and 10c, with
   symbol names in place of line numbers.
6. `CODE_MAP.md`, "Fixed-order limits": copy the table from Part 2 of this
   file.
7. `CODE_MAP.md`, "Couplings that bite": add that names proposed in older
   text were built under other names: `home_side` is `orig_side`,
   `turns_working` is `work_turns`, `tick_smoke_and_fire` is
   `tick_fire_and_smoke_tiles`, `damage_unit` is `resolve_melee`,
   `opportunity_fire` is inside `resolve_move`, `BattleOutcome` is
   `PostBattleOutcome`.
8. `STATUS.md`: add a dated section "Audit 2026-12-24" that copies the
   table "Stored and shown, but with no effect in play" from Part 2. In
   "Known flaws", strike the flat-loot line (loot now varies) and reword
   "The game cannot load a Blender model yet" to "the loader exists and the
   game does not use it". Rewrite "Next, in order" to point at the wave
   queue.
9. `docs/HANDOFF.md`: replace the whole file with ten lines: the wave queue
   in `ROADMAP.md` has replaced it; keep the "Standing Rules" and "Things
   That Bit Round 1" sections, with `src/tactical.rs` corrected to
   `src/tactical/lighting.rs` for the eye-tuned constants.
10. `docs/DESIGN_AUDIT.md`: add one line at the top: "Superseded by Part 2
    of `ROADMAP.md` (2026-12-24). Line numbers here match `b50f9db`."
11. `docs/briefs/README.md`: Done: `S0`, `G1` to `G5`, `K1`, `D1`, `R1`,
    `C01` to `C08`. Partly done: `S1`. Not run: `P1`, `C09`, `C10`, `H1`,
    `H2`, `H3`, `R2`.
12. `MECHANICS.md` section 26 lists built things as "not yet in the rules".
    Move SLAG, SHOTGUN, KNIFE, the three modules, hunger, infection, the
    pool and the five built creatures out of it. Add a short ribbons
    section with the numbers from `RIBBON_LEVEL_THRESHOLDS` and
    `ribbon_points_for_deed_count` in `src/data.rs`. In `mechanics.json`,
    correct each `source` string that names a function that no longer
    exists (see step 7).
13. Comments only: in `src/main.rs` near the `last_roll_log` field, the
    comments say the roll log screen is "not built yet". It is built. In
    `src/fx_lights.rs`, the header comment says live pools do not emit
    light. They do.
14. `examples/lightlab.rs`: `const TILE: f32 = 1.65;` becomes `2.0`. The
    lead judges the lab picture afterwards.

**Do not touch.** Any rule code.

**Done when.** The gate passes with no bench drift. `tools/symbols.sh` runs
and `docs/SYMBOLS.md` exists. No line number typed by hand remains in the
tactical section of `CODE_MAP.md`
(`grep -c "tactical.rs\` [0-9]" docs/CODE_MAP.md` gives 0).

**Bench drift:** none. **Self-test:** not at risk.

---

### W09. The campaign clock keeps its fractions

**Lane:** code. **Size:** small. **Status:** READY.

**Why.** Time on the situation map is added as whole minutes per frame, and
the part after the decimal point is thrown away. At 60 frames a second the
three slowest speeds add nothing at all, so the clock stands still. Time
also runs faster on a slower machine.

**Read first.** `src/main.rs`: `const SPEEDS`, `Game::update` (the block
under the comment `// ---- situation map time`), `update_ufos`, and the main
loop where `dt` is capped (`raw_dt.min(0.05)`).

**Files you may write.** `src/main.rs`.

**Change.**
1. Add a field `clock_carry: f32` to `Game`, starting at `0.0`. Set it to
   `0.0` in `new_campaign`.
2. In `Game::update`, replace
   `let mins = (dt * SPEEDS[self.speed] as f32) as i32;` with: add
   `dt * SPEEDS[self.speed] as f32` to `clock_carry`; take
   `mins = (clock_carry + CLOCK_ROUNDING).floor() as i32`; subtract
   `mins as f32` from `clock_carry`. `CLOCK_ROUNDING` (0.001) is float
   slack, so sixty frames of 1/60 second make a whole minute.
3. Move that sum into a small free function
   `fn clock_minutes(carry: &mut f32, dt: f32, speed: i32) -> i32` so it can
   be tested with no window.

**Tests to add** (in `campaign_tests` in `src/main.rs`).
- `clock_minutes_keeps_fractions`: 600 calls with `dt = 1.0 / 60.0` at
  speed 1 give 10 minutes in total.
- `clock_minutes_is_frame_rate_independent`: 10 seconds at 30, 60 and 180
  frames a second give the same total, within 1 minute.

**Do not touch.** `SPEEDS`. The dogfight.

**Bench drift:** none (the bench runs no campaign clock). **Self-test:**
not at risk.

**Docs.** `STATUS.md` line.

---

### W10. Enemy craft hit by their accuracy

**Lane:** code. **Size:** small. **Status:** READY.

**Why.** Decided in the fourth session (`LORE.md`): "Enemy craft hit as
often as their accuracy number says, not a flat 60 percent." The code still
rolls a flat number.

**Read first.** `src/dogfight.rs`: `DogfightState::new` (where each craft's
accuracy is set), `update_combat`. `src/dice.rs`: `Dice::check`.

**Files you may write.** `src/dogfight.rs`, `MECHANICS.md`,
`mechanics.json`.

**Change.**
1. In `update_combat`, find the roll labelled `"contact shot"`:
   `game.dice.range(&self.ufo_name, "contact shot", 0, 100) > 40`. The
   projectile already carries the firing craft's accuracy (the loop binds
   it as `acc`, and only the player's branch reads it). Replace the roll
   with `game.dice.check(&self.ufo_name, "contact shot", acc)`.
2. In the player's branch, the roll labelled `"craft shot"` uses
   `range(.., 0, 100) < effective_acc`, which can miss at 100. Replace it
   with `game.dice.check(&self.craft_name, "craft shot", effective_acc)`.
   The decided rule is "100 always hits, 0 always misses".
3. Put the hit decision in a window-free helper so it can be tested.

**Tests to add** (new `#[cfg(test)] mod tests` in `src/dogfight.rs`).
- `contact_shot_uses_craft_accuracy`: with accuracy 100 every shot hits;
  with 0 none does.

**Do not touch.** Damage rolls. The stance maths that produces
`effective_acc`.

**Bench drift:** none. **Self-test:** not at risk. Interception gets easier
or harder by craft class. That is the intended change.

**Docs.** `MECHANICS.md` and `mechanics.json`: the interception hit rule.
`STATUS.md` line.

---

### W11. One alien AI: delete the bench's copy

**Lane:** code. **Size:** medium. **Status:** READY.

**Why.** The bench must run the same rule code as the game, never a copy.
Today the general alien turn exists twice. A balance number read from the
bench is only true for the bench's copy.

**Read first.** `src/tactical/actions.rs`: `update_ai` (all of it),
`alien_fire`, `is_ai_foe_of`, `nearest_ai_foe`, `resolve_creature_ai_step`,
`resolve_wild_unit_step`. `src/bench.rs`: `step_alien_ai_with_counter`,
`visible_enemies_for`, `run_single_battle_headless`, `RoundEventCounter`.

**Files you may write.** `src/tactical/actions.rs`, `src/tactical.rs`,
`src/bench.rs`.

**Change.**
1. In `actions.rs`, add
   `pub fn resolve_alien_unit_step(&mut self, data: &GameData, unit_idx: usize) -> AiStep`.
   Move into it the general behaviour that `update_ai` runs for one alien
   after its timer fires: try `resolve_creature_ai_step` first; then pick
   the nearest seen foe; Reach rout; melee when within 1.7 squares; grenade;
   move closer; fire, with the snap, auto or aimed choice; the walk toward
   the nearest soldier when nothing is in sight; going on overwatch. Keep
   the order of every dice roll exactly as it is in `update_ai` today.
2. `AiStep` is a new plain struct holding the events the step produced
   (`Vec<ShotEvent>`, `Vec<MoveEvent>`, `Vec<ReachEvent>`, and the blast and
   throw events) and a flag `done` meaning this unit has finished its turn.
3. The three odds written as bare numbers (grenade 50, move 40, fire 78)
   become named constants at the top of `actions.rs`: `AI_GRENADE_ODDS`,
   `AI_ADVANCE_ODDS`, `AI_FIRE_ODDS`, each marked `// to settle (bench)`.
4. Add `pub fn resolve_alien_side_step(&mut self, data: &GameData) -> Option<AiStep>`:
   it finds the next unit to act, in the order the game uses today (aliens
   in index order, then wild units), runs its step, and returns `None` when
   the side has finished.
5. `update_ai` keeps its timer for now. When the timer fires it calls
   `resolve_alien_side_step` and plays the returned events with the same
   `play_*` functions it uses today.
6. In `bench.rs`, delete the body of `step_alien_ai_with_counter` and the
   wild loop. Replace them with a loop over `resolve_alien_side_step` that
   feeds each `AiStep` into `RoundEventCounter`. Delete
   `visible_enemies_for` if nothing else uses it.

**Tests to add** (in `odds_tests` in `src/tactical.rs`).
- `alien_side_step_runs_every_living_alien_once_then_returns_none`.
- `alien_side_step_draws_the_same_rolls_as_before`: build one fixed battle
  with `Battle::new_headless`, run one alien turn, and assert the labels in
  the dice log, in order. Write the expected list from a run made before
  the change.

**Do not touch.** The scripted squad (`step_hearth_turn_headless`). Any
odds value.

**Done when.** The gate passes and **the bench diff is empty**. That is the
proof that the shared function behaves as both copies did.

**Bench drift:** none. **Self-test:** at risk only if the roll order moved;
the lead re-runs it.

**Docs.** `CODE_MAP.md`: the AI entry. Re-run `tools/symbols.sh`.

---

### W12. The alien turn resolves at once; the picture paces it

**Lane:** code. **Size:** medium. **Status:** AFTER W11.

**Why.** Decided in the fifth session: "the rules resolve each action at
once and the picture plays it back at its own speed, so frame rate cannot
change an outcome." The alien turn still waits 0.40 seconds of real time
between units inside the rule path.

**Read first.** `src/tactical/actions.rs`: `update_ai`, `update_units`,
`play_shot`, the other `play_*` functions. `src/tactical.rs`: `Battle`
fields `alien_timer`, `alien_step`; `resolve_turn_start` (it resets the
timer).

**Files you may write.** `src/tactical/actions.rs`, `src/tactical.rs`.

**Change.**
1. Add to `Battle` a queue `pending_ai: VecDeque<AiStep>`.
2. When the alien phase begins, `update_ai` calls `resolve_alien_side_step`
   in a loop until it returns `None` and pushes every `AiStep` onto the
   queue. All rules for the alien turn are now resolved.
3. Each frame, `update_ai` uses `alien_timer` only to decide when to pop the
   next `AiStep` and play its events (0.40 s for aliens, 0.32 s for wild
   units, as now, and still waiting for a walk to finish drawing).
4. `check_end` is called once when the queue is empty, and also inside the
   resolve loop so a turn stops if the battle is decided.
5. The player's own turn is unchanged.
6. Remove the timer resets from `resolve_turn_start`; the timer is a
   drawing matter now. Move it out of the rule struct if that is simple;
   if not, leave it and add a comment that it is playback only.

**Careful.** Events are resolved before they are drawn, so the drawn
positions must come from the events, not from `Unit.x` and `Unit.y`. The
walk playback already works this way (`draw_xy`, `draw_facing`,
`draw_alive`). Check that a unit killed in step 3 of the queue is still
drawn alive while steps 1 and 2 play.

**Tests to add.**
- `alien_turn_resolves_without_any_dt`: run a whole alien turn through the
  resolve loop with no call to `update_ai`, and assert the phase returns to
  the player.

**Bench drift:** none. **Self-test:** at risk (turn timing); the lead
re-runs it and watches one alien turn by eye.

**Docs.** `CODE_MAP.md`: remove "the alien turn runs on frame time".

---

### W13. Unseen enemies are not drawn and cannot be targeted

**Lane:** code. **Size:** small. **Status:** READY.

**Why.** Sight is worked out every move (`Tile.visible`) but nothing uses
it for units. Every enemy on the map is drawn from the first turn, and a
click can fire at one the squad cannot see.

**Read first.** `src/tactical.rs`: `compute_visibility`, `Tile`.
`src/tactical/scene.rs`: `build_scene`, the unit loop that ends in
`draw_alien` (find it with `grep -n "draw_alien(&mut mb" src/tactical/scene.rs`).
`src/tactical/actions.rs`: `handle_input`, the two places a click on an
enemy starts a shot or a melee.

**Files you may write.** `src/tactical/scene.rs`,
`src/tactical/actions.rs`, `src/tactical.rs`.

**Change.**
1. Add `pub fn unit_seen_by_player(&self, unit_idx: usize) -> bool` to
   `Battle` in `tactical.rs`. True when the unit is on the player's side,
   or the tile under it has `visible == true`. A Lash's indirect shot and
   the Kite's mark do not change this.
2. In the unit loop of `build_scene`, skip any unit for which
   `unit_seen_by_player` is false. Dead bodies on unseen tiles are skipped
   too. Do this for the main view; under `--demo` and `--screenshot` keep
   drawing everything, so reference pictures do not change (read the debug
   flags the way `flashlight_on` does).
3. In `handle_input`, a click on an enemy that fails
   `unit_seen_by_player` is treated as a click on empty ground.
4. The bench does not draw, and the scripted squad already uses line of
   sight, so nothing changes there.

**Not in this wave.** Dimming unexplored ground is a look and belongs to
Fable (`let vis = 1.0;` in `build_scene` is where it goes). How the alien
side knows where the squad is, is question 78.

**Tests to add.**
- `unseen_alien_is_not_seen_by_player_and_seen_one_is`.

**Bench drift:** none. **Self-test:** at risk only if its scripted click
targets an unseen unit; the lead re-runs it.

**Docs.** `STATUS.md`: strike "enemies show on unseen tiles".
`MECHANICS.md`: one line under sight.

---

### W14. Bench reports: shown against rolled, and event coverage

**Lane:** code. **Size:** medium. **Status:** READY.

**Why.** Package 0 promised three reports. One exists. The other two need
only data the bench already has and throws away.

**Read first.** `src/bench.rs`: `BenchConfig`, `parse_bench_args`,
`RoundEventCounter`, `run_bench_with_data` (it receives each battle's roll
log and drops it, bound as `_rolls`), `BenchReport`, `format_bench_report`,
`bench_report_to_json`. `src/dice.rs`: `Roll` (fields `who`, `what`, `odds`,
`roll`, `passed`).

**Files you may write.** `src/bench.rs`, `docs/CODE_MAP.md`.

**Change.**
1. **Shown against rolled.** For every `Roll` whose `odds` is a percentage
   check, add it to a bucket by its label (`what`) and its odds rounded
   down to the nearest 10. Each bucket keeps: tries, passes, sum of odds.
   After the run, for each bucket work out the expected passes (sum of
   odds divided by 100), the standard deviation
   `sqrt(sum of p * (1 - p))`, and `z = (passes - expected) / deviation`.
   Flag a bucket when `|z| > 3.0` and it has at least 30 tries. Flag any
   roll shown as 100 that failed, or shown as 0 that passed, whatever the
   count.
2. **Event coverage.** A fixed list of every event the rules can produce.
   Start it from the fields of `RoundEventCounter` and the labels seen in
   the dice log, written out as a constant array of names, for example:
   aimed hit, cover hit on scenery, cover hit on a friend, stray hit, stray
   kill, reaction shot, panic of each `PanicKind`, each `ReachAction`
   passed and failed, grenade, smoke, ground shot, withdraw, soldier lost
   alive of each `LostKind`, Bloat burst, choke stun, Kite mark, Kite daze,
   Lash indirect shot, Gorger eruption, radar reveal, magma blast, corpse
   eaten, spike broken, Cinder born, Cinder grown, wild turn. Count each
   over the run. Print every one with its count. Mark any at zero
   `NEVER FIRED`.
3. New flag `--bench-report <list>` with values `summary` (today's
   report, the default), `calibration`, `coverage`, `all`, separated by
   commas. Without the flag the output is exactly today's, so the baseline
   file does not change.
4. Add both reports to the JSON under new keys `calibration` and
   `coverage`, only when asked for.

**Tests to add** (in `bench::tests`).
- `calibration_flags_a_rigged_bucket_and_passes_a_fair_one`: feed the
  bucket code a hand-made roll list.
- `coverage_lists_every_event_name_once_and_marks_zeroes`.
- `default_report_is_unchanged_by_the_new_flag`.

**Bench drift:** none. **Self-test:** not at risk.

**Docs.** `CODE_MAP.md` Commands: the new flag. Then run
`--bench 200 --seed 2027 --bench-report all` and paste the flagged buckets
and the `NEVER FIRED` list into your report. Those are the next bugs.

---

### W15. Automatic build and test on every push

**Lane:** code. **Size:** small. **Status:** READY.

**Why.** The gate is run by hand. Seven waves were merged in one day on a
hand-run gate.

**Files you may write.** `.github/workflows/ci.yml` (new).

**Change.** One workflow, on `push` and `pull_request`, on
`ubuntu-latest`:
1. Install the packages macroquad links against:
   `libx11-dev libxi-dev libgl1-mesa-dev libasound2-dev`.
2. `cargo build --release --all-targets` with `RUSTFLAGS: -D warnings`.
3. `cargo test --release`.
4. `./target/release/defending_earth --bench 6 --seed 2027 > bench_now.txt`
   then `diff bench_now.txt checks/bench_6_seed2027.txt`.

Use only actions published by GitHub itself (`actions/checkout`). No
secrets, no caching of anything private. Do not add a job that launches
the game window.

**Done when.** The file exists and passes a YAML check
(`python3 -c "import yaml,sys; yaml.safe_load(open('.github/workflows/ci.yml'))"`).
The lead confirms the first run after the next push.

**Bench drift:** none. **Self-test:** not at risk.

---

### W16. Three scripted skill levels in the bench

**Lane:** code. **Size:** medium. **Status:** AFTER W11.

**Why.** Package 0: scripted players "at three skill levels: careless,
average, careful". There is one policy today.

**Read first.** `src/bench.rs`: `BenchConfig`, `parse_bench_args`,
`step_hearth_turn_headless`.

**Files you may write.** `src/bench.rs`, `docs/CODE_MAP.md`.

**The three players** (a test tool's design, decided here by the lead):

| Habit | careless | average | careful |
|---|---|---|---|
| Shot choice | always snap | snap under 6 squares, aimed beyond | aimed when the shown odds gain 15 or more, else snap |
| Minimum shown odds to fire | any | 20 | 35 |
| Friend on the line of fire | fires anyway | fires anyway | does not fire |
| Kneels before firing | never | when it has the time units | always, if it can still fire after |
| Ends turn on OVERWATCH | never | when it has time units for one snap shot | always keeps enough for one snap shot |
| Grenades | never | at 2 or more enemies within the blast | same, and never within the blast of a friend |
| Trauma kit | never | when hurt below half | when hurt at all, before moving |
| Advance | straight at the nearest enemy | same | stops on the first square with cover between it and the enemy |
| Withdraw | never | never | when half the squad is down |

**Change.**
1. Add `enum BenchSkill { Careless, Average, Careful }` and a field on
   `BenchConfig`. New flag `--bench-skill careless|average|careful`.
   **The default is the policy that exists today, unchanged**, under a
   fourth value `Legacy`, so the baseline file does not move.
2. Write the table above as one struct of knobs (`SkillKnobs`) with three
   constant values, and make `step_hearth_turn_headless` read the knobs.
3. The report's header prints the skill.

**Tests to add.**
- `careful_never_fires_through_a_friend`.
- `careless_never_goes_on_overwatch`.
- `each_skill_is_deterministic_for_a_seed`.

**Bench drift:** none at the default. **Self-test:** not at risk.

**Docs.** `CODE_MAP.md` Commands. In your report, give win rate and losses
per battle for each skill over `--bench 200 --seed 2027`.

---

### W17. A mission goal field (no change in play)

**Lane:** code. **Size:** small. **Status:** READY.

**Why.** Package 1a: "each mission gets a kind, a gravity value and a
goal". The kind and the gravity exist. The goal does not, and packages 7
and 8 need missions that are not won by killing everything.

**Read first.** `src/main.rs`: `MissionSpec`, `kind_and_gravity_for`.
`src/data.rs`: `MissionKind`. `src/tactical/actions.rs`: `check_end`.
`src/tactical.rs`: `alive_aliens`.

**Files you may write.** `src/data.rs`, `src/main.rs`, `src/tactical.rs`,
`src/tactical/actions.rs`, `src/bench.rs`, `src/fx_lights.rs` (a test
literal only).

**Change.**
1. In `data.rs`, beside `MissionKind`, add
   `pub enum MissionGoal { EliminateAll }` with `#[derive(Clone, Copy, PartialEq, Debug)]`
   and a `Default` of `EliminateAll`. Only this one value. Rescue and
   scripted goals are added by package 7.
2. Add `pub goal: MissionGoal` to `MissionSpec`.
3. Every place that builds a `MissionSpec` by listing its fields must set
   it. Find them all with `grep -rn "MissionSpec {" src/`. At `de28d23`
   there are seven: `launch_selected_site` and the `--demo` block in
   `main.rs`, `start_selftest` in `actions.rs`, the bench's spec builder in
   `bench.rs`, one test in `fx_lights.rs`, two test helpers in
   `tactical.rs`.
4. Copy the goal onto `Battle` when the battle is made, and in `check_end`
   wrap today's test in `match self.goal { MissionGoal::EliminateAll => { .. } }`.

**Tests to add.** `mission_goal_defaults_to_eliminate_all_and_ends_as_before`.

**Bench drift:** none. **Self-test:** not at risk.

**Docs.** `CODE_MAP.md`; `tools/symbols.sh`.

---

### W18. Enemy units stop pointing at soldier 0

**Lane:** code. **Size:** small. **Status:** READY.

**Why.** Package 1c. Every unit has `soldier_idx: usize`, and aliens and
Cinders carry 0, which is a real soldier's number. Every use is guarded by
`is_hearth_soldier()` today, so nothing is wrong yet. One missed guard
would mark soldier 0 dead.

**Read first.** `src/tactical.rs`: `Unit`, `is_hearth_soldier`. Find every
use: `grep -rn "soldier_idx" src/`.

**Files you may write.** `src/tactical.rs`, `src/tactical/actions.rs`,
`src/tactical/scene.rs`, `src/tactical/hud.rs`, `src/bench.rs`,
`src/main.rs`.

**Change.** `soldier_idx` becomes `Option<usize>`. Soldiers get
`Some(i)`. Aliens, Cinders, civilians and test units get `None`. At each
use, replace the guard-and-index pair with `if let Some(si) = u.soldier_idx`.
`is_hearth_soldier()` stays and now also requires `soldier_idx.is_some()`.

**Tests to add.** `alien_units_carry_no_soldier_index`.

**Bench drift:** none. **Self-test:** not at risk.

---

### W19. Separate dice for world, recruits, crews and spotting

**Lane:** code. **Size:** medium. **Status:** AFTER W09.

**Why.** One campaign dice stream is shared by everything. Hiring a soldier
a minute earlier changes every later enemy craft and crew. The fifth
session decided the campaign replays from its seed. The spotting stream is
needed before any passive check (the buried Gorger) is added to a battle.

**Read first.** `src/dice.rs` (all of it). `src/data.rs`:
`isolated_soldier_rng` (it has its own copy of `mix64`). `src/main.rs`:
every use of `self.dice` and `game.dice`
(`grep -n "\.dice\." src/main.rs src/dogfight.rs src/base.rs`):
`make_soldier`, `hire_recruit`, `spawn_ufo`, `roll_alien_with_dice`,
`run_monthly_review`, `daily_tick`. `src/tactical.rs`: where `Battle.dice`
is made (`Dice::for_battle`).

**Files you may write.** `src/dice.rs`, `src/data.rs`, `src/main.rs`,
`src/dogfight.rs`, `src/base.rs`, `src/tactical.rs`, `src/bench.rs`.

**Change.**
1. In `dice.rs`, make `mix64` `pub(crate)` and delete the copy inside
   `isolated_soldier_rng`, which calls the shared one.
2. Add `Dice::child(campaign_seed: u64, tag: u64) -> Dice`, seeded with
   `mix64(campaign_seed ^ tag)`. Add named tags:
   `TAG_WORLD`, `TAG_RECRUIT`, `TAG_CREW`, `TAG_SPOT`, `TAG_DOGFIGHT`.
3. In `Game`, replace the single `dice` with `world_dice` (enemy craft
   appearing, monthly review, sabotage), `recruit_dice` (making and hiring
   soldiers) and `dogfight_dice` (interception). All are made in
   `new_campaign` from `campaign_seed`.
4. A mission's alien crew is rolled from
   `Dice::child(campaign_seed, TAG_CREW ^ site_id)`, where `site_id` is a
   counter of sites created in this campaign (add `sites_created: u32` to
   `Game`). So a crew depends on the seed and the site, not on what was
   clicked before.
5. Add `spot_dice: Dice` to `Battle`, made from
   `Dice::child(campaign_seed, TAG_SPOT ^ battle_number as u64)`. Nothing
   uses it yet. Its log is appended to the battle's roll log under its own
   labels.
6. Trait dealing stays as it is (`isolated_soldier_rng`).

**Tests to add.**
- `hiring_a_soldier_does_not_change_the_next_enemy_craft`: two campaigns,
  same seed; one hires first; the next `spawn_ufo` matches.
- `crew_for_a_site_depends_only_on_seed_and_site_number`.
- `spot_dice_draws_do_not_move_battle_dice`.

**Bench drift:** expected, once. The bench rolls crews, so its report
changes. Re-make `checks/bench_6_seed2027.txt` and say so. **Self-test:**
not at risk (battle dice are untouched), the lead re-runs it.

**Docs.** `CODE_MAP.md` "Random numbers"; `MECHANICS.md` if it describes
the dice.

---

### W20. Pull campaign state out of `Game`

**Lane:** code. **Size:** large. **Status:** AFTER W19.

**Why.** Decided in the fifth session: "campaign state (only what a save
holds) is separated from window, sound, screen and debug things." `Game`
mixes about 25 campaign fields with interface, sound, globe and debug
fields. Saves, the campaign bench and multiplayer all wait on this.

**Read first.** `src/main.rs`: `pub struct Game` (every field and its
comment), `new_campaign`, `Base`. `LORE.md`, "Fifth session", "Saves".

**Files you may write.** Every file in `src/`. This is a rename across the
code base and nothing else.

**Change.**
1. New file `src/campaign.rs` with `pub struct CampaignState`. Move into it
   every field of `Game` that a save must hold. Decide field by field with
   this test: "if the player quit now and came back, must this be the
   same?" That covers: campaign type, `campaign_seed`, `date`, speed and
   paused, funds, the nations and their funding, `soldiers`, `kia`,
   `lost_soldiers`, `story_flags`, the base (`Base`: grid, facilities,
   stores, materials, meals, infection, captives, research, production,
   craft), enemy craft and sites on the map, `missions_won`,
   `water_missions`, `battles_started`, `sites_created`, the dice streams,
   `clock_carry`, `spawn_timer`, the last monthly report, `game_over`,
   `won`. Not moved: `screen`, anything of `ui`, `audio`, `globe`, `gfx`,
   toasts, flashes, the log's on-screen age, the selected tab or soldier,
   every `dbg_*` field, `pool` (it is its own file), the last debrief's
   roll log.
2. `Game` gets one field `pub c: CampaignState`. Every `g.soldiers`
   becomes `g.c.soldiers`, and so on. Let the compiler find them.
3. Free functions that already take the pieces they need (the block of
   `pub(crate) fn` at the end of `main.rs`: `run_monthly_review`,
   `run_daily_hunger_and_wounds`, `run_daily_scrub_and_infection`,
   `apply_post_battle_outcome_to_roster`, and the rest) move to
   `campaign.rs` unchanged.
4. No behaviour changes. No function body changes except field paths.

**Do in three commits' worth of steps** so each one builds: (a) the struct
and the base fields; (b) soldiers and records; (c) map, sites, dice and the
moved free functions.

**Tests to add.** None new. All 117 and more must still pass.

**Bench drift:** none. **Self-test:** not at risk; the lead re-runs it and
plays one month by hand.

**Docs.** `CODE_MAP.md`: new file row, and the "On screen / in code" table
(`Base.lattice` and `Base.electrolyte` keep their names). `tools/symbols.sh`.

---

### W21. Campaign actions out of the drawing code

**Lane:** code. **Size:** large. **Status:** AFTER W20.

**Why.** Decided in the fifth session: "campaign actions (hire, build,
research, make, buy, sell) move out of the drawing code into one place."
Today each one is carried out inside the function that draws its button.
The bench cannot press a button.

**Read first.** `src/base.rs`: `draw_soldiers` (hire, loadout),
`draw_facilities` (build), `draw_research`, `draw_workshop`, `draw_market`
(buy, sell), `draw_fleet`, `draw_launch`. `src/main.rs`:
`launch_selected_site`, `hire_recruit`, `equip_default`.
`src/dogfight.rs`: `finish_combat`.

**Files you may write.** `src/campaign.rs`, `src/base.rs`, `src/main.rs`,
`src/dogfight.rs`.

**Change.**
1. In `campaign.rs` add `pub enum CampaignCommand` with one value per
   action the player can take outside a battle: `Hire`, `Dismiss(soldier)`,
   `SetLoadout { soldier, weapon, grenades, smoke, medkits, knife }`,
   `AssignToCraft { soldier, on }`, `Build { facility, cell }`,
   `StartResearch(topic id)`, `StopResearch`, `StartProduction { blueprint id, count }`,
   `Buy { item, count }`, `Sell { item, count }`, `BuyCraft`, `ArmCraft`,
   `Launch { site, craft }`, `Intercept { craft, target }`, `SetSpeed`,
   `SetPaused`. Take the exact list from the buttons that exist; add no
   action the game does not have.
2. Add `pub fn apply(c: &mut CampaignState, data: &GameData, cmd: CampaignCommand) -> Result<Vec<CampaignEvent>, Refusal>`.
   Move each button's effect into its arm, unchanged. `Refusal` is a plain
   enum of reasons (no money, no room, no stock, not researched).
   `CampaignEvent` is a plain record of what happened, for the log.
3. Each button in `base.rs` now does only this: build the command, call
   `apply`, show the event or the refusal as a toast, play the sound.
4. "Things are found by id, not by position in a list" (same decision):
   where a command names a soldier or a craft, use a stable id. Add
   `id: u32` to `Soldier`'s history block if there is none
   (`grep -n "soldier_id\|pool_id" src/data.rs` first; reuse what exists).

**Tests to add** (in `campaign.rs`).
- One test per command: it changes the state as the button did.
- `refusals_change_nothing`.

**Bench drift:** none. **Self-test:** not at risk; the lead clicks through
every base tab once.

**Docs.** `CODE_MAP.md`.

---

### W22. The campaign runs with no window

**Lane:** code. **Size:** medium. **Status:** AFTER W21.

**Read first.** `src/main.rs`: `Game::update` (the situation-map block),
`update_ufos`, `daily_tick`, `monthly_tick`, `finish_battle_with_outcome`.

**Files you may write.** `src/campaign.rs`, `src/main.rs`.

**Change.**
1. `pub fn advance(c: &mut CampaignState, data: &GameData, minutes: i32) -> Vec<CampaignEvent>`
   in `campaign.rs`: the clock, enemy craft appearing and moving, the daily
   and monthly ticks. Move the rule parts of `update`, `update_ufos`,
   `daily_tick` and `monthly_tick` into it. What stays in `main.rs` is
   toasts, sounds and screen changes, driven by the returned events.
2. `pub fn apply_battle_outcome(c: &mut CampaignState, data: &GameData, outcome: PostBattleOutcome, ..) -> Vec<CampaignEvent>`:
   the rule part of `finish_battle_with_outcome`. The pool save and the
   screen change stay in `main.rs`.
3. The five loose values that travel beside `PostBattleOutcome` today move
   inside it, so a finished battle hands the campaign one record, as
   decided.

**Tests to add.** `thirty_days_advance_with_no_window_reaches_a_monthly_report`.

**Bench drift:** none. **Self-test:** at risk (end of battle); lead re-runs.

---

### W23. The save file

**Lane:** code. **Size:** medium. **Status:** AFTER W20.

**Why.** There is no save. Decided in the fifth session.

**Read first.** `src/pool.rs`: `resolve_pool_path_for_os`, `look_to_json`,
`load_pool_from`, `save_pool_to`. This is the pattern to copy: hand-written
`serde_json::Value` building and reading, no derive (`serde` itself is not
a dependency and is not to be added without asking). `LORE.md`, "Fifth
session", "Saves".

**Files you may write.** `src/save.rs` (new), `src/campaign.rs`,
`src/data.rs`, `src/dice.rs`, `src/main.rs` (the `mod` line only).

**Change.**
1. `src/save.rs`: `pub struct SaveEnvelope { format: u32, game_version: String, saved_at: String, iron_man: bool, fixed_dice: bool, finished: bool, campaign: CampaignState }`.
   `SAVE_FORMAT: u32 = 1`.
2. `to_json` and `from_json` for `CampaignState` and everything inside it,
   written by hand in the style of `pool.rs`. Add `to_json`/`from_json`
   beside each struct it contains (`Soldier`, `SoldierHistory`, `Base`,
   sites, enemy craft, `Dice`).
3. `Dice` needs to be saved and restored: add `Dice::cursor() -> u64` and
   `Dice::from_cursor(u64)` that expose the generator's inner state.
4. Where saves live: beside the pool file, in a `saves/` folder under the
   same per-user data folder that `resolve_pool_path_for_os` returns.
   Never inside the repository or the current folder.
5. Writing is atomic: write `<name>.tmp`, flush and sync it, then rename
   it over `<name>.json`.
6. Loading refuses any file whose `format` is not `SAVE_FORMAT`, with the
   message "This save was made by a different version of the game and
   cannot be loaded." It never loads half a file: any missing field is a
   refusal.
7. No screen and no key yet. That is W24.

**Tests to add** (in `save.rs`).
- `campaign_round_trips_through_json_unchanged`: make a campaign, advance
  40 days with `campaign::advance`, save, load, compare field by field.
- `a_wrong_format_number_is_refused`.
- `a_truncated_file_is_refused_and_the_old_file_survives`.
- `dice_continue_identically_after_a_round_trip`.
- `save_path_is_never_inside_the_repository`.

**Bench drift:** none. **Self-test:** not at risk.

**Docs.** `CODE_MAP.md`: "Save and load". Saves live outside the
repository, so `.gitignore` needs no change.

---

### W24. Save and load screens, autosave

**Lane:** eye for the layout, then code. **Status:** AFTER W23, ASK Q33
(how many save slots).

Fable lays out the screens with the owner. The build card is written then.
Anchors: `Screen` enum and `draw_title` in `src/main.rs` (CONTINUE and LOAD
buttons), the base screen's top bar in `src/base.rs` (SAVE), the start of
each battle turn in `start_player_turn` in `src/tactical.rs` (autosave,
which also needs the battle itself written to the file: a `BattleSave`).

---

### W25. IRON MAN MODE and FIXED DICE

**Lane:** code. **Status:** AFTER W24.

Decided in the fifth session; both names are in `NAMES.md`. Anchors:
`draw_campaign_select` in `src/main.rs`, beside the call to `draw_seed_bar`
(two tick boxes, locked once the campaign starts); `SaveEnvelope.iron_man`
and `.fixed_dice`; `campaign::apply` (IRON MAN saves after every command);
`Battle.dice` (with FIXED DICE off, the battle dice are re-seeded from the
clock on load; with it on, they continue from the saved cursor). A finished
IRON MAN campaign sets `finished: true` and can be opened to look at but
not played.

---

### W26. The campaign bench and agent play

**Lane:** code. **Status:** AFTER W22, W16.

- `--bench-campaign [N]`: N whole campaigns from N seeds, each driven by a
  scripted player sending `CampaignCommand`s and fighting each battle with
  the chosen `--bench-skill`. Report: won or lost, months played, money at
  each month end, soldiers lost, missions won, freed Tenders alive at the
  end. Anchors: `try_run_cli_from_env`, `parse_bench_args`,
  `run_single_battle_headless` in `src/bench.rs`; `campaign::advance` and
  `apply`.
- `--agent-play`: a text loop on standard input and output. The game prints
  the situation; one line typed in is one command; the result is printed.
  It uses the same commands as the buttons. A battle turn uses the same
  functions the scripted squad calls. No window is opened.

The scripted campaign player's habits (what it builds and researches
first) are designed by the lead when this wave is cut into a full card.

---

### W27. Traits travel into the battle and can be revealed

**Lane:** code. **Size:** medium. **Status:** READY.

**Why.** A soldier's strength and fear are dealt and stored on the
campaign side only. A battle unit does not know them, so no rule can read
them, and nothing can ever reveal them. This wave is plumbing: afterwards a
rule can ask a unit for its strength, and one call reveals a trait.

**Read first.** `src/data.rs`: `Strength`, `Fear`, `deal_soldier_traits`,
`SoldierHistory` (the fields that hold the strength, the fear and the two
"seen" marks). `src/tactical.rs`: `Unit`; every place a `Unit` is built
(`grep -n "Unit {" src/tactical.rs src/tactical/*.rs src/bench.rs`): the
soldier loop and the alien loop in `Battle::new_headless`, the Cinder birth
near `resolve_bloat_burst`, and the test helper; `TurnEvent`;
`play_turn_events`. `src/tactical/actions.rs`:
`resolve_post_battle_outcome`.

**Files you may write.** `src/tactical.rs`, `src/tactical/actions.rs`,
`src/bench.rs`, `src/data.rs`.

**Change.**
1. Add to `Unit`: `strength: Option<Strength>`, `fear: Option<Fear>`,
   `strength_seen: bool`, `fear_seen: bool`, and
   `earned: Vec<EarnedTrait>`. Soldiers copy them from their history when
   the battle is built. Everything else gets `None`, `false`, empty.
2. Add to `TurnEvent` two values: `StrengthRevealed { unit, strength }` and
   `FearRevealed { unit, fear }`.
3. Add to `Battle`:
   `pub fn reveal_strength(&mut self, unit_idx: usize) -> Option<TurnEvent>`
   and `reveal_fear` the same. Each returns the event the first time and
   `None` after, and sets the unit's "seen" mark.
4. `play_turn_events` shows a revealed trait as one line in the battle log,
   using the name the enum already returns for the soldier screen. Add no
   new wording.
5. In `resolve_post_battle_outcome`, in the loop over soldiers, copy each
   unit's two "seen" marks back to that soldier's history. A mark is only
   ever turned on, never off.
6. Nothing calls `reveal_*` yet except tests. W28 and W29 add the callers.

**Tests to add.**
- `soldier_units_carry_their_dealt_strength_and_fear`.
- `reveal_returns_an_event_once_and_marks_the_unit`.
- `seen_marks_are_written_back_after_the_battle`.
- `aliens_and_civilians_carry_no_traits`.

**Bench drift:** none (no roll is added). **Self-test:** not at risk.

**Docs.** `CODE_MAP.md` package 3 notes. `STATUS.md` line.

---

### W28. The four land fears bite

**Lane:** code. **Status:** AFTER W27, ASK Q20 (what a fear does when it
bites), Q70 (how much each kind of light steadies the fear of the dark),
Q13 (whether a soldier's own CORED weapon sets off the fear of the Glow).

**What is decided.** A fear bites only where the feared thing is present.
Standing in light steadies the fear of the dark, except that fire light
does not help a soldier who also fears fire. The first bite reveals the
fear (W27).

**Anchors.**
- `apply_fear_turn_hook` in `src/tactical.rs`: an empty function today,
  called from `resolve_turn_start` after the morale recovery and before the
  panic check. That order is right: a hit lands after the +15 and before
  the test. It must return `Vec<TurnEvent>` so it can report.
- `unit_in_steadying_light` in `src/tactical.rs`: returns one yes or no. It
  must return what kind of light (`None`, `Flashlight`, `Fire`, `Flare`,
  `Daylight`), and it does not yet count the soldier's own flashlight or
  any flare.
- Detecting each fear: the dark, from the same daylight test
  `unit_in_steadying_light` uses; fire, a tile with `Tile.fire > 0` within
  a named number of squares; tight spaces, a count of blocked neighbours
  (`Tile.obstacle`, `Tile.h`) among the 8 around the soldier; the Glow, a
  tile with `Tile.pool > 0` in sight, or a unit with `status.melt > 0` in
  sight (needs W43 before it can ever happen).
- Morale recovery is `+15` a turn and panic is tested below 50, both in
  `resolve_turn_start` and `resolve_unit_panic`. A fear must cost more than
  15 to matter.

---

### W29. The eight strengths and the earned traits take effect

**Lane:** code. **Size:** large. **Status:** AFTER W27. Every rule and
starting number is in `LORE.md`, "Eleventh session", tables "Strengths" and
"Earned traits". Build it as three smaller jobs, in this order. Run the
gate after each.

**Read first.** That part of `LORE.md`. `src/data.rs`: `Strength`,
`EarnedTrait`, `hit_chance`, `evaluate_earned_traits`, `SoldierHistory`.
`src/tactical.rs`: `aim_odds`, `resolve_unit_panic`, `side_morale_loss`,
`resolve_turn_start`, `kill_unit`, `Unit`. `src/tactical/actions.rs`:
`resolve_reach`, `hit_unit_with_power`, `resolve_shot`, `resolve_move`,
`resolve_heal` (after W31; before it, `use_trauma_kit`).

**Files you may write.** `src/data.rs`, `src/tactical.rs`,
`src/tactical/actions.rs`, `src/main.rs`, `src/bench.rs`, `MECHANICS.md`,
`mechanics.json`.

**Rules for all three jobs.**
- Every number from the tables is a named constant in one block at the
  top of `src/tactical.rs`, each marked `// to settle (bench)`, for
  example `BRAVE_PANIC_BELOW: i32 = 35`.
- Each rule reads the unit's `strength` or `earned` (from W27). A unit
  with none behaves exactly as today.
- **Reveal.** The first time a strength changes an outcome, call
  `reveal_strength` (W27) and push the event it returns. "Changes an
  outcome" means: the rule's branch ran **and** the result differs from
  what it would have been without the strength. Earned traits are never
  hidden and are not revealed.
- Add no new dice roll except the two named below.

**Job A: aim.** All in `aim_odds`, except STEADY.

| Trait | Anchor | Change |
|---|---|---|
| STEADY | `hit_chance` in `data.rs` | A new argument `steady: bool`. When true, `health_mod` is 100. Reveal when the soldier fires while hurt or wounded |
| RECKLESS (aim) | `aim_odds` | -15 while `under_fire`. New `under_fire: bool` on `Unit`: set in `resolve_shot` on the **target** of any enemy shot, hit or miss; cleared at the start of that unit's own side's turn in `resolve_turn_start` |
| SUPERSTITIOUS (aim) | `aim_odds` | +1 for each mission with the same weapon, up to +10. New fields in `SoldierHistory`: `weapon_carried: usize` and `missions_with_weapon: u32`. After each battle (in `apply_post_battle_outcome_to_roster`): if the soldier's weapon is the same, add 1; if not, set the weapon and the count to 1 |
| LONER | `aim_odds` | +10 with no living squadmate within 4.0 squares. -5 with two or more within 2.0 squares |
| LONE SURVIVOR | `aim_odds` | +5 |
| DEADEYE | `aim_odds` | +5 when the mode is aimed |
| BREACH VETERAN | `shot_detail` (it knows the target) | +10 when the target is within 3.0 squares |

**Job B: morale, panic and Reach.**

| Trait | Anchor | Change |
|---|---|---|
| BRAVE | `resolve_unit_panic` | The test `morale >= 50` uses 35 for this unit. Reveal when morale is from 35 to 49 at the test |
| SHELL-SHOCKED | `resolve_unit_panic` | The same test uses 65 |
| IRON NERVE | `resolve_unit_panic` | `hold_odds` is 15 higher |
| COLD (deaths) | `side_morale_loss` | This unit loses nothing. Reveal the first time it is skipped |
| SUPERSTITIOUS (deaths) | `side_morale_loss` | The loss is doubled when the unit is within 4.0 squares of the one who died. The function needs the dead unit's square as a new argument |
| COLD (squadmates) | the +15 morale recovery in `resolve_turn_start` | A unit with a living COLD squadmate within 3.0 squares recovers 10. A COLD unit does not affect itself |
| COLD, EMPATH (Reach) | `resolve_reach`, where `defence` is worked out | +20 for COLD, -20 for EMPATH. Reveal when the changed defence flips the result |
| EMPATH (civilians) | `kill_unit` | When a civilian dies in this unit's line of sight, it loses 15 morale. Has no effect until civilians exist (W42) |
| SHELL-SHOCKED wearing off | `evaluate_earned_traits` in `data.rs` | New field `missions_since_panic: u32` in `SoldierHistory`: 0 after a battle with a panic, else +1. At 5, remove SHELL-SHOCKED and set `times_panicked` to 0 so it is not earned again at once |

**Job C: actions.**

| Trait | Anchor | Change |
|---|---|---|
| RECKLESS (movement) | the time-unit refill in `resolve_turn_start` | +15 percent of base time units when the unit has line of sight to a living enemy at the start of its turn. Reveal then |
| PROTECTIVE (return shot) | `hit_unit_with_power`, after a unit is hit | For each living PROTECTIVE unit on the victim's side, other than the victim, with line of sight to both the victim and the attacker and enough time units for a snap shot: one `resolve_shot` in snap mode at the attacker, with +15 aim, paid from its own time units. It does not need to be on OVERWATCH. At most one such shot per PROTECTIVE unit per enemy turn. Reveal on the first |
| PROTECTIVE (running to the fallen) | `resolve_turn_start`, before the player gets control | If a squadmate in sight went down since this unit's last turn: one roll, label `"protective hold"`, odds equal to the unit's own morale. On a fail, the unit walks with `path_toward` to the nearest free square beside the fallen, spending the time units the walk costs, as a `TurnEvent` |
| FIELD SURGEON | `resolve_heal` | 18 hit points, not 12 |
| APEX HUNTER | `hit_unit_with_power` | Damage times 1.15 when the target's kind is the Maul, the Gorger, the taker or the builder (land kinds 3, 7, 5, 6) |

**Tests to add.** One test for each row above, named for the trait and the
effect, for example `brave_does_not_test_panic_at_40_morale`,
`cold_loses_no_morale_when_a_squadmate_dies`,
`protective_fires_back_once_per_enemy_turn`,
`shell_shock_wears_off_after_five_calm_missions`. Also
`a_soldier_with_no_strength_behaves_exactly_as_before`, and one reveal
test per job: `a_strength_is_revealed_only_when_it_changes_the_result`.

**Bench drift:** expected in each job (bench soldiers are dealt traits).
Re-make the baseline after each job and say which lines moved. Then run
`--bench 300 --seed 2027 --bench-report coverage` (after W14) and report
any strength whose reveal is `NEVER FIRED`.

**Self-test:** at risk. Its soldier 0 is dealt a strength. The lead
re-runs it after each job; if its result moves, that is expected once and
the stored result is re-made on purpose.

**Docs.** `MECHANICS.md`: a strengths section and an earned-traits section
with the two tables. `mechanics.json`: every new constant. `STATUS.md`.

---

### W30. Ribbons count real events; pace set with the bench

**Lane:** code. **Size:** medium. **Status:** READY.

**Why.** The decided rule (`LORE.md`, sixth session; package 3f): "Only
uses that matter count. Healing a real wound, hitting an enemy, a grenade
that hurts something." And: "Reaching the top level should take the whole
campaign." Today several ribbons are guessed, capture credit goes to the
whole squad, soldiers are matched by name, and level 5 takes 5 battles.

**Read first.** `src/main.rs`: `award_post_battle_ribbons`. `src/data.rs`:
`SoldierBattleDeeds`, `award_soldier_ribbons`, `RibbonKind`,
`RIBBON_LEVEL_THRESHOLDS`, `ribbon_points_for_deed_count`, `RibbonAward`.
`src/tactical.rs`: `ShotEvent`, `MoveEvent` (it has a reaction-shot value),
`TurnEvent`, `Incident`. `src/tactical/actions.rs`: `resolve_shot`,
`resolve_melee`, `resolve_explosion`, `resolve_throw`, `use_trauma_kit`,
`resolve_reach`, `resolve_move`, `kill_unit` in `tactical.rs`.

**Files you may write.** `src/tactical.rs`, `src/tactical/actions.rs`,
`src/data.rs`, `src/main.rs`, `src/bench.rs`, `MECHANICS.md`,
`mechanics.json`.

**Change.**
1. Add to `Unit` a small block `deeds: UnitDeeds` of plain counters, filled
   **as the events happen**, inside the resolve functions:

   | Counter | Counted where | Counts when |
   |---|---|---|
   | `rifle_hits`, `shotgun_hits` | `resolve_shot` | an aimed hit does damage above 0, by the weapon that fired (`Cat` of the weapon; a shotgun counts once per shell, not per pellet). RIFLE covers every firearm that is not a shotgun, as today |
   | `knife_hits` | `resolve_melee` | a soldier's melee hit does damage above 0 |
   | `blast_hurts` | `resolve_explosion` | a blast the soldier caused damages at least one enemy. A smoke grenade never counts |
   | `wounds_treated` | `use_trauma_kit` | the kit raised hit points or closed a wound. A kit used at full health counts nothing |
   | `reaction_hits` | `resolve_move` | this unit's overwatch reaction shot hit |
   | `first_sightings` | `compute_visibility` | this soldier's move was the one that first put an enemy in the squad's sight this battle (SCOUT is "spotting enemies first", `LORE.md`) |
   | `reach_successes` | `resolve_reach` | the roll passed. A failed attempt counts nothing |
   | `captures` | where a unit is knocked out, in `hit_unit_with_power` and `resolve_explosion` | the soldier whose hit took a Tender, Lash or Regent to knockout |
   | `beast_kills` | `kill_unit` | the killer of a Gorger, Kite, Bloat, Maul, Cinder, taker or builder |
   | `lucky` | `resolve_shot`, `fly_stray` | a stray kill; an aimed hit at shown odds of 25 or less; surviving a friendly-fire hit; surviving an enemy aimed shot at shown odds of 75 or more that missed |

2. `resolve_post_battle_outcome` copies each soldier's `UnitDeeds` into the
   outcome, keyed by the soldier's index, not the name.
3. `award_post_battle_ribbons` reads those counters. Delete the reading of
   the roll log by name and the two stand-ins for SCOUT and OVERWATCH.
   SURVIVOR keeps its rule (hurt, and the squad took losses).
4. The deed text saved in `RibbonAward` names the real event that tipped
   the level, built from the counter that moved, for example "third
   reaction hit of the mission".
5. Leave `RIBBON_LEVEL_THRESHOLDS` and `ribbon_points_for_deed_count` as
   they are in this step. Then run
   `--bench 300 --seed 2027 --bench-skill average` (after W16; before it,
   the default player) with a new line in the report: for each ribbon, the
   mean points gained per soldier per battle. From those means, propose
   thresholds so that level 5 of a soldier's main ribbon takes about 40
   battles and level 1 about 2. Put the proposal in your report. **Do not
   change the constants.** The owner and the lead set them.

**Not counted yet.** Saving civilians (needs W42).

**Tests to add.**
- `a_kit_used_at_full_health_earns_no_medic_point`.
- `only_the_captor_gets_capture_credit`.
- `two_soldiers_with_the_same_name_keep_separate_deeds`.
- `a_smoke_grenade_earns_no_explosives_point`.
- `overwatch_ribbon_counts_reaction_hits_only`.

**Bench drift:** none (no roll added; counting only). **Self-test:** not
at risk.

**Docs.** `MECHANICS.md`: a ribbons section with the table above.
`mechanics.json`: the thresholds. `STATUS.md` line.

---

### W31. Heal another soldier

**Lane:** code. **Size:** small. **Status:** READY.

**Why.** The trauma kit treats only the soldier holding it. The design
catalogue lists "heal another" as a soldier motion, the MEDIC ribbon is for
"healing a real wound", and the GUARDIAN citation is about "a soldier they
healed this battle". None of that can happen.

**Read first.** `src/tactical/actions.rs`: `use_trauma_kit` (10 time
units, +12 hit points, one wound closed), `handle_input`.
`src/tactical/hud.rs`: the trauma kit button in `draw_hud`.

**Files you may write.** `src/tactical/actions.rs`, `src/tactical.rs`,
`src/tactical/hud.rs`, `src/bench.rs`, `MECHANICS.md`, `mechanics.json`.

**Change.**
1. `pub fn resolve_heal(&mut self, data: &GameData, medic: usize, patient: usize) -> Result<HealEvent, Refusal>`.
   Same cost and same effect as today. The patient must be the medic, or a
   living friendly unit on one of the 8 squares next to the medic. Refuse
   with nothing spent when the medic has no kit, too few time units, or
   the patient is not adjacent. The numbers 10, 12 and 1 become named
   constants.
2. `use_trauma_kit` becomes a call to `resolve_heal(idx, idx)`.
3. The unit that was healed remembers who did it:
   `healed_by: Option<usize>` on `Unit` (GUARDIAN will read it).
4. Input: with the kit button armed, a click on an adjacent friend heals
   that friend; a click on the medic's own square, or pressing the button
   twice, heals the medic as now. Use the two-press pattern the WITHDRAW
   button already uses.
5. The scripted squad in the bench heals an adjacent wounded friend when
   its own rule would have healed itself and it is not hurt.

**Not in this wave.** A knocked-out soldier cannot be treated: that is
W32.

**Tests to add.**
- `heal_adjacent_friend_spends_the_medics_kit_and_time`.
- `heal_refused_when_not_adjacent_spends_nothing`.
- `healed_unit_remembers_its_medic`.

**Bench drift:** expected if the scripted squad's turn changes. Re-make the
baseline and say so. **Self-test:** not at risk.

**Docs.** `MECHANICS.md`, `mechanics.json`: the kit. `NAMES.md`: no new
name (the button keeps its name).

---

### W32. Wake and carry the unconscious

**Lane:** code. **Status:** ASK Q80 (how carrying works: what it costs,
whether the carrier can fire, how a soldier is woken).

**What is decided** (package 1a-2): an unconscious soldier "can be woken or
carried". **Anchors:** `is_stun_knockout` and `kill_unit` in
`src/tactical.rs` (a knocked-out unit goes through `kill_unit` with
`alive = false`, which is why nothing can act on it afterwards);
`resolve_heal` from W31; `resolve_withdraw` and
`resolve_post_battle_outcome` in `actions.rs` (both leave a knocked-out
soldier behind even when the body lies inside the craft: that part is a bug
and can be fixed without the answer, by counting a knocked-out soldier
whose square passes `is_in_evac_zone` as aboard).

---

### W33. The pool keeps a service record

**Lane:** code. **Size:** small. **Status:** READY.

**Why.** Decided in the sixth session: "The pool page keeps their full
service record: every ribbon and citation ever earned, campaigns served,
times fallen." The pool file holds only a count of deployments, raised when
the soldier arrives.

**Read first.** `src/pool.rs`: `PoolSoldier`, `PoolFile`, `look_to_json`
and the reader beside it, `load_pool_from`, `save_pool_to`,
`apply_pool_to_starting_roster`, `maybe_apply_pool_on_hire`, `draw_pool`.
`src/main.rs`: `finish_battle_with_outcome` (two places already save the
pool for `known_citations`), `apply_post_battle_outcome_to_roster`, the
place `game_over` is set.

**Files you may write.** `src/pool.rs`, `src/main.rs`.

**Change.**
1. Add to `PoolSoldier`: `best_ribbons: Vec<(RibbonKind, u8)>` (the highest
   level ever reached of each ribbon), `citations: Vec<CitationKind>`,
   `times_fallen: u32`, `missions_total: u32`. Bump `PoolFile.version`. A
   file of the old version loads with these empty; it is never refused.
2. `pub fn report_service(pool: &mut PoolFile, pool_id: u64, s: &Soldier, fell: bool)`
   merges a campaign soldier's record into the pool entry: the higher of
   each ribbon level, the union of citations, missions added, and
   `times_fallen + 1` when `fell`.
3. Call it for each pool soldier: after every battle (in the two places
   the pool is already saved), with `fell = true` for a soldier killed or
   lost in that battle; and when the campaign ends.
4. The pool page shows the record under the soldier: ribbon bars at their
   best level (`ui::draw_ribbon_bar`), citations by name, DEPLOYMENTS,
   missions, times fallen. Use only words already in `NAMES.md`. If a
   label is needed that is not there, stop with `UNDECIDED:`.
5. The title screen's SOLDIER POOL button (`draw_title` in `main.rs`) must
   do nothing under `--demo`, `--screenshot`, `--self-test`, `--ai-test`
   and `--bench`, the same test `start_interactive_campaign` makes.

**Tests to add** (in `pool::tests`).
- `service_report_keeps_the_best_ribbon_level`.
- `a_fallen_pool_soldier_stays_in_the_pool_with_one_more_fall`.
- `an_old_version_pool_file_loads_with_an_empty_record`.

**Bench drift:** none. **Self-test:** not at risk (the pool is off there).

**Docs.** `CODE_MAP.md` package 10; `STATUS.md` line.

---

### W34. The battle screen shows the worn portrait

**Lane:** code. **Size:** small. **Status:** READY.

**Why.** The six-stage portrait is drawn on the base screens, the memorial
and the pool page. The battle screen still draws the new-recruit face for
everyone.

**Read first.** `src/ui.rs`: `portrait` (it passes a default, unworn state
to the drawing), `portrait_worn`, `portrait_card`. `src/data.rs`:
`PortraitWear::from_soldier`. `src/tactical/hud.rs`: the two calls to
`ui::portrait` (`grep -n "portrait(" src/tactical/hud.rs`).

**Files you may write.** `src/tactical/hud.rs`.

**Change.** At both calls, look the soldier up through the unit's
`soldier_idx`, build `PortraitWear::from_soldier`, and call
`ui::portrait_worn` at the same place and size. A unit with no soldier
keeps today's call.

**Done when.** The gate passes. The lead takes one battle screenshot with
a veteran in the squad.

**Bench drift:** none. **Self-test:** not at risk (drawing only).

---

### W35. Shielding is noticed and recorded

**Lane:** code. **Size:** small. **Status:** READY.

**Why.** Decided in the eighth session, later part (`LORE.md`): "A soldier
in the line of fire makes an enemy shot at the friend behind them miss,
when the shot would have hit without them. The game notices and records it
on both soldiers." Nothing records it. What it is worth (bonds, GUARDIAN)
comes later; the record comes first.

**Read first.** `src/tactical/actions.rs`: `resolve_shot`, where the single
roll is split into bands (`round_outcome`, `RoundOutcome`, `RoundCause`,
`CoverKind::Friend`). `src/tactical.rs`: `Incident`, `IncidentKind`.
`src/data.rs`: `SoldierHistory`.

**Files you may write.** `src/tactical.rs`, `src/tactical/actions.rs`,
`src/data.rs`, `src/bench.rs`.

**Change.**
1. In `resolve_shot`: when the shooter is on the alien side, the target is
   one of our soldiers, and the roll lands in the band that belongs to a
   friendly unit standing on the line (`CoverKind::Friend`), the shot would
   have hit the target without that friend. Push an
   `Incident { kind: IncidentKind::Shielded, .. }` naming the shielder and
   the one shielded. `Shielded` is a new value of `IncidentKind`.
2. `SoldierHistory` gets two counters: `times_shielded_another` and
   `times_was_shielded`. `resolve_post_battle_outcome` adds to them from
   the incidents.
3. The debrief's INCIDENTS list already prints incidents; a shielding
   prints as "<shielder> took a shot meant for <shielded>". That sentence
   is new on-screen text: put it in `NAMES.md` under debrief text and flag
   it in your report for the owner to approve.
4. The bench summary counts shieldings.

**Tests to add.**
- `an_alien_shot_landing_in_a_friends_band_records_a_shielding_on_both`.
- `a_player_shot_through_a_friend_is_friendly_fire_not_shielding`.

**Bench drift:** the roll log is unchanged; the summary gains one line, so
re-make the baseline and say so. **Self-test:** not at risk.

---

### W36. The four citations take effect

**Lane:** code. **Status:** AFTER W31, ASK Q36 (the exact effect of each)
and Q86 (what counts as a door).

Unlocking and the BOOK OF CITATIONS are built. The four abilities are not.
Anchors, and what each needs first:

| Citation | Where | Needs first |
|---|---|---|
| RANGER: sees further; one free overwatch shot a turn | `compute_visibility` in `tactical.rs` (one fixed radius for everyone today); the reaction loop in `resolve_move` and `can_overwatch` in `actions.rs` | a per-unit sight range; a "free shot used this turn" mark on `Unit` |
| BREACHER: free first shot after a door or a blown wall | the time-unit cost in `resolve_shot` | a meaning for "door". The map has gaps in walls, not doors. A blown wall is known: `damage_obstacle` reports a cleared square |
| GUARDIAN: free reaction at anything attacking a soldier they healed | the reaction loop in `resolve_move`; `healed_by` from W31 | W31 |
| GHOST: unspotted, cannot be reacted to; leaves no footprints | the reactor filter in `resolve_move` | a "this enemy has spotted this soldier" state. Enemies use live line of sight and remember nothing |

---

### W37. Bonds, the partner-loss roll, friendly-fire after-effects, moment of the battle, footprints

**Lane:** code. **Status:** ASK Q41, Q42 (bonds and the roll), Q43 (how
the moment is picked), Q50, Q59 (bad traits and lost trust), Q37
(footprints).

Each becomes its own card when its question is answered. Anchors:
`apply_bond_turn_hook` in `src/tactical.rs` (empty; called each turn beside
the fear hook); `SoldierHistory` in `src/data.rs` (a bond record: partner
id and strength); `Incident` in `tactical.rs` and
`award_post_battle_ribbons` in `main.rs` (the friendly-fire record is
already passed there); `finalize` in `actions.rs` (it copies the roll log
and the incidents to `Game` for the debrief, which is where the moment is
picked) and `src/debrief_ui.rs` (where it is shown); footprints have no
code at all and would start as a per-tile mark on `Tile` in `tactical.rs`,
drawn in `build_scene`.

**Stories to raise with the owner here.** A soldier who was shielded and
then loses the shielder. A grudge after friendly fire that makes two
soldiers shoot worse beside each other. Tracks in snow that show where a
panicked soldier ran.

---

### W38. The Kite's mark lasts while the Kite can see

**Lane:** code. **Size:** small. **Status:** READY.

**Why.** The decided rule (package 4, Kite): "A Lash in range may shoot a
marked soldier it cannot see, for as long as the Kite can see them. Killing
the Kite, cover overhead, or smoke above ends the mark." The code wipes
every mark at the start of the alien turn and re-marks as each Kite acts.
Units act in list order, so a Lash listed before its Kite finds no mark and
never takes the shot.

**Read first.** `src/tactical.rs`: `resolve_turn_start` (the block that
clears `marked_by_kite` when the alien side starts), the function that
tests whether a mark still holds (it is used by the Lash's indirect shot in
`shot_detail`; find it with `grep -n "marked_by_kite" src/tactical.rs`).
`src/tactical/actions.rs`: `kite_mark_visible_target`,
`resolve_creature_ai_step` (the Kite and Lash arms).

**Files you may write.** `src/tactical.rs`, `src/tactical/actions.rs`.

**Change.**
1. Remove the wipe at the start of the alien turn.
2. A mark records which Kite made it:
   `marked_by_kite: Option<usize>` in place of the flag (the unit index of
   the Kite).
3. Add `pub fn refresh_kite_marks(&mut self)`: clear a mark when its Kite
   is dead, when the Kite has no line of sight to the soldier, or when the
   soldier's square holds smoke at or above the density that already
   blocks a mark. Call it at the start of both sides' turns and after every
   move in `resolve_move`.
4. "Cover overhead" has no meaning yet: the map has one height layer and
   no roofs. Leave a comment saying so, and do nothing for it.

**Tests to add.**
- `a_lash_listed_before_its_kite_still_gets_the_marked_shot`.
- `a_mark_ends_when_its_kite_dies`.
- `a_mark_ends_when_the_soldier_walks_out_of_the_kites_sight`.

**Bench drift:** expected (Lashes now take shots they could not). Re-make
the baseline and report the change in Lash indirect shots. **Self-test:**
not at risk (its battle has one Tender).

**Docs.** `MECHANICS.md`: the Kite.

---

### W39. Whether wild units hold a battle open

**Lane:** code. **Status:** ASK Q11.

Today victory comes when no unit of the alien side lives; wild units and
civilians are not counted. So breaking the last Maul's control spike wins
the battle on the spot, with an angry Maul still on the field. **Anchor:**
`check_end` in `src/tactical/actions.rs`, and `alive_aliens` in
`src/tactical.rs` (the comment above it is marked "to settle").

**Story to raise with the owner.** If wild units hold the battle open, a
squad that frees a Maul must then outrun it or kill it. If they do not, the
player can win by turning the enemy's own beast.

---

### W40. The alien side can take a soldier

**Lane:** code. **Size:** medium. **Status:** READY (rules decided
2026-12-24, `LORE.md`, eleventh session).

**Why.** The human worker, "The same face" and the whole "read soldier"
thread start when the Registrar takes one of the player's soldiers. The
alien side never uses Take, and a taken unit comes home after one turn.

**Read first.** `LORE.md`, "Eleventh session", "The enemy taking a
soldier". `src/tactical/actions.rs`: `resolve_reach`, `update_ai` (after
W11: `resolve_alien_unit_step`), `resolve_post_battle_outcome`,
`resolve_withdraw`. `src/tactical.rs`: `resolve_turn_start` (the block that
restores `orig_side`), `CreatureStatus`, `is_stun_knockout`.

**Files you may write.** `src/tactical.rs`, `src/tactical/actions.rs`,
`src/bench.rs`, `MECHANICS.md`, `mechanics.json`.

**Change, part 1: the hold.**
1. A unit taken by an enemy Regent records its holder:
   `held_by: Option<usize>` on `Unit` (the Regent's unit index), and
   `held_unseen_turns: u8`.
2. In `resolve_turn_start`, do not send such a unit home after one turn.
   Release it (restore `orig_side`, clear `held_by`) only when the holder
   is dead, is knocked out (`is_stun_knockout`), or has had no line of
   sight (`los`) to it for one whole turn of the holder's side.
3. A unit taken by one of the **player's** soldiers keeps today's
   one-turn rule. Do not change it.
4. `resolve_post_battle_outcome` already writes a soldier who ends the
   battle on the alien side as `LostKind::Taken`. Check that it does for a
   held soldier in a win, a loss and a withdrawal, and add a test for each.

**Change, part 2: when a Regent takes.**
5. In the general alien step, where a Reach user picks Rout today: pick
   Take instead when the target's morale is below `AI_TAKE_MORALE_BELOW`
   (50), or no living squadmate of the target is within
   `AI_TAKE_ALONE_SQUARES` (4.0). Both are named constants marked
   `// to settle (bench)`. Otherwise Rout, as now. Only a Regent (land
   kind 4) does this.

**Change, part 3: carried off.**
6. `carrying: Option<usize>` on `Unit` (the index of the unit it carries)
   and `carried_by: Option<usize>`.
7. In `resolve_creature_ai_step`, a new arm for the Tender (land kind 0),
   tried before its general behaviour: if a knocked-out player soldier is
   on a square next to it and it carries nobody, it picks them up (cost
   `TENDER_PICKUP_TU`, 12, to settle). While carrying, it walks with
   `path_toward` to the nearest square of the enemy craft (the plan's
   enemy craft rectangle after W52; before W52, the rectangle `gen_map`
   uses). A carried soldier moves with the Tender and occupies no square.
8. When a carrying Tender stands on an enemy craft square at the end of
   its move, the soldier is abducted: removed from the battle and written
   as `LostKind::Abducted`.
9. When a carrying Tender dies or is knocked out, the soldier is put down
   on the Tender's square, still unconscious, in `kill_unit`.
10. A carrying Tender does not attack.

**Tests to add.**
- `a_held_soldier_stays_held_while_the_regent_lives_and_sees_them`.
- `killing_the_regent_frees_the_held_soldier`.
- `a_regent_takes_a_lone_soldier_and_routs_one_in_a_group`.
- `a_tender_carries_an_unconscious_soldier_to_the_craft_and_they_are_abducted`.
- `killing_the_carrier_drops_the_soldier_alive`.
- `the_players_own_take_still_lasts_one_turn`.

**Bench drift:** expected. Re-make the baseline; report soldiers lost
alive per battle over `--bench 200`. **Self-test:** not at risk (one
Tender, nobody unconscious: the lead re-runs it to be sure).

**Docs.** `MECHANICS.md` and `mechanics.json`: Reach TAKE, carrying.
`NAMES.md`: no new name. `STATUS.md` line.

**Story this allows, already agreed:** killing the Regent as a rescue; the
chase after a Tender carrying a friend.

---

### W41. Rule sheets

**Lane:** owner. **Status:** DONE 2026-12-25. The answers and three
approved lists of starting numbers are in `LORE.md`, "Eleventh session".
They unblocked W29, W40, W43, W44 and W67.

A **rule sheet** is one short page per thing: every rule as a sentence,
every number as a named value with a starting figure, and the owner's tick.

Numbers the code already carries as the builder's guesses are marked
`// to settle` near the top of `src/tactical.rs` (Bloat, Lash, Gorger,
scanner, Maul spike, magma, Cinder) and in `src/data.rs` (strengths,
career traits, ribbon thresholds, citations, portrait stages).

---

### W42. Civilians on the battlefield

**Lane:** code. **Status:** ASK Q77 (which missions have civilians, how
many, and how much of the "run toward the squad, hide behind it, be ordered
to the craft" design is in).

The side, the drawing and the safety rules are built. Nothing places a
civilian and they take no turn. **Anchors:** `gen_map` and
`Battle::new_headless` in `src/tactical.rs` (spawn points and units);
`resolve_alien_side_step` after W11 (a civilian step, after the wild
units); `is_ai_foe_of` in `actions.rs` (aliens ignore civilians today);
`kill_unit` in `tactical.rs` (civilian deaths: morale, EMPATH, the
record); `resolve_post_battle_outcome` (civilians saved, for the CREATURES
ribbon rule "saving citizens also earns a ribbon"); `draw_civilian` in
`scene.rs`.

**Stories to raise with the owner here.** A civilian who hides behind one
soldier all battle. A soldier who dies holding a doorway for them.

---

### W43. The taker: spit, pools, melting, spray, core

**Lane:** code. **Size:** large. **Status:** READY. The civilian part
(step 9) waits for W42. All numbers approved 2026-12-25 (`LORE.md`,
eleventh session).

**Read first.** `LORE.md`: "The Brooder — field reader", "The two
machines", and "Eleventh session", "The taker". `src/tactical/actions.rs`:
`alien_def` (land kind 5), `resolve_creature_ai_step`, `resolve_shot`,
`resolve_post_battle_outcome`. `src/tactical.rs`: `Tile` (`pool`),
`CreatureStatus` (`melt`), `apply_creature_turn_hook`,
`resolve_turn_start`. `src/fx_lights.rs`: `build_battle_fx`.

**Files you may write.** `src/tactical.rs`, `src/tactical/actions.rs`,
`src/bench.rs`, `src/data.rs`, `MECHANICS.md`, `mechanics.json`.

**Change (ready now).**
1. **The row.** The taker's row in `alien_def` describes a melee animal
   that does not float. Set it to floating and take away its melee. Its
   other numbers stay.
2. **The spit.** A new arm for kind 5 in `resolve_creature_ai_step`. With
   a living enemy in sight within `SPIT_RANGE_SQUARES` (6, to settle) it
   stops and spits: one roll with the label `"taker spit"` through the
   ordinary shot odds. A hit calls a new
   `pub fn apply_fluid_dose(&mut self, unit_idx: usize) -> Vec<ShotEvent>`.
   Hit or miss, the square the spit lands on gets
   `Tile.pool = SPIT_POOL_LEVEL` (1, to settle), so pools build up.
3. **A dose eats armour.** `apply_fluid_dose` adds `FLUID_MELT_PER_DOSE`
   (3, to settle) to the unit's `status.melt`.
   `apply_creature_turn_hook` already wears `melt` points off every armour
   face each turn and counts `melt` down by one. Add: when every armour
   face of the unit is at 0 and `melt` is still above 0, the unit loses
   `melt` hit points that turn through the ordinary damage path, with the
   Glow as the cause in the event.
4. **A pool works like a spit.** In `resolve_move`, a unit that steps onto
   a square with `Tile.pool > 0` takes one dose. In `resolve_turn_start`,
   in the per-unit loop that handles fire and choke, a unit standing on
   such a square takes one dose. The taker and the builder are not
   affected. Wild and alien animals are.
5. **Working is exposed.** The lore's rule: closed and heavily armoured
   while travelling, core exposed while working. Add `working: bool` to
   `CreatureStatus`, true from the taker's spit until the start of its
   next move. In `hit_unit_with_power`, a machine with `working == false`
   takes damage against its armour times `MACHINE_CLOSED_ARMOUR` (2.0, to
   settle).
6. **BROODER CORE.** A new item in land slot 14 (free). Add a count to
   `BattleLoot`, one for each taker destroyed, credited to the stores where
   corpses are credited in `finish_battle_with_outcome` in `main.rs`.
7. **NEUTRALISING SPRAY.** A new item in land slot 11 (free). A new row
   at the **end** of `RESEARCH_SURFACE` with id `"NEUTRALISING_SPRAY"` and
   the same on-screen name; the count in the table's type goes from 21 to
   22. Its research cost and what it needs first are named values (start:
   the cost of `ALIEN_FOOD`, needing the taker's study topic). Sold in the
   market once researched, like other items.
8. **Using the spray.** `pub fn resolve_spray(&mut self, data: &GameData, user: usize, target: usize) -> Result<..>`
   beside `resolve_heal`: the target is the user or a unit on one of the 8
   squares next to them; cost `SPRAY_TU` (10); it sets the target's
   `status.melt` to 0. A soldier carries sprays as a count, like trauma
   kits. A button and key in `hud.rs` beside the trauma kit, using the
   same two-press pattern.
9. **Civilians (after W42).** One hit dose makes a civilian a melting
   panicker: it runs at the nearest soldier and hurts on contact. A spray
   within `SPRAY_CIVILIAN_TURNS` (2) of the dose saves them; after that
   they liquefy and leave a pool.

**Waits.** The fear of the Glow (W28).

**Tests to add.**
- `a_spit_hit_adds_melt_and_leaves_a_pool`.
- `armour_is_eaten_before_health`.
- `better_armour_survives_more_doses`.
- `stepping_into_a_pool_gives_one_dose_and_standing_gives_another`.
- `a_closed_taker_is_harder_to_hurt_than_a_working_one`.
- `machines_ignore_pools`.
- `spray_clears_all_fluid_from_a_soldier_beside_the_user`.
- `research_table_keeps_every_old_row_in_place_and_adds_one_at_the_end`.
- `a_destroyed_taker_yields_one_brooder_core`.

**Bench drift:** expected. Re-make the baseline; the summary's "Glow
pools" line stops being zero. **Self-test:** not at risk (one Tender).

**Docs.** `MECHANICS.md`, `mechanics.json`: the taker, pools, the spray.
`NAMES.md`: move NEUTRALISING SPRAY and BROODER CORE from "decided, not
yet in the game" into the item and research tables, with their slots.
`STATUS.md`.

---

### W44. The builder: repair, cover, build a taker, core

**Lane:** code. **Size:** medium. **Status:** AFTER W43. All rules and
numbers approved 2026-12-25 (`LORE.md`, eleventh session, "The builder, in
this order of choice").

**Read first.** `LORE.md`: "The Lathe", "The two machines", "Eleventh
session", "The builder". `src/tactical/actions.rs`: `alien_def` (land kind
6), `resolve_creature_ai_step`. `src/tactical.rs`: `CreatureStatus`
(`work_turns`, declared and never used; `spike_intact`, `spike_hp`), the
Cinder birth code beside `resolve_bloat_burst`.

**Change.**
1. First, make the Cinder birth code build its unit from `alien_def`. It
   carries its own copy of the Cinder's numbers today, and the bare index
   30 for its weapon. Pull that into
   `fn spawn_creature(&mut self, data: &GameData, kind: u8, x: i32, y: i32, side: Side) -> usize`
   and use it for the Cinder. No change in play.
2. A new arm for kind 6 in `resolve_creature_ai_step`, in this order of
   choice:
   - **Re-spike.** If a wild Maul with `spike_intact == false` is alive,
     walk to a square next to it and work. After `RESPIKE_TURNS` (2) turns
     of work in a row, the Maul gets `spike_intact = true`, full
     `spike_hp`, and its side and `orig_side` return to the alien side.
   - **Repair.** Else, if a living taker or another builder below full hit
     points is alive, walk to a square next to it and work. Each turn of
     work gives it `BUILDER_REPAIR_HP` (20) hit points, up to its full
     amount. It never repairs itself.
   - **Build a taker.** Else, if a square with `Tile.pool > 0` exists, walk
     to a square next to it and work. After `BUILD_TAKER_TURNS` (3) turns
     in a row, call `spawn_creature` for kind 5 on a free square next to
     the builder, and lower that pool by one level.
   - **Raise cover.** Else, if it sees a soldier: each turn of work puts
     one block of low cover (the obstacle kind the map already uses for
     low cover, with its usual hit points) on a free square next to the
     builder, the one nearest the line between the builder and the
     nearest soldier it sees. At most `BUILDER_COVER_MAX` (4) in a battle,
     counted on the unit.
3. `status.work_turns` counts the turns of work in a row. **Any damage to
   the builder sets it to 0** (in `hit_unit_with_power` and
   `resolve_explosion`). Moving sets it to 0.
4. `status.working` (from W43) is true while it works, so it is exposed
   then and armoured while it walks.
5. **LATHE CORE.** A new item in land slot 15 (free), counted in
   `BattleLoot` and credited as the BROODER CORE is.

**Tests to add.**
- `three_quiet_turns_beside_a_pool_make_one_taker`.
- `a_hit_on_the_builder_restarts_the_count`.
- `two_quiet_turns_respike_a_wild_maul_and_it_rejoins_the_alien_side`.
- `cinder_birth_is_unchanged_by_spawn_creature`.
- `a_quiet_turn_beside_a_hurt_taker_repairs_20_and_never_past_full`.
- `the_builder_raises_at_most_four_blocks_of_cover`.
- `the_builder_prefers_respike_then_repair_then_build_then_cover`.

**Bench drift:** expected. **Self-test:** not at risk.

**Stories this allows, already agreed:** free the beast, then race to kill
the builder before it takes the beast back.

---

### W45. Things on the ground; the Maul eats kit

**Lane:** code. **Status:** ASK Q81 (whether soldiers can drop, pick up
and swap weapons and kit in a battle, and what a dying soldier leaves).

Nothing can lie on the ground in a battle. The Maul's decided rule is that
it "walks to corpses and dropped kit and eats them". **Anchors:** `Tile` in
`src/tactical.rs` (a list of item slots per tile); `kill_unit` (what a
unit leaves); `handle_input` and the inventory panel in `hud.rs`; the
Maul's eating in `resolve_creature_ai_step`; `resolve_post_battle_outcome`
(what is recovered).

**Story to raise with the owner here.** A soldier out of ammunition who
runs to a dead friend's rifle.

---

### W46. Gorger: drag below, and the spotting check

**Lane:** code. **Status:** the drag is READY; the spotting check is ASK
Q4, Q69.

**Drag (ready).** The decided rule: it "erupts, seizes a soldier and drags
the remains below". Today a kill only makes the Gorger fuller and the body
stays where it fell. **Anchors:** the Gorger arm of
`resolve_creature_ai_step` and the bite in `resolve_melee`
(`actions.rs`); `status.consumed` on `Unit` (already used when a Maul eats
a body). **Change:** when a Gorger's bite kills, mark the victim
`consumed`, re-bury the Gorger, and make sure
`resolve_post_battle_outcome` treats a consumed soldier as killed with no
body recovered. Test: `a_gorger_kill_leaves_no_body_and_reburies`. Bench
drift: expected.

**Spotting (waits).** Today any unit walking within 2 squares un-buries a
Gorger with no roll, and the sign shows on any visible square. The decided
rule is a check as the soldier moves, on dice that are off the battle
stream. **Anchors:** `resolve_move` (the block that un-buries);
`Battle.spot_dice` from W19; the mound drawn in `build_scene`.

---

### W47. Armour and weapons come from stock

**Lane:** code. **Status:** ASK Q76.

Armour is set by `equip_default` in `src/main.rs` from the number of
missions won. Weapons are offered by `available_weapons`, also by missions
won. Suits the workshop makes become store items that nothing reads. Only
the radar is checked against stock when a battle starts. **Anchors:**
`equip_default`, `available_weapons` in `main.rs`; the loadout panel in
`draw_soldiers` in `base.rs`; the store counts on `Base`; the soldier loop
in `Battle::new_headless`. Package 6's harnesses need this first.

---

### W67. Each close-fighting creature gets its own attack

**Lane:** code. **Size:** small. **Status:** READY. Names and numbers
approved 2026-12-25 (`LORE.md`, eleventh session, "Close attacks").

**Why.** Decided in the fourth session: "Each creature that fights up
close has its own attack numbers." Today the Maul, the Gorger and the
Cinder share one row called NATURAL WEAPON.

**Read first.** `src/data.rs`: the `SURFACE_ITEMS` row named
`NATURAL WEAPON` (its power, damage kind, aim and time cost), and
`GameData::load`, where weapon rows are added with `add(..)`; the damage
kind numbers in the comments beside `DAMAGE_MODS`. `src/tactical/actions.rs`:
`alien_def` (land kinds 3, 7, 10 name `"NATURAL WEAPON"`),
`alien_melee_weapon`, `resolve_melee`. `src/tactical.rs`: the Cinder birth
code, which writes weapon index 30 as a bare number.

**Files you may write.** `src/data.rs`, `src/tactical.rs`,
`src/tactical/actions.rs`, `src/bench.rs`, `MECHANICS.md`,
`mechanics.json`, `docs/NAMES.md`.

**Change.**
1. Three new item rows in free land slots 21, 27 and 29, and three new
   weapon rows added at the **end** of the weapon list (after `KNIFE`, so
   they become 34, 35, 36). Nothing before them moves.

   | Name | Power | Aim | Time cost | Damage kind |
   |---|---|---|---|---|
   | MAUL SLAM | 64 | 90 | 22 | Kinetic |
   | GORGER BITE | 85 | 95 | 30 | Cut |
   | CINDER BURN | 46 | 90 | 22 | Heat |

   Each is `Cat::Melee`, infinite ammunition, never unlocked for soldiers
   (the same flags `NATURAL WEAPON` has).
2. In `alien_def`, land kinds 3, 7 and 10 name their own row.
3. Today the power of a creature's close attack comes from its `melee`
   number in `alien_def`, and the shared row supplies aim, time cost and
   damage kind. Keep that: power still comes from `melee` (so the
   Cinder's growth still adds to it), and aim, time cost and damage kind
   now come from the creature's own row. The power in the new rows equals
   today's `melee` numbers.
4. The Cinder birth code finds its weapon by name, not by the number 30.
5. `NATURAL WEAPON` and `NATURAL WEAPON (DEEP)` stay where they are. Sea
   creatures keep using theirs.

**Tests to add.**
- `the_weapon_list_keeps_rows_0_to_33_and_adds_three`.
- `a_maul_slam_is_kinetic_a_cinder_burn_is_heat`.
- `a_gorger_bite_costs_30_percent_and_aims_at_95`.

**Bench drift:** expected (damage kinds and the Gorger's cost change).
Re-make the baseline and say which lines moved. **Self-test:** not at
risk (one Tender, which does not fight up close).

**Docs.** `NAMES.md`: add the three to the weapon table and the item
table. `MECHANICS.md`, `mechanics.json`: the three rows.

---

### W48. A species on every soldier; units drawn by kind

**Lane:** code. **Size:** medium. **Status:** READY.

**Why.** Package 6 needs a soldier who is a Regent, a Tender or a Lash.
Today "is it a creature?" is answered by which side a unit started on, so a
freed Lash on our side would be drawn, and would fight, as a human. This
wave is plumbing: every soldier is human and nothing changes in play.

**Read first.** `src/data.rs`: `Soldier`, `SoldierHistory`,
`is_capturable_person_species`. `src/tactical.rs`: `Unit`,
`is_alien_species`, `is_hearth_soldier`, the soldier loop in
`Battle::new_headless`. `src/tactical/scene.rs`: the unit loop in
`build_scene`. `src/tactical/actions.rs`: `resolve_melee`,
`alien_melee_weapon`, the muzzle and chest height helpers.

**Files you may write.** `src/data.rs`, `src/tactical.rs`,
`src/tactical/actions.rs`, `src/tactical/scene.rs`, `src/bench.rs`,
`src/main.rs`, `src/pool.rs`.

**Change.**
1. `pub enum Species { Human, Regent, Tender, Lash }` in `data.rs`, with a
   function giving the land creature kind for the last three (4, 0, 2).
   Put the field in `SoldierHistory` as `species`, defaulting to `Human`,
   so that places that build a `Soldier` by listing its fields do not all
   change.
2. `Unit` gets `body: Body`, where
   `enum Body { Human, Creature(u8), Civilian }`. It is set from the
   species for soldiers and from `alien_kind` for aliens.
3. Every rule or drawing choice that asks "is this a creature body?" reads
   `body`, not the side: the draw choice in `build_scene`, body height,
   muzzle and chest height, corpse shape, natural melee in `resolve_melee`
   and `alien_melee_weapon`. `is_alien_species()` is split in two:
   `has_creature_body()` (reads `body`) and `started_on_alien_side()`
   (reads `orig_side`). Go through each caller and pick the one it means.
   A mind-taken alien on our side must behave exactly as before.

**Tests to add.**
- `a_lash_species_soldier_builds_a_player_side_unit_with_a_lash_body`.
- `a_human_soldier_is_unchanged`.
- `a_taken_alien_still_fights_with_its_natural_weapon`.

**Bench drift:** none. **Self-test:** not at risk; the lead takes one
battle screenshot to confirm nothing is drawn differently.

---

### W49. "No weapon" becomes a real value

**Lane:** code. **Size:** medium. **Status:** AFTER W48.

**Why.** A freed Regent "cannot use human weapons". Every soldier and unit
holds a weapon as a position in the weapon list, used directly in about 29
places. There is no "none".

**Change.** `weapon` becomes `Option<usize>` on `Soldier` and `Unit`. Find
every use with `grep -rn "\.weapon\]" src/` and
`grep -rn "weapons\[.*\.weapon" src/`. A unit with `None` cannot fire,
reload or go on overwatch, and each of those refuses cleanly with nothing
spent. Every human soldier keeps `Some(..)`, so nothing changes in play.
Add `a_unit_with_no_weapon_refuses_to_fire_and_spends_nothing`.

**Bench drift:** none. **Self-test:** not at risk.

---

### W50. Freeing a captive

**Lane:** code. **Status:** AFTER W48, ASK Q15 (whether a captive can be
both studied and freed).

**Anchors.** The holding panel in `draw_facilities` in `src/base.rs` (it
only lists the first five captives). `Base.captured_aliens`.
`is_capturable_person_species` in `data.rs`. A new research topic at the
end of `RESEARCH_SURFACE` that removes the control hardware (its name is
the owner's; the count in the type goes up by one). The study that uses a
captive up is in `daily_tick` in `main.rs`. Room is counted against
`refugee_cap` on the REFUGEE QUARTERS. The freed captive becomes a
`Soldier` with a `Species` (W48). This is a `CampaignCommand` if W21 is
done.

---

### W51. Regent, Tender and Lash rules; harnesses; refugee meals

**Lane:** code. **Status:** AFTER W49, W50, W47; ASK Q22 (what a freed
Tender or Lash carries; whether the Tender's sense works through walls),
Q7 (numbers per species; the Lash's pardon cost), Q5 (how much Gorger meat
a refugee eats).

**Anchors.** Regent: `resolve_reach` already works for any unit with Reach
skill. Tender: a new sense beside `compute_visibility` that marks Reach
users and the two machines. Lash: the time-unit cost in `resolve_shot`,
and a list on `Unit` of targets already asked. Harnesses: three rows at the
end of `ARMORS` (6 to 9) and three at the end of `WORKSHOP_BLUEPRINTS` (14
to 17); the bodies must be judged and accepted first. Meals:
`run_daily_hunger_and_wounds` in `main.rs`, where `gorger_meat` is counted
and never eaten; gated on the REFUGEE RATIONS topic. Growth and promotion
assume humans: the block in `apply_post_battle_outcome_to_roster` and
`evaluate_force_promotions` in `data.rs`.

---

### W52. The map builder takes a plan

**Lane:** code. **Size:** medium. **Status:** READY.

**Why.** `gen_map` reads only the biome and the seed. It always places the
player's craft in the west, the enemy craft in the east and one house in
the middle. The base-interior battle, the Moon and every map recipe need
those to be choices. This wave makes them choices and changes no map.

**Read first.** `src/tactical.rs`: `gen_map` (all of it), where it is
called in `Battle::new_headless`, `is_in_evac_zone` (the evacuation zone is
written as bare coordinates). `src/tactical/scene.rs`: `build_scene`, the
unconditional call to `draw_landing_craft`.

**Files you may write.** `src/tactical.rs`, `src/tactical/scene.rs`,
`src/tactical/actions.rs`, `src/bench.rs`.

**Change.**
1. `pub struct MapPlan { player_craft: Option<Rect4>, enemy_craft: Option<Rect4>, buildings: Vec<Rect4>, player_spawns: SpawnRule, alien_spawns: SpawnRule, evac_zone: Option<Rect4> }`
   where `Rect4` is four whole numbers (x0, y0, x1, y1).
2. `MapPlan::standard()` returns exactly the rectangles `gen_map` has
   written into it today. Read the numbers out of the function; do not
   round or tidy them.
3. `gen_map` takes `&MapPlan` and uses it in place of its bare numbers. A
   plan with no player craft builds none. The order of every call on the
   map's random generator must not change for `MapPlan::standard()`.
4. `Battle` keeps the plan. `is_in_evac_zone` reads `plan.evac_zone`.
   `build_scene` draws the landing craft only when the plan has one.
5. Everything that starts a battle passes `MapPlan::standard()`.

**Tests to add.**
- `standard_plan_builds_the_same_map_as_before`: for seeds 1 to 20 on two
  biomes, compare the tile list against a hash taken before the change.
- `a_plan_without_a_player_craft_has_no_craft_tiles_and_no_evac_zone`.

**Bench drift:** none. That is the proof. **Self-test:** not at risk.

**Docs.** `CODE_MAP.md`.

---

### W53. The base-interior map and the battle that starts inside

**Lane:** code for the map and rules, eye for the look. **Size:** large.
**Status:** AFTER W52.

Package 5b. Decided: high infection "brings a battle that starts inside the
base with no warning"; enemies "step out of the workshop and the stores"
(MACHINE SHOP and SUPPLY BAY). Cut into three cards when W52 is done:

1. **The builder.** `fn base_interior_plan(base: &Base) -> (MapPlan, Vec<Tile>)`:
   turn the 6 by 6 grid of modules (`Base.grid`, `Base.facilities` in
   `main.rs`) into rooms and corridors on the 26 by 26 map, 4 squares a
   module with shared walls and a doorway where two modules touch. No
   craft, no evacuation zone.
2. **Starting it.** `tactical::start` in `actions.rs` already accepts a
   battle with no site. `launch_selected_site` in `main.rs` insists on a
   site and a transport; a second entry `start_base_battle` does not.
   `SiteKind::BaseDefense` exists and is unused.
3. **The trigger.** `run_daily_scrub_and_infection` in `main.rs` sets the
   flag `HIGH_INFECTION_RISK` and returns nothing. It returns an event
   instead, and `daily_tick` starts the battle. Until this exists, high
   infection is safer than low.

How the squad is chosen (who is in the base that day) is a rule to settle
with the owner when the card is cut.

---

### W54. Losing the campaign

**Lane:** code. **Status:** ASK Q74.

`game_over` is set in two places in `finish_battle_with_outcome`
(`main.rs`), both wins. The losing text in `draw_end` can never be shown.
**Anchors:** `run_monthly_review` (funding falling to nothing; nations
taking separate terms), `daily_tick`, `apply_post_battle_outcome_to_roster`
(no soldiers and no money to hire), `draw_end`.

---

### W55. Training Reach

**Lane:** code. **Status:** ASK Q75.

Recruits are made with `psi_skill: 0` in `src/data.rs` and nothing raises
it, so `resolve_reach` refuses every soldier. The REACH WING
(`FacilityType::PsiWing`) and the REACH STUDIES topic (`PSI_WING`) have no
effect. **Anchors:** `daily_tick` in `main.rs` (monthly training); the
soldier screen in `base.rs` (showing the stat once known).

---

### W56 to W59. Options, controller, music, teaching

**Status:** ASK Q82 to Q84. No anchors yet beyond: `Screen` enum and
`draw_title` in `src/main.rs`; `src/audio.rs` (every sound is generated;
`SoundEffects`); `handle_input` in `actions.rs` and the `update` function
of each screen for controller input; `window_conf` in `main.rs` for full
screen.

---

### W60. Real battle fire uses the phase 3 fire

**Lane:** eye. **Size:** small. **Status:** READY.

**Why.** The new fire (flame sheets, smoke, embers, merged lamps) only
appears under `--fx fire`. A real burning tile in a battle still draws the
old orange box and casts no light.

**Anchors.** `debug_fire_squares` in `src/fx_lights.rs` returns squares
only when the debug flag is set; `build_battle_fx` in the same file already
reads live `Tile.pool` and shows how live state is fed in. The old boxes
are drawn in `build_scene` in `src/tactical/scene.rs` (search for
`fire` near the per-tile loop).

**Change.** A function `battle_fire_squares(b)` that returns one
`FireSquare` for every tile with `Tile.fire > 0`, with strength from the
fire value, joined with the debug squares. Delete the old boxes. Burning
trees and bushes use the taller flame the brief asked for.

**Judged by.** Three screenshot rounds at night and at noon with a grenade
fire and a Cinder trail. Frame time measured in a timed run, not under
`--screenshot`.

**Bench drift:** none (drawing only). **Self-test:** not at risk.

---

### W61. Flares become things soldiers carry and throw

**Lane:** code, then eye. **Status:** ASK Q62 (the sky flare's name, cost
and numbers), Q63 (whether a lit soldier is easier to spot).

Both flares are drawing only, behind `--fx flare,skyflare`. **Anchors:**
`hand_flares` and `sky_flare` in `src/tactical/lighting.rs` (they read the
debug flag); a free land item slot (14 and 15 are free); `resolve_throw`
in `actions.rs` (a flare is thrown like a grenade); a burn time, counted
down in `resolve_turn_start`; `unit_in_steadying_light` (it does not count
flares); the sky flare never burns out today.

---

### W62. The exporter: shared corners and a command line

**Lane:** code. **Size:** medium. **Status:** READY.

**Why.** `source_assets/blender/export_dem.py` writes three separate
corners for every triangle. With the 60,000 corner limit that allows about
20,000 triangles for both detail levels together. Only the Cinder fits.
And the function that exports a real Blender object can only be reached
from Python, not from the command line.

**Read first.** `source_assets/blender/export_dem.py`:
`export_blender_object_to_dem`, `main`. `src/model.rs`: the file layout
(`to_bytes`, `from_bytes`, `validate`), and the test
`python_export_dem_fixtures_roundtrip_and_emit_in_rust`.

**Files you may write.** `source_assets/blender/export_dem.py`,
`source_assets/blender/tests/` (fixtures), `src/model.rs` (tests only).

**Change.**
1. Corners that share a position, a normal, a texture coordinate and a
   material within a small tolerance are written once and indexed. Hard
   edges keep separate corners, because their normals differ.
2. Add to `main`: `--export <object name> --out <file.dem>
   [--lod1 <object name>] [--scale-id <id from scale_sheet.json>]`, to be
   run as `flatpak run org.blender.Blender -b <file.blend> --python
   export_dem.py -- --export ...`.
3. The exporter prints corners, triangles and bytes written, and fails
   with a clear message above 60,000 corners.
4. Per-corner material and tint are written from the object's material
   slots, using the `gfx::mat` numbers listed in `src/gfx.rs` (`mod mat`).
5. `--self-check` gains a case: a cube exports as 24 corners and 12
   triangles, not 36 corners.

**Do not do.** Skeletons, clips and textures: those are W65 and W66.

**Done when.** `python3 -P source_assets/blender/export_dem.py --self-check`
passes with no Blender. The gate passes. The lead runs one real export of
the Cinder in background Blender.

**Bench drift:** none. **Self-test:** not at risk.

---

### W63. First model on the battlefield (the Cinder)

**Lane:** eye. **Status:** AFTER W62.

The Cinder is the one creature that fits the limit as it stands. Prove the
whole path with it before any other model is made smaller. **Anchors:**
`src/model.rs` (`from_bytes`, `emit_to_geo`,
`validate_against_scale_sheet`; nothing outside the file calls any of it);
a new model store on `Game` loaded once at start from `assets/models/`;
`draw_alien` in `src/tactical/scene.rs`, where kind 10 draws its own cube;
`MB` in the same file, which the emitted geometry must join. Judged in
screenshots at the real camera height; frame time measured with 12
Cinders.

---

**Found while building the exporter (2026-12-25). Each needs a change in
`src/model.rs` before or during this wave:**
1. A bone has no bind position. The game cannot tell where `hand_R` is, so
   it cannot attach a weapon. The exporter writes the identity for every
   `rest_matrix`, because `evaluate_clip_palette` returns it as a finished
   matrix when no clip plays.
2. `emit_to_geo` writes to `gfx::Geo`, but the battlefield's mesh builder
   `MB` uses its own buffers. It also returns `VertexBufferOverflow` instead
   of starting a new mesh.
3. `validate_against_scale_sheet` measures the rest pose with kit. The
   soldier (arms out, rifle in hand) and the middle Cinder both fail it.
4. One colour per vertex serves both surface and glow, so dark rock with an
   orange glow on the same vertex cannot be stored.
5. `emit_to_geo` allocates arrays the size of the whole model on every call.

Use the single middle Cinder, not the collection `model`, which holds all
three sizes side by side. Exported test files are made by
`source_assets/blender/export_dem.py` into `source_assets/blender/tests/out/`
(not kept in git); `tests/read_dem.py` checks one as the loader would.

---

### W64. The map is built once, not every frame

**Lane:** eye. **Status:** READY.

`build_scene` rebuilds every vertex of the ground, cliffs and props on the
processor every frame, and the result is drawn up to six times (the sun's
shadow, up to four lamp shadows, the scene). Models will not fit in the
frame until the still parts are kept. **Anchors:** `build_scene` and
`SceneMeshes` in `scene.rs`; `draw` in `hud.rs` (the pass order);
`damage_obstacle` in `actions.rs` (the one place the still map changes;
it must mark the map as changed); `Battle.gfx_ready` (the ground map is
already kept this way). Measure frame time before and after with
`--frametime` in a timed run.

---

### W65. Low-detail game models and baked surfaces

**Lane:** eye. **Status:** AFTER W63; ASK Q65 (the Maul's height and its
dead spike), Q66 (which creatures carry growth).

The Blender creatures are 23,000 to 36,000 triangles. The game needs about
1,500 to 3,500 each, with the detail baked into pictures. This wave also
carries the second-pass fixes in
`source_assets/blender/creatures/VERDICTS.md`. **Anchors:** each
creature's `build.py`; a new bake script beside `export_dem.py`; the four
free texture slots in the scene material in `src/gfx.rs` (8 of 12 are used
today). The design is in Part 4, "Phase 4 Gate".

---

### W66. Bending models: the animation system

**Lane:** eye. **Status:** AFTER W65.

`src/model.rs` can read a skeleton and one clip and bend a model on the
processor (`evaluate_clip_palette`, `emit_to_geo`). Missing: the exporter
writing a skeleton and clips; blending between two clips; choosing which
clip plays when; bending on the graphics card (`pack_palette_rgba32f` is
ready and unused). Proved on one walking soldier, which needs `H1`.

---

## Part 4. Reference

**The wave cards win.** Where the text below disagrees with a card or with
Part 2, the card is right and the text below is older. The text below is
the long-term design the cards are cut from. Its package descriptions say
what each system is for; Part 2 says how much of it is built.

## Versions

### 0.9 — Our own identity (done 2026-11-13)
The step that makes everything after it ours. It does not change how the game
plays, only what things are called and whose numbers they are.

- [x] Replace every placeholder name in UI, logs and docs (organisation,
      craft, facilities, research topics, materials, final missions).
- [x] Replace the creature roster with the working roster in `ART_BIBLE.md`
      (one table in `tactical.rs`, plus the name-matching code that reads it).
- [x] Replace the two old item data files with our own item table:
      our names, our values, same structure so no screen breaks.
- [x] Clear out old working notes from code comments, `MECHANICS.md` and
      `mechanics.json`; rewrite the sheet as our own rules reference.
- [x] Rewrite `README.md` and `CREDITS.md`.
- [x] Re-run the self-test and re-shoot every reference screenshot.

Known couplings to change together (from the code read): weapon lookups by
display name, creature armour class by name substring, research ids for the
two final missions, blueprint ids for four craft, the sale price table, stores
keyed by item name.

Checked: release build clean, self-test passes, three leftover-name sweeps of
source, docs and the built program came back clean. The two old data files
and the old pictures that showed old names were deleted on 2026-11-13.

### 1.0 — The single-player game, looking right
Two separate campaigns chosen on the campaign screen. Goal: prove the look and
the initial mechanics.

Graphics pass, in order (each phase ends with screenshot rounds and a
frame-time check):
1. Lighting pipeline, time of day and sky states on one biome; situation map
   day/night tied to the clock, real city lights. **Done 2026-11-13.**
2. Weather, remaining biomes, season and location selection. **Done
   2026-11-13** (see `STATUS.md` for what it covers and its known flaws).
3. Flashlights, flares, fire, the taker's Glow, and measured overcast,
   storm and night skies. **Done as looks 2026-12-18.** Weapon-mounted
   flashlights are live in battles. Fire and the flares show only behind
   the `--fx` debug switch until waves W60 and W61 connect them to real
   battle state. Glow pools are drawn from real state, but no rule makes a
   pool until W43.
4. Soldiers: appearance generator, visible kit and history, wounds, burning.
   The starting soldier wears one plain multinational grey-green kit across
   all biomes: fatigues, plate carrier, cloth-covered helmet, pouches, and
   pack, with no flag or real pattern (decided 2026-11-13, tenth session).
   Added 2026-11-13: close-up portraits that change with service, in six
   settled stages (New, Blooded, Seasoned, Worn, Hard, The stare; wear builds
   on the same face without changing face shape, decided 2026-11-13, tenth
   session), with marks from events (scars, earned traits). The same six
   stages apply to the head and portrait of a soldier made in the soldier
   pool's character designer (package 10). The soldier pool screen is designed
   here too. Also here: ribbon designs (**eleven** ribbons, five levels each,
   55 designs, cloth bar with dull-metal studs and level-5 frame, decided
   2026-11-13, tenth session), the `RIBBON BOARD` and plain dark grey-green
   dress uniform (package 3f, decided 2026-11-13, tenth session), and the 3D
   head built on MPFB2 CC0 shapes from 24 face sliders in six groups of four
   plus age and weight (decided 2026-11-13, tenth session). **The scale sheet
   is built and its anchor is settled at 2 m per square** (`1.8 m` soldier
   height, `source_assets/scale/scale_sheet.json`, decided 2026-11-13, tenth
   session).
5. Enemy creatures. The decided roster is ten kinds: three peoples, five
   animals and two machines (the taker and the builder). First-round Blender
   models exist and are accepted for eight kinds (`C01` to `C08`, verdicts in
   `source_assets/blender/creatures/VERDICTS.md`); the taker (`C09`) and the
   builder (`C10`) come next. The Trestle is dropped from the design; it was
   taken out of the spawn lists in package 1b and its slots are reserved. The Cinder is a glowing cube-shaped
   rock that rolls and shows no Registrar marks at all (decided 2026-11-13,
   tenth session). The Maul carries a black square-sided Registrar stake
   spike standing about `1 m` proud on its upper back with a broken ring
   collar and amber lenses (decided 2026-11-13, tenth session). Big creatures
   cover several squares (`2×2` Maul and Lathe, `1×2` Lash, `1×5` surfaced
   or dead Gorger and `1×1` head-out, `1×1` Regent at `3.6 m` tall, `1×1`
   others; decided 2026-11-13, tenth session). Refugee harnesses wait until
   the Regent, Tender, and Lash bodies are judged and accepted.
6. Weapon, armour and item designs across the three design steps. Now
   includes the shotgun, the knife and the material Slag.
7. Base modules. Now includes the Mess Hall, Scrub Room and Refugee
   Quarters. The inside of the base must also work as a battlefield
   (package 5b).
8. Environment objects: trees, plants, rocks, buildings, walls, fences,
   crates and field clutter for all seven biomes, with broken versions.
   Civilians and the human worker are here too.
9. Vehicles and craft: player craft, enemy craft (flying, landed and
   crashed), ground vehicles seen in towns and farms. The final sites are
   here: the far side of the Moon (low gravity, ground from real lunar
   surface maps, lit only by the enemy's own lights) and, later, the sea
   site.

Phases 4 to 9 together must cover **every** thing in the game. The full list,
the motions each thing needs, and which AI model does which part are in
"Design and animation catalogue" below. A phase is not done until every row
it owns is designed, built, animated and judged in screenshots.

#### Design and animation catalogue (added 2026-11-13, the user's request)

Every thing goes through the same five steps:
1. **Design sheet.** What it is, what it is for, how it looks, written and
   agreed with the user (creatures: lore first, in `LORE.md`). Its size is
   declared in real units in the scale sheet (see below).
2. **Model.** Built in Blender by script, with baked textures, checked in a
   test render. The script reads its size from the scale sheet, and the
   automatic size checks must pass.
3. **Rig.** A skeleton inside it, for anything that bends or has moving parts.
4. **Motions.** Each motion in its list, posed from reference frames, checked
   as a strip of pictures.
5. **In the game.** Exported, drawn by the game, judged in screenshots at
   the real camera height.

Counts come from `NAMES.md` and the code today; sea rows wait until the sea
campaign is picked up again. Updated 2026-11-13 for the day's lore
decisions. Where a row says "today" and "then", the second number is the
count once the matching game systems package is in.

**Everything the player starts with looks present-day.** Starting weapons,
armour, vehicles and base modules look like what armies have now, nothing
near-future. They are our own designs of ordinary types: no real maker's
name, badge or exact airframe. The three design steps (see `ART_BIBLE.md`)
start from there.

| Group | What must be designed | How many today | Phase |
|---|---|---|---|
| Soldiers | Body builds, faces, skin, hair; the appearance generator. Starting soldiers wear one plain multinational kit across all biomes: muted grey-green fatigues (`#5c6455`), darker green-grey plate carrier (`#4b5245`), cloth-covered helmet, pouches and 25 L pack, with no flag or real camouflage pattern (decided 2026-11-13, tenth session) | 1 generator, many results | 4 |
| Soldier portraits | The close-up face at six settled stages of service (1. New, 2. Blooded, 3. Seasoned, 4. Worn, 5. Hard, 6. The stare; face shape never changes, only skin, eyes, grime and light build; decided 2026-11-13, tenth session). On top of the stage come event marks: one scar for each time wounded, and a change for each earned trait. The portrait is a picture of the soldier's 3D head, plus "UNKNOWN" for an unseen strength or fear | 6 stages, plus scars and about one mark per earned trait | 4 |
| Soldier pool screen | The page reached from the start screen: the list of pool soldiers, the character designer (face sliders, body, hair, voice), boxes to type a name, nickname and short background, the favoured-role choice, the "start with me" tick, the service record (every ribbon and citation ever earned, deployments served, times fallen), and later the optional photo step | 1 screen, with a photo step added later | 4 |
| The head built from sliders | A 3D head built once from a soldier's slider values when the soldier loads, using MPFB2's CC0 base mesh and shape targets (data only, no GPL add-on code shipped; decided 2026-11-13, tenth session). Driven by 24 face sliders in six groups of four (head shape, brow and eyes, nose, mouth and lips, jaw and chin, cheeks and ears) plus age and weight, plus build, height, skin, hair style and colour | 1 head builder, 26 sliders | 4 |
| Ribbons | Eleven ribbons (`RIFLE`, `SHOTGUN`, `KNIFE`, `EXPLOSIVES`, `MEDIC`, `SCOUT`, `OVERWATCH`, `REACH`, `SURVIVOR`, `CREATURES`, `CHARMED`), five levels each. Each ribbon is a `35 mm × 10 mm` woven cloth bar: bare cloth at level 1, one/two/three dull-metal studs (`#7d776c`) at levels 2 to 4, and three dull-metal studs inside a thin dull-metal frame round the bar at level 5 (decided 2026-11-13, tenth session). A higher level replaces the lower one on the `RIBBON BOARD` | 11 ribbons times 5 levels, 55 designs | 4 |
| The dress uniform and ribbon board | Plain present-day dark grey-green service dress jacket (`#39413a`), pale grey-green shirt and dark tie, no flag or real insignia, with the `RIBBON BOARD` on the left chest. Shown as a head-and-chest picture on the soldier's file, on the pool page's service record, and desaturated on a near-black backdrop (`#17191a`) for the fallen on the memorial wall (decided 2026-11-13, tenth session) | 1 uniform, 1 board, 3 uses | 4 |
| The book of citations | Screen named `BOOK OF CITATIONS`, listing each hidden `CITATION` once one of the player's soldiers earns it, with how it was earned (names decided 2026-11-13, tenth session) | 1 screen | 4 |
| Soldier armour | Every armour, in its design step, worn and damaged. The first step looks present-day. Three refugee harnesses wait until the Regent, Tender and Lash bodies are judged and accepted (decided 2026-11-13, tenth session) | 6 today, then 9 | 4 and 6 |
| Freed aliens as soldiers ("refugees") | Regent, Tender and Lash with the control hardware removed, in our squad: markings and portrait. None can wear human armour, so each kind gets its own workshop-made harness, designed after the three creature bodies are accepted (decided 2026-11-13, tenth session). The Regent uses Reach and cannot use human weapons. The Tender is small and frail. The Lash is a marksman; which weapons a freed Lash or Tender carries is to settle | 3 species, 3 harnesses (deferred until bodies accepted) | 4 and 5 |
| Land creatures | Every kind, plus its corpse or wreck and its captive form. People: Regent (`1×1`, `3.6 m` tall), Tender (`1×1`), Lash (`1×2`, `3.5 m` trunk; reference confirmed). Animals: Gorger (`1×1` head-out, `1×5` surfaced or dead at `10 m` long; faint buried sign of `1` square slowly heaving `4 cm` plus a thin dust wisp), Kite (`1×1`), Bloat (`1×1`, `1.5 m` translucent amber-grey gas bladder veined in red with dark Spine ribs and limp feelers), Maul (`2×2`, `3.6 m` wide, `3.5 m` tall, carrying a black square-sided stake spike `~1 m` proud on its upper back with a broken ring collar and amber lenses), Cinder (`1×1`, glowing cube-shaped rock in `0.3 / 0.6 / 1.0 m` sizes showing **no Registrar marks at all**). First models `C01`–`C08` are built and accepted (`VERDICTS.md`; footprints and marks decided 2026-11-13, tenth session). The Trestle gets no design: removed in package 1b with its slot kept `RESERVED` | 11 in the code today, then 10 | 5 |
| The two machines | The taker (Brooder): hovering plates around a cube core; forms for travelling, scouting, spitting and melting. The builder (Lathe): blade legs around a sphere core; forms for travelling, repair, making cover and building a taker. Closed and armoured when moving, core exposed when working | 2 kinds, about 4 forms each (counted in the 10 above) | 5 |
| The human worker | Copies of real people, improving batch by batch: first plainly unfinished, last able to pass among civilians. They wear the faces of lost soldiers and taken civilians. Early batches are unarmed: no weapon in the hands at all. Late batches carry human weapons and dress as civilians | about 3 batches (number to settle) | 8, faces from 4 |
| Sea creatures | Every kind in the sea table (deferred) | 9 kinds | 5, later |
| Soldier weapons | Every weapon and its ammunition, held, slung, dropped. New: SHOTGUN with shells, and KNIFE | 32 in the weapon list today (14 land, 16 sea, 2 used only by creatures), then 34 | 6 |
| Other items | Grenades, smoke, trip mine, radar, sonar, trauma kit, weapon-mounted automatic flashlight, two flares (thrown hand flare and parachute sky flare; sky flare on-screen name, cost and numbers to settle, item 62; decided 2026-11-13, tenth session), pack. New: neutralising spray (mid-game) | about 10 today, then about 12 | 3 and 6 |
| Materials and recovered parts | Each material and fuel as an object in stores and in wrecks. SPINE (cut from wrecks and bodies), GLOW (the taker's sick yellow-green fluid `#c8e61e`, in a pool and in a container; decided 2026-11-13, tenth session). New: SLAG (Maul remains), the taker's cube core, the builder's sphere core, Gorger meat as food | 6 today, then 10 | 6 |
| Base modules | Every module, outside and inside, with broken versions and a "gone dark" version for sabotage. The insides join up into rooms and corridors that a battle can be fought in (package 5b). New: MESS HALL, SCRUB ROOM, REFUGEE QUARTERS. Renamed today: BREACHER BATTERY, REACH DAMPER, REACH WING | 17 today, then 20 | 7 |
| Base people | Small figures of soldiers, scientists and engineers at work (the user's base-view idea). New: refugees, who eat in the mess and live in their quarters | 3 roles today, then 4 | 7 |
| Trees and plants | Per biome: 2 to 4 trees, bushes, ground plants, crops; each in four seasons | 7 biomes | 8 |
| Rocks and ground forms | Boulders, cliffs, dunes, ice ridges, river banks | per biome | 8 |
| Buildings | Per biome: houses, barns, sheds, shops, with insides and broken versions | 7 biomes | 8 |
| Field clutter | Walls, fences, hedges, crates, hay bales, log piles, signs, poles, wells, street things | about 30 | 8 |
| Civilians and animals | Townspeople and livestock (they are what the collector craft takes). Each civilian also needs a "hit by the fluid" look: glowing, melting | to be decided with the user | 8, glow from 3 |
| Player craft | Every craft, outside, inside (the troop bay is on the battlefield), on the ground and in the air. The Heron is a twin-rotor transport helicopter with a rear ramp; the starting fighter is an ordinary jet. Both present-day in look | 5 land, 5 sea later | 9 |
| Enemy craft | Every class: flying, landed, crashed, and its inside | 4 land, 1 sea later | 9 |
| Craft weapons | Each weapon as fitted to a craft | 12 | 9 |
| Ground vehicles | Cars, trucks, tractors, wrecks as cover | about 8 | 9 |
| The two final sites | Land: the Seed on the far side of the Moon. Ground built from real lunar surface maps; a sky showing the line between the lit and dark halves; the fight is on the dark side, lit by the Registrar's own lights; the cube core. Sea: Verity Deep (deferred, kept as it is) | 2 (1 now, 1 later) | 9, after lore; lights from 3 |
| The ending | The freed Tenders' vote and merge into a maker, a form nobody has seen before; the end screen with the last word. There is no pass mark, so the scene must work with one Tender or with many | 1 scene | 9, after lore |
| Effects | Muzzle flash, tracers, smoke, fire, blasts, dust kicks, arcs, blood, debris. New: glowing taker fluid (spit, pools, on bodies), Bloat cloud, magma blast, shotgun spread, slow Moon dust, the ground shifting and dusting over a buried Gorger, the Maul's spike breaking, sparks from a rolling Cinder | about 15 today, then about 23 | 3, then each phase |

Motions each group needs:

| Group | Motions |
|---|---|
| Soldiers | Stand, walk, run, crouch walk, kneel, go prone, turn; aim, fire (single, burst, auto), reload, throw, use item, heal another; climb, drop, open door; hit reactions by body part, stagger, panic, burning; fall dead in several ways, lie wounded, be carried; idle fidgets. Each weapon class changes the carry, aim and reload. New: pump and fire the shotgun, draw the knife and strike; fear reactions (flinch, freeze, back away), one set for each land fear: the dark, fire, tight spaces and the Glow; lie unconscious, be dragged clear, withdraw to the craft; struggle when an early human worker clings on; use the handheld radar; low-gravity versions of walk, jump, throw and fall for the Moon |
| Soldier portraits | Small face motions for each of the six service stages: quick eyes and fidgets when new, stillness and a fixed stare when worn. Since the sixth session the portrait is a picture of the soldier's 3D head, so these motions are to settle against that |
| Land creatures | For every kind: idle, move in its own way (walk, slither with a real body wave, glide, hover, drift, crawl), turn, attack (each kind of attack), take a hit, die, lie dead; the electrical flicker that stops at death. Special acts by kind: Regent reaches a soldier; Kite circles, marks, fires its daze shot; Bloat drifts and bursts; Regent hesitates and is recycled ("The split vote"); Gorger lies buried with the ground shifting above it, erupts, drags down; Maul blasts magma, eats bodies and kit, loses its spike and goes wild; Cinder breaks off a Maul, rolls and tumbles as a cube, sets fires, eats, swells a size at a time |
| The two machines | Shape-changing between forms: plates slide, turn and fold through each other, exact and silent, never like a living thing. Taker: travel, scout, open, spit, melt a body or wreck into a pool. Builder: travel, open, repair, raise cover, build a taker over several turns. Both: core exposed while working; shut down and fall apart |
| Freed aliens as soldiers | Their creature motions, changed for our side: wearing a harness, following orders. The Regent reaches, with no human weapon in hand. The Tender stops and senses Reach and machines. The Lash asks pardon before its first shot at each target. Tenders gather, vote and merge in the ending |
| Husks | A taken soldier's motions, made wrong: delayed, off balance |
| The human worker | Per batch: early ones move wrongly and stiffly, late ones move like people. Early: run at the squad, cling to a soldier, call out (the "duck calls"). Late: stand among civilians, beg, call soldiers by name, then draw a weapon |
| Civilians and animals | Stand, walk, run, cower, fall. New: run toward soldiers, hide behind them, go to the craft when ordered; melt, panic and run at soldiers when hit by the fluid |
| Player craft | Fly, hover, land, take off; rotors (two on the Heron), ramps and doors; gear; damage and smoke |
| Enemy craft | Fly, hover, land, crash; doors; power glow; breaking up |
| Ground vehicles | Parked; burning; wrecked (they do not drive in battles) |
| Base modules and people | Doors, lifts, machines running, lights; a module going dark; people walking, working, sleeping, eating in the mess; the Scrub Room running |
| Trees, plants, cloth | Wind sway by strength of wind; fall when destroyed; burn |
| Buildings and clutter | Doors and windows; break in stages; burn; collapse |
| Weapons and items | Moving parts when fired and reloaded; shells; magazines; pin and lever on grenades |

Three things must be built before any model or motion can be shown, at the
start of phase 4. The first one comes before every character or vehicle
model:
- **The scale sheet.** See the next section.
- **The animation system.** The engine cannot bend a model. We write the
  part that reads bone positions for the current moment and bends the model
  on the graphics card, then test it on one soldier walking.
- **The model pipeline.** One agreed file format out of Blender, one loader
  in the game, one script that bakes textures and writes both. Every later
  model goes through it.

#### Animation list (proposed, to settle with the owner)

Added 2026-11-13 at the owner's request. **This whole list is proposed. The
owner has not agreed it.** It is drawn from rules already decided. It feeds
graphics phase 4 (soldiers; the animation system is built at its start),
phase 5 (creatures and refugees) and phase 8 (the human worker). It sits
beside the "Motions each group needs" table above, which is the older and
wider list. Entries with no support in `LORE.md` or `NAMES.md` say "to
settle".

*Soldiers, moving*
- Walk, run, injured run, panicked run.
- Moving while mind-taken (a Husk). To settle: how a taken soldier moves
  and whether it is a separate set.
- Kneel down and stand up. Going up or down a level (climb, drop).

*Soldiers, acting*
- Snap shot, aimed shot, auto burst, shotgun shot, knife attack, reload.
- Throw: grenade and smoke grenade. Throwing a flare is to settle (flares
  are named only as a light).
- Use a TRAUMA KIT. Go on OVERWATCH. Reaction shot.

*Soldiers, states*
- Idle, idle wounded.
- Panic. To settle: whether it looks frozen or cowering.
- Stunned (the lore has stun weapons; how a stunned soldier falls is to
  settle). Death (shot, fire, blast).
- A fear biting: the dark, fire, tight spaces, the Glow.
- A hidden trait showing itself.

*Refugees*
- Regent using Reach, Tender scouting, Lash aiming and firing (the Lash asks
  pardon before its first shot at each target).

*Creatures* (every kind in the land roster: Regent, Tender, Lash, Gorger,
Kite, Bloat, Maul, Cinder, the taker, the builder)
- For each: idle, move, attack, hit, death.
- Special ones the lore already states: a buried Gorger showing signs and
  coming up; the Maul going wild when its control spike is destroyed;
  Cinders rolling, breaking off a Maul and growing; the taker spitting
  Glow.

*Human worker*
- One set per batch stage as it improves (number of batches to settle).

*Replay*
- Cinematic camera moves. To settle: what the cinematic view is.

#### The scale sheet (decided and built 2026-11-13, tenth session)

Built in `source_assets/scale/scale_sheet.json` (with helpers `scale_lib.py`
and `size_chart.py`), before any character or creature was modelled.

- **One small sheet of sizes.** Both the game and the Blender model scripts
  read `source_assets/scale/scale_sheet.json`. There is only one copy.
- **One settled anchor:** a battlefield square is **`2.0 m` across**, and a
  standing soldier in helmet and boots is **`1.8 m` tall** (decided
  2026-11-13, tenth session; closes question 26). Job `K1` landed in Wave 2: the game draws
  2 m squares. One rule still uses the old size (`RULE_SQUARE_M = 1.65`).
- **Derived sizes in `scale_sheet.json`:** soldier shoulder width `0.55 m`
  (`0.70 m` with kit), door `1.0 m` wide by `2.1 m` high, low cover `1.0 m`,
  full cover `1.9 m`, ceiling `2.6 m`. Weapon ranges in metres, throw
  distance, and Moon jump height move when Step B migrates rules from
  `1.65 m` to `2.0 m`.
- **Settled footprints (in `2 m` squares):**
  - `1×1`: soldier (`1.8 m`), Regent (`3.6 m` tall), Tender (`1.1 m`), Kite
    (`1.8 m` span at `6.0 m` flight height), Bloat (`1.5 m` across at `1.2 m`
    underside height), taker/Brooder (`1.2 m` closed at `1.0 m` hover, `1.8 m`
    scout wing at `4.0 m`), Cinder (`0.3 / 0.6 / 1.0 m` growth stages), and
    Gorger head-out (`3.0 m` proud).
  - `1×2`: Lash (`3.5 m` trunk, `1.7 m` high, `2.6 m` barbed rifle).
  - `1×5`: surfaced or dead Gorger (`10.0 m` long; `0` squares while buried,
    with a `2.0 m` sign patch heaving `0.04 m`).
  - `2×2`: Maul (`3.6 m` wide, `3.8 m` deep, `3.5 m` body height plus `1.0 m`
    control spike) and builder/Lathe (`3.6 m` spread with `2.6 m` blade legs;
    `1.8 m` closed bud).
- **Automatic checks (`S1_size_checks`).** `source_assets/scale/check_sizes.py`
  verifies every model's `size*.json` against its declared footprint, height
  (`±5%`), `40,000`-triangle cap, and door/cover clearances.
- **Honest cheats are written down once, in `scale_sheet.json`.** The Lash's
  rifle barrel and the taker's `0.1 m` ring overhang block nothing; Kite and
  Bloat hang above their single square; a buried Gorger blocks no square.

#### Which AI model does what

Fable is needed where the work is judged by eye or where one mistake is hard
to see. Opus and Sonnet are cheaper and good enough for code that can be
checked by building it and running the self-test.

| Work | Model | Why |
|---|---|---|
| Design sheets, lore, art direction with the user | Fable | Taste and consistency across the whole game |
| Blender modelling, texturing and rigging by script | Fable | Judged by reading renders; shape mistakes are subtle |
| Posing motions from reference frames; judging motion strips | Fable | Weight and timing are judged by eye |
| Shaders, lighting, weather, effects in `gfx.rs` | Fable | Small errors look almost right |
| Screenshot rounds and the harsh art-director judging | Fable | The standing brief depends on it |
| Animation system design (bone maths, blending between motions) | Fable | Wrong maths gives bent limbs that are hard to trace |
| Animation system and model loader, written to a finished design | Fable | Bone and blending mistakes show as bent limbs, seen only by eye |
| Blender export script, file format reader and writer | Opus | Exact but checkable: export, load, compare |
| Game rules, new mechanics, enemy behaviour, save slot | Opus | Logic that the self-test and unit tests can check |
| Rule bugs | Opus, Fable if it stays unfound | Start cheaper |
| Drawing, lighting and motion bugs | Fable | Small errors look almost right and are seen only by eye |
| Which motion plays when, and the timing of blends between motions | Fable | Judged by watching it move |
| Table rows and names for a finished model or motion | Sonnet | Repeated, pattern-following work |
| Menus and screens that only lay out text and boxes | Fable for the layout, Sonnet builds it | Simple and easy to check by screenshot |
| Debug flags, self-test cases, small refactors, renames | Sonnet | Mechanical |
| Keeping `STATUS.md`, `CODE_MAP.md`, `NAMES.md` in step with the code | Sonnet, checked by Opus | Reading and comparing |
| Batch jobs: baking many textures, exporting many models with one proven script | Fable | Fable runs the proven script and looks at every result; a bad bake is only caught by eye |

Added 2026-11-13 for the game systems track. Same convention, new rows:

| Work | Model | Why |
|---|---|---|
| Trait sheet, fear list, earned-trait list, portrait stages (with the user) | Fable | Design and story; the user decides, Fable keeps it consistent |
| Creature rule sheets where `LORE.md` leaves gaps; species sheets for refugees | Fable | Lore first, then rules |
| Signpost mission scripts; the worker's voice ("duck calls") sound design; the ending | Fable | Judged by feel, not by a test |
| Lunar maps and dark-side lighting | Fable | Judged by eye |
| Records, loot, trait and fear rules, creature behaviour, base rules, mission framework, low gravity | Opus | Logic the self-test can check |
| Splitting the simulation from the drawing (for 3.0) | Opus | Large but checkable: results must not change |
| Table rows (weapons, items, modules), the Slag column, new self-test cases, removing the Trestle | Sonnet, checked by Opus | Pattern-following work |
| The soldier file screen | Fable for the layout, Sonnet builds it, checked by Opus | A screen that lays out boxes and text |
| Keeping `MECHANICS.md`, `mechanics.json` and `NAMES.md` in step after each package | Sonnet, checked by Opus | Reading and comparing |

Added later on 2026-11-13, after the third lore session:

| Work | Model | Why |
|---|---|---|
| The six portrait looks, scars and earned-trait marks | Fable | Judged by eye |
| Building the head from slider values (10b) | Fable | A face that is slightly wrong is caught only by eye. Sixth session (2026-11-13): replaces drawing overlays on a player's picture |
| The photo step (10c) | Opus | Exact work with geometry and files. Sixth session (2026-11-13): replaces the picture crop |
| Soldier pool storage on disk and how pool soldiers arrive in a campaign | Opus | The game's first player file; a mistake here loses or leaks someone's soldiers |
| The soldier pool screen and its name box | Fable for the layout, Sonnet builds it, checked by Opus | A screen that lays out boxes and text |
| Sides (wild, civilian), ways to lose a soldier alive, mission goals | Opus | Rules that touch how every battle ends |
| The base-interior map builder | Opus for the map and rules, Fable for the look | Checkable layout first, then judged by eye |
| How much each Tender weakens the Seed (the curve) | Fable for the curve, Opus for the rule | Feel first, then a plain number rule |
| The human worker's text lines and generated calls | Fable | Judged by feel |

Added later on 2026-11-13, for package 0, the test bench:

| Work | Model | Why |
|---|---|---|
| The split of the bench's parts, and the format of its reports (event report, dice log, win-rate and money tables) | Fable | Design: a bad format hides the numbers the sub-agents must read |
| Separating the rules from the drawing, so the same rule code runs with no window | Opus | Large but checkable: results must not change |
| The proper save system (the file, its version, what is stored) | Opus | A mistake here loses or corrupts a campaign |
| The three scripted players (careless, average, careful), the report writers, the command-line options | Sonnet, checked by Opus | Pattern-following work with a clear target |
| The IRON MAN and FIXED DICE options on the new-campaign page | Fable for the layout, Sonnet builds it, checked by Opus | Menu wiring on top of the save system |
| The scale sheet, its size checks and the size chart | Fable for the design, Sonnet for the check scripts | Sizes and cheats are judged by eye; the checks are mechanical |

**Working rule (decided 2026-11-13, amended the same day).** Design decisions are made by Fable. All design and animation jobs are done by Fable itself, not by a sub-agent: the look, models, textures, pictures, motion, and judging any of them. Other actions go to a sub-agent on the smallest model that can reasonably do them: rule code, editing documents, commits, pushes and mechanical batch jobs.

Rule of thumb per phase: Fable makes everything that is judged by eye (every model, texture, motion, picture and screen layout) and judges all results; Opus builds the rule systems and file handling; Sonnet does table rows, wiring to a finished layout, documents and checks.

Changed 2026-11-13 after the amendment: moved to Fable: the animation system and model loader, which motion plays when, batch bakes and exports, portrait overlays, the head builder (10b), drawing and motion bugs, and screen layouts. Rule code stays with Opus and Sonnet.

Debug controls added along the way (typed after the program name, before
`--demo`; full notes in `CODE_MAP.md`):
- `--clock "2027-06-21 8am"`: set the date and local time.
- `--weather clear|rain|snow|dust|storm|blizzard|duststorm`: force the weather.
- `--site <lat,lon>`: put the battle at a real place; biome and season follow.
- `--biome <n>`: force a biome by number.
- `--seed <n>`: build the same map again.
- `--view wide|tele|low`: pick a camera view.
- `--t <seconds>`: how long to run before the screenshot.
- `--frametime`: show the frame-time readout.
- `--screenshot <file>`: save a picture and exit.

How every graphics phase is run (the user's standing brief):
- At least three improvement rounds. Each round: take screenshots, read
  every one, judge it as a harsh art director and name the three weakest
  things, fix those, repeat.
- Target 60 frames a second at 1920×1080. If under 50, make it faster before
  adding anything; lower the internal resolution before cutting effects.
- Report in five lines or fewer: what changed, best moment and the flags to
  see it, known flaws, what the next phase needs.
- The look (`ART_BIBLE.md`): camera stays high; helicopter long-lens aerial
  documentary. Not wanted: plastic default materials, uniform tiling
  textures, bloom over everything, cartoon fire, flat ambient fill.
- Blender bakes are scripted, tested small first, and each baked file is
  checked. Models are made by us; CC0 Poly Haven surfaces and skies allowed.


#### What the first design round showed (all proposed; to settle with the owner)

**The model loader is the gate.** The game draws props as plain boxes
(`draw_prop` in `src/tactical/scene.rs`). A loader for our model file now
exists (`src/model.rs`) but the game does not call it yet (waves W62 to W66). One
script must bake each model's surface into pictures and export it, and the
engine must load and draw it. Creatures, soldiers and props all wait on
this. Already planned in phase 4; nothing else in the art can reach the
screen before it.

**A texture pass comes after the shape pass.** The first models carry
shape and base surface only. Rich surface detail (moss, grass, wear, wet)
is later work. Which creatures carry growth is lore and is the owner's to
decide first.

**Map recipes (new job, not yet scheduled).** The roadmap lists the art
for buildings and street furniture and notes that the map generator gives
every map the same layout. Nothing yet says how a place is put together.
Proposed:
- Buildings are assembled from a kit of parts sized to the 2 m square
  (wall, window wall, door, roof edge, pump, canopy post, shelf, counter,
  sign), not modelled whole. Roughly 40 to 80 pieces cover a town.
- A recipe says what a place contains ("a fuel station is a canopy, 2 to 4
  pumps, a shop of 3 by 4 squares, a sign by the road"). Clutter rules
  place the small things ("desks face walls, lamps stand every 5 squares
  along a road").
- Recipes are rule code, not art, and sit beside the map generator fix.
- Test first: whether macroquad can draw a town of repeated pieces inside
  the 65,535 draw buffer limit. Repeated pieces must be drawn in batches
  and far pieces need simpler versions. Build one test building end to
  end and measure frame time before making the full kit.
- Props carry less detail than creatures, so the creatures stand out.

**Destruction pipeline (new job, not yet scheduled).** The roadmap says
buildings "break in stages; burn; collapse". Today the rules have one
step: an obstacle at 0 cover is cleared and vanishes. Proposed:
1. Each breakable piece is modelled in states in one Blender file: whole,
   damaged, wreck. This is the same idea as a creature's dead form.
2. The change between states is a swap hidden behind a blast, smoke and
   debris. The game does not blend one model into the next.
3. Debris is one small shared set of chunks (metal, glass, wood,
   masonry), not unique pieces per prop.
4. Only a few things get real motion: a tree or lamp post falling, a wall
   section dropping, a roof sagging. These need the animation system.
5. Rules drive it: each piece needs a toughness, a flammability value
   (nothing has one today) and what it does on breaking: nothing, burn,
   or explode.
6. Three states roughly triple the modelling for a piece, so the list of
   what can break is chosen, not "everything".

To settle with the owner: which props do something when destroyed, and
whether wrecks stay on the map as new cover. Both are places where
players find their own stories.

#### Phase 4 Gate — Model, Texture & Animation Pipeline Design (2026-12-17)

Nothing from Phases 4 to 9 reaches the battlefield until one deterministic
exporter in Blender and one fast loader and skinning path in `src/gfx.rs`
exist, engineered around miniquad `0.4.11`'s **12 texture slots per shader
pass** and **65,535 vertices per drawcall buffer** (`MB_MAX = 60_000`):

- **Compact binary model container (`.dem`, `src/model.rs`, zero external Rust crates):**
  - Exported by `source_assets/blender/export_dem.py`: magic `b"DEM1"`, format
    version `u32`, `scale_sheet.json` id + `[w, d]` footprint, AABB in metres,
    LOD0 (scene) / LOD1 (`35–45%` shadow/far) submesh table, `<= 60,000`
    vertices, and `u16` indices (`<= 65,535`).
  - Static vertex (`32 B`): `pos [f32; 3]`, packed normal, atlas `uv [u16; 2]`,
    baked AO `u8`, `gfx::mat` `u8`, tint/part mask `u16`. Skinned vertex
    (`40 B`) adds `joints [u8; 4]` + `weights [u8; 4]` (`<= 48` bones/figure,
    `24 Hz` keyframe clips blended on CPU into `3×4` affine bone matrices).
- **4-slot GPU texture budget fitting `scene_mat` (`8` used + `4` free = `12`):**
  - `Slot 8 (ModelAlbedoRough, RGBA8)`: baked sRGB albedo + roughness.
  - `Slot 9 (ModelNormalAo, RGBA8)`: tangent normal + cavity/contact AO + metal mask.
  - `Slot 10 (ModelEmitTint, RGBA8)`: self-lit emission mask (`#ffa01e` amber,
    `#c8e61e` Glow, `#ff5a0c` magma, `#cfe4ff` arcs) + runtime tint mask.
  - `Slot 11 (BonePalette, RGBA32F)`: `3` texels per bone fetched via
    `texelFetch` in GLSL `3.30` (static meshes bind identity bone `0`).
- **6-pass vertex & frame-time budget (`<= 16.6 ms` at `1920×1080`):**
  - Sculpted `30k–40k`-tri Blender sources bake down to `1,500–3,500`-tri LOD0
    game units (`35–45%` LOD1 in the `1` sun + `4` lamp shadow passes) and
    `150–600`-tri building pieces.
  - Static world geometry moves out of per-frame CPU `MB` rebuilds into
    persistent GPU chunk buffers (`<= 60,000` verts) rebuilt only when
    `damage_obstacle` mutates a tile.
- **Second-pass `VERDICTS.md` creature fixes** (Regent `10 cm+` calves and dead
  pose, Tender plate/silhouette, Lash darker sun hide and `10 cm+` grass clumps,
  Gorger stone bevels and rolled dead silhouette, Kite curved spars and night
  veins, Bloat non-eye stitch patch and wet dead sac, Maul asymmetric lenses
  and non-hilt spike/collar, Cinder `1.00 m` large cap and crusted fissures)
  run together with UV unwrapping and atlas baking once Q65 and Q66 are settled.

#### Two-Metre Square & Multi-Square Unit Architecture (`K1` -> Step B Rules)

- **Names in this section are older than the code.** `explode` is now a
  thin wrapper over `resolve_explosion`; `tick_smoke_and_fire` is
  `tick_fire_and_smoke_tiles`, and burning units are handled in
  `resolve_turn_start`; `stray_miss_squares` has moved. Find them by name.
- **Step A — `K1` Drawing-Only `2.0 m` Squares (done in Wave 2, zero rule drift):**
  - Set `pub const TILE: f32 = 2.0;` in `src/tactical.rs` (board becomes
    `52 m × 52 m`; scale `shadow_begin` radius proportionally `34.0 m` -> `42.0 m` (`21.0 * TILE`) so `52 m × 52 m` corners and low-sun shadows stay inside the `4096²` shadow map).
  - Add `pub const RULE_SQUARE_M: f32 = 1.65;` for `stray_miss_squares`
    (`src/tactical.rs:614–618`), rescale the procedural box soldier in
    `draw_soldier` to **`1.80 m`**, and add a unit test asserting
    `(TILE - anchor.square_m).abs() < 1e-6` against
    `source_assets/scale/scale_sheet.json`.
- **Step B — Rule Migration to `2.0 m` & Multi-Square Footprints (after Q64):**
  - Migrate `RULE_SQUARE_M` to `2.0 m`, review weapon/throw/jump ranges in
    metres, and store `footprint: (u8, u8)` per unit (`Battle::unit_squares`).
  - Sweep full destination footprints in `walk_cost`, `path_to`, and
    `reachable`, and enforce **single-unit hit deduplication** across:
    (1) `walk_line` / `line_of_fire` (`seen_friends: u64` bitset so a `2×2`
    friend gives `-25` once, and target squares never self-block),
    (2) `fly_stray` (skip all shooter/target squares per `T2`, plus
    `tested_units: u64` bitset so each bystander rolls at most once),
    (3) `explode` (minimum distance across `unit_squares(i)` in the unit loop,
    never inside the `dx/dy` tile loop), and
    (4) `tick_smoke_and_fire` (at most one burn tick per unit from its hottest
    occupied tile). Separate non-blocking visual overhang from rule squares.

#### Map Recipes & Staged Destruction Pipeline Design (Proposed, Q67)

- **Single-building gate first:** build one `2 m`-grid roadside fuel-station
  recipe (`3×4` shop, `4×6` canopy, pumps, forecourt wall, sign, clutter) and
  benchmark 7 copies (~300 pieces) across all 6 passes in a live loop (`< 12 ms`
  frame time, `< 60,000` chunk vertices) before modelling the `40–80` piece kit.
- **Place recipes + clutter grammar + 3-state breakables (`Whole -> Damaged -> Wreck`):**
  `PropDef` rows carry `toughness`, `flammability: u8` (`0..=3`), and
  `on_break: OnBreak` (`None | Burn | Explode` routed through pure
  `resolve_explosion`), hiding swaps behind one shared debris set (`metal`,
  `glass`, `wood`, `masonry`).

### 2.0 — Our version
- One merged campaign: land and sea in the same war, balanced by playtest.
- The Registrar storyline (`LORE.md`) replaces today's two-finale
  structure.
- Deeper systems chosen from the ideas list below.
- New rules sheet written from our own design, not placeholder values.
- The repository was created early, on 2026-11-13, at the user's request:
  https://github.com/iannitram/defending-earth (public).

### 3.0 — Multiplayer, server-hosted
- Players claim countries and run their defence from inside them.
- Trade between players.
- Collaboration with the enemy as a real option, with a cost.
- Soldiers cross between players' games: a soldier taken in one game can
  appear as an enemy in another.
- Join or be wiped out (the user's idea, 2026-11-13): a player who loses is
  offered a choice, to join the Registrar's side and keep playing or to be
  wiped out. What a joined player controls is still open. See package 9 of
  the game systems track.
- Still open for 3.0: what happens to a soldier-pool soldier (name and
  slider values) when that soldier crosses into another player's game.
  Pool data is private (package 10), so the safe starting answer is that
  it never leaves the player's machine. (Sixth session: there is no
  stored picture any more, only slider values.)

Groundwork that should start early so 3.0 is not a rewrite:
- Soldier, wound and history records stay small, self-contained and easy
  to write to a file and read back (also needed for saves in 1.0).
- All randomness stays seeded and reproducible per mission.
- Simulation kept separate from drawing, so a server can run a battle without
  a window. Today they share one file.

### 4.0 — Mixed reality (the user's idea, 2026-11-13)
A headset version where the game sits in the player's room.
- The situation map floats in front of the player.
- The base stands on a real table, with its readouts and the decisions
  waiting to be made hanging overhead.
- Battles play out as a tabletop scene the player can walk around, lean
  into, and scale up or down by hand.

Groundwork that keeps this possible: simulation separate from drawing (also
needed for 3.0), no rule that depends on a fixed camera, and models that hold
up when seen close and from any side.

## Game systems track (added 2026-11-13, the user's request)

This is a second list of work, separate from the graphics pass. The
graphics pass is about how things look. This track is about rules and
records: the things decided in `LORE.md` that the game does not do yet.

It does not change the order of the graphics phases. Each package below
names the graphics phase it fits best with, so the rule and the picture
for the same thing can be made close together.

How much of each package is built is in Part 2 and on the wave cards. The
package text below says what each system is for and what was decided.

Added after that on 2026-11-13, decided by the user and the lead: **package
0, the test bench.** It is the first package of the track, before every
other one. It is numbered 0 so that the numbers of packages 1 to 10 and every
cross-reference to them stay as they were.

Revised later on 2026-11-13 for the third lore session ("Third session:
the open questions" in `LORE.md`). What changed:
- New **package 10, the soldier pool** (the user's idea).
- New part **1a-2**: ways to lose a soldier alive.
- New part **5b**: a map of the inside of the base.
- Package 1c now also adds the wild side and the civilian side.
- Packages 3, 4, 5, 6, 7 and 8 are rewritten where the answers changed
  them.

### Words used here

- **Record:** a small set of numbers the game keeps about something, such
  as how many missions a soldier has fought.
- **Self-test:** a fixed battle the game plays by itself and compares with
  a stored result. If the result changes by accident, a rule was broken.
- **Test bench:** a way to run battles and whole campaigns from the command
  line, with no window, and print reports. A test tool, not a second game.
- **Seed:** the one number a campaign starts from. Each battle's dice start
  from it and the battle's number, so the same seed replays the same battle
  exactly.
- **Dice:** the game's random numbers. They are "seeded": the same starting
  number always gives the same rolls, so a battle can be replayed exactly.
- **Slot:** a numbered place in a fixed table. Slots are never renumbered,
  because other parts of the game point at them by number.
- **Hook:** a marked place in the code where a rule for one thing can be
  added without touching the rules for everything else.
- **Side:** which team a unit is on. Today there are two: ours and the
  enemy's.
- **Goal:** what ends a mission in a win. Today the only goal is "no enemy
  left alive".
- **Overlay:** a see-through layer drawn on top of a picture, such as grime
  or a scar.
- **Size:** small is about one work session. Medium is a few. Large is
  many, split into parts.

### Facts that shape the whole track

- There is no save game yet. So nothing here can break a save. Every new
  record is kept small and plain, so the save slot (1.0) and multiplayer
  (3.0) can store it later. Package 0 builds the proper save system, so
  from then on the records it writes are a file format that must be
  versioned.
- A soldier's mission count now goes up (package 1a, built). Traits,
  portraits and earned traits needed that first.
- Any new dice roll in the self-test's path changes its result. Each
  package says whether the self-test is safe. Where it is not, the stored
  result is re-made on purpose and compared.
- New rows go at the end of tables. Nothing is renumbered.
- Names inside the code stay as they are (for example the fields are still
  called `lattice` and `electrolyte`). Only what the player reads changed.
- The soldier pool (package 10a, built) is the game's first player file.
  It lives in the player's own data folder, never in the project folder,
  because the project is published. Saves will live beside it.
- Exact numbers are set with the test bench, then checked by playing, once
  each system exists. Until then every such number is a named value kept in
  one place, so it is easy to find and change. The bench runs thousands of
  battles with the same seeds, so a change to one number can be compared
  fairly.

### The packages at a glance

| # | Package | Needs first | Pairs with graphics phase | Size | Model |
|---|---|---|---|---|---|
| 0 | The test bench: battles and campaigns with no window, repeatable dice, scripted players, event report, dice log, agent play, proper save system, IRON MAN and FIXED DICE | nothing | none; phase 3 may come first or run alongside | medium to large (an estimate: the tangle of rules and drawing is not measured yet) | Fable for the split and report format, Opus for separating rules from drawing, Sonnet for scripted players, reports and menu options to Fable's layout |
| 1 | Groundwork: honest records, ways to lose a soldier alive, Trestle removal, a behaviour hook per creature, the wild and civilian sides | 0 | 3 (no art needed) | 3 medium, 1 small | Opus; Sonnet for the Trestle, checked by Opus |
| 2 | SHOTGUN, KNIFE, SLAG, real loot | 1 | 6; Glow pools with 3 | 2 medium, 1 small to medium, 1 small | Opus for rules, Sonnet for table rows |
| 3 | Soldier strengths, fears, earned traits, six-stage portraits, ribbons (3f) and footprints (3g) | 1 | 4 | large | Fable for the sheets, the six looks and the ribbon and citation design, Opus for rules, Fable for overlays, Sonnet for the file screen to Fable's layout |
| 4 | Creature rules, one kind at a time, with wild Mauls and Cinders | 1; Slag from 2 | 5; taker fluid and Cinder fires with 3 | large (7 medium parts, the Maul part larger) | Fable for sheets, Opus for rules, Sonnet for self-test cases |
| 5 | MESS HALL and hunger, SCRUB ROOM, REFUGEE QUARTERS, infection and sabotage; 5b the base-interior map | real loot from 2; 1a | 7 | medium, plus 5b large | Opus for rules and the map, Sonnet for rows and screens to Fable's layout, Fable for icons and the interior look |
| 6 | Freed aliens ("refugees") as soldiers, with harnesses | 1, 3 and 5 | 4 and 5 | large | Opus, with Fable for species sheets |
| 7 | Five signposts and the human worker | 1 (all parts); civilians from 4; 5b for "The open door" | 8 | medium to large for the framework, medium for the worker, small per signpost | Opus for the framework and rules, Fable for scripts, lines and sound |
| 8 | The Moon finale, with no pass mark | 6, 7, and graphics phase 3 | 9 | large | Fable for ending, maps and the curve, Opus for rules |
| 9 | Multiplayer: join or be wiped out | records from 1, 3 and 6 | none (version 3.0) | large | Opus for the split, Fable for the design |
| 10 | The soldier pool: 10a storage, screen, typing and arrival; 10b the hand-driven character designer; 10c the photo step | 10a nothing; 10b needs 10a, 1a and 3e; 10c needs 10b | 4 | 2 medium, and 10c to measure | Opus for storage and arrival, Fable for the head builder and the slider list, Sonnet for the screen to Fable's layout |

**Order:** 0, then 1 and 10a, then 2, 3, 10b, 4, 5, 6, 7, 8, 9. Part 10c (the photo step) comes after 10b.
- Package 0 comes before every other systems package. Graphics phase 3 may
  come first or run alongside it.
- Package 10a needs nothing, so it can be built beside package 1, once
  package 0 is in.
  The player can then make their soldiers, without pictures, straight away.
- Packages 2 and 3 can be worked on at the same time once 1 is in.
- Package 10b (the hand-driven designer) follows 3e, because the six
  stages and marks apply to the head it builds. Package 10c (the photo
  step) comes last, after 10b.
- Package 3f (ribbons) needs 3d and 1a, because it counts what soldiers
  do. Its level targets come from the test bench (package 0).
- Package 5 can start as soon as real loot (part of package 2) is in. Part
  5b can wait until just before package 7.

### Package 0. The test bench (decided 2026-11-13 by the user and the lead)

**Build state (2026-12-24).** Built: dice, shot rules, movement, turn start, Reach, blasts, the battle bench, the roll log, the seed bar. Not built: one shared alien AI (W11, W12), the two extra reports (W14), skill levels (W16), separate dice (W19), campaign state and commands (W20 to W22), saves (W23 to W25), the campaign bench and agent play (W26).

No art needed. First package of the track. Graphics phase 3 may come first
or run alongside.

**What it is.** A way to run battles and whole campaigns from the command
line with no window, and print reports. It is a test tool, not a second game
to maintain.

**The real work.** The rules and the drawing are tangled together today,
mostly in `src/tactical.rs` and `src/main.rs`. The rules must be pulled apart
from the drawing so they can run with no window. The size is an estimate
(medium to large) because the tangle has not been measured. **The bench must
use the exact same rule code as the real game, never a copy.** This is the
same split that versions 3.0 and 4.0 and package 9 need.

**The parts.**
- **Repeatable dice.** Every campaign starts from a seed. The campaign has
  its own dice, and each battle has its own, started from the campaign seed
  and the battle's number. Visual things use separate dice that are never
  logged. So the same seed replays the same battle exactly.
- **Scripted players, built in, at three skill levels:** careless, average,
  careful. They play thousands of battles or campaigns in minutes, with no AI
  cost. This is where the statistics come from: win rates, losses, money over
  time, and how many freed Tenders are alive at the end.
- **Event report.** Every signpost, trait trigger, fear and other event is
  listed with how often it fired. Anything at zero is broken or unreachable.
- **Dice log.** Every rule roll is logged with a label (who, what, odds,
  result). The player sees this roll log only after the battle, on the
  debrief. The bench compares the chance shown to the player with what
  actually happened over thousands of tries, and flags any gap. If the screen says 100 percent, it
  must mean 100 percent.
- **Agent play.** A text mode where the game describes the situation, an AI
  agent types an order, and the game reports the result. A few campaigns
  played this way find exploits a scripted player never tries. A person can
  type into it too.
- **A proper save system.** It needs the same save and seed work, so it is
  built here. Normal play: save at any moment, many slots, plus an autosave
  at the start of each turn. Each save records the game version. Until 1.0 an
  old save that no longer fits is refused with a clear message; from 1.0 on,
  old saves are upgraded. Details in `LORE.md`, "Fifth session".
- **IRON MAN MODE.** Chosen on the new-campaign page, next to the seed, and
  locked for the whole campaign. One save slot, saved by the game after every
  decision. When the campaign ends, won or lost, the save is kept as a
  finished record that can be looked at but not played on.
- **FIXED DICE.** Chosen on the new-campaign page and locked for the whole
  campaign. The save keeps where the dice are, so reloading and doing the
  same thing gives the same result. Doing something else first may give a
  different result. This stops reloading to fish for a better roll.

**How it is used.** Sub-agents read the reports, change one number, re-run
with the same seeds, and compare. Several can test different changes at once.

**What it does not do.** It measures whether the maths is balanced. It does
not measure whether the game is fun or readable. That is still judged by
playing.

**Every later systems package** says its numbers are tuned with the test
bench ("set with the test bench, then checked by playing").

**Models.** Fable designs the split and the report format. Opus does the
separation of rules from drawing. Sonnet writes the scripted players, the
reports and the menu options, to Fable's layout. The save system is Opus work, as the save slot
already is in the model table.

**To settle.** The report file format and the exact command-line options.
Which numbers the bench changes first. The open questions from the fifth
session are numbers 31 to 34 in "Still to decide with the user".

**Self-test:** the separation must leave the stored result exactly the same.

**Rule fixes decided in the fourth session.** A code review found six rules
that were not what was intended. They are made once the rules can run in
the test bench, and their numbers are set there, then checked by playing.
Details are in `LORE.md` under "Fourth session (2026-11-13): rule fixes
found in the code review".
- Dark and sight: darkness cuts human sight, light restores it, aliens and
  refugees see in the dark.
- Overwatch: reaction shots only for units put on OVERWATCH, the same for
  soldiers and aliens.
- Movement highlight: reachable squares use the real walking rule.
- Close attacks: each close-fighting creature has its own attack numbers.
- Enemy craft shots: hit as often as their accuracy number says.
- Reach roll: one roll for soldiers and aliens alike.

**How the code is restructured for the bench.** Decided in the fifth session
(2026-11-13). The rules for each step are in `LORE.md`, "Fifth session
(2026-11-13): dice, shot odds, battle rules and saves". The order inside
package 0:
1. Dice and shot odds, together. **Built and committed on `main` (2026-11-13).**
   Three kinds of dice with a roll log (`src/dice.rs`, 7 unit tests), and one
   shot-odds rule (`Battle::shot_odds`, `walk_line`) for the shown and rolled
   number, with height, range and cover (decided in the eighth session, see
   `LORE.md`). The `ROLL LOG` screen and the seed box are built (Wave 5). Not built yet:
   saves, `IRON MAN MODE` and `FIXED DICE` (waves W23 to W25).
2. Battle rules, built in window-free slices (`&GameData` + `Battle.dice` -> plain events):
   - **Slice 1: shooting and damage. Built and committed on `main` (2026-11-13,
     19 unit tests in `odds_tests`).** `resolve_shot` returns `Vec<ShotEvent>`
     with zero window/audio state; `play_shot` plays tracers, sound, debris, and
     log lines. Covers cover-band hits (`round_outcome`), strays (`fly_stray`),
     breakable scenery (`strike_scenery`, `damage_obstacle`), friendly-fire
     morale (`25%` unhurt, `50%` hurt, `100%` death), `Battle.incidents`, and
     the `50..=150%` `roll_damage` rule.
   - **Slice 2: movement, 8-direction `reachable`, and symmetric `OVERWATCH`.**
     Replaces 4-direction `.take(90)` `reachable` with an 8-direction Dijkstra
     search matching `path_to`; adds `resolve_move(&GameData, mover, path) ->
     Vec<MoveEvent>` resolving tile-by-tile TU deduction, visibility, and
     reaction shots immediately (`update_units(dt)` becomes pure visual
     playback); unifies `Unit.facing` (`atan2` vs `(sin, cos)` 90° mismatch), fixes `opportunity_fire` early-`break` and duplicate-shot bugs, and adds `overwatch: bool` so reaction shots fire only for units placed on `OVERWATCH` (symmetric for soldiers, refugees, and aliens).
   - **Slice 3: morale, panic, fear hooks, and bond proximity hooks.** Cuts
     `start_player_turn`, `start_alien_turn`, `tick_smoke_and_fire`, and
     `check_unit_panic` free of `&mut Game` (`Vec<TurnEvent>`), running wound
     bleed -> deduplicated fire burn -> `+15` morale recovery -> Package 3b
     fear hook (with flare/flashlight/non-feared-fire light steadying fear of
     the dark, Q70) -> bond proximity hook (Q41) -> panic check.
   - **Slice 4: `dt`-free alien command generation & per-creature dispatch.**
     Removes the `0.40 s` `alien_timer` gate from rule execution (`next_ai_command`
     emits `BattleCommand`s played back at `0.40 s` pacing on screen and
     microseconds in `--bench`), splits AI into per-creature hooks (`0..=11`),
     and replaces `weapons[0]` (`SERVICE PISTOL`) in alien melee with each
     creature's own natural weapon row.
   - **Slice 5: symmetric 1-roll Reach, pure `BlastEvent`s, and `BattleOutcome`.**
     Unifies player and alien Reach into `resolve_reach` (one shared roll),
     routes ground-targeted `Cannon`/`Launcher` shots through LOF + scatter/hit checks instead of raw `explode`, extracts `resolve_explosion` logging friendly blast hits to `Battle.incidents`, and replaces `finalize`'s 7 loose return values with
     one serializable `BattleOutcome` struct.
3. **Campaign state extraction & Decision G child `Dice` streams.**
   Extracts `CampaignState` and `CampaignCommand` out of `Game` / `base.rs` UI
   callbacks, and splits campaign randomness via `mix64(campaign_seed ^ TAG)`
   into `world_dice`, `recruit_dice`, `crew_dice(site_id)`,
   `trait_dice(campaign_seed, soldier_id)`, and passive tactical `spot_dice` so
   UI click timing, trait dealing, or Gorger spotting never shifts `--self-test`.
4. **Atomic versioned `SaveEnvelope`, `IRON MAN MODE`, and `FIXED DICE`.**
   Stored under OS user data (`~/.local/share/defending-earth/saves/` on Linux,
   never in the repo) via `.tmp` -> `fsync` -> `rename`, storing `CampaignState`,
   optional `BattleSave`, `Dice` cursors for `FIXED DICE`, and read-only
   `finished: true` archive mode for completed `IRON MAN MODE` campaigns.
5. **Headless `--bench` & `--agent-play` CLI + three calibration reports**
   (proposed for Q27): (1) Win-Rate & Economy across `careless`/`average`/`careful`
   bots, (2) Shown-vs-Rolled Dice Calibration (`|z| > 3.0` drift flag, exact
   `0%`/`100%` bounds), and (3) Event & Rule Coverage flagging zero-fire rules.

### Package 1. Groundwork

**Build state (2026-12-24).** Built: records, mission kind and gravity, story flags, lost soldiers, knock-out, WITHDRAW, Trestle removal, creature hooks, wild and civilian sides, home side. Not built: the goal (W17), waking and carrying (W32), the alien side taking a soldier (W40), the "none" soldier pointer (W18), a weapon row per creature (W41 sheet), the `held` status.

No art needed. Can be done alongside graphics phase 3.

**1a. Mission records.** Opus. Medium. Needs nothing.
- Adds: each soldier gets a small history: missions fought, times wounded,
  times panicked, friends lost, kills by creature kind.
- Adds: each mission gets a kind (normal, signpost, Moon), a gravity
  value and a goal. Every mission's goal starts as "no enemy left alive",
  as today. Packages 7 and 8 add other goals.
- Adds: the campaign keeps a list of story events that have happened, and
  a list of lost soldiers (abducted, mind-taken, left on the field). Each
  entry keeps the soldier's name, look, numbers and rank, so a copy can be
  built from it later.
- Fixes: the mission count goes up after each battle. Wounded soldiers now
  really rest for some days.
- Self-test: safe, as long as no new dice are rolled.
- Everything else in this track depends on this part.

**1a-2. Ways to lose a soldier alive.** Opus. Medium. Needs 1a. New.
- Why: the human worker first appears "after the Registrar has read one of
  the player's soldiers". Today that can never happen. A knocked-out
  soldier is counted as dead, the squad cannot withdraw, and the enemy
  never takes anyone.
- Adds: a soldier can be unconscious without being dead (unifying the `stun >= max_hp` vs `stun >= hp` check across `hit_unit`, `kill_unit`, and `finalize`). They can be woken or carried. Also fixes `monthly_tick`'s `SEPARATE TERMS` `last_delta` ordering bug and consumes studied captives from `captured_aliens` when study kills them.
- Adds: a withdraw action. The squad leaves, and anyone not aboard is left
  on the field.
- Adds: the enemy can take a soldier, by Reach or by carrying them off.
  Today its Reach can only frighten.
- Adds: after the battle, every soldier taken or left behind is written
  into the lost-soldiers list from 1a.
- The Maul's rule "eats unconscious soldiers" (package 4) also needs this.
- Self-test: at risk if anyone is knocked out in the fixed battle. Check,
  and re-make the stored result on purpose if it moves.

**1b. Remove the Trestle.** Sonnet, checked by Opus. Small. Needs nothing.
- Takes the Trestle out of the list of enemies that can appear.
- Its creature slot and its two item slots (the wreck and the disabled
  unit) are marked RESERVED and left empty. Nothing is renumbered.
- Its armour class stays in the table. The Lathe may want it later.
- Docs to bring in step: `MECHANICS.md`, `mechanics.json`, `NAMES.md`,
  `ART_BIBLE.md`.
- Self-test: safe.

**1c. A behaviour hook per creature, and more sides.** Opus. Medium. Needs
nothing.
- Today every enemy runs the same behaviour. This splits it so each kind
  has its own place to put rules. At first every kind behaves as it does
  today.
- Each unit gets a small status block: dazed, marked, melting, buried,
  held, how full it is, how much it has grown, how many turns it has been
  working.
- Enemies that bite or claw all share one stand-in weapon row today
  ("NATURAL WEAPON"). Each kind gets its own.
- **Two new sides, added together: wild and civilian.** Wild units obey
  nobody and attack whoever is nearest. Civilians are bystanders. Doing
  both at once means the rules below are re-read once, not twice.
- **A home side.** Each unit remembers which side it started on. Today a
  unit released from Reach always goes to the enemy, whoever it belonged
  to. It will go home instead.
- **Enemy units stop pointing at a soldier.** Today every enemy quietly
  points at soldier number 0 in the squad list. A taken alien that died
  while on our side would mark that soldier dead. The pointer becomes
  "none" for anything that is not one of our soldiers.
- With more than two sides, every rule that asks "is that the enemy?" is
  read again: who the enemy hunts, how a battle ends, what the player may
  target, who counts as a kill or a captive afterwards, and which drawing
  a unit gets. Reaction fire already asks "not my side", so it is fine.
- Wild units take their turn at the end of the enemy's turn. That is the
  simplest way, with no new turn.
- No wild unit or civilian appears in any battle yet. Package 4 puts them
  there.
- Done when: the self-test result is exactly the same as before.
- Packages 4 and 7 need this.

### Package 2. Shotgun, knife, Slag and real loot

**Build state (2026-12-24).** Built, all four parts. Open: Glow from pools is always zero until the taker exists (W43); weapons and armour are not drawn from stock (W47).

Pairs with graphics phase 6 (weapons, items, materials). Collecting Glow
from pools pairs with phase 3, where the glowing fluid is drawn.

**2a. SHOTGUN.** Opus for the rule, Sonnet for the rows. Small to medium.
- Adds the gun and its shells as two new items, and one weapon row at the
  end of the weapon list. Added to the starting stock.
- Rule: several pellets per shot. Strong up close, weak far away.
- Self-test: safe if only shotguns roll pellets.

**2b. KNIFE.** Opus. Medium.
- Adds the knife as an item and a weapon row, modelled on the dive knife
  already in the sea table.
- Rule: soldiers cannot attack at close quarters today. This adds it: the
  target must be on the next tile, no ammunition is used, and the knife is
  carried as a second weapon.
- The Gorger, melting civilians and clinging human workers are what make
  it matter.
- Self-test: safe.

**2c. SLAG.** Sonnet. Small.
- Adds Slag as a third material beside Spine and Glow, with a Slag cost on
  every workshop blueprint (zero for now).
- Shown in the workshop cost check, the stock readout and the market list.
- Needs the Maul rule (package 4) to produce it. Until then a debug flag
  can grant some for testing.
- Self-test: safe.

**2d. Loot from the battlefield.** Opus. Medium. Needs 1a.
- Replaces the fixed payout after every win.
- Glow comes from the pools still standing at the end. Spine comes from
  wrecks and bodies. Corpses are counted by creature kind. A Maul's corpse
  gives Slag by how full it was.
- Gorger corpses are counted as Gorger meat. Dead ones are fine. The mess
  (package 5) feeds refugees with it.
- How much Slag a full or an empty Maul gives is a named value, set with
  the test bench, then checked by playing.
- Until pools exist (package 4), a base amount stays so the player does
  not run dry.
- Self-test: safe. The economy changes, so the rules sheet
  (`MECHANICS.md`) is updated.

### Package 3. Soldier strengths, fears, earned traits, changing portraits, ribbons

**Build state (2026-12-24).** Built: dealing, storage, the soldier file, six-stage portraits, ribbon bars and history, citation unlocks and the book, the memorial wall, deployments. Not built: any effect in battle of a strength, fear, earned trait or citation; the reveal; bonds; shielding; moment of the battle; footprints. Waves W27 to W37.

Pairs with graphics phase 4 (soldiers). Large. Needs 1a: without it the
mission count is always zero.

**3a. Two pools: strengths and fears.** Fable for the sheet, Opus for the
rule.
- There are two separate lists. Every recruit is dealt **one strength and
  one fear**.
- **Strengths (8).** BRAVE, COLD, EMPATH, PROTECTIVE, RECKLESS, STEADY,
  SUPERSTITIOUS and LONER. All eight are strengths. Each has its catch
  built in (for example EMPATH can tell a copy from a person, but is hurt
  by civilian deaths). What each does is in `LORE.md`.
- **Fears (6).** The dark, fire, tight spaces, the Glow, water and sharks.
  Fears are the flaws.
- **Water and sharks are sea-only.** They do nothing on land and stay
  asleep until the sea campaign exists.
  - Proposed, to confirm with the user: they are not dealt at all in a
    land campaign. Otherwise a recruit could get a flaw that can never
    show. `LORE.md` only says they "stay asleep".
- Each entry has a name, a **trigger** (what makes it show itself) and an
  **effect**.
- **Hidden until triggered.** The first time a strength or a fear shows
  itself in battle, the battle log says so and it is written on the
  soldier's file. Until then the file shows "UNKNOWN". The soldier keeps
  two small "seen" marks, one for each.
- The numbers behind each strength are set with the test bench, then
  checked by playing.

**3b. The four land fears.** Opus. A fear only bites where the feared
thing is present, so a soldier may serve for years before it shows.

| Fear | How the game can tell | Ready today? |
|---|---|---|
| The dark | The battle is at night. The game already has a night test | Yes |
| Fire | A burning tile within a few tiles of the soldier | Yes |
| Tight spaces | Count the blocked tiles around the soldier: walls and high ground | Yes |
| The Glow | A pool, or someone hit by the fluid, in the soldier's sight | No. Waits for the Brooder (package 4) |

- **What a fear does** (proposed; `LORE.md` only says a fear "bites" where
  the thing is present, so this goes to the user first): while the thing
  is present, the soldier takes a morale hit at the start of each of their
  turns. Low morale leads to panic, as it already does.
- **The hit must be big enough.** Morale climbs back by 15 every turn
  today, and panic is only checked below 50. A fear that costs less than
  it gets back would never bite.
- **Standing in light steadies fear of the dark (decided 2026-11-13, tenth session).**
  Rule-side illumination marks tiles lit by a thrown hand flare, sky flare,
  active flashlight cone, or burning tile (`Tile.fire > 0`). Standing in that
  light steadies a soldier's fear of the dark — except fire light does not
  steady a soldier who also fears fire. Exact numbers are to settle (Q70;
  rule-side light never reads `gfx.rs`).
- **Dropped work.** The earlier plan had rain triggers and a heavy-rain
  flag for the fear of water. Water does nothing on land, so both are
  gone.

**3c. Where the strength rules act.**
- STEADY: the accuracy rule, where wounds lower aim.
- BRAVE, COLD, EMPATH, LONER, SUPERSTITIOUS: the morale loss when a
  squadmate dies, and the panic check.
- PROTECTIVE and RECKLESS: reaction fire and the start of the soldier's
  turn.
- EMPATH also tells a late human worker from a real civilian (package 7).

**3d. Earned traits.** Opus.
- A list of rules. Each rule is a test on the soldier's history from 1a and
  the trait it grants (shell shock after too much, competence after
  surviving alone, others to be designed).
- Checked once per soldier after every mission, next to promotions.
- Each earned trait also leaves a mark on the portrait (3e).

**3e. Portraits in six stages, with event marks.** Medium. Fable for the
six looks and the overlays, Sonnet for the five places the
portrait is shown.
- **Six stages**, from new recruit to the thousand-yard stare. The stage
  comes from the mission count. How many missions each stage takes is set
  with the test bench, then checked by playing.
- **Event marks** on top of the stage: a scar for each time wounded, and a
  change for each earned trait.
- The game works the portrait's state out from the soldier's history each
  time. It is never stored, so it can never go out of step.
- **How it is drawn** (changed in the sixth session, 2026-11-13). The
  portrait is a picture of the soldier's 3D head, built from the soldier's
  slider values (package 10). The stages and event marks apply to the
  head: lighting, grime, darker eyes, scars. This replaces the earlier
  plan of two ways (the game's own drawn face, and overlays on a player's
  picture). Until the head builder (10b) exists, the game's own drawn face
  stays.
- Because the game builds the head, it knows where the eyes are. No crop
  step is needed.
- The state is plain numbers. Nothing about drawing goes into the rules.

**3f. Ribbons and citations.** Medium to large. Fable for the ribbon and
citation design, Opus for the counting and the rules, Sonnet for the file
screen and the book of citations, to Fable's layout. Needs 1a and 3d. Added in the sixth
session (2026-11-13). Pairs with graphics phase 4 for the ribbon designs.
- **Ribbons replace jobs.** There are no classes and no fixed path. A
  soldier grows by what they do, again and again.
- **Eleven ribbons (names and 5-level cloth-and-metal design settled 2026-11-13, tenth session):**
  `RIFLE`, `SHOTGUN`, `KNIFE`, `EXPLOSIVES`, `MEDIC`, `SCOUT`, `OVERWATCH`,
  `REACH`, `SURVIVOR`, `CREATURES`, and `CHARMED` (`35 mm × 10 mm` woven cloth
  bar: bare cloth at level 1, 1/2/3 dull-metal `#7d776c` studs at levels 2–4,
  three dull-metal studs inside a thin dull-metal frame at level 5). `CHARMED` grows from stray kills, low-odds
  hits, and surviving high-odds enemy shots; what it grants in play remains Q61.
- **Five levels each.** A higher level replaces the lower one on the
  ribbon board on the dress uniform.
- **Creature ribbons.** Kills for beasts and machines. Captures for people
  (Tender, Lash, Regent): taking them alive earns the ribbon. Saving
  citizens on missions also earns a ribbon. Reason: living freed Tenders
  make the finale easier, so the ribbons reward what the story wants.
- **Only uses that matter count.** Healing a real wound, hitting an enemy,
  a grenade that hurts something. Less is gained for repeating within one
  battle.
- **Level targets come from the test bench.** Reaching the top level
  should take the whole campaign, not the first three months. The numbers
  for each level are set with the test bench, then checked by playing.
- **Favoured role.** A pool soldier's favoured role (package 10) gives a
  head start on one ribbon. It changes no stats.
- **Pool soldiers start clean.** No ribbons carry over between campaigns.
  The pool page keeps the full service record (package 10).
- **Ribbon history** (seventh session). Every ribbon level remembers where
  and when it was earned: the mission, the date, and the deed that tipped
  it over. The ribbon board reads like the soldier's history. So the
  counting must record the mission, the date and the deed at each level-up.
- **Hidden abilities (citations).** A mix of ribbons unlocks a special
  ability the player can stumble into. Starting four, accepted by the
  owner as a good starting point. Exact effects are to settle with the
  test bench.
  - RANGER (rifle plus scout): sees further, and gets one overwatch shot
    each turn that costs no time units.
  - BREACHER (shotgun plus explosives): the first shot after going
    through a door or a blown wall costs no time units.
  - GUARDIAN (medic plus overwatch): a free reaction shot at anything that
    attacks a soldier they healed this battle.
  - GHOST (knife plus scout): enemies that have not spotted them cannot
    take reaction shots at them, and they leave no footprints (3g).
  - More hidden abilities are wanted. Which ones is to settle.
- **The book of citations.** A hidden ability stays hidden until one of
  the player's soldiers earns it. Then it appears in the book with how it
  was earned, and stays known in every later campaign.
- **To settle:** how ribbons and citations relate to the earned traits in
  3d.
- **Friendly-fire after-effects (planned, ninth session).** The shooter
  may gain a bad trait, and the victim may lose trust in the shooter.
  These read the incident record that package 0, slice 1 keeps. Which bad
  traits and how trust is lost are to settle.
- Self-test: ribbon counting reads the events and rolls no dice, so it
  should not shift the main dice. The citations' free shots touch time
  units and reaction fire, so check them when they are built.

**Stories players find themselves (seventh & eighth sessions, 2026-11-13).**
Proposed package homes below (to confirm with the owner in Q45; nothing built yet):
- **Ribbon history** -> Package `3f` (`Soldier.ribbon_history`: mission, date, tipping deed).
- **Shielding** -> Package `3f` on top of Slice 1's `-25` friendly cover band (`RoundOutcome`).
- **Bonds & partner-loss roll** -> Slice 3 morale proximity/shock hooks + Package `3d`/`3f` records (`trait_dice`).
- **Moment of the battle** -> Package `0` debrief selector (`BattleOutcome` + `last_roll_log`) -> `1a` & `10a`.
- **Memorial wall** -> Package `5a` base screen (desaturated `R2` dress portrait, archived in finished `0` saves & `10a`).
- **Deployments** -> Package `10a` `pool.json` counter + Package `3f`/`R2` veteran dress-uniform mark.
- **Bonds.** Soldiers bond by fighting side by side. A bonded partner
  nearby steadies morale; a partner hurt or killed hits it hard. Losing a
  partner rolls shaken or hardened. Leans on the morale rules and on the
  dice (package 0). All numbers, how a bond is shown, and which dice are to
  settle.
- **Moment of the battle.** The debrief picks one moment from the roll log
  and saves it to the service record. Leans on the package 0 roll log. How
  it is picked is to settle.
- **Memorial wall.** A base screen of every fallen soldier, kept in the
  finished record. Leans on the service record (package 10a) and on ribbon
  history (3f).
- **Deployments.** A pool soldier's past campaigns on their record, with a
  small nod for returning veterans (for example a mark on the dress
  uniform). No effect on stats. Leans on the service record and on package
  10a. The mark's design is to settle.
- **Shielding** (eighth session, later part, 2026-11-13). A soldier in the
  line of fire makes an enemy shot at the friend behind them miss, when the
  shot would have hit without them. The game notices and records it on both
  soldiers. It counts toward the GUARDIAN citation and toward the two
  soldiers' bond, and can be picked as the moment of the battle. Built with
  ribbons, not before. It leans on the stray-shot rule in package 0, slice 1.

**3g. Footprints.** Medium. Opus. Added in the sixth session
(2026-11-13). Pairs with the weather work and with the older idea under
"Ideas, Mechanics" (footprints in snow).
- Units leave footprints that show in bad weather: snow, rain and the
  like. A GHOST (3f) leaves none.
- To settle: who can read tracks (soldiers, aliens or both), how long they
  last, which weather and ground count.
- Not scheduled beyond this until those are settled.

**Self-test: at risk.** Dealing a strength and a fear to a recruit adds
dice rolls, and every later roll would shift. The fix is a separate set of
dice for these, seeded from the soldier's own number, so the main sequence
does not move. To settle: how this fits the three kinds of dice decided in
the fifth session (campaign, battle, visual).

### Package 4. Creature rules

**Build state (2026-12-24).** Built with gaps: Bloat, Kite, Gorger, Maul, Cinder. Not built: the taker (Brooder), the builder (Lathe), civilians on the map. Waves W38 to W46.

Pairs with graphics phase 5 (creatures). The taker's fluid and the
Cinder's fires pair with phase 3. Large overall. Needs 1c for all.

Each creature is its own medium job for Opus. Where `LORE.md` leaves a
gap, Fable writes the rule sheet with the user first. Sonnet adds one new
self-test case per creature. Build them one at a time, in this order:

1. **Bloat.** When it is shot, or when it reaches a target, it bursts
   into a cloud that blocks sight (the Kite's too) and chokes. The player
   can burst it over the enemy. It reuses the smoke already in the game.
   Choking is new. `LORE.md` does not say what it does. Proposed, to
   settle: it stuns a little each turn, and ordinary smoke grenades do not
   choke.
2. **Kite.** It marks a soldier. Its daze shot does no damage but halves
   the soldier's time units and stops reaction fire for one turn. A Lash
   in range may shoot a marked soldier it cannot see, for as long as the
   Kite can see them. Killing the Kite, cover overhead, or smoke above
   ends the mark.
3. **Gorger.** It lies buried and unseen, feels footsteps, then erupts,
   seizes a soldier and drags the remains below.
   - **Signs.** A buried Gorger shows shifting ground and dust. As a
     soldier moves, the game checks whether they spot one within a few
     tiles. How many tiles is set with the test bench,
     then checked by playing.
   - **The handheld radar finds one reliably.** The radar is already an
     item and is sold in the market, but it does nothing in a battle
     today. It gets its first battle use: an action that shows buried
     units nearby.
   - Any dice rolled for spotting must stay off the self-test's path.
   - Its corpse becomes refugee food (2d, then package 5).
4. **Maul.** An animal with no weapon. It blasts magma (heat damage). It
   walks to corpses and dropped kit and eats them, and eats unconscious
   soldiers (needs 1a-2). Each meal makes it fuller. Its corpse gives Slag
   by fullness. It can never be captured for freeing. Its study topic
   stays. This part is larger than the others, because of the spike.
   - **The control spike.** A piece of Registrar hardware is driven into
     its molten core. The spike has its own small health.
   - **Going wild.** Destroy the spike and the Maul moves to the wild side
     (1c). It attacks whoever is nearest, the enemy included.
   - **How to hit the spike** is to settle with the user. The cheap rule:
     the game already knows which face of a unit a shot struck, so shots
     from behind damage the spike. The other way is a called shot (the
     player picks the spike as the target), which needs new controls.
5. **Cinder.** The Maul's young: a glowing cube-shaped rock that rolls.
   It is in the creature table but never appears in a battle today.
   - Cinders break off a full Maul or come out of its remains, in the
     middle of a battle.
   - **They are wild from the start.** Nothing controls them. They set
     fires and eat, and go for the enemy's dead as readily as ours.
   - **Growth.** Each meal makes a Cinder bigger and stronger, through a
     growth number. It stays a Cinder for the whole battle. It only
     becomes a full Maul between battles.
   - **Its table row is rewritten.** Today the row describes a slow,
     heavily armoured thing. It becomes small and fast, as the lore says.
   - What a Cinder that survives a battle does afterwards is to settle.
   - Art rule for `ART_BIBLE.md` when the Cinder is designed: its cube
     shape has no link to the Registrar's cube sign.
   - Needs the Maul first.
6. **Brooder, the taker.** A hovering machine that spits glowing fluid.
   - Adds pools: a tile can hold fluid, and the fluid hurts whoever stands
     in it.
   - Puts civilians on the battlefield, using the civilian side from 1c.
     A civilian melts after one spit and then runs at soldiers. A soldier
     takes several spits, because armour soaks it up.
   - Adds a neutralising spray (a mid-game item with its own research
     topic) and the cube core as loot.
   - Switches on the fear of the Glow (3b).
7. **Lathe, the builder.** It repairs machines, makes cover and, after
   several undisturbed turns beside a pool, builds one new taker. Heavily
   armoured while travelling, exposed while working. The sphere core is
   loot. Needs the Brooder first.

Whether a battle can end while wild units are still alive is to settle
with the user before the Maul part starts.

Self-test: safe as long as the Tender's path is not touched. The surface
research table has a fixed length, so adding the spray topic means making
it one row longer.

### Package 5. Mess Hall, Scrub Room, Refugee Quarters, infection

**Build state (2026-12-24).** Built: the three modules, soldier meals, infection, scrubbing, low-risk sabotage. Not built: refugee meals (W51), the high-risk battle and the base-interior map (W52, W53). Using alien-derived equipment does not raise infection yet; only building it does.

Pairs with graphics phase 7 (base modules and base people). Medium, plus
one large new part (5b). Needs real loot (2d) for Gorger meat, and 1a so
that resting really happens. Refugee Quarters is only useful once package
6 is in.

**5a. The three modules, hunger and sabotage.** Medium. Opus for the
rules, Sonnet for the rows and screens to Fable's layout, Fable for the icons.
- Adds three modules. The module list grows from 17 to 20.
- Each module type gets a capacity: meals for the Mess Hall, scrubbing for
  the Scrub Room, beds for the Refugee Quarters.
- Food is used and scrubbing is done every day. The mess costs money to
  run. Scrubbing costs power and resources. The monthly report shows a
  line for each.
- **Hunger.** The base keeps a stock of meals and a stock of Gorger meat.
  Each day everyone eats: soldiers from the meals, refugees from the
  Gorger meat. How much each eats is one of the figures set with the test
  bench, then checked by playing.
- **Alien food topic.** `LORE.md` says an "alien food" research topic
  opens after the research that lets us free captives. It is what lets
  the mess feed refugees. The surface research table has a fixed length,
  so it becomes one row longer.
  - Unfed soldiers start their next battle with lower morale, and recover
    from wounds more slowly.
  - Unfed refugees weaken (their strength and skill numbers drop), then
    leave. The log says so.
  - Nobody starves to death on screen.
  - Soldiers are not tied to one base today. So "which mess feeds whom"
    needs a simple rule, to settle. The simplest: all meals count as one
    stock.
- **Infection.** The base keeps one infection number. Building and using
  alien-derived equipment raises it. Refugees do not: once freed they are
  clean. The Scrub Room pushes it back down, never to zero.
- **Low risk brings sabotage.** One of three things happens:
  - a module goes dark for some days;
  - some research progress is lost;
  - a craft is grounded for some days.
- **High risk brings a battle inside the base**, with no warning. That is
  part 5b.
- The Barracks text says it includes a mess today. It gets reworded.
- The program cannot be compiled (turned from code into a runnable game)
  until all three modules have a colour and an icon. That is a useful
  safety net, not a problem.
- All hunger and infection figures are named values, set with the test bench, then checked by
  playing.
- Self-test: safe.

**5b. The base-interior map.** Large. Opus for the map and rules, Fable
for the look. New. Needs 5a's infection number.
- A second map builder. It turns the base's grid of modules (6 by 6) into
  rooms and corridors that a battle can be fought in. Today's map builder
  only makes outdoor maps.
- Enemies start inside: they step out of the workshop and the stores.
  In the game those modules are called MACHINE SHOP and SUPPLY BAY.
- The battle starts with no mission site on the globe and no transport.
  Today a battle can only be started from a site, and the landing craft
  is always drawn. Both must become optional.
- The game already has an unused "base defence" site kind. This is what
  finally uses it.
- "The open door" (package 7) is the first battle fought on this map.
  Ordinary base defence, still on the ideas list, can use it later.
- Self-test: safe. The fixed battle is outdoors.

### Package 6. Freed aliens ("refugees") as soldiers

**Build state (2026-12-24).** Not built. Waves W47 to W51.

Pairs with graphics phases 4 and 5. Large. Needs packages 1, 3 and 5.

- Adds a species to each soldier: human, Regent, Tender or Lash. A species
  table gives each its starting numbers, the weapons it may use and the
  armour it may wear.
- Adds a research topic that removes the control hardware from a
  captive. `LORE.md` says freeing needs it. Only Regents, Tenders and
  Lashes can be freed.
- Adds a "free" action on the holding screen, once that topic is done. It
  moves a captive into the squad list if the Refugee Quarters has room.
- A battle must be able to build one of our units from a creature, and
  draw it as that creature even though it is on our side. Today the side
  alone decides the drawing.
- **Regent.** Uses Reach. Cannot use human weapons. The Reach controls
  already work for any of our units. But every soldier must hold a weapon
  today, so "no weapon" needs to become a proper value.
- **Tender.** Small and frail. A scout that senses Reach and enemy
  machines. The sense is a new rule beside line of sight: it marks Reach
  users and machines (the taker and the builder). How far it reaches, and
  whether it works through walls, is to settle.
- **Weapons for the Tender and the Lash.** `LORE.md` rules human weapons
  out for the Regent only. What a freed Tender or Lash may carry is to
  settle.
- **Lash.** The best marksman the player can have. It must ask each
  target's pardon: its first shot at any new target costs extra time. The
  unit keeps a list of targets it has already asked.
- **Harnesses.** None of the three can wear human armour. The workshop
  makes each kind its own harness: three new suits (the armour list grows
  from 6 to 9) and three new workshop blueprints (14 to 17). The checks
  that decide what a soldier may wear need to know the species.
- **Promotions and the growth of a soldier's numbers** after a battle
  assume humans today. Each
  species needs its own rule, or none.
- **Study or free.** Studying a live captive uses the captive up today. So
  a captive can be studied or freed, not both. Whether that stays is to
  settle.
- The Maul can never be freed.
- Self-test: safe. Its soldiers are human.
- Model: Opus, with Fable for the species sheets.

### Package 7. Signposts and the human worker

**Build state (2026-12-24).** Not built. The event screen exists and nothing feeds it. Waits on W40, W42 and W53.

Pairs with graphics phase 8 (environment, civilians). Needs all of package
1: records (1a), ways to lose a soldier (1a-2) and the sides (1c). Needs
civilians from package 4. "The open door" needs 5b.

**7a. The signpost framework.** Medium to large. Opus.
- A table of signposts. There are five. Each has a trigger and a
  **shape**. The triggers and the stories are from `LORE.md`. The shapes
  are this plan's reading of them, to confirm with the user: `LORE.md`
  calls all five "missions", but two of them read more like a story
  screen and a moment inside another battle.

| Signpost | Shape (proposed) | Set off by | Needs |
|---|---|---|---|
| First words | A story screen. No battle | The first live capture | The game's event screen, which exists but is never used today |
| The split vote | A scripted moment inside the next ordinary battle | First studying a Regent | The hook from 1c; a Regent in that battle |
| The same face | Its own mission | The first soldier the Registrar has read | 1a-2 |
| Roll call | Its own mission, with a rescue goal | A late batch of human workers appears | Civilians, the worker (7b), a goal |
| The open door | A battle inside the player's base | Infection risk first runs high | Package 5a and 5b |

- Triggers are checked every day and after every battle.
- **First words.** In the holding block the captive starts speaking the
  Registrar's first gibberish, built from words the player's own staff
  have said. The staff say nothing in the game today. Proposed, to
  settle: the words are lifted from what the game already has, the
  soldiers' names and the log.
- **The split vote.** A Regent hesitates, lets a soldier live, and is
  recycled in front of the squad. The campaign keeps a short list of
  moments waiting for the next battle.
- **The same face** builds its enemies from the highest-ranked soldier in
  the lost-soldiers list.
- **Roll call.** A rescue mission where the "civilians" call the soldiers
  by name, in the voices of people the player lost.
- **The open door** teaches scrubbing.
- **Goals.** "Roll call" cannot be won by "no enemy left alive". Nor can
  the finale. The goal from 1a gets its first other values here: rescue,
  and scripted. Package 8 reuses them.
- A new site kind, Signpost, is added for the two that are their own
  missions.
- Each further signpost is then a small job. Fable writes the scripts.

**7b. The human worker.** Medium. Opus for the rules, Fable for the lines
and sound. Needs 1a-2.
- **First appearance:** after the Registrar has read one of the player's
  soldiers.
- A new unit (`kind = 11`), added at the end of `alien_def`. **Item-slot
  collision safeguard:** raw `50 + kind` (`61` = `LIVE TENDER`) and `61 + kind`
  (`72` = `SPINE`) collide with fixed `SURFACE_ITEMS` slots! All loot/capture
  code must route through `corpse_item_slot` / `captive_item_slot`, returning
  `None` for `kind == 11` (or free slots `74`/`75` if the owner chooses in Q72).
- The campaign keeps a batch number. It rises over time. How many batches
  there are is set with the test bench, then checked by playing.
- **Early batches carry no weapon.** They run at the squad, cling to a
  soldier and call out in broken recorded lines. Clinging is a new "held"
  effect in the status block from 1c. This closes the old question of
  whether the worker fights.
- **Late batches hide among civilians.** They stand on the civilian side
  until they show themselves, then use human weapons. An EMPATH can tell
  them apart.
- **Voices.** The game has made-up sound effects and no speech. So for now
  the "voice" is lines of text plus calls the game generates. They start
  digital and senseless and come closer to speech with each batch. The
  idea of copies using a lost soldier's own lines waits until soldiers
  have lines.
- **Pool soldiers.** A lost soldier may be one the player made in the
  soldier pool, possibly made from a real person's photo. Whether a copy may
  wear that soldier's head is to settle (sixth session: the head is built
  from slider values, not a stored picture). Until the user answers, a copy uses the drawn face
  only.
- Self-test: safe.

### Package 8. The Moon finale

**Build state (2026-12-24).** Built: low gravity for throws and debris only. Not built: everything else. The 8-wins shortcut and the "is dead" win text are still in `finish_battle_with_outcome` and `draw_end` in `src/main.rs`.

Pairs with graphics phase 9 (craft and the final sites). Large. Needs
package 6 (Tenders), package 7 (goals and scripts) and graphics phase 3
(dark-side lighting).

- The final mission moves off Earth's globe to a target on the Moon. The
  research topic that finds it keeps its place in the code.
- **Low gravity:** longer throws, cheaper climbs, higher jumps.
- **Real lunar ground:** a new way to build a map from height data.
  Today's map builder makes its hills from random numbers, in three
  height steps, and cannot read real height data. So this is new work.
- **Dark side:** a light setting where the Registrar's own lights are the
  only light.
- **Winning** cannot mean "no enemy left alive", because the Registrar
  cannot be killed. The mission uses a scripted goal from package 7.
- **No pass mark.** Every living freed Tender the player brings to the
  Moon weakens the Seed's defences. With very few the mission is nearly
  impossible. With many it is fair. There is no fixed number.
  - Today the final mission always has the same fixed enemy force. That is
    replaced by a strength worked out from the Tender count when the
    mission launches.
  - The curve (how much each Tender helps) is designed by Fable and set with
    the test bench, then checked by playing.
  - To settle: does a Tender count if it is alive anywhere, or only if it
    is aboard the transport? The second runs into the squad size limit.
- **The vote.** The Tenders vote and merge into a maker.
- **The last word**, "there are many", goes on the end screen.
- **Two fixes.** Today the final site also appears after 8 wins, with no
  research. That shortcut goes. And the win text says the Seed "is dead",
  which the lore says cannot be true. It gets reworded.
- Self-test: safe if gravity is normal unless a mission says otherwise.
- Model: Fable for the ending, the maps and the curve, Opus for the rules.

### Package 9. Multiplayer: join or be wiped out

Version 3.0. A design note only for now. No code and no graphics pairing.

- A player who loses may join the Registrar's side and keep playing, or be
  wiped out. What a joined player controls is still open.
- It needs the plain records from packages 1, 3 and 6.
- It needs the simulation split from the drawing. Both live in one file
  today. Package 0 (the test bench) does that split first.
- Soldier pool data (names, slider values) is private. What crosses between games must be
  decided before any soldier does.
- Size: large. Model: Opus for the split, Fable for the design.

### Package 10. The soldier pool (the user's idea, 2026-11-13)

**Build state (2026-12-24).** 10a built, except the service record (W33). 10b and 10c not built; 10b waits on the head job `H2`.

A page reached from the game's start screen. The player creates soldiers
there once. Soldiers from the pool are pulled at random into every
campaign started afterwards. So the player and their friends can turn up
in any game without being made again.

Pairs with graphics phase 4 (soldiers and portraits). Three parts.
**Changed in the sixth session (2026-11-13):** soldiers are made in a
character designer driven by hand, and a photo is an optional later step.
This replaces the earlier plan of one picture per soldier with the stages
laid over it. The old 10b (picture import and crop) is gone. The new 10b
and 10c are below.

**10a. Storage, screen, typing and arrival.** Medium. Opus for storage and
arrival, Sonnet for the screen to Fable's layout. Needs nothing, so it can be built first.
- **What a pool soldier is.** A name, a look, and a "start with me" tick.
  The designer's fields (10b) are added to it later. Until 10b is built, a
  pool soldier uses the game's drawn face and the existing look form.
- **Dealt fresh.** The strength and the fear are random in every campaign
  and hidden like anyone else's. Their other numbers (aim, health and so
  on) are rolled as for any recruit. That last part is this plan's
  reading; `LORE.md` only names the strength and the fear.
- **Where it is kept.** One small file listing the pool. It lives in the
  player's own data folder on their machine (on Linux, under
  `~/.local/share/defending-earth/`). Never in the project folder.
- **The screen.** A new SOLDIER POOL button on the start screen opens the
  page: a list of pool soldiers, with add, edit and remove. The look form
  from the existing soldier editor is reused, pointed at a pool entry,
  until 10b replaces it.
- **Typing a name.** The game has no text typing anywhere today. The
  soldier editor only has RANDOMIZE NAME. A small text box is new work.
  Once it exists, the ordinary soldier editor can use it too.
- **Arrival.**
  - Ticked soldiers take places in the starting squad of 8.
  - The others turn up at random among the recruits offered later, when
    the player hires or buys.
  - Proposed, to confirm: each pool soldier appears once per campaign. A
    soldier in a campaign remembers which pool entry it came from.
  - To settle with the user: how often a pool soldier is offered, and
    what happens with more than 8 ticks.
- **Death and the service record** (sixth session). A pool soldier who
  dies in a campaign stays in the pool for future campaigns. Each campaign
  starts them clean: no ribbons carry over. The pool page keeps their full
  service record: every ribbon and citation ever earned, campaigns served,
  times fallen. So the pool file must also hold this record, and the
  campaign must report it back when a campaign ends or a soldier falls.
  The record needs ribbons (3f), so it fills in after 3f is built.
- **Privacy.** Names and slider values stay on the player's machine.
  - The pool is switched off in all four debug runs (`--demo`,
    `--screenshot`, `--self-test`, `--ai-test`). Otherwise a private face
    could land in the screenshots folder, which is published, and the
    self-test's result would change from machine to machine.
  - Nothing from the pool is ever written into the project folder.
- Self-test: safe, because the pool is off there.

**10b. The hand-driven character designer.** Medium. Fable for the head
builder and the slider list, Sonnet for the screen to Fable's layout. Needs 10a, 1a
and 3e. Built before 10c.
- **The face (settled 2026-11-13, tenth session):** built on MPFB2 `v2.0.18`
  CC0 base mesh and shape targets (data only, no GPL code), driven by **24 face
  sliders in 6 groups of 4** (head shape, brow and eyes, nose, mouth and lips,
  jaw and chin, cheeks and ears) **plus age and weight** (confirmed on the `H2`
  head design sheet, Q39).
- **The body:** simple. Build, height within a small range, skin, hair
  style and colour, and a voice.
- **Also set by the player:** name, nickname, a short background (a line
  or two, flavour only), and a favoured role. The favoured role gives a
  head start on one ribbon (3f). It changes no stats. Traits stay random
  and hidden each campaign.
- **Only slider values are saved.** The pool file stores the values, never
  a picture.
- **The head is built from the slider values.** The soldier's 3D head is
  built once, when the soldier loads, so the engine needs nothing per
  frame. The close-up portrait is a picture of that head.
- **The six stages and event marks** from 3e apply to the head and its
  portrait: lighting, grime, darker eyes, and a scar for each wound.
  Wear applies to the head too.
- **A soldier can be made with no photo at all.** The designer works fully
  by hand.
- **Research note** (facts from a web check on 2026-11-13, to re-check
  before use):
  - MPFB2 is an open slider-driven human maker for Blender. Its add-on
    code is GPL-3.0 and its assets are CC0. It is the best open base.
  - Traps: most well-known photo-to-3D-head research code depends on
    non-commercial face data (Basel Face Model, Surrey model, older
    FLAME), and several face model weight files are non-commercial.
- Self-test: safe.

**10c. The photo step.** To measure. Opus. Needs 10b. Built second, after
the hand-driven sliders.
- **Optional.** A photo sets the face sliders for the player, in fine
  detail. The player can then change them by hand.
- **Read once, thrown away.** The photo is read once. Only slider values
  are saved. Nothing private is stored.
- **The mapping is ours to write.** No open photo-to-slider tool was
  found. The plan: find face landmarks in the photo, then set sliders to
  match.
- **Research note** (facts from a web check on 2026-11-13, to re-check
  before use):
  - The MediaPipe face landmarker has Apache-2.0 code. The licence of its
    model file is NOT yet checked.
  - The FLAME 2023 Open head model is CC BY 4.0. Every other FLAME version
    is academic only.
  - Most well-known photo-to-3D-head research code depends on
    non-commercial face data. Check any code or weights before use.
- **Getting a photo in.** How it gets into the game (drag onto the window,
  an import folder) is not settled; the older notes on it are in "Still to
  decide". Whether to read JPG, which phone photos are, is part of the same
  question: the game reads PNG and TGA today.
- Self-test: safe.

### Still to decide with the user

The third lore session closed most of the earlier list. Closed, for the
record:
- All eight starter traits are strengths. Flaws are fears.
- The fears: the dark, fire, tight spaces, the Glow, water and sharks.
  Water and sharks do nothing on land.
- Portraits have six stages, plus event marks.
- The Maul is controlled by a spike in its core.
- A Cinder never becomes a Maul during a battle.
- Buried Gorgers show signs; the radar finds them.
- Dead Gorgers stock the mess. Hunger weakens; it does not kill.
- Low infection means sabotage; high means a battle inside the base.
- What each freed species can do, and that each needs its own harness.
- The human worker appears after a soldier has been read. Early batches
  are unarmed; late ones hide and shoot.
- Five signposts, for now.
- The ending has no pass mark.

Still open. These go to the user in question rounds before the package
that needs them starts.

*Numbers, set with the test bench and checked by playing once the system exists:*
1. What each strength and each fear is worth (package 3).
2. How many missions each of the six portrait stages takes (package 3).
3. Slag from a full and an empty Maul; how fast it eats; the spike's
   health (packages 2 and 4).
4. How far away a careful soldier spots a buried Gorger (package 4).
5. Hunger figures, and how much Gorger meat a refugee needs (package 5).
6. Infection and scrubbing figures (package 5).
7. Numbers for each refugee species; the Lash's extra time for a pardon
   (package 6).
8. How many batches of human workers there are (package 7).
9. How much each Tender weakens the Seed (package 8).

*Questions raised by the third-session answers:*
10. How the player aims at the Maul's spike: by shooting from behind, or
    by a called shot (package 4).
11. Whether a battle can end while wild units are still alive (packages
    1c and 4).
12. What a Cinder that survives a battle does between battles (package
    4).
13. Whether the fear of the Glow reacts to a soldier's own CORED weapon,
    which is filled with Glow (package 3).
14. Which mess feeds which soldiers, since soldiers are not tied to a
    base (package 5).
15. Whether a captive can be both studied and freed (package 6).
16. Whether a Tender counts for the ending if it is alive at base, or
    only if it is aboard the transport (package 8).
17. Whether the game should read JPG pictures, or PNG only (package 10c; the photo is now optional and read once, see the sixth session).
18. Whether a human worker copied from a pool soldier may wear that
    person's face. Since the sixth session the face is slider values, not a
    picture (packages 7 and 10).

19. Whether water and shark fears are left out of the deal in a land
    campaign, or dealt and left asleep (package 3).
20. What a fear does when it bites. The plan proposes a morale hit every
    turn (package 3).
21. What the Bloat's choking does (package 4).
22. Which weapons a freed Tender or Lash may carry, and whether the
    Tender's sense works through walls (package 6).
23. The shape of each signpost: "First words" as a story screen and "The
    split vote" as a moment in an ordinary battle, or full missions. And
    where the captive's first words come from (package 7).
24. Pool soldiers: once per campaign or more, how often one is offered,
    and what happens with more than 8 "start with me" ticks (package 10).

*Still open from before:*
25. What a joined multiplayer player controls, and what happens to pool
    soldiers' heads (slider values) when soldiers cross between games
    (package 9).

*Added 2026-11-13 with the test bench and the scale sheet:*
26. ~~How many metres across a battlefield square is.~~ **Settled 2026-11-13 (tenth session):** `2.0 m` across (`1.8 m` soldier height in `source_assets/scale/scale_sheet.json`; `K1` lands in Wave 2).
27. The test bench's report file format and command-line options (package
    0). Its real size, once the tangle of rules and drawing has been
    measured.

*Added 2026-11-13 with the fourth-session rule fixes (see `LORE.md`):*
28. How the alien side decides which aliens go on overwatch.
29. How far humans see in the dark.
30. Whether weather also cuts sight.

*Added 2026-11-13 with the fifth session (dice, shot odds, battle rules and
saves; see `LORE.md`):*
31. What the cinematic replay view is (package 0 plans for replays but does
    not build them).
32. The animation list itself: what to trim or add (see "Animation list" in
    the design and animation catalogue).
33. How many save slots there are.
34. ~~Which things in the way lower the odds (low wall, smoke, a tree,
    another unit) and by how much (package 0).~~ Settled in the eighth
    session (see `LORE.md`): smoke and crystal minus 10, rock, stone block
    and a friendly unit minus 25. Enemy and neutral units on the line are
    number 47.

*Added 2026-11-13 with the sixth session (the character designer and ribbons;
see `LORE.md`):*
35. ~~Ribbon names and designs: eleven ribbons, five levels each.~~ **Settled 2026-11-13 (tenth session):** `RIFLE`, `SHOTGUN`, `KNIFE`, `EXPLOSIVES`, `MEDIC`, `SCOUT`, `OVERWATCH`, `REACH`, `SURVIVOR`, `CREATURES`, `CHARMED` on a woven cloth bar with 1/2/3 dull-metal studs and a level-5 frame, plus `RIBBON BOARD`, `CITATION`, and `BOOK OF CITATIONS`.
36. More hidden abilities, and the exact effects of RANGER, BREACHER,
    GUARDIAN and GHOST (package 3f, set with the test bench).
37. Footprints: who reads them (soldiers, aliens or both), how long they
    last, and which weather and ground count (package 3g).
38. How ribbons and citations relate to the earned traits in 3d (package 3f).
39. ~~The face slider list (package 10b).~~ **Settled in structure 2026-11-13 (tenth session):** 24 face sliders in 6 groups of 4 plus age and weight on MPFB2 CC0 shapes; final slider names confirmed when the `H2` sheet is shown.
40. The licence of the MediaPipe face landmarker's model file (package
    10c). Not yet checked.

*Added 2026-11-13 with the seventh session (stories players find themselves;
see `LORE.md`):*
41. Bonds: the numbers (how fast a bond forms, how much morale moves, how
    near is "nearby"), and how a bond is shown to the player.
42. Losing a bonded partner: which dice make the shaken-or-hardened roll
    (campaign or battle), the odds, how many missions it lasts, and the
    bonus.
43. Moment of the battle: how the debrief picks the moment.
44. The mark for returning veterans' deployments (for example on the dress
    uniform). Also confirm "Deployments" as the name for a pool soldier's
    past campaigns.
45. Which package each of bonds, moment of the battle, memorial wall and
    deployments belongs to.

*Added 2026-11-13 with the eighth session (shot range, cover and the campaign
seed; see `LORE.md`):*
46. Range for the Grenade, Melee and Heal kinds. For now they have no range
    effect.
47. Enemy or neutral units standing on the line of a shot. For now they have
    no effect.
(The starting numbers for range and cover are tuned with the test bench.)

*Added 2026-11-13 with the later part of the eighth session (shielding and
friendly fire; see `LORE.md`):*
48. ~~How a stray shot's path is worked out, and what it can hit.~~
    Settled in the ninth session (R2, R3, R4, R5; see `LORE.md`). Scenery
    on the path is number 54.
49. ~~The odds of a stray shot hitting something.~~ Settled in the ninth
    session (R4: 50 in 100 standing, 25 in 100 kneeling; R5: a cover hit
    when the roll lands in the cover's points). Scenery odds are number 54.
50. Which bad traits a shooter may gain after friendly fire. Still open
    (R11; planned in package 3f).
51. ~~The size of the squad's morale hit after friendly fire.~~ Settled in
    the ninth session (R10: 25 percent, 50 percent or the full death loss).
52. ~~Whether a friend in the line still lowers the odds by 25 once stray
    shots exist.~~ Settled in the ninth session (R5): it does, and the
    friend is hit when the roll lands in their 25 points.
53. Whether friendly fire is also written on service records. The game now
    keeps an incident record (R11); whether it shows on service records is
    still open.

*Added 2026-11-13 with the ninth session (stray shots, friendly fire and
damage; see `LORE.md`). Numbers 54 to 58 are the assistant's readings, to
confirm with the owner. They are built as written and marked "to confirm"
in the code:*
54. ~~T1: a stray passing scenery that does not fully block strikes a rock or
    stone block 25 in 100 and a crystal 10 in 100.~~ Settled in the ninth
    session (confirmed 2026-11-13).
55. ~~T2: a stray never hits the unit it was aimed at and never the shooter.~~
    Settled in the ninth session (confirmed 2026-11-13).
56. T3: starting hit points for trees (60) and walls (80), if the map data
    has none.
57. ~~T4: friendly-fire morale reaches the same units a death's morale loss
    reaches today, with no sight test.~~ Settled in the ninth session
    (confirmed 2026-11-13, for now; a sight test may come later).
58. ~~T5: grenade, melee and heal kinds produce no stray.~~ Settled in the
    ninth session (confirmed 2026-11-13).

*To settle from the ninth session:*
59. How trust is lost after friendly fire: how the bond is damaged, and when
    it becomes a grudge (package 3f).
60. ~~The luck ribbon's name (package 3f, NAMES.md).~~ **Settled 2026-11-13 (tenth session):** `CHARMED`.
61. What the luck ribbon gives the soldier (package 3f).
*To settle from the tenth session (the design fan-out, 2026-11-13):*
62. The sky flare: its on-screen name, cost and numbers.
63. Whether a lit soldier (flashlight on, or near a flare) is easier for
    the enemy to spot.
64. Rules for creatures larger than one square, and for forms that spill
    past their squares (wild and dead Maul, the Bloat's stain, the Kite's
    threads).
65. The Maul: whether its 3.5 m height includes the spike, and whether a
    dead Maul keeps the whole spike or a stump.
66. Which creatures carry moss, grass or other growth (before the texture
    pass).
67. Map recipes and the destruction pipeline: whether to schedule them as
    proposed, which props do something when destroyed, and whether wrecks
    stay as cover.
68. Flashlights: keep or delete the old glowing ground square drawn under
    `--lights off`.
69. Whether some soldiers spot the buried Gorger's faint sign better than
    others.
70. Exact numbers for flare, flashlight, and non-feared-fire light steadying
    fear of the dark (recommended: full suppression in flare light, half
    morale hit in a flashlight beam or non-feared fire; Package 3b).
71. Lamp shadow arbitration when a hand flare, fire group, and Glow pool share
    a dark firefight (recommended: nearest hand flare keeps 4-way horizontal
    round shadows; fire and Glow stay unshadowed point lamps so cone
    flashlights keep the 4 shadow tiles whenever no flare burns; Phase 3).
72. Fallen or stunned `kind = 11` human worker item-slot policy (recommended:
    grant no warehouse specimen item, updating `lost_soldiers` / debrief
    records instead; alternative: allocate two free `SURFACE_ITEMS` slots; slot `74` is now
    SLAG, so the first free pair is `75` and `76`; Package 7b).
73. Single-square cover tie-break order when one square holds an obstacle, a
    friendly unit, and smoke (recommended: confirm live Slice 1 order
    `obstacle -> friend -> smoke` in `tactical.rs:1076–1083`).

*Added 2026-12-24 with the code audit. None is decided. Each blocks the wave
named:*
74. How the campaign is lost. Today it cannot be (wave W54).
75. How a soldier's Reach skill is trained, and what the REACH WING does.
    Today every recruit has none and nothing raises it (wave W55).
76. Whether soldiers draw armour and weapons from the base's stock, and
    whether the player picks armour by hand. Today both follow the number
    of missions won (wave W47).
77. Which missions have civilians, how many, and how much of the civilian
    design on the ideas list is in for 1.0 (wave W42).
78. How the alien side knows where the squad is. Today an alien with
    nobody in sight walks straight to the nearest soldier.
79. Whether unexplored ground is dimmed, and how (a look; follows W13).
80. Waking and carrying an unconscious soldier: what it costs, whether the
    carrier can fire, how a soldier is woken (wave W32).
81. Things on the ground: whether soldiers can drop, pick up and swap
    weapons and kit in a battle, and what a dying soldier leaves (wave
    W45).
82. The options screen and controller play: what the player can set, and
    whether the game must be fully playable on a controller for 1.0 (waves
    W56, W57).
83. Music: none, generated in code like the sounds, or composed (wave W58).
84. How a new player is taught the game (wave W59).
85. Which licence the public repository carries.
86. BREACHER's "door": the map has gaps in walls and no doors (wave W36,
    with question 36).

*Questions 87 to 89, left over from the rule-sheet rounds, were settled on
2026-12-25: the approved lists are in `LORE.md`, "Eleventh session".*

*Raised by waves W11 to W31 and the model jobs (2026-12-25). None is decided:*
90. Whether the HOSTILES count on the battle screen counts every living
    alien, or only the ones the squad can see (after wave W13).
91. Whether the message log names enemies nobody can see ("X IS DOWN",
    "X REACTION FIRE!").
92. A soldier ordered onto a square that holds an unseen enemy walks up,
    stops short and loses the time units. Is that right?
93. Whether an unseen alien's walk is skipped or sped up on screen. Today
    the game waits it out with nothing to watch.
94. Whether aliens carry grenades. None does, so that part of the alien AI
    can never run.
95. Whether a readied trauma kit shows a hint line. Proposed: "PRESS H AGAIN
    TO TREAT YOURSELF, OR CLICK A SOLDIER BESIDE YOU (ESC TO CANCEL)".
96. Whether the inventory's three trauma kit actions use up a kit. Today
    they do not, while the H key does.
97. SHELL-SHOCKED has no effect as approved: panic is tested below 65, but
    the odds to hold are twice the morale, so from 50 to 64 they are already
    100. It needs a different rule.
98. A soldier who is both BRAVE (panic tested below 35) and SHELL-SHOCKED
    (below 65): which wins? Today neither applies and they are tested at 50.
99. When shell shock wears off the panic count returns to 0, so a soldier
    with five missions earns IRON NERVE in the same check. Is that wanted?
100. Whether PROTECTIVE answers grenades and magma blasts, whether APEX
     HUNTER counts for explosions, and whether STEADY also protects throwing.
101. A careful player can spot a hidden strength early, because the odds on
     screen already include it. Is that acceptable?
102. The bench's careful player withdraws when half the squad is down, and
     every withdrawal counts as a loss. Is that the careful player wanted
     for tuning?
103. The builder's travel form cannot close: six blades 0.35 m wide leave the
     core showing on a ball 1.8 m across. Wider blades, more blades, or
     accept a cage?
104. The soldier is 0.63 m deep with the pack, against a target of about
     0.45 m.
105. Whether the CC0 base mesh data (41 MB) goes into the public repository,
     and whether the two personal names in its file header are kept.

## Ideas (unsorted; we sort these into versions together)

Moved out of this list on 2026-11-13, because they are now decided and
scheduled in the game systems track:
- Infection tax, sabotage and scrubbing: package 5. The attack that starts
  inside the base: package 5b.
- The Mess Hall, feeding and hunger: package 5.
- Freeing captives to serve as soldiers: package 6.
- Signpost missions, now five of them: package 7.
- Melting panickers and the taker's pools: package 4.
- Your own face on a soldier, made once and used in every campaign: the
  soldier pool and its character designer, package 10.

### Lore
Lore now lives in `LORE.md`: the enemy is the Registrar, a cataloguing
machine with nobody home, whose "preserve all life" means reading a thing
completely and destroying the original. Decided so far and still open are
both listed there.

### Mechanics
- **Husks.** A soldier who is mind-controlled or taken by a parasite is not
  just lost: they persist, with their face, kit and record, and can turn up in
  another player's game.
- **"DO IT."** When one of your soldiers is about to fire the killing shot on
  a husk, the husk yells it. Implies: husks keep the soldier's voice, and
  something of the person is still inside.
- Collaborating with the enemy: what a player gains (technology, safety,
  reissued soldiers?) and what it costs them with other players.
- Country identity: each player's uniforms, kit and base style start from
  their country's real present-day look.
- Trade: gear, research, captured material, soldiers on loan.
- Research changes the look of gear as well as its numbers (three design
  steps, see `ART_BIBLE.md`).

- Multiplayer (3.0): the aliens get into the in-game chat. At first the
  messages are in their own script; over the campaign they decipher, a few
  characters at a time, into plain words addressed to the players ("No one
  has to die." "We bring good tidings from across the universe."). Messages
  are triggered by events and game state (a lost soldier, a state taking
  separate terms, a player falling behind), and can be sent to one player
  privately. This is the route by which the aliens try to turn a player.
  To settle: what a turned player gains and can do; how other players can
  tell real chat from alien chat; captured-alien research speeding up the
  deciphering. Note: `LORE.md` now says the Registrar's first messages
  mirror the players' own chat, used wrongly, and improve from there. The
  two versions need bringing together.

- Base defence: ordinary attacks on a base, including raids to recover a
  captive we are holding. Not scheduled yet. The inside-the-base map from
  package 5b is what it would be fought on.

- Ordering researched stims and healing medicines at the Mess Hall. Not
  scheduled yet. (The building, the feeding and hunger are in package 5.)

- Civilians on terror missions (the user's design, 2026-11-13): they run
  TOWARD the soldiers to be saved, and hide beside or behind them, which
  makes stealth hard. They only react to soldiers they can see or gunfire
  they can hear; otherwise they hide where they are. A soldier can spend a time unit to order one to "get
  to the extraction vehicle"; the civilian then runs to the craft and stays
  there. A civilian who reaches the craft, or is alive when the mission
  ends, counts as saved. Aliens can follow them to the craft to kill them.
  The civilian side itself is scheduled (package 1c, then package 4), and
  "Roll call" (package 7) needs a rescue goal. The rest of this design
  (hiding, being ordered to the craft, counting as saved) is not scheduled
  yet.
- Footprints in snow: soldiers, civilians and aliens leave tracks. While it
  is still snowing the tracks fade over time. Aliens can see and follow
  tracks, how well depending on the species' intelligence; the player can
  read alien tracks the same way.
  Partly decided in the sixth session (2026-11-13): units leave footprints
  in bad weather, and a GHOST leaves none. Who can read tracks, how long
  they last and which weather counts are still to settle. See package 3g.

### Presentation
- Your own face on the soldier's body in battle (the user's idea,
  2026-11-13). The close-up portrait part of this idea is now decided and
  scheduled as the soldier pool (package 10). What is left as an idea:
  fitting the photograph onto the 3D head seen on the battlefield (a face
  texture on our head model is the cheap route).
- Life in the base view (the user's idea, 2026-11-13): small figures of
  soldiers and scientists going about what fits the hour (training, eating,
  sleeping, lab work, repairs). Simple figures are enough. Belongs with base
  modules (graphics phase 7) and the mess hall idea above.
- Situation map: night sweeping across the globe, major cities lighting up as it
  passes. (Done in graphics phase 1.)
- Battles filmed as aerial documentary footage (see `ART_BIBLE.md`).
- Weather that follows the real climate of the site's location and season.
- Real places. City raids are the showpiece missions, and each should feel
  like the place it happens in. Three levels, cheapest first:
  1. Regional dress (planned with the 1.0 biomes): each of roughly a dozen
     world regions gets its own building shapes, roof and wall materials,
     road markings, driving side, vehicles, street furniture, vegetation and
     signs in the local script and style. Made by us; no real brands.
  2. Real street plans: build the map from the open street map of the actual
     neighbourhood (OpenStreetMap, free to use with credit), so roads, blocks,
     rivers and parks sit where they really are, filled with level-1 pieces.
  3. Landmark missions: a small number of hand-made famous cities with one
     recognisable landmark each. Costly per city; famous buildings and
     skylines can carry their own rights, so check each one first.
  Not planned: satellite or street-level photos of real places (licences
  forbid it, and they would not match our lighting).
