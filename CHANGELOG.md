# Changelog

All notable changes to *Defending Earth* are documented here in reverse chronological order.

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
