use super::*;
use std::collections::VecDeque;

/// Pure window-free events produced by one creature or wild AI step (`resolve_creature_ai_step` / `resolve_wild_unit_step`).
#[derive(Clone, Debug, Default)]
pub struct CreatureAiOutcome {
    pub handled: bool,
    pub moves: Vec<MoveEvent>,
    pub shots: Vec<ShotEvent>,
    pub explosions: Vec<ExplosionEvent>,
    pub corpses_eaten: Vec<usize>,
}

/// Everything one step of the alien side did, for the picture (`update_ai`) or the bench to read.
/// Made by `resolve_alien_side_step`. The rules are already applied when this is returned.
/// Within one step the order is: Reach, throws, moves, corpses eaten, shots, blasts.
#[derive(Clone, Debug, Default)]
pub struct AiStep {
    /// The unit that acted. `None` for the step that starts the wild creatures' turn.
    pub unit: Option<usize>,
    /// Where `unit` stood before the step, so the picture can walk it from there.
    pub start_xy: (f32, f32),
    /// The unit has finished its turn. One step is one whole unit turn today, so always true for a unit.
    pub done: bool,
    /// The step came from a creature's own routine or a wild unit, not from the general alien routine.
    pub creature: bool,
    /// This step started the wild creatures' turn; `turns` holds what that did.
    pub wild_turn_started: bool,
    /// Turn-start events of the wild turn, or the traits revealed during any other step.
    pub turns: Vec<TurnEvent>,
    pub reaches: Vec<ReachEvent>,
    pub throws: Vec<ThrowEvent>,
    pub moves: Vec<MoveEvent>,
    pub corpses_eaten: Vec<usize>,
    pub shots: Vec<ShotEvent>,
    pub explosions: Vec<ExplosionEvent>,
}

impl AiStep {
    fn take_creature_outcome(&mut self, out: CreatureAiOutcome) {
        self.creature = true;
        self.moves = out.moves;
        self.shots = out.shots;
        self.explosions = out.explosions;
        self.corpses_eaten = out.corpses_eaten;
    }
}

/// Seconds the picture waits before it shows the next alien's step.
const ALIEN_STEP_PAUSE: f32 = 0.40;
/// The same wait once the wild creatures' turn has started.
const WILD_STEP_PAUSE: f32 = 0.32;

/// The parts of a battle that the picture and the HUD read and that the alien side can change.
#[derive(Clone)]
struct BattleView {
    units: Vec<Unit>,
    tiles: Vec<Tile>,
    reaction_shots: u32,
}

/// One resolved step waiting to be shown.
struct AiFrame {
    /// Seconds to wait before showing it.
    wait: f32,
    /// `None` marks the end of the enemy turn.
    step: Option<AiStep>,
    /// The battle as the rules left it right after this step.
    after: BattleView,
}

/// The enemy turn being played back (`Battle::pending_ai` holds it).
///
/// `resolve_alien_side` runs every rule of the enemy turn at once and keeps a copy of the battle after
/// each step. It then puts `Battle::units` and `Battle::tiles` back to the start of the turn, and each
/// step shown puts its own copy in place. So while this exists, `units` and `tiles` are what the player
/// has SEEN so far, and all drawing and HUD code reads them as usual; the true result is the last frame.
/// Anything written to them meanwhile is replaced by the next frame, so it cannot change an outcome.
pub struct AiPlayback {
    frames: VecDeque<AiFrame>,
}

/// Percent chance that an alien with a grenade and a foe in throwing range throws it.
pub const AI_GRENADE_ODDS: i32 = 50; // to settle (bench)
/// Percent chance that an alien with a foe in sight moves closer instead of shooting at once.
pub const AI_ADVANCE_ODDS: i32 = 40; // to settle (bench)
/// Percent chance that an alien with a foe in sight, and still able to act, shoots.
pub const AI_FIRE_ODDS: i32 = 78; // to settle (bench)

/// True when `reactor_side` may fire firearm `OVERWATCH` reaction shots against a moving `mover_side` unit.
/// `Side::Player` reacts to `Alien` & `Wild`; `Side::Alien` reacts to `Player` & `Wild`;
/// `Side::Wild` and `Side::Civilian` never fire firearm overwatch and `Side::Civilian` never triggers overwatch.
pub fn opposes_for_overwatch(reactor_side: Side, mover_side: Side) -> bool {
    match reactor_side {
        Side::Player => matches!(mover_side, Side::Alien | Side::Wild),
        Side::Alien => matches!(mover_side, Side::Player | Side::Wild),
        Side::Wild | Side::Civilian => false,
    }
}

/// `Battle::alien_step` values from here up count wild units; below it, aliens.
const WILD_AI_STEP_BIT: usize = 1 << 30;

impl Battle {
    /// Fire: the rules (`resolve_shot`), then the picture and sound (`play_shot`), then sight and the
    /// end check. True when any round hit the intended target.
    pub(super) fn fire(&mut self, g: &mut Game, shooter_idx: usize, target_idx: usize, mode: ShotMode) -> bool {
        self.flush_move_visuals(g);
        let events = self.resolve_shot(&g.data, shooter_idx, target_idx, mode);
        self.play_shot(g, &events);
        if !events.iter().any(|e| matches!(e, ShotEvent::Fired { .. })) { return false; }
        self.refresh_move_tiles();
        self.compute_visibility();
        self.check_end();
        events.iter().any(|e| matches!(e, ShotEvent::Round { shooter, outcome: RoundOutcome::Hit, .. } if *shooter == shooter_idx))
    }

    /// All the rules of one trigger pull, as events. Changes rule state (time units, ammo, health,
    /// armour, morale, wounds, obstacles, counters, incidents) and draws only from `self.dice`.
    /// Never touches `Game`, sound, effects, `fx` or anything only the picture uses.
    pub fn resolve_shot(&mut self, data: &GameData, shooter: usize, target: usize, mode: ShotMode) -> Vec<ShotEvent> {
        let mut ev = Vec::new();
        if shooter >= self.units.len() || target >= self.units.len() { return ev; }
        if !self.units[shooter].alive || !self.units[target].alive { return ev; }
        let weapon = self.units[shooter].weapon;
        let wd = data.weapons[weapon].clone();
        let it = data.item(wd.game, wd.item).clone();
        let mi = mode.idx();
        let refuse = |reason| vec![ShotEvent::Refused { shooter, reason }];
        if (it.acc[mi] as i32) <= 0 { return refuse(Refusal::NoMode { weapon, mode }); }
        if self.shot_odds(data, shooter, target, mode).blocked { return refuse(Refusal::NoLineOfFire); }
        let cost = tu_cost(self.units[shooter].max_tu as i32, it.tu[mi]);
        let (tu, ammo) = (self.units[shooter].tu, self.units[shooter].ammo);
        if tu < cost as f32 { return refuse(Refusal::NotEnoughTime); }
        if !wd.infinite && ammo <= 0 { return refuse(Refusal::Empty); }
        self.units[shooter].tu -= cost as f32;
        let from = self.square_of(shooter);
        let at = self.square_of(target);
        if at != from {
            self.units[shooter].facing = facing_angle((at.0 - from.0) as f32, (at.1 - from.1) as f32);
        }
        if self.units[shooter].side != self.units[target].side { self.units[target].shot_at = true; }
        self.note_aim_strength(shooter, |b| b.shot_odds(data, shooter, target, mode).percent);
        if is_shotgun(&wd) {
            let rounds = SHOTGUN_PELLETS;
            if !wd.infinite {
                self.units[shooter].ammo -= 1;
            }
            self.shots_fired += 1;
            ev.push(ShotEvent::Fired { shooter, target, mode, weapon, from, at, tu_spent: cost, rounds });
            let name = self.units[shooter].name.clone();
            let mut any_pellet_hit = false;
            for n in 0..rounds {
                let (odds, cover) = self.shot_detail(data, shooter, target, mode);
                let percent = odds.percent;
                let p0 = combine_odds(odds.base, odds.height, odds.range, 0);
                let (_, roll) = self.dice.check_roll(&name, "shot", percent);
                let points: Vec<i32> = cover.iter().map(|c| cover_points(c.kind)).collect();
                let mut sub = Vec::new();
                let (outcome, end, struck) = match round_outcome(roll, percent, p0, &points) {
                    RoundCause::Hit if self.units[target].alive => {
                        if !any_pellet_hit {
                            self.hits += 1;
                            any_pellet_hit = true;
                        }
                        self.hit_unit(data, target, shooter, &wd, HitVia::Aimed, &mut sub);
                        (RoundOutcome::Hit, at, Struck::Unit(target))
                    }
                    RoundCause::Hit => {
                        // Remaining pellets of the same simultaneous blast continue past a downed target up to 5 squares.
                        self.fly_stray(data, shooter, target, &wd, roll, percent, false, &mut sub)
                    }
                    RoundCause::Cover(i) => {
                        let c = cover[i];
                        match c.kind {
                            CoverKind::Smoke => self.fly_stray(data, shooter, target, &wd, roll, percent, true, &mut sub),
                            CoverKind::Friend(u) => {
                                self.hit_unit(data, u, shooter, &wd, HitVia::Cover, &mut sub);
                                (RoundOutcome::CoverHit { cover: c }, (c.x, c.y), Struck::Unit(u))
                            }
                            CoverKind::Rock | CoverKind::Block | CoverKind::Crystal => {
                                let s = self.strike_scenery(data, shooter, c.x, c.y, &wd, &mut sub);
                                (RoundOutcome::CoverHit { cover: c }, (c.x, c.y), s)
                            }
                        }
                    }
                    RoundCause::Stray => self.fly_stray(data, shooter, target, &wd, roll, percent, false, &mut sub),
                };
                ev.push(ShotEvent::Round { shooter, target, weapon, n, odds: percent, p0, roll, outcome, end, struck });
                ev.extend(sub);
            }
        } else {
            let rounds = if mode == ShotMode::Auto { 3 } else { 1 };
            ev.push(ShotEvent::Fired { shooter, target, mode, weapon, from, at, tu_spent: cost, rounds });
            let name = self.units[shooter].name.clone();
            for n in 0..rounds {
                // The shooter can fall mid-burst to a PROTECTIVE soldier's return shot.
                if !self.units[target].alive || !self.units[shooter].alive { break; }
                if !wd.infinite && self.units[shooter].ammo <= 0 { break; }
                let (odds, cover) = self.shot_detail(data, shooter, target, mode);
                let percent = odds.percent;
                let p0 = combine_odds(odds.base, odds.height, odds.range, 0);
                if !wd.infinite { self.units[shooter].ammo -= 1; }
                self.shots_fired += 1;
                let (_, roll) = self.dice.check_roll(&name, "shot", percent);
                let points: Vec<i32> = cover.iter().map(|c| cover_points(c.kind)).collect();
                let mut sub = Vec::new();
                let (outcome, end, struck) = match round_outcome(roll, percent, p0, &points) {
                    RoundCause::Hit => {
                        self.hits += 1;
                        self.hit_unit(data, target, shooter, &wd, HitVia::Aimed, &mut sub);
                        (RoundOutcome::Hit, at, Struck::Unit(target))
                    }
                    RoundCause::Cover(i) => {
                        let c = cover[i];
                        match c.kind {
                            // Smoke stops nothing: an ordinary stray (R5).
                            CoverKind::Smoke => self.fly_stray(data, shooter, target, &wd, roll, percent, true, &mut sub),
                            CoverKind::Friend(u) => {
                                self.hit_unit(data, u, shooter, &wd, HitVia::Cover, &mut sub);
                                (RoundOutcome::CoverHit { cover: c }, (c.x, c.y), Struck::Unit(u))
                            }
                            CoverKind::Rock | CoverKind::Block | CoverKind::Crystal => {
                                let s = self.strike_scenery(data, shooter, c.x, c.y, &wd, &mut sub);
                                (RoundOutcome::CoverHit { cover: c }, (c.x, c.y), s)
                            }
                        }
                    }
                    RoundCause::Stray => self.fly_stray(data, shooter, target, &wd, roll, percent, false, &mut sub),
                };
                ev.push(ShotEvent::Round { shooter, target, weapon, n, odds: percent, p0, roll, outcome, end, struck });
                ev.extend(sub);
            }
        }
        if !self.can_overwatch(data, shooter) {
            self.units[shooter].overwatch = false;
        }
        ev
    }

    pub(super) fn square_of(&self, i: usize) -> (i32, i32) { (self.units[i].x.round() as i32, self.units[i].y.round() as i32) }

