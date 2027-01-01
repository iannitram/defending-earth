# Changelog

All notable changes to *Defending Earth* are documented here in reverse chronological order.

## 2027-01-01 — Waves 23–32: Stacked Trains 1 & 2 (`1.0` Systems, Runtime `DEM1`, Refugees, 26-Slider Heads, Signposts, Moon Finale & `--agent-play`)

- **Train 1 — Waves 23–27 (`PR #11`):**
  - **Wave 23 (`src/machines_and_footprints.rs`):** Implemented `Brooder` (`kind = 5`, 4 forms, `-12` exposed core armor penalty, Glow spit `20 TU` / corpse melt `16 TU`, `Fear::Glow` `-18` morale within `10` sq LOS) and `Lathe` (`kind = 6`, 4 forms, `-14` exposed core sphere penalty, machine/Maul-spike repair `18 TU`, `60 HP` cover printing `22 TU`, 3-turn fresh `Brooder` fabrication from `alien_def`), plus Step B `2.0 m` multi-square footprints (`2x2` Maul & working Lathe, `1x2` Lash, `1x5` surfaced Gorger, `1x1` Brooder) with full-footprint `can_step_between_for` / `path_to` validation and single-hit cover/blast/fire deduplication.
  - **Wave 24 (`src/dem_cache.rs`, `src/tactical/scene.rs`):** Added lazy `DEM1` v1 runtime model cache (`5 -> "taker"`, `6 -> "builder"`, procedural fallback when `.dem` files are absent), `24 Hz` CPU bone-palette skinning, `LOD0`/`LOD1` (`> 38.0 m` camera distance) world-space batching (`<= 60,000` `MB_MAX`), `--clock` situation-globe header date sync, and removal of legacy 2D tactical CRT `vignette`/`scanlines` overlay.
  - **Wave 25 (`src/base_interior.rs`, `src/map_recipes.rs`):** Added `6x6` facility grid to `26x26` indoor `BaseDefense` converter (`(lat, lon)` base matching, `4x4` rooms, `8x8` Hangar, `2`-tile doorways, BFS spine connectivity, `Machine Shop`/`Supply Bay` attacker spawns) and 4 surface raid place recipes (`RoadsideFuelStation`, `Farmstead`, `ResearchOutpost`, `TownCrossroads`) with `OnBreak::Burn` and iterative `OnBreak::Explode` chain detonations.
  - **Wave 26 (`src/refugees.rs`):** Added `Species::{Human, Tender, Lash, Regent}`, fixed-order appends (`RESEARCH_SURFACE[21]` `CONTROL_REMOVAL`, `ARMORS[6..=8]`, `WORKSHOP_BLUEPRINTS[14..=16]`), Holding Block `FREE <SPECIES> INTO SQUAD` gated on `RefugeeQuarters` berths, Regent Reach-only `NO_WEAPON_SLOT` (`psi_strength = 60, psi_skill = 38`), Tender `10`-sq through-wall Reach/machine sense, and Lash `+12 TU` first-shot target pardon.
  - **Wave 27 (`src/head_sliders.rs`, `src/pool.rs`, `src/saves.rs`):** Added 26-slider MPFB2 character head designer matching `source_assets/blender/soldier/head/sliders.json` 1-to-1, `#39413a` service dress & proud ribbon board portrait cards across Pool/Base/Memorial/Editor, `favoured_ribbon_head_start` (`2` pts), and `SaveEnvelope` `payload.roster_meta` persistence (`species` + `face_sliders`, zero stored photos).
- **Train 2 — Waves 28–32 (`PR #12`):**
  - **Wave 28 (`src/signposts.rs`):** Added 5 campaign signposts (`FIRST WORDS`, `THE SPLIT VOTE`, `THE SAME FACE`, `ROLL CALL`, `THE OPEN DOOR`), `SiteKind::Signpost` playable mission spawning, `MissionGoal::{EliminateAll, Rescue, Scripted}` (including `Some(false)` -> `Phase::Defeat`), Batch `1..=3` `kind = 11` Human Workers (`WORKER_BREAK_FREE_TU = 14`, `Strength::Empath` `10`-sq LOS disguise reveal), and Soldier Pool face privacy (`is_pool_private`).
  - **Wave 29 (`src/worker_voice_and_ui.rs`, `src/audio.rs`, `src/tactical/hud.rs`):** Added procedural `22,050 Hz` 16-bit PCM WAV worker call synthesis, word-wrapped `SignpostStoryModal` on `Screen::Event`, `[V] ORDER TO CRAFT (8 TU)`, non-overlapping `1280x800` & `1920x1080` field target/hint cards, and `Y`/`P`/`w`/`y` trailing punctuation kerning normalization.
  - **Wave 30 (`src/moon.rs`):** Removed unresearched 8-win lunar shortcut (`SEED_LOCATION` required), added `26x26` far-side crater/4-pylon heightmap, `LUNAR_CLIMB_TU_COST = 2`, no-pass-mark `lunar_seed_force_for_tenders` curve, once-per-turn 2-turn core Tender override vote in `resolve_turn_start`, and `"There are many."` on `Screen::End`.
  - **Wave 31 (`src/stories_and_agent.rs`, `src/bench.rs`):** Activated `Ranger`, `Breacher`, `Guardian`, and `Ghost` combat perks, `-25` friendly-cover `ShieldingRecord`, persistent `BondTable` (`+6` proximity morale & isolated child-RNG partner-loss traits), debrief `Moment of the Battle`, decaying rain/snow `FootprintTracker`, window-free `--agent-play` stdin/stdout CLI, and 3 headless calibration auditors.
  - **Wave 32 (Docs & Hygiene Gate):** Synchronized `ROADMAP.md`, `docs/ROADMAP.md`, `docs/CODE_MAP.md` (exact `wc -l` counts), `docs/STATUS.md`, `docs/NAMES.md`, `MECHANICS.md`, `mechanics.json`, and `CHANGELOG.md`; verified `237/237` tests, zero `clippy -D warnings`, and spotless `scripts/releasecheck.py`.

