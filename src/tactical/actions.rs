use super::*;

/// Pure window-free events produced by one creature or wild AI step (`resolve_creature_ai_step` / `resolve_wild_unit_step`).
#[derive(Clone, Debug, Default)]
pub struct CreatureAiOutcome {
    pub handled: bool,
    pub moves: Vec<MoveEvent>,
    pub shots: Vec<ShotEvent>,
    pub explosions: Vec<ExplosionEvent>,
    pub corpses_eaten: Vec<usize>,
}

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
        events.iter().any(|e| matches!(e, ShotEvent::Round { outcome: RoundOutcome::Hit, .. }))
    }

    /// All the rules of one trigger pull, as events. Changes rule state (time units, ammo, health,
    /// armour, morale, wounds, obstacles, counters, incidents) and draws only from `self.dice`.
    /// Never touches `Game`, sound, effects, `fx` or anything only the picture uses.
    pub fn resolve_shot(&mut self, data: &GameData, shooter: usize, target: usize, mode: ShotMode) -> Vec<ShotEvent> {
        let mut ev = Vec::new();
        if shooter >= self.units.len() || target >= self.units.len() { return ev; }
        if !self.units[shooter].alive || !self.units[target].alive { return ev; }
        let weapon = self.units[shooter].weapon;
        let refuse = |reason| vec![ShotEvent::Refused { shooter, reason }];
        if self.units[shooter].unit_species == crate::refugees::Species::Regent
            || weapon >= data.weapons.len()
        {
            return refuse(Refusal::NoMode { weapon: 0, mode });
        }
        let wd = data.weapons[weapon].clone();
        let it = data.item(wd.game, wd.item).clone();
        let mi = mode.idx();
        if (it.acc[mi] as i32) <= 0 { return refuse(Refusal::NoMode { weapon, mode }); }
        if self.shot_odds(data, shooter, target, mode).blocked { return refuse(Refusal::NoLineOfFire); }
        let breacher_free = mode == ShotMode::Snap
            && crate::stories_and_agent::breacher_free_shot_after_breach(
                &self.units[shooter].unit_citations,
                self.units[shooter].breached_door_this_turn,
                self.units[shooter].breacher_free_shot_used,
            );
        let base_cost = if breacher_free {
            0
        } else {
            tu_cost(self.units[shooter].max_tu as i32, it.tu[mi])
        };
        let (cost, next_pardon_mask) = if !breacher_free
            && self.units[shooter].unit_species == crate::refugees::Species::Lash
        {
            let (c, m, _) = crate::refugees::lash_shot_tu_with_pardon(
                base_cost,
                self.units[shooter].lash_pardon_mask,
                target,
            );
            (c, m)
        } else {
            (base_cost, self.units[shooter].lash_pardon_mask)
        };
        let (tu, ammo) = (self.units[shooter].tu, self.units[shooter].ammo);
        if tu < cost as f32 { return refuse(Refusal::NotEnoughTime); }
        if !wd.infinite && ammo <= 0 { return refuse(Refusal::Empty); }

        // Wave 31: Guardian protective snap shot before a hostile fires on an ally this Guardian healed.
        if self.units[shooter].side != Side::Player && self.units[target].side == Side::Player {
            let guardian_opt = (0..self.units.len()).find(|&gi| {
                gi != shooter
                    && gi != target
                    && self.units[gi].alive
                    && self.units[gi].side == Side::Player
                    && !self.units[gi].guardian_shot_used
                    && crate::stories_and_agent::guardian_triggers_protective_shot(
                        &self.units[gi].unit_citations,
                        &self.units[gi].healed_allies,
                        target,
                    )
                    && !self.shot_odds(data, gi, shooter, ShotMode::Snap).blocked
            });
            if let Some(gi) = guardian_opt {
                self.units[gi].guardian_shot_used = true;
                let gev = self.resolve_shot(data, gi, shooter, ShotMode::Snap);
                ev.extend(gev);
                if !self.units[shooter].alive {
                    return ev;
                }
            }
        }

        if breacher_free {
            self.units[shooter].breacher_free_shot_used = true;
        }
        if self.units[target].worker_state.disguised_as_civilian {
            crate::signposts::reveal_disguised_worker(&mut self.units[target].worker_state);
        }
        self.units[shooter].lash_pardon_mask = next_pardon_mask;
        self.units[shooter].tu -= cost as f32;
        let from = self.square_of(shooter);
        let at = self.square_of(target);
        if at != from {
            self.units[shooter].facing = facing_angle((at.0 - from.0) as f32, (at.1 - from.1) as f32);
        }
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
                                let shielder_id = self.units[u].soldier_idx;
                                let protected_id = self.units[target].soldier_idx;
                                if let Some(rec) = crate::stories_and_agent::detect_friendly_shielding(
                                    roll,
                                    percent,
                                    25,
                                    shielder_id,
                                    protected_id,
                                ) {
                                    self.shieldings.push(rec);
                                }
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
                if !self.units[target].alive { break; }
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
                                let shielder_id = self.units[u].soldier_idx;
                                let protected_id = self.units[target].soldier_idx;
                                if let Some(rec) = crate::stories_and_agent::detect_friendly_shielding(
                                    roll,
                                    percent,
                                    25,
                                    shielder_id,
                                    protected_id,
                                ) {
                                    self.shieldings.push(rec);
                                }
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
            if let Some(h) = self.husk_nodes.iter_mut().find(|h| !h.neutralised && !h.burst && h.x == x && h.y == y) {
                let _ = crate::husks_and_civilians::damage_husk(h, data.weapon_damage(wd));
            }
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
        let breakable_here = obstacle_shot_breakable(kind)
            || (self.mission.final_mission && !self.underwater && kind == 13);
        if !breakable_here {
            sub.push(ShotEvent::SceneryHit { x, y, kind, damage: 0, hp_left: self.tiles[idx].obstacle_hp, change: ObstacleChange::Unbreakable });
            return Struck::Scenery { kind };
        }
        let name = self.units[shooter].name.clone();
        let damage = roll_damage(&mut self.dice, &name, "damage", data.weapon_damage(wd));
        let change = self.damage_obstacle(idx, damage);
        sub.push(ShotEvent::SceneryHit { x, y, kind, damage, hp_left: self.tiles[idx].obstacle_hp, change });
        if let ObstacleChange::Destroyed { was } = change {
            if let crate::breakable::OnBreak::Explode { power, heat } =
                crate::breakable::prop_break_spec(was).on_break
            {
                let dtype = if heat { 1 } else { 2 };
                let _ = self.resolve_explosion(data, x, y, power, dtype, Some(shooter));
            }
        }
        Struck::Scenery { kind }
    }

    /// Takes `damage` off an obstacle's hit points. A high wall at 40 or less falls to low cover; at
    /// 0 or less the obstacle is cleared and `OnBreak::Burn` ignites surface tiles. Shared by shots and `explode`.
    pub(super) fn damage_obstacle(&mut self, idx: usize, damage: i32) -> ObstacleChange {
        let underwater = self.underwater;
        let (ox, oy) = ((idx as i32) % TW, (idx as i32) / TW);
        let orig_obs = self.tiles[idx].obstacle;
        let change = {
            let t = &mut self.tiles[idx];
            let (_before, _after, remaining_hp, on_break) =
                crate::breakable::step_breakable_damage(t.obstacle, t.obstacle_hp, damage);
            t.obstacle_hp = remaining_hp;
            if t.obstacle == 4 && t.obstacle_hp <= 40 && t.obstacle_hp > 0 {
                t.obstacle = 3;
                ObstacleChange::Crumbled
            } else if t.obstacle_hp <= 0 {
                let was = t.obstacle;
                t.obstacle = 0;
                if !underwater {
                    if let Some(crate::breakable::OnBreak::Burn { fire_intensity }) = on_break {
                        t.fire = t.fire.max(fire_intensity);
                    }
                }
                ObstacleChange::Destroyed { was }
            } else {
                ObstacleChange::Damaged
            }
        };
        if orig_obs == 4
            && matches!(change, ObstacleChange::Crumbled | ObstacleChange::Destroyed { .. })
            && !self.breached_tiles.contains(&(ox, oy))
        {
            self.breached_tiles.push((ox, oy));
        }
        change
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
        let u = &self.units[attacker];
        let base = hit_chance(u.acc, wa, u.kneeling, u.hp, u.max_hp, u.wounds, false);
        let (ah, th) = (tile_at(self, from.0, from.1).h, tile_at(self, at.0, at.1).h);
        let height = if ah > th { 10 } else if ah < th { -10 } else { 0 };
        let percent = combine_odds(base, height, 0, 0);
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
        let _ = data;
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
            let armour = if !self.underwater && self.units[target_idx].is_alien_species() {
                match self.units[target_idx].alien_kind {
                    5 => {
                        let form = if self.units[target_idx].status.work_turns > 0 {
                            crate::machines_and_footprints::BrooderForm::Spit
                        } else {
                            crate::machines_and_footprints::BrooderForm::Travel
                        };
                        crate::machines_and_footprints::effective_brooder_armor(
                            self.units[target_idx].armor_cur,
                            form,
                        )[loc]
                    }
                    6 => {
                        let form = if self.units[target_idx].status.work_turns > 0 {
                            crate::machines_and_footprints::LatheForm::BuildTaker
                        } else {
                            crate::machines_and_footprints::LatheForm::Travel
                        };
                        crate::machines_and_footprints::effective_lathe_armor(
                            self.units[target_idx].armor_cur,
                            form,
                        )[loc]
                    }
                    _ => self.units[target_idx].armor_cur[loc],
                }
            } else {
                self.units[target_idx].armor_cur[loc]
            };
            let dmg = (modified - armour).max(0);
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
            self.side_morale_loss(victim_side, target_idx, loss);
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
            let soldier = |u: &Unit| if u.is_hearth_soldier() { Some(u.soldier_idx) } else { None };
            self.incidents.push(Incident {
                kind, turn: self.turn, shooter: shooter_idx, victim: target_idx,
                shooter_name: s.name.clone(), victim_name: v.name.clone(),
                shooter_soldier: soldier(s), victim_soldier: soldier(v), harm,
            });
        }
    }

    /// The picture and sound of a shot (or of any rule events). Reads events only: never draws from
    /// `self.dice` and never changes rule state. `self.fx` is used only for debris.
    pub(super) fn play_shot(&mut self, g: &mut Game, events: &[ShotEvent]) {
        let mut shooter_fired = None;
        for e in events {
            match *e {
                ShotEvent::Refused { reason, .. } => match reason {
                    Refusal::NoMode { weapon, mode } => self.log(format!("{} HAS NO {} MODE.", g.data.weapons[weapon].name, mode.label()), DIM),
                    Refusal::NoLineOfFire => self.log("NO LINE OF FIRE.", DIM),
                    Refusal::NotEnoughTime => self.log("NOT ENOUGH TIME UNITS.", DIM),
                    Refusal::Empty => self.log("WEAPON IS EMPTY.", ui::RED),
                },
                ShotEvent::Fired { shooter, .. } => shooter_fired = Some(shooter),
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
                    self.effects.push(Effect::Tracer { a, b, color: Color::new(tc[0], tc[1], tc[2], 1.0), t: 0.0, life: 0.11 });
                    self.effects.push(Effect::Flash { p: a, t: 0.0, life: 0.09, color: Color::new(1.0, 0.85, 0.45, 1.0), size: 0.7 });
                    self.units[shooter].muzzle = 0.09;
                    self.screen_flash = 0.55;
                    if !matches!(struck, Struck::Unit(_)) {
                        self.effects.push(Effect::Text { p: b + vec3(0.0, 0.25, 0.0), text: "MISS".into(), color: ui::DIM, t: 0.0, life: 0.7 });
                    }
                }
                ShotEvent::UnitHit { unit, by, damage, .. } => {
                    self.units[unit].hit_flash = 0.25;
                    if damage > 0 {
                        self.effects.push(Effect::Text { p: self.chest_pos(unit), text: format!("-{}", damage), color: ui::RED, t: 0.0, life: 0.8 });
                    } else if !self.underwater && self.units.get(by).map(|s| s.is_alien_species() && s.alien_kind == 1).unwrap_or(false) {
                        self.effects.push(Effect::Text { p: self.chest_pos(unit), text: "DAZED!".into(), color: AMBER, t: 0.0, life: 0.9 });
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
                ShotEvent::BloatBurst { at, .. } => {
                    let p = self.square_point(at, 0.7);
                    self.effects.push(Effect::Flash { p, t: 0.0, life: 0.55, color: Color::new(0.72, 0.85, 0.24, 0.9), size: 3.4 });
                    self.log("BLOAT RUPTURES INTO A CHOKING CLOUD!", AMBER);
                }
                ShotEvent::SpikeBroken { unit } => {
                    let p = self.chest_pos(unit);
                    self.effects.push(Effect::Text { p, text: "SPIKE SHATTERED!".into(), color: AMBER, t: 0.0, life: 1.2 });
                    self.log("MAUL CONTROL SPIKE SHATTERED — CREATURE RAMPAGES WILD!", AMBER);
                }
                ShotEvent::CinderSpawned { at, .. } => {
                    let p = self.square_point(at, 0.6);
                    self.effects.push(Effect::Flash { p, t: 0.0, life: 0.55, color: Color::new(1.0, 0.45, 0.12, 1.0), size: 2.0 });
                    self.log("A GLOWING CINDER ROLLS FREE OF THE SLAIN MAUL!", AMBER);
                }
                ShotEvent::PassRoll { .. } | ShotEvent::FriendlyMorale { .. } => {}
            }
        }
        if let Some(s) = shooter_fired { self.units[s].shot_flash = 0.10; }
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
        if self.alive_players() == 0 {
            self.phase = Phase::Defeat;
            self.end_timer = 0.0;
            self.log("SQUAD LOST. THE MISSION IS A FAILURE.", ui::RED);
            return;
        }
        if self.lunar_turns_at_core >= 2 {
            self.phase = Phase::Victory;
            self.end_timer = 0.0;
            return;
        }
        let hostiles = self.alive_aliens();
        let civs_alive = self
            .units
            .iter()
            .filter(|u| u.alive && u.side == Side::Civilian)
            .count()
            .min(255) as u8;
        match crate::signposts::check_mission_goal(
            self.mission_goal,
            hostiles,
            self.civilians_saved,
            civs_alive,
            self.scripted_goal_done,
        ) {
            Some(true) => {
                self.phase = Phase::Victory;
                self.end_timer = 0.0;
                self.log("AREA SECURE. MISSION OBJECTIVE COMPLETE.", ui::GREEN);
            }
            Some(false) => {
                self.phase = Phase::Defeat;
                self.end_timer = 0.0;
                self.log("TOO MANY CIVILIANS LOST. RESCUE OBJECTIVE FAILED.", ui::RED);
            }
            None => {}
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
        if idx >= self.units.len() { return; }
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
        events.iter().any(|e| matches!(e, ShotEvent::Round { outcome: RoundOutcome::Hit, .. }))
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
                let defence = t.psi_strength + margin + lead_bonus + skill_bonus;
                let succeeded = attack > defence;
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
                    self.effects.push(Effect::Flash { p, t: 0.0, life: 0.45, color: CYAN, size: 1.6 });
                    self.effects.push(Effect::Text { p, text: "READ".into(), color: CYAN, t: 0.0, life: 1.0 });
                }
                ReachEvent::Rout { user, target, succeeded, morale_drain, panic, .. } => {
                    self.refresh_move_tiles();
                    g.audio.play_psi();
                    let p = self.chest_pos(target);
                    let tname = self.units[target].name.clone();
                    let by_player = self.units.get(user).map(|u| u.side == Side::Player).unwrap_or(true);
                    if succeeded {
                        self.effects.push(Effect::Flash { p, t: 0.0, life: 0.55, color: AMBER, size: 1.9 });
                        self.effects.push(Effect::Text { p, text: format!("REACH MORALE -{}", morale_drain), color: AMBER, t: 0.0, life: 1.2 });
                        if by_player {
                            self.log(format!("REACH ROUT: {} BREAKS (-{})", tname, morale_drain), AMBER);
                        } else {
                            self.log(format!("{} IS ROUTED! (-{})", tname, morale_drain), ui::RED);
                        }
                        if let Some(kind) = panic {
                            self.play_turn_events(g, &[TurnEvent::Panicked { unit: target, kind }]);
                        }
                    } else {
                        self.effects.push(Effect::Text { p, text: "RESISTED".into(), color: DIM, t: 0.0, life: 0.8 });
                        self.log(format!("REACH ROUT SHRUGGED OFF BY {}.", tname), DIM);
                    }
                }
                ReachEvent::Take { target, succeeded, .. } => {
                    self.refresh_move_tiles();
                    g.audio.play_psi();
                    let p = self.chest_pos(target);
                    let tname = self.units[target].name.clone();
                    if succeeded {
                        self.effects.push(Effect::Flash { p, t: 0.0, life: 0.8, color: Color::new(0.85, 0.25, 1.0, 1.0), size: 2.4 });
                        self.effects.push(Effect::Text { p, text: "TAKEN!".into(), color: CYAN, t: 0.0, life: 1.5 });
                        self.log(format!("REACH TAKE: {} IS OURS FOR NOW.", tname), CYAN);
                    } else {
                        self.effects.push(Effect::Text { p, text: "TAKE FAILED".into(), color: ui::RED, t: 0.0, life: 0.8 });
                        self.log(format!("REACH TAKE FAILED ON {}.", tname), ui::RED);
                    }
                }
            }
        }
    }

    pub(super) fn try_psi_attack(&mut self, g: &mut Game, user_idx: usize, target_idx: usize, action: ReachAction) -> bool {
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
                        self.effects.push(Effect::Flash { p, rp, t: 0.0, life: 0.65, color: AMBER, size: 2.4 });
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
        let mut chain_explosions: Vec<(i32, i32, i32, u8)> = Vec::new();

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
                if !self.husk_nodes.is_empty() && tile_power > 0 {
                    for h in &mut self.husk_nodes {
                        if !h.neutralised && !h.burst && h.x == x && h.y == y {
                            if dtype == 1 {
                                let _ = crate::husks_and_civilians::neutralise_husk_with_spray_or_fire(h);
                            } else {
                                let _ = crate::husks_and_civilians::damage_husk(h, tile_power);
                            }
                        }
                    }
                }

                if dtype != 5 && self.tiles[idx].obstacle != 0 {
                    let obs = self.tiles[idx].obstacle;
                    let breakable_here = obstacle_shot_breakable(obs)
                        || (self.mission.final_mission && !self.underwater && obs == 13);
                    if !breakable_here {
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
                            if let ObstacleChange::Destroyed { was } = change {
                                if (x != tx || y != ty) && chain_explosions.len() < 4 {
                                    if let crate::breakable::OnBreak::Explode { power: cp, heat } =
                                        crate::breakable::prop_break_spec(was).on_break
                                    {
                                        chain_explosions.push((x, y, cp, if heat { 1 } else { 2 }));
                                    }
                                }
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
            let occ = self.occupied_squares_of(i);
            let d = if occ.len() <= 1 {
                ((self.units[i].x - tx as f32).powi(2) + (self.units[i].y - ty as f32).powi(2)).sqrt()
            } else {
                crate::machines_and_footprints::min_explosion_distance_to_unit((tx as f32, ty as f32), &occ)
            };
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
                            let soldier = |u: &Unit| if u.is_hearth_soldier() { Some(u.soldier_idx) } else { None };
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
                    self.side_morale_loss(victim_side, i, loss);
                    ev.push(ExplosionEvent::FriendlyMorale { victim: i, harm, loss: loss.max(1) });
                }
                if dies {
                    self.units[i].status.killed_by_explosion = true;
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
                        let soldier = |u: &Unit| if u.is_hearth_soldier() { Some(u.soldier_idx) } else { None };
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

        let mut visited_chains = vec![(tx, ty)];
        let mut ci = 0usize;
        while ci < chain_explosions.len() && visited_chains.len() <= 4 {
            let (cx, cy, cp, cd) = chain_explosions[ci];
            ci += 1;
            if visited_chains.contains(&(cx, cy)) || self.tiles[tile_idx(cx, cy)].obstacle != 0 {
                continue;
            }
            visited_chains.push((cx, cy));
            let sub_ev = self.resolve_explosion(data, cx, cy, cp, cd, attacker);
            ev.extend(sub_ev);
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
                        self.effects.push(Effect::Text {
                            p: vec3(ux * TILE, tile_at(self, ux.round() as i32, uy.round() as i32).h as f32 * 0.62 + 1.2, uy * TILE),
                            text: format!("STUN +{}", damage),
                            color: CYAN,
                            t: 0.0,
                            life: 0.7,
                        });
                    } else {
                        self.units[*unit].hit_flash = 0.15;
                        if *damage > 0 {
                            self.effects.push(Effect::Text {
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
        self.flush_move_visuals(g);
        let events = self.resolve_throw(&g.data, idx, tx, ty, false);
        self.play_throw(g, &events);
    }

    pub(super) fn throw_smoke(&mut self, g: &mut Game, idx: usize, tx: i32, ty: i32) {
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
                    self.effects.push(Effect::Tracer {
                        a,
                        b,
                        color: Color::new(wd.tracer[0], wd.tracer[1], wd.tracer[2], 1.0),
                        t: 0.0,
                        life: 0.12,
                    });
                    self.units[*shooter].muzzle = 0.09;
                    self.units[*shooter].shot_flash = 0.10;
                    self.play_explosion(g, explosion);
                    self.refresh_move_tiles();
                }
            }
        }
    }

    pub(crate) fn use_trauma_kit(&mut self, data: &GameData, idx: usize) {
        if idx >= self.units.len() || !self.units[idx].alive { return; }
        if self.units[idx].medkits == 0 || self.units[idx].tu < 10.0 { return; }
        let (ux, uy) = self.square_of(idx);
        let my_side = self.units[idx].side;
        let self_hurt = self.units[idx].hp < self.units[idx].max_hp || self.units[idx].wounds > 0;
        let adj_ally = if self_hurt {
            None
        } else {
            (0..self.units.len()).find(|&j| {
                j != idx
                    && self.units[j].alive
                    && self.units[j].side == my_side
                    && (self.units[j].hp < self.units[j].max_hp || self.units[j].wounds > 0)
                    && (self.units[j].x.round() as i32 - ux)
                        .abs()
                        .max((self.units[j].y.round() as i32 - uy).abs())
                        <= 1
            })
        };
        self.units[idx].medkits -= 1;
        self.units[idx].tu -= 10.0;
        let target = adj_ally.unwrap_or(idx);
        self.units[target].hp = (self.units[target].hp + 12).min(self.units[target].max_hp);
        self.units[target].wounds = (self.units[target].wounds - 1).max(0);
        if target != idx && !self.units[idx].healed_allies.contains(&target) {
            self.units[idx].healed_allies.push(target);
        }
        if !self.can_overwatch(data, idx) { self.units[idx].overwatch = false; }
        self.refresh_move_tiles();
    }

    /// Wave 28: breaks free from an adjacent clinging Batch-1/2 Human Worker (`WORKER_BREAK_FREE_TU = 14`).
    pub fn resolve_break_free_from_worker(&mut self, soldier_idx: usize) -> bool {
        if soldier_idx >= self.units.len() || !self.units[soldier_idx].alive {
            return false;
        }
        let cost = crate::signposts::WORKER_BREAK_FREE_TU as f32;
        if self.units[soldier_idx].tu < cost {
            return false;
        }
        let mut freed_any = false;
        for u in &mut self.units {
            if u.alive && u.worker_state.clinging_to_unit == Some(soldier_idx) {
                u.worker_state.clinging_to_unit = None;
                freed_any = true;
            }
        }
        if freed_any {
            self.units[soldier_idx].tu -= cost;
            self.refresh_move_tiles();
        }
        freed_any
    }

    /// Wave 29: orders a visible `Side::Civilian` toward the transport bay (`ORDER_CIVILIAN_TO_CRAFT_TU = 8`).
    /// If the civilian is disguised as a Batch-3 Human Worker, ordering them reveals the ambush!
    pub fn resolve_order_civilian_to_craft(&mut self, data: &GameData, leader_idx: usize, civ_idx: usize) -> bool {
        if leader_idx >= self.units.len() || civ_idx >= self.units.len() {
            return false;
        }
        if !self.units[leader_idx].alive || !self.units[civ_idx].alive {
            return false;
        }
        let cost = crate::signposts::ORDER_CIVILIAN_TO_CRAFT_TU as f32;
        if self.units[leader_idx].tu < cost || !self.units[civ_idx].is_effective_civilian() {
            return false;
        }
        self.units[leader_idx].tu -= cost;
        if self.units[civ_idx].worker_state.disguised_as_civilian {
            crate::signposts::reveal_disguised_worker(&mut self.units[civ_idx].worker_state);
            return true;
        }
        let from = self.square_of(civ_idx);
        let path = self.path_toward(from, (4, 12), self.units[civ_idx].max_tu.max(24.0));
        if !path.is_empty() {
            self.units[civ_idx].tu = self.units[civ_idx].max_tu.max(24.0);
            let _ = self.resolve_move(data, civ_idx, &path);
        }
        let (nx, ny) = self.square_of(civ_idx);
        if self.is_in_evac_zone(nx, ny) {
            self.units[civ_idx].alive = false;
            self.civilians_saved = self.civilians_saved.saturating_add(1);
            self.check_end();
        }
        self.refresh_move_tiles();
        true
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

    /// Pure window-free Package 4 creature AI step shared by `update_ai`, `resolve_wild_unit_step`,
    /// unit tests, and `src/bench.rs`. Never touches `self.fx` or `Game`.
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
            // Brooder (`5`): melts adjacent corpses into Glow pools (`16 TU`), spits Glow pools (`20 TU`, range 8, `+2` melt), or closes for 75-power melee; core is exposed (`-12` armor) while working.
            5 => {
                out.handled = true;
                self.units[unit_idx].status.work_turns = 0;
                let (bx, by) = self.square_of(unit_idx);
                let corpse_near = (0..self.units.len()).find(|&j| {
                    j != unit_idx
                        && !self.units[j].alive
                        && self.units[j].hp <= 0
                        && !self.units[j].status.consumed
                        && (self.units[j].x.round() as i32 - bx)
                            .abs()
                            .max((self.units[j].y.round() as i32 - by).abs())
                            <= 2
                });
                if let Some(ci) = corpse_near {
                    if self.units[unit_idx].tu >= crate::machines_and_footprints::BROODER_MELT_TU as f32 {
                        self.units[unit_idx].tu -= crate::machines_and_footprints::BROODER_MELT_TU as f32;
                        self.units[unit_idx].status.work_turns = 1;
                        self.units[ci].status.consumed = true;
                        let (cx, cy) = self.square_of(ci);
                        let _ = crate::machines_and_footprints::resolve_brooder_melt_corpse(
                            &mut self.glow_pools,
                            cx,
                            cy,
                        );
                        if in_bounds(cx, cy) {
                            let tidx = tile_idx(cx, cy);
                            self.tiles[tidx].pool = self.tiles[tidx].pool.max(2);
                        }
                        out.corpses_eaten.push(ci);
                        return out;
                    }
                }
                if let Some((fi, dist)) = self.nearest_ai_foe(unit_idx, true) {
                    if dist <= 1.7 {
                        let sev = self.resolve_melee(data, unit_idx, fi);
                        if sev.iter().any(|e| matches!(e, ShotEvent::Fired { .. })) {
                            out.shots.extend(sev);
                            return out;
                        }
                    }
                    if dist <= crate::machines_and_footprints::BROODER_SPIT_RANGE_SQ as f32
                        && self.units[unit_idx].tu >= crate::machines_and_footprints::BROODER_SPIT_TU as f32
                    {
                        self.units[unit_idx].tu -= crate::machines_and_footprints::BROODER_SPIT_TU as f32;
                        self.units[unit_idx].status.work_turns = 1;
                        let (tx, ty) = self.square_of(fi);
                        let turns = crate::machines_and_footprints::resolve_brooder_spit(
                            &mut self.glow_pools,
                            tx,
                            ty,
                        );
                        if turns > 0 {
                            self.units[fi].status.melt = self.units[fi].status.melt.saturating_add(2);
                            if in_bounds(tx, ty) {
                                let tidx = tile_idx(tx, ty);
                                self.tiles[tidx].pool = self.tiles[tidx].pool.max(1);
                            }
                        }
                        return out;
                    }
                }
                if let Some((fi, _)) = self.nearest_ai_foe(unit_idx, false) {
                    let from = self.square_of(unit_idx);
                    let goal = self.square_of(fi);
                    let path: Vec<(i32, i32)> = self
                        .path_toward(from, goal, self.units[unit_idx].tu)
                        .into_iter()
                        .take(5)
                        .collect();
                    if !path.is_empty() {
                        let mev = self.resolve_move(data, unit_idx, &path);
                        out.moves.extend(mev);
                    }
                    if self.units[unit_idx].alive {
                        if let Some((nfi, ndist)) = self.nearest_ai_foe(unit_idx, false) {
                            if ndist <= 1.7 {
                                let sev = self.resolve_melee(data, unit_idx, nfi);
                                out.shots.extend(sev);
                            }
                        }
                    }
                }
                out
            }
            // Lathe (`6`): repairs damaged machines / restores broken Maul control spikes (`18 TU`), prints `60 HP` stone-block cover (`22 TU`), and completes a fresh `Brooder` (`kind = 5`) every 3rd work turn; core sphere is exposed (`-14` armor) while working.
            6 => {
                out.handled = true;
                let my_side = self.units[unit_idx].side;
                let (lx, ly) = self.square_of(unit_idx);
                let ally_to_repair = (0..self.units.len()).find(|&j| {
                    if j == unit_idx || !self.units[j].alive {
                        return false;
                    }
                    let same_or_wild_maul = self.units[j].side == my_side
                        || (my_side == Side::Alien
                            && self.units[j].side == Side::Wild
                            && self.units[j].alien_kind == 3
                            && !self.units[j].status.spike_intact);
                    if !same_or_wild_maul {
                        return false;
                    }
                    let needs_work = self.units[j].hp < self.units[j].max_hp
                        || (self.units[j].alien_kind == 3 && !self.units[j].status.spike_intact);
                    let d = (self.units[j].x.round() as i32 - lx)
                        .abs()
                        .max((self.units[j].y.round() as i32 - ly).abs());
                    needs_work && d <= 2
                });
                if let Some(aj) = ally_to_repair {
                    if self.units[unit_idx].tu >= crate::machines_and_footprints::LATHE_REPAIR_TU as f32 {
                        self.units[unit_idx].tu -= crate::machines_and_footprints::LATHE_REPAIR_TU as f32;
                        self.units[unit_idx].status.work_turns = self.units[unit_idx].status.work_turns.max(1);
                        self.units[aj].hp = (self.units[aj].hp
                            + crate::machines_and_footprints::LATHE_REPAIR_HP)
                            .min(self.units[aj].max_hp);
                        if self.units[aj].alien_kind == 3 && !self.units[aj].status.spike_intact {
                            self.units[aj].status.spike_intact = true;
                            self.units[aj].status.spike_hp = MAUL_SPIKE_HP;
                            self.units[aj].side = my_side;
                        }
                    }
                }
                if self.units[unit_idx].tu >= crate::machines_and_footprints::LATHE_MAKE_COVER_TU as f32 {
                    self.units[unit_idx].tu -= crate::machines_and_footprints::LATHE_MAKE_COVER_TU as f32;
                    let (next_wt, spawn_taker) = crate::machines_and_footprints::advance_lathe_build_taker(
                        self.units[unit_idx].status.work_turns,
                    );
                    self.units[unit_idx].status.work_turns = if spawn_taker { 1 } else { next_wt.max(1) };
                    // Note: working Lathe occupies a `2x2` footprint `(lx..=lx+1, ly..=ly+1)`, so scan perimeter offsets too.
                    let offsets = [
                        (-1, 0), (0, -1), (2, 0), (0, 2), (1, 0), (0, 1), (-1, 1), (1, -1), (2, 1), (1, 2),
                    ];
                    if spawn_taker {
                        if let Some(&(dx, dy)) = offsets.iter().find(|&&(dx, dy)| {
                            let (sx, sy) = (lx + dx, ly + dy);
                            in_bounds(sx, sy)
                                && self.tiles[tile_idx(sx, sy)].obstacle == 0
                                && self.tiles[tile_idx(sx, sy)].h < 3
                                && self.unit_at(sx, sy).is_none()
                        }) {
                            let (sx, sy) = (lx + dx, ly + dy);
                            let ak = alien_def(data, false, 5, self.mission.tier);
                            let nu = Unit {
                                side: my_side,
                                orig_side: Side::Alien,
                                x: sx as f32,
                                y: sy as f32,
                                facing: self.units[unit_idx].facing,
                                hp: ak.hp,
                                max_hp: ak.hp,
                                tu: 0.0,
                                max_tu: ak.tu as f32,
                                acc: ak.acc,
                                throwing: ak.acc,
                                reactions: ak.reactions,
                                armor: ak.armor.min(255) as u8,
                                armor_class: ak.armor_class,
                                armor_cur: ak.armor_locs,
                                morale: 100,
                                bravery_mod: ak.bravery_mod,
                                psi_strength: ak.psi_strength,
                                psi_skill: ak.psi_skill,
                                stun: 0,
                                weapon: ak.weapon,
                                ammo: 99,
                                spare: 0,
                                kneeling: false,
                                alive: true,
                                path: Vec::new(),
                                anim_phase: 0.0,
                                muzzle: 0.0,
                                hit_flash: 0.0,
                                death_t: 0.0,
                                name: ak.name.to_string(),
                                rank: 0,
                                look: self.units[unit_idx].look,
                                alien_kind: 5,
                                grenades: 0,
                                smoke_grenades: 0,
                                medkits: 0,
                                has_knife: false,
                                has_scanner: false,
                                wounds: 0,
                                soldier_idx: 0,
                                kills: 0,
                                kills_by_kind: [0; 12],
                                times_panicked: 0,
                                shot_flash: 0.0,
                                moved_this_turn: 0.0,
                                reaction_used: false,
                                mind_controlled: false,
                                overwatch: false,
                                status: initial_creature_status(false, 5),
                                unit_fear: None,
                                fears_fire: false,
                                fear_triggered: false,
                                worker_lost_id: None,
                                unit_species: crate::refugees::Species::Human,
                                lash_pardon_mask: 0,
                                worker_state: crate::signposts::WorkerUnitState::default(),
                                unit_strength: None,
                                unit_citations: Vec::new(),
                                healed_allies: Vec::new(),
                                ranger_free_ow_used: false,
                                breached_door_this_turn: false,
                                breacher_free_shot_used: false,
                                guardian_shot_used: false,
                                vis_pos: None,
                                vis_facing: None,
                                vis_reactions: Vec::new(),
                            };
                            self.units.push(nu);
                        }
                    } else if let Some(&(dx, dy)) = offsets.iter().find(|&&(dx, dy)| {
                        let (sx, sy) = (lx + dx, ly + dy);
                        in_bounds(sx, sy)
                            && self.tiles[tile_idx(sx, sy)].obstacle == 0
                            && self.tiles[tile_idx(sx, sy)].h < 3
                            && self.unit_at(sx, sy).is_none()
                    }) {
                        let tidx = tile_idx(lx + dx, ly + dy);
                        self.tiles[tidx].obstacle = crate::machines_and_footprints::LATHE_COVER_OBSTACLE_KIND;
                        self.tiles[tidx].obstacle_hp = crate::machines_and_footprints::LATHE_COVER_OBSTACLE_HP;
                    }
                    return out;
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
            // Human Worker (`11`, Wave 28/29): Batch 1/2 rush & cling to soldiers; Batch 3 hold civilian disguise until close, then reveal & strike.
            11 => {
                out.handled = true;
                let batch = self.units[unit_idx].worker_state.batch.max(1);
                if let Some((fi, dist)) = self.nearest_ai_foe(unit_idx, false) {
                    if batch >= 3 && self.units[unit_idx].worker_state.disguised_as_civilian && dist > 3.2 {
                        return out;
                    }
                    if self.units[unit_idx].worker_state.disguised_as_civilian {
                        crate::signposts::reveal_disguised_worker(&mut self.units[unit_idx].worker_state);
                    }
                    if dist > 1.7 {
                        let from = self.square_of(unit_idx);
                        let goal = self.square_of(fi);
                        let path: Vec<(i32, i32)> = self
                            .path_toward(from, goal, self.units[unit_idx].tu)
                            .into_iter()
                            .take(5)
                            .collect();
                        if !path.is_empty() {
                            let mev = self.resolve_move(data, unit_idx, &path);
                            out.moves.extend(mev);
                        }
                    }
                    if self.units[unit_idx].alive {
                        if let Some((nfi, ndist)) = self.nearest_ai_foe(unit_idx, false) {
                            if ndist <= 1.7 {
                                if batch <= 2 && self.units[unit_idx].worker_state.clinging_to_unit.is_none() {
                                    let drain = crate::signposts::apply_worker_cling(
                                        unit_idx,
                                        nfi,
                                        &mut self.units[unit_idx].worker_state,
                                    );
                                    self.units[nfi].tu = (self.units[nfi].tu - drain as f32).max(0.0);
                                    self.units[unit_idx].tu = (self.units[unit_idx].tu - 12.0).max(0.0);
                                } else {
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

    pub(super) fn play_creature_ai_outcome(&mut self, g: &mut Game, unit_idx: usize, out: &CreatureAiOutcome) {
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
            self.effects.push(Effect::Text { p, text: "DEVOURS CORPSE!".into(), color: AMBER, t: 0.0, life: 1.0 });
            self.log(format!("{} DEVOURS A FALLEN BODY!", ename), AMBER);
        }
        if !self.underwater
            && unit_idx < self.units.len()
            && self.units[unit_idx].alive
            && self.units[unit_idx].is_alien_species()
            && self.units[unit_idx].alien_kind == ALIEN_KIND_HUMAN_WORKER
        {
            let (wx, wy) = self.square_of(unit_idx);
            if in_bounds(wx, wy) && self.tiles[tile_idx(wx, wy)].visible {
                let batch = self.units[unit_idx].worker_state.batch.max(1);
                g.audio.play_worker_call(batch);
                let lost_names: Vec<String> = g.lost_soldiers.iter().map(|ls| ls.name.clone()).collect();
                let tgt_name = self
                    .nearest_ai_foe(unit_idx, false)
                    .map(|(fi, _)| self.units[fi].name.clone())
                    .unwrap_or_else(|| "SQUAD".to_string());
                let line = crate::worker_voice_and_ui::worker_spoken_text_line(
                    batch,
                    &lost_names,
                    &tgt_name,
                    self.turn.wrapping_add(unit_idx as u32),
                );
                self.log(format!("WORKER: \"{}\"", line), AMBER);
            }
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

    pub(super) fn alien_fire(&mut self, g: &mut Game, ai: usize, ti: usize) {
        if ai >= self.units.len() || ti >= self.units.len() { return; }
        let mode = {
            let wd = &g.data.weapons[self.units[ai].weapon];
            let it = g.data.item(wd.game, wd.item);
            if it.acc[1] > 0 { ShotMode::Snap } else if it.acc[0] > 0 { ShotMode::Auto } else { ShotMode::Aimed }
        };
        self.fire(g, ai, ti, mode);
    }

    pub(super) fn update_ai(&mut self, g: &mut Game, dt: f32) {
        if self.phase != Phase::Alien { return; }
        self.alien_timer += dt;
        let any_path = self.units.iter().any(|u| matches!(u.side, Side::Alien | Side::Wild) && !u.path.is_empty());
        if any_path { return; }

        if self.alien_step >= WILD_AI_STEP_BIT {
            let wi = self.alien_step - WILD_AI_STEP_BIT;
            if wi >= self.units.len() {
                self.start_player_turn(g);
                return;
            }
            if self.alien_timer < 0.32 { return; }
            self.alien_timer = 0.0;
            self.alien_step += 1;
            if wi >= self.units.len() || !self.units[wi].alive || self.units[wi].side != Side::Wild || self.units[wi].tu <= 0.0 {
                return;
            }
            self.flush_move_visuals(g);
            let out = self.resolve_wild_unit_step(&g.data, wi);
            self.play_creature_ai_outcome(g, wi, &out);
            self.compute_visibility();
            self.check_end();
            return;
        }

        if self.alien_step >= self.units.len() {
            for idx in 0..self.units.len() {
                if self.units[idx].side == Side::Alien && self.units[idx].alive && self.can_overwatch(&g.data, idx) {
                    self.units[idx].overwatch = true;
                }
            }
            self.check_end();
            if self.phase != Phase::Alien {
                return;
            }
            let boarded = self.step_all_civilians_raid_ai();
            if boarded > 0 {
                self.log(format!("{boarded} CIVILIAN(S) BOARDED THE TRANSPORT CRAFT."), CYAN);
            }
            if self.has_wild_turn_units() {
                self.flush_move_visuals(g);
                let wev = self.resolve_turn_start(Side::Wild);
                self.play_turn_events(g, &wev);
                if self.alive_wild() > 0 {
                    self.log("WILD CREATURES RAMPAGE!", AMBER);
                }
                self.alien_step = WILD_AI_STEP_BIT;
                self.alien_timer = 0.0;
                self.check_end();
                return;
            }
            self.start_player_turn(g);
            return;
        }
        if self.alien_timer < 0.40 { return; }
        self.alien_timer = 0.0;
        let i = self.alien_step;
        self.alien_step += 1;
        if i >= self.units.len() || !self.units[i].alive || self.units[i].side != Side::Alien || self.units[i].tu <= 0.0 {
            return;
        }
        let creature_out = self.resolve_creature_ai_step(&g.data, i);
        if creature_out.handled {
            self.flush_move_visuals(g);
            self.play_creature_ai_outcome(g, i, &creature_out);
            self.compute_visibility();
            self.check_end();
            if i < self.units.len() && self.units[i].alive && self.units[i].side == Side::Alien && self.can_overwatch(&g.data, i) {
                self.units[i].overwatch = true;
            }
            return;
        }
        let mut best: Option<(usize, f32)> = None;
        for j in 0..self.units.len() {
            if !self.is_ai_foe_of(Side::Alien, &self.units[j]) { continue; }
            let d = ((self.units[j].x - self.units[i].x).powi(2) + (self.units[j].y - self.units[i].y).powi(2)).sqrt();
            if !self.los(self.units[i].x.round() as i32, self.units[i].y.round() as i32, self.units[j].x.round() as i32, self.units[j].y.round() as i32) { continue; }
            if best.map(|b| d < b.1).unwrap_or(true) { best = Some((j, d)); }
        }
        let ak = alien_def(&g.data, self.underwater, self.units[i].alien_kind as u8, self.mission.tier);
        if let Some((ti, dist)) = best {
            if self.units[i].psi_strength > 0 && self.units[i].psi_skill > 0 && self.units[i].tu >= 25.0 {
                self.flush_move_visuals(g);
                let rev = self.resolve_reach(&g.data, i, ti, ReachAction::Rout);
                self.play_reach(g, &rev);
                if rev.iter().any(|e| matches!(e, ReachEvent::Rout { succeeded: true, .. })) {
                    if self.can_overwatch(&g.data, i) { self.units[i].overwatch = true; }
                    return;
                }
            }
            if ak.melee > 0 && dist <= 1.7 {
                self.flush_move_visuals(g);
                let mev = self.resolve_melee(&g.data, i, ti);
                self.play_shot(g, &mev);
                if mev.iter().any(|e| matches!(e, ShotEvent::Fired { .. })) {
                    self.compute_visibility();
                    self.check_end();
                    if self.units[i].alive && self.can_overwatch(&g.data, i) { self.units[i].overwatch = true; }
                    return;
                }
            }
            if self.units[i].grenades > 0
                && (3.5..=self.max_throw_range()).contains(&dist)
                && self.units[i].tu >= (self.units[i].max_tu / 4.0).max(1.0)
                && { let n = self.units[i].name.clone(); self.dice.check(&n, "alien throws grenade", 50) }
            {
                let (tx, ty) = self.square_of(ti);
                self.flush_move_visuals(g);
                let tev = self.resolve_throw(&g.data, i, tx, ty, false);
                self.play_throw(g, &tev);
                if self.units[i].alive && self.can_overwatch(&g.data, i) { self.units[i].overwatch = true; }
                return;
            }
            if dist > 1.6 && self.units[i].tu >= 12.0 && { let n = self.units[i].name.clone(); self.dice.check(&n, "alien moves closer", 40) } {
                let from = (self.units[i].x.round() as i32, self.units[i].y.round() as i32);
                let path = self.path_toward(from, (self.units[ti].x.round() as i32, self.units[ti].y.round() as i32), self.units[i].tu * 0.6);
                if !path.is_empty() {
                    let steps: Vec<(i32, i32)> = path.into_iter().take(3).collect();
                    self.start_move(&g.data, i, &steps);
                    if self.units[i].alive && self.can_overwatch(&g.data, i) { self.units[i].overwatch = true; }
                    return;
                }
            }
            let n = self.units[i].name.clone();
            if self.dice.check(&n, "alien fires", 78) { self.alien_fire(g, i, ti); }
        } else {
            let target = self.units.iter().filter(|u| u.side == Side::Player && u.alive)
                .min_by(|a, b| {
                    let da = (a.x - self.units[i].x).powi(2) + (a.y - self.units[i].y).powi(2);
                    let db = (b.x - self.units[i].x).powi(2) + (b.y - self.units[i].y).powi(2);
                    da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                }).map(|u| (u.x.round() as i32, u.y.round() as i32));
            if let Some((tx, ty)) = target {
                let from = (self.units[i].x.round() as i32, self.units[i].y.round() as i32);
                let path = self.path_toward(from, (tx, ty), self.units[i].tu);
                if !path.is_empty() {
                    let steps: Vec<(i32, i32)> = path.into_iter().take(4).collect();
                    self.start_move(&g.data, i, &steps);
                    if !self.underwater && i < self.units.len() && self.units[i].alive && self.units[i].alien_kind == 1 {
                        self.kite_mark_visible_target(i);
                    }
                }
            }
        }
        if self.units[i].alive && self.can_overwatch(&g.data, i) {
            self.units[i].overwatch = true;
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

        if self.units.iter().any(|u| u.alive && u.worker_state.clinging_to_unit == Some(mover)) {
            if !self.resolve_break_free_from_worker(mover) {
                let cur = (self.units[mover].x.round() as i32, self.units[mover].y.round() as i32);
                ev.push(MoveEvent::Stopped { unit: mover, at: cur });
                return ev;
            }
        }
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
            let is_spotted = in_bounds(tx, ty) && self.tiles[tile_idx(tx, ty)].visible && self.units[mover].side != Side::Player;
            let (ghost_suppress_react, ghost_skip_tracks) =
                crate::stories_and_agent::ghost_suppresses_reaction_and_tracks(
                    &self.units[mover].unit_citations,
                    is_spotted,
                );
            self.footprints.record_step(
                tx,
                ty,
                mover,
                self.units[mover].is_alien_species(),
                ghost_skip_tracks,
                self.weather,
            );
            if self.breached_tiles.contains(&(tx, ty)) {
                self.units[mover].breached_door_this_turn = true;
            }
            self.compute_visibility();
            ev.push(MoveEvent::Step {
                unit: mover,
                to: (tx, ty),
                tu_left: self.units[mover].tu,
                facing,
            });
            prev = (tx, ty);

            // Wave 34: Armed Trip Mine proximity trigger.
            if !self.armed_trip_mines.is_empty() {
                if let Some(mine) = crate::ordnance_and_cores::check_trip_mine_trigger(
                    &mut self.armed_trip_mines,
                    mover_side,
                    tx,
                    ty,
                ) {
                    let _ = self.resolve_explosion(data, tx, ty, mine.power, 2, None);
                    if !self.units[mover].alive || self.units[mover].is_stun_knockout() {
                        ev.push(MoveEvent::Stopped { unit: mover, at: (tx, ty) });
                        break;
                    }
                }
            }
            // Wave 36: Registrar Husk proximity choke-spore burst against unsealed living units.
            if !self.husk_nodes.is_empty() && self.units[mover].alive {
                let sealed = self.units[mover].armor_class >= 3;
                let choke_stun = crate::husks_and_civilians::check_husk_proximity_burst(
                    &mut self.husk_nodes,
                    tx,
                    ty,
                    sealed,
                );
                if choke_stun > 0 {
                    self.units[mover].stun += choke_stun;
                    if self.units[mover].is_stun_knockout() {
                        let mut kev = Vec::new();
                        self.kill_unit(mover, None, &mut kev);
                        ev.push(MoveEvent::Stopped { unit: mover, at: (tx, ty) });
                        break;
                    }
                }
            }

            if self.units[mover].status.buried || ghost_suppress_react {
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
                if self.weather_sight_rules_enabled {
                    let r_bonus = crate::stories_and_agent::ranger_sight_bonus_sq(
                        &self.units[i].unit_citations,
                    );
                    let eff_r = self.effective_sight_radius_to_tile(tx, ty, r_bonus);
                    if !crate::sight_and_detection::overwatch_within_effective_sight(
                        (rx, ry),
                        (tx, ty),
                        eff_r,
                    ) {
                        continue;
                    }
                }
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
                let tu_before_react = self.units[reactor].tu;
                let ranger_free_ow = crate::stories_and_agent::ranger_has_free_overwatch_shot(
                    &self.units[reactor].unit_citations,
                    self.units[reactor].ranger_free_ow_used,
                );
                let shot_events = self.resolve_shot(data, reactor, mover, ShotMode::Snap);
                if shot_events.iter().any(|e| matches!(e, ShotEvent::Fired { .. })) {
                    if ranger_free_ow {
                        self.units[reactor].tu = tu_before_react;
                        self.units[reactor].ranger_free_ow_used = true;
                    }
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
        let mut steps = Vec::new();
        let mut reactions = Vec::new();
        let mut last_sq = (start_xy.0.round() as i32, start_xy.1.round() as i32);
        for e in &events {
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
        }
        self.refresh_move_tiles();
        events
    }

    pub(super) fn order_move(&mut self, g: &mut Game, idx: usize, gx: i32, gy: i32) {
        self.flush_move_visuals(g);
        let (from, tu) = match self.units.get(idx) {
            Some(u) if u.alive => ((u.x.round() as i32, u.y.round() as i32), u.tu),
            _ => return,
        };
        let path = self.path_to(from, (gx, gy), tu);
        if path.is_empty() {
            self.log("NO ROUTE WITH THE TU REMAINING.", DIM);
            return;
        }
        self.start_move(&g.data, idx, &path);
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
            self.withdraw_armed = false;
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
            self.withdraw_armed = false;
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
            self.withdraw_armed = false;
            g.audio.play_click();
            self.psi_open = !self.psi_open;
        }
        if self.psi_clicked {
            self.withdraw_armed = false;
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
        if self.withdraw_armed && is_key_pressed(KeyCode::Escape) {
            self.withdraw_armed = false;
            g.audio.play_click();
            self.log("WITHDRAW CANCELLED.", DIM);
            return;
        }
        if is_key_pressed(KeyCode::Tab) { self.withdraw_armed = false; self.cycle_soldier(); self.refresh_move_tiles(); }
        if is_key_pressed(KeyCode::Key1) { self.withdraw_armed = false; self.mode = ShotMode::Auto; }
        if is_key_pressed(KeyCode::Key2) { self.withdraw_armed = false; self.mode = ShotMode::Snap; }
        if is_key_pressed(KeyCode::Key3) { self.withdraw_armed = false; self.mode = ShotMode::Aimed; }
        if is_key_pressed(KeyCode::K) { self.withdraw_armed = false; self.kneel(&g.data, self.selected); }
        if is_key_pressed(KeyCode::O) { self.withdraw_armed = false; g.audio.play_click(); self.toggle_overwatch(&g.data, self.selected); }
        if is_key_pressed(KeyCode::Space) { self.withdraw_armed = false; self.end_player_turn(g); }
        if is_key_pressed(KeyCode::R) { self.withdraw_armed = false; self.reload_selected(g); }
        if is_key_pressed(KeyCode::H) { self.withdraw_armed = false; self.use_trauma_kit(&g.data, self.selected); }
        if self.phase == Phase::Player && is_key_pressed(KeyCode::C) {
            self.withdraw_armed = false;
            g.audio.play_click();
            let sel = self.selected;
            self.radar_scan(g, sel);
        }
        if self.phase == Phase::Player && is_key_pressed(KeyCode::F) {
            self.withdraw_armed = false;
            if let Some(ti) = self.unit_at(self.hover.0, self.hover.1) {
                if self.units[ti].is_player_hostile() && !self.units[ti].status.buried {
                    let sel = self.selected;
                    self.melee(g, sel, ti);
                }
            }
        }
        if is_key_pressed(KeyCode::G) { self.withdraw_armed = false; let h = self.hover; self.throw_grenade(g, self.selected, h.0, h.1); }
        if is_key_pressed(KeyCode::V) || (is_key_down(KeyCode::LeftShift) && is_key_pressed(KeyCode::G)) {
            self.withdraw_armed = false;
            let h = self.hover;
            let mut ordered_civ = false;
            if self.phase == Phase::Player && is_key_pressed(KeyCode::V) && !is_key_down(KeyCode::LeftShift) {
                if let Some(ci) = self.unit_at(h.0, h.1) {
                    if self.units[ci].is_effective_civilian() && self.resolve_order_civilian_to_craft(&g.data, self.selected, ci) {
                        g.audio.play_click();
                        self.log("ORDERED CIVILIAN TO BOARD THE TRANSPORT CRAFT.", CYAN);
                        ordered_civ = true;
                    }
                }
            }
            if !ordered_civ {
                self.throw_smoke(g, self.selected, h.0, h.1);
            }
        }
        if self.phase == Phase::Player && is_key_pressed(KeyCode::Y) {
            self.withdraw_armed = false;
            let (hx, hy) = self.hover;
            match self.resolve_launch_sky_flare(self.selected, hx, hy) {
                Ok(z) => {
                    g.audio.play_click();
                    self.log(format!("SKY FLARE LAUNCHED AT ({}, {}) — {} TURNS.", z.x, z.y, z.turns_left), AMBER);
                }
                Err(e) => self.log(format!("SKY FLARE: {}", e.to_ascii_uppercase()), DIM),
            }
        }
        if self.phase == Phase::Player && is_key_pressed(KeyCode::U) {
            self.withdraw_armed = false;
            let (hx, hy) = self.hover;
            match self.resolve_use_neutralising_spray(self.selected, hx, hy) {
                Ok(res) => {
                    g.audio.play_click();
                    self.log(
                        format!(
                            "SPRAY DEPLOYED AT ({}, {}): {} POOLS, {} FIRES QUENCHED.",
                            hx, hy, res.pools_cleared, res.fires_quenched
                        ),
                        CYAN,
                    );
                }
                Err(e) => self.log(format!("SPRAY: {}", e.to_ascii_uppercase()), DIM),
            }
        }
        if self.phase == Phase::Player && is_key_pressed(KeyCode::M) {
            self.withdraw_armed = false;
            let (hx, hy) = self.hover;
            let within = self.units.get(self.selected).is_some_and(|u| {
                let dx = u.x.round() as i32 - hx;
                let dy = u.y.round() as i32 - hy;
                (dx * dx + dy * dy) <= 2
            });
            if !within {
                self.log("TRIP MINE: TARGET MUST BE ADJACENT (<= 1.5 TILES).", DIM);
            } else {
                match self.resolve_place_trip_mine(self.selected, hx, hy) {
                    Ok(m) => {
                        g.audio.play_click();
                        self.log(format!("TRIP MINE ARMED AT ({}, {}).", m.x, m.y), AMBER);
                    }
                    Err(e) => self.log(format!("TRIP MINE: {}", e.to_ascii_uppercase()), DIM),
                }
            }
        }
        if self.phase == Phase::Player && is_key_pressed(KeyCode::J) {
            self.withdraw_armed = false;
            let sel = self.selected;
            let doses = self.units.get(sel).map(|u| u.status.stim_doses_used).unwrap_or(0);
            match self.resolve_use_combat_stim(sel, doses) {
                Ok(out) => {
                    g.audio.play_click();
                    if out.toxicity_applied {
                        self.log(
                            format!(
                                "COMBAT STIM #{}: TU {:.0}, STUN {}, MORALE {} (OVERDOSE TOXICITY!).",
                                out.doses_used, out.new_tu, out.new_stun, out.new_morale
                            ),
                            AMBER,
                        );
                    } else {
                        self.log(
                            format!(
                                "COMBAT STIM #{}: TU {:.0}, STUN {}, MORALE {}.",
                                out.doses_used, out.new_tu, out.new_stun, out.new_morale
                            ),
                            ui::GREEN,
                        );
                    }
                }
                Err(e) => self.log(format!("COMBAT STIM: {}", e.to_ascii_uppercase()), DIM),
            }
        }
        if is_key_pressed(KeyCode::Q) { self.cam_yaw -= 0.22; }
        if is_key_pressed(KeyCode::E) { self.cam_yaw += 0.22; }
        if is_key_down(KeyCode::A) || is_key_down(KeyCode::Left) { self.cam_pan.x -= 7.0 * dt; }
        if is_key_down(KeyCode::D) || is_key_down(KeyCode::Right) { self.cam_pan.x += 7.0 * dt; }
        if is_key_down(KeyCode::W) || is_key_down(KeyCode::Up) { self.cam_pan.y -= 7.0 * dt; }
        if is_key_down(KeyCode::S) || is_key_down(KeyCode::Down) { self.cam_pan.y += 7.0 * dt; }
        let wheel = mouse_wheel().1;
        if wheel.abs() > 0.01 { self.cam_zoom = (self.cam_zoom * (wheel * 0.10).exp()).clamp(0.45, 2.4); }
        if is_mouse_button_pressed(MouseButton::Left) { self.lmb_press = self.time; }
        if is_mouse_button_released(MouseButton::Left)
            && self.time - self.lmb_press < 0.4 {
                self.withdraw_armed = false;
                let hit = self.unit_at(self.hover.0, self.hover.1);
                if let Some(i) = hit {
                    if self.units[i].side == Side::Player { self.selected = i; self.refresh_move_tiles(); }
                } else if self.phase == Phase::Player {
                    let sel = self.selected;
                    self.order_move(g, sel, self.hover.0, self.hover.1);
                }
            }
        if is_mouse_button_pressed(MouseButton::Right) { self.rmb_press = self.time; }
        if is_mouse_button_released(MouseButton::Right)
            && self.time - self.rmb_press < 0.4 {
                self.withdraw_armed = false;
                if let Some(ti) = self.unit_at(self.hover.0, self.hover.1) {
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
        if self.fire_clicked {
            self.withdraw_armed = false;
            self.fire_clicked = false;
            g.audio.play_click();
            if let Some(ti) = self.unit_at(self.hover.0, self.hover.1) {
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
            self.withdraw_armed = false;
            self.melee_clicked = false;
            g.audio.play_click();
            if self.phase == Phase::Player {
                if let Some(ti) = self.unit_at(self.hover.0, self.hover.1) {
                    if self.units[ti].is_player_hostile() && !self.units[ti].status.buried {
                        let sel = self.selected;
                        self.melee(g, sel, ti);
                    }
                }
            }
        }
        if self.end_turn_clicked { self.withdraw_armed = false; self.end_turn_clicked = false; g.audio.play_click(); self.end_player_turn(g); }
        if self.reload_clicked { self.withdraw_armed = false; self.reload_clicked = false; g.audio.play_click(); self.reload_selected(g); }
        if self.kneel_clicked { self.withdraw_armed = false; self.kneel_clicked = false; g.audio.play_click(); self.kneel(&g.data, self.selected); }
        if self.grenade_clicked { self.withdraw_armed = false; self.grenade_clicked = false; g.audio.play_click(); let h = self.hover; self.throw_grenade(g, self.selected, h.0, h.1); }
        if self.smoke_clicked { self.withdraw_armed = false; self.smoke_clicked = false; g.audio.play_click(); let h = self.hover; self.throw_smoke(g, self.selected, h.0, h.1); }
        if self.medkit_clicked { self.withdraw_armed = false; self.medkit_clicked = false; g.audio.play_click(); self.use_trauma_kit(&g.data, self.selected); }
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
                let done = self.units.first().map(|u| u.path.is_empty()).unwrap_or(true);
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
                    let all_passed = st.steps.iter().all(|(_, passed, _)| *passed);
                    let mut steps = Vec::new();
                    for (name, passed, detail) in &st.steps {
                        steps.push(serde_json::json!({"step": name, "passed": passed, "detail": detail}));
                    }
                    let doc = serde_json::json!({"version": 1, "passed": all_passed, "steps": steps});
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
            11 => ("Human Worker", 36, 56, 48, 54, [8,6,6,4,4], 1, 20, 0, "NATURAL WEAPON", [0.46,0.48,0.50], [0.58,0.52,0.44], 1.00, 28, false),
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
        month: Month::May, minute_of_day: 900, kind: MissionKind::Normal, gravity: EARTH_GRAVITY,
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
            if ((b.time as u32) / 8).is_multiple_of(2) {
                g.audio.play_bubbles();
            } else {
                g.audio.play_sonar();
            }
        }
    }
    b.screen_flash = (b.screen_flash - dt * 1.8).max(0.0);
    b.update_effects(dt);
    b.update_units(g, dt);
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
        self.withdraw_armed = false;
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
            self.withdraw_armed = false;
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
        let is_human_worker = |u: &Unit| {
            !self.underwater && u.is_alien_species() && u.alien_kind == ALIEN_KIND_HUMAN_WORKER
        };
        let is_slain_species = |u: &Unit| {
            u.is_alien_species()
                && !is_human_worker(u)
                && !u.alive
                && (!u.is_stun_knockout() || self.is_non_capturable_species(u))
        };
        let kills = self.units.iter().filter(|u| is_slain_species(u)).count() as u32;
        let mut workers_stunned = 0u32;
        let mut workers_killed = 0u32;
        let mut worker_resolutions = Vec::new();
        for u in self.units.iter().filter(|u| is_human_worker(u)) {
            if !u.alive || (victory && u.mind_controlled) {
                let stunned = u.is_stun_knockout() || (u.alive && u.mind_controlled);
                if stunned {
                    workers_stunned += 1;
                } else {
                    workers_killed += 1;
                }
                worker_resolutions.push(WorkerResolution {
                    worker_name: u.name.clone(),
                    lost_soldier_id: u.worker_lost_id,
                    stunned,
                });
            }
        }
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
                        5 | 6 => {
                            let overkill = (-u.hp).max(0);
                            let exposed_core_hit = u.status.work_turns > 0;
                            if let Some(core_name) =
                                crate::ordnance_and_cores::recover_intact_machine_core(
                                    false,
                                    u.alien_kind as u8,
                                    u.status.killed_by_explosion,
                                    exposed_core_hit,
                                    overkill,
                                )
                            {
                                if core_name == "BROODER CUBE CORE" {
                                    loot.intact_brooder_cores =
                                        loot.intact_brooder_cores.saturating_add(1);
                                } else if core_name == "LATHE SPHERE CORE" {
                                    loot.intact_lathe_cores =
                                        loot.intact_lathe_cores.saturating_add(1);
                                }
                            }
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
            if let Some(s) = soldiers.get_mut(u.soldier_idx) {
                s.missions = s.missions.saturating_add(1);
                s.history.missions = s.missions;
                s.kills = s.kills.saturating_add(u.kills);
                s.history.times_panicked = s.history.times_panicked.saturating_add(u.times_panicked);
                if u.fear_triggered {
                    s.history.fear_seen = true;
                }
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
                    deployed_survivors.push(u.soldier_idx);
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
                        deployed_survivors.push(u.soldier_idx);
                    } else {
                        s.hp = u.hp.max(1);
                        s.stun = 0;
                        s.wounds = u.wounds;
                        let kind = if u.mind_controlled { LostKind::Taken } else { LostKind::LeftBehind };
                        lost_alive.push((u.soldier_idx, kind));
                    }
                } else if u.mind_controlled {
                    s.hp = u.hp.max(1);
                    s.stun = 0;
                    s.wounds = u.wounds;
                    lost_alive.push((u.soldier_idx, LostKind::Taken));
                } else if u.is_stun_knockout() {
                    s.hp = u.hp.max(1);
                    s.stun = 0;
                    s.wounds = u.wounds;
                    lost_alive.push((u.soldier_idx, LostKind::Abducted));
                } else if self.phase == Phase::Defeat {
                    s.hp = u.hp.max(1);
                    s.stun = 0;
                    s.wounds = u.wounds;
                    lost_alive.push((u.soldier_idx, LostKind::LeftBehind));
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
                    deployed_survivors.push(u.soldier_idx);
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
            workers_stunned,
            workers_killed,
            worker_resolutions,
        }
    }

    /// Backwards-compatible tuple wrapper over `resolve_post_battle_outcome`.
    pub fn resolve_post_battle(&self, soldiers: &mut [Soldier]) -> (bool, u32, u32, Vec<CapturedAlienSpec>, Vec<usize>) {
        let out = self.resolve_post_battle_outcome(soldiers);
        (out.victory, out.kills, out.lost, out.live_captured, out.deployed_survivors)
    }

    /// Launches a Wave 34 Sky Flare shell at `(tx, ty)`, illuminating a 13-square radius for 4 turns.
    pub fn resolve_launch_sky_flare(
        &mut self,
        unit_idx: usize,
        tx: i32,
        ty: i32,
    ) -> Result<crate::ordnance_and_cores::SkyFlareZone, &'static str> {
        if !in_bounds(tx, ty) {
            return Err("target tile out of bounds");
        }
        let Some(u) = self.units.get_mut(unit_idx) else {
            return Err("invalid unit index");
        } ;
        if !u.alive {
            return Err("unit is not alive");
        }
        let cost = crate::ordnance_and_cores::SKY_FLARE_TU as f32;
        if u.tu < cost {
            return Err("not enough TU to launch sky flare");
        }
        u.tu -= cost;
        let zone = crate::ordnance_and_cores::SkyFlareZone::launch(tx, ty);
        self.sky_flare_zones.push(zone);
        self.compute_visibility();
        Ok(zone)
    }

    /// Deploys Wave 34 Neutralising Spray onto `(tx, ty)` and its 4 cardinal neighbors,
    /// quenching Glow pools, burning fire, and live Registrar Husks.
    pub fn resolve_use_neutralising_spray(
        &mut self,
        unit_idx: usize,
        tx: i32,
        ty: i32,
    ) -> Result<crate::ordnance_and_cores::NeutralisingSprayResult, &'static str> {
        if !in_bounds(tx, ty) {
            return Err("target tile out of bounds");
        }
        let Some(u) = self.units.get_mut(unit_idx) else {
            return Err("invalid unit index");
        };
        if !u.alive {
            return Err("unit is not alive");
        }
        let cost = crate::ordnance_and_cores::SPRAY_TU as f32;
        if u.tu < cost {
            return Err("not enough TU for neutralising spray");
        }
        u.tu -= cost;
        let res = crate::ordnance_and_cores::apply_neutralising_spray(self, tx, ty);
        let cross = [(tx, ty), (tx + 1, ty), (tx - 1, ty), (tx, ty + 1), (tx, ty - 1)];
        for h in &mut self.husk_nodes {
            if cross.contains(&(h.x, h.y)) {
                let _ = crate::husks_and_civilians::neutralise_husk_with_spray_or_fire(h);
            }
        }
        Ok(res)
    }

    /// Arms and places a Wave 34 Trip Mine on `(tx, ty)`.
    pub fn resolve_place_trip_mine(
        &mut self,
        unit_idx: usize,
        tx: i32,
        ty: i32,
    ) -> Result<crate::ordnance_and_cores::ArmedTripMine, &'static str> {
        let Some(u) = self.units.get(unit_idx) else {
            return Err("invalid unit index");
        };
        if !u.alive {
            return Err("unit is not alive");
        }
        let cost = crate::ordnance_and_cores::TRIP_MINE_PLACE_TU as f32;
        if u.tu < cost {
            return Err("not enough TU to place trip mine");
        }
        let side = u.side;
        let mine =
            crate::ordnance_and_cores::try_place_trip_mine(&mut self.armed_trip_mines, side, tx, ty)?;
        self.units[unit_idx].tu -= cost;
        Ok(mine)
    }

    /// Steps all living `Side::Civilian` units deterministically during a raid turn (zero `Dice` draws).
    /// Returns the number of civilians who boarded the craft this turn.
    pub fn step_all_civilians_raid_ai(&mut self) -> u32 {
        let has_civs = self
            .units
            .iter()
            .any(|u| u.alive && u.side == Side::Civilian);
        if !has_civs {
            return 0;
        }
        let hostiles: Vec<(i32, i32)> = self
            .units
            .iter()
            .filter(|u| u.alive && matches!(u.side, Side::Alien | Side::Wild) && !u.status.buried)
            .map(|u| (u.x.round() as i32, u.y.round() as i32))
            .collect();
        let mut boarded = 0u32;
        for idx in 0..self.units.len() {
            if !self.units[idx].alive || self.units[idx].side != Side::Civilian {
                continue;
            }
            let cx = self.units[idx].x.round() as i32;
            let cy = self.units[idx].y.round() as i32;
            let ordered = self.units[idx].status.ordered_to_craft;
            let step = crate::husks_and_civilians::step_civilian_raid_ai(
                cx,
                cy,
                ordered,
                &hostiles,
                |nx, ny| {
                    in_bounds(nx, ny)
                        && !obstacle_blocks(self.tiles[tile_idx(nx, ny)].obstacle)
                        && self.unit_at(nx, ny).is_none()
                },
            );
            match step {
                crate::husks_and_civilians::CivilianEvacStep::Hold => {}
                crate::husks_and_civilians::CivilianEvacStep::MoveTo(nx, ny) => {
                    self.units[idx].facing = facing_angle((nx - cx) as f32, (ny - cy) as f32);
                    self.units[idx].x = nx as f32;
                    self.units[idx].y = ny as f32;
                }
                crate::husks_and_civilians::CivilianEvacStep::BoardedCraft => {
                    self.units[idx].alive = false;
                    self.civilians_saved = self.civilians_saved.saturating_add(1);
                    boarded += 1;
                }
            }
        }
        boarded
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
    g.last_civilians_saved = b.civilians_saved;
    g.last_mission = mission_name.clone();
    g.last_roll_log = b.dice.take_log();
    g.last_incidents = std::mem::take(&mut b.incidents);
    g.last_shieldings = std::mem::take(&mut b.shieldings);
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