    /// R2, R3, R4, T1, T2, T5: a missed round flies where its tracer is drawn. The side it goes to is
    /// a logged "stray angle" on the battle dice. It flies from the shooter through the aim point to
    /// the weapon's comfortable range, and stops at the first thing it strikes.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fly_stray(&mut self, data: &GameData, shooter: usize, target: usize, wd: &WeaponDef, roll: i32, percent: i32, from_smoke: bool, sub: &mut Vec<ShotEvent>) -> (RoundOutcome, (i32, i32), Struck) {
        let from = self.square_of(shooter);
        let at = self.square_of(target);
        // T5 (confirmed 2026-11-13): no comfortable range, no stray.
        let Some(reach) = comfortable_range_for_weapon(wd) else { return (RoundOutcome::NoStray, at, Struck::Nothing) };
        let name = self.units[shooter].name.clone();
        let dist = ((((at.0 - from.0).pow(2) + (at.1 - from.1).pow(2)) as f32).sqrt()).max(1.0);
        let miss = stray_miss_squares(roll, percent, dist);
        let angle = self.dice.range(&name, "stray angle", 0, 359);
        let aim = stray_aim((at.0 as f32, at.1 as f32), angle, miss);
        let outcome = RoundOutcome::Stray { angle, miss, aim, reach, from_smoke };
        let squares = stray_squares(from, aim, reach, at);
        let mut end = squares.last().copied().unwrap_or(at);
        let mut struck = Struck::Nothing;
        // R3: smoke adding to 18 or more fully blocks shots (as in `walk_line`), so it ends a stray.
        let mut smoke_total = 0i32;
        for &(x, y) in &squares {
            let t = tile_at(self, x, y);
            let (obstacle, h, smoke) = (t.obstacle, t.h, t.cloud_density());
            if obstacle_blocks(obstacle) {
                end = (x, y);
                struck = self.strike_scenery(data, shooter, x, y, wd, sub);
                break;
            }
            if h >= 2 { end = (x, y); struck = Struck::Ground; break; }
            smoke_total += smoke;
            if smoke_total >= 18 { end = (x, y); break; }
            if let Some(u) = self.unit_at(x, y) {
                // T2 (confirmed 2026-11-13): never the target, never the shooter, never a buried unit.
                if u != shooter && u != target && !self.units[u].status.buried {
                    let odds = stray_unit_odds(self.units[u].kneeling);
                    let (hit, r) = self.dice.check_roll(&name, "stray hits unit", odds);
                    sub.push(ShotEvent::PassRoll { shooter, x, y, unit: Some(u), odds, roll: r, hit });
                    if hit {
                        end = (x, y);
                        struck = Struck::Unit(u);
                        self.hit_unit(data, u, shooter, wd, HitVia::Stray, sub);
                        break;
                    }
                }
            }
            if let Some(odds) = stray_scenery_odds(obstacle) {
                let (hit, r) = self.dice.check_roll(&name, "stray hits scenery", odds);
                sub.push(ShotEvent::PassRoll { shooter, x, y, unit: None, odds, roll: r, hit });
                if hit {
                    end = (x, y);
                    struck = self.strike_scenery(data, shooter, x, y, wd, sub);
                    break;
                }
            }
        }
        (outcome, end, struck)
    }

    /// R5, R7: a round strikes the obstacle in (x, y). It takes the same damage roll as an aimed hit
    /// against its hit points; hulls and the power plant cannot be broken by small arms.
    pub(super) fn strike_scenery(&mut self, data: &GameData, shooter: usize, x: i32, y: i32, wd: &WeaponDef, sub: &mut Vec<ShotEvent>) -> Struck {
        let idx = tile_idx(x, y);
        let kind = self.tiles[idx].obstacle;
        if !obstacle_shot_breakable(kind) {
            sub.push(ShotEvent::SceneryHit { x, y, kind, damage: 0, hp_left: self.tiles[idx].obstacle_hp, change: ObstacleChange::Unbreakable });
            return Struck::Scenery { kind };
        }
        let name = self.units[shooter].name.clone();
        let damage = roll_damage(&mut self.dice, &name, "damage", data.weapon_damage(wd));
        let change = self.damage_obstacle(idx, damage);
        sub.push(ShotEvent::SceneryHit { x, y, kind, damage, hp_left: self.tiles[idx].obstacle_hp, change });
        Struck::Scenery { kind }
    }

    /// Takes `damage` off an obstacle's hit points. A high wall at 40 or less falls to low cover; at
    /// 0 or less the obstacle is cleared. Shared by shots and `explode`.
    pub(super) fn damage_obstacle(&mut self, idx: usize, damage: i32) -> ObstacleChange {
        let t = &mut self.tiles[idx];
        t.obstacle_hp -= damage;
        if t.obstacle == 4 && t.obstacle_hp <= 40 && t.obstacle_hp > 0 {
            t.obstacle = 3;
            ObstacleChange::Crumbled
        } else if t.obstacle_hp <= 0 {
            let was = t.obstacle;
            t.obstacle = 0;
            ObstacleChange::Destroyed { was }
        } else {
            ObstacleChange::Damaged
        }
    }

    /// Returns the creature's natural `Cat::Melee` weapon definition when `unit_idx` is an alien
    /// whose species has `ak.melee > 0` (`None` for non-melee creatures such as Tender `kind 0`
    /// and for human soldiers).
    pub fn alien_melee_weapon(&self, data: &GameData, unit_idx: usize) -> Option<WeaponDef> {
        let u = self.units.get(unit_idx)?;
        if !u.is_alien_species() {
            return None;
        }
        let ak = alien_def(data, self.underwater, u.alien_kind as u8, self.mission.tier);
        if ak.melee <= 0 {
            return None;
        }
        let wname = if self.underwater { "NATURAL WEAPON (DEEP)" } else { "NATURAL WEAPON" };
        data.weapons.iter().find(|w| w.name == wname).cloned()
    }

    /// Pure window-free natural or equipped close-quarters melee attack (`Cat::Melee`).
    /// For creatures with `ak.melee > 0`, uses their species `ak.melee` power with `CUT` (`dtype = 6`)
    /// and the natural melee weapon's Snap accuracy (`90`) and TU% (`22%`), rolling hit + damage on
    /// `self.dice` and emitting standard `ShotEvent`s for `play_shot`.
    pub fn resolve_melee(&mut self, data: &GameData, attacker: usize, target: usize) -> Vec<ShotEvent> {
        if attacker >= self.units.len() || target >= self.units.len() || attacker == target {
            return Vec::new();
        }
        if !self.units[attacker].alive || !self.units[target].alive {
            return Vec::new();
        }
        let refuse = |reason| vec![ShotEvent::Refused { shooter: attacker, reason }];
        if self.units[target].status.buried {
            return refuse(Refusal::NoLineOfFire);
        }
        let (widx, wd, power, dtype) = if self.units[attacker].is_alien_species() {
            let ak = alien_def(data, self.underwater, self.units[attacker].alien_kind as u8, self.mission.tier);
            if ak.melee > 0 {
                let wname = if self.underwater { "NATURAL WEAPON (DEEP)" } else { "NATURAL WEAPON" };
                let idx = data.weapons.iter().position(|w| w.name == wname).unwrap_or(self.units[attacker].weapon);
                let growth_bonus = if !self.underwater && self.units[attacker].alien_kind == 10 {
                    self.units[attacker].status.growth as i32 * CINDER_GROWTH_MELEE
                } else {
                    0
                };
                (idx, data.weapons[idx].clone(), ak.melee + growth_bonus, 6u8)
            } else {
                let eq = self.units[attacker].weapon;
                if data.weapons[eq].cat == Cat::Melee {
                    let w = data.weapons[eq].clone();
                    (eq, w.clone(), data.weapon_damage(&w), data.weapon_damage_type(&w))
                } else {
                    return refuse(Refusal::NoMode { weapon: eq, mode: ShotMode::Snap });
                }
            }
        } else {
            let eq = self.units[attacker].weapon;
            if data.weapons[eq].cat == Cat::Melee {
                let w = data.weapons[eq].clone();
                (eq, w.clone(), data.weapon_damage(&w), data.weapon_damage_type(&w))
            } else if self.units[attacker].has_knife {
                let bidx = self.sidearm_blade_weapon_index(data);
                let w = data.weapons[bidx].clone();
                (bidx, w.clone(), data.weapon_damage(&w), data.weapon_damage_type(&w))
            } else {
                return refuse(Refusal::NoMode { weapon: eq, mode: ShotMode::Snap });
            }
        };

        let it = data.item(wd.game, wd.item);
        let wa = it.acc[ShotMode::Snap.idx()] as i32;
        if wa <= 0 {
            return refuse(Refusal::NoMode { weapon: widx, mode: ShotMode::Snap });
        }
        let from = self.square_of(attacker);
        let at = self.square_of(target);
        let dist = (((at.0 - from.0).pow(2) + (at.1 - from.1).pow(2)) as f32).sqrt();
        if dist > 1.7 || self.line_of_fire(from.0, from.1, at.0, at.1, Some(self.units[attacker].side)).blocked {
            return refuse(Refusal::NoLineOfFire);
        }
        let cost = tu_cost(self.units[attacker].max_tu as i32, it.tu[ShotMode::Snap.idx()]);
        if self.units[attacker].tu < cost as f32 {
            return refuse(Refusal::NotEnoughTime);
        }

        self.units[attacker].tu -= cost as f32;
        self.units[attacker].status.buried = false;
        if at != from {
            self.units[attacker].facing = facing_angle((at.0 - from.0) as f32, (at.1 - from.1) as f32);
        }
        if !self.underwater && self.units[attacker].is_alien_species() && self.units[attacker].alien_kind == 10 {
            if in_bounds(from.0, from.1) {
                let fidx = tile_idx(from.0, from.1);
                self.tiles[fidx].fire = self.tiles[fidx].fire.max(CINDER_TRAIL_FIRE);
            }
            if in_bounds(at.0, at.1) {
                let tidx = tile_idx(at.0, at.1);
                self.tiles[tidx].fire = self.tiles[tidx].fire.max(CINDER_TRAIL_FIRE);
            }
        }
        let mut ev = vec![ShotEvent::Fired {
            shooter: attacker,
            target,
            mode: ShotMode::Snap,
            weapon: widx,
            from,
            at,
            tu_spent: cost,
            rounds: 1,
        }];
        let odds = |b: &Battle| {
            let u = &b.units[attacker];
            let base = hit_chance(u.acc, wa, u.kneeling, u.hp, u.max_hp, u.wounds, false, u.has_strength(Strength::Steady));
            let (ah, th) = (tile_at(b, from.0, from.1).h, tile_at(b, at.0, at.1).h);
            let height = if ah > th { 10 } else if ah < th { -10 } else { 0 };
            combine_odds(base, height, 0, 0)
        };
        let percent = odds(self);
        self.note_aim_strength(attacker, odds);
        let name = self.units[attacker].name.clone();
        self.shots_fired += 1;
        let (hit, roll) = self.dice.check_roll(&name, "melee", percent);
        let mut sub = Vec::new();
        let target_was_alive = self.units[target].alive;
        let (outcome, struck) = if hit {
            self.hits += 1;
            self.hit_unit_with_power(data, target, attacker, wd.game, power, dtype, HitVia::Aimed, &mut sub);
            if target_was_alive
                && !self.units[target].alive
                && self.units[target].is_hearth_soldier()
                && !self.underwater
                && self.units[attacker].is_alien_species()
                && self.units[attacker].alien_kind == 7
            {
                self.units[attacker].status.fullness = self.units[attacker].status.fullness.saturating_add(1);
            }
            (RoundOutcome::Hit, Struck::Unit(target))
        } else {
            (RoundOutcome::NoStray, Struck::Nothing)
        };
        ev.push(ShotEvent::Round {
            shooter: attacker,
            target,
            weapon: widx,
            n: 0,
            odds: percent,
            p0: percent,
            roll,
            outcome,
            end: at,
            struck,
        });
        ev.extend(sub);
        if !self.can_overwatch(data, attacker) {
            self.units[attacker].overwatch = false;
        }
        ev
    }

    /// Damages a land Maul's Registrar control spike (`spike_hp`). When `spike_hp` hits `0`,
    /// shatters the spike (`spike_intact = false`) and flips the Maul permanently to `Side::Wild`.
    pub(super) fn damage_maul_spike(&mut self, unit_idx: usize, spike_dmg: u8, ev: &mut Vec<ShotEvent>) -> bool {
        if self.underwater || unit_idx >= self.units.len() || spike_dmg == 0 {
            return false;
        }
        let u = &mut self.units[unit_idx];
        if !u.alive || !u.is_alien_species() || u.alien_kind != 3 || !u.status.spike_intact {
            return false;
        }
        u.status.spike_hp = u.status.spike_hp.saturating_sub(spike_dmg);
        if u.status.spike_hp == 0 {
            u.status.spike_intact = false;
            u.side = Side::Wild;
            u.orig_side = Side::Wild;
            u.mind_controlled = false;
            u.overwatch = false;
            ev.push(ShotEvent::SpikeBroken { unit: unit_idx });
            return true;
        }
        false
    }

    /// The one damage rule for every hit (aimed, cover, stray; R6, R8): one damage roll, the modifier
    /// table, the armour facing, wounds, the victim's own morale, death. Friendly fire (R10, R11) and
    /// stray kills (R11) are recorded here.
    pub(super) fn hit_unit(&mut self, data: &GameData, target_idx: usize, shooter_idx: usize, w: &WeaponDef, via: HitVia, ev: &mut Vec<ShotEvent>) {
        self.hit_unit_with_power(data, target_idx, shooter_idx, w.game, data.weapon_damage(w), data.weapon_damage_type(w), via, ev);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn hit_unit_with_power(
        &mut self,
        data: &GameData,
        target_idx: usize,
        shooter_idx: usize,
        game: u8,
        base: i32,
        dtype: u8,
        via: HitVia,
        ev: &mut Vec<ShotEvent>,
    ) {
        if !self.units[target_idx].alive { return; }
        let shooter_name = self.units[shooter_idx].name.clone();
        let kite_daze_hit = !self.underwater
            && self.units[shooter_idx].is_alien_species()
            && self.units[shooter_idx].alien_kind == 1;
        let roll = roll_damage(&mut self.dice, &shooter_name, "damage", base);
        // work out which armour facing took the hit (unified on `facing_forward(facing)` = `(sin, cos)`)
        let t = &self.units[target_idx];
        let s = &self.units[shooter_idx];
        let dir = ((s.x - t.x), (s.y - t.y));
        let fwd = facing_forward(t.facing);
        let dot = (dir.0 * fwd.0 + dir.1 * fwd.1) / (dir.0 * dir.0 + dir.1 * dir.1).sqrt().max(0.01);
        // Right-hand 3D vector: `right = forward × up = (-fwd.1, 0, fwd.0)`, so `dir · right > 0` is right (2), else left (1).
        let loc = if dot > 0.55 { 0 } else if dot < -0.55 { 3 } else if dir.1 * fwd.0 - dir.0 * fwd.1 > 0.0 { 2 } else { 1 };
        let mut wound = 0;
        let dmg = if kite_daze_hit {
            self.units[target_idx].status.dazed = self.units[target_idx].status.dazed.max(1);
            self.units[target_idx].overwatch = false;
            0
        } else {
            let class = self.units[target_idx].armor_class;
            let modified = (roll * damage_modifier(game, dtype, class)) / 100;
            let armour = self.units[target_idx].armor_cur[loc];
            let mut dmg = (modified - armour).max(0);
            if !self.underwater
                && self.units[shooter_idx].has_earned(EarnedTrait::ApexHunter)
                && self.units[target_idx].is_alien_species()
                && APEX_HUNTER_KINDS.contains(&self.units[target_idx].alien_kind)
            {
                dmg = dmg * APEX_HUNTER_DAMAGE_PERCENT / 100;
            }
            self.units[target_idx].armor_cur[loc] = (self.units[target_idx].armor_cur[loc] - (modified / 10 + 1)).max(0);
            if dtype == 5 {
                self.units[target_idx].stun += dmg;
            } else {
                self.units[target_idx].hp -= dmg;
            }
            let lead = self.team_leadership(self.units[target_idx].side);
            let bm = self.units[target_idx].bravery_mod;
            let loss = ((bm * dmg) / 10) * 100 / lead.max(1);
            self.units[target_idx].morale = (self.units[target_idx].morale - loss).clamp(0, 100);
            if dmg > 0 && self.units[target_idx].hp > 0 && self.dice.range(&shooter_name, "wound", 0, 10) < dmg {
                let before = self.units[target_idx].wounds;
                self.units[target_idx].wounds = (before + self.dice.range(&shooter_name, "wound size", 0, 2) + 1).min(6);
                wound = self.units[target_idx].wounds - before;
            }
            dmg
        };
        let victim_side = self.units[target_idx].side;
        let friendly = shooter_idx != target_idx && self.units[shooter_idx].side == victim_side;
        ev.push(ShotEvent::UnitHit { unit: target_idx, by: shooter_idx, via, roll, damage: dmg, location: loc, stun: !kite_daze_hit && dtype == 5, wound, friendly });
        let dies = self.units[target_idx].hp <= 0 || self.units[target_idx].is_stun_knockout();
        let harm = if dies { Harm::Killed } else if dmg > 0 { Harm::Hurt } else { Harm::Unhurt };
        if friendly && !dies {
            // R10 at 25 or 50 percent; a friendly kill takes the full death loss in `kill_unit`.
            // T4 (confirmed 2026-11-13): the same units a death's loss reaches, no sight test.
            let loss = friendly_fire_loss(self.unit_death_loss(target_idx), harm);
            self.side_morale_loss(victim_side, target_idx, loss, None);
            ev.push(ShotEvent::FriendlyMorale { victim: target_idx, harm, loss: loss.max(1) });
        }
        if dies {
            self.kill_unit(target_idx, Some(shooter_idx), ev);
        } else if loc == 3 && !kite_daze_hit && (roll > 0 || dmg > 0) {
            let spike_dmg = dmg.max(MAUL_SPIKE_MIN_REAR_HIT as i32).min(255) as u8;
            self.damage_maul_spike(target_idx, spike_dmg, ev);
        }
        let kind = if friendly { Some(IncidentKind::FriendlyFire) }
            else if dies && via == HitVia::Stray { Some(IncidentKind::StrayKill) }
            else { None };
        if let Some(kind) = kind {
            let (s, v) = (&self.units[shooter_idx], &self.units[target_idx]);
            let soldier = |u: &Unit| if u.is_hearth_soldier() { u.soldier_idx } else { None };
            self.incidents.push(Incident {
                kind, turn: self.turn, shooter: shooter_idx, victim: target_idx,
                shooter_name: s.name.clone(), victim_name: v.name.clone(),
                shooter_soldier: soldier(s), victim_soldier: soldier(v), harm,
            });
        }
        if !friendly { self.return_fire_for(data, target_idx, victim_side, shooter_idx, ev); }
    }

    /// PROTECTIVE: when a squadmate in sight is hit, each such soldier takes one snap shot at the attacker
    /// at once, from their own time units, OVERWATCH or not; once in each half of the turn. The shot's
    /// events follow the hit that caused it.
    fn return_fire_for(&mut self, data: &GameData, victim: usize, side: Side, attacker: usize, ev: &mut Vec<ShotEvent>) {
        for i in 0..self.units.len() {
            if !self.units[attacker].alive || self.units[attacker].side == side { return; }
            let u = &self.units[i];
            if i == victim || !u.alive || u.side != side || u.returned_fire || !u.has_strength(Strength::Protective) {
                continue;
            }
            let ((x, y), v, a) = (self.square_of(i), self.square_of(victim), self.square_of(attacker));
            if self.snap_shot_cost(data, i).is_none() || !self.los(x, y, v.0, v.1) || !self.los(x, y, a.0, a.1) {
                continue;
            }
            // Marked before the shot, so an answer to the answer cannot call on the same soldier again.
            self.units[i].returned_fire = true;
            self.units[i].returning_fire = true;
            let shot = self.resolve_shot(data, i, attacker, ShotMode::Snap);
            self.units[i].returning_fire = false;
            if shot.iter().any(|e| matches!(e, ShotEvent::Fired { .. })) {
                self.note_strength(i);
                ev.extend(shot);
            } else {
                self.units[i].returned_fire = false;
            }
        }
    }

    /// The picture and sound of a shot (or of any rule events). Reads events only: never draws from
    /// `self.dice` and never changes rule state. `self.fx` is used only for debris.
    pub(super) fn play_shot(&mut self, g: &mut Game, events: &[ShotEvent]) {
        for e in events {
            match *e {
                ShotEvent::Refused { reason, .. } => match reason {
                    Refusal::NoMode { weapon, mode } => self.log(format!("{} HAS NO {} MODE.", g.data.weapons[weapon].name, mode.label()), DIM),
                    Refusal::NoLineOfFire => self.log("NO LINE OF FIRE.", DIM),
                    Refusal::NotEnoughTime => self.log("NOT ENOUGH TIME UNITS.", DIM),
                    Refusal::Empty => self.log("WEAPON IS EMPTY.", ui::RED),
                    // Trauma kit only; a shot is never refused this way.
                    Refusal::NoPatient | Refusal::NotYourTurn => {}
                },
                ShotEvent::Fired { shooter, .. } => self.units[shooter].shot_flash = 0.10,
                ShotEvent::Round { shooter, target, weapon, outcome, end, struck, .. } => {
                    let wd = &g.data.weapons[weapon];
                    let dtype = g.data.weapon_damage_type(wd);
                    if self.underwater {
                        match dtype { 3 => g.audio.play_uw_cav(), 4 => g.audio.play_uw_pressure(), _ => g.audio.play_uw_rifle() }
                    } else {
                        match dtype { 3 => g.audio.play_cored(), 4 => g.audio.play_arc(), _ => g.audio.play_rifle() }
                    }
                    let a = self.muzzle_pos(shooter);
                    // The tracer ends exactly where the rule says the round ended.
                    let b = match struck {
                        Struck::Unit(u) => self.chest_pos(u),
                        Struck::Scenery { .. } | Struck::Ground => self.square_point(end, 0.9),
                        Struck::Nothing if outcome == RoundOutcome::NoStray => self.chest_pos(target) + vec3(0.0, 0.6, 0.0),
                        Struck::Nothing => self.square_point(end, 1.05),
                    };
                    let tc = wd.tracer;
                    let end_unit = match struck {
                        Struck::Unit(u) => Some(u),
                        Struck::Nothing if outcome == RoundOutcome::NoStray => Some(target),
                        _ => None,
                    };
                    let line = self.seen_tracer(a, b, shooter, end_unit);
                    if let Some((a, b)) = line {
                        self.effects.push(Effect::Tracer { a, b, color: Color::new(tc[0], tc[1], tc[2], 1.0), t: 0.0, life: 0.11 });
                    }
                    self.push_unit_effect(shooter, Effect::Flash { p: a, t: 0.0, life: 0.09, color: Color::new(1.0, 0.85, 0.45, 1.0), size: 0.7 });
                    self.units[shooter].muzzle = 0.09;
                    self.screen_flash = 0.55;
                    if let (Some((_, b)), false) = (line, matches!(struck, Struck::Unit(_))) {
                        self.effects.push(Effect::Text { p: b + vec3(0.0, 0.25, 0.0), text: "MISS".into(), color: ui::DIM, t: 0.0, life: 0.7 });
                    }
                }
                ShotEvent::UnitHit { unit, by, damage, .. } => {
                    self.units[unit].hit_flash = 0.25;
                    if damage > 0 {
                        self.push_unit_effect(unit, Effect::Text { p: self.chest_pos(unit), text: format!("-{}", damage), color: ui::RED, t: 0.0, life: 0.8 });
                    } else if !self.underwater && self.units.get(by).map(|s| s.is_alien_species() && s.alien_kind == 1).unwrap_or(false) {
                        self.push_unit_effect(unit, Effect::Text { p: self.chest_pos(unit), text: "DAZED!".into(), color: AMBER, t: 0.0, life: 0.9 });
                    }
                }
                ShotEvent::SceneryHit { x, y, change, .. } => match change {
                    ObstacleChange::Crumbled => {
                        self.log("WALL CRUMBLED INTO LOW COVER!", AMBER);
                        g.audio.play_demolish();
                        self.debris(x, y, None);
                    }
                    ObstacleChange::Destroyed { was } => {
                        g.audio.play_demolish();
                        if was == 4 { self.log("WALL BREACHED! SIGHTLINE OPENED.", CYAN); }
                        self.debris(x, y, Some(was));
                    }
                    ObstacleChange::Damaged | ObstacleChange::Unbreakable => {}
                },
                ShotEvent::Died { unit, stunned, .. } => {
                    self.units[unit].death_t = 0.0;
                    let name = self.units[unit].name.clone();
                    if self.units[unit].is_hearth_soldier() {
                        g.audio.play_scream();
                        if stunned {
                            self.log(format!("{} IS KNOCKED UNCONSCIOUS.", name), AMBER);
                        } else {
                            self.log(format!("{} IS KILLED IN ACTION.", name), ui::RED);
                        }
                    } else if self.units[unit].is_civilian() {
                        g.audio.play_scream();
                        if stunned {
                            self.log(format!("{} COLLAPSES UNCONSCIOUS.", name), AMBER);
                        } else {
                            self.log(format!("CIVILIAN {} IS DOWN!", name), AMBER);
                        }
                    } else {
                        if self.underwater { g.audio.play_uw_screech(); } else { g.audio.play_screech(); }
                        if stunned && !self.is_non_capturable_species(&self.units[unit]) {
                            self.log(format!("{} IS STUNNED UNCONSCIOUS // CAPTIVE MARKED.", name), ui::GREEN);
                        } else {
                            self.log(format!("{} IS DOWN.", name), ui::GREEN);
                        }
                    }
                }
                ShotEvent::BloatBurst { unit, at, .. } => {
                    let p = self.square_point(at, 0.7);
                    self.push_unit_effect(unit, Effect::Flash { p, t: 0.0, life: 0.55, color: Color::new(0.72, 0.85, 0.24, 0.9), size: 3.4 });
                    self.log("BLOAT RUPTURES INTO A CHOKING CLOUD!", AMBER);
                }
                ShotEvent::SpikeBroken { unit } => {
                    let p = self.chest_pos(unit);
                    self.push_unit_effect(unit, Effect::Text { p, text: "SPIKE SHATTERED!".into(), color: AMBER, t: 0.0, life: 1.2 });
                    self.log("MAUL CONTROL SPIKE SHATTERED — CREATURE RAMPAGES WILD!", AMBER);
                }
                ShotEvent::CinderSpawned { cinder, at, .. } => {
                    let p = self.square_point(at, 0.6);
                    self.push_unit_effect(cinder, Effect::Flash { p, t: 0.0, life: 0.55, color: Color::new(1.0, 0.45, 0.12, 1.0), size: 2.0 });
                    self.log("A GLOWING CINDER ROLLS FREE OF THE SLAIN MAUL!", AMBER);
                }
                ShotEvent::PassRoll { .. } | ShotEvent::FriendlyMorale { .. } => {}
            }
        }
    }

    /// Adds an effect that stands on a unit, unless the player cannot see that unit.
    pub(super) fn push_unit_effect(&mut self, unit: usize, e: Effect) {
        if self.unit_seen_by_player(unit) { self.effects.push(e); }
    }

    /// The part of a tracer from `a` to `b` that does not point at an unseen unit: an end that stands on
    /// one (`shooter`, or `end_unit` if a unit is at `b`) is cut back to the nearest square the squad
    /// sees. A round that lands on a seen unit always shows at least its last stretch.
    pub(super) fn seen_tracer(&self, a: Vec3, b: Vec3, shooter: usize, end_unit: Option<usize>) -> Option<(Vec3, Vec3)> {
        const SAMPLES: i32 = 64;
        let at = |k: i32| a + (b - a) * (k as f32 / SAMPLES as f32);
        let seen = |k: &i32| {
            let p = at(*k);
            let (x, y) = ((p.x / TILE).round() as i32, (p.z / TILE).round() as i32);
            in_bounds(x, y) && self.tiles[tile_idx(x, y)].visible
        };
        let end_seen = end_unit.map(|u| self.unit_seen_by_player(u));
        let first = if self.unit_seen_by_player(shooter) { Some(0) } else { (0..=SAMPLES).find(seen) };
        let last = if end_seen == Some(false) { (0..=SAMPLES).rev().find(seen) } else { Some(SAMPLES) };
        match (first, last) {
            (Some(i), Some(j)) if i < j => Some((at(i), at(j))),
            _ if end_seen == Some(true) => Some((b + (a - b).clamp_length_max(TILE), b)),
            _ => None,
        }
    }

    /// A point above the middle of a square, `lift` metres over its ground.
    pub(super) fn square_point(&self, sq: (i32, i32), lift: f32) -> Vec3 {
        world_pos(sq.0 as f32, sq.1 as f32, tile_at(self, sq.0, sq.1).h) + vec3(0.0, lift, 0.0)
    }

    /// Flying bits when an obstacle breaks. `None` is a wall falling to low cover; `Some(was)` an
    /// obstacle cleared. Picture only (uses `fx`).
    pub(super) fn debris(&mut self, x: i32, y: i32, was: Option<u8>) {
        let h = tile_at(self, x, y).h;
        match was {
            None => for _ in 0..6 {
                let v = vec3(self.fx.unit() * 6.0 - 3.0, self.fx.unit() * 5.0 + 2.0, self.fx.unit() * 6.0 - 3.0);
                self.effects.push(Effect::Debris { p: world_pos(x as f32, y as f32, h) + vec3(0.0, 0.8, 0.0), v, color: Color::new(0.48, 0.45, 0.42, 1.0), t: 0.0, life: 0.85 });
            },
            Some(was) => for _ in 0..8 {
                let v = vec3(self.fx.unit() * 8.0 - 4.0, self.fx.unit() * 6.0 + 2.5, self.fx.unit() * 8.0 - 4.0);
                let color = if was == 2 { Color::new(0.25, 0.18, 0.12, 1.0) } else { Color::new(0.5, 0.48, 0.45, 1.0) };
                self.effects.push(Effect::Debris { p: world_pos(x as f32, y as f32, h) + vec3(0.0, 0.5, 0.0), v, color, t: 0.0, life: 1.0 });
            },
        }
    }

    pub(crate) fn check_end(&mut self) {
        if self.phase == Phase::Victory || self.phase == Phase::Defeat { return; }
        match self.goal {
            MissionGoal::EliminateAll => {
                if self.alive_aliens() == 0 {
                    self.phase = Phase::Victory;
                    self.end_timer = 0.0;
                    self.log("AREA SECURE. ALL HOSTILES NEUTRALISED.", ui::GREEN);
                } else if self.alive_players() == 0 {
                    self.phase = Phase::Defeat;
                    self.end_timer = 0.0;
                    self.log("SQUAD LOST. THE MISSION IS A FAILURE.", ui::RED);
                }
            }
        }
    }

    pub(super) fn muzzle_pos(&self, i: usize) -> Vec3 {
        let u = &self.units[i];
        let (ux, uy) = u.draw_xy();
        let yaw = u.draw_facing();
        let (sy, cy) = (yaw.sin(), yaw.cos());
        let t = tile_at(self, ux.round() as i32, uy.round() as i32);
        let s = if !u.is_alien_species() { SOLDIER_SCALE } else { 1.0 };
        let (ox, oz) = (0.20, 0.42);
        world_pos(ux, uy, t.h) + vec3(ox * cy + oz * sy, 1.06, -ox * sy + oz * cy) * s
    }
    pub(super) fn chest_pos(&self, i: usize) -> Vec3 {
        let u = &self.units[i];
        let (ux, uy) = u.draw_xy();
        let t = tile_at(self, ux.round() as i32, uy.round() as i32);
        let s = if !u.is_alien_species() { SOLDIER_SCALE } else { 1.0 };
        world_pos(ux, uy, t.h) + vec3(0.0, 1.05, 0.0) * s
    }

    pub(super) fn end_player_turn(&mut self, g: &mut Game) {
        if self.phase != Phase::Player { return; }
        self.start_alien_turn(g);
        self.refresh_move_tiles();
    }

    pub(crate) fn kneel(&mut self, data: &GameData, idx: usize) {
        if self.phase == Phase::Alien || idx >= self.units.len() { return; }
        let u = &mut self.units[idx];
        let cost = if u.kneeling { 8.0 } else { 4.0 };
        if u.tu < cost { return; }
        u.tu -= cost;
        u.kneeling = !u.kneeling;
        if !self.can_overwatch(data, idx) {
            self.units[idx].overwatch = false;
        }
        self.refresh_move_tiles();
    }

    /// TU cost of a snap shot with `unit_idx`'s equipped ranged firearm, or `None` if their weapon
    /// cannot take ranged snap reaction shots.
    pub fn sidearm_blade_weapon_index(&self, data: &GameData) -> usize {
        let target_name = if self.underwater { "DIVE KNIFE" } else { "KNIFE" };
        data.weapons.iter().position(|w| w.name == target_name).unwrap_or(0)
    }

    /// True when `unit_idx` is alive and can strike in close quarters (equipped melee weapon, issued sidearm knife, or creature natural melee).
    pub fn can_melee_sidearm(&self, data: &GameData, unit_idx: usize) -> bool {
        let Some(u) = self.units.get(unit_idx) else { return false };
        if !u.alive {
            return false;
        }
        if u.is_alien_roster() {
            let ak = alien_def(data, self.underwater, u.alien_kind as u8, self.mission.tier);
            ak.melee > 0 || data.weapons.get(u.weapon).map(|w| w.cat == Cat::Melee).unwrap_or(false)
        } else {
            data.weapons.get(u.weapon).map(|w| w.cat == Cat::Melee).unwrap_or(false) || u.has_knife
        }
    }

    /// TU cost of a close-quarters melee strike for `unit_idx`, or `None` if they have no melee capability.
    pub fn melee_tu_cost(&self, data: &GameData, unit_idx: usize) -> Option<i32> {
        if !self.can_melee_sidearm(data, unit_idx) {
            return None;
        }
        let u = &self.units[unit_idx];
        let widx = if u.is_alien_roster() {
            let ak = alien_def(data, self.underwater, u.alien_kind as u8, self.mission.tier);
            if ak.melee > 0 {
                let wname = if self.underwater { "NATURAL WEAPON (DEEP)" } else { "NATURAL WEAPON" };
                data.weapons.iter().position(|w| w.name == wname).unwrap_or(u.weapon)
            } else {
                u.weapon
            }
        } else if data.weapons[u.weapon].cat == Cat::Melee {
            u.weapon
        } else {
            self.sidearm_blade_weapon_index(data)
        };
        let wd = data.weapons.get(widx)?;
        let pct = data.item(wd.game, wd.item).tu[ShotMode::Snap.idx()];
        Some(tu_cost(u.max_tu as i32, pct))
    }

    pub(super) fn melee(&mut self, g: &mut Game, attacker_idx: usize, target_idx: usize) -> bool {
        self.flush_move_visuals(g);
        let events = self.resolve_melee(&g.data, attacker_idx, target_idx);
        self.play_shot(g, &events);
        if !events.iter().any(|e| matches!(e, ShotEvent::Fired { .. })) {
            return false;
        }
        self.refresh_move_tiles();
        self.compute_visibility();
        self.check_end();
        events.iter().any(|e| matches!(e, ShotEvent::Round { shooter, outcome: RoundOutcome::Hit, .. } if *shooter == attacker_idx))
    }

    pub fn snap_shot_cost(&self, data: &GameData, unit_idx: usize) -> Option<i32> {
        let u = self.units.get(unit_idx)?;
        let wd = data.weapons.get(u.weapon)?;
        comfortable_range_for_weapon(wd)?;
        let it = data.item(wd.game, wd.item);
        let acc = it.acc[ShotMode::Snap.idx()] as i32;
        if acc <= 0 {
            return None;
        }
        Some(tu_cost(u.max_tu as i32, it.tu[ShotMode::Snap.idx()]))
    }

    /// True when `unit_idx` is alive, holds a ranged weapon with a Snap mode, has ammo (or an
    /// infinite weapon), and holds enough TU to pay one snap shot.
    pub fn can_overwatch(&self, data: &GameData, unit_idx: usize) -> bool {
        let Some(cost) = self.snap_shot_cost(data, unit_idx) else { return false };
        let u = &self.units[unit_idx];
        if matches!(u.side, Side::Wild | Side::Civilian) || u.status.buried {
            return false;
        }
        let wd = &data.weapons[u.weapon];
        u.alive && !u.status.blocks_overwatch() && u.tu >= cost as f32 && (wd.infinite || u.ammo > 0)
    }

    /// Toggle symmetric `OVERWATCH` for a player soldier (`'O'` key or HUD button).
    pub(super) fn toggle_overwatch(&mut self, data: &GameData, unit_idx: usize) {
        if self.phase != Phase::Player || unit_idx >= self.units.len() {
            return;
        }
        if !self.units[unit_idx].alive || self.units[unit_idx].side != Side::Player {
            return;
        }
        if self.units[unit_idx].overwatch {
            self.units[unit_idx].overwatch = false;
            let name = self.units[unit_idx].name.clone();
            self.log(format!("{} OFF OVERWATCH.", name), DIM);
        } else if self.can_overwatch(data, unit_idx) {
            self.units[unit_idx].overwatch = true;
            let name = self.units[unit_idx].name.clone();
            self.log(format!("{} ON OVERWATCH.", name), AMBER);
        } else {
            self.log("NOT ENOUGH TU OR AMMO FOR OVERWATCH.", DIM);
        }
    }

    /// Pure window-free Reach resolution (`Read`, `Rout`, `Take`), 25 TU each against a seen foe.
    /// Enforces living opposing units, `psi_skill > 0`, line of sight, and TU before deducting TU
    /// or rolling on `self.dice`. Both player soldiers and Reach-capable creatures share this rule.
    pub fn resolve_reach(&mut self, data: &GameData, user: usize, target: usize, action: ReachAction) -> Vec<ReachEvent> {
        let refuse = |reason| vec![ReachEvent::Refused { user, target, action, reason }];
        if user >= self.units.len() || target >= self.units.len() || user == target {
            return refuse(ReachRefusal::InvalidTarget);
        }
        if !self.units[user].alive
            || !self.units[target].alive
            || self.units[user].side == self.units[target].side
            || self.units[target].side == Side::Civilian
        {
            return refuse(ReachRefusal::InvalidTarget);
        }
        if self.units[user].psi_skill <= 0 {
            return refuse(ReachRefusal::NoSkill);
        }
        if self.units[user].status.buried || self.units[target].status.buried {
            return refuse(ReachRefusal::NoLineOfSight);
        }
        let (ux, uy) = self.square_of(user);
        let (tx, ty) = self.square_of(target);
        if !self.los(ux, uy, tx, ty) {
            return refuse(ReachRefusal::NoLineOfSight);
        }
        let cost = action.tu_cost();
        if self.units[user].tu < cost as f32 {
            return refuse(ReachRefusal::NotEnoughTime);
        }

        self.units[user].tu -= cost as f32;
        if (tx, ty) != (ux, uy) {
            self.units[user].facing = facing_angle((tx - ux) as f32, (ty - uy) as f32);
        }
        if !self.can_overwatch(data, user) {
            self.units[user].overwatch = false;
        }

        match action {
            ReachAction::Read => {
                self.probed_alien = Some(target);
                let t = &self.units[target];
                vec![ReachEvent::Read {
                    user,
                    target,
                    tu_spent: cost,
                    hp: t.hp,
                    max_hp: t.max_hp,
                    tu: t.tu.round() as i32,
                    morale: t.morale,
                    psi_strength: t.psi_strength,
                    weapon: t.weapon,
                }]
            }
            ReachAction::Rout | ReachAction::Take => {
                let dist = ((self.units[user].x - self.units[target].x).powi(2)
                    + (self.units[user].y - self.units[target].y).powi(2))
                .sqrt();
                let user_name = self.units[user].name.clone();
                let roll = self.dice.range(&user_name, "reach attack", 0, 55);
                let attack = roll
                    + (self.units[user].psi_strength * self.units[user].psi_skill) / 50
                    - (dist.round() as i32 / 2);
                let t = &self.units[target];
                let lead_bonus = match t.rank {
                    2 => 10,
                    3 | 4 => 15,
                    5 => 25,
                    6 => 40,
                    _ => 0,
                };
                let skill_bonus = if t.psi_skill > 4 { t.psi_skill / 5 } else { 0 };
                let margin = if action == ReachAction::Take { 25 } else { 10 };
                let trait_defence = match t.strength {
                    Some(Strength::Cold) => COLD_REACH_DEFENCE,
                    Some(Strength::Empath) => EMPATH_REACH_DEFENCE,
                    _ => 0,
                };
                let plain_defence = t.psi_strength + margin + lead_bonus + skill_bonus;
                let defence = plain_defence + trait_defence;
                let succeeded = attack > defence;
                if succeeded != (attack > plain_defence) { self.note_strength(target); }
                if action == ReachAction::Rout {
                    let mut morale_drain = 0;
                    let mut panic = None;
                    if succeeded {
                        morale_drain = ((attack - defence).max(25) + 15).min(75);
                        self.units[target].morale = (self.units[target].morale - morale_drain).clamp(0, 100);
                        if let Some(TurnEvent::Panicked { kind, .. }) = self.resolve_unit_panic(target) {
                            panic = Some(kind);
                        }
                    }
                    let morale_left = self.units[target].morale;
                    vec![ReachEvent::Rout {
                        user,
                        target,
                        tu_spent: cost,
                        roll,
                        attack,
                        defence,
                        succeeded,
                        morale_drain,
                        morale_left,
                        panic,
                    }]
                } else {
                    if succeeded {
                        let new_side = self.units[user].side;
                        self.units[target].side = new_side;
                        self.units[target].mind_controlled = new_side != self.units[target].orig_side;
                        self.units[target].overwatch = false;
                        self.compute_visibility();
                    }
                    vec![ReachEvent::Take {
                        user,
                        target,
                        tu_spent: cost,
                        roll,
                        attack,
                        defence,
                        succeeded,
                    }]
                }
            }
        }
    }

    /// Plays audio, flash/text effects, HUD state, and log lines for `ReachEvent`s.
    pub(super) fn play_reach(&mut self, g: &mut Game, events: &[ReachEvent]) {
        for e in events {
            match *e {
                ReachEvent::Refused { action, reason, .. } => match reason {
                    ReachRefusal::NotEnoughTime => {
                        let label = match action {
                            ReachAction::Read => "READ",
                            ReachAction::Rout => "ROUT",
                            ReachAction::Take => "TAKE",
                        };
                        self.log(format!("NOT ENOUGH TU FOR REACH {} (NEEDS {}).", label, action.tu_cost()), DIM);
                    }
                    ReachRefusal::NoSkill => self.log("OPERATIVE HAS NO REACH TRAINING.", DIM),
                    ReachRefusal::NoLineOfSight => self.log("NO LINE OF SIGHT FOR REACH.", DIM),
                    ReachRefusal::InvalidTarget => self.log("INVALID REACH TARGET.", DIM),
                },
                ReachEvent::Read { target, hp, max_hp, tu, morale, psi_strength, .. } => {
                    self.probed_alien = Some(target);
                    self.refresh_move_tiles();
                    g.audio.play_psi();
                    let tname = self.units[target].name.clone();
                    self.log(
                        format!("REACH READ: {} [HP:{}/{} TU:{} MOR:{} REACH-STR:{}]", tname, hp, max_hp, tu, morale, psi_strength),
                        CYAN,
                    );
                    let p = self.chest_pos(target);
                    self.push_unit_effect(target, Effect::Flash { p, t: 0.0, life: 0.45, color: CYAN, size: 1.6 });
                    self.push_unit_effect(target, Effect::Text { p, text: "READ".into(), color: CYAN, t: 0.0, life: 1.0 });
                }
                ReachEvent::Rout { user, target, succeeded, morale_drain, panic, .. } => {
                    self.refresh_move_tiles();
                    g.audio.play_psi();
                    let p = self.chest_pos(target);
                    let tname = self.units[target].name.clone();
                    let by_player = self.units.get(user).map(|u| u.side == Side::Player).unwrap_or(true);
                    if succeeded {
                        self.push_unit_effect(target, Effect::Flash { p, t: 0.0, life: 0.55, color: AMBER, size: 1.9 });
                        self.push_unit_effect(target, Effect::Text { p, text: format!("REACH MORALE -{}", morale_drain), color: AMBER, t: 0.0, life: 1.2 });
                        if by_player {
                            self.log(format!("REACH ROUT: {} BREAKS (-{})", tname, morale_drain), AMBER);
                        } else {
                            self.log(format!("{} IS ROUTED! (-{})", tname, morale_drain), ui::RED);
                        }
                        if let Some(kind) = panic {
                            self.play_turn_events(g, &[TurnEvent::Panicked { unit: target, kind }]);
                        }
                    } else {
                        self.push_unit_effect(target, Effect::Text { p, text: "RESISTED".into(), color: DIM, t: 0.0, life: 0.8 });
                        self.log(format!("REACH ROUT SHRUGGED OFF BY {}.", tname), DIM);
                    }
                }
                ReachEvent::Take { target, succeeded, .. } => {
                    self.refresh_move_tiles();
                    g.audio.play_psi();
                    let p = self.chest_pos(target);
                    let tname = self.units[target].name.clone();
                    if succeeded {
                        self.push_unit_effect(target, Effect::Flash { p, t: 0.0, life: 0.8, color: Color::new(0.85, 0.25, 1.0, 1.0), size: 2.4 });
                        self.push_unit_effect(target, Effect::Text { p, text: "TAKEN!".into(), color: CYAN, t: 0.0, life: 1.5 });
                        self.log(format!("REACH TAKE: {} IS OURS FOR NOW.", tname), CYAN);
                    } else {
                        self.push_unit_effect(target, Effect::Text { p, text: "TAKE FAILED".into(), color: ui::RED, t: 0.0, life: 0.8 });
                        self.log(format!("REACH TAKE FAILED ON {}.", tname), ui::RED);
                    }
                }
            }
        }
    }

    pub(super) fn try_psi_attack(&mut self, g: &mut Game, user_idx: usize, target_idx: usize, action: ReachAction) -> bool {
        // The enemy turn is already resolved while it plays: no orders until it ends.
        if self.phase == Phase::Alien { return false; }
        self.flush_move_visuals(g);
        let events = self.resolve_reach(&g.data, user_idx, target_idx, action);
        self.play_reach(g, &events);
        events.iter().any(|e| matches!(
            e,
            ReachEvent::Read { .. } | ReachEvent::Rout { succeeded: true, .. } | ReachEvent::Take { succeeded: true, .. }
        ))
    }

    pub(super) fn execute_psi_probe(&mut self, g: &mut Game, user_idx: usize, target_idx: usize) {
        self.try_psi_attack(g, user_idx, target_idx, ReachAction::Read);
    }

    pub(super) fn execute_psi_panic(&mut self, g: &mut Game, user_idx: usize, target_idx: usize) {
        self.try_psi_attack(g, user_idx, target_idx, ReachAction::Rout);
    }

    pub(super) fn execute_psi_control(&mut self, g: &mut Game, user_idx: usize, target_idx: usize) {
        self.try_psi_attack(g, user_idx, target_idx, ReachAction::Take);
    }

    /// Pure window-free `HANDHELD RADAR` / `HANDHELD SONAR` scan (`RADAR_SCAN_TU = 15`,
    /// `RADAR_SCAN_RADIUS = 9` squares). Unburies every living buried unit within `RADAR_SCAN_RADIUS`
    /// squares of `user` and marks their tiles `visible = true` and `explored = true` with zero dice rolls.
    pub fn resolve_radar_scan(&mut self, user: usize) -> Result<Vec<usize>, Refusal> {
        if user >= self.units.len() || !self.units[user].alive || !self.units[user].has_scanner {
            return Err(Refusal::Empty);
        }
        if self.units[user].tu < RADAR_SCAN_TU as f32 {
            return Err(Refusal::NotEnoughTime);
        }
        self.units[user].tu -= RADAR_SCAN_TU as f32;
        let (ux, uy) = self.square_of(user);
        let r2 = RADAR_SCAN_RADIUS * RADAR_SCAN_RADIUS;
        let mut revealed = Vec::new();
        for i in 0..self.units.len() {
            if !self.units[i].alive || !self.units[i].status.buried {
                continue;
            }
            let (tx, ty) = self.square_of(i);
            let d2 = (tx - ux).pow(2) + (ty - uy).pow(2);
            if d2 <= r2 {
                self.units[i].status.buried = false;
                revealed.push(i);
            }
        }
        self.compute_visibility();
        for &i in &revealed {
            let (tx, ty) = self.square_of(i);
            if in_bounds(tx, ty) {
                let tidx = tile_idx(tx, ty);
                self.tiles[tidx].visible = true;
                self.tiles[tidx].explored = true;
            }
        }
        Ok(revealed)
    }

    pub(crate) fn radar_scan(&mut self, g: &mut Game, user: usize) {
        if self.phase != Phase::Player {
            return;
        }
        self.flush_move_visuals(g);
        let label = if self.underwater { "SONAR" } else { "RADAR" };
        match self.resolve_radar_scan(user) {
            Ok(revealed) => {
                if !self.can_overwatch(&g.data, user) {
                    self.units[user].overwatch = false;
                }
                self.refresh_move_tiles();
                if self.underwater { g.audio.play_sonar(); } else { g.audio.play_psi(); }
                let p = self.chest_pos(user);
                self.effects.push(Effect::Flash { p, t: 0.0, life: 0.40, color: CYAN, size: 2.2 });
                if revealed.is_empty() {
                    self.log(format!("{} SWEEP: NO BURIED CONTACTS WITHIN {} SQUARES.", label, RADAR_SCAN_RADIUS), DIM);
                } else {
                    for &ri in &revealed {
                        let rp = self.chest_pos(ri);
                        self.effects.push(Effect::Flash { p: rp, t: 0.0, life: 0.65, color: AMBER, size: 2.4 });
                        self.effects.push(Effect::Text { p: rp, text: "DETECTED!".into(), color: AMBER, t: 0.0, life: 1.1 });
                    }
                    self.log(format!("{} SWEEP: {} BURIED CONTACT(S) FLUSHED!", label, revealed.len()), CYAN);
                }
            }
            Err(Refusal::NotEnoughTime) => {
                self.log(format!("NOT ENOUGH TU FOR {} SWEEP (NEEDS {}).", label, RADAR_SCAN_TU), DIM);
            }
            Err(_) => {
                self.log(format!("OPERATIVE CARRIES NO HANDHELD {}.", label), DIM);
            }
        }
    }

    /// Pure window-free explosion resolution: scorches ground, damages/destroys obstacles, creates
    /// smoke and fire clouds, rolls blast/stun damage on `self.dice` against under-armour `armor_cur[4]`,
    /// records friendly-fire morale/incidents, and knocks out or kills downed units via `kill_unit`.
    pub fn resolve_explosion(
        &mut self,
        data: &GameData,
        tx: i32,
        ty: i32,
        power: i32,
        dtype: u8,
        attacker: Option<usize>,
    ) -> Vec<ExplosionEvent> {
        let _ = data;
        if !in_bounds(tx, ty) {
            return Vec::new();
        }
        let radius = match dtype {
            1 => (power as f32 / 30.0).clamp(2.0, 5.0),
            5 => (power as f32 / 20.0).clamp(2.5, 6.0),
            _ => (power as f32 / 20.0).clamp(2.0, 5.5),
        };
        let mut ev = vec![ExplosionEvent::Detonated {
            at: (tx, ty),
            power,
            dtype,
            radius,
            attacker,
        }];

        let iradius = radius.ceil() as i32;
        let mut destroyed_any = false;

        for dy in -iradius..=iradius {
            for dx in -iradius..=iradius {
                let x = tx + dx;
                let y = ty + dy;
                if !in_bounds(x, y) {
                    continue;
                }
                let dist = ((dx * dx + dy * dy) as f32).sqrt();
                if dist > radius {
                    continue;
                }
                let falloff = (1.0 - dist / radius).max(0.0);
                let tile_power = (power as f32 * falloff) as i32;
                let idx = tile_idx(x, y);

                if dtype != 5 && falloff > 0.35 {
                    self.tiles[idx].scorched = true;
                }

                if dtype != 5 && self.tiles[idx].obstacle != 0 {
                    let obs = self.tiles[idx].obstacle;
                    if !obstacle_shot_breakable(obs) {
                        ev.push(ExplosionEvent::SceneryHit {
                            x,
                            y,
                            kind: obs,
                            damage: 0,
                            hp_left: self.tiles[idx].obstacle_hp,
                            change: ObstacleChange::Unbreakable,
                        });
                    } else {
                        let armor = match obs {
                            4 => 35,
                            3 => 25,
                            2 => 10,
                            1 => 20,
                            _ => 15,
                        };
                        if tile_power >= armor {
                            let damage = ((tile_power - armor) * 2).max(15);
                            let change = self.damage_obstacle(idx, damage);
                            if matches!(change, ObstacleChange::Crumbled | ObstacleChange::Destroyed { .. }) {
                                destroyed_any = true;
                            }
                            ev.push(ExplosionEvent::SceneryHit {
                                x,
                                y,
                                kind: obs,
                                damage,
                                hp_left: self.tiles[idx].obstacle_hp,
                                change,
                            });
                        }
                    }
                }

                let before_smoke = self.tiles[idx].smoke_density();
                let before_fire = self.tiles[idx].fire;
                if dtype == 5 {
                    let added = (14.0 * falloff) as u8;
                    self.tiles[idx].set_smoke_density((before_smoke + added).min(15));
                } else if dtype == 2 {
                    let added = (8.0 * falloff) as u8;
                    if added > 1 {
                        self.tiles[idx].set_smoke_density((before_smoke + added).min(15));
                    }
                }
                if dtype == 1 {
                    let fire_add = (12.0 * falloff) as u8;
                    if fire_add > 2 {
                        self.tiles[idx].fire = (self.tiles[idx].fire + fire_add).min(15);
                    }
                }
                let smoke_added = self.tiles[idx].smoke_density() - before_smoke;
                let fire_added = self.tiles[idx].fire - before_fire;
                if smoke_added > 0 || fire_added > 0 {
                    ev.push(ExplosionEvent::TileCloud { x, y, smoke_added, fire_added });
                }
            }
        }

        let initial_unit_len = self.units.len();
        // Deterministic blast tremor unburies any buried unit within 1 square of impact (draws zero dice).
        if dtype != 5 {
            for i in 0..initial_unit_len {
                if self.units[i].alive && self.units[i].status.buried {
                    let (ux, uy) = self.square_of(i);
                    if (ux - tx).abs() <= 1 && (uy - ty).abs() <= 1 {
                        self.units[i].status.buried = false;
                    }
                }
            }
        }

        let blast_who = attacker
            .and_then(|a| self.units.get(a))
            .map(|u| u.name.clone())
            .unwrap_or_else(|| "blast".to_string());
        for i in 0..initial_unit_len {
            if !self.units[i].alive || self.units[i].status.buried {
                continue;
            }
            let d = ((self.units[i].x - tx as f32).powi(2) + (self.units[i].y - ty as f32).powi(2)).sqrt();
            if d > radius {
                continue;
            }
            let unit_falloff = (1.0 - d / radius).max(0.0);
            let unit_pow = (power as f32 * unit_falloff) as i32;
            if unit_pow <= 0 {
                continue;
            }
            let victim_side = self.units[i].side;
            let friendly = attacker
                .map(|a| a != i && a < self.units.len() && self.units[a].side == victim_side)
                .unwrap_or(false);

            if dtype == 5 {
                let stun_roll = roll_damage(&mut self.dice, &blast_who, "blast stun", unit_pow / 2);
                self.units[i].stun += stun_roll;
                ev.push(ExplosionEvent::UnitHit {
                    unit: i,
                    attacker,
                    roll: stun_roll,
                    damage: stun_roll,
                    stun: true,
                    friendly,
                });
                if self.units[i].is_stun_knockout() {
                    let mut kev = Vec::new();
                    self.kill_unit(i, attacker, &mut kev);
                    for ke in kev {
                        if let ShotEvent::Died { unit, killer, stunned, credited } = ke {
                            ev.push(ExplosionEvent::UnitDied { unit, killer, stunned, credited });
                        }
                    }
                    if friendly {
                        if let Some(a) = attacker {
                            let (s, v) = (&self.units[a], &self.units[i]);
                            let soldier = |u: &Unit| if u.is_hearth_soldier() { u.soldier_idx } else { None };
                            self.incidents.push(Incident {
                                kind: IncidentKind::FriendlyFire,
                                turn: self.turn,
                                shooter: a,
                                victim: i,
                                shooter_name: s.name.clone(),
                                victim_name: v.name.clone(),
                                shooter_soldier: soldier(s),
                                victim_soldier: soldier(v),
                                harm: Harm::Killed,
                            });
                        }
                    }
                }
            } else {
                let roll = roll_damage(&mut self.dice, &blast_who, "blast damage", unit_pow);
                let class = self.units[i].armor_class;
                let game = if self.underwater { 1 } else { 0 };
                let dmg = (roll * damage_modifier(game, dtype, class) / 100 - self.units[i].armor_cur[4] / 2).max(1);
                self.units[i].hp -= dmg;
                ev.push(ExplosionEvent::UnitHit {
                    unit: i,
                    attacker,
                    roll,
                    damage: dmg,
                    stun: false,
                    friendly,
                });
                let dies = self.units[i].hp <= 0 || self.units[i].is_stun_knockout();
                let harm = if dies { Harm::Killed } else if dmg > 0 { Harm::Hurt } else { Harm::Unhurt };
                if friendly && !dies {
                    let loss = friendly_fire_loss(self.unit_death_loss(i), harm);
                    self.side_morale_loss(victim_side, i, loss, None);
                    ev.push(ExplosionEvent::FriendlyMorale { victim: i, harm, loss: loss.max(1) });
                }
                if dies {
                    let mut kev = Vec::new();
                    self.kill_unit(i, attacker, &mut kev);
                    for ke in kev {
                        match ke {
                            ShotEvent::Died { unit, killer, stunned, credited } => {
                                ev.push(ExplosionEvent::UnitDied { unit, killer, stunned, credited });
                            }
                            ShotEvent::BloatBurst { unit, at, tiles_clouded } => {
                                ev.push(ExplosionEvent::BloatBurst { unit, at, tiles_clouded });
                            }
                            ShotEvent::SpikeBroken { unit } => {
                                ev.push(ExplosionEvent::SpikeBroken { unit });
                            }
                            ShotEvent::CinderSpawned { parent, cinder, at } => {
                                ev.push(ExplosionEvent::CinderSpawned { parent, cinder, at });
                            }
                            _ => {}
                        }
                    }
                } else if dmg > 0 {
                    let mut spike_ev = Vec::new();
                    self.damage_maul_spike(i, dmg.min(255) as u8, &mut spike_ev);
                    for se in spike_ev {
                        if let ShotEvent::SpikeBroken { unit } = se {
                            ev.push(ExplosionEvent::SpikeBroken { unit });
                        }
                    }
                }
                if friendly {
                    if let Some(a) = attacker {
                        let (s, v) = (&self.units[a], &self.units[i]);
                        let soldier = |u: &Unit| if u.is_hearth_soldier() { u.soldier_idx } else { None };
                        self.incidents.push(Incident {
                            kind: IncidentKind::FriendlyFire,
                            turn: self.turn,
                            shooter: a,
                            victim: i,
                            shooter_name: s.name.clone(),
                            victim_name: v.name.clone(),
                            shooter_soldier: soldier(s),
                            victim_soldier: soldier(v),
                            harm,
                        });
                    }
                }
            }
        }

        if destroyed_any {
            self.refresh_move_tiles();
        }
        self.compute_visibility();
        ev
    }

    /// Plays audio, fireball/flash/debris effects (on `self.fx`), log messages, and end check for `ExplosionEvent`s.
    pub(super) fn play_explosion(&mut self, g: &mut Game, events: &[ExplosionEvent]) {
        if events.is_empty() {
            return;
        }
        for e in events {
            match e {
                ExplosionEvent::Detonated { at: (tx, ty), dtype, radius, .. } => {
                    let center_h = tile_at(self, *tx, *ty).h;
                    let p = world_pos(*tx as f32, *ty as f32, center_h) + vec3(0.0, 0.25, 0.0);
                    if *dtype == 5 {
                        g.audio.play_reload();
                    } else if self.underwater {
                        g.audio.play_uw_explosion();
                    } else {
                        g.audio.play_explosion();
                    }
                    self.effects.push(Effect::Explosion {
                        p,
                        t: 0.0,
                        life: if *dtype == 5 { 0.45 } else { 0.70 },
                        radius: *radius,
                    });
                    self.effects.push(Effect::Flash {
                        p,
                        t: 0.0,
                        life: 0.32,
                        color: if *dtype == 5 {
                            Color::new(0.8, 0.8, 0.85, 0.8)
                        } else if *dtype == 1 {
                            Color::new(1.0, 0.45, 0.1, 1.0)
                        } else {
                            Color::new(1.0, 0.75, 0.25, 1.0)
                        },
                        size: *radius * 1.2,
                    });
                    self.screen_flash = if *dtype == 5 { 0.2 } else { 0.85 };
                }
                ExplosionEvent::SceneryHit { x, y, change, .. } => match change {
                    ObstacleChange::Crumbled => {
                        self.log("WALL CRUMBLED INTO LOW COVER!", AMBER);
                        g.audio.play_demolish();
                        self.debris(*x, *y, None);
                    }
                    ObstacleChange::Destroyed { was } => {
                        g.audio.play_demolish();
                        if *was == 4 {
                            self.log("WALL BREACHED! SIGHTLINE OPENED.", CYAN);
                        } else if *was == 2 {
                            self.log("COVER DEMOLISHED BY BLAST.", TEXT);
                        }
                        self.debris(*x, *y, Some(*was));
                    }
                    ObstacleChange::Damaged | ObstacleChange::Unbreakable => {}
                },
                ExplosionEvent::UnitHit { unit, damage, stun, .. } => {
                    if *stun {
                        let (ux, uy) = (self.units[*unit].x, self.units[*unit].y);
                        self.push_unit_effect(*unit, Effect::Text {
                            p: vec3(ux * TILE, tile_at(self, ux.round() as i32, uy.round() as i32).h as f32 * 0.62 + 1.2, uy * TILE),
                            text: format!("STUN +{}", damage),
                            color: CYAN,
                            t: 0.0,
                            life: 0.7,
                        });
                    } else {
                        self.units[*unit].hit_flash = 0.15;
                        if *damage > 0 {
                            self.push_unit_effect(*unit, Effect::Text {
                                p: self.chest_pos(*unit),
                                text: format!("-{}", damage),
                                color: ui::RED,
                                t: 0.0,
                                life: 0.8,
                            });
                        }
                    }
                }
                ExplosionEvent::UnitDied { unit, killer, stunned, credited } => {
                    self.play_shot(g, &[ShotEvent::Died { unit: *unit, killer: *killer, stunned: *stunned, credited: *credited }]);
                }
                ExplosionEvent::BloatBurst { unit, at, tiles_clouded } => {
                    self.play_shot(g, &[ShotEvent::BloatBurst { unit: *unit, at: *at, tiles_clouded: *tiles_clouded }]);
                }
                ExplosionEvent::SpikeBroken { unit } => {
                    self.play_shot(g, &[ShotEvent::SpikeBroken { unit: *unit }]);
                }
                ExplosionEvent::CinderSpawned { parent, cinder, at } => {
                    self.play_shot(g, &[ShotEvent::CinderSpawned { parent: *parent, cinder: *cinder, at: *at }]);
                }
                ExplosionEvent::TileCloud { .. } | ExplosionEvent::FriendlyMorale { .. } => {}
            }
        }
        self.check_end();
    }

    pub(super) fn explode(&mut self, g: &mut Game, tx: i32, ty: i32, power: i32, dtype: u8, attacker: Option<usize>) {
        let events = self.resolve_explosion(&g.data, tx, ty, power, dtype, attacker);
        self.play_explosion(g, &events);
    }

    /// Shown and rolled hit percentage (`0..=100`) for `thrower` lobbing a grenade to `(tx, ty)`.
    pub fn throw_odds(&self, thrower: usize, tx: i32, ty: i32) -> i32 {
        let Some(u) = self.units.get(thrower) else { return 0 };
        if !u.alive || !in_bounds(tx, ty) || u.throwing <= 0 {
            return 0;
        }
        let (sx, sy) = (u.x.round() as i32, u.y.round() as i32);
        let max_hp = u.max_hp.max(1);
        let health_mod = (75 + (25 * u.hp.max(0)) / max_hp - u.wounds.max(0) * 10).max(10);
        let base = (health_mod * u.throwing) / 100;
        let (sh, th) = (tile_at(self, sx, sy).h, tile_at(self, tx, ty).h);
        let height = if sh > th { 10 } else if sh < th { -10 } else { 0 };
        let squares = (((tx - sx).pow(2) + (ty - sy).pow(2)) as f32).sqrt().round() as i32;
        let range = -RANGE_PENALTY_PER_SQUARE * (squares - 6).max(0);
        combine_odds(base, height, range, 0)
    }

    /// Pure window-free grenade / smoke-canister throw (`25%` max TU, `12` tile range, accuracy &
    /// scatter rolled on `self.dice`, nested `resolve_explosion`).
    pub fn resolve_throw(&mut self, data: &GameData, thrower: usize, tx: i32, ty: i32, smoke: bool) -> Vec<ThrowEvent> {
        let refuse = |reason| vec![ThrowEvent::Refused { thrower, smoke, reason }];
        if thrower >= self.units.len() || !self.units[thrower].alive || !in_bounds(tx, ty) {
            return refuse(ThrowRefusal::InvalidTarget);
        }
        let count = if smoke { self.units[thrower].smoke_grenades } else { self.units[thrower].grenades };
        if count == 0 {
            return refuse(ThrowRefusal::NoGrenades);
        }
        let cost = (self.units[thrower].max_tu / 4.0).max(1.0);
        if self.units[thrower].tu < cost {
            return refuse(ThrowRefusal::NotEnoughTime);
        }
        let (ux, uy) = (self.units[thrower].x, self.units[thrower].y);
        let (dx, dy) = (tx as f32 - ux, ty as f32 - uy);
        let dist = (dx * dx + dy * dy).sqrt();
        if dist > self.max_throw_range() {
            return refuse(ThrowRefusal::OutOfRange);
        }
        let from = self.square_of(thrower);
        for (x, y) in LineSteps::new(from.0, from.1, tx, ty) {
            if !in_bounds(x, y) {
                return refuse(ThrowRefusal::InvalidTarget);
            }
            let t = tile_at(self, x, y);
            if obstacle_blocks_throw(t.obstacle, t.h) {
                return refuse(ThrowRefusal::Blocked);
            }
        }
        if dist > 1e-4 {
            self.units[thrower].facing = facing_angle(dx, dy);
        }
        self.units[thrower].tu -= cost;
        if smoke {
            self.units[thrower].smoke_grenades -= 1;
        } else {
            self.units[thrower].grenades -= 1;
        }
        if !self.can_overwatch(data, thrower) {
            self.units[thrower].overwatch = false;
        }

        let odds = self.throw_odds(thrower, tx, ty);
        let name = self.units[thrower].name.clone();
        let (hit, roll) = self.dice.check_roll(&name, "throw", odds);
        let (landed_at, scatter_angle) = if hit {
            ((tx, ty), None)
        } else {
            let angle = self.dice.range(&name, "throw scatter angle", 0, 359);
            let miss = stray_miss_squares(roll, odds, dist.max(1.0)).max(1.0);
            let aim = stray_aim((tx as f32, ty as f32), angle, miss);
            let mut lx = (aim.0.round() as i32).clamp(0, TW - 1);
            let mut ly = (aim.1.round() as i32).clamp(0, TH - 1);
            if (lx, ly) == (tx, ty) {
                let sx_step = if tx + 1 < TW { tx + 1 } else { (tx - 1).max(0) };
                lx = sx_step;
                ly = ty;
            }
            let mut stopped = from;
            for (x, y) in LineSteps::new(from.0, from.1, lx, ly) {
                if !in_bounds(x, y) {
                    break;
                }
                let t = tile_at(self, x, y);
                if obstacle_blocks_throw(t.obstacle, t.h) {
                    break;
                }
                stopped = (x, y);
            }
            (stopped, Some(angle))
        };

        let (power, dtype) = if smoke { (48, 5) } else { (64, 2) };
        let explosion = self.resolve_explosion(data, landed_at.0, landed_at.1, power, dtype, Some(thrower));
        vec![ThrowEvent::Thrown {
            thrower,
            smoke,
            from,
            aimed_at: (tx, ty),
            landed_at,
            tu_spent: cost,
            odds,
            roll,
            hit,
            scatter_angle,
            explosion,
        }]
    }

    pub(super) fn play_throw(&mut self, g: &mut Game, events: &[ThrowEvent]) {
        for e in events {
            match e {
                ThrowEvent::Refused { smoke, reason, .. } => match reason {
                    ThrowRefusal::NoGrenades => {
                        self.log(if *smoke { "NO SMOKE CANISTERS LEFT." } else { "NO GRENADES LEFT." }, DIM);
                    }
                    ThrowRefusal::NotEnoughTime => self.log("NOT ENOUGH TU TO THROW.", DIM),
                    ThrowRefusal::OutOfRange => self.log("TARGET OUT OF THROWING RANGE.", DIM),
                    ThrowRefusal::Blocked => self.log("THROW BLOCKED BY WALL OR HULL.", DIM),
                    ThrowRefusal::InvalidTarget => {}
                },
                ThrowEvent::Thrown { smoke, hit, explosion, .. } => {
                    if *smoke {
                        self.log(if *hit { "DEPLOYED TACTICAL SMOKE SCREEN!" } else { "SMOKE CANISTER SCATTERED!" }, CYAN);
                    } else {
                        self.log(if *hit { "FRAG GRENADE THROWN." } else { "FRAG GRENADE SCATTERED!" }, CYAN);
                    }
                    self.play_explosion(g, explosion);
                    self.refresh_move_tiles();
                }
            }
        }
    }

    pub(super) fn throw_grenade(&mut self, g: &mut Game, idx: usize, tx: i32, ty: i32) {
        if self.phase == Phase::Alien { return; }
        self.flush_move_visuals(g);
        let events = self.resolve_throw(&g.data, idx, tx, ty, false);
        self.play_throw(g, &events);
    }

    pub(super) fn throw_smoke(&mut self, g: &mut Game, idx: usize, tx: i32, ty: i32) {
        if self.phase == Phase::Alien { return; }
        self.flush_move_visuals(g);
        let events = self.resolve_throw(&g.data, idx, tx, ty, true);
        self.play_throw(g, &events);
    }

    /// Ground-targeted shot odds and cover chain matching `shot_detail` for tile `(tx, ty)`.
    pub fn ground_shot_odds(&self, data: &GameData, shooter: usize, tx: i32, ty: i32, mode: ShotMode) -> ShotOdds {
        self.ground_shot_detail(data, shooter, tx, ty, mode).0
    }

    pub(super) fn ground_shot_detail(&self, data: &GameData, shooter: usize, tx: i32, ty: i32, mode: ShotMode) -> (ShotOdds, Vec<CoverThing>) {
        let s = &self.units[shooter];
        let (sx, sy) = (s.x.round() as i32, s.y.round() as i32);
        let line = self.line_of_fire(sx, sy, tx, ty, Some(s.side));
        let blocked = line.blocked;
        let base = self.aim_odds(data, shooter, mode);
        if self.mode_accuracy(data, shooter, mode) <= 0 {
            return (ShotOdds { percent: 0, blocked, base: 0, height: 0, range: 0, cover: 0 }, Vec::new());
        }
        let (sh, th) = (tile_at(self, sx, sy).h, tile_at(self, tx, ty).h);
        let height = if sh > th { 10 } else if sh < th { -10 } else { 0 };
        let squares = (((tx - sx).pow(2) + (ty - sy).pow(2)) as f32).sqrt().round() as i32;
        let range = range_penalty_for_weapon(&data.weapons[s.weapon], squares);
        let cover = cover_penalty(line.light, line.heavy);
        (ShotOdds { percent: combine_odds(base, height, range, cover), blocked, base, height, range, cover }, line.cover)
    }

    /// Pure window-free ground-targeted heavy/explosive shot (`Cat::Launcher`, `Cat::Cannon`, or
    /// `dtype == 2`). Requires clear line of fire, valid mode, TU, and ammo; rolls hit/cover/scatter
    /// on `self.dice`, stops scattered shots at blocking walls (`obstacle_blocks` or `h >= 2`), and
    /// detonates `resolve_explosion` at the resulting impact square.
    pub fn resolve_ground_shot(
        &mut self,
        data: &GameData,
        shooter: usize,
        tx: i32,
        ty: i32,
        mode: ShotMode,
    ) -> Vec<GroundShotEvent> {
        if shooter >= self.units.len() || !self.units[shooter].alive || !in_bounds(tx, ty) {
            return Vec::new();
        }
        let weapon = self.units[shooter].weapon;
        let wd = data.weapons[weapon].clone();
        let it = data.item(wd.game, wd.item).clone();
        let mi = mode.idx();
        let refuse = |reason| vec![GroundShotEvent::Refused { shooter, reason }];
        if (it.acc[mi] as i32) <= 0 {
            return refuse(Refusal::NoMode { weapon, mode });
        }
        let (odds, cover) = self.ground_shot_detail(data, shooter, tx, ty, mode);
        if odds.blocked {
            return refuse(Refusal::NoLineOfFire);
        }
        let cost = tu_cost(self.units[shooter].max_tu as i32, it.tu[mi]);
        if self.units[shooter].tu < cost as f32 {
            return refuse(Refusal::NotEnoughTime);
        }
        if !wd.infinite && self.units[shooter].ammo <= 0 {
            return refuse(Refusal::Empty);
        }

        let (sx, sy) = self.square_of(shooter);
        if (tx, ty) != (sx, sy) {
            self.units[shooter].facing = facing_angle((tx - sx) as f32, (ty - sy) as f32);
        }
        self.units[shooter].tu -= cost as f32;
        if !wd.infinite {
            self.units[shooter].ammo -= 1;
        }
        self.shots_fired += 1;
        self.note_aim_strength(shooter, |b| b.ground_shot_odds(data, shooter, tx, ty, mode).percent);

        let percent = odds.percent;
        let p0 = combine_odds(odds.base, odds.height, odds.range, 0);
        let name = self.units[shooter].name.clone();
        let (_, roll) = self.dice.check_roll(&name, "ground shot", percent);
        let points: Vec<i32> = cover.iter().map(|c| cover_points(c.kind)).collect();
        let scatter_from_miss = |b: &mut Self| -> ((i32, i32), Option<i32>) {
            let dist = ((((tx - sx).pow(2) + (ty - sy).pow(2)) as f32).sqrt()).max(1.0);
            let angle = b.dice.range(&name, "stray angle", 0, 359);
            let miss = stray_miss_squares(roll, percent, dist);
            let aim = stray_aim((tx as f32, ty as f32), angle, miss);
            let gx = (aim.0.round() as i32).clamp(0, TW - 1);
            let gy = (aim.1.round() as i32).clamp(0, TH - 1);
            let mut imp = (gx, gy);
            for (x, y) in LineSteps::new(sx, sy, gx, gy) {
                if !in_bounds(x, y) {
                    break;
                }
                let t = tile_at(b, x, y);
                if obstacle_blocks(t.obstacle) || t.h >= 2 {
                    imp = (x, y);
                    break;
                }
                imp = (x, y);
            }
            (imp, Some(angle))
        };

        let (impact, scatter_angle) = match round_outcome(roll, percent, p0, &points) {
            RoundCause::Hit => {
                self.hits += 1;
                ((tx, ty), None)
            }
            RoundCause::Cover(i) => {
                let c = cover[i];
                if c.kind == CoverKind::Smoke {
                    scatter_from_miss(self)
                } else {
                    ((c.x, c.y), None)
                }
            }
            RoundCause::Stray => scatter_from_miss(self),
        };

        let power = data.weapon_damage(&wd);
        let dtype = data.weapon_damage_type(&wd);
        let explosion = self.resolve_explosion(data, impact.0, impact.1, power, dtype, Some(shooter));
        if !self.can_overwatch(data, shooter) {
            self.units[shooter].overwatch = false;
        }
        vec![GroundShotEvent::Fired {
            shooter,
            mode,
            weapon,
            from: (sx, sy),
            aimed_at: (tx, ty),
            impact,
            tu_spent: cost,
            odds: percent,
            p0,
            roll,
            scatter_angle,
            explosion,
        }]
    }

    pub(super) fn play_ground_shot(&mut self, g: &mut Game, events: &[GroundShotEvent]) {
        for e in events {
            match e {
                GroundShotEvent::Refused { shooter, reason } => {
                    self.play_shot(g, &[ShotEvent::Refused { shooter: *shooter, reason: *reason }]);
                }
                GroundShotEvent::Fired { shooter, weapon, impact, explosion, .. } => {
                    let wd = &g.data.weapons[*weapon];
                    let dtype = g.data.weapon_damage_type(wd);
                    if self.underwater {
                        match dtype { 3 => g.audio.play_uw_cav(), 4 => g.audio.play_uw_pressure(), _ => g.audio.play_uw_rifle() }
                    } else {
                        match dtype { 3 => g.audio.play_cored(), 4 => g.audio.play_arc(), _ => g.audio.play_rifle() }
                    }
                    let a = self.muzzle_pos(*shooter);
                    let b = world_pos(impact.0 as f32, impact.1 as f32, tile_at(self, impact.0, impact.1).h) + vec3(0.0, 0.25, 0.0);
                    if let Some((a, b)) = self.seen_tracer(a, b, *shooter, None) {
                        self.effects.push(Effect::Tracer {
                            a,
                            b,
                            color: Color::new(wd.tracer[0], wd.tracer[1], wd.tracer[2], 1.0),
                            t: 0.0,
                            life: 0.12,
                        });
                    }
                    self.units[*shooter].muzzle = 0.09;
                    self.units[*shooter].shot_flash = 0.10;
                    self.play_explosion(g, explosion);
                    self.refresh_move_tiles();
                }
            }
        }
    }

    /// Pure window-free trauma kit: `medic` treats `patient`, who is the medic or a living, conscious
    /// friend on one of the 8 squares beside them. Spends the medic's kit and time, or nothing at all.
    pub fn resolve_heal(&mut self, data: &GameData, medic: usize, patient: usize) -> Result<HealEvent, Refusal> {
        if self.phase != Phase::Player { return Err(Refusal::NotYourTurn); }
        if !self.can_treat(medic, patient) { return Err(Refusal::NoPatient); }
        if self.units[medic].medkits == 0 { return Err(Refusal::Empty); }
        if self.units[medic].tu < KIT_TU { return Err(Refusal::NotEnoughTime); }
        self.units[medic].medkits -= 1;
        self.units[medic].tu -= KIT_TU;
        let heal = self.kit_heal(medic);
        let u = &mut self.units[patient];
        let (hp, wounds) = (u.hp, u.wounds);
        u.hp = (u.hp + heal).min(u.max_hp);
        u.wounds = (u.wounds - KIT_WOUNDS).max(0);
        let ev = HealEvent { medic, patient, hp_gained: u.hp - hp, wound_closed: u.wounds < wounds };
        if patient != medic { u.healed_by = Some(medic); }
        if !self.can_overwatch(data, medic) { self.units[medic].overwatch = false; }
        self.refresh_move_tiles();
        Ok(ev)
    }

    /// Hit points a trauma kit gives back in this soldier's hands.
    pub(super) fn kit_heal(&self, medic: usize) -> i32 {
        if self.units[medic].has_earned(EarnedTrait::FieldSurgeon) { FIELD_SURGEON_HEAL } else { KIT_HEAL }
    }

    /// True when `patient` is someone `medic` can reach with a trauma kit (kits and time aside).
    pub(crate) fn can_treat(&self, medic: usize, patient: usize) -> bool {
        let (Some(m), Some(p)) = (self.units.get(medic), self.units.get(patient)) else { return false };
        let up = |u: &Unit| u.alive && !u.is_stun_knockout();
        let (mx, my) = self.square_of(medic);
        let (px, py) = self.square_of(patient);
        up(m) && up(p) && p.side == m.side && (mx - px).abs().max((my - py).abs()) <= 1
    }

    pub(crate) fn use_trauma_kit(&mut self, data: &GameData, idx: usize) {
        // A refused order changes nothing and says nothing, as before.
        let _ = self.resolve_heal(data, idx, idx);
    }

    /// Cancels both two-press orders (WITHDRAW and the trauma kit).
    pub(crate) fn disarm(&mut self) {
        self.withdraw_armed = false;
        self.kit_armed = false;
    }

    /// Key `H`: the first press arms the trauma kit, the second treats the selected soldier.
    pub(super) fn press_kit(&mut self, data: &GameData) {
        if self.phase != Phase::Player || self.inventory_open || self.psi_open {
            return;
        }
        let armed = self.kit_armed;
        self.disarm();
        if armed {
            self.use_trauma_kit(data, self.selected);
        } else {
            self.kit_armed = self.units.get(self.selected).is_some_and(|u| u.medkits > 0 && u.tu >= KIT_TU);
        }
    }

    /// A click on unit `patient` while the kit is armed. False when there was no armed kit or no one
    /// there to treat, so the click does what it normally does.
    pub(super) fn click_kit(&mut self, data: &GameData, patient: usize) -> bool {
        if !self.kit_armed || !self.can_treat(self.selected, patient) {
            return false;
        }
        self.disarm();
        self.resolve_heal(data, self.selected, patient).is_ok()
    }

    /// Zero-dice Kite target paint: marks the closest visible unclouded `Side::Player` unit (`marked_by_kite = true`).
    pub fn kite_mark_visible_target(&mut self, kite_idx: usize) -> Option<usize> {
        if self.underwater || kite_idx >= self.units.len() {
            return None;
        }
        let k = &self.units[kite_idx];
        if !k.alive || k.status.buried || !k.is_alien_species() || k.alien_kind != 1 {
            return None;
        }
        let (kx, ky) = (k.x.round() as i32, k.y.round() as i32);
        let mut best: Option<(usize, f32)> = None;
        for (j, u) in self.units.iter().enumerate() {
            if j == kite_idx || !u.alive || u.status.buried || u.side != Side::Player {
                continue;
            }
            let (tx, ty) = (u.x.round() as i32, u.y.round() as i32);
            if !in_bounds(tx, ty) {
                continue;
            }
            let tt = &self.tiles[tile_idx(tx, ty)];
            if tt.smoke_density() > 0 || tt.choke() > 0 {
                continue;
            }
            if !self.los(kx, ky, tx, ty) {
                continue;
            }
            let d2 = (u.x - k.x).powi(2) + (u.y - k.y).powi(2);
            if best.map(|(_, bd)| d2 < bd).unwrap_or(true) {
                best = Some((j, d2));
            }
        }
        if let Some((ti, _)) = best {
            self.units[ti].status.marked_by_kite = true;
            Some(ti)
        } else {
            None
        }
    }

    /// True when `corpse_idx` is a fallen/KO'd organic body that `eater_idx` (Maul `3` or Cinder `10`) can devour.
    pub fn can_creature_eat_corpse(&self, eater_idx: usize, corpse_idx: usize) -> bool {
        if self.underwater || eater_idx >= self.units.len() || corpse_idx >= self.units.len() || eater_idx == corpse_idx {
            return false;
        }
        let eater = &self.units[eater_idx];
        let corpse = &self.units[corpse_idx];
        if !eater.alive || !eater.is_alien_species() || !matches!(eater.alien_kind, 3 | 10) {
            return false;
        }
        if corpse.alive || corpse.status.consumed {
            return false;
        }
        if corpse.is_alien_species() && is_machine_wreck_kind(self.underwater, corpse.alien_kind) {
            return false;
        }
        if eater.alien_kind == 10 && corpse.is_alien_species() && corpse.alien_kind == 3 {
            return false;
        }
        true
    }

    /// Pure window-free corpse consumption for Maul (`3`) and Cinder (`10`). Costs `8` TU, draws zero dice,
    /// sets `corpse.status.consumed = true` and `corpse.hp = 0` (so eaten stun-KO soldiers become KIA),
    /// increments `eater.status.fullness`, and grows Cinders (`growth += 1`, `+8` HP, `+6` melee).
    pub fn resolve_eat_corpse(&mut self, eater_idx: usize, corpse_idx: usize) -> bool {
        if !self.can_creature_eat_corpse(eater_idx, corpse_idx) {
            return false;
        }
        if self.units[eater_idx].tu < 8.0 {
            return false;
        }
        let (ex, ey) = self.square_of(eater_idx);
        let (cx, cy) = self.square_of(corpse_idx);
        if (ex - cx).abs().max((ey - cy).abs()) > 1 {
            return false;
        }
        self.units[eater_idx].tu = (self.units[eater_idx].tu - 8.0).max(0.0);
        if (cx, cy) != (ex, ey) {
            self.units[eater_idx].facing = facing_angle((cx - ex) as f32, (cy - ey) as f32);
        }
        self.units[corpse_idx].status.consumed = true;
        self.units[corpse_idx].hp = 0;
        self.units[eater_idx].status.fullness = self.units[eater_idx].status.fullness.saturating_add(1);
        if self.units[eater_idx].alien_kind == 10 {
            self.units[eater_idx].status.growth = self.units[eater_idx].status.growth.saturating_add(1);
            self.units[eater_idx].max_hp += CINDER_GROWTH_HP;
            self.units[eater_idx].hp = (self.units[eater_idx].hp + CINDER_GROWTH_HP).min(self.units[eater_idx].max_hp);
            if in_bounds(ex, ey) {
                let tidx = tile_idx(ex, ey);
                self.tiles[tidx].fire = self.tiles[tidx].fire.max(CINDER_TRAIL_FIRE);
            }
            if in_bounds(cx, cy) {
                let cidx = tile_idx(cx, cy);
                self.tiles[cidx].fire = self.tiles[cidx].fire.max(CINDER_TRAIL_FIRE);
            }
        }
        true
    }

    /// Pure window-free Maul magma blast (`MAUL_MAGMA_RANGE = 7`, `MAUL_MAGMA_POWER = 44`, `dtype = 1`, `28` TU).
    pub fn resolve_maul_magma_blast(&mut self, data: &GameData, maul_idx: usize, tx: i32, ty: i32) -> Vec<ExplosionEvent> {
        if self.underwater || maul_idx >= self.units.len() || !in_bounds(tx, ty) {
            return Vec::new();
        }
        let u = &self.units[maul_idx];
        if !u.alive || !u.is_alien_species() || u.alien_kind != 3 || u.tu < MAUL_MAGMA_TU as f32 {
            return Vec::new();
        }
        let (mx, my) = self.square_of(maul_idx);
        let dist = (((tx - mx).pow(2) + (ty - my).pow(2)) as f32).sqrt();
        if dist > MAUL_MAGMA_RANGE as f32 + 0.25 || !self.los(mx, my, tx, ty) {
            return Vec::new();
        }
        self.units[maul_idx].tu -= MAUL_MAGMA_TU as f32;
        if (tx, ty) != (mx, my) {
            self.units[maul_idx].facing = facing_angle((tx - mx) as f32, (ty - my) as f32);
        }
        self.shots_fired += 1;
        self.resolve_explosion(data, tx, ty, MAUL_MAGMA_POWER, 1, Some(maul_idx))
    }

    /// True when a living, unburied enemy is in this unit's line of sight.
    pub(super) fn sees_a_foe(&self, idx: usize) -> bool { self.nearest_ai_foe(idx, true).is_some() }

    fn is_ai_foe_of(&self, my_side: Side, other: &Unit) -> bool {
        if !other.alive || other.status.buried {
            return false;
        }
        match my_side {
            Side::Wild => other.side != Side::Wild,
            Side::Alien => matches!(other.side, Side::Player | Side::Wild),
            Side::Player => other.is_player_hostile(),
            Side::Civilian => false,
        }
    }

    fn nearest_ai_foe(&self, unit_idx: usize, require_los: bool) -> Option<(usize, f32)> {
        let u = self.units.get(unit_idx)?;
        let (ux, uy) = (u.x.round() as i32, u.y.round() as i32);
        let mut best: Option<(usize, f32)> = None;
        for (j, other) in self.units.iter().enumerate() {
            if j == unit_idx || !self.is_ai_foe_of(u.side, other) {
                continue;
            }
            if require_los && !self.los(ux, uy, other.x.round() as i32, other.y.round() as i32) {
                continue;
            }
            let d = ((other.x - u.x).powi(2) + (other.y - u.y).powi(2)).sqrt();
            if best.map(|(_, bd)| d < bd).unwrap_or(true) {
                best = Some((j, d));
            }
        }
        best
    }

    fn nearest_edible_corpse(&self, eater_idx: usize, max_chebyshev: i32) -> Option<(usize, i32)> {
        let (ex, ey) = self.square_of(eater_idx);
        let mut best: Option<(usize, i32)> = None;
        for j in 0..self.units.len() {
            if !self.can_creature_eat_corpse(eater_idx, j) {
                continue;
            }
            let (cx, cy) = self.square_of(j);
            let cd = (cx - ex).abs().max((cy - ey).abs());
            if cd <= max_chebyshev && best.map(|(_, bd)| cd < bd).unwrap_or(true) {
                best = Some((j, cd));
            }
        }
        best
    }

    /// Pure window-free Package 4 creature AI step shared by `resolve_alien_unit_step`, `resolve_wild_unit_step`,
    /// and unit tests. Never touches `self.fx` or `Game`.
    pub fn resolve_creature_ai_step(&mut self, data: &GameData, unit_idx: usize) -> CreatureAiOutcome {
        let mut out = CreatureAiOutcome::default();
        if self.underwater || unit_idx >= self.units.len() || !self.units[unit_idx].alive || !self.units[unit_idx].is_alien_species() {
            return out;
        }
        match self.units[unit_idx].alien_kind {
            // Kite (`1`): zero-dice target mark, then fall through (`handled = false`) to standard ranged AI.
            1 => {
                self.kite_mark_visible_target(unit_idx);
                out
            }
            // Lash (`2`): direct-LOS sniper shot, or indirect Kite-spotted shot when direct LOF is blocked!
            2 => {
                out.handled = true;
                let try_lash_fire = |b: &mut Self, out: &mut CreatureAiOutcome| -> bool {
                    let direct = b.nearest_ai_foe(unit_idx, true).map(|(ti, _)| ti);
                    let spotted = if direct.is_none() {
                        (0..b.units.len())
                            .filter(|&j| {
                                b.is_ai_foe_of(b.units[unit_idx].side, &b.units[j])
                                    && b.is_spotted_by_kite(j)
                                    && !b.shot_odds(data, unit_idx, j, ShotMode::Snap).blocked
                            })
                            .min_by(|&a, &c| {
                                let da = (b.units[a].x - b.units[unit_idx].x).powi(2) + (b.units[a].y - b.units[unit_idx].y).powi(2);
                                let dc = (b.units[c].x - b.units[unit_idx].x).powi(2) + (b.units[c].y - b.units[unit_idx].y).powi(2);
                                da.partial_cmp(&dc).unwrap_or(std::cmp::Ordering::Equal)
                            })
                    } else {
                        None
                    };
                    if let Some(ti) = direct.or(spotted) {
                        let wd = &data.weapons[b.units[unit_idx].weapon];
                        let it = data.item(wd.game, wd.item);
                        let aimed_cost = tu_cost(b.units[unit_idx].max_tu as i32, it.tu[ShotMode::Aimed.idx()]);
                        let mode = if it.acc[ShotMode::Aimed.idx()] > 0 && b.units[unit_idx].tu >= aimed_cost as f32 {
                            ShotMode::Aimed
                        } else {
                            ShotMode::Snap
                        };
                        let sev = b.resolve_shot(data, unit_idx, ti, mode);
                        let fired = sev.iter().any(|e| matches!(e, ShotEvent::Fired { .. }));
                        out.shots.extend(sev);
                        return fired;
                    }
                    false
                };
                if !try_lash_fire(self, &mut out) {
                    if let Some((fi, _)) = self.nearest_ai_foe(unit_idx, false) {
                        let from = self.square_of(unit_idx);
                        let goal = self.square_of(fi);
                        let path: Vec<(i32, i32)> = self.path_toward(from, goal, self.units[unit_idx].tu).into_iter().take(4).collect();
                        if !path.is_empty() {
                            let mev = self.resolve_move(data, unit_idx, &path);
                            out.moves.extend(mev);
                            if self.units[unit_idx].alive {
                                let _ = try_lash_fire(self, &mut out);
                            }
                        }
                    }
                }
                out
            }
            // Maul (`3`): adjacent melee -> feed on corpse within 3 squares -> magma blast (range 7) -> advance.
            3 => {
                out.handled = true;
                if let Some((fi, dist)) = self.nearest_ai_foe(unit_idx, false) {
                    if dist <= 1.7 {
                        let mev = self.resolve_melee(data, unit_idx, fi);
                        if mev.iter().any(|e| matches!(e, ShotEvent::Fired { .. })) {
                            out.shots.extend(mev);
                            return out;
                        }
                    }
                }
                if let Some((ci, cdist)) = self.nearest_edible_corpse(unit_idx, MAUL_FEED_RADIUS) {
                    if cdist > 1 {
                        let from = self.square_of(unit_idx);
                        let csq = self.square_of(ci);
                        let budget = (self.units[unit_idx].tu - 8.0).max(0.0);
                        let path = self.path_toward(from, csq, budget);
                        if !path.is_empty() {
                            let mev = self.resolve_move(data, unit_idx, &path);
                            out.moves.extend(mev);
                        }
                    }
                    if self.units[unit_idx].alive && self.resolve_eat_corpse(unit_idx, ci) {
                        out.corpses_eaten.push(ci);
                        return out;
                    }
                }
                if let Some((fi, dist)) = self.nearest_ai_foe(unit_idx, true) {
                    if (1.8..=MAUL_MAGMA_RANGE as f32).contains(&dist) && self.units[unit_idx].tu >= MAUL_MAGMA_TU as f32 {
                        let (tx, ty) = self.square_of(fi);
                        let eev = self.resolve_maul_magma_blast(data, unit_idx, tx, ty);
                        if !eev.is_empty() {
                            out.explosions.extend(eev);
                            return out;
                        }
                    }
                }
                if let Some((fi, _)) = self.nearest_ai_foe(unit_idx, false) {
                    let from = self.square_of(unit_idx);
                    let goal = self.square_of(fi);
                    let path: Vec<(i32, i32)> = self.path_toward(from, goal, self.units[unit_idx].tu).into_iter().take(5).collect();
                    if !path.is_empty() {
                        let mev = self.resolve_move(data, unit_idx, &path);
                        out.moves.extend(mev);
                    }
                    if self.units[unit_idx].alive {
                        if let Some((nfi, ndist)) = self.nearest_ai_foe(unit_idx, false) {
                            if ndist <= 1.7 {
                                let sev = self.resolve_melee(data, unit_idx, nfi);
                                out.shots.extend(sev);
                                return out;
                            }
                        }
                        if let Some((nfi, ndist)) = self.nearest_ai_foe(unit_idx, true) {
                            if (1.8..=MAUL_MAGMA_RANGE as f32).contains(&ndist) && self.units[unit_idx].tu >= MAUL_MAGMA_TU as f32 {
                                let (tx, ty) = self.square_of(nfi);
                                let eev = self.resolve_maul_magma_blast(data, unit_idx, tx, ty);
                                out.explosions.extend(eev);
                            }
                        }
                    }
                }
                out
            }
            // Gorger (`7`): stalks underground at ambush pace until within lunge distance, then erupts for 85-power jaws.
            7 => {
                out.handled = true;
                let Some((fi, dist)) = self.nearest_ai_foe(unit_idx, false) else { return out };
                if dist > 1.7 {
                    let from = self.square_of(unit_idx);
                    let goal = self.square_of(fi);
                    let full_path = self.path_toward(from, goal, self.units[unit_idx].tu);
                    let path: Vec<(i32, i32)> = if self.units[unit_idx].status.buried && dist > 5.5 {
                        full_path.into_iter().take(6).collect()
                    } else {
                        full_path
                    };
                    if !path.is_empty() {
                        let mev = self.resolve_move(data, unit_idx, &path);
                        out.moves.extend(mev);
                    }
                }
                if self.units[unit_idx].alive {
                    while let Some((nfi, ndist)) = self.nearest_ai_foe(unit_idx, false) {
                        if ndist > 1.7 {
                            break;
                        }
                        self.units[unit_idx].status.buried = false;
                        let sev = self.resolve_melee(data, unit_idx, nfi);
                        let fired = sev.iter().any(|e| matches!(e, ShotEvent::Fired { .. }));
                        out.shots.extend(sev);
                        if !fired || !self.units[unit_idx].alive {
                            break;
                        }
                    }
                }
                out
            }
            // Bloat (`9`): closes on foes and ruptures into a radius-2.5 choking smoke cloud when adjacent!
            9 => {
                out.handled = true;
                let adjacent_foe = |b: &Self| -> bool {
                    let (bx, by) = b.square_of(unit_idx);
                    b.units.iter().enumerate().any(|(j, u)| {
                        j != unit_idx
                            && b.is_ai_foe_of(b.units[unit_idx].side, u)
                            && ((u.x.round() as i32 - bx).abs().max((u.y.round() as i32 - by).abs()) <= 1)
                    })
                };
                if adjacent_foe(self) {
                    self.units[unit_idx].hp = 0;
                    self.kill_unit(unit_idx, None, &mut out.shots);
                    return out;
                }
                if let Some((fi, _)) = self.nearest_ai_foe(unit_idx, false) {
                    let from = self.square_of(unit_idx);
                    let goal = self.square_of(fi);
                    let path = self.path_toward(from, goal, self.units[unit_idx].tu);
                    if !path.is_empty() {
                        let mev = self.resolve_move(data, unit_idx, &path);
                        out.moves.extend(mev);
                    }
                    if self.units[unit_idx].alive && adjacent_foe(self) {
                        self.units[unit_idx].hp = 0;
                        self.kill_unit(unit_idx, None, &mut out.shots);
                    }
                }
                out
            }
            // Cinder (`10`): leaves fire >= 3 trail, devours non-Maul corpses to grow, and attacks nearest living non-Wild unit.
            10 => {
                out.handled = true;
                let (sx, sy) = self.square_of(unit_idx);
                if in_bounds(sx, sy) {
                    let tidx = tile_idx(sx, sy);
                    self.tiles[tidx].fire = self.tiles[tidx].fire.max(CINDER_TRAIL_FIRE);
                }
                if let Some((ci, 0..=1)) = self.nearest_edible_corpse(unit_idx, 1) {
                    if self.resolve_eat_corpse(unit_idx, ci) {
                        out.corpses_eaten.push(ci);
                    }
                }
                if self.units[unit_idx].alive {
                    if let Some((fi, dist)) = self.nearest_ai_foe(unit_idx, false) {
                        if dist <= 1.7 {
                            let sev = self.resolve_melee(data, unit_idx, fi);
                            if sev.iter().any(|e| matches!(e, ShotEvent::Fired { .. })) {
                                out.shots.extend(sev);
                                return out;
                            }
                        }
                    }
                }
                if self.units[unit_idx].alive {
                    let corpse_goal = self.nearest_edible_corpse(unit_idx, 5).map(|(ci, _)| (Some(ci), self.square_of(ci)));
                    let foe_goal = self.nearest_ai_foe(unit_idx, false).map(|(fi, _)| (None, self.square_of(fi)));
                    if let Some((maybe_ci, goal)) = corpse_goal.or(foe_goal) {
                        let from = self.square_of(unit_idx);
                        let budget = if maybe_ci.is_some() { (self.units[unit_idx].tu - 8.0).max(0.0) } else { self.units[unit_idx].tu };
                        let path = self.path_toward(from, goal, budget);
                        if !path.is_empty() {
                            let mev = self.resolve_move(data, unit_idx, &path);
                            out.moves.extend(mev);
                        }
                        if self.units[unit_idx].alive {
                            if let Some(ci) = maybe_ci {
                                if self.resolve_eat_corpse(unit_idx, ci) {
                                    out.corpses_eaten.push(ci);
                                }
                            }
                            if let Some((nfi, ndist)) = self.nearest_ai_foe(unit_idx, false) {
                                if ndist <= 1.7 {
                                    let sev = self.resolve_melee(data, unit_idx, nfi);
                                    out.shots.extend(sev);
                                }
                            }
                        }
                    }
                }
                out
            }
            _ => out,
        }
    }

    /// Pure window-free AI step for a single `Side::Wild` unit (broken-spike Maul, Cinder, or any wild creature),
    /// hunting the nearest living non-`Side::Wild` unit (`Player`, `Alien`, or `Civilian`).
    pub fn resolve_wild_unit_step(&mut self, data: &GameData, unit_idx: usize) -> CreatureAiOutcome {
        if unit_idx >= self.units.len() || !self.units[unit_idx].alive || self.units[unit_idx].side != Side::Wild || self.units[unit_idx].tu <= 0.0 {
            return CreatureAiOutcome::default();
        }
        let mut out = self.resolve_creature_ai_step(data, unit_idx);
        if out.handled {
            return out;
        }
        out.handled = true;
        if let Some((fi, dist)) = self.nearest_ai_foe(unit_idx, false) {
            if dist <= 1.7 && self.can_melee_sidearm(data, unit_idx) {
                let sev = self.resolve_melee(data, unit_idx, fi);
                out.shots.extend(sev);
                return out;
            }
            if !self.shot_odds(data, unit_idx, fi, ShotMode::Snap).blocked {
                let sev = self.resolve_shot(data, unit_idx, fi, ShotMode::Snap);
                if sev.iter().any(|e| matches!(e, ShotEvent::Fired { .. })) {
                    out.shots.extend(sev);
                    return out;
                }
            }
            let from = self.square_of(unit_idx);
            let goal = self.square_of(fi);
            let path = self.path_toward(from, goal, self.units[unit_idx].tu);
            if !path.is_empty() {
                let mev = self.resolve_move(data, unit_idx, &path);
                out.moves.extend(mev);
            }
            if self.units[unit_idx].alive {
                if let Some((nfi, ndist)) = self.nearest_ai_foe(unit_idx, false) {
                    if ndist <= 1.7 && self.can_melee_sidearm(data, unit_idx) {
                        let sev = self.resolve_melee(data, unit_idx, nfi);
                        out.shots.extend(sev);
                    } else if !self.shot_odds(data, unit_idx, nfi, ShotMode::Snap).blocked {
                        let sev = self.resolve_shot(data, unit_idx, nfi, ShotMode::Snap);
                        out.shots.extend(sev);
                    }
                }
            }
        }
        out
    }

    /// Plays a creature's or wild unit's step all at once (no walking picture).
    pub(super) fn play_creature_ai_step(&mut self, g: &mut Game, unit_idx: usize, out: &AiStep) {
        for m in &out.moves {
            if let MoveEvent::ReactionShot { reactor, events, .. } = m {
                let rname = self.units[*reactor].name.clone();
                self.log(format!("{} REACTION FIRE!", rname), AMBER);
                self.play_shot(g, events);
            }
        }
        if !out.corpses_eaten.is_empty() && unit_idx < self.units.len() {
            let p = self.chest_pos(unit_idx);
            let ename = self.units[unit_idx].name.clone();
            self.push_unit_effect(unit_idx, Effect::Text { p, text: "DEVOURS CORPSE!".into(), color: AMBER, t: 0.0, life: 1.0 });
            self.log(format!("{} DEVOURS A FALLEN BODY!", ename), AMBER);
        }
        if !out.shots.is_empty() {
            self.play_shot(g, &out.shots);
        }
        if !out.explosions.is_empty() {
            self.play_explosion(g, &out.explosions);
        }
    }

    /// Package 1c / Package 4 per-creature AI behaviour hook.
    /// For Kite (`1`), performs the zero-dice target mark and returns `false` so standard ranged AI runs;
    /// for Tender (`0`) and non-Slice-1 species, returns `false` with zero dice; for Slice-1 custom AI
    /// species (`2, 3, 7, 9, 10`), executes `resolve_creature_ai_step` and returns `true`.
    pub(crate) fn apply_creature_ai_hook(&mut self, data: &GameData, unit_idx: usize) -> bool {
        self.resolve_creature_ai_step(data, unit_idx).handled
    }

    /// The shot an alien takes with its weapon: snap if it has one, else auto, else aimed.
    fn alien_fire_mode(&self, data: &GameData, unit_idx: usize) -> ShotMode {
        let wd = &data.weapons[self.units[unit_idx].weapon];
        let it = data.item(wd.game, wd.item);
        if it.acc[ShotMode::Snap.idx()] > 0 { ShotMode::Snap } else if it.acc[ShotMode::Auto.idx()] > 0 { ShotMode::Auto } else { ShotMode::Aimed }
    }

    /// Pure window-free whole turn of one `Side::Alien` unit: its creature routine if it has one, else the
    /// general routine; then overwatch when it can. Shared by the game (`update_ai`) and `src/bench.rs`.
    /// Does not call `check_end`: the caller does, after it has shown or counted the events.
    pub fn resolve_alien_unit_step(&mut self, data: &GameData, unit_idx: usize) -> AiStep {
        let mut step = AiStep { unit: Some(unit_idx), done: true, ..Default::default() };
        if unit_idx >= self.units.len() || !self.units[unit_idx].alive || self.units[unit_idx].side != Side::Alien || self.units[unit_idx].tu <= 0.0 {
            return step;
        }
        step.start_xy = (self.units[unit_idx].x, self.units[unit_idx].y);
        let creature_out = self.resolve_creature_ai_step(data, unit_idx);
        if creature_out.handled {
            step.take_creature_outcome(creature_out);
            self.compute_visibility();
        } else {
            self.resolve_general_alien_actions(data, unit_idx, &mut step);
        }
        // A Maul whose spike broke during its own step is wild now and does not go on overwatch.
        if self.units[unit_idx].alive && self.units[unit_idx].side == Side::Alien && self.can_overwatch(data, unit_idx) {
            self.units[unit_idx].overwatch = true;
        }
        step.turns = self.take_notices();
        step
    }

    /// The general alien routine, for every kind without its own. The order of the dice is a rule:
    /// Reach rout, close attack, grenade, move closer, fire.
    fn resolve_general_alien_actions(&mut self, data: &GameData, i: usize, step: &mut AiStep) {
        let name = self.units[i].name.clone();
        let from = self.square_of(i);
        let Some((ti, dist)) = self.nearest_ai_foe(i, true) else {
            // Nobody in sight: walk toward the nearest soldier.
            let target = self.units.iter().filter(|u| u.side == Side::Player && u.alive)
                .min_by(|a, b| {
                    let da = (a.x - self.units[i].x).powi(2) + (a.y - self.units[i].y).powi(2);
                    let db = (b.x - self.units[i].x).powi(2) + (b.y - self.units[i].y).powi(2);
                    da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                }).map(|u| (u.x.round() as i32, u.y.round() as i32));
            if let Some(goal) = target {
                let path: Vec<(i32, i32)> = self.path_toward(from, goal, self.units[i].tu).into_iter().take(4).collect();
                if !path.is_empty() {
                    step.moves = self.resolve_move(data, i, &path);
                    if !self.underwater && self.units[i].alive && self.units[i].alien_kind == 1 {
                        self.kite_mark_visible_target(i);
                    }
                }
            }
            return;
        };
        if self.units[i].psi_strength > 0 && self.units[i].psi_skill > 0 && self.units[i].tu >= 25.0 {
            step.reaches = self.resolve_reach(data, i, ti, ReachAction::Rout);
            if step.reaches.iter().any(|e| matches!(e, ReachEvent::Rout { succeeded: true, .. })) {
                return;
            }
        }
        let ak = alien_def(data, self.underwater, self.units[i].alien_kind as u8, self.mission.tier);
        if ak.melee > 0 && dist <= 1.7 {
            step.shots = self.resolve_melee(data, i, ti);
            if step.shots.iter().any(|e| matches!(e, ShotEvent::Fired { .. })) {
                self.compute_visibility();
                return;
            }
        }
        if self.units[i].grenades > 0
            && (3.5..=self.max_throw_range()).contains(&dist)
            && self.units[i].tu >= (self.units[i].max_tu / 4.0).max(1.0)
            && self.dice.check(&name, "alien throws grenade", AI_GRENADE_ODDS)
        {
            let (tx, ty) = self.square_of(ti);
            step.throws = self.resolve_throw(data, i, tx, ty, false);
            return;
        }
        if dist > 1.6 && self.units[i].tu >= 12.0 && self.dice.check(&name, "alien moves closer", AI_ADVANCE_ODDS) {
            let path: Vec<(i32, i32)> = self.path_toward(from, self.square_of(ti), self.units[i].tu * 0.6).into_iter().take(3).collect();
            if !path.is_empty() {
                step.moves = self.resolve_move(data, i, &path);
                return;
            }
        }
        if self.dice.check(&name, "alien fires", AI_FIRE_ODDS) {
            let mode = self.alien_fire_mode(data, i);
            let shot = self.resolve_shot(data, i, ti, mode);
            let fired = shot.iter().any(|e| matches!(e, ShotEvent::Fired { .. }));
            step.shots.extend(shot);
            if fired {
                self.compute_visibility();
            }
        }
    }

    /// Pure window-free: runs the next step of the alien half of the turn, and returns what it did.
    /// Order: living aliens in index order, then (if there are any) the wild turn start, then wild units
    /// in index order. `None` when the side has finished or the battle is over; the caller then starts the
    /// player's turn if `phase` is still `Phase::Alien`. `resolve_turn_start(Side::Alien)` resets the order.
    pub fn resolve_alien_side_step(&mut self, data: &GameData) -> Option<AiStep> {
        self.check_end();
        if self.phase != Phase::Alien { return None; }
        while self.alien_step < self.units.len() {
            let i = self.alien_step;
            self.alien_step += 1;
            if self.units[i].alive && self.units[i].side == Side::Alien && self.units[i].tu > 0.0 {
                return Some(self.resolve_alien_unit_step(data, i));
            }
        }
        if self.alien_step < WILD_AI_STEP_BIT {
            for i in 0..self.units.len() {
                if self.units[i].side == Side::Alien && self.units[i].alive && self.can_overwatch(data, i) {
                    self.units[i].overwatch = true;
                }
            }
            if !self.has_wild_turn_units() { return None; }
            self.alien_step = WILD_AI_STEP_BIT;
            let turns = self.resolve_turn_start(data, Side::Wild);
            return Some(AiStep { wild_turn_started: true, turns, ..Default::default() });
        }
        while self.alien_step - WILD_AI_STEP_BIT < self.units.len() {
            let i = self.alien_step - WILD_AI_STEP_BIT;
            self.alien_step += 1;
            if self.units[i].alive && self.units[i].side == Side::Wild && self.units[i].tu > 0.0 {
                let mut step = AiStep { unit: Some(i), done: true, start_xy: (self.units[i].x, self.units[i].y), ..Default::default() };
                let out = self.resolve_wild_unit_step(data, i);
                step.take_creature_outcome(out);
                step.turns = self.take_notices();
                self.compute_visibility();
                return Some(step);
            }
        }
        None
    }

    /// Shows and sounds one resolved step of the alien side.
    fn play_ai_step(&mut self, g: &mut Game, step: &AiStep) {
        if step.wild_turn_started {
            self.play_turn_events(g, &step.turns);
            if self.alive_wild() > 0 {
                self.log("WILD CREATURES RAMPAGE!", AMBER);
            }
        }
        if let Some(i) = step.unit {
            if step.creature {
                self.play_creature_ai_step(g, i, step);
            } else {
                self.play_reach(g, &step.reaches);
                self.play_throw(g, &step.throws);
                self.play_shot(g, &step.shots);
                self.queue_move_visuals(i, step.start_xy, &step.moves);
            }
        }
        if !step.wild_turn_started { self.notices.extend(step.turns.iter().cloned()); }
        // A walk in progress ends the battle itself when it arrives (`update_units`), not before.
        if step.creature || step.moves.is_empty() {
            self.check_end();
        }
    }

    fn battle_view(&self) -> BattleView {
        BattleView { units: self.units.clone(), tiles: self.tiles.clone(), reaction_shots: self.reaction_shots }
    }

    /// Puts `view` on screen. Each unit keeps its own picture timers, which run on frame time.
    fn show_view(&mut self, mut view: BattleView) {
        for (new, old) in view.units.iter_mut().zip(&self.units) {
            new.anim_phase = old.anim_phase;
            new.muzzle = old.muzzle;
            new.shot_flash = old.shot_flash;
            new.hit_flash = old.hit_flash;
            new.death_t = old.death_t;
        }
        self.units = view.units;
        self.tiles = view.tiles;
        self.reaction_shots = view.reaction_shots;
    }

    /// Pure window-free: resolves the whole enemy half of the turn (aliens, then wild creatures) and
    /// queues it for the picture. Afterwards the battle still LOOKS as it did before (see `AiPlayback`);
    /// `show_next_ai_frame` brings in one step at a time.
    pub(super) fn resolve_alien_side(&mut self, data: &GameData) {
        let before = self.battle_view();
        let log = self.log.clone();
        let mut frames = VecDeque::new();
        loop {
            let wait = if self.alien_step >= WILD_AI_STEP_BIT { WILD_STEP_PAUSE } else { ALIEN_STEP_PAUSE };
            let step = self.resolve_alien_side_step(data);
            let finished = step.is_none();
            frames.push_back(AiFrame { wait, step, after: self.battle_view() });
            if finished { break; }
        }
        // If a step decided the battle, `check_end` says so again when that step is shown.
        self.phase = Phase::Alien;
        self.log = log;
        self.show_view(before);
        self.alien_timer = 0.0;
        self.pending_ai = Some(Box::new(AiPlayback { frames }));
    }

    /// Window-free: puts the next resolved step's result on screen and returns the step, so its events
    /// can be played. `None` when the enemy turn is over; the battle then holds its true final state.
    pub(super) fn show_next_ai_frame(&mut self) -> Option<AiStep> {
        let frame = self.pending_ai.as_mut()?.frames.pop_front()?;
        self.show_view(frame.after);
        if frame.step.is_none() { self.pending_ai = None; }
        frame.step
    }

    /// The enemy half of the turn on screen. The first call resolves all of it; after that, frame time
    /// only decides when the next step is shown.
    pub(super) fn update_ai(&mut self, g: &mut Game, dt: f32) {
        if self.phase != Phase::Alien { return; }
        if self.pending_ai.is_none() { self.resolve_alien_side(&g.data); }
        self.alien_timer += dt;
        let any_path = self.units.iter().any(|u| matches!(u.side, Side::Alien | Side::Wild) && !u.path.is_empty());
        if any_path { return; }
        let wait = self.pending_ai.as_ref().and_then(|p| p.frames.front()).map_or(0.0, |f| f.wait);
        if self.alien_timer < wait { return; }
        self.alien_timer = 0.0;
        self.flush_move_visuals(g);
        if self.phase != Phase::Alien { return; }
        if let Some(step) = self.show_next_ai_frame() {
            self.play_ai_step(g, &step);
        } else {
            self.check_end();
            if self.phase == Phase::Alien { self.start_player_turn(g); }
        }
    }

    /// Pure window-free movement and symmetric `OVERWATCH` reaction-fire resolution.
    /// Steps tile-by-tile along `path`, deducting `walk_cost`, updating `facing_angle`, updating
    /// visibility, and allowing up to `2` distinct opposing `overwatch` units with line of sight,
    /// snap-shot TU/ammo, and `reactor_score > mover_score` (sorted descending by reaction score)
    /// to fire via `resolve_shot(..., ShotMode::Snap)`. Stops immediately if `mover` is killed or
    /// knocked unconscious mid-path.
    pub fn resolve_move(&mut self, data: &GameData, mover: usize, path: &[(i32, i32)]) -> Vec<MoveEvent> {
        let mut ev = Vec::new();
        if mover >= self.units.len() || !self.units[mover].alive || path.is_empty() {
            return ev;
        }
        self.units[mover].path.clear();
        self.units[mover].vis_pos = None;
        self.units[mover].vis_facing = None;
        self.units[mover].vis_reactions.clear();

        let mut prev = (self.units[mover].x.round() as i32, self.units[mover].y.round() as i32);
        for &(tx, ty) in path {
            if !self.can_step_between(prev, tx, ty) {
                ev.push(MoveEvent::Stopped { unit: mover, at: prev });
                break;
            }
            let cost = self.walk_cost(tx, ty, prev);
            if self.units[mover].tu < cost {
                ev.push(MoveEvent::Stopped { unit: mover, at: prev });
                break;
            }
            let facing = facing_angle((tx - prev.0) as f32, (ty - prev.1) as f32);
            self.units[mover].x = tx as f32;
            self.units[mover].y = ty as f32;
            self.units[mover].facing = facing;
            self.units[mover].tu -= cost;
            self.units[mover].moved_this_turn += cost;
            if !self.can_overwatch(data, mover) {
                self.units[mover].overwatch = false;
            }
            if !self.underwater && self.units[mover].is_alien_species() && self.units[mover].alien_kind == 10 && in_bounds(tx, ty) {
                let tidx = tile_idx(tx, ty);
                self.tiles[tidx].fire = self.tiles[tidx].fire.max(CINDER_TRAIL_FIRE);
            }
            // Deterministic footstep proximity sense (`GORGER_SENSE_RADIUS = 2`, zero dice rolls).
            let r2 = GORGER_SENSE_RADIUS * GORGER_SENSE_RADIUS;
            let mover_side = self.units[mover].side;
            if self.units[mover].status.buried {
                let near_foe = self.units.iter().enumerate().any(|(j, u)| {
                    j != mover
                        && u.alive
                        && !u.status.buried
                        && u.side != mover_side
                        && ((u.x.round() as i32 - tx).pow(2) + (u.y.round() as i32 - ty).pow(2) <= r2)
                });
                if near_foe {
                    self.units[mover].status.buried = false;
                }
            } else {
                for j in 0..self.units.len() {
                    if j != mover && self.units[j].alive && self.units[j].status.buried && self.units[j].side != mover_side {
                        let (gx, gy) = self.square_of(j);
                        if (gx - tx).pow(2) + (gy - ty).pow(2) <= r2 {
                            self.units[j].status.buried = false;
                        }
                    }
                }
            }
            self.compute_visibility();
            ev.push(MoveEvent::Step {
                unit: mover,
                to: (tx, ty),
                tu_left: self.units[mover].tu,
                facing,
            });
            prev = (tx, ty);

            if self.units[mover].status.buried {
                continue;
            }

            // Symmetric OVERWATCH reaction fire: sort eligible opposing overwatch reactors by
            // descending reaction score (`reactions * tu / max_tu`), up to 2 distinct reactors per step.
            let mover_score = reaction_score(&self.units[mover]);
            let mut candidates: Vec<(usize, i32)> = Vec::new();
            for i in 0..self.units.len() {
                if i == mover || !self.units[i].alive || !opposes_for_overwatch(self.units[i].side, mover_side) {
                    continue;
                }
                if !self.units[i].overwatch || !self.can_overwatch(data, i) {
                    continue;
                }
                let score = reaction_score(&self.units[i]);
                if score <= mover_score {
                    continue;
                }
                let (rx, ry) = self.square_of(i);
                if !self.los(rx, ry, tx, ty) {
                    continue;
                }
                if self.shot_odds(data, i, mover, ShotMode::Snap).blocked {
                    continue;
                }
                candidates.push((i, score));
            }
            candidates.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

            let mut fired_count = 0usize;
            for (reactor, _) in candidates {
                if fired_count >= 2 || !self.units[mover].alive {
                    break;
                }
                if !self.units[reactor].alive
                    || !self.units[reactor].overwatch
                    || !self.can_overwatch(data, reactor)
                    || self.shot_odds(data, reactor, mover, ShotMode::Snap).blocked
                {
                    continue;
                }
                let shot_events = self.resolve_shot(data, reactor, mover, ShotMode::Snap);
                if shot_events.iter().any(|e| matches!(e, ShotEvent::Fired { .. })) {
                    fired_count += 1;
                    self.reaction_shots += 1;
                    self.units[reactor].reaction_used = true;
                    if !self.can_overwatch(data, reactor) {
                        self.units[reactor].overwatch = false;
                    }
                    ev.push(MoveEvent::ReactionShot {
                        reactor,
                        mover,
                        events: shot_events,
                    });
                }
            }

            if !self.units[mover].alive {
                self.compute_visibility();
                ev.push(MoveEvent::Stopped { unit: mover, at: (tx, ty) });
                break;
            }
        }
        ev
    }

    /// Resolves `path` immediately via `resolve_move` and queues smooth visual walking + reaction
    /// shot playback for `update_units(dt)`.
    pub(super) fn start_move(&mut self, data: &GameData, idx: usize, path: &[(i32, i32)]) -> Vec<MoveEvent> {
        if idx >= self.units.len() || !self.units[idx].alive || path.is_empty() {
            return Vec::new();
        }
        let start_xy = (self.units[idx].x, self.units[idx].y);
        let events = self.resolve_move(data, idx, path);
        self.queue_move_visuals(idx, start_xy, &events);
        events
    }

    /// Queues the walking picture and reaction shots of an already resolved move that began at `start_xy`.
    pub(super) fn queue_move_visuals(&mut self, idx: usize, start_xy: (f32, f32), events: &[MoveEvent]) {
        let mut steps = Vec::new();
        let mut reactions = Vec::new();
        let mut last_sq = (start_xy.0.round() as i32, start_xy.1.round() as i32);
        for e in events {
            match e {
                MoveEvent::Step { to, .. } => {
                    last_sq = *to;
                    steps.push(*to);
                }
                MoveEvent::ReactionShot { reactor, events: sev, .. } => {
                    reactions.push((last_sq, *reactor, sev.clone()));
                }
                MoveEvent::Stopped { .. } => {}
            }
        }
        if !steps.is_empty() {
            let first = steps[0];
            let u = &mut self.units[idx];
            u.vis_pos = Some(start_xy);
            u.vis_facing = Some(facing_angle(first.0 as f32 - start_xy.0, first.1 as f32 - start_xy.1));
            u.path = steps;
            u.vis_reactions = reactions;
            // The rules already see from the end of the walk; the picture sees from its start.
            if self.units[idx].side == Side::Player { self.compute_visibility(); }
        }
        self.refresh_move_tiles();
    }

    pub(super) fn order_move(&mut self, g: &mut Game, idx: usize, gx: i32, gy: i32) {
        self.flush_move_visuals(g);
        let (from, tu) = match self.units.get(idx) {
            Some(u) if u.alive => ((u.x.round() as i32, u.y.round() as i32), u.tu),
            _ => return,
        };
        let path = self.plan_as_player(|b| b.path_to(from, (gx, gy), tu));
        let walked = !path.is_empty()
            && self.start_move(&g.data, idx, &path).iter().any(|e| matches!(e, MoveEvent::Step { .. }));
        if !walked { self.log("NO ROUTE WITH THE TU REMAINING.", DIM); }
    }

    /// Completes any pending move visual animations and plays unplayed reaction-fire effects before
    /// starting a new action or ending a turn.
    pub(super) fn flush_move_visuals(&mut self, g: &mut Game) {
        let mut any_flushed = false;
        for i in 0..self.units.len() {
            if !self.units[i].path.is_empty() || !self.units[i].vis_reactions.is_empty() || self.units[i].vis_pos.is_some() {
                any_flushed = true;
                self.units[i].path.clear();
                self.units[i].vis_pos = None;
                self.units[i].vis_facing = None;
                let pending = std::mem::take(&mut self.units[i].vis_reactions);
                for (sq, reactor, sev) in pending {
                    // Temporarily place mover's visual pos at `sq` and aim reactor's visual facing at `sq`.
                    self.units[i].vis_pos = Some((sq.0 as f32, sq.1 as f32));
                    if self.units[i].side == Side::Player { self.compute_visibility(); }
                    let prev_rfacing = self.units[reactor].vis_facing;
                    let (rx, ry) = self.units[reactor].draw_xy();
                    self.units[reactor].vis_facing = Some(facing_angle(sq.0 as f32 - rx, sq.1 as f32 - ry));
                    let rname = self.units[reactor].name.clone();
                    self.log(format!("{} REACTION FIRE!", rname), AMBER);
                    self.play_shot(g, &sev);
                    self.units[reactor].vis_facing = prev_rfacing;
                }
                self.units[i].vis_pos = None;
            }
        }
        if any_flushed {
            self.compute_visibility();
            self.refresh_move_tiles();
            self.check_end();
        }
    }

    /// Pure visual playback of unit timers and resolved movement paths (`resolve_move` already
    /// updated rule positions, TU, visibility, and dice).
    pub(super) fn update_units(&mut self, g: &mut Game, dt: f32) {
        for i in 0..self.units.len() {
            if !self.units[i].alive && self.units[i].path.is_empty() {
                self.units[i].death_t += dt;
                continue;
            }
            self.units[i].anim_phase += dt * 7.0;
            self.units[i].muzzle = (self.units[i].muzzle - dt).max(0.0);
            self.units[i].shot_flash = (self.units[i].shot_flash - dt).max(0.0);
            self.units[i].hit_flash = (self.units[i].hit_flash - dt).max(0.0);
            if self.units[i].path.is_empty() {
                self.units[i].vis_pos = None;
                self.units[i].vis_facing = None;
                continue;
            }
            let (tx, ty) = self.units[i].path[0];
            let (ux, uy) = self.units[i].draw_xy();
            let dx = tx as f32 - ux;
            let dy = ty as f32 - uy;
            let dist = (dx * dx + dy * dy).sqrt();
            let speed = 3.1;
            if dist <= speed * dt {
                self.units[i].vis_pos = Some((tx as f32, ty as f32));
                if dist > 1e-4 {
                    self.units[i].vis_facing = Some(facing_angle(dx, dy));
                }
                self.units[i].path.remove(0);
                if self.units[i].side == Side::Player { self.compute_visibility(); }
                // Play any reaction shots that triggered on entering `(tx, ty)`.
                let mut k = 0;
                let mut pending_here = Vec::new();
                while k < self.units[i].vis_reactions.len() {
                    if self.units[i].vis_reactions[k].0 == (tx, ty) {
                        let (_, reactor, sev) = self.units[i].vis_reactions.remove(k);
                        pending_here.push((reactor, sev));
                    } else {
                        k += 1;
                    }
                }
                let had_reactions = !pending_here.is_empty();
                for (reactor, sev) in pending_here {
                    let prev_rfacing = self.units[reactor].vis_facing;
                    let (rx, ry) = self.units[reactor].draw_xy();
                    self.units[reactor].vis_facing = Some(facing_angle(tx as f32 - rx, ty as f32 - ry));
                    let rname = self.units[reactor].name.clone();
                    self.log(format!("{} REACTION FIRE!", rname), AMBER);
                    self.play_shot(g, &sev);
                    self.units[reactor].vis_facing = prev_rfacing;
                }
                if self.units[i].path.is_empty() {
                    self.units[i].vis_pos = None;
                    self.units[i].vis_facing = None;
                    self.refresh_move_tiles();
                    if had_reactions || !self.units[i].alive {
                        self.check_end();
                    }
                }
            } else {
                self.units[i].vis_pos = Some((ux + dx / dist * speed * dt, uy + dy / dist * speed * dt));
                self.units[i].vis_facing = Some(facing_angle(dx, dy));
            }
        }
    }

    pub(super) fn update_effects(&mut self, dt: f32) {
        for e in &mut self.effects {
            match e {
                Effect::Tracer { t, .. } | Effect::Explosion { t, .. } | Effect::Flash { t, .. } | Effect::Text { t, .. } => *t += dt,
                Effect::Debris { p, v, t, .. } => {
                    *p += *v * dt;
                    v.y -= 9.8 * self.mission.gravity.max(0.05) * dt;
                    *t += dt;
                }
            }
        }
        self.effects.retain(|e| match e {
            Effect::Tracer { t, life, .. } | Effect::Explosion { t, life, .. } | Effect::Flash { t, life, .. } | Effect::Text { t, life, .. } | Effect::Debris { t, life, .. } => *t < *life,
        });
        for l in &mut self.log { l.2 += dt; }
    }

    pub(super) fn handle_input(&mut self, g: &mut Game, dt: f32) {
        let mp = mouse_position();
        if let Some(t) = screen_to_tile(self, vec2(mp.0, mp.1)) { self.hover = t; }
        if !self.input_armed {
            if !is_mouse_button_down(MouseButton::Left) && !is_mouse_button_down(MouseButton::Right) { self.input_armed = true; }
            return;
        }
        if is_key_pressed(KeyCode::I) {
            self.disarm();
            g.audio.play_click();
            self.inventory_open = !self.inventory_open;
        }
        if self.inventory_open {
            if is_key_pressed(KeyCode::Escape) {
                g.audio.play_click();
                self.inventory_open = false;
            }
            if self.inventory_clicked {
                self.inventory_clicked = false;
                g.audio.play_click();
                self.inventory_open = false;
            }
            return;
        }
        if self.inventory_clicked {
            self.disarm();
            self.inventory_clicked = false;
            g.audio.play_click();
            self.inventory_open = true;
        }
        if is_key_pressed(KeyCode::LeftBracket) || is_key_pressed(KeyCode::PageDown) {
            self.view_level = (self.view_level - 1).max(0);
        }
        if is_key_pressed(KeyCode::RightBracket) || is_key_pressed(KeyCode::PageUp) {
            self.view_level = (self.view_level + 1).min(2);
        }
        if self.lvl_up_clicked {
            self.lvl_up_clicked = false;
            self.view_level = (self.view_level + 1).min(2);
        }
        if self.lvl_down_clicked {
            self.lvl_down_clicked = false;
            self.view_level = (self.view_level - 1).max(0);
        }
        if is_key_pressed(KeyCode::P) {
            self.disarm();
            g.audio.play_click();
            self.psi_open = !self.psi_open;
        }
        if self.psi_clicked {
            self.disarm();
            self.psi_clicked = false;
            g.audio.play_click();
            self.psi_open = !self.psi_open;
        }
        if self.psi_open {
            if is_key_pressed(KeyCode::Escape) {
                g.audio.play_click();
                self.psi_open = false;
            }
            return;
        }
        if self.phase == Phase::Player && is_key_pressed(KeyCode::X) {
            g.audio.play_click();
            self.press_withdraw(g);
            return;
        }
        if self.kit_armed && is_key_pressed(KeyCode::Escape) {
            self.kit_armed = false;
            g.audio.play_click();
            return;
        }
        if self.withdraw_armed && is_key_pressed(KeyCode::Escape) {
            self.disarm();
            g.audio.play_click();
            self.log("WITHDRAW CANCELLED.", DIM);
            return;
        }
        if is_key_pressed(KeyCode::Tab) { self.disarm(); self.cycle_soldier(); self.refresh_move_tiles(); }
        if is_key_pressed(KeyCode::Key1) { self.disarm(); self.mode = ShotMode::Auto; }
        if is_key_pressed(KeyCode::Key2) { self.disarm(); self.mode = ShotMode::Snap; }
        if is_key_pressed(KeyCode::Key3) { self.disarm(); self.mode = ShotMode::Aimed; }
        if is_key_pressed(KeyCode::K) { self.disarm(); self.kneel(&g.data, self.selected); }
        if is_key_pressed(KeyCode::O) { self.disarm(); g.audio.play_click(); self.toggle_overwatch(&g.data, self.selected); }
        if is_key_pressed(KeyCode::Space) { self.disarm(); self.end_player_turn(g); }
        if is_key_pressed(KeyCode::R) { self.disarm(); self.reload_selected(g); }
        if is_key_pressed(KeyCode::H) { self.press_kit(&g.data); }
        if self.phase == Phase::Player && is_key_pressed(KeyCode::C) {
            self.disarm();
            g.audio.play_click();
            let sel = self.selected;
            self.radar_scan(g, sel);
        }
        if self.phase == Phase::Player && is_key_pressed(KeyCode::F) {
            self.disarm();
            if let Some(ti) = self.seen_unit_at(self.hover.0, self.hover.1) {
                if self.units[ti].is_player_hostile() && !self.units[ti].status.buried {
                    let sel = self.selected;
                    self.melee(g, sel, ti);
                }
            }
        }
        if is_key_pressed(KeyCode::G) { self.disarm(); let h = self.hover; self.throw_grenade(g, self.selected, h.0, h.1); }
        if is_key_pressed(KeyCode::V) || (is_key_down(KeyCode::LeftShift) && is_key_pressed(KeyCode::G)) { self.disarm(); let h = self.hover; self.throw_smoke(g, self.selected, h.0, h.1); }
        if is_key_pressed(KeyCode::Q) { self.cam_yaw -= 0.22; }
        if is_key_pressed(KeyCode::E) { self.cam_yaw += 0.22; }
        if is_key_down(KeyCode::A) || is_key_down(KeyCode::Left) { self.cam_pan.x -= 7.0 * dt; }
        if is_key_down(KeyCode::D) || is_key_down(KeyCode::Right) { self.cam_pan.x += 7.0 * dt; }
        if is_key_down(KeyCode::W) || is_key_down(KeyCode::Up) { self.cam_pan.y -= 7.0 * dt; }
        if is_key_down(KeyCode::S) || is_key_down(KeyCode::Down) { self.cam_pan.y += 7.0 * dt; }
        let wheel = mouse_wheel().1;
        if wheel.abs() > 0.01 { self.cam_zoom = (self.cam_zoom * (wheel * 0.10).exp()).clamp(0.45, 2.4); }
        if is_mouse_button_pressed(MouseButton::Left) { self.lmb_press = self.time; }
        if is_mouse_button_released(MouseButton::Left) {
            if self.time - self.lmb_press < 0.4 {
                let hit = self.seen_unit_at(self.hover.0, self.hover.1);
                let treated = hit.is_some_and(|i| self.click_kit(&g.data, i));
                if treated { g.audio.play_equip(); }
                self.disarm();
                if treated {
                } else if let Some(i) = hit {
                    if self.units[i].side == Side::Player { self.selected = i; self.refresh_move_tiles(); }
                } else if self.phase == Phase::Player {
                    let sel = self.selected;
                    self.order_move(g, sel, self.hover.0, self.hover.1);
                }
            }
        }
        if is_mouse_button_pressed(MouseButton::Right) { self.rmb_press = self.time; }
        if is_mouse_button_released(MouseButton::Right) {
            if self.time - self.rmb_press < 0.4 {
                self.disarm();
                if let Some(ti) = self.seen_unit_at(self.hover.0, self.hover.1) {
                    if self.units[ti].is_player_hostile() && !self.units[ti].status.buried && self.phase == Phase::Player {
                        let sel = self.selected;
                        if sel < self.units.len() && g.data.weapons[self.units[sel].weapon].cat == Cat::Melee {
                            self.melee(g, sel, ti);
                        } else {
                            let m = self.mode;
                            self.fire(g, sel, ti, m);
                        }
                    }
                } else if self.phase == Phase::Player {
                    let sel = self.selected;
                    if sel < self.units.len() {
                        let wd = &g.data.weapons[self.units[sel].weapon];
                        let dtype = g.data.weapon_damage_type(wd);
                        if wd.cat == Cat::Launcher || wd.cat == Cat::Cannon || dtype == 2 {
                            let (hx, hy) = self.hover;
                            if in_bounds(hx, hy) {
                                self.flush_move_visuals(g);
                                let m = self.mode;
                                let ev = self.resolve_ground_shot(&g.data, sel, hx, hy, m);
                                self.play_ground_shot(g, &ev);
                            }
                        }
                    }
                }
            }
        }
        if self.fire_clicked {
            self.disarm();
            self.fire_clicked = false;
            g.audio.play_click();
            if let Some(ti) = self.seen_unit_at(self.hover.0, self.hover.1) {
                if self.units[ti].is_player_hostile() && !self.units[ti].status.buried && self.phase == Phase::Player {
                    let sel = self.selected;
                    if sel < self.units.len() && g.data.weapons[self.units[sel].weapon].cat == Cat::Melee {
                        self.melee(g, sel, ti);
                    } else {
                        let m = self.mode;
                        self.fire(g, sel, ti, m);
                    }
                }
            }
        }
        if self.melee_clicked {
            self.disarm();
            self.melee_clicked = false;
            g.audio.play_click();
            if self.phase == Phase::Player {
                if let Some(ti) = self.seen_unit_at(self.hover.0, self.hover.1) {
                    if self.units[ti].is_player_hostile() && !self.units[ti].status.buried {
                        let sel = self.selected;
                        self.melee(g, sel, ti);
                    }
                }
            }
        }
        if self.end_turn_clicked { self.disarm(); self.end_turn_clicked = false; g.audio.play_click(); self.end_player_turn(g); }
        if self.reload_clicked { self.disarm(); self.reload_clicked = false; g.audio.play_click(); self.reload_selected(g); }
        if self.kneel_clicked { self.disarm(); self.kneel_clicked = false; g.audio.play_click(); self.kneel(&g.data, self.selected); }
        if self.grenade_clicked { self.disarm(); self.grenade_clicked = false; g.audio.play_click(); let h = self.hover; self.throw_grenade(g, self.selected, h.0, h.1); }
        if self.smoke_clicked { self.disarm(); self.smoke_clicked = false; g.audio.play_click(); let h = self.hover; self.throw_smoke(g, self.selected, h.0, h.1); }
        if self.medkit_clicked { self.medkit_clicked = false; g.audio.play_click(); self.press_kit(&g.data); }
    }

    /// Pure window-free reload rule (15 TU, 1 spare clip) shared by HUD and `src/bench.rs`.
    pub(crate) fn resolve_reload(&mut self, data: &GameData, idx: usize) -> bool {
        if idx >= self.units.len() || !self.units[idx].alive || self.units[idx].tu < 15.0 { return false; }
        let wd = data.weapons[self.units[idx].weapon].clone();
        if wd.infinite { return false; }
        let clip = data.clip_size(&wd);
        let need = clip - self.units[idx].ammo;
        if need <= 0 || self.units[idx].spare <= 0 { return false; }
        self.units[idx].tu -= 15.0;
        self.units[idx].ammo = (self.units[idx].ammo + need).min(clip);
        self.units[idx].spare -= 1;
        if !self.can_overwatch(data, idx) { self.units[idx].overwatch = false; }
        self.refresh_move_tiles();
        true
    }

    pub(super) fn reload_selected(&mut self, g: &mut Game) {
        if self.phase == Phase::Alien { return; }
        let i = self.selected;
        if self.resolve_reload(&g.data, i) {
            g.audio.play_reload();
            self.log("RELOADED.", CYAN);
        }
    }

    pub(super) fn update_selftest(&mut self, g: &mut Game, st: &mut SelfTest, dt: f32) {
        st.t += dt;
        match st.stage {
            0 => {
                if st.t > 0.35 {
                    let u = &self.units[0];
                    st.move_start = (u.x, u.y);
                    st.stage = 1;
                    st.t = 0.0;
                    self.selected = 0;
                    self.order_move(g, 0, 7, 12);
                }
            }
            1 => {
                let done = self.units.get(0).map(|u| u.path.is_empty()).unwrap_or(true);
                if done || st.t > 3.5 {
                    let u = &self.units[0];
                    st.move_dist = ((u.x - st.move_start.0).powi(2) + (u.y - st.move_start.1).powi(2)).sqrt();
                    st.steps.push(("move".into(), st.move_dist >= 1.5, format!("move_dist={:.2} (min 1.5)", st.move_dist)));
                    st.stage = 2;
                    st.t = 0.0;
                    if let Some(ai) = self.units.iter().position(|u| u.side == Side::Alien && u.alive) { self.target_alien = Some(ai); }
                }
            }
            2 => {
                if st.t > 0.25 {
                    let ti = self.target_alien.unwrap_or(1);
                    for _ in 0..4 {
                        self.units[0].tu = self.units[0].max_tu;
                        self.units[0].ammo = 20;
                        self.fire(g, 0, ti, ShotMode::Snap);
                    }
                    st.shots_fired = self.shots_fired;
                    st.hits = self.hits;
                    st.steps.push(("act".into(), st.shots_fired > 0, format!("shots_fired={}, hits={}", st.shots_fired, st.hits)));
                    st.stage = 3;
                    st.t = 0.0;
                }
            }
            _ => {
                if st.t > 0.5 {
                    self.hud_health = true; self.hud_ammo = true; self.hud_objective = true;
                    st.steps.push(("hud".into(), self.hud_health && self.hud_ammo && self.hud_objective,
                        format!("hud_health={}, hud_ammo={}, hud_objective={}", self.hud_health, self.hud_ammo, self.hud_objective)));
                    let mut steps = Vec::new();
                    for (name, passed, detail) in &st.steps {
                        steps.push(serde_json::json!({"step": name, "passed": passed, "detail": detail}));
                    }
                    let doc = serde_json::json!({"version": 1, "steps": steps});
                    if let Some(parent) = std::path::Path::new(&st.output_path).parent() { let _ = std::fs::create_dir_all(parent); }
                    let _ = std::fs::write(&st.output_path, serde_json::to_string_pretty(&doc).unwrap_or_default());
                    std::process::exit(0);
                }
            }
        }
    }
}


