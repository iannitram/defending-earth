# Defending Earth — 1.0 Specification

**1.0 means:** A complete single-player land campaign of *Defending Earth* from initial contact to the far-side lunar vote finale across 3-OS desktop + SteamOS (`linux`, `windows`, `mac`) with deterministic logged `Dice`, external OS user-data saves and Soldier Pool synced via `save-relay`, and one-download 3-OS archives.

**Approved by owner:** 2026-12-30

## Platform Scope

- **1.0:**
  - `linux` (`SteamOS / Linux x86_64`, self-contained `AppImage` + portable `.zip`)
  - `windows` (`x86_64` portable `.zip`)
  - `mac` (`macOS` `DefendingEarth.app` `.zip` bundle)
- **2.0:** Merged land + sea campaign in one war.
- **After 1.0:** Android / mobile.

## Musts

| # | Must | Done looks like | Check |
|---|---|---|---|
| `M1` | Graphics Phases 1-9 | `2.0 m` tactical squares (`TILE = 2.0`), `1.80 m` soldier scale, `DEM1` v1 binary model/skinning pipeline (`<= 60,000` verts `MB_MAX`, `<= 65,535` drawcall cap, `<= 48` bones, `24 Hz`), measured photo skies, `24`-lamp priority arbitration, `6`-stage worn portraits, `11` cloth-and-metal ribbons x `5` levels, `10` surface creatures (`0..=7, 9, 10`; slot `8` reserved), and 3-state breakables (`Intact -> Damaged -> Destroyed`). | `cargo test --lib` (`model`, `breakable`, `creatures_vis`, `fx_lights`, `ui`) |
| `M2` | Systems Packages 0-10 | Window-free logged `Dice` (`DiceSnapshot` & deterministic `child_streams`), versioned/checksummed `DE1S` v1 `SaveEnvelope` with atomic write-then-rename `IRON MAN MODE` single-slot + `.bak` recovery and roll-preserving `FIXED DICE`, external OS user-data `saves/` + `pool.json` + `citations.json` strictly outside repo/`cwd` (`$XDG_DATA_HOME/defending-earth` or `~/.local/share/defending-earth`, `%APPDATA%\DefendingEarth`, `~/Library/Application Support/DefendingEarth`), and headless `--bench-campaigns 1000` calibration. | `cargo test --test soak_1_0` + `--bench-campaigns 1000 --seed 2027` |
| `M3` | Settled `1.0` Tactical Mechanics (`Q70-Q73`) | `Q70`: Burning flare (`<= 7` sq + LOS, sky flare, or daylight) suppresses fear-of-dark morale loss to `0%` (`Full`); teammate flashlight beam/`<= 2 m` spill or non-feared fire (`<= 6` sq + LOS when unit does not fear fire) halves it to `50%` (`4` of `8`). `Q71`: Nearest burning hand flare claims 4-way round horizontal shadows (`(dist_sq, tile_x, tile_y, entity_id)`); fire (`<= 6`) and Glow (`<= 8`) stay unshadowed point lamps. `Q72`: Fallen or stunned `kind = 11` human workers return `None` in `corpse_item_name` and `captive_item_name`, updating `lost_soldiers` and debrief tallies instead. `Q73`: Single-square cover tie-break is strictly `obstacle -> friend -> smoke`. | `cargo test --lib odds_tests` + `fx_lights::tests` |
| `M4` | `save-relay` Cross-Machine Sync | Integrates `iannitram/save-relay` (`v1.0.0-rc.5`, features `http,keyring,hub`) via `SaveRelaySession` syncing external OS user-data `saves/`, `pool.json`, and `citations.json` with pull-on-boot, active-device open-elsewhere lock, pre-choice `conflict_backups/` snapshot + two-card conflict modal, push-on-save checkpoint, and push-on-clean-exit; hard runtime guard disables all relay/keyring/HTTP/hub calls during `--demo`, `--self-test`, `--bench`, `--bench-campaigns`, `--ai-test`, and `--screenshot`. | `cargo test --lib relay::tests` + `soak_1_0` |
| `M5` | Packaging & Shared Design System Pass | One-download 3-OS archives registered for `Hangar-Universal/depot.json` via `docs/hangar-depot-entry.json`, clean-folder `scripts/releasecheck.py` proving `--bench`, `--bench-campaigns`, and `--self-test` write zero files into launch directory or repo root, and Shared design system UI pass (`design_tokens.rs`) with WCAG contrast, `12h` clock formatting, relay modals, and controller/keyboard focus rings across `1280x800` (16:10) and `1920x1080` / `4K` (16:9). | `python3 -P scripts/releasecheck.py` + `.github/workflows/release.yml` |

## Won'ts (`1.0`)

- No merged land + sea campaign in one war (`2.0`).
- No multiplayer server mode (`3.0`) or mixed reality (`4.0`).
- No Android or mobile build (`After 1.0`).
- No writes of `saves/`, `pool.json`, or `citations.json` inside the repository or launch `cwd`.
- No stored player photos in `pool.json`.

## Prior Art

See `PEERS.md`.
