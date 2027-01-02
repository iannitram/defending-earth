//! Wave 36: Registrar Husks and deterministic Civilian raid evacuation AI.
//! Zero `Dice` draws and completely `dt`-free.

/// Default hit points for a Registrar Husk hazard node.
pub const HUSK_HP: i32 = 32;
/// Default armour for a Registrar Husk hazard node.
pub const HUSK_ARMOR: i32 = 10;
/// Proximity burst radius squared (adjacent tiles including diagonals).
pub const HUSK_BURST_RADIUS_SQ: i32 = 2;
/// Choke/spore stun dealt when an unsealed living soldier triggers a live Husk.
pub const HUSK_CHOKE_STUN: i32 = 18;

/// Static Registrar Husk spore pod hazard on a tactical floor tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HuskNode {
    pub x: i32,
    pub y: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub armor: i32,
    pub neutralised: bool,
    pub burst: bool,
}

impl HuskNode {
    pub fn new(x: i32, y: i32) -> Self {
        Self {
            x,
            y,
            hp: HUSK_HP,
            max_hp: HUSK_HP,
            armor: HUSK_ARMOR,
            neutralised: false,
            burst: false,
        }
    }
}

/// Applies weapon damage to a Husk after subtracting armour. Returns `true` if destroyed/neutralised.
pub fn damage_husk(husk: &mut HuskNode, raw_damage: i32) -> bool {
    if husk.neutralised || husk.burst {
        return false;
    }
    let eff = (raw_damage - husk.armor).max(0);
    husk.hp = (husk.hp - eff).max(0);
    if husk.hp == 0 {
        husk.neutralised = true;
        return true;
    }
    false
}

/// Safely neutralises a Husk with Neutralising Spray or burning fire so it cannot burst.
pub fn neutralise_husk_with_spray_or_fire(husk: &mut HuskNode) -> bool {
    if husk.neutralised || husk.burst {
        return false;
    }
    husk.hp = 0;
    husk.neutralised = true;
    true
}

/// Checks whether an unsealed living unit at `(ux, uy)` triggers any live Husk proximity burst.
/// Returns the total choke stun applied.
pub fn check_husk_proximity_burst(
    husks: &mut [HuskNode],
    ux: i32,
    uy: i32,
    sealed_armor: bool,
) -> i32 {
    if sealed_armor {
        return 0;
    }
    let mut stun = 0;
    for h in husks.iter_mut() {
        if h.neutralised || h.burst {
            continue;
        }
        let dx = ux - h.x;
        let dy = uy - h.y;
        if dx * dx + dy * dy <= HUSK_BURST_RADIUS_SQ {
            h.burst = true;
            h.hp = 0;
            stun += HUSK_CHOKE_STUN;
        }
    }
    stun
}

/// Result of one deterministic civilian raid evacuation AI step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CivilianEvacStep {
    Hold,
    MoveTo(i32, i32),
    BoardedCraft,
}

/// Returns `true` when `(x, y)` is inside the landing-craft boarding zone (`x <= 4, 11 <= y <= 15`).
pub fn in_craft_boarding_zone(x: i32, y: i32) -> bool {
    x <= 4 && (11..=15).contains(&y)
}

/// Nation satisfaction/funding bonus per evacuated civilian on raid missions.
pub fn evac_raid_nation_bonus(evacuated_civilians: u32) -> i32 {
    evacuated_civilians as i32 * 15
}