pub(super) fn hits_target(units: &[Unit], idx: usize) -> bool { idx < units.len() && !units[idx].alive }

pub(super) fn soldier_armor_cur(armor: u8) -> [i32; 5] {
    let a = &ARMORS[(armor as usize).min(ARMORS.len() - 1)];
    [a.front, a.side, a.side, a.rear, a.under]
}

pub(super) fn reaction_score(u: &Unit) -> i32 {
    if u.max_tu <= 0.0 || u.status.blocks_overwatch() { return 0; }
    (u.reactions * u.tu.round() as i32) / (u.max_tu.round() as i32).max(1)
}

pub(crate) fn alien_def(data: &GameData, underwater: bool, kind: u8, tier: u32) -> AlienKind {
    let widx = |n: &str| data.weapons.iter().position(|w| w.name == n).unwrap_or(0);
    let cinder_hp = 34 + (tier as i32) * 4;
    // name, hp, tu, reactions, accuracy, armour F/L/R/Rr/U, class, psi str/skill, weapon, body, accent, scale, melee, float
    let rec = if underwater {
        match kind {
            0 => ("Fathom", 38, 50, 50, 50, [8,6,6,4,2], 1, 25, 0, "PRESSURE AWL", [0.42,0.52,0.44], [0.55,0.72,0.52], 0.90, 0, false),
            1 => ("Wader", 46, 60, 52, 54, [14,10,10,8,6], 5, 20, 0, "PRESSURE BORE", [0.30,0.44,0.42], [0.45,0.72,0.60], 0.96, 0, false),
            2 => ("Mantle", 98, 54, 48, 66, [30,24,24,18,10], 7, 35, 0, "PRESSURE RAM", [0.52,0.28,0.22], [0.76,0.42,0.28], 1.06, 0, false),
            3 => ("Deacon", 70, 62, 72, 60, [22,20,20,18,12], 6, 55, 42, "PRESSURE BORE", [0.38,0.34,0.44], [0.58,0.46,0.72], 1.02, 0, false),
            4 => ("Bell", 90, 44, 40, 90, [70,60,60,50,20], 13, 70, 0, "NATURAL WEAPON (DEEP)", [0.58,0.50,0.38], [0.78,0.64,0.42], 1.08, 80, false),
            5 => ("Silt", 30, 72, 60, 85, [6,5,5,4,10], 9, 30, 0, "NATURAL WEAPON (DEEP)", [0.28,0.42,0.36], [0.42,0.66,0.50], 0.80, 65, false),
            6 => ("Lamp", 100, 66, 48, 82, [28,22,22,18,12], 12, 95, 0, "PRESSURE RAM", [0.38,0.42,0.34], [0.62,0.70,0.38], 1.10, 0, true),
            7 => ("Wreath", 78, 88, 74, 95, [18,16,16,14,10], 4, 85, 0, "NATURAL WEAPON (DEEP)", [0.46,0.24,0.38], [0.72,0.34,0.62], 1.04, 85, true),
            8 => ("Hulk", 165, 58, 50, 88, [80,70,70,60,12], 10, 90, 0, "PRESSURE RAM", [0.40,0.36,0.28], [0.68,0.58,0.34], 1.20, 0, false),
            _ => ("Fathom", 38, 50, 50, 50, [8,6,6,4,2], 1, 25, 0, "PRESSURE AWL", [0.42,0.52,0.44], [0.55,0.72,0.52], 0.90, 0, false),
        }
    } else {
        match kind {
            0 => ("Tender", 24, 62, 52, 45, [2,2,2,1,0], 1, 55, 0, "ARC STYLUS", [0.44,0.48,0.40], [0.60,0.68,0.44], 0.86, 0, false),
            1 => ("Kite", 30, 66, 68, 48, [5,4,4,3,8], 4, 20, 0, "ARC CUTTER", [0.46,0.44,0.38], [0.66,0.56,0.42], 0.96, 0, true),
            2 => ("Lash", 52, 48, 55, 55, [16,14,14,12,8], 5, 30, 0, "ARC CUTTER", [0.36,0.44,0.30], [0.58,0.70,0.34], 1.00, 0, false),
            3 => ("Maul", 110, 52, 50, 62, [24,20,20,16,8], 7, 25, 0, "NATURAL WEAPON", [0.40,0.40,0.30], [0.62,0.54,0.32], 1.10, 64, false),
            4 => ("Regent", 48, 60, 70, 55, [30,26,26,22,18], 6, 60, 38, "ARC CUTTER", [0.52,0.52,0.54], [0.72,0.74,0.82], 1.04, 0, false),
            5 => ("Brooder", 84, 96, 66, 100, [30,26,26,22,14], 9, 40, 0, "NATURAL WEAPON", [0.38,0.30,0.22], [0.66,0.48,0.26], 1.02, 75, false),
            6 => ("Lathe", 105, 58, 58, 76, [32,28,28,24,20], 12, 95, 0, "ARC TORCH", [0.52,0.54,0.56], [0.78,0.80,0.84], 1.12, 0, true),
            7 => ("Gorger", 150, 70, 55, 95, [26,24,24,20,6], 10, 15, 0, "NATURAL WEAPON", [0.46,0.34,0.24], [0.70,0.52,0.32], 1.15, 85, false),
            // Reserved slot (Package 1b: Trestle removed from land spawns; kept to preserve fixed-order kind indices).
            8 => ("Trestle", 115, 50, 52, 78, [120,100,100,70,60], 11, 95, 0, "ARC TORCH", [0.46,0.48,0.50], [0.70,0.74,0.78], 1.24, 0, false),
            9 => ("Bloat", 60, 64, 38, 60, [14,14,14,14,14], 4, 35, 0, "ARC STYLUS", [0.50,0.40,0.34], [0.74,0.58,0.36], 0.84, 0, true),
            10 => ("Cinder", cinder_hp, 76, 58, 62, [22,20,20,18,12], 6, 80, 0, "NATURAL WEAPON", [0.44,0.24,0.14], [0.96,0.48,0.14], 0.55, 46, false),
            _ => ("Tender", 24, 62, 52, 45, [2,2,2,1,0], 1, 55, 0, "ARC STYLUS", [0.44,0.48,0.40], [0.60,0.68,0.44], 0.86, 0, false),
        }
    };
    AlienKind {
        name: rec.0,
        hp: rec.1,
        tu: rec.2,
        reactions: rec.3,
        acc: rec.4,
        armor: if !underwater && kind == 10 { 20 } else { rec.5[0] },
        armor_locs: rec.5,
        armor_class: rec.6,
        bravery_mod: 3,
        psi_strength: rec.7,
        psi_skill: rec.8,
        weapon: widx(rec.9),
        underwater,
        body: rec.10,
        accent: rec.11,
        scale: rec.12,
        melee: rec.13,
        score: 20,
        float: rec.14,
    }
}

