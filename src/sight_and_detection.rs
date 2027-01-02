//! Wave 33: Night/weather/moon sight clamping, overwatch sight policy,
//! dogfight return-fire accuracy fix, underwater starting armour, and complete
//! salvage sell-price coverage.

use crate::tactical::{FIRE_STEADY_SQUARES, HAND_FLARE_STEADY_SQUARES};

/// Base clear-daylight sight radius in grid squares (24 m on the 2 m grid).
pub const SIGHT_CLEAR_DAY_SQ: i32 = 12;
/// Light precipitation (rain/snow/dust) sight ceiling in grid squares.
pub const SIGHT_LIGHT_PRECIP_SQ: i32 = 10;
/// Heavy storm (rain storm/blizzard/dust storm) sight ceiling in grid squares.
pub const SIGHT_HEAVY_STORM_SQ: i32 = 7;
/// Unlit sight radius at night, underwater, or on the Moon in grid squares.
pub const SIGHT_UNLIT_SQ: i32 = 6;
/// Unlit sight radius during a heavy storm (`17..=19`).
pub const SIGHT_UNLIT_STORM_SQ: i32 = 5;
/// Active sky-flare illumination radius in grid squares.
pub const SKY_FLARE_SIGHT_RADIUS_SQ: i32 = 13;

/// Computes the effective sight radius in grid squares for a unit looking at a tile.
///
/// - Daylight on Earth surface (`sun_elev_deg >= -2.0 && !underwater && !is_moon`):
///   `12` clear, `10` light precip (`1 | 2 | 3`), `7` heavy storm (`17 | 18 | 19`).
/// - Night (`sun_elev_deg < -2.0`), `underwater`, or `is_moon`:
///   `6` unlit (`5` in heavy storm `17..=19`); when `target_lit` is true, sight
///   restores up to the weather-clamped daylight ceiling.
/// - `sight_bonus` (e.g. Ranger `+2`) is always added on top.
pub fn effective_sight_radius_sq(
    sun_elev_deg: f32,
    weather_code: u8,
    underwater: bool,
    is_moon: bool,
    target_lit: bool,
    sight_bonus: i32,
) -> i32 {
    let day_ceiling = match weather_code {
        1..=3 => SIGHT_LIGHT_PRECIP_SQ,
        17..=19 => SIGHT_HEAVY_STORM_SQ,
        _ => SIGHT_CLEAR_DAY_SQ,
    };
    let is_dark = underwater || is_moon || sun_elev_deg < -2.0;
    let base = if is_dark {
        if target_lit {
            day_ceiling
        } else if matches!(weather_code, 17..=19) {
            SIGHT_UNLIT_STORM_SQ
        } else {
            SIGHT_UNLIT_SQ
        }
    } else {
        day_ceiling
    };
    (base + sight_bonus).max(1)
}

/// Returns `true` when `(tx, ty)` is illuminated enough to restore night/dark sight.
#[allow(clippy::too_many_arguments)]
pub fn is_square_illuminated_for_sight(
    tx: i32,
    ty: i32,
    hand_flares: &[(i32, i32, u8)],
    sky_flares: &[crate::ordnance_and_cores::SkyFlareZone],
    legacy_sky_flare_turns: u8,
    tile_has_fire: impl Fn(i32, i32) -> bool,
    pylon_or_core_lit: bool,
    flashlight_sources: &[(f32, f32, f32)],
) -> bool {
    if pylon_or_core_lit || legacy_sky_flare_turns > 0 {
        return true;
    }
    if crate::ordnance_and_cores::is_lit_by_sky_flares(sky_flares, tx, ty) {
        return true;
    }
    let hf_r2 = HAND_FLARE_STEADY_SQUARES * HAND_FLARE_STEADY_SQUARES;
    for &(fx, fy, turns) in hand_flares {
        if turns > 0 {
            let dx = tx - fx;
            let dy = ty - fy;
            if dx * dx + dy * dy <= hf_r2 {
                return true;
            }
        }
    }
    let fire_r = FIRE_STEADY_SQUARES;
    let fire_r2 = fire_r * fire_r;
    for dy in -fire_r..=fire_r {
        for dx in -fire_r..=fire_r {
            if dx * dx + dy * dy <= fire_r2 && tile_has_fire(tx + dx, ty + dy) {
                return true;
            }
        }
    }
    // Weapon-mounted flashlight close spill (<= 3 sq) or forward beam (<= 11 sq, ~35 deg half-cone).
    let tx_f = tx as f32;
    let ty_f = ty as f32;
    let beam_cos = 35.0_f32.to_radians().cos();
    for &(sx, sy, facing) in flashlight_sources {
        let dx = tx_f - sx;
        let dy = ty_f - sy;
        let d2 = dx * dx + dy * dy;
        if d2 <= 9.0 {
            return true;
        }
        if d2 <= 121.0 {
            let dist = d2.sqrt();
            let (fx, fy) = crate::tactical::facing_forward(facing);
            let dot = (dx * fx + dy * fy) / dist;
            if dot >= beam_cos {
                return true;
            }
        }
    }
    false
}