/// Pure deterministic `dt`-free turn step for a `Side::Civilian` unit during a raid:
/// - If `ordered_to_craft` is true, moves 1 step toward `(2, 13)` and boards once inside
///   `x <= 4, 11 <= y <= 15`.
/// - Otherwise steps 1 tile away from the nearest hostile within `8` squares (Manhattan/Chebyshev).
pub fn step_civilian_raid_ai(
    cx: i32,
    cy: i32,
    ordered_to_craft: bool,
    hostiles: &[(i32, i32)],
    is_walkable: impl Fn(i32, i32) -> bool,
) -> CivilianEvacStep {
    if ordered_to_craft {
        if in_craft_boarding_zone(cx, cy) {
            return CivilianEvacStep::BoardedCraft;
        }
        let (tx, ty) = (2, 13);
        let cur_d2 = (tx - cx) * (tx - cx) + (ty - cy) * (ty - cy);
        let mut best: Option<(i32, i32, i32)> = None;
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (-1, 1), (1, -1), (1, 1)] {
            let nx = cx + dx;
            let ny = cy + dy;
            if !is_walkable(nx, ny) {
                continue;
            }
            let d2 = (tx - nx) * (tx - nx) + (ty - ny) * (ty - ny);
            if d2 < cur_d2 && best.is_none_or(|b| d2 < b.2) {
                best = Some((nx, ny, d2));
            }
        }
        return match best {
            Some((nx, ny, _)) => CivilianEvacStep::MoveTo(nx, ny),
            None => CivilianEvacStep::Hold,
        };
    }

    // Unordered: flee nearest hostile within 8 squares.
    let nearest = hostiles
        .iter()
        .map(|&(hx, hy)| {
            let d2 = (hx - cx) * (hx - cx) + (hy - cy) * (hy - cy);
            (hx, hy, d2)
        })
        .filter(|&(_, _, d2)| d2 <= 64)
        .min_by_key(|&(_, _, d2)| d2);

    let Some((hx, hy, cur_d2)) = nearest else {
        return CivilianEvacStep::Hold;
    };
    let cur_d = (cur_d2 as f32).sqrt();
    let mut best: Option<(i32, i32, f32)> = None;
    for (dx, dy) in [(-1_i32, 0_i32), (1, 0), (0, -1), (0, 1), (-1, -1), (-1, 1), (1, -1), (1, 1)] {
        let nx = cx + dx;
        let ny = cy + dy;
        if !is_walkable(nx, ny) {
            continue;
        }
        let d2 = (hx - nx) * (hx - nx) + (hy - ny) * (hy - ny);
        if d2 <= cur_d2 {
            continue;
        }
        let step_len = if dx != 0 && dy != 0 { std::f32::consts::SQRT_2 } else { 1.0 };
        let gain_per_step = ((d2 as f32).sqrt() - cur_d) / step_len;
        if best.is_none_or(|b| gain_per_step > b.2 + 1e-4) {
            best = Some((nx, ny, gain_per_step));
        }
    }
    match best {
        Some((nx, ny, _)) => CivilianEvacStep::MoveTo(nx, ny),
        None => CivilianEvacStep::Hold,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn husk_damage_neutralise_and_burst() {
        let mut h = HuskNode::new(10, 10);
        assert!(!damage_husk(&mut h, 20)); // 10 dmg after armour
        assert_eq!(h.hp, 22);
        assert_eq!(check_husk_proximity_burst(std::slice::from_mut(&mut h), 11, 10, true), 0);
        assert!(!h.burst);
        assert_eq!(check_husk_proximity_burst(std::slice::from_mut(&mut h), 11, 11, false), HUSK_CHOKE_STUN);
        assert!(h.burst);

        let mut h2 = HuskNode::new(5, 5);
        assert!(neutralise_husk_with_spray_or_fire(&mut h2));
        assert_eq!(check_husk_proximity_burst(std::slice::from_mut(&mut h2), 5, 5, false), 0);
    }

    #[test]
    fn civilian_evac_and_flee_steps() {
        assert_eq!(
            step_civilian_raid_ai(4, 13, true, &[], |_, _| true),
            CivilianEvacStep::BoardedCraft
        );
        assert_eq!(
            step_civilian_raid_ai(6, 13, true, &[], |_, _| true),
            CivilianEvacStep::MoveTo(5, 13)
        );
        assert_eq!(
            step_civilian_raid_ai(10, 10, false, &[(12, 10)], |_, _| true),
            CivilianEvacStep::MoveTo(9, 10)
        );
        assert_eq!(
            step_civilian_raid_ai(10, 10, false, &[(25, 25)], |_, _| true),
            CivilianEvacStep::Hold
        );
        assert_eq!(evac_raid_nation_bonus(3), 45);
    }
}