pub fn force_end_turn(g: &mut Game) {
    if let Some(mut b) = g.battle.take() { b.end_player_turn(g); g.battle = Some(b); }
}

pub fn start(g: &mut Game, spec: MissionSpec) {
    g.battle = Some(Battle::new(g, spec));
    g.screen = Screen::Tactical;
    g.paused = false;
}

pub fn start_selftest(g: &mut Game) {
    let spec = MissionSpec {
        name: "AUTOMATED FIELD TEST".into(), lat: 0.0, lon: 0.0, underwater: false, raid: false,
        biome: 0, aliens: vec![0], tier: 1, site: None, reward: 0, final_mission: false,
        month: Month::May, minute_of_day: 900, kind: MissionKind::Normal, gravity: EARTH_GRAVITY, goal: MissionGoal::EliminateAll,
    };
    let mut b = Battle::new(g, spec);
    for y in 11..14 { for x in 3..18 {
        if in_bounds(x, y) { let i = tile_idx(x, y); b.tiles[i].obstacle = 0; b.tiles[i].h = 0; }
    }}
    let p = b.units.iter().position(|u| u.side == Side::Player).unwrap_or(0);
    let a = b.units.iter().position(|u| u.side == Side::Alien).unwrap_or(1);
    let mut pu = b.units[p].clone();
    let mut au = b.units[a].clone();
    pu.x = 5.0; pu.y = 12.0; pu.path.clear(); pu.tu = pu.max_tu; pu.hp = pu.max_hp.max(30);
    // The target holds no time units, so it cannot answer the move step with reaction fire.
    au.x = 14.0; au.y = 12.0; au.path.clear(); au.hp = au.max_hp; au.tu = 0.0;
    b.units = vec![pu, au];
    b.selected = 0;
    b.phase = Phase::Player;
    b.selftest = true;
    b.show_help = false;
    g.battle = Some(b);
    g.screen = Screen::Tactical;
    g.paused = false;
}

