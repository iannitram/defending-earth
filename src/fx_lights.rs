//! Phase 3 battle lighting effects: Job G3 (fire), Job G4 (the Glow), and
//! deterministic 24-lamp priority arbitration.
//!
//! Drawing only. Nothing in this module touches dice, rules, sight, movement,
//! or tile state. When `--fx` has neither `fire` nor `glow` (`dbg_fx & 12 == 0`),
//! no geometry or extra lamps are emitted.

use macroquad::prelude::*;
use crate::Game;
use crate::gfx;
use crate::tactical::{self, Battle, TH, TILE, TW};

// ============================================================================
// NAMED TUNING CONSTANTS (G3_fire, G4_glow, and 24-lamp arbitration)
// One plain-English comment per constant so the lead can tune from stills.
// ============================================================================

/// Bit in `Game.dbg_fx` switched on by `--fx fire`.
pub const FX_FIRE: u8 = 4;
/// Bit in `Game.dbg_fx` switched on by `--fx glow`.
pub const FX_GLOW: u8 = 8;
/// Full-white radiance of the self-lit overlay pass (matches `tactical.rs`).
pub const FX_LEVEL: f32 = 40.0;
/// Clear noon sunlit-white reference level used to hold glowing surfaces at night.
pub const DAY_REF_LEVEL: f32 = 11.0;

/// Most merged fire-group point lamps allowed on screen at once.
pub const FIRE_MAX_LAMPS: usize = 6;
/// Most Glow point lamps allowed on screen at once (every pool surface still draws).
pub const GLOW_MAX_LAMPS: usize = 8;
/// Distance credit (metres) keeping last frame's active flashlights steady while panning.
pub const FLASH_HYSTERESIS_M: f32 = 1.5;

// --- Job G3: fire ---

/// East-west square offset from map middle for the `--fx fire` 3x3 patch (3-4-5 = 5 squares).
pub const FIRE_DEBUG_DX: i32 = -3;
/// North-south square offset from map middle for the `--fx fire` 3x3 patch (3-4-5 = 5 squares).
pub const FIRE_DEBUG_DY: i32 = 4;
/// Side length (in squares) of the `--fx fire` burning ground patch.
pub const FIRE_DEBUG_PATCH: i32 = 3;
/// Height above ground (metres) of each merged fire-group point lamp.
pub const FIRE_LIGHT_UP: f32 = 1.2;
/// Warm pushed orange firelight colour thrown onto nearby ground, trees, and figures.
pub const FIRE_COLOUR: Vec3 = Vec3::new(1.0, 0.55, 0.22);
/// Distance (metres) at which a fire-group point lamp fades smoothly to nothing.
pub const FIRE_REACH: f32 = 16.0;
/// Flat white ground brightness 3 m from a 1-square fire (6 on brief scale divided by 35).
pub const FIRE_GROUND: f32 = 6.0 / 35.0;
/// Horizontal distance (metres) from a fire lamp at which `FIRE_GROUND` is calibrated.
pub const FIRE_GROUND_AT: f32 = 3.0;
/// Extra lamp strength share added for each extra burning square in a merged group.
pub const FIRE_CLUSTER_STEP: f32 = 0.25;
/// Burning-square count where merged fire-group lamp strength saturates (`1.75x` max).
pub const FIRE_CLUSTER_CAP: usize = 4;
/// Plus-or-minus irregular flicker share (`±20%`) around a fire lamp's base strength.
pub const FIRE_FLICKER: f32 = 0.20;
/// Lower irregular fire flicker rate (changes per second, inside 3 to 7 Hz).
pub const FIRE_FLICKER_HZ_LO: f32 = 3.4;
/// Upper irregular fire flicker rate (changes per second, inside 3 to 7 Hz).
pub const FIRE_FLICKER_HZ_HI: f32 = 6.7;
/// Maximum horizontal distance (metres) a fire lamp wanders around its group centre.
pub const FIRE_WANDER: f32 = 0.30;
/// East-west fire lamp position wander rate (changes per second).
pub const FIRE_WANDER_HZ_X: f32 = 3.9;
/// North-south fire lamp position wander rate (changes per second).
pub const FIRE_WANDER_HZ_Z: f32 = 5.2;
/// Peak height (metres) of ground-fire flames on an open burning square.
pub const FIRE_FLAME_H: f32 = 1.5;
/// Flame height multiplier applied to a burning tree or bush's own drawn height.
pub const FIRE_TREE_FLAME_MULT: f32 = 1.5;
/// Number of camera-facing noise-cut flame sheets drawn on each burning ground square.
pub const FIRE_SHEETS_GROUND: u32 = 4;
/// Number of camera-facing noise-cut flame sheets drawn through a burning tree or bush.
pub const FIRE_SHEETS_TREE: u32 = 6;
/// Upward scrolling speed (noise units per second) carving ragged rising flame tongues.
pub const FIRE_SCROLL_HZ: f32 = 3.6;
/// Downwind horizontal lean (metres) at the tip of a ground flame sheet.
pub const FIRE_FLAME_LEAN: f32 = 0.38;
/// White-hot core and base flame radiance on the scene scale (clips white with narrow bloom).
pub const FIRE_RAD_CORE: f32 = 30.0;
/// Bright yellow mid-flame radiance on the scene scale above the white-hot core.
pub const FIRE_RAD_YELLOW: f32 = 14.0;
/// Saturated orange outer-edge flame radiance on the scene scale.
pub const FIRE_RAD_ORANGE: f32 = 6.0;
/// Deep dark-red radiance on the scene scale at the last thin top wisps.
pub const FIRE_RAD_RED: f32 = 1.8;
/// Night camera-gain hold on flame sheets so cores clip white while outer edges stay orange.
pub const FIRE_NIGHT_HOLD: f32 = 0.0085;
/// Matte dark-charcoal scorched ground colour drawn in `sm.lit` under burning squares.
pub const FIRE_SCORCH_COLOUR: Vec3 = Vec3::new(0.055, 0.050, 0.045);
/// Height (metres, above the 15 m floor) reached by the rising dark smoke plume.
pub const FIRE_SMOKE_TOP: f32 = 17.5;
/// Upward travel speed (metres per second) of layered billow sheets in the smoke plume.
pub const FIRE_SMOKE_RISE: f32 = 1.65;
/// Half-width (metres) of a fire smoke plume near the ground.
pub const FIRE_SMOKE_R0: f32 = 0.55;
/// Half-width (metres) of a widened fire smoke plume near its top.
pub const FIRE_SMOKE_R1: f32 = 2.85;
/// Downwind horizontal drift (metres) at the top of the smoke plume in ordinary weather.
pub const FIRE_SMOKE_DRIFT: f32 = 6.5;
/// Extra downwind drift multiplier on the smoke plume in heavy storms or duststorms.
pub const FIRE_SMOKE_STORM_MULT: f32 = 1.65;
/// Peak centre opacity of each dark smoke sheet (standard alpha blend darkens background).
pub const FIRE_SMOKE_ALPHA: f32 = 0.30;
/// Dark grey-brown soot reflectance lit by sky and sun ambient higher up the plume.
pub const FIRE_SMOKE_ALBEDO: Vec3 = Vec3::new(0.11, 0.095, 0.085);
/// Height (metres) below which the fire lights the underside of the smoke warm orange.
pub const FIRE_SMOKE_LIT_H: f32 = 4.2;
/// Warm orange radiance thrown upward onto the lowest smoke sheets by the flames below.
pub const FIRE_SMOKE_UNDERLIGHT: f32 = 1.6;
/// Number of overlapping irregular smoke sheets drawn for a multi-square fire group.
pub const FIRE_SMOKE_LAYERS_PATCH: u32 = 40;
/// Number of overlapping irregular smoke sheets drawn for a single burning tree or square.
pub const FIRE_SMOKE_LAYERS_SINGLE: u32 = 14;
/// Number of rising cooling ember points inside a multi-square fire smoke column.
pub const FIRE_EMBERS_PATCH: u32 = 22;
/// Number of rising cooling ember points inside a single-square or tree smoke column.
pub const FIRE_EMBERS_SINGLE: u32 = 10;
/// Maximum height (metres) embers climb in the smoke column before going out.
pub const FIRE_EMBER_TOP: f32 = 8.5;
/// Lifetime (seconds) of a single rising ember from launch to burnout.
pub const FIRE_EMBER_LIFE: f32 = 2.8;
/// Drawn size (metres across) of one glowing ember point.
pub const FIRE_EMBER_SIZE: f32 = 0.048;

// --- Job G4: the Glow ---

/// Sick yellow-green colour of the taker's fluid and its light (never amber, never orange).
pub const GLOW_COLOUR: Vec3 = Vec3::new(0.78, 0.90, 0.12);
/// Diameters (metres) of the three `--fx glow` pools placed near map middle.
pub const GLOW_DEBUG_WIDTHS: [f32; 3] = [0.8, 1.6, 2.4];
/// Desired tile offsets from map middle `(13, 13)` for the `0.8 m`, `1.6 m`, and `2.4 m` pools.
pub const GLOW_DEBUG_OFFSETS: [(i32, i32); 3] = [(2, 0), (-2, -2), (0, -1)];
/// Pool surface radiance on the scene scale (below fire 6, so it never blows out white).
pub const GLOW_SURFACE_RAD: f32 = 3.5;
/// Peak radiance on the scene scale of the slowly drifting brighter veins inside a pool.
pub const GLOW_VEIN_RAD: f32 = 4.2;
/// Night camera-gain hold keeping Glow pools eerie yellow-green without white clipping.
pub const GLOW_NIGHT_HOLD: f32 = 0.0075;
/// Breathing swell share (`±8%`) modulating pool radiance and lamp strength together.
pub const GLOW_SWELL: f32 = 0.08;
/// Seconds per full breathing swell cycle of a Glow pool.
pub const GLOW_SWELL_SECS: f32 = 4.0;
/// Angular drift speed (radians per second) of the brighter veins inside a Glow pool.
pub const GLOW_VEIN_SPEED: f32 = 0.22;
/// Width (metres, `10 cm`) of the dark wet soil rim surrounding each Glow pool.
pub const GLOW_RIM_WIDTH: f32 = 0.10;
/// Linear ground-albedo multiplier (`0.3x`) darkening the wet soil rim around a pool.
pub const GLOW_RIM_ALBEDO_SCALE: f32 = 0.30;
/// Width (metres) outside a pool where rain-soaked ground picks up a yellow-green sheen.
pub const GLOW_RAIN_SHEEN_WIDTH: f32 = 0.26;
/// Peak opacity of the soft yellow-green wet highlight around a pool while it rains.
pub const GLOW_RAIN_SHEEN_ALPHA: f32 = 0.24;
/// Scene-scale brightness of the rain-wet yellow-green ground sheen around a pool.
pub const GLOW_RAIN_SHEEN_RAD: f32 = 1.5;
/// Height above ground (metres) of each Glow pool point lamp so it lights figures from below.
pub const GLOW_LIGHT_UP: f32 = 0.35;
/// Pool lamp reach multiplier relative to the pool's width (`3x` width).
pub const GLOW_REACH_MULT: f32 = 3.0;
/// Maximum reach (metres) of any Glow pool point lamp.
pub const GLOW_REACH_MAX: f32 = 6.0;
/// Flat white ground brightness 1 m outside a pool's edge (1.2 on brief scale divided by 35).
pub const GLOW_GROUND: f32 = 1.2 / 35.0;
/// Horizontal distance (metres) outside a pool's rim at which `GLOW_GROUND` is calibrated.
pub const GLOW_GROUND_OUTSIDE: f32 = 1.0;
/// Length (metres) of the broken Glow spit streak leading to the largest (`2.4 m`) pool.
pub const GLOW_STREAK_LEN: f32 = 5.0;
/// Number of diminishing ragged splash patches along the 5 m Glow spit streak.
pub const GLOW_STREAK_SPLASHES: u32 = 11;
/// Width (metres) of the largest spit splash nearest the `2.4 m` pool.
pub const GLOW_STREAK_W0: f32 = 0.44;
/// Width (metres) of the smallest spit droplet at the far tail of the 5 m streak.
pub const GLOW_STREAK_W1: f32 = 0.09;
/// Reach (metres) of the weaker point lamp sitting over the Glow spit streak.
pub const GLOW_STREAK_REACH: f32 = 2.8;
/// Ground-brightness share of the spit streak's weaker lamp relative to `GLOW_GROUND`.
pub const GLOW_STREAK_LIGHT_SHARE: f32 = 0.45;

// ============================================================================
// Data types & drawing-only state
// ============================================================================

const FX_BUF_MAX: usize = 60_000;

/// One burning map square (ground fire or burning tree/bush).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FireSquare {
    pub x: i32,
    pub y: i32,
    pub base_y: f32,
    /// `None` for open burning ground (`1.5 m` flames); `Some(tree_h)` for a tree or bush.
    pub tree_h: Option<f32>,
    pub seed: u32,
}

/// Connected cluster of neighbouring burning squares sharing one merged point lamp.
#[derive(Clone, Debug)]
pub struct FireGroup {
    pub squares: Vec<FireSquare>,
    pub centre: Vec3,
    pub seed: u32,
}

/// One ragged pool of Glow fluid on the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlowPool {
    pub pos: Vec3,
    pub width: f32,
    pub tile_x: i32,
    pub tile_y: i32,
    pub seed: u32,
}

