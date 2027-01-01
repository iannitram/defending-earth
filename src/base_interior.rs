//! Wave 25a — Package 5b base-interior 6x6 map builder & high-infection daily step.
//! Pure, window-free, deterministic rules.

use crate::data::{FacilityType, Rng};

pub const INFECTION_SABOTAGE_THRESHOLD: u32 = 35;
pub const INFECTION_ATTACK_THRESHOLD: u32 = 75;
pub const BOARD_SIZE: usize = 26;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FacilityCell {
    pub ftype: FacilityType,
    pub gx: usize,
    pub gy: usize,
    pub size: usize,
    pub days_left: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InteriorTile {
    pub h: f32,
    pub obstacle: u8,
    pub obstacle_hp: i32,
    pub room: Option<FacilityType>,
    pub is_doorway: bool,
}

#[derive(Clone, Debug)]
pub struct BaseInteriorMap {
    pub tiles: Vec<InteriorTile>,
    pub player_spawns: Vec<(i32, i32)>,
    pub alien_spawns: Vec<(i32, i32)>,
    pub suppress_landing_craft: bool,
}

impl BaseInteriorMap {
    pub fn idx(x: usize, y: usize) -> usize {
        y * BOARD_SIZE + x
    }

    pub fn get(&self, x: i32, y: i32) -> Option<&InteriorTile> {
        if x < 0 || y < 0 || x >= BOARD_SIZE as i32 || y >= BOARD_SIZE as i32 {
            return None;
        }
        self.tiles.get(Self::idx(x as usize, y as usize))
    }

    pub fn get_mut(&mut self, x: usize, y: usize) -> Option<&mut InteriorTile> {
        if x >= BOARD_SIZE || y >= BOARD_SIZE {
            return None;
        }
        self.tiles.get_mut(Self::idx(x, y))
    }
}

fn carve_doorway(tiles: &mut [InteriorTile], x: usize, y: usize) {
    if x < BOARD_SIZE && y < BOARD_SIZE {
        let t = &mut tiles[BaseInteriorMap::idx(x, y)];
        t.obstacle = 0;
        t.obstacle_hp = 0;
        t.is_doorway = true;
    }
}

fn push_unique(out: &mut Vec<(i32, i32)>, pt: (i32, i32)) {
    if !out.contains(&pt) {
        out.push(pt);
    }
}

/// Builds a playable `26x26` interior combat map from the base's `6x6` facility grid.
/// Each grid cell `(gx, gy)` maps to a `4x4` tile block starting at `(1 + gx * 4, 1 + gy * 4)`.
/// A `2x2` `Hangar` occupies an `8x8` open bay.
pub fn build_base_interior_map(facilities: &[FacilityCell]) -> BaseInteriorMap {
    let mut tiles = vec![
        InteriorTile {
            h: 0.0,
            obstacle: 4,
            obstacle_hp: 80,
            room: None,
            is_doorway: false,
        };
        BOARD_SIZE * BOARD_SIZE
    ];

    let mut built_grid: [[Option<FacilityType>; 6]; 6] = [[None; 6]; 6];
    let mut built_rooms: Vec<FacilityCell> = Vec::new();

    for &fac in facilities {
        if fac.days_left > 0 || fac.gx >= 6 || fac.gy >= 6 {
            continue;
        }
        let span = if fac.ftype == FacilityType::Hangar {
            2
        } else {
            fac.size.clamp(1, 2)
        };
        let gx_end = (fac.gx + span).min(6);
        let gy_end = (fac.gy + span).min(6);
        for row in built_grid.iter_mut().take(gy_end).skip(fac.gy) {
            for cell in row.iter_mut().take(gx_end).skip(fac.gx) {
                *cell = Some(fac.ftype);
            }
        }
        built_rooms.push(FacilityCell {
            size: span,
            ..fac
        });

        let x0 = 1 + fac.gx * 4;
        let y0 = 1 + fac.gy * 4;
        let x1 = (1 + gx_end * 4).min(BOARD_SIZE - 1);
        let y1 = (1 + gy_end * 4).min(BOARD_SIZE - 1);

        for y in y0..y1 {
            for x in x0..x1 {
                let is_border = x == x0 || y == y0 || x + 1 == x1 || y + 1 == y1;
                let t = &mut tiles[BaseInteriorMap::idx(x, y)];
                t.room = Some(fac.ftype);
                t.is_doorway = false;
                if is_border {
                    t.obstacle = 4;
                    t.obstacle_hp = 80;
                } else {
                    t.obstacle = 0;
                    t.obstacle_hp = 0;
                }
            }
        }
    }

    // Carve 2-tile-wide connecting doorways between orthogonally adjacent built modules.
    for gy in 0..6 {
        for gx in 0..6 {
            let Some(here) = built_grid[gy][gx] else {
                continue;
            };
            if gx + 1 < 6 {
                if let Some(right) = built_grid[gy][gx + 1] {
                    if here != right {
                        let wall_x_left = 1 + (gx + 1) * 4 - 1;
                        let wall_x_right = 1 + (gx + 1) * 4;
                        let dy0 = 1 + gy * 4 + 1;
                        carve_doorway(&mut tiles, wall_x_left, dy0);
                        carve_doorway(&mut tiles, wall_x_right, dy0);
                        carve_doorway(&mut tiles, wall_x_left, dy0 + 1);
                        carve_doorway(&mut tiles, wall_x_right, dy0 + 1);
                    }
                }
            }
            if gy + 1 < 6 {
                if let Some(down) = built_grid[gy + 1][gx] {
                    if here != down {
                        let wall_y_top = 1 + (gy + 1) * 4 - 1;
                        let wall_y_bot = 1 + (gy + 1) * 4;
                        let dx0 = 1 + gx * 4 + 1;
                        carve_doorway(&mut tiles, dx0, wall_y_top);
                        carve_doorway(&mut tiles, dx0, wall_y_bot);
                        carve_doorway(&mut tiles, dx0 + 1, wall_y_top);
                        carve_doorway(&mut tiles, dx0 + 1, wall_y_bot);
                    }
                }
            }
        }
    }

    // Spine corridor ensures every built module cluster is BFS-reachable.
    if built_rooms.len() >= 2 {
        let mut centers: Vec<(usize, usize)> = built_rooms
            .iter()
            .map(|r| {
                let cx = 1 + r.gx * 4 + (r.size * 4) / 2;
                let cy = 1 + r.gy * 4 + (r.size * 4) / 2;
                (cx.min(BOARD_SIZE - 2), cy.min(BOARD_SIZE - 2))
            })
            .collect();
        centers.sort();
        for pair in centers.windows(2) {
            let (mut x, mut y) = pair[0];
            let (tx, ty) = pair[1];
            while x != tx {
                carve_doorway(&mut tiles, x, y);
                if x < tx {
                    x += 1;
                } else {
                    x -= 1;
                }
            }
            while y != ty {
                carve_doorway(&mut tiles, x, y);
                if y < ty {
                    y += 1;
                } else {
                    y -= 1;
                }
            }
            carve_doorway(&mut tiles, tx, ty);
        }
    }

    let mut player_spawns = Vec::new();
    let mut alien_spawns = Vec::new();
    let mut fallback_walkable = Vec::new();

    for y in 1..(BOARD_SIZE - 1) {
        for x in 1..(BOARD_SIZE - 1) {
            let t = &tiles[BaseInteriorMap::idx(x, y)];
            if t.obstacle != 0 {
                continue;
            }
            let pt = (x as i32, y as i32);
            fallback_walkable.push(pt);
            match t.room {
                Some(FacilityType::Entry)
                | Some(FacilityType::Barracks)
                | Some(FacilityType::MessHall) => push_unique(&mut player_spawns, pt),
                Some(FacilityType::Workshop) | Some(FacilityType::SupplyBay) => {
                    push_unique(&mut alien_spawns, pt)
                }
                _ => {}
            }
        }
    }

    for &pt in &fallback_walkable {
        if player_spawns.len() >= 8 {
            break;
        }
        push_unique(&mut player_spawns, pt);
    }

    if alien_spawns.len() < 8 {
        for &pt in fallback_walkable.iter().rev() {
            if alien_spawns.len() >= 8 {
                break;
            }
            push_unique(&mut alien_spawns, pt);
        }
    }

    if fallback_walkable.is_empty() {
        for y in 11..15 {
            for x in 11..15 {
                carve_doorway(&mut tiles, x, y);
                let pt = (x as i32, y as i32);
                push_unique(&mut player_spawns, pt);
                push_unique(&mut alien_spawns, pt);
            }
        }
    }

    BaseInteriorMap {
        tiles,
        player_spawns,
        alien_spawns,
        suppress_landing_craft: true,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SabotageKind {
    ModuleDark { fac_index: usize, days: u8 },
    ResearchLost { points: i32 },
    CraftGrounded { craft_index: usize, days: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InfectionEvent {
    Quiet,
    Sabotage(SabotageKind),
    BaseAttack,
}

/// Advances daily base infection from alien-derived gear versus completed scrub rooms.
/// Once infection has started (or alien gear is present), scrub rooms can never push it below `1`.
pub fn step_daily_infection(
    current_infection: u32,
    alien_gear_items: u32,
    completed_scrub_rooms: u32,
    rng: &mut Rng,
) -> (u32, InfectionEvent) {
    let gain = alien_gear_items.saturating_mul(2);
    let scrub = completed_scrub_rooms.saturating_mul(3);
    let raw = current_infection.saturating_add(gain).saturating_sub(scrub);
    let next = if current_infection > 0 || alien_gear_items > 0 {
        raw.clamp(1, 100)
    } else {
        0
    };

    if next >= INFECTION_ATTACK_THRESHOLD && rng.chance(35) {
        return (next, InfectionEvent::BaseAttack);
    }

    if next >= INFECTION_SABOTAGE_THRESHOLD && rng.chance(25) {
        let kind = match rng.range(0, 2) {
            0 => SabotageKind::ModuleDark {
                fac_index: rng.range(0, 5) as usize,
                days: rng.range(1, 3) as u8,
            },
            1 => SabotageKind::ResearchLost {
                points: rng.range(10, 35),
            },
            _ => SabotageKind::CraftGrounded {
                craft_index: rng.range(0, 2) as usize,
                days: rng.range(1, 2) as u8,
            },
        };
        return (next, InfectionEvent::Sabotage(kind));
    }

    (next, InfectionEvent::Quiet)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashSet, VecDeque};

    fn sample_base() -> Vec<FacilityCell> {
        vec![
            FacilityCell { ftype: FacilityType::Entry, gx: 1, gy: 1, size: 1, days_left: 0 },
            FacilityCell { ftype: FacilityType::Barracks, gx: 2, gy: 1, size: 1, days_left: 0 },
            FacilityCell { ftype: FacilityType::Workshop, gx: 3, gy: 1, size: 1, days_left: 0 },
            FacilityCell { ftype: FacilityType::SupplyBay, gx: 3, gy: 2, size: 1, days_left: 0 },
            FacilityCell { ftype: FacilityType::Hangar, gx: 0, gy: 3, size: 2, days_left: 0 },
            FacilityCell { ftype: FacilityType::Laboratory, gx: 5, gy: 5, size: 1, days_left: 4 },
        ]
    }

    #[test]
    fn suppress_landing_craft_is_always_true() {
        let map = build_base_interior_map(&sample_base());
        assert!(map.suppress_landing_craft);
    }

    #[test]
    fn hangar_occupies_8x8_bay() {
        let map = build_base_interior_map(&sample_base());
        let hangar_tiles = map
            .tiles
            .iter()
            .filter(|t| t.room == Some(FacilityType::Hangar))
            .count();
        assert_eq!(hangar_tiles, 64);
    }

    #[test]
    fn unbuilt_facilities_are_excluded() {
        let map = build_base_interior_map(&sample_base());
        let lab_tiles = map
            .tiles
            .iter()
            .filter(|t| t.room == Some(FacilityType::Laboratory))
            .count();
        assert_eq!(lab_tiles, 0);
    }

    #[test]
    fn player_and_alien_spawns_meet_minimum_and_role_placement() {
        let map = build_base_interior_map(&sample_base());
        assert!(map.player_spawns.len() >= 8);
        assert!(map.alien_spawns.len() >= 8);
        for &(x, y) in &map.alien_spawns {
            let t = map.get(x, y).unwrap();
            assert!(
                t.room == Some(FacilityType::Workshop) || t.room == Some(FacilityType::SupplyBay)
            );
        }
    }

    #[test]
    fn all_walkable_spawns_are_bfs_connected() {
        let map = build_base_interior_map(&sample_base());
        let start = map.player_spawns[0];
        let mut seen = HashSet::new();
        let mut q = VecDeque::new();
        seen.insert(start);
        q.push_back(start);
        while let Some((x, y)) = q.pop_front() {
            for (nx, ny) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                if let Some(t) = map.get(nx, ny) {
                    if t.obstacle == 0 && seen.insert((nx, ny)) {
                        q.push_back((nx, ny));
                    }
                }
            }
        }
        for &pt in &map.alien_spawns {
            assert!(seen.contains(&pt));
        }
    }

    #[test]
    fn scrub_rooms_never_reduce_started_infection_to_zero() {
        let mut rng = Rng::new(7);
        let (next, _) = step_daily_infection(10, 0, 5, &mut rng);
        assert_eq!(next, 1);
    }

    #[test]
    fn clean_base_stays_at_zero_infection() {
        let mut rng = Rng::new(7);
        let (next, ev) = step_daily_infection(0, 0, 1, &mut rng);
        assert_eq!((next, ev), (0, InfectionEvent::Quiet));
    }

    #[test]
    fn high_infection_can_trigger_base_attack() {
        let mut rng = Rng::new(42);
        let mut fired = false;
        for _ in 0..32 {
            let (_, ev) = step_daily_infection(85, 5, 0, &mut rng);
            if ev == InfectionEvent::BaseAttack {
                fired = true;
                break;
            }
        }
        assert!(fired);
    }
}