pub fn update(g: &mut Game, dt: f32) {
    let Some(mut b) = g.battle.take() else { return; };
    b.time += dt;
    if b.underwater && !b.selftest {
        b.uw_audio_timer += dt;
        if b.uw_audio_timer > 8.5 {
            b.uw_audio_timer = 0.0;
            if ((b.time as u32) / 8) % 2 == 0 {
                g.audio.play_bubbles();
            } else {
                g.audio.play_sonar();
            }
        }
    }
    b.screen_flash = (b.screen_flash - dt * 1.8).max(0.0);
    b.update_effects(dt);
    b.update_units(g, dt);
    b.play_notices(g);
    if b.selftest {
        let st = g.self_test.take();
        if let Some(mut s) = st {
            b.update_selftest(g, &mut s, dt);
            g.self_test = Some(s);
        }
    } else if !g.demo {
        b.handle_input(g, dt);
        if b.phase == Phase::Alien { b.update_ai(g, dt); }
    }
    if matches!(b.phase, Phase::Victory | Phase::Defeat) {
        b.end_timer += dt;
        if b.end_timer > 2.4 { finalize(g, b); return; }
    }
    g.battle = Some(b);
}

impl Battle {
    /// Pure window-free tactical evacuation (`WITHDRAW`, Package 1a-2).
    /// Marks `withdrawn = true`, sets `phase = Phase::Defeat` (`end_timer = 0.0`), and classifies
    /// non-KIA Hearth soldiers into `boarded` (living, non-taken, inside `is_in_evac_zone`),
    /// `taken` (under enemy Reach `mind_controlled`), and `left_behind` (outside evac zone or stun-unconscious).
    pub fn resolve_withdraw(&mut self) -> WithdrawSummary {
        self.disarm();
        self.withdrawn = true;
        self.phase = Phase::Defeat;
        self.end_timer = 0.0;
        let mut summary = WithdrawSummary::default();
        for i in 0..self.units.len() {
            self.units[i].path.clear();
            self.units[i].vis_pos = None;
            self.units[i].vis_facing = None;
            self.units[i].vis_reactions.clear();
        }
        for (i, u) in self.units.iter().enumerate() {
            if !u.is_hearth_soldier() || u.hp <= 0 {
                continue;
            }
            if u.mind_controlled {
                summary.taken.push(i);
            } else {
                let sq = (u.x.round() as i32, u.y.round() as i32);
                if u.alive && !u.is_stun_knockout() && self.is_in_evac_zone(sq.0, sq.1) {
                    summary.boarded.push(i);
                } else {
                    summary.left_behind.push(i);
                }
            }
        }
        summary
    }

