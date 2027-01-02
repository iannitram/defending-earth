//! Wave 34: Neutralising Spray, intact Brooder/Lathe machine cores, Sky Flares,
//! and armed Trip Mines. Zero `Dice` draws so bench determinism is preserved.

use crate::tactical::{in_bounds, tile_idx, Battle, Side};

/// Illumination radius of an active Sky Flare in grid squares.
pub const SKY_FLARE_RADIUS_SQ: i32 = 13;
/// Active duration of a launched Sky Flare in turns.
pub const SKY_FLARE_DURATION_TURNS: u8 = 4;
/// Time-unit cost to launch a Sky Flare.
pub const SKY_FLARE_TU: i32 = 14;
/// Time-unit cost to deploy Neutralising Spray.
pub const SPRAY_TU: i32 = 8;
/// Time-unit cost to arm and place a Trip Mine.
pub const TRIP_MINE_PLACE_TU: i32 = 12;
/// Detonation power of an armed Trip Mine.
pub const TRIP_MINE_POWER: i32 = 70;

/// Overhead parachute flare illuminating a circular area on the tactical map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkyFlareZone {
    pub x: i32,
    pub y: i32,
    pub radius_sq: i32,
    pub turns_left: u8,
}

impl SkyFlareZone {
    pub fn launch(x: i32, y: i32) -> Self {
        Self {
            x,
            y,
            radius_sq: SKY_FLARE_RADIUS_SQ,
            turns_left: SKY_FLARE_DURATION_TURNS,
        }
    }
}

/// Decays active sky flares by one turn, dropping expired ones.
pub fn step_sky_flares(zones: &mut Vec<SkyFlareZone>) {
    zones.retain_mut(|z| {
        z.turns_left = z.turns_left.saturating_sub(1);
        z.turns_left > 0
    });
}

/// Returns `true` if tile `(tx, ty)` is illuminated by any active `SkyFlareZone`.
pub fn is_lit_by_sky_flares(zones: &[SkyFlareZone], tx: i32, ty: i32) -> bool {
    zones.iter().any(|z| {
        if z.turns_left == 0 {
            return false;
        }
        let dx = tx - z.x;
        let dy = ty - z.y;
        let r = z.radius_sq.max(0);
        dx * dx + dy * dy <= r * r
    })
}

/// Summary of hazards quenched by one Neutralising Spray burst.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NeutralisingSprayResult {
    pub pools_cleared: u32,
    pub fires_quenched: u32,
}

/// Clears active Glow pools and burning fire in `(tx, ty)` and its 4 cardinal neighbors.
pub fn apply_neutralising_spray(
    battle: &mut Battle,
    tx: i32,
    ty: i32,
) -> NeutralisingSprayResult {
    let mut out = NeutralisingSprayResult::default();
    let targets = [(tx, ty), (tx + 1, ty), (tx - 1, ty), (tx, ty + 1), (tx, ty - 1)];
    for (x, y) in targets {
        if !in_bounds(x, y) {
            continue;
        }
        let idx = tile_idx(x, y);
        if battle.tiles[idx].fire > 0 {
            battle.tiles[idx].fire = 0;
            out.fires_quenched += 1;
        }
        if battle.tiles[idx].pool > 0 {
            battle.tiles[idx].pool = 0;
            out.pools_cleared += 1;
        }
    }
    let before = battle.glow_pools.len();
    battle.glow_pools.retain(|p| !targets.contains(&(p.x, p.y)));
    let removed = (before - battle.glow_pools.len()) as u32;
    if removed > out.pools_cleared {
        out.pools_cleared = removed;
    }
    out
}

/// Deployed proximity explosive on a tactical tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArmedTripMine {
    pub x: i32,
    pub y: i32,
    pub owner_side: Side,
    pub power: i32,
}

/// Validates and constructs an `ArmedTripMine` at `(x, y)` if in bounds and not already mined.
pub fn try_place_trip_mine(
    mines: &mut Vec<ArmedTripMine>,
    owner_side: Side,
    x: i32,
    y: i32,
) -> Result<ArmedTripMine, &'static str> {
    if !in_bounds(x, y) {
        return Err("target tile out of bounds");
    }
    if mines.iter().any(|m| m.x == x && m.y == y) {
        return Err("tile already has an armed trip mine");
    }
    let mine = ArmedTripMine {
        x,
        y,
        owner_side,
        power: TRIP_MINE_POWER,
    };
    mines.push(mine);
    Ok(mine)
}

/// Removes and returns the first hostile `ArmedTripMine` on `(x, y)` if triggered by `mover_side`.
pub fn check_trip_mine_trigger(
    mines: &mut Vec<ArmedTripMine>,
    mover_side: Side,
    x: i32,
    y: i32,
) -> Option<ArmedTripMine> {
    if mover_side == Side::Civilian {
        return None;
    }
    let pos = mines
        .iter()
        .position(|m| m.x == x && m.y == y && m.owner_side != mover_side)?;
    Some(mines.remove(pos))
}

/// Returns the intact core item name when a surface Brooder (`5`) or Lathe (`6`) is
/// destroyed without excessive explosive/overkill damage.
pub fn recover_intact_machine_core(
    underwater: bool,
    alien_kind: u8,
    killed_by_explosion: bool,
    exposed_core_hit: bool,
    overkill_damage: i32,
) -> Option<&'static str> {
    if underwater || killed_by_explosion || !(exposed_core_hit || overkill_damage <= 25) {
        return None;
    }
    match alien_kind {
        5 => Some("BROODER CUBE CORE"),
        6 => Some("LATHE SPHERE CORE"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sky_flare_illuminates_radius_and_decays() {
        let mut zones = vec![SkyFlareZone::launch(10, 10)];
        assert!(is_lit_by_sky_flares(&zones, 10, 10));
        assert!(is_lit_by_sky_flares(&zones, 23, 10)); // dist 13
        assert!(!is_lit_by_sky_flares(&zones, 24, 10)); // dist 14
        for _ in 0..SKY_FLARE_DURATION_TURNS {
            step_sky_flares(&mut zones);
        }
        assert!(zones.is_empty());
        assert!(!is_lit_by_sky_flares(&zones, 10, 10));
    }

    #[test]
    fn trip_mine_placement_and_hostile_trigger() {
        let mut mines = Vec::new();
        assert!(try_place_trip_mine(&mut mines, Side::Player, 8, 8).is_ok());
        assert!(try_place_trip_mine(&mut mines, Side::Player, 8, 8).is_err());
        assert!(check_trip_mine_trigger(&mut mines, Side::Player, 8, 8).is_none());
        assert!(check_trip_mine_trigger(&mut mines, Side::Civilian, 8, 8).is_none());
        let trig = check_trip_mine_trigger(&mut mines, Side::Alien, 8, 8).expect("should detonate");
        assert_eq!(trig.power, TRIP_MINE_POWER);
        assert!(mines.is_empty());
    }

    #[test]
    fn intact_machine_core_recovery_rules() {
        assert_eq!(recover_intact_machine_core(false, 5, false, false, 12), Some("BROODER CUBE CORE"));
        assert_eq!(recover_intact_machine_core(false, 6, false, true, 60), Some("LATHE SPHERE CORE"));
        assert_eq!(recover_intact_machine_core(false, 5, true, true, 0), None);
        assert_eq!(recover_intact_machine_core(false, 5, false, false, 30), None);
        assert_eq!(recover_intact_machine_core(true, 5, false, true, 0), None);
        assert_eq!(recover_intact_machine_core(false, 4, false, true, 0), None);
    }
}