/// Returns `true` when `mover_pos` is inside `watcher_pos`'s effective sight radius.
pub fn overwatch_within_effective_sight(
    watcher_pos: (i32, i32),
    mover_pos: (i32, i32),
    eff_radius_sq: i32,
) -> bool {
    let dx = mover_pos.0 - watcher_pos.0;
    let dy = mover_pos.1 - watcher_pos.1;
    let r = eff_radius_sq.max(0);
    dx * dx + dy * dy <= r * r
}

/// Fixed UFO return-fire hit check: `roll_0_to_100 < ufo_weapon_accuracy.clamp(5, 95)`.
/// Replaces the inverted `roll > 40` constant check in `src/dogfight.rs`.
pub fn resolve_ufo_return_fire_hit(roll_0_to_100: i32, ufo_weapon_accuracy: i32) -> bool {
    let acc = ufo_weapon_accuracy.clamp(5, 95);
    roll_0_to_100 < acc
}

/// Default starting armour index for a new campaign soldier:
/// `3` (`DIVE RIG`) for underwater campaigns, `0` (`COMBAT UNIFORM`) on land.
pub fn starting_armor_for_campaign(underwater: bool) -> usize {
    if underwater { 3 } else { 0 }
}

/// Complete salvage sell price table covering cores, new ordnance, tactical tools,
/// manufactured armours, refugee harnesses, cored/cav/pressure gear, and corpses.
/// Returns `None` only for genuinely unpriced unknown names.
pub fn complete_salvage_sell_price(name: &str) -> Option<i64> {
    match name {
        // Intact machine cores & new Wave 34/35 ordnance
        "BROODER CUBE CORE" => Some(54_000),
        "LATHE SPHERE CORE" => Some(62_000),
        "NEUTRALISING SPRAY" => Some(4_500),
        "SKY FLARE" => Some(1_800),
        "COMBAT STIM" => Some(6_000),
        "TRIP MINE" => Some(3_200),
        "DEMO CHARGE" => Some(4_800),
        "STUN BATON" => Some(2_600),
        "HANDHELD RADAR" => Some(5_200),
        "HANDHELD SONAR" => Some(5_400),
        "TRAUMA KIT" => Some(2_400),
        "FRAG GRENADE" => Some(1_200),
        "SMOKE GRENADE" => Some(950),
        "AT LAUNCHER" => Some(6_800),
        "HE ROCKET" => Some(1_600),
        // Manufactured armours & harnesses
        "SPINE CARRIER" => Some(24_000),
        "SEALED FRAME" => Some(56_000),
        "NACRE DIVE RIG" => Some(26_000),
        "DEEP FRAME" => Some(58_000),
        "DEEP FRAME THRUST PACK" => Some(72_000),
        "DIVE RIG" => Some(4_200),
        "COMBAT UNIFORM" => Some(900),
        "PLATE CARRIER" => Some(3_500),
        "TENDER HARNESS" => Some(9_500),
        "LASH HARNESS" => Some(14_000),
        "REGENT HARNESS" => Some(16_500),
        // Cored, cav, and pressure weapons & cells
        "CORED PISTOL" => Some(11_000),
        "CORED RIFLE" => Some(21_000),
        "CORED HEAVY GUN" => Some(42_000),
        "CAV PISTOL" => Some(12_000),
        "CAV RIFLE" => Some(22_000),
        "CAV HEAVY GUN" => Some(44_000),
        "ARC TORCH" => Some(160_000),
        "ARC CUTTER" => Some(115_000),
        "ARC STYLUS" => Some(72_000),
        "TORCH CELL" => Some(12_000),
        "CUTTER CELL" => Some(8_000),
        "STYLUS CELL" => Some(5_000),
        "PRESSURE RAM" => Some(175_000),
        "PRESSURE BORE" => Some(130_000),
        "PRESSURE AWL" => Some(78_000),
        "RAM CHARGE" => Some(13_000),
        "BORE CHARGE" => Some(8_500),
        "AWL CHARGE" => Some(5_500),
        // Standard human firearms
        "SERVICE PISTOL" => Some(850),
        "SERVICE RIFLE" => Some(1_300),
        "HEAVY RIFLE" => Some(3_200),
        "SHOTGUN" => Some(1_600),
        "MACHINE GUN" => Some(4_200),
        "DIVE PISTOL" => Some(950),
        "DIVE RIFLE" => Some(1_450),
        "HEAVY DIVE RIFLE" => Some(3_600),
        // Corpses & wrecks
        "ALIEN CORPSE" => Some(18_000),
        "TENDER CORPSE" => Some(12_000),
        "KITE CORPSE" => Some(15_000),
        "LASH CORPSE" => Some(22_000),
        "MAUL CORPSE" => Some(34_000),
        "REGENT CORPSE" => Some(42_000),
        "BROODER CORPSE" => Some(32_000),
        "LATHE WRECK" => Some(38_000),
        "GORGER CORPSE" => Some(28_000),
        "TRESTLE WRECK" => Some(40_000),
        "BLOAT CORPSE" => Some(16_000),
        "CINDER CORPSE" => Some(14_000),
        "FATHOM CORPSE" => Some(14_000),
        "WADER CORPSE" => Some(18_000),
        "MANTLE CORPSE" => Some(28_000),
        "DEACON CORPSE" => Some(45_000),
        "BELL CORPSE" => Some(30_000),
        "SILT CORPSE" => Some(12_000),
        "LAMP WRECK" => Some(36_000),
        "WREATH CORPSE" => Some(24_000),
        "HULK CORPSE" => Some(42_000),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effective_sight_clamps_day_weather_night_underwater_and_moon() {
        assert_eq!(effective_sight_radius_sq(25.0, 0, false, false, false, 0), 12);
        assert_eq!(effective_sight_radius_sq(25.0, 1, false, false, false, 0), 10);
        assert_eq!(effective_sight_radius_sq(25.0, 17, false, false, false, 0), 7);
        assert_eq!(effective_sight_radius_sq(-15.0, 0, false, false, false, 0), 6);
        assert_eq!(effective_sight_radius_sq(-15.0, 18, false, false, false, 0), 5);
        assert_eq!(effective_sight_radius_sq(-15.0, 0, false, false, true, 0), 12);
        assert_eq!(effective_sight_radius_sq(-15.0, 1, false, false, true, 2), 12);
        assert_eq!(effective_sight_radius_sq(-15.0, 17, false, false, true, 0), 7);
        assert_eq!(effective_sight_radius_sq(30.0, 0, true, false, false, 0), 6);
        assert_eq!(effective_sight_radius_sq(30.0, 0, true, false, true, 0), 12);
        assert_eq!(effective_sight_radius_sq(30.0, 0, false, true, false, 0), 6);
        assert_eq!(effective_sight_radius_sq(30.0, 0, false, true, true, 0), 12);
    }

    #[test]
    fn dogfight_return_fire_uses_accuracy_and_clamps() {
        assert!(resolve_ufo_return_fire_hit(0, 0)); // clamped to 5
        assert!(!resolve_ufo_return_fire_hit(5, 0));
        assert!(resolve_ufo_return_fire_hit(34, 35));
        assert!(!resolve_ufo_return_fire_hit(35, 35));
        assert!(resolve_ufo_return_fire_hit(94, 120)); // clamped to 95
        assert!(!resolve_ufo_return_fire_hit(95, 120));
    }

    #[test]
    fn underwater_campaign_starts_in_dive_rig() {
        assert_eq!(starting_armor_for_campaign(true), 3);
        assert_eq!(starting_armor_for_campaign(false), 0);
    }

    #[test]
    fn complete_salvage_prices_cover_cores_ordnance_and_gear() {
        assert_eq!(complete_salvage_sell_price("BROODER CUBE CORE"), Some(54_000));
        assert_eq!(complete_salvage_sell_price("LATHE SPHERE CORE"), Some(62_000));
        assert_eq!(complete_salvage_sell_price("NEUTRALISING SPRAY"), Some(4_500));
        assert_eq!(complete_salvage_sell_price("SKY FLARE"), Some(1_800));
        assert_eq!(complete_salvage_sell_price("COMBAT STIM"), Some(6_000));
        assert_eq!(complete_salvage_sell_price("TRIP MINE"), Some(3_200));
        assert_eq!(complete_salvage_sell_price("DEMO CHARGE"), Some(4_800));
        assert_eq!(complete_salvage_sell_price("STUN BATON"), Some(2_600));
        assert_eq!(complete_salvage_sell_price("HANDHELD RADAR"), Some(5_200));
        assert_eq!(complete_salvage_sell_price("TRAUMA KIT"), Some(2_400));
        assert_eq!(complete_salvage_sell_price("UNKNOWN_JUNK_XYZ"), None);
    }
}