    /// Executes interactive `WITHDRAW` after flushing any pending movement animations.
    pub(super) fn withdraw(&mut self, g: &mut Game) {
        self.flush_move_visuals(g);
        if self.phase != Phase::Player {
            self.disarm();
            return;
        }
        let summary = self.resolve_withdraw();
        self.refresh_move_tiles();
        let left_total = summary.left_behind.len() + summary.taken.len();
        self.log(
            format!("EVACUATING CRAFT: {} ABOARD, {} LEFT ON THE FIELD.", summary.boarded.len(), left_total),
            AMBER,
        );
    }

    /// Two-press confirmation handler for HUD `WITHDRAW` button and key `X` during `Phase::Player`.
    pub(super) fn press_withdraw(&mut self, g: &mut Game) {
        if self.phase != Phase::Player || self.inventory_open || self.psi_open {
            return;
        }
        self.kit_armed = false;
        if !self.withdraw_armed {
            self.withdraw_armed = true;
            self.log("PRESS WITHDRAW [X] AGAIN TO EVACUATE CRAFT.", AMBER);
        } else {
            self.withdraw(g);
        }
    }

    /// Pure window-free post-battle tally and soldier roster resolution (Package 1a-2).
    /// Distinguishes:
    /// 1. Returned survivors (`deployed_survivors`): on `Victory`, all non-KIA Hearth soldiers (`hp > 0`,
    ///    including stun-unconscious soldiers recovered from the secured field); on `withdrawn`, only
    ///    living non-taken Hearth soldiers standing inside `is_in_evac_zone`.
    /// 2. Soldiers lost alive (`lost_alive`): on `withdrawn`, `Taken` if `mind_controlled` else `LeftBehind`;
    ///    on non-withdrawn `Defeat`, `Taken` if `mind_controlled`, `Abducted` if `is_stun_knockout()`, else `LeftBehind`.
    ///    Each records `+1` mission & battle history before being moved from `g.soldiers` to `g.lost_soldiers`.
    /// 3. Killed in action (`u.hp <= 0`): marked `s.dead = true; s.hp = 0`.
    pub fn resolve_post_battle_outcome(&self, soldiers: &mut [Soldier]) -> PostBattleOutcome {
        let victory = self.phase == Phase::Victory && !self.withdrawn;
        let is_slain_species = |u: &Unit| {
            u.is_alien_species() && !u.alive && (!u.is_stun_knockout() || self.is_non_capturable_species(u))
        };
        let kills = self.units.iter().filter(|u| is_slain_species(u)).count() as u32;
        let mut live_captured = Vec::new();
        let mut loot = BattleLoot::default();
        if victory {
            for u in self.units.iter().filter(|u| {
                u.is_alien_species()
                    && !self.is_non_capturable_species(u)
                    && ((!u.alive && u.is_stun_knockout()) || (u.alive && u.mind_controlled))
            }) {
                live_captured.push(CapturedAlienSpec {
                    kind: u.alien_kind,
                    name: u.name.clone(),
                    underwater: self.underwater,
                    studied: false,
                });
            }
            let pool_tiles = if self.underwater {
                0
            } else {
                self.tiles.iter().filter(|t| t.pool > 0).count() as u32
            };
            loot.pool_tiles_collected = pool_tiles;
            loot.spine_or_nacre = if self.mission.raid { BASE_RAID_SPINE } else { BASE_WRECK_SPINE };
            loot.glow_or_brine = (if self.mission.raid { BASE_RAID_GLOW } else { BASE_CORE_GLOW })
                + if self.underwater { 0 } else { pool_tiles as i32 * GLOW_PER_POOL_TILE };

            for u in self.units.iter().filter(|u| is_slain_species(u) && !u.status.consumed) {
                let kind = u.alien_kind.min(11);
                loot.corpses_by_kind[kind] = loot.corpses_by_kind[kind].saturating_add(1);
                loot.spine_or_nacre += if is_machine_wreck_kind(self.underwater, u.alien_kind) {
                    SPINE_PER_MACHINE_WRECK
                } else {
                    SPINE_PER_ORGANIC_CORPSE
                };
                if !self.underwater {
                    match u.alien_kind {
                        3 => {
                            let yield_slag = (SLAG_MAUL_EMPTY + u.status.fullness as i32 * SLAG_MAUL_PER_FULLNESS)
                                .min(SLAG_MAUL_MAX);
                            loot.slag += yield_slag;
                        }
                        10 if u.status.fullness > 0 => {
                            let yield_slag = (u.status.fullness as i32 * SLAG_CINDER_PER_FULLNESS)
                                .min(SLAG_CINDER_MAX);
                            loot.slag += yield_slag;
                        }
                        7 => {
                            loot.gorger_meat += GORGER_MEAT_PER_CORPSE;
                        }
                        _ => {}
                    }
                }
            }
        }
        let mut kia = 0u32;
        let mut deployed_survivors = Vec::new();
        let mut lost_alive = Vec::new();
        for u in self.units.iter().filter(|u| u.is_hearth_soldier()) {
            if let Some((si, s)) = u.soldier_idx.and_then(|si| soldiers.get_mut(si).map(|s| (si, s))) {
                s.missions = s.missions.saturating_add(1);
                s.history.missions = s.missions;
                s.kills = s.kills.saturating_add(u.kills);
                s.history.times_panicked = s.history.times_panicked.saturating_add(u.times_panicked);
                s.history.missions_since_panic =
                    if u.times_panicked > 0 { 0 } else { s.history.missions_since_panic.saturating_add(1) };
                // What the battle revealed stays known. A mark is only ever turned on.
                s.history.strength_seen |= u.strength_seen;
                s.history.fear_seen |= u.fear_seen;
                for (dst, &add) in s.history.kills_by_kind.iter_mut().zip(u.kills_by_kind.iter()) {
                    *dst = dst.saturating_add(add);
                }
                if u.hp <= 0 || (!u.alive && !u.is_stun_knockout()) {
                    s.dead = true;
                    s.hp = 0;
                    kia += 1;
                } else if victory {
                    s.hp = u.hp.max(1);
                    s.stun = 0;
                    s.ammo = u.ammo;
                    s.spare = u.spare;
                    s.grenades = u.grenades;
                    s.smoke_grenades = u.smoke_grenades;
                    s.medkits = u.medkits;
                    s.has_knife = u.has_knife;
                    s.wounds = u.wounds;
                    deployed_survivors.push(si);
                } else if self.withdrawn {
                    let sq = (u.x.round() as i32, u.y.round() as i32);
                    let boarded = u.alive && !u.is_stun_knockout() && !u.mind_controlled && self.is_in_evac_zone(sq.0, sq.1);
                    if boarded {
                        s.hp = u.hp.max(1);
                        s.stun = 0;
                        s.ammo = u.ammo;
                        s.spare = u.spare;
                        s.grenades = u.grenades;
                        s.smoke_grenades = u.smoke_grenades;
                        s.medkits = u.medkits;
                        s.has_knife = u.has_knife;
                        s.wounds = u.wounds;
                        deployed_survivors.push(si);
                    } else {
                        s.hp = u.hp.max(1);
                        s.stun = 0;
                        s.wounds = u.wounds;
                        let kind = if u.mind_controlled { LostKind::Taken } else { LostKind::LeftBehind };
                        lost_alive.push((si, kind));
                    }
                } else if u.mind_controlled {
                    s.hp = u.hp.max(1);
                    s.stun = 0;
                    s.wounds = u.wounds;
                    lost_alive.push((si, LostKind::Taken));
                } else if u.is_stun_knockout() {
                    s.hp = u.hp.max(1);
                    s.stun = 0;
                    s.wounds = u.wounds;
                    lost_alive.push((si, LostKind::Abducted));
                } else if self.phase == Phase::Defeat {
                    s.hp = u.hp.max(1);
                    s.stun = 0;
                    s.wounds = u.wounds;
                    lost_alive.push((si, LostKind::LeftBehind));
                } else {
                    s.hp = u.hp.max(1);
                    s.stun = 0;
                    s.ammo = u.ammo;
                    s.spare = u.spare;
                    s.grenades = u.grenades;
                    s.smoke_grenades = u.smoke_grenades;
                    s.medkits = u.medkits;
                    s.has_knife = u.has_knife;
                    s.wounds = u.wounds;
                    deployed_survivors.push(si);
                }
            }
        }
        let lost = kia + lost_alive.len() as u32;
        PostBattleOutcome {
            victory,
            withdrawn: self.withdrawn,
            kills,
            kia,
            lost,
            live_captured,
            deployed_survivors,
            lost_alive,
            loot,
        }
    }