## 2026-12-31 — Waves 18–22: Blender Asset Pipeline, MPFB2 Soldier Suite & `DEM1` v1 Rigging

- **CC0 MPFB2 `v2.0.18` provenance (`P1_mpfb_fetch`):** Added `source_assets/mpfb2_cc0/SOURCE.md` and `CREDITS.md` (`## Human base mesh`) documenting CC0 1.0 Universal MakeHuman/MPFB2 `v2.0.18` base mesh, metadata, and `.target.gz` morph data (`0` GPL `.py` files imported).
- **Surface creature completion (`C09_taker`, `C10_builder`, `S1_size_checks`):** Built octahedral obsidian/brass Brooder (`source_assets/blender/creatures/taker/`, 4 forms + wreck) and 6-limb obsidian/brass Lathe (`source_assets/blender/creatures/builder/`, 4 forms + repair beam + wreck); `source_assets/scale/check_sizes.py` passes `11/11` `scale_sheet.json` entries across all `16` `size*.json` files (`source_assets/scale/size_report.md`).
- **Hearth soldier 3D character, portrait & service dress suite (`H1_soldier_kit`, `H2_head`, `H3_portraits`, `R2_dress_uniform`):**
  - `source_assets/blender/soldier/head/` (`sliders.json`, `head_lib.py`, `build.py`, `render.py`): 24 face sliders across 6 groups plus `age` and `weight` with deterministic seed generation and smoothed buzz-cut `head_cap`.
  - `source_assets/blender/soldier/portraits/` (`stages.json`, `build.py`, `render.py`): 6 cumulative wear stages (`New` through `The stare`) on the same 3D face geometry plus 3 cm brow scar.
  - `source_assets/blender/soldier/dress/` (`build.py`, `render.py`): tailored military service dress jacket, shirt/tie, buttons, and proud `1.8 mm` standoff ribbon board mounts across file, service-record, memorial, close-board, and plain views.
  - `source_assets/blender/soldier/body_kit/` (`build.py`, `render.py`, `size.json`): `1.800 m` articulated tactical soldier with plate carrier, triple mag pouches, rifle, radio pack + whip antenna, seated combat helmet, and beveled boots (`15,131` tris).
- **Automated `DEM1` v1 rigging, `24 Hz` animation & Rust smoke validation (`rig_lib.py`, `rig_all.py`, `rig_manifest.json`, `tests/dem_assets_smoke.rs`, `scripts/rebuild_blender_assets.sh`):** Rigged and baked `24 Hz` procedural clips (`idle, move, attack, hit, death` for all `10` surface creatures; `idle, run, kneel, aim, hit, death` for `soldier`) with `LOD0` + `LOD1`, `<= 48` topological bones, normalized 4-lane `u8` skin weights summing to `255`, and `Z-up -> Y-up` `3x4` pose matrices, validated end-to-end by `src/model.rs` (`DemModel::from_bytes`, `validate_skinning_weights`, `validate_two_metre_footprint`, `evaluate_clip_palette`, `emit_to_geo`).

## 2026-12-30 — Waves 8–17: 1.0 Release Candidate (`1.0.0-rc.1`)