/// One diminishing splash along a broken 5 m Glow spit streak.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlowSplash {
    pub pos: Vec3,
    pub width: f32,
    pub tile_x: i32,
    pub tile_y: i32,
    pub seed: u32,
}

/// Broken 5 m Glow spit streak leading into the largest pool.
#[derive(Clone, Debug)]
pub struct GlowStreak {
    pub splashes: Vec<GlowSplash>,
    pub lamp_pos: Vec3,
    pub seed: u32,
}

/// One soldier's weapon flashlight candidate before 24-lamp arbitration.
#[derive(Clone, Copy, Debug)]
pub struct FlashlightCandidate {
    pub lamp: gfx::Lamp,
    pub unit_idx: usize,
    pub selected: bool,
    pub was_active: bool,
}

/// Result of deterministic 24-lamp priority arbitration.
#[derive(Clone, Debug)]
pub struct ArbitratedLamps {
    pub lamps: Vec<gfx::Lamp>,
    pub round: Option<usize>,
    pub active_flash_mask: u64,
}

/// All geometry and moving lamps produced by `G3_fire` and `G4_glow` for one frame.
pub struct FxSceneOutput {
    /// Solid matte ground decals (`sm.lit`): scorched charcoal and 10 cm dark wet rims.
    pub lit: Vec<Mesh>,
    /// Flat ground Glow pools, internal veins, rain sheen, and spit splashes drawn first at `FX_LEVEL`.
    pub glow_fx: Vec<Mesh>,
    /// 3D rising fire sheets, darkening smoke plumes, and embers depth-sorted against `flare_fx`.
    pub fire_fx: Vec<Mesh>,
    /// Squared distance from camera to fire centroid for back-to-front ordering against `flare_fx`.
    pub fire_depth2: Option<f32>,
    /// Merged fire-group point lamps (`<= 6`).
    pub fire_lamps: Vec<gfx::Lamp>,
    /// Nearest Glow pool/streak point lamps (`<= 8`).
    pub glow_lamps: Vec<gfx::Lamp>,
}

// ============================================================================
// Procedural noise, hashing, and camera-hold math
// ============================================================================

fn tile_idx(x: i32, y: i32) -> usize {
    (y * TW + x) as usize
}

fn in_bounds(x: i32, y: i32) -> bool {
    x >= 0 && y >= 0 && x < TW && y < TH
}

fn world_pos(x: f32, y: f32, h: i32) -> Vec3 {
    vec3(x * TILE, h as f32 * 0.62, y * TILE)
}

/// Exact match to `tactical::hash2` so procedural prop dimensions match `draw_prop`.
fn hash2_i32(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32)
        .wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

/// Steady pseudo-random float in `[0, 1]` per `(i, k)`.
pub fn hashf(i: u32, k: u32) -> f32 {
    let mut h = i.wrapping_mul(0x9E37_79B1) ^ k.wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0x00FF_FFFF) as f32 / 16_777_216.0
}

/// Smooth irregular value noise in `[0, 1]` changing `hz` times per second.
pub fn flicker_noise(t: f32, hz: f32, seed: u32) -> f32 {
    let x = t.max(0.0) * hz;
    let i = x.floor();
    let f = x - i;
    let u = f * f * (3.0 - 2.0 * f);
    let a = hashf(i as u32, seed);
    a + (hashf((i as u32).wrapping_add(1), seed) - a) * u
}

fn vnoise2(x: f32, y: f32, seed: u32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let xf = x - xi as f32;
    let yf = y - yi as f32;
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = yf * yf * (3.0 - 2.0 * yf);
    let h = |dx: i32, dy: i32| hash2_i32(xi + dx, yi + dy, seed) as f32 / 4_294_967_295.0;
    let a = h(0, 0);
    let b = h(1, 0);
    let c = h(0, 1);
    let d = h(1, 1);
    (a + (b - a) * u) * (1.0 - v) + (c + (d - c) * u) * v
}

/// 3-octave continuous 2D FBM noise in `[0, ~0.875]`, normalized to `[0, 1]`.
fn fbm2(mut x: f32, mut y: f32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    for oct in 0..3u32 {
        sum += vnoise2(x, y, seed.wrapping_add(oct.wrapping_mul(97))) * amp;
        x = x * 2.07 + 13.1;
        y = y * 2.07 + 7.7;
        amp *= 0.5;
    }
    (sum / 0.875).clamp(0.0, 1.0)
}

/// Smooth exposure hold between `night_hold` (in darkness) and `1.0` (at clear noon).
pub fn emissive_hold(light: &gfx::Light, night_hold: f32) -> f32 {
    let t = (light.level() / DAY_REF_LEVEL).clamp(0.0, 1.0);
    night_hold + (1.0 - night_hold) * t
}