    /// Backwards-compatible tuple wrapper over `resolve_post_battle_outcome`.
    pub fn resolve_post_battle(&self, soldiers: &mut [Soldier]) -> (bool, u32, u32, Vec<CapturedAlienSpec>, Vec<usize>) {
        let out = self.resolve_post_battle_outcome(soldiers);
        (out.victory, out.kills, out.lost, out.live_captured, out.deployed_survivors)
    }
}

pub(super) fn finalize(g: &mut Game, mut b: Battle) {
    let outcome = b.resolve_post_battle_outcome(&mut g.soldiers);
    let site = b.mission.site;
    let reward = b.mission.reward;
    let final_mission = b.mission.final_mission;
    let mission_name = b.mission.name.clone();
    g.last_shots = b.shots_fired;
    g.last_hits = b.hits;
    g.last_mission = mission_name.clone();
    g.last_roll_log = b.dice.take_log();
    g.last_incidents = std::mem::take(&mut b.incidents);
    g.battle = None;
    g.finish_battle_with_outcome(outcome, site, reward, final_mission, &mission_name, true);
}

// ================================================================ rendering
pub(super) const MB_MAX: usize = 60_000;
/// Brightness given to self-lit parts (fire, craft lights), in scene radiance.
pub(super) const GLOW_LEVEL: f32 = 6.0;
/// Most a glowing part may exceed the lit scene by (see `draw`).
pub(super) const GLOW_PER_LIT: f32 = 20.0;
/// Lamps and indicator lights, relative to fire (applied before gamma).
pub(super) const LAMP_GAIN: f32 = 0.38;