- **Root pipeline docs & spec lock (Wave 8):** Created root `PIPELINE.md`, `SPEC.md` (approved `2026-12-30`), root `ROADMAP.md`, and `CHANGELOG.md`; populated `PEERS.md`; preserved `docs/ROADMAP.md` (Working Draft 5) byte-for-byte as the detailed design/systems roadmap.
- **Settled `1.0` tactical rulings codified & enforced (`MECHANICS.md` & `src/tactical*`, `Q70–Q73`):**
  - `Q70`: Burning flare light (`<= 7` squares + LOS, sky flare, or daylight) fully suppresses (`0%`) surface fear-of-dark morale loss; teammate flashlight beam/`<= 2 m` spill or non-feared firelight (`<= 6` squares + LOS) halves (`50%`, `4` of `8`) it (`Fear::Fire` units receive no firelight steadying).
  - `Q71`: Nearest burning hand flare claims the `4`-way round horizontal shadow budget (tie-break `(distance_squared, tile_x, tile_y, entity_id)`); fire groups (`<= 6`) and Glow pools (`<= 8`) remain unshadowed point lamps.
  - `Q72`: Fallen or stunned `kind = 11` human workers grant `None` in `corpse_item_name` and `captive_item_name`, protecting fixed-order `SURFACE_ITEMS` slots `61 LIVE TENDER` and `72 SPINE`, and routing to `lost_soldiers` (`worker_stunned_recovery`) and post-mission debrief worker tallies.
  - `Q73`: Single-square cover tie-break order is strictly `obstacle -> friend -> smoke`.
- **Core `1.0` RC modules completed (Waves 9–15):**
  - `src/lib.rs` library crate root exposing all tactical, persistence, relay, design-token, and calibration modules alongside `src/main.rs`.
  - `src/breakable.rs` 3-state breakable props (`Intact -> Damaged -> Destroyed`) and `src/model.rs` `DEM1` v1 skinning, `2.0 m` footprint, and breakable-trio validators.
  - `src/creatures_vis.rs` visual specifications and pose/clip bindings for the `10` active surface creatures (`0..=7, 9, 10`) alongside `kind = 11` human workers.
  - `src/dice.rs` `DiceSnapshot` + deterministic `child_streams` cursor persistence and `src/saves.rs` checksummed `DE1S` v1 `SaveEnvelope` with atomic `IRON MAN MODE` + `.bak` recovery, roll-preserving `FIXED DICE`, external OS user-data directories (`$XDG_DATA_HOME/defending-earth` / `~/.local/share/defending-earth`, `%APPDATA%\DefendingEarth`, `~/Library/Application Support/DefendingEarth`), Soldier Pool (`pool.json`), and `BookOfCitations` (`citations.json`).
  - `src/campaign_bench.rs` window-free `--bench-campaigns 1000` full-campaign calibration harness passing all 5 win-rate, attrition, panic, duration, and mission-count balance gates.
  - `src/relay.rs` + `assets/save-relay.json` integrating `iannitram/save-relay` `v1.0.0-rc.5` (features `http,keyring,hub`) via `SaveRelaySession` with pull-on-boot, active-device open-elsewhere lock, pre-choice `conflict_backups/` snapshot + two-card conflict modal, push-on-save checkpoint, push-on-exit, and hard runtime guard disabling all relay/keyring/HTTP/hub calls during `--demo`, `--self-test`, `--bench`, `--bench-campaigns`, `--ai-test`, and `--screenshot`.
  - `src/design_tokens.rs` Shared design system dark-theme tokens, WCAG contrast ratios, `12h` clock formatting, relay modals, and `1280x800` (16:10) + `1920x1080`/`4K` (16:9) keyboard/controller focus navigation.
- **3-OS packaging, soak tests & verification (Waves 16–17):** Added `scripts/package_linux.sh`, `scripts/package_windows.ps1`, `scripts/package_macos.sh`, `.github/workflows/release.yml`, `docs/hangar-depot-entry.json`, `scripts/releasecheck.py`, and `tests/soak_1_0.rs`; scrubbed R01 user-path tokens across docs and tests; synchronized `docs/CODE_MAP.md` and `docs/STATUS.md`.
- **Deferred scope:** Merged land + sea campaign (`2.0`) and Android/mobile (`After 1.0`).

## 2026-12-18 — Waves 1–7 Baseline (117 Unit Tests)

- Completed Waves 1–7 baseline across commits `7397a5cd`, `5085d660`, `4c3df421`, `342bb4ea`, `001eaba0`, `ca2ab886`, `d7c370f0`, and `de28d236`.
- Implemented `2.0 m` tactical grid foundation, G3 fire rendering/propagation, G4 Glow lighting pools, and G5 measured photo skies.
- Landed Package 0 Slices 1–5 window-free battle resolvers and headless `--bench` calibration harness.
- Implemented Systems Packages `1`, `2`, `3`, `4a–4b`, `5a`, and `10a`.
- Added `DEM1` v1 binary model and skinning loader.
- Reached `117` passing unit tests at baseline SHA `de28d23649db6ae31ab0fee8f30636b8599ed789`.

## 2026-11-13 — 0.9 Identity, Graphics Phases 1–2 & Tenth-Session Design Fan-Out

- Established *Defending Earth* (`Order 45`) original identity in Rust + `macroquad`.
- Completed Graphics Phases 1–2 groundwork and tenth-session design fan-out (`docs/ROADMAP.md` Working Draft 5).