/// Gamma-encodes a linear scene radiance vector against `FX_LEVEL` (`40.0`) for `OVERLAY_FS`.
fn enc_fx(rad: Vec3) -> [u8; 3] {
    let e = |v: f32| ((v / FX_LEVEL).clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8;
    [e(rad.x), e(rad.y), e(rad.z)]
}

#[derive(Default)]
struct FxBuf {
    v: Vec<Vertex>,
    i: Vec<u16>,
    done: Vec<Mesh>,
}

impl FxBuf {
    fn room(&mut self, n: usize) -> u16 {
        if self.v.len() + n > FX_BUF_MAX {
            self.flush();
        }
        self.v.len() as u16
    }

    fn flush(&mut self) {
        if !self.v.is_empty() {
            self.done.push(Mesh {
                vertices: std::mem::take(&mut self.v),
                indices: std::mem::take(&mut self.i),
                texture: None,
            });
        }
    }

    fn vert(&mut self, p: Vec3, rgb: [u8; 3], alpha: f32) {
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        self.v.push(Vertex {
            position: p,
            uv: Vec2::ZERO,
            color: [rgb[0], rgb[1], rgb[2], a],
            normal: vec4(0.0, 1.0, 0.0, 0.0),
        });
    }

    fn finish(mut self) -> Vec<Mesh> {
        self.flush();
        self.done
    }
}

// ============================================================================
// Job G3: Fire layout, clustering, lamp calibration, and mesh generation
// ============================================================================

/// Exact drawn height (metres) of a tree or bush (`obstacle == 2`) in `tactical::draw_prop`.
/// Returns `None` if the tile is not a tree/bush or on ice (`biome == 9`, ice pinnacles).
pub fn tree_height_at(b: &Battle, x: i32, y: i32) -> Option<f32> {
    if b.underwater || !in_bounds(x, y) || b.biome == 9 {
        return None;
    }
    let t = &b.tiles[tile_idx(x, y)];
    if t.obstacle != 2 {
        return None;
    }
    let hs = hash2_i32(x, y, 4477);
    let r2 = ((hs >> 8) & 255) as f32 / 255.0;
    let r3 = ((hs >> 16) & 255) as f32 / 255.0;
    let sc = 0.85 + r2 * 0.35;
    let h = match b.biome {
        11 => (0.32 + 0.94 * 2.7) * sc,
        5 => (0.32 + 0.94 * 2.4) * sc,
        2 | 6 => 2.90 * sc + 0.25,
        4 | 7 | 8 => {
            if r3 < 0.35 {
                // low desert scrub bush
                0.81
            } else {
                // flat-crowned thorn tree
                1.31 * sc + 0.07
            }
        }
        _ => {
            if tactical::battle_season(b) == 0 {
                2.00 * sc
            } else {
                1.72 * sc + 0.22
            }
        }
    };
    Some(h)
}

/// Debug burning squares for `--fx fire`: a 3x3 ground patch 5 squares from map
/// middle plus the nearest tree or bush obstacle on the map.
pub fn debug_fire_squares(b: &Battle, dbg_fx: u8) -> Vec<FireSquare> {
    let mut out = Vec::new();
    if b.underwater || dbg_fx & FX_FIRE == 0 {
        return out;
    }
    let (cx, cy) = (TW / 2, TH / 2);
    let (px, py) = (cx + FIRE_DEBUG_DX, cy + FIRE_DEBUG_DY);
    let half = FIRE_DEBUG_PATCH / 2;
    for dy in -half..=half {
        for dx in -half..=half {
            let (x, y) = (px + dx, py + dy);
            if !in_bounds(x, y) {
                continue;
            }
            let t = &b.tiles[tile_idx(x, y)];
            // Skip solid craft or building bulkheads; burn open ground and natural props.
            if matches!(t.obstacle, 4 | 10 | 12 | 13) {
                continue;
            }
            let tree_h = tree_height_at(b, x, y);
            let seed = hash2_i32(x, y, 0xF12E_0001);
            out.push(FireSquare { x, y, base_y: t.h as f32 * 0.62, tree_h, seed });
        }
    }

    // Nearest tree or bush outside the 3x3 patch (or inside if none outside).
    let mut best_outside: Option<(i32, i32, i32, f32)> = None;
    for y in 0..TH {
        for x in 0..TW {
            let Some(th) = tree_height_at(b, x, y) else { continue };
            if (x - px).abs() <= half && (y - py).abs() <= half {
                continue;
            }
            let d2 = (x - px) * (x - px) + (y - py) * (y - py);
            if best_outside.is_none_or(|(bd, _, _, _)| d2 < bd) {
                best_outside = Some((d2, x, y, th));
            }
        }
    }
    if let Some((_, tx, ty, th)) = best_outside {
        let t = &b.tiles[tile_idx(tx, ty)];
        out.push(FireSquare {
            x: tx,
            y: ty,
            base_y: t.h as f32 * 0.62,
            tree_h: Some(th),
            seed: hash2_i32(tx, ty, 0xF12E_72EE),
        });
    }
    out
}

/// Clusters 8-connected neighbouring burning squares into merged `FireGroup`s.
pub fn cluster_fire_squares(squares: &[FireSquare]) -> Vec<FireGroup> {
    let mut visited = vec![false; squares.len()];
    let mut groups = Vec::new();
    for start in 0..squares.len() {
        if visited[start] {
            continue;
        }
        visited[start] = true;
        let mut comp = vec![squares[start]];
        let mut head = 0;
        while head < comp.len() {
            let cur = comp[head];
            head += 1;
            for (j, cand) in squares.iter().enumerate() {
                if !visited[j] && (cand.x - cur.x).abs() <= 1 && (cand.y - cur.y).abs() <= 1 {
                    visited[j] = true;
                    comp.push(*cand);
                }
            }
        }
        comp.sort_by_key(|s| (s.y, s.x));
        let mut sum = Vec3::ZERO;
        for s in &comp {
            sum += vec3(s.x as f32 * TILE, s.base_y, s.y as f32 * TILE);
        }
        let centre = sum / comp.len() as f32;
        let seed = hash2_i32(comp[0].x, comp[0].y, 0x9A7C_5100 ^ comp.len() as u32);
        groups.push(FireGroup { squares: comp, centre, seed });
    }
    groups
}

/// Base lamp strength so flat white ground `3.0 m` (`FIRE_GROUND_AT`) horizontally
/// from a 1-square fire receives `FIRE_GROUND` (`6.0 / 35.0`).
pub fn fire_base_strength() -> f32 {
    let lamp = gfx::Lamp::point(Vec3::ZERO, FIRE_COLOUR, 1.0, FIRE_REACH);
    let d = (FIRE_GROUND_AT * FIRE_GROUND_AT + FIRE_LIGHT_UP * FIRE_LIGHT_UP).sqrt();
    let share = lamp.falloff(d, 0.0) * (FIRE_LIGHT_UP / d);
    if share > 0.0 { FIRE_GROUND / share } else { 0.0 }
}

/// Gentle saturating strength multiplier for multi-square clusters:
/// `1.0` for 1 tile, `+0.25` per extra tile up to 4 tiles (`1.75` ceiling).
pub fn fire_cluster_scale(tile_count: usize) -> f32 {
    let n = tile_count.clamp(1, FIRE_CLUSTER_CAP);
    1.0 + FIRE_CLUSTER_STEP * (n - 1) as f32
}

/// Irregular smooth fire lamp flicker in `[1 - FIRE_FLICKER, 1 + FIRE_FLICKER]` (`±20%`),
/// combining two incommensurate rates inside `3..7 Hz`.
pub fn fire_flicker(time: f32, seed: u32) -> f32 {
    let lo = flicker_noise(time, FIRE_FLICKER_HZ_LO, seed);
    let hi = flicker_noise(time, FIRE_FLICKER_HZ_HI, seed ^ 0x5A5A_3311);
    let n = 0.55 * lo + 0.45 * hi;
    1.0 + FIRE_FLICKER * (2.0 * n - 1.0)
}

/// Smooth horizontal lamp position wander bounded strictly within `FIRE_WANDER` (`0.30 m`).
pub fn fire_wander(time: f32, seed: u32) -> Vec3 {
    let wx = (flicker_noise(time, FIRE_WANDER_HZ_X, seed ^ 0x1101) * 2.0 - 1.0) * FIRE_WANDER;
    let wz = (flicker_noise(time, FIRE_WANDER_HZ_Z, seed ^ 0x2202) * 2.0 - 1.0) * FIRE_WANDER;
    let v = vec2(wx, wz);
    let len = v.length();
    let clamped = if len > FIRE_WANDER { v * (FIRE_WANDER / len) } else { v };
    vec3(clamped.x, 0.0, clamped.y)
}

/// Builds at most `FIRE_MAX_LAMPS` (`6`) merged fire-group point lamps nearest `focus`.
pub fn build_fire_lamps(groups: &[FireGroup], time: f32, focus: Vec3) -> Vec<gfx::Lamp> {
    if groups.is_empty() {
        return Vec::new();
    }
    let mut order: Vec<usize> = (0..groups.len()).collect();
    order.sort_by(|&a, &b| {
        let da = groups[a].centre.distance_squared(focus);
        let db = groups[b].centre.distance_squared(focus);
        da.total_cmp(&db).then_with(|| a.cmp(&b))
    });
    order.truncate(FIRE_MAX_LAMPS);

    let base_s = fire_base_strength();
    order
        .into_iter()
        .map(|idx| {
            let g = &groups[idx];
            let pos = g.centre + vec3(0.0, FIRE_LIGHT_UP, 0.0) + fire_wander(time, g.seed);
            let strength = base_s * fire_cluster_scale(g.squares.len()) * fire_flicker(time, g.seed);
            let mut lamp = gfx::Lamp::point(pos, FIRE_COLOUR, strength, FIRE_REACH);
            lamp.beam = true;
            lamp
        })
        .collect()
}

/// Maps normalized flame heat `h in [0, 1]` to scene-scale RGB radiance:
/// `30` white-hot core -> `14` yellow -> `6` orange -> `1.8` dark red wisps.
fn flame_heat_radiance(heat: f32) -> Vec3 {
    let h = heat.clamp(0.0, 1.0);
    let wisp = vec3(0.92, 0.12, 0.015) * FIRE_RAD_RED;
    let orange = vec3(1.0, 0.36, 0.045) * FIRE_RAD_ORANGE;
    let yellow = vec3(1.0, 0.74, 0.18) * FIRE_RAD_YELLOW;
    let core = vec3(1.0, 0.94, 0.80) * FIRE_RAD_CORE;
    if h < 0.28 {
        wisp.lerp(orange, h / 0.28)
    } else if h < 0.64 {
        orange.lerp(yellow, (h - 0.28) / 0.36)
    } else {
        yellow.lerp(core, (h - 0.64) / 0.36)
    }
}

#[allow(clippy::large_enum_variant, clippy::type_complexity)]
enum FirePrim {
    /// 3-column x 7-row ragged flame ribbon sheet (`21` verts, `24` tris).
    Ribbon {
        depth2: f32,
        rows: [([Vec3; 3], [[u8; 3]; 3], [f32; 3]); 7],
    },
    /// 10-sided wind-sheared irregular soft smoke sheet (`11` verts, `10` tris).
    SmokeFan {
        depth2: f32,
        centre: Vec3,
        rim: [Vec3; 10],
        rgb_c: [u8; 3],
        rgb_r: [u8; 3],
        alpha: f32,
    },
    /// Single rising cooling ember point (`4` verts, `2` tris).
    Ember {
        depth2: f32,
        corners: [Vec3; 4],
        rgb: [u8; 3],
        alpha: f32,
    },
}

impl FirePrim {
    fn depth2(&self) -> f32 {
        match self {
            FirePrim::Ribbon { depth2, .. } => *depth2,
            FirePrim::SmokeFan { depth2, .. } => *depth2,
            FirePrim::Ember { depth2, .. } => *depth2,
        }
    }
}

fn emit_fire_scorch(geo: &mut gfx::Geo, squares: &[FireSquare]) {
    let col = Color::new(FIRE_SCORCH_COLOUR.x, FIRE_SCORCH_COLOUR.y, FIRE_SCORCH_COLOUR.z, 1.0);
    for sq in squares {
        let c = vec3(sq.x as f32 * TILE, sq.base_y + 0.011, sq.y as f32 * TILE);
        const N: u32 = 12;
        let pt = |k: u32| -> Vec3 {
            let i = k % N;
            let a = i as f32 / N as f32 * std::f32::consts::TAU;
            let jitter = 0.56 + 0.24 * hashf(i, sq.seed ^ 0x5C02);
            let r = TILE * jitter;
            c + vec3(a.cos() * r, 0.0, a.sin() * r)
        };
        for k in 0..N {
            // `mat::HULL` shades identically to matte `BUILT` while keeping burning ground snow-free.
            geo.tri([c, pt(k + 1), pt(k)], [Vec3::Y; 3], col, [0.92, 1.0, 1.0], gfx::mat::HULL);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_fire_prims(
    prims: &mut Vec<FirePrim>,
    groups: &[FireGroup],
    time: f32,
    cam_pos: Vec3,
    right: Vec3,
    up: Vec3,
    wind: Vec3,
    heavy_weather: bool,
    light: &gfx::Light,
    sky_lamp: Option<gfx::SkyLamp>,
    hand_lamps: &[gfx::Lamp],
) {
    let fire_hold = emissive_hold(light, FIRE_NIGHT_HOLD);
    let side = vec3(-wind.z, 0.0, wind.x);
    let storm_k = if heavy_weather { FIRE_SMOKE_STORM_MULT } else { 1.0 };

    // Sky + sun + optional flare irradiance falling on high smoke.
    let amb = light.sh[0] * 0.282095 + light.sh[1] * 0.488603;
    let sky_day = light.look.sun * (light.sun_dir.y.max(0.0) / std::f32::consts::PI) + amb;

    for g in groups {
        let flick = fire_flicker(time, g.seed);
        // 1. Multi-sheet camera-facing scrolling-noise flames for each square in the group.
        for sq in &g.squares {
            let sq_c = vec3(sq.x as f32 * TILE, sq.base_y, sq.y as f32 * TILE);
            let (sheets, peak_h, spread) = match sq.tree_h {
                Some(th) => (FIRE_SHEETS_TREE, th * FIRE_TREE_FLAME_MULT, 0.34 * TILE),
                None => (FIRE_SHEETS_GROUND, FIRE_FLAME_H, 0.40 * TILE),
            };
            for s in 0..sheets {
                let s_seed = sq.seed.wrapping_add(s.wrapping_mul(0x9E37));
                let ox = (hashf(s, s_seed ^ 11) - 0.5) * 2.0 * spread;
                let oz = (hashf(s, s_seed ^ 23) - 0.5) * 2.0 * spread;
                // Tree flames wrap from trunk foot up into the crown.
                let y_lift = if sq.tree_h.is_some() {
                    (s as f32 / sheets.max(1) as f32) * (peak_h * 0.24)
                } else {
                    0.0
                };
                let base_p = sq_c + vec3(ox, 0.02 + y_lift, oz);
                let h_sheet = (peak_h - y_lift) * (0.76 + 0.34 * hashf(s, s_seed ^ 37));
                let w_base = TILE * (0.15 + 0.11 * hashf(s, s_seed ^ 53));
                let scroll = time * (FIRE_SCROLL_HZ * (0.86 + 0.28 * hashf(s, s_seed ^ 71)));
                let u0 = hashf(s, s_seed ^ 89) * 19.0;

                let mut rows = [([Vec3::ZERO; 3], [[0u8; 3]; 3], [0.0f32; 3]); 7];
                for (ri, row) in rows.iter_mut().enumerate() {
                    let v = ri as f32 / 6.0;
                    let ny = v * 2.7 - scroll;
                    let nl = fbm2(u0 - 0.85, ny, s_seed ^ 0x101);
                    let nc = fbm2(u0, ny * 1.08 - 0.4, s_seed ^ 0x202);
                    let nr = fbm2(u0 + 0.85, ny + 0.3, s_seed ^ 0x303);

                    let taper = (1.0 - v).powf(0.68);
                    let wl = w_base * taper * (0.22 + 1.18 * nl);
                    let wr = w_base * taper * (0.22 + 1.18 * nr);
                    let sway = (nc - 0.5) * 0.44 * (0.20 + v);
                    let lean = FIRE_FLAME_LEAN * storm_k * v * v * (h_sheet / FIRE_FLAME_H).min(2.0);
                    let spine = base_p
                        + vec3(0.0, v * h_sheet, 0.0)
                        + right * sway
                        + wind * lean;

                    let p_l = spine - right * wl;
                    let p_r = spine + right * wr;

                    let heat_c = ((1.0 - v * 0.90) * (0.68 + 0.50 * nc) * (0.90 + 0.14 * flick))
                        .clamp(0.04, 1.0);
                    let heat_l = (heat_c * (0.36 + 0.26 * nl) - 0.04).clamp(0.0, 0.58);
                    let heat_r = (heat_c * (0.36 + 0.26 * nr) - 0.04).clamp(0.0, 0.58);

                    let rgb_l = enc_fx(flame_heat_radiance(heat_l) * fire_hold);
                    let rgb_c = enc_fx(flame_heat_radiance(heat_c) * fire_hold);
                    let rgb_r = enc_fx(flame_heat_radiance(heat_r) * fire_hold);

                    let tip_fade = if ri == 6 { 0.0 } else { (1.0 - v.powf(2.3)).clamp(0.0, 1.0) };
                    let breakup = ((nc - 0.18 * v) * 1.45).clamp(0.0, 1.0);
                    let a_c = 0.88 * tip_fade * breakup;
                    // Feathered outer ribbon edges prevent hard polygonal outlines.
                    let a_edge = if ri == 0 { 0.18 * a_c } else { 0.0 };

                    *row = ([p_l, spine, p_r], [rgb_l, rgb_c, rgb_r], [a_edge, a_c, a_edge]);
                }
                let mid = rows[3].0[1];
                prims.push(FirePrim::Ribbon {
                    depth2: mid.distance_squared(cam_pos),
                    rows,
                });
            }
        }

        // 2. Darkening layered grey-brown smoke rising >= 15 m, leaning & drifting with wind.
        let multi = g.squares.len() > 1;
        let n_layers = if multi { FIRE_SMOKE_LAYERS_PATCH } else { FIRE_SMOKE_LAYERS_SINGLE };
        let foot_spread = if multi { TILE * 1.05 } else { TILE * 0.32 };
        let drift_max = FIRE_SMOKE_DRIFT * storm_k;
        let r0 = FIRE_SMOKE_R0 * if multi { 1.30 } else { 0.85 };
        let r1 = FIRE_SMOKE_R1 * if multi { 1.18 } else { 0.82 };

        for i in 0..n_layers {
            let phase = i as f32 / n_layers as f32 + time * (FIRE_SMOKE_RISE / FIRE_SMOKE_TOP);
            let round = phase.floor() as u32;
            let u = phase.fract();
            let y_rel = 0.45 + u * FIRE_SMOKE_TOP;
            let key = i.wrapping_add(round.wrapping_mul(53));

            let ox = (hashf(key, g.seed ^ 0x411) - 0.5) * 2.0 * foot_spread;
            let oz = (hashf(key, g.seed ^ 0x522) - 0.5) * 2.0 * foot_spread;
            let wander_s = (hashf(key, g.seed ^ 0x633) - 0.5) * (0.4 + 2.4 * u);
            let wander_w = (hashf(key, g.seed ^ 0x744) - 0.5) * (0.3 + 1.8 * u);
            let drift = drift_max * u.powf(1.42);
            let centre = g.centre
                + vec3(ox, y_rel, oz)
                + wind * (drift + wander_w)
                + side * wander_s;

            let rad_m = r0 + (r1 - r0) * u.powf(0.82);
            // Plume tangent stretches each sheet along the rising wind flow so there are no round puffs.
            let flow_dir = (up * 1.35 + wind * (0.35 + 0.95 * u * storm_k)).normalize_or_zero();
            let flow_ax = (right * 0.88 + side * 0.22).normalize_or_zero();
            let flow_ay = (flow_dir - flow_ax * flow_dir.dot(flow_ax)).try_normalize().unwrap_or(up);

            let mut rim = [Vec3::ZERO; 10];
            for k in 0..10u32 {
                let ang = k as f32 / 10.0 * std::f32::consts::TAU + hashf(key, g.seed ^ 0x855) * 1.7;
                let warp = 0.58 + 0.68 * fbm2(ang.cos() * 1.4 + i as f32 * 0.7, ang.sin() * 1.4 + round as f32 * 0.3, g.seed ^ 0x966);
                let rx = rad_m * warp * (0.95 + 0.25 * u);
                let ry = rad_m * warp * (1.28 + 0.30 * (1.0 - u));
                rim[k as usize] = centre + flow_ax * (ang.cos() * rx) + flow_ay * (ang.sin() * ry);
            }

            // Sky ambient + external flares on soot, plus warm orange fire under-lighting near the base.
            let mut ext_irr = sky_day;
            if let Some(s) = &sky_lamp {
                ext_irr += s.colour * (s.strength / s.pos.distance_squared(centre).max(1.0));
            }
            for hl in hand_lamps {
                let d = hl.pos.distance(centre);
                ext_irr += hl.colour * (hl.strength * hl.falloff(d, 0.0));
            }
            let sky_lit = ext_irr * FIRE_SMOKE_ALBEDO;
            let low_k = (1.0 - (y_rel - 0.35) / FIRE_SMOKE_LIT_H).clamp(0.0, 1.0);
            let under = FIRE_COLOUR
                * (FIRE_SMOKE_UNDERLIGHT * fire_hold * flick * low_k * low_k * if multi { 1.15 } else { 0.85 });

            // Centre of a thick billow is slightly darker/warmer; outer feather picks up sky edge.
            let rgb_c = enc_fx(sky_lit * 0.86 + under);
            let rgb_r = enc_fx(sky_lit * 1.05 + under * 0.45);
            let fade_in = (u / 0.06).clamp(0.0, 1.0);
            let fade_out = (1.0 - u).powf(1.25);
            let alpha = FIRE_SMOKE_ALPHA * fade_in * fade_out;

            prims.push(FirePrim::SmokeFan {
                depth2: centre.distance_squared(cam_pos),
                centre,
                rim,
                rgb_c,
                rgb_r,
                alpha,
            });
        }

        // 3. Small orange embers rising in the smoke column, drifting, cooling red, and going out.
        let n_embers = if multi { FIRE_EMBERS_PATCH } else { FIRE_EMBERS_SINGLE };
        for i in 0..n_embers {
            let life = FIRE_EMBER_LIFE * (0.72 + 0.56 * hashf(i, g.seed ^ 0xE11));
            let phase = time / life + hashf(i, g.seed ^ 0xE22);
            let round = phase.floor() as u32;
            let u = phase.fract();
            let key = i.wrapping_add(round.wrapping_mul(37));

            let top = FIRE_EMBER_TOP * (0.45 + 0.55 * hashf(key, g.seed ^ 0xE33));
            let y_rel = 0.25 + u * top;
            let ox = (hashf(key, g.seed ^ 0xE44) - 0.5) * 1.8 * foot_spread;
            let oz = (hashf(key, g.seed ^ 0xE55) - 0.5) * 1.8 * foot_spread;
            let swirl_a = time * (2.2 + hashf(key, g.seed ^ 0xE66)) + key as f32;
            let swirl_r = (0.10 + 0.45 * u) * (0.5 + hashf(key, g.seed ^ 0xE77));
            let p = g.centre
                + vec3(ox, y_rel, oz)
                + wind * (drift_max * 0.55 * (y_rel / FIRE_SMOKE_TOP).powf(1.35))
                + side * (swirl_a.sin() * swirl_r)
                + right * (swirl_a.cos() * swirl_r * 0.4);

            // Hot bright orange at launch -> deep dull red -> wink out.
            let cool = u;
            let ember_col = vec3(1.0, (0.64 - 0.52 * cool).max(0.08), (0.14 - 0.13 * cool).max(0.01));
            let ember_rad = (FIRE_RAD_YELLOW * (1.0 - cool).powf(1.4) + FIRE_RAD_RED * 0.8).max(0.5);
            let rgb = enc_fx(ember_col * (ember_rad * fire_hold));
            let alpha = ((1.0 - u).powf(1.3) * (u / 0.05).min(1.0)).clamp(0.0, 1.0);
            let hs = FIRE_EMBER_SIZE * 0.5 * (1.0 - 0.45 * u);
            let corners = [
                p - right * hs - up * hs,
                p + right * hs - up * hs,
                p + right * hs + up * hs,
                p - right * hs + up * hs,
            ];
            prims.push(FirePrim::Ember {
                depth2: p.distance_squared(cam_pos),
                corners,
                rgb,
                alpha,
            });
        }
    }
}

fn emit_sorted_fire_prims(buf: &mut FxBuf, mut prims: Vec<FirePrim>) {
    // Back-to-front painter's sort so near dark smoke genuinely darkens far flames and terrain.
    prims.sort_by(|a, b| b.depth2().total_cmp(&a.depth2()));
    for prim in prims {
        match prim {
            FirePrim::Ribbon { rows, .. } => {
                let b = buf.room(21);
                for (pts, rgbs, alphas) in &rows {
                    for c in 0..3 {
                        buf.vert(pts[c], rgbs[c], alphas[c]);
                    }
                }
                for r in 0..6u16 {
                    let r0 = b + r * 3;
                    let r1 = r0 + 3;
                    buf.i.extend_from_slice(&[
                        r0, r0 + 1, r1 + 1, r0, r1 + 1, r1,
                        r0 + 1, r0 + 2, r1 + 2, r0 + 1, r1 + 2, r1 + 1,
                    ]);
                }
            }
            FirePrim::SmokeFan { centre, rim, rgb_c, rgb_r, alpha, .. } => {
                let b = buf.room(11);
                buf.vert(centre, rgb_c, alpha);
                for p in &rim {
                    buf.vert(*p, rgb_r, 0.0);
                }
                for k in 0..10u16 {
                    buf.i.extend_from_slice(&[b, b + 1 + k, b + 1 + (k + 1) % 10]);
                }
            }
            FirePrim::Ember { corners, rgb, alpha, .. } => {
                let b = buf.room(4);
                for p in &corners {
                    buf.vert(*p, rgb, alpha);
                }
                buf.i.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
            }
        }
    }
}

// ============================================================================
// Job G4: Glow pools, spit streak, lamp calibration, and mesh generation
// ============================================================================

/// Multi-harmonic uneven ragged pool radius around `base_r` — rounded, never a circle.
pub fn glow_ragged_radius(angle: f32, base_r: f32, seed: u32) -> f32 {
    let p1 = hashf(1, seed) * std::f32::consts::TAU;
    let p2 = hashf(2, seed) * std::f32::consts::TAU;
    let p3 = hashf(3, seed) * std::f32::consts::TAU;
    let p4 = hashf(4, seed) * std::f32::consts::TAU;
    let k = 1.0
        + 0.15 * (2.0 * angle + p1).sin()
        + 0.11 * (3.0 * angle + p2).sin()
        + 0.07 * (5.0 * angle + p3).cos()
        + 0.04 * (7.0 * angle + p4).sin();
    base_r * k.clamp(0.62, 1.38)
}

/// Smooth `±8%` breathing swell with a `4.0 s` period.
pub fn glow_swell(time: f32, seed: u32) -> f32 {
    let phase = hashf(9, seed) * std::f32::consts::TAU;
    1.0 + GLOW_SWELL * (time / GLOW_SWELL_SECS * std::f32::consts::TAU + phase).sin()
}

/// Reach of a Glow pool's point lamp: `3x` pool width, capped at `6.0 m`.
pub fn glow_pool_reach(width: f32) -> f32 {
    (GLOW_REACH_MULT * width).min(GLOW_REACH_MAX)
}

/// Calibrated base strength of a Glow pool's point lamp so flat white ground `1.0 m`
/// outside the pool's edge (`width * 0.5 + 1.0`) receives `GLOW_GROUND` (`1.2 / 35.0`).
pub fn glow_pool_strength(width: f32) -> f32 {
    let reach = glow_pool_reach(width);
    let horiz = width * 0.5 + GLOW_GROUND_OUTSIDE;
    let d = (horiz * horiz + GLOW_LIGHT_UP * GLOW_LIGHT_UP).sqrt();
    let lamp = gfx::Lamp::point(Vec3::ZERO, GLOW_COLOUR, 1.0, reach);
    let share = lamp.falloff(d, 0.0) * (GLOW_LIGHT_UP / d);
    if share > 0.0 { GLOW_GROUND / share } else { 0.0 }
}

/// Calibrated base strength for the weaker point lamp on the 5 m Glow spit streak.
pub fn glow_streak_strength() -> f32 {
    let horiz = 0.22 + GLOW_GROUND_OUTSIDE;
    let d = (horiz * horiz + GLOW_LIGHT_UP * GLOW_LIGHT_UP).sqrt();
    let lamp = gfx::Lamp::point(Vec3::ZERO, GLOW_COLOUR, 1.0, GLOW_STREAK_REACH);
    let share = lamp.falloff(d, 0.0) * (GLOW_LIGHT_UP / d);
    if share > 0.0 { (GLOW_GROUND * GLOW_STREAK_LIGHT_SHARE) / share } else { 0.0 }
}

/// Debug layout for `--fx glow`: three pools (`0.8 m`, `1.6 m`, `2.4 m`) near map
/// middle on open flat squares, plus one `5.0 m` broken spit streak leading to the `2.4 m` pool.
pub fn debug_glow_layout(b: &Battle, dbg_fx: u8) -> (Vec<GlowPool>, Option<GlowStreak>) {
    if b.underwater || dbg_fx & FX_GLOW == 0 {
        return (Vec::new(), None);
    }
    let (cx, cy) = (TW / 2, TH / 2);
    let mut chosen: Vec<(i32, i32)> = Vec::with_capacity(3);
    let mut pools = Vec::with_capacity(3);

    for (idx, (&width, &(dx, dy))) in GLOW_DEBUG_WIDTHS.iter().zip(GLOW_DEBUG_OFFSETS.iter()).enumerate() {
        let (tx, ty) = (cx + dx, cy + dy);
        let mut best: Option<(i32, i32, i32)> = None;
        for y in 2..(TH - 2) {
            for x in 2..(TW - 2) {
                let t = &b.tiles[tile_idx(x, y)];
                if t.obstacle != 0 {
                    continue;
                }
                // Keep pools at least 2 squares apart from one another.
                if chosen.iter().any(|&(px, py)| (px - x).abs() <= 1 && (py - y).abs() <= 1) {
                    continue;
                }
                let flat_neighbours = [(-1, 0), (1, 0), (0, -1), (0, 1)]
                    .into_iter()
                    .all(|(nx, ny)| {
                        let nt = &b.tiles[tile_idx(x + nx, y + ny)];
                        nt.obstacle == 0 && nt.h == t.h
                    });
                let dist_cost = (x - tx) * (x - tx) + (y - ty) * (y - ty);
                let penalty = if flat_neighbours { 0 } else { 25 };
                let score = dist_cost + penalty;
                if best.is_none_or(|(bs, _, _)| score < bs) {
                    best = Some((score, x, y));
                }
            }
        }
        if let Some((_, x, y)) = best {
            chosen.push((x, y));
            let h = b.tiles[tile_idx(x, y)].h;
            pools.push(GlowPool {
                pos: world_pos(x as f32, y as f32, h),
                width,
                tile_x: x,
                tile_y: y,
                seed: 0x610E_0100 + idx as u32 * 977,
            });
        }
    }

    // Build one 5.0 m broken spit streak leading to the largest (2.4 m) pool.
    let streak = pools.last().map(|largest| {
        // Pick the clearest direction over open ground leading into `largest`.
        let mut best_dir = vec3(0.92, 0.0, 0.39).normalize();
        let mut best_blocked = i32::MAX;
        for step in 0..8 {
            let a = 0.40 + step as f32 * std::f32::consts::FRAC_PI_4;
            let dir = vec3(a.cos(), 0.0, a.sin());
            let mut blocked = 0;
            for k in 1..=6 {
                let p = largest.pos + dir * (largest.width * 0.5 + k as f32 * 0.8);
                let gx = (p.x / TILE).round() as i32;
                let gy = (p.z / TILE).round() as i32;
                if !in_bounds(gx, gy) || b.tiles[tile_idx(gx, gy)].obstacle != 0 {
                    blocked += 4;
                } else if pools.iter().take(pools.len().saturating_sub(1)).any(|o| o.tile_x == gx && o.tile_y == gy) {
                    blocked += 2;
                }
            }
            if blocked < best_blocked {
                best_blocked = blocked;
                best_dir = dir;
            }
        }

        let perp = vec3(-best_dir.z, 0.0, best_dir.x);
        let head_start = largest.width * 0.5 + 0.16;
        let mut splashes = Vec::with_capacity(GLOW_STREAK_SPLASHES as usize);
        for i in 0..GLOW_STREAK_SPLASHES {
            // u = 0 near the 2.4 m pool (largest splash), u = 1 at 5.0 m tail (smallest droplet).
            let u0 = i as f32 / (GLOW_STREAK_SPLASHES - 1).max(1) as f32;
            let jitter_along = (hashf(i, 0x5711) - 0.5) * 0.24;
            let along = (u0 * GLOW_STREAK_LEN + jitter_along).clamp(0.0, GLOW_STREAK_LEN);
            let u = along / GLOW_STREAK_LEN;
            let lat = (hashf(i, 0x5722) - 0.5) * 0.26 * (1.0 - 0.4 * u);
            let xz = largest.pos + best_dir * (head_start + along) + perp * lat;
            let gx = (xz.x / TILE).round().clamp(0.0, (TW - 1) as f32) as i32;
            let gy = (xz.z / TILE).round().clamp(0.0, (TH - 1) as f32) as i32;
            let by = b.tiles[tile_idx(gx, gy)].h as f32 * 0.62;
            let w = (GLOW_STREAK_W0 * (1.0 - u).powf(0.85) + GLOW_STREAK_W1 * u)
                * (0.85 + 0.30 * hashf(i, 0x5733));
            splashes.push(GlowSplash {
                pos: vec3(xz.x, by, xz.z),
                width: w,
                tile_x: gx,
                tile_y: gy,
                seed: 0x57EE_0000 + i * 131,
            });
        }
        let lamp_anchor = splashes.get(2).map(|s| s.pos).unwrap_or(largest.pos + best_dir * 1.6);
        GlowStreak {
            splashes,
            lamp_pos: lamp_anchor,
            seed: 0x57EE_9999,
        }
    });

    (pools, streak)
}

/// Builds at most `GLOW_MAX_LAMPS` (`8`) Glow point lamps nearest `focus`.
/// Pool surfaces are drawn separately so every pool still renders even past 8.
pub fn build_glow_lamps(
    pools: &[GlowPool],
    streak: Option<&GlowStreak>,
    time: f32,
    focus: Vec3,
) -> Vec<gfx::Lamp> {
    let mut cands = Vec::with_capacity(pools.len() + usize::from(streak.is_some()));
    for p in pools {
        let swell = glow_swell(time, p.seed);
        let pos = p.pos + vec3(0.0, GLOW_LIGHT_UP, 0.0);
        let reach = glow_pool_reach(p.width);
        let strength = glow_pool_strength(p.width) * swell;
        cands.push(gfx::Lamp::point(pos, GLOW_COLOUR, strength, reach));
    }
    if let Some(st) = streak {
        let swell = glow_swell(time, st.seed);
        let pos = st.lamp_pos + vec3(0.0, GLOW_LIGHT_UP, 0.0);
        let strength = glow_streak_strength() * swell;
        cands.push(gfx::Lamp::point(pos, GLOW_COLOUR, strength, GLOW_STREAK_REACH));
    }
    let mut order: Vec<usize> = (0..cands.len()).collect();
    order.sort_by(|&a, &b| {
        let da = cands[a].pos.distance_squared(focus);
        let db = cands[b].pos.distance_squared(focus);
        da.total_cmp(&db).then_with(|| a.cmp(&b))
    });
    order.truncate(GLOW_MAX_LAMPS);
    order.into_iter().map(|i| cands[i]).collect()
}

/// Converts an sRGB tile ground colour to a `0.3x`-linear-albedo dark wet soil sRGB colour.
fn wet_rim_color(ground_srgb: Color) -> Color {
    let dark = |c: f32| (c.clamp(0.0, 1.0).powf(2.2) * GLOW_RIM_ALBEDO_SCALE).powf(1.0 / 2.2);
    Color::new(dark(ground_srgb.r), dark(ground_srgb.g), dark(ground_srgb.b), 1.0)
}

/// Emits all Glow wet rims (`sm.lit`) and pool surfaces, veins, rain sheen, and spit splashes (`FX_LEVEL`),
/// independent of how many Glow lamps survived the `<= 8` lamp cap.
fn emit_glow_meshes(
    geo_lit: &mut gfx::Geo,
    fx_buf: &mut FxBuf,
    pools: &[GlowPool],
    streak: Option<&GlowStreak>,
    time: f32,
    light: &gfx::Light,
    mut tile_color: impl FnMut(i32, i32) -> Color,
) {
    let hold = emissive_hold(light, GLOW_NIGHT_HOLD);
    let rain_wet = light.rain.max(light.wet).clamp(0.0, 1.0);

    for p in pools {
        const SEG: usize = 24;
        let swell = glow_swell(time, p.seed);
        let breath_r = 0.99 + 0.02 * ((swell - 1.0) / GLOW_SWELL);
        let base_r = p.width * 0.5 * breath_r;
        let rim_col = wet_rim_color(tile_color(p.tile_x, p.tile_y));
        let y_rim = p.pos.y + 0.011;

        let mut r_angles = [0.0f32; SEG];
        for (k, slot) in r_angles.iter_mut().enumerate() {
            let a = k as f32 / SEG as f32 * std::f32::consts::TAU;
            *slot = glow_ragged_radius(a, base_r, p.seed);
        }

        // 1. 10 cm dark wet soil rim in `sm.lit` (filled under pool too so feathered edge sits on wet soil).
        let c_rim = vec3(p.pos.x, y_rim, p.pos.z);
        for k in 0..SEG {
            let k1 = (k + 1) % SEG;
            let a0 = k as f32 / SEG as f32 * std::f32::consts::TAU;
            let a1 = k1 as f32 / SEG as f32 * std::f32::consts::TAU;
            let r0 = r_angles[k] + GLOW_RIM_WIDTH;
            let r1 = r_angles[k1] + GLOW_RIM_WIDTH;
            let p0 = c_rim + vec3(a0.cos() * r0, 0.0, a0.sin() * r0);
            let p1 = c_rim + vec3(a1.cos() * r1, 0.0, a1.sin() * r1);
            geo_lit.tri([c_rim, p1, p0], [Vec3::Y; 3], rim_col, [0.90, 1.0, 1.0], gfx::mat::HULL);
        }

        // 2. In rain / wet ground: soft yellow-green highlight on the wet soil around the pool.
        if rain_wet > 0.01 {
            let y_sheen = p.pos.y + 0.014;
            let rgb_sheen = enc_fx(GLOW_COLOUR * (GLOW_RAIN_SHEEN_RAD * hold * swell));
            let a_in = GLOW_RAIN_SHEEN_ALPHA * rain_wet;
            let b = fx_buf.room(SEG * 2);
            for (k, &rk) in r_angles.iter().enumerate() {
                let a = k as f32 / SEG as f32 * std::f32::consts::TAU;
                let dir = vec3(a.cos(), 0.0, a.sin());
                let p_in = vec3(p.pos.x, y_sheen, p.pos.z) + dir * (rk * 0.96);
                let p_out = vec3(p.pos.x, y_sheen, p.pos.z) + dir * (rk + GLOW_RAIN_SHEEN_WIDTH);
                fx_buf.vert(p_in, rgb_sheen, a_in);
                fx_buf.vert(p_out, rgb_sheen, 0.0);
            }
            for k in 0..SEG as u16 {
                let k1 = (k + 1) % SEG as u16;
                let (i0, o0) = (b + k * 2, b + k * 2 + 1);
                let (i1, o1) = (b + k1 * 2, b + k1 * 2 + 1);
                fx_buf.i.extend_from_slice(&[i0, o0, o1, i0, o1, i1]);
            }
        }

        // 3. Ragged pool surface (`~3.5` on scale, never clips white) with soft feathered outer edge.
        let y_pool = p.pos.y + 0.016;
        let c_pool = vec3(p.pos.x, y_pool, p.pos.z);
        let rgb_mid = enc_fx(GLOW_COLOUR * (GLOW_SURFACE_RAD * hold * swell));
        let rgb_inner = enc_fx(GLOW_COLOUR * (GLOW_SURFACE_RAD * 0.92 * hold * swell));
        let rgb_edge = enc_fx(GLOW_COLOUR * (GLOW_SURFACE_RAD * 0.72 * hold * swell));

        let b = fx_buf.room(1 + SEG * 3);
        fx_buf.vert(c_pool, rgb_mid, 0.95);
        for (ring_i, &(rf, rgb, alpha)) in [
            (0.76f32, rgb_inner, 0.93f32),
            (0.93f32, rgb_edge, 0.68f32),
            (1.04f32, rgb_edge, 0.0f32),
        ]
        .iter()
        .enumerate()
        {
            let _ = ring_i;
            for (k, &rk) in r_angles.iter().enumerate() {
                let a = k as f32 / SEG as f32 * std::f32::consts::TAU;
                let pt = c_pool + vec3(a.cos() * (rk * rf), 0.0, a.sin() * (rk * rf));
                fx_buf.vert(pt, rgb, alpha);
            }
        }
        let seg16 = SEG as u16;
        for k in 0..seg16 {
            let k1 = (k + 1) % seg16;
            fx_buf.i.extend_from_slice(&[b, b + 1 + k1, b + 1 + k]);
        }
        for ring in 0..2u16 {
            let r0 = b + 1 + ring * seg16;
            let r1 = r0 + seg16;
            for k in 0..seg16 {
                let k1 = (k + 1) % seg16;
                fx_buf.i.extend_from_slice(&[r0 + k, r0 + k1, r1 + k1, r0 + k, r1 + k1, r1 + k]);
            }
        }

        // 4. Slowly drifting slightly brighter internal veins (`~4.2` peak, soft-feathered ribbons).
        let y_vein = p.pos.y + 0.0175;
        let rgb_vein_c = enc_fx(GLOW_COLOUR * (GLOW_VEIN_RAD * hold * swell));
        let rgb_vein_e = enc_fx(GLOW_COLOUR * (GLOW_SURFACE_RAD * hold * swell));
        for v_idx in 0..4u32 {
            let v_seed = p.seed.wrapping_add(v_idx * 313);
            let drift = time * GLOW_VEIN_SPEED * if v_idx % 2 == 0 { 1.0 } else { -0.82 };
            let a_base = v_idx as f32 * std::f32::consts::FRAC_PI_2 + hashf(v_idx, v_seed) * 1.1 + drift;
            let vein_half_w = (0.035 + 0.025 * p.width).min(0.09);

            let mut spine_pts = [Vec3::ZERO; 6];
            for (si, sp) in spine_pts.iter_mut().enumerate() {
                let u = si as f32 / 5.0;
                let ang = a_base + (u - 0.5) * 1.35 + 0.28 * (time * 0.45 + u * 4.2 + v_idx as f32).sin();
                let rad_lim = glow_ragged_radius(ang, base_r, p.seed) * 0.78;
                let rr = rad_lim * (0.14 + 0.78 * u);
                *sp = vec3(p.pos.x + ang.cos() * rr, y_vein, p.pos.z + ang.sin() * rr);
            }

            let vb = fx_buf.room(18);
            for si in 0..6 {
                let u = si as f32 / 5.0;
                let tang = if si == 0 {
                    spine_pts[1] - spine_pts[0]
                } else if si == 5 {
                    spine_pts[5] - spine_pts[4]
                } else {
                    spine_pts[si + 1] - spine_pts[si - 1]
                };
                let t_n = vec3(tang.x, 0.0, tang.z).try_normalize().unwrap_or(Vec3::X);
                let side = vec3(-t_n.z, 0.0, t_n.x);
                let w = vein_half_w * (1.0 - (2.0 * u - 1.0).powi(2)).sqrt().max(0.22);
                let end_fade = (4.0 * u * (1.0 - u)).clamp(0.0, 1.0);
                fx_buf.vert(spine_pts[si] - side * w, rgb_vein_e, 0.0);
                fx_buf.vert(spine_pts[si], rgb_vein_c, 0.58 * end_fade);
                fx_buf.vert(spine_pts[si] + side * w, rgb_vein_e, 0.0);
            }
            for si in 0..5u16 {
                let r0 = vb + si * 3;
                let r1 = r0 + 3;
                fx_buf.i.extend_from_slice(&[
                    r0, r0 + 1, r1 + 1, r0, r1 + 1, r1,
                    r0 + 1, r0 + 2, r1 + 2, r0 + 1, r1 + 2, r1 + 1,
                ]);
            }
        }
    }

    // 5. Broken 5.0 m spit streak of diminishing ragged splashes + narrow wet soil rims.
    if let Some(st) = streak {
        let swell = glow_swell(time, st.seed);
        let rgb_sp = enc_fx(GLOW_COLOUR * (GLOW_SURFACE_RAD * 0.94 * hold * swell));
        let rgb_sp_e = enc_fx(GLOW_COLOUR * (GLOW_SURFACE_RAD * 0.70 * hold * swell));
        for sp in &st.splashes {
            const SSEG: usize = 8;
            let base_r = sp.width * 0.5;
            let rim_w = (GLOW_RIM_WIDTH * 0.65).min(base_r * 0.85);
            let rim_col = wet_rim_color(tile_color(sp.tile_x, sp.tile_y));
            let c_rim = vec3(sp.pos.x, sp.pos.y + 0.011, sp.pos.z);

            let mut rs = [0.0f32; SSEG];
            for (k, slot) in rs.iter_mut().enumerate() {
                let a = k as f32 / SSEG as f32 * std::f32::consts::TAU;
                *slot = glow_ragged_radius(a, base_r, sp.seed);
            }
            for k in 0..SSEG {
                let k1 = (k + 1) % SSEG;
                let a0 = k as f32 / SSEG as f32 * std::f32::consts::TAU;
                let a1 = k1 as f32 / SSEG as f32 * std::f32::consts::TAU;
                let p0 = c_rim + vec3(a0.cos() * (rs[k] + rim_w), 0.0, a0.sin() * (rs[k] + rim_w));
                let p1 = c_rim + vec3(a1.cos() * (rs[k1] + rim_w), 0.0, a1.sin() * (rs[k1] + rim_w));
                geo_lit.tri([c_rim, p1, p0], [Vec3::Y; 3], rim_col, [0.92, 1.0, 1.0], gfx::mat::HULL);
            }

            let c_sp = vec3(sp.pos.x, sp.pos.y + 0.016, sp.pos.z);
            let sb = fx_buf.room(1 + SSEG * 2);
            fx_buf.vert(c_sp, rgb_sp, 0.92);
            for &(rf, rgb, alpha) in &[(0.80f32, rgb_sp, 0.84f32), (1.06f32, rgb_sp_e, 0.0f32)] {
                for (k, &rk) in rs.iter().enumerate() {
                    let a = k as f32 / SSEG as f32 * std::f32::consts::TAU;
                    fx_buf.vert(c_sp + vec3(a.cos() * (rk * rf), 0.0, a.sin() * (rk * rf)), rgb, alpha);
                }
            }
            let s16 = SSEG as u16;
            for k in 0..s16 {
                let k1 = (k + 1) % s16;
                fx_buf.i.extend_from_slice(&[sb, sb + 1 + k1, sb + 1 + k]);
            }
            let r0 = sb + 1;
            let r1 = r0 + s16;
            for k in 0..s16 {
                let k1 = (k + 1) % s16;
                fx_buf.i.extend_from_slice(&[r0 + k, r0 + k1, r1 + k1, r0 + k, r1 + k1, r1 + k]);
            }
        }
    }
}

// ============================================================================
// Deterministic 24-lamp priority arbitration
// ============================================================================

fn valid_lamp(l: &gfx::Lamp) -> bool {
    l.pos.is_finite()
        && l.dir.is_finite()
        && l.strength.is_finite()
        && l.reach.is_finite()
        && l.strength > 0.0
        && l.reach > 0.0
}

/// Settled `Q71` hand-flare candidate carrying deterministic `(tile_x, tile_y)` and `entity_id`
/// tie-breakers for claiming the 4-way round horizontal shadow budget.
#[derive(Clone, Copy, Debug)]
pub struct HandFlareCandidate {
    pub lamp: gfx::Lamp,
    pub tile_coords: (i32, i32),
    pub entity_id: u32,
}

/// Settled `Q71` moving-lamp & shadow arbitration (`<= 24` lamps):
/// 1. Burning hand flares sorted by `(distance_squared(focus), tile_x, tile_y, entity_id)`;
///    the winning (nearest) point hand flare (`outer <= 0.0`) claims `round = Some(idx)`.
/// 2. Merged fire-group lamps (`<= 6`) — strictly unshadowed point lamps (never claim `round`).
/// 3. Glow pool/streak lamps (`<= 8`) — strictly unshadowed point lamps (never claim `round`).
/// 4. Flashlight cones fill remaining slots up to `24` (retaining all 4 cone shadow tiles when `round` is `None`).
pub fn arbitrate_lamps_q71(
    focus: Vec3,
    hand_flares: &[HandFlareCandidate],
    fire_lamps: &[gfx::Lamp],
    glow_lamps: &[gfx::Lamp],
    flashlights: &[FlashlightCandidate],
) -> ArbitratedLamps {
    let safe_focus = if focus.is_finite() { focus } else { Vec3::ZERO };
    let mut lamps = Vec::with_capacity(gfx::MAX_LAMPS);
    let mut round = None;

    // 1. Hand flares (highest priority; nearest point flare claims 4-way round shadows).
    let mut flare_ix: Vec<usize> = (0..hand_flares.len())
        .filter(|&i| valid_lamp(&hand_flares[i].lamp))
        .collect();
    flare_ix.sort_by(|&a, &b| {
        let ca = &hand_flares[a];
        let cb = &hand_flares[b];
        ca.lamp
            .pos
            .distance_squared(safe_focus)
            .total_cmp(&cb.lamp.pos.distance_squared(safe_focus))
            .then_with(|| ca.tile_coords.0.cmp(&cb.tile_coords.0))
            .then_with(|| ca.tile_coords.1.cmp(&cb.tile_coords.1))
            .then_with(|| ca.entity_id.cmp(&cb.entity_id))
            .then_with(|| a.cmp(&b))
    });
    for i in flare_ix {
        if lamps.len() >= gfx::MAX_LAMPS {
            break;
        }
        let l = hand_flares[i].lamp;
        if round.is_none() && l.outer <= 0.0 {
            round = Some(lamps.len());
        }
        lamps.push(l);
    }

    arbitrate_remaining_lamps(safe_focus, lamps, round, fire_lamps, glow_lamps, flashlights)
}

/// Arbitrates all candidate moving lamps into `<= gfx::MAX_LAMPS` (`24`) in strict priority order.
pub fn arbitrate_lamps(
    focus: Vec3,
    hand_flares: &[gfx::Lamp],
    fire_lamps: &[gfx::Lamp],
    glow_lamps: &[gfx::Lamp],
    flashlights: &[FlashlightCandidate],
) -> ArbitratedLamps {
    let cands: Vec<HandFlareCandidate> = hand_flares
        .iter()
        .enumerate()
        .map(|(i, &lamp)| HandFlareCandidate {
            lamp,
            tile_coords: (
                (lamp.pos.x / TILE).round() as i32,
                (lamp.pos.z / TILE).round() as i32,
            ),
            entity_id: i as u32,
        })
        .collect();
    arbitrate_lamps_q71(focus, &cands, fire_lamps, glow_lamps, flashlights)
}

fn arbitrate_remaining_lamps(
    focus: Vec3,
    mut lamps: Vec<gfx::Lamp>,
    round: Option<usize>,
    fire_lamps: &[gfx::Lamp],
    glow_lamps: &[gfx::Lamp],
    flashlights: &[FlashlightCandidate],
) -> ArbitratedLamps {

    // 2. Merged fire-group lamps (<= 6, nearest focus).
    let mut fire_ix: Vec<usize> = (0..fire_lamps.len()).filter(|&i| valid_lamp(&fire_lamps[i])).collect();
    fire_ix.sort_by(|&a, &b| {
        fire_lamps[a]
            .pos
            .distance_squared(focus)
            .total_cmp(&fire_lamps[b].pos.distance_squared(focus))
            .then_with(|| a.cmp(&b))
    });
    for i in fire_ix.into_iter().take(FIRE_MAX_LAMPS) {
        if lamps.len() >= gfx::MAX_LAMPS {
            break;
        }
        lamps.push(fire_lamps[i]);
    }

    // 3. Glow lamps (<= 8, nearest focus).
    let mut glow_ix: Vec<usize> = (0..glow_lamps.len()).filter(|&i| valid_lamp(&glow_lamps[i])).collect();
    glow_ix.sort_by(|&a, &b| {
        glow_lamps[a]
            .pos
            .distance_squared(focus)
            .total_cmp(&glow_lamps[b].pos.distance_squared(focus))
            .then_with(|| a.cmp(&b))
    });
    for i in glow_ix.into_iter().take(GLOW_MAX_LAMPS) {
        if lamps.len() >= gfx::MAX_LAMPS {
            break;
        }
        lamps.push(glow_lamps[i]);
    }

    // 4. Flashlight cones fill remaining slots up to MAX_LAMPS (24).
    let rem = gfx::MAX_LAMPS.saturating_sub(lamps.len());
    let mut active_flash_mask = 0u64;
    if rem > 0 && !flashlights.is_empty() {
        let mut fl_ix: Vec<usize> = (0..flashlights.len())
            .filter(|&i| valid_lamp(&flashlights[i].lamp))
            .collect();
        fl_ix.sort_by(|&a, &b| {
            let fa = &flashlights[a];
            let fb = &flashlights[b];
            // Selected soldier gets first claim when slots are tight.
            fb.selected
                .cmp(&fa.selected)
                .then_with(|| {
                    let da = (fa.lamp.pos.distance(focus) - if fa.was_active { FLASH_HYSTERESIS_M } else { 0.0 }).max(0.0);
                    let db = (fb.lamp.pos.distance(focus) - if fb.was_active { FLASH_HYSTERESIS_M } else { 0.0 }).max(0.0);
                    da.total_cmp(&db)
                })
                .then_with(|| fa.unit_idx.cmp(&fb.unit_idx))
        });
        for i in fl_ix.into_iter().take(rem) {
            let fc = &flashlights[i];
            if fc.unit_idx < 64 {
                active_flash_mask |= 1u64 << fc.unit_idx;
            }
            lamps.push(fc.lamp);
        }
    }

    ArbitratedLamps { lamps, round, active_flash_mask }
}

// ============================================================================
// High-level hooks called by `tactical::draw`
// ============================================================================

/// Builds all `G3_fire` and `G4_glow` meshes and lamps for one battle frame.
/// Fast-paths to empty output when underwater or neither `fire` nor `glow` is set.
pub fn build_battle_fx(
    b: &Battle,
    g: &Game,
    cam: &Camera3D,
    light: &gfx::Light,
    sky_lamp: Option<gfx::SkyLamp>,
    hand_lamps: &[gfx::Lamp],
) -> FxSceneOutput {
    let has_live_pools = !b.underwater && (!b.glow_pools.is_empty() || b.tiles.iter().any(|t| t.pool > 0));
    let has_live_fire = !b.underwater && b.tiles.iter().any(|t| t.fire > 0);
    if b.underwater || (g.dbg_fx & (FX_FIRE | FX_GLOW) == 0 && !has_live_pools && !has_live_fire) {
        return FxSceneOutput {
            lit: Vec::new(),
            glow_fx: Vec::new(),
            fire_fx: Vec::new(),
            fire_depth2: None,
            fire_lamps: Vec::new(),
            glow_lamps: Vec::new(),
        };
    }

    let fwd = (cam.target - cam.position).try_normalize().unwrap_or(Vec3::NEG_Z);
    let right = fwd.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
    let up = right.cross(fwd);
    let wind = tactical::battle_wind_dir(b);
    let heavy = tactical::battle_weather_heavy(b);

    let mut geo_lit = gfx::Geo::new();
    let mut glow_buf = FxBuf::default();
    let mut fire_buf = FxBuf::default();

    // G4_glow ground pools & wet rims first so rising fire/flare smoke layers cleanly over ground fluid.
    let (mut pools, streak) = debug_glow_layout(b, g.dbg_fx);
    if has_live_pools {
        for y in 0..TH {
            for x in 0..TW {
                let idx = (y * TW + x) as usize;
                let amt = b.tiles[idx].pool;
                if amt > 0 {
                    let seed = hash2_i32(x, y, 0x610A_BEEF);
                    let base_y = b.tiles[idx].h as f32 * 0.62;
                    let width = (0.75 + 0.35 * (amt.min(4) as f32)).min(1.90);
                    pools.push(GlowPool {
                        pos: vec3(x as f32 * TILE, base_y, y as f32 * TILE),
                        width,
                        seed,
                        tile_x: x,
                        tile_y: y,
                    });
                }
            }
        }
        for gp in &b.glow_pools {
            if gp.x >= 0 && gp.x < TW && gp.y >= 0 && gp.y < TH {
                let idx = (gp.y * TW + gp.x) as usize;
                if b.tiles[idx].pool == 0 {
                    let seed = hash2_i32(gp.x, gp.y, 0x610A_BEEF);
                    let base_y = b.tiles[idx].h as f32 * 0.62;
                    pools.push(GlowPool {
                        pos: vec3(gp.x as f32 * TILE, base_y, gp.y as f32 * TILE),
                        width: gp.radius_m.clamp(0.8, 2.4),
                        seed,
                        tile_x: gp.x,
                        tile_y: gp.y,
                    });
                }
            }
        }
    }
    let glow_lamps = if pools.is_empty() {
        Vec::new()
    } else {
        emit_glow_meshes(&mut geo_lit, &mut glow_buf, &pools, streak.as_ref(), b.time, light, |x, y| {
            tactical::tile_ground_color(b, x, y)
        });
        build_glow_lamps(&pools, streak.as_ref(), b.time, cam.target)
    } ;

    // G3_fire scorch, flames, darkening smoke, embers, and merged lamps.
    let mut fire_squares = debug_fire_squares(b, g.dbg_fx);
    if has_live_fire {
        for y in 0..TH {
            for x in 0..TW {
                let idx = (y * TW + x) as usize;
                if b.tiles[idx].fire > 0 && !fire_squares.iter().any(|fs| fs.x == x && fs.y == y) {
                    fire_squares.push(FireSquare {
                        x,
                        y,
                        base_y: b.tiles[idx].h as f32 * 0.62,
                        tree_h: tree_height_at(b, x, y),
                        seed: hash2_i32(x, y, 0xF12E_117E),
                    });
                }
            }
        }
    }
    let (fire_lamps, fire_depth2) = if fire_squares.is_empty() {
        (Vec::new(), None)
    } else {
        emit_fire_scorch(&mut geo_lit, &fire_squares);
        let groups = cluster_fire_squares(&fire_squares);
        let centroid = groups.iter().fold(Vec3::ZERO, |acc, grp| acc + grp.centre) / (groups.len().max(1) as f32);
        let mut prims = Vec::new();
        collect_fire_prims(
            &mut prims,
            &groups,
            b.time,
            cam.position,
            right,
            up,
            wind,
            heavy,
            light,
            sky_lamp,
            hand_lamps,
        );
        emit_sorted_fire_prims(&mut fire_buf, prims);
        (build_fire_lamps(&groups, b.time, cam.target), Some(centroid.distance_squared(cam.position)))
    };

    FxSceneOutput {
        lit: geo_lit.finish(),
        glow_fx: glow_buf.finish(),
        fire_fx: fire_buf.finish(),
        fire_depth2,
        fire_lamps,
        glow_lamps,
    }
}

/// Arbitrates battle flashlights, hand flares, fire lamps, and Glow lamps for `tactical::draw`,
/// maintaining the drawing-only `1.5 m` panning hysteresis mask across frames.
pub fn arbitrate_battle_lamps(
    b: &mut Battle,
    focus: Vec3,
    flashlight_lamps: &[(usize, gfx::Lamp)],
    hand_flares: &[gfx::Lamp],
    fire_lamps: &[gfx::Lamp],
    glow_lamps: &[gfx::Lamp],
) -> (Vec<gfx::Lamp>, Option<usize>) {
    if b.lamp_dark == 0 {
        b.active_flash_mask = 0;
    }
    let prev = b.active_flash_mask;
    let cands: Vec<FlashlightCandidate> = flashlight_lamps
        .iter()
        .map(|&(unit_idx, lamp)| FlashlightCandidate {
            lamp,
            unit_idx,
            selected: unit_idx == b.selected,
            was_active: unit_idx < 64 && (prev & (1u64 << unit_idx)) != 0,
        })
        .collect();
    let res = arbitrate_lamps(focus, hand_flares, fire_lamps, glow_lamps, &cands);
    b.active_flash_mask = res.active_flash_mask;
    (res.lamps, res.round)
}

/// Settled `Q71` battle-frame lamp arbitration accepting full `HandFlareCandidate` metadata.
pub fn arbitrate_battle_lamps_q71(
    b: &mut Battle,
    focus: Vec3,
    flashlight_lamps: &[(usize, gfx::Lamp)],
    hand_flares: &[HandFlareCandidate],
    fire_lamps: &[gfx::Lamp],
    glow_lamps: &[gfx::Lamp],
) -> (Vec<gfx::Lamp>, Option<usize>) {
    if b.lamp_dark == 0 {
        b.active_flash_mask = 0;
    }
    let prev = b.active_flash_mask;
    let cands: Vec<FlashlightCandidate> = flashlight_lamps
        .iter()
        .map(|&(unit_idx, lamp)| FlashlightCandidate {
            lamp,
            unit_idx,
            selected: unit_idx == b.selected,
            was_active: unit_idx < 64 && (prev & (1u64 << unit_idx)) != 0,
        })
        .collect();
    let res = arbitrate_lamps_q71(focus, hand_flares, fire_lamps, glow_lamps, &cands);
    b.active_flash_mask = res.active_flash_mask;
    (res.lamps, res.round)
}

// ============================================================================
// Unit tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn sq(x: i32, y: i32) -> FireSquare {
        FireSquare { x, y, base_y: 0.0, tree_h: None, seed: hash2_i32(x, y, 17) }
    }

    #[test]
    fn connected_fire_squares_merge_and_cap_at_six_lamps() {
        // 3x3 burning patch at (9..=11, 16..=18) plus one isolated tree at (14, 19).
        let mut squares = Vec::new();
        for y in 16..=18 {
            for x in 9..=11 {
                squares.push(sq(x, y));
            }
        }
        squares.push(FireSquare { x: 14, y: 19, base_y: 0.0, tree_h: Some(2.2), seed: 99 });

        let groups = cluster_fire_squares(&squares);
        assert_eq!(groups.len(), 2, "3x3 patch + 1 isolated tree must form 2 groups");
        let patch = groups.iter().find(|g| g.squares.len() == 9).expect("9-tile group");
        let tree = groups.iter().find(|g| g.squares.len() == 1).expect("1-tile group");
        assert!((patch.centre.x - 10.0 * TILE).abs() < 1e-4);
        assert!((patch.centre.z - 17.0 * TILE).abs() < 1e-4);
        assert_eq!(fire_cluster_scale(patch.squares.len()), 1.75);
        assert_eq!(fire_cluster_scale(tree.squares.len()), 1.0);

        // Now place 9 separated fire clusters (>= 2 tiles apart) and verify <= 6 nearest focus survive.
        let mut many_sq = Vec::new();
        for i in 0..9 {
            let x = (i % 3) * 4 + 2;
            let y = (i / 3) * 4 + 2;
            many_sq.push(sq(x, y));
        }
        let many_groups = cluster_fire_squares(&many_sq);
        assert_eq!(many_groups.len(), 9);
        let focus = vec3(2.0 * TILE, 0.0, 2.0 * TILE);
        let lamps = build_fire_lamps(&many_groups, 1.5, focus);
        assert_eq!(lamps.len(), FIRE_MAX_LAMPS);
        assert!(lamps.len() <= 6);

        // Verify the farthest cluster (10, 10) was dropped while the closest cluster (2, 2) was kept.
        let near_center = vec3(2.0 * TILE, FIRE_LIGHT_UP, 2.0 * TILE);
        let far_center = vec3(10.0 * TILE, FIRE_LIGHT_UP, 10.0 * TILE);
        assert!(lamps.iter().any(|l| (l.pos - near_center).length() <= FIRE_WANDER + 1e-3));
        assert!(!lamps.iter().any(|l| (l.pos - far_center).length() <= FIRE_WANDER + 1e-3));
    }

    #[test]
    fn glow_lamps_cap_at_eight_while_all_pool_surfaces_draw() {
        let mut pools = Vec::new();
        for i in 0..11 {
            pools.push(GlowPool {
                pos: vec3(i as f32 * 3.0, 0.0, 0.0),
                width: 0.8 + (i % 3) as f32 * 0.8,
                tile_x: (i % TW as usize) as i32,
                tile_y: 5,
                seed: 1000 + i as u32,
            });
        }
        let focus = vec3(1.0, 0.0, 0.0);
        let lamps = build_glow_lamps(&pools, None, 0.0, focus);
        assert_eq!(lamps.len(), GLOW_MAX_LAMPS);
        assert!(lamps.len() <= 8);
        // Nearest 8 pools have x in 0..=21; x = 24, 27, 30 must be excluded from lamps.
        for l in &lamps {
            assert!(l.pos.x <= 21.0 + 1e-4);
        }

        // Verify surface mesh generation preserves all 11 pools (no pool surface dropped).
        let look = gfx::state_look(crate::sky::SkyState::Night, 0.2);
        let light = gfx::Light::new(vec3(0.2, 0.9, 0.1), look, Vec3::splat(0.12));

        let mut geo_8 = gfx::Geo::new();
        let mut fx_8 = FxBuf::default();
        emit_glow_meshes(&mut geo_8, &mut fx_8, &pools[..8], None, 0.5, &light, |_, _| Color::new(0.35, 0.42, 0.22, 1.0));
        let v_8: usize = fx_8.finish().iter().map(|m| m.vertices.len()).sum();

        let mut geo_11 = gfx::Geo::new();
        let mut fx_11 = FxBuf::default();
        emit_glow_meshes(&mut geo_11, &mut fx_11, &pools, None, 0.5, &light, |_, _| Color::new(0.35, 0.42, 0.22, 1.0));
        let v_11: usize = fx_11.finish().iter().map(|m| m.vertices.len()).sum();
        let lit_11: usize = geo_11.finish().iter().map(|m| m.vertices.len()).sum();

        assert_eq!(v_11 * 8, v_8 * 11, "all 11 pool surfaces must draw even when lamps cap at 8");
        assert_eq!(lit_11, 11 * 24 * 3, "all 11 wet soil rims must draw in sm.lit");
    }

    #[test]
    fn arbitrate_24_lamps_enforces_priority_round_shadow_and_hysteresis() {
        let focus = Vec3::ZERO;
        // 3 hand flares: index 1 is closest to focus (distance 2 m) and must own `round`.
        let flares = vec![
            gfx::Lamp::point(vec3(9.0, 0.8, 0.0), Vec3::X, 5.0, 14.0),
            gfx::Lamp::point(vec3(2.0, 0.8, 0.0), Vec3::X, 6.0, 14.0),
            gfx::Lamp::point(vec3(6.0, 0.8, 0.0), Vec3::X, 5.5, 14.0),
        ];
        // 7 fire candidates (farther than flashlights, yet higher priority; capped to 6).
        let fires: Vec<gfx::Lamp> = (0..7)
            .map(|i| gfx::Lamp::point(vec3(30.0 + i as f32, 1.2, 0.0), FIRE_COLOUR, 4.0, 16.0))
            .collect();
        // 9 Glow candidates (also farther than flashlights; capped to 8).
        let glows: Vec<gfx::Lamp> = (0..9)
            .map(|i| gfx::Lamp::point(vec3(40.0 + i as f32, 0.35, 0.0), GLOW_COLOUR, 0.2, 4.8))
            .collect();

        // 12 flashlights competing for the remaining 24 - (3 + 6 + 8) = 7 slots.
        let cone = |x: f32| gfx::Lamp::cone(vec3(x, 1.2, 0.0), Vec3::Z, Vec3::ONE, 1.0, 32.0, 0.15, 0.35);
        let mut flashlights = Vec::new();
        for i in 0..10 {
            flashlights.push(FlashlightCandidate {
                lamp: cone(1.0 + i as f32), // distances 1..=10 m
                unit_idx: i,
                selected: false,
                was_active: false,
            });
        }
        // Unit 10 is selected at 25 m -> must beat closer unselected flashlights.
        flashlights.push(FlashlightCandidate {
            lamp: cone(25.0),
            unit_idx: 10,
            selected: true,
            was_active: false,
        });
        // Unit 11 was active last frame at 6.8 m -> effective distance 5.3 m (< unit 5 at 6.0 m!).
        flashlights.push(FlashlightCandidate {
            lamp: cone(6.8),
            unit_idx: 11,
            selected: false,
            was_active: true,
        });

        let arb = arbitrate_lamps(focus, &flares, &fires, &glows, &flashlights);
        assert_eq!(arb.lamps.len(), gfx::MAX_LAMPS);
        assert_eq!(arb.round, Some(0), "nearest hand flare must sit at arb.round");
        assert!((arb.lamps[0].pos.x - 2.0).abs() < 1e-5, "round index must track the nearest hand flare");

        // Count retained lamps by class colour/cone.
        let n_flares = arb.lamps.iter().filter(|l| l.outer <= 0.0 && l.colour == Vec3::X).count();
        let n_fires = arb.lamps.iter().filter(|l| l.outer <= 0.0 && l.colour == FIRE_COLOUR).count();
        let n_glows = arb.lamps.iter().filter(|l| l.outer <= 0.0 && l.colour == GLOW_COLOUR).count();
        let n_cones = arb.lamps.iter().filter(|l| l.outer > 0.0).count();
        assert_eq!(n_flares, 3);
        assert_eq!(n_fires, 6);
        assert_eq!(n_glows, 8);
        assert_eq!(n_cones, 7);

        // Selected unit 10 and hysteresis-boosted unit 11 (5.3 m < 6.0 m) must be in the 7 active cones,
        // displacing unit 5 (at 6.0 m).
        assert_ne!(arb.active_flash_mask & (1u64 << 10), 0, "selected soldier flashlight must survive");
        assert_ne!(arb.active_flash_mask & (1u64 << 11), 0, "1.5 m hysteresis flashlight must survive");
        assert_eq!(arb.active_flash_mask & (1u64 << 5), 0, "6.0 m inactive beam must lose to 6.8 m active beam");
    }

    #[test]
    fn physical_falloff_calibration_matches_fire_and_glow_ground_targets() {
        // 1. Fire lamp: flat white ground 3.0 m horizontally away receives 6.0 / 35.0.
        let fire_s = fire_base_strength();
        let fire_lamp = gfx::Lamp::point(vec3(0.0, FIRE_LIGHT_UP, 0.0), FIRE_COLOUR, fire_s, FIRE_REACH);
        let d_fire = (FIRE_GROUND_AT * FIRE_GROUND_AT + FIRE_LIGHT_UP * FIRE_LIGHT_UP).sqrt();
        let cos_fire = FIRE_LIGHT_UP / d_fire;
        let ground_fire = fire_lamp.strength * fire_lamp.falloff(d_fire, 0.0) * cos_fire;
        assert!(
            (ground_fire - FIRE_GROUND).abs() < 1e-5,
            "fire ground illuminance at 3.0 m was {}, expected {}",
            ground_fire,
            FIRE_GROUND
        );

        // 2. Glow pool lamps: flat white ground 1.0 m outside each pool's rim receives 1.2 / 35.0.
        for width in GLOW_DEBUG_WIDTHS {
            let reach = glow_pool_reach(width);
            assert!((reach - (3.0 * width).min(6.0)).abs() < 1e-6);
            let s = glow_pool_strength(width);
            let lamp = gfx::Lamp::point(vec3(0.0, GLOW_LIGHT_UP, 0.0), GLOW_COLOUR, s, reach);
            let horiz = width * 0.5 + GLOW_GROUND_OUTSIDE;
            let d = (horiz * horiz + GLOW_LIGHT_UP * GLOW_LIGHT_UP).sqrt();
            let cos_inc = GLOW_LIGHT_UP / d;
            let ground_glow = lamp.strength * lamp.falloff(d, 0.0) * cos_inc;
            assert!(
                (ground_glow - GLOW_GROUND).abs() < 1e-5,
                "Glow pool {} m ground illuminance 1 m outside edge was {}, expected {}",
                width,
                ground_glow,
                GLOW_GROUND
            );
        }
    }

    #[test]
    fn flicker_swell_wander_and_vertex_budget_stay_within_bounds() {
        let mut f_min = f32::MAX;
        let mut f_max = f32::MIN;
        for step in 0..1000 {
            let t = step as f32 * 0.017;
            let f = fire_flicker(t, 0xABCD_1234);
            assert!((1.0 - FIRE_FLICKER - 1e-5..=1.0 + FIRE_FLICKER + 1e-5).contains(&f));
            f_min = f_min.min(f);
            f_max = f_max.max(f);

            let w = fire_wander(t, 0xABCD_1234);
            assert_eq!(w.y, 0.0);
            assert!(w.length() <= FIRE_WANDER + 1e-5);
        }
        assert!(f_max - f_min > 0.22, "fire flicker must vary smoothly across its 3..7 Hz band");

        let mut s_min = f32::MAX;
        let mut s_max = f32::MIN;
        for step in 0..400 {
            let t = step as f32 * 0.01;
            let s = glow_swell(t, 77);
            assert!((1.0 - GLOW_SWELL - 1e-5..=1.0 + GLOW_SWELL + 1e-5).contains(&s));
            assert!((s - glow_swell(t + GLOW_SWELL_SECS, 77)).abs() < 1e-5);
            s_min = s_min.min(s);
            s_max = s_max.max(s);
        }
        assert!((s_min - (1.0 - GLOW_SWELL)).abs() < 1e-3);
        assert!((s_max - (1.0 + GLOW_SWELL)).abs() < 1e-3);

        // Combined vertex budget check for full `--fx glow,fire` scene in rain (< 3,500 vertices).
        let mut fire_sqs = Vec::new();
        for y in 16..=18 {
            for x in 9..=11 {
                fire_sqs.push(sq(x, y));
            }
        }
        fire_sqs.push(FireSquare { x: 14, y: 19, base_y: 0.0, tree_h: Some(2.6), seed: 42 });
        let groups = cluster_fire_squares(&fire_sqs);
        let pools: Vec<GlowPool> = GLOW_DEBUG_WIDTHS
            .iter()
            .enumerate()
            .map(|(i, &w)| GlowPool {
                pos: vec3(20.0 + i as f32 * 4.0, 0.0, 20.0),
                width: w,
                tile_x: 12 + i as i32,
                tile_y: 12,
                seed: 500 + i as u32,
            })
            .collect();
        let splashes: Vec<GlowSplash> = (0..GLOW_STREAK_SPLASHES)
            .map(|i| GlowSplash {
                pos: vec3(28.0 + i as f32 * 0.45, 0.0, 20.0),
                width: 0.40 - i as f32 * 0.025,
                tile_x: 14,
                tile_y: 12,
                seed: 900 + i,
            })
            .collect();
        let streak = GlowStreak { splashes, lamp_pos: vec3(29.0, 0.0, 20.0), seed: 999 };

        let mut look = gfx::state_look(crate::sky::SkyState::Night, 0.1);
        look.haze = 0.003;
        let mut light = gfx::Light::new(vec3(0.2, 0.9, 0.1), look, Vec3::splat(0.12));
        light.wet = 1.0;
        light.rain = 1.0;

        let mut geo_lit = gfx::Geo::new();
        let mut fx_buf = FxBuf::default();
        emit_glow_meshes(&mut geo_lit, &mut fx_buf, &pools, Some(&streak), 1.2, &light, |_, _| {
            Color::new(0.35, 0.42, 0.22, 1.0)
        });
        emit_fire_scorch(&mut geo_lit, &fire_sqs);
        let mut prims = Vec::new();
        collect_fire_prims(
            &mut prims,
            &groups,
            1.2,
            vec3(70.0, 55.0, 75.0),
            vec3(0.75, 0.0, -0.66),
            vec3(-0.35, 0.85, -0.40),
            vec3(0.8, 0.0, 0.6),
            true,
            &light,
            None,
            &[],
        );
        emit_sorted_fire_prims(&mut fx_buf, prims);

        let total_verts: usize = geo_lit.finish().iter().map(|m| m.vertices.len()).sum::<usize>()
            + fx_buf.finish().iter().map(|m| m.vertices.len()).sum::<usize>();
        assert!(
            total_verts < 3_500,
            "combined --fx fire,glow vertex count {} exceeded 3,500 budget",
            total_verts
        );
    }

    fn sample_battle(underwater: bool) -> Battle {
        let mut tiles: Vec<tactical::Tile> = (0..TW * TH)
            .map(|_| tactical::Tile {
                h: 0,
                kind: 0,
                obstacle: 0,
                obstacle_hp: 0,
                smoke: 0,
                fire: 0,
                pool: 0,
                scorched: false,
                visible: true,
                explored: true,
            })
            .collect();
        // Place one broadleaf tree near the fire patch at (13, 18) and one farther at (16, 8).
        tiles[tile_idx(13, 18)].obstacle = 2;
        tiles[tile_idx(16, 8)].obstacle = 2;
        let mission = crate::MissionSpec {
            name: "TEST".into(),
            lat: 40.0,
            lon: -105.0,
            underwater,
            raid: false,
            biome: 0,
            aliens: vec![],
            tier: 1,
            site: None,
            reward: 0,
            final_mission: false,
            month: crate::data::Month::Jun,
            minute_of_day: 720,
            kind: crate::data::MissionKind::Normal,
            gravity: crate::data::EARTH_GRAVITY,
        };
        Battle {
            dice: crate::dice::Dice::from_seed(7),
            fx: crate::data::Rng::new(1),
            tiles,
            units: Vec::new(),
            selected: 0,
            mode: tactical::ShotMode::Snap,
            phase: tactical::Phase::Player,
            turn: 1,
            hover: (0, 0),
            cam_yaw: 0.72,
            cam_zoom: 0.62,
            cam_pan: Vec2::ZERO,
            effects: Vec::new(),
            log: Vec::new(),
            mission,
            underwater,
            biome: 0,
            weather: 0,
            weather_desc: String::new(),
            sun_dir: Vec3::Y,
            sun_col: Color::new(1.0, 1.0, 1.0, 1.0),
            ambient: 0.3,
            fog_col: Color::new(1.0, 1.0, 1.0, 1.0),
            time: 1.0,
            alien_timer: 0.0,
            alien_step: 0,
            end_timer: 0.0,
            shots_fired: 0,
            hits: 0,
            reaction_shots: 0,
            pending_reaction: None,
            lmb_press: 0.0,
            rmb_press: 0.0,
            input_armed: false,
            hud_health: false,
            hud_ammo: false,
            hud_objective: false,
            selftest: false,
            target_alien: None,
            show_help: false,
            last_click: 0.0,
            move_tiles: Vec::new(),
            screen_flash: 0.0,
            victory_applied: false,
            end_turn_clicked: false,
            fire_clicked: false,
            reload_clicked: false,
            kneel_clicked: false,
            grenade_clicked: false,
            smoke_clicked: false,
            medkit_clicked: false,
            melee_clicked: false,
            inventory_open: false,
            inventory_selected_slot: 0,
            inventory_clicked: false,
            view_level: 2,
            psi_open: false,
            psi_target: None,
            probed_alien: None,
            lvl_up_clicked: false,
            lvl_down_clicked: false,
            psi_clicked: false,
            uw_audio_timer: 0.0,
            gfx_ready: false,
            dbg_view: 0,
            lamp_dark: 0,
            lamp_bright: 0,
            active_flash_mask: 0,
            incidents: Vec::new(),
            withdrawn: false,
            withdraw_armed: false,
            active_hand_flares: Vec::new(),
            active_sky_flare_turns: 0,
            glow_pools: Vec::new(),
            suppress_landing_craft: false,
            mission_goal: crate::signposts::MissionGoal::EliminateAll,
            civilians_saved: 0,
            scripted_goal_done: false,
            lunar_turns_at_core: 0,
            bond_table: crate::stories_and_agent::BondTable::default(),
            shieldings: Vec::new(),
            footprints: crate::stories_and_agent::FootprintTracker::default(),
            breached_tiles: Vec::new(),
            split_vote_armed: false,
            weather_sight_rules_enabled: false,
            sky_flare_zones: Vec::new(),
            armed_trip_mines: Vec::new(),
            husk_nodes: Vec::new(),
        }
    }

    #[test]
    fn debug_layouts_zero_when_off_or_underwater_and_valid_on_surface() {
        let surf = sample_battle(false);
        assert!(debug_fire_squares(&surf, 0).is_empty(), "dbg_fx == 0 must emit no fire");
        assert!(debug_glow_layout(&surf, 0).0.is_empty(), "dbg_fx == 0 must emit no Glow pools");

        let sea = sample_battle(true);
        assert!(debug_fire_squares(&sea, FX_FIRE | FX_GLOW).is_empty(), "underwater must emit no fire");
        assert!(debug_glow_layout(&sea, FX_FIRE | FX_GLOW).0.is_empty(), "underwater must emit no Glow");

        // Surface `--fx fire`: 3x3 patch 5 squares from (13, 13) + nearest tree (13, 18).
        let fires = debug_fire_squares(&surf, FX_FIRE);
        assert_eq!(fires.len(), 10);
        let dist_from_mid = ((FIRE_DEBUG_DX * FIRE_DEBUG_DX + FIRE_DEBUG_DY * FIRE_DEBUG_DY) as f32).sqrt();
        assert!((dist_from_mid - 5.0).abs() < 1e-5, "3x3 fire patch must sit 5 squares from map middle");
        let ignited_tree = fires.iter().find(|s| s.tree_h.is_some()).expect("nearest tree ignited");
        assert_eq!((ignited_tree.x, ignited_tree.y), (13, 18));
        assert!(ignited_tree.tree_h.unwrap() > 1.5);

        // Surface `--fx glow`: 3 pools (0.8 m, 1.6 m, 2.4 m) + 5 m spit streak of diminishing splashes.
        let (pools, streak) = debug_glow_layout(&surf, FX_GLOW);
        assert_eq!(pools.len(), 3);
        assert_eq!(pools.iter().map(|p| p.width).collect::<Vec<_>>(), vec![0.8, 1.6, 2.4]);
        let st = streak.expect("5 m spit streak");
        assert_eq!(st.splashes.len(), GLOW_STREAK_SPLASHES as usize);
        assert!(st.splashes.first().unwrap().width > st.splashes.last().unwrap().width);
    }

    #[test]
    fn carbon_night_saturation_and_per_battle_hysteresis_isolation() {
        let ex_night = 22.0f32;
        let fire_core_exp = FIRE_RAD_CORE * FIRE_NIGHT_HOLD * ex_night;
        let fire_orange_b_exp = 0.06 * FIRE_RAD_ORANGE * FIRE_NIGHT_HOLD * ex_night;
        let glow_max_exp = GLOW_COLOUR.y * GLOW_SURFACE_RAD * GLOW_NIGHT_HOLD * ex_night;
        assert!(fire_core_exp > 4.0, "fire core must blow out white with bloom at night: {fire_core_exp}");
        assert!(fire_orange_b_exp < 0.15, "fire orange blue channel must not clip white at night: {fire_orange_b_exp}");
        assert!(glow_max_exp < 1.0, "Glow pool surface must stay vivid yellow-green below white clip: {glow_max_exp}");

        let focus = vec3(20.0, 0.0, 20.0);
        let mk_cone = |x: f32| gfx::Lamp::cone(vec3(x, 1.2, 20.0), Vec3::Z, Vec3::ONE, 0.1, 18.0, 10.0, 24.0);
        let flares = vec![gfx::Lamp::point(focus, Vec3::ONE, 1.0, 14.0); 3];
        let fires = vec![gfx::Lamp::point(focus, FIRE_COLOUR, 1.0, 16.0); 6];
        let glows = vec![gfx::Lamp::point(focus, GLOW_COLOUR, 1.0, 6.0); 8];
        let mut cands_a = Vec::new();
        for u in 0..6usize {
            cands_a.push(FlashlightCandidate { lamp: mk_cone(20.0 + u as f32 * 0.5), unit_idx: u, selected: u == 0, was_active: false });
        }
        cands_a.push(FlashlightCandidate { lamp: mk_cone(28.0), unit_idx: 7, selected: false, was_active: true });
        cands_a.push(FlashlightCandidate { lamp: mk_cone(27.2), unit_idx: 8, selected: false, was_active: false });
        let res_with_hyst = arbitrate_lamps(focus, &flares, &fires, &glows, &cands_a);
        assert_ne!(res_with_hyst.active_flash_mask & (1u64 << 7), 0);
        cands_a[6].was_active = false;
        let res_fresh_battle = arbitrate_lamps(focus, &flares, &fires, &glows, &cands_a);
        assert_ne!(res_fresh_battle.active_flash_mask & (1u64 << 8), 0);
    }

    #[test]
    fn q71_nearest_hand_flare_claims_round_and_tie_breaks_by_tile_and_entity_id() {
        let focus = vec3(10.0, 0.0, 10.0);
        let c_hi = HandFlareCandidate {
            lamp: gfx::Lamp::point(vec3(14.0, 0.4, 10.0), vec3(1.0, 0.3, 0.2), 2.0, 14.0),
            tile_coords: (7, 5),
            entity_id: 42,
        };
        let c_lo = HandFlareCandidate {
            lamp: gfx::Lamp::point(vec3(14.0, 0.4, 10.0), vec3(0.9, 0.4, 0.2), 2.0, 14.0),
            tile_coords: (7, 5),
            entity_id: 7,
        };
        let r1 = arbitrate_lamps_q71(focus, &[c_hi, c_lo], &[], &[], &[]);
        let r2 = arbitrate_lamps_q71(focus, &[c_lo, c_hi], &[], &[], &[]);
        assert_eq!(r1.round, Some(0));
        assert_eq!(r2.round, Some(0));
        assert_eq!(r1.lamps[0].colour, c_lo.lamp.colour);
        assert_eq!(r2.lamps[0].colour, c_lo.lamp.colour);
    }

    #[test]
    fn q71_fire_and_glow_never_claim_round_and_nan_lamps_are_filtered() {
        let fire: Vec<gfx::Lamp> = (0..6)
            .map(|i| gfx::Lamp::point(vec3(i as f32 * 2.0, 1.0, 0.0), vec3(1.0, 0.5, 0.2), 1.5, 16.0))
            .collect();
        let glow: Vec<gfx::Lamp> = (0..8)
            .map(|i| gfx::Lamp::point(vec3(i as f32 * 2.0, 0.3, 4.0), vec3(0.7, 0.9, 0.1), 0.9, 6.0))
            .collect();
        let nan_flare = HandFlareCandidate {
            lamp: gfx::Lamp::point(vec3(f32::NAN, 0.4, 0.0), vec3(1.0, 0.2, 0.1), 2.0, 14.0),
            tile_coords: (0, 0),
            entity_id: 1,
        };
        let arb = arbitrate_lamps_q71(Vec3::ZERO, &[nan_flare], &fire, &glow, &[]);
        assert_eq!(arb.round, None, "fire and glow point lamps must remain strictly unshadowed");
        assert_eq!(arb.lamps.len(), 14);
    }
}