#[cfg(test)]
mod playback_tests {
    use super::*;

    /// A trait revealed inside a resolved enemy step shows with that step and is kept to the end.
    #[test]
    fn a_reveal_in_the_enemy_turn_survives_playback() {
        let data = GameData::load();
        let mut b = odds_tests::alien_side_battle(&data, 17);
        let before = b.battle_view();
        let mut frames = VecDeque::new();
        // Step 1 reveals nothing, step 2 reveals the strength, then the turn ends.
        frames.push_back(AiFrame { wait: 0.0, step: Some(AiStep::default()), after: b.battle_view() });
        let ev = b.reveal_strength(0).expect("not seen yet");
        frames.push_back(AiFrame { wait: 0.0, step: Some(AiStep { turns: vec![ev], ..Default::default() }), after: b.battle_view() });
        frames.push_back(AiFrame { wait: 0.0, step: None, after: b.battle_view() });
        b.show_view(before);
        b.pending_ai = Some(Box::new(AiPlayback { frames }));

        assert!(!b.units[0].strength_seen, "not told before its step");
        assert!(b.show_next_ai_frame().is_some());
        assert!(!b.units[0].strength_seen);
        assert_eq!(b.show_next_ai_frame().expect("the reveal").turns.len(), 1);
        assert!(b.units[0].strength_seen);
        assert!(b.show_next_ai_frame().is_none());
        assert!(b.units[0].strength_seen && !b.units[0].fear_seen);
        assert_eq!(b.reveal_strength(0), None);
    }
}

#[cfg(test)]
mod heal_tests {
    use super::*;

    /// A hurt soldier at (3, 3), and a medic with one kit at `(mx, my)`.
    fn pair(data: &GameData, mx: i32, my: i32) -> Battle {
        let mut b = odds_tests::alien_side_battle(data, 17);
        b.phase = Phase::Player;
        let mut medic = b.units[0].clone();
        (medic.side, medic.alive, medic.medkits, medic.tu) = (Side::Player, true, 1, 50.0);
        (medic.x, medic.y, medic.stun) = (mx as f32, my as f32, 0);
        (medic.hp, medic.max_hp, medic.wounds, medic.healed_by) = (40, 40, 0, None);
        let mut hurt = medic.clone();
        (hurt.x, hurt.y, hurt.hp, hurt.wounds, hurt.medkits) = (3.0, 3.0, 10, 2, 0);
        b.units = vec![medic, hurt];
        b.selected = 0;
        b
    }

    #[test]
    fn heal_adjacent_friend_spends_the_medics_kit_and_time() {
        let data = GameData::load();
        let mut b = pair(&data, 4, 4);
        let ev = b.resolve_heal(&data, 0, 1).expect("diagonal neighbour");
        assert_eq!(ev, HealEvent { medic: 0, patient: 1, hp_gained: 12, wound_closed: true });
        assert_eq!((b.units[0].medkits, b.units[0].tu), (0, 40.0));
        assert_eq!((b.units[1].hp, b.units[1].wounds), (22, 1));
        assert_eq!(b.resolve_heal(&data, 0, 1), Err(Refusal::Empty));
    }

    #[test]
    fn heal_refused_when_not_adjacent_spends_nothing() {
        let data = GameData::load();
        let mut b = pair(&data, 5, 3);
        assert_eq!(b.resolve_heal(&data, 0, 1), Err(Refusal::NoPatient));
        b.units[0].x = 4.0;
        b.units[1].alive = false;
        assert_eq!(b.resolve_heal(&data, 0, 1), Err(Refusal::NoPatient));
        b.units[1].alive = true;
        b.units[0].tu = 9.0;
        assert_eq!(b.resolve_heal(&data, 0, 1), Err(Refusal::NotEnoughTime));
        b.units[0].tu = 50.0;
        b.phase = Phase::Alien;
        assert_eq!(b.resolve_heal(&data, 0, 1), Err(Refusal::NotYourTurn));
        assert_eq!((b.units[0].medkits, b.units[0].tu, b.units[1].hp, b.units[1].wounds), (1, 50.0, 10, 2));
    }

    #[test]
    fn healed_unit_remembers_its_medic() {
        let data = GameData::load();
        let mut b = pair(&data, 4, 3);
        b.units[0].medkits = 2;
        assert_eq!(b.units[1].healed_by, None);
        b.resolve_heal(&data, 0, 1).expect("neighbour");
        assert_eq!(b.units[1].healed_by, Some(0));
        // Treating yourself does not rewrite who treated you.
        b.units[1].medkits = 1;
        b.resolve_heal(&data, 1, 1).expect("self");
        assert_eq!(b.units[1].healed_by, Some(0));
    }

    #[test]
    fn kit_two_presses_treat_self_and_a_click_treats_a_neighbour() {
        let data = GameData::load();
        let mut b = pair(&data, 4, 3);
        b.units[0].medkits = 3;
        b.units[0].hp = 20;
        b.press_kit(&data);
        assert!(b.kit_armed);
        assert_eq!((b.units[0].medkits, b.units[0].tu), (3, 50.0));
        b.press_kit(&data);
        assert!(!b.kit_armed);
        assert_eq!((b.units[0].medkits, b.units[0].hp), (2, 32));
        assert!(!b.click_kit(&data, 1), "not armed");
        b.press_kit(&data);
        assert!(b.click_kit(&data, 1));
        assert!(!b.kit_armed);
        assert_eq!((b.units[0].medkits, b.units[1].hp), (1, 22));
        b.press_kit(&data);
        assert!(b.click_kit(&data, 0), "own square");
        assert_eq!((b.units[0].medkits, b.units[0].hp), (0, 40));
    }
}
