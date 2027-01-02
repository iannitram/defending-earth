    use super::*;
    #[test]
    pub(super) fn combine_clamps_only_to_0_and_100() {
        assert_eq!(combine_odds(50, 10, 0, 0), 60);
        assert_eq!(combine_odds(50, -10, 0, 0), 40);
        assert_eq!(combine_odds(98, 10, 0, 0), 100);
        assert_eq!(combine_odds(3, -10, 0, 0), 0);
        assert_eq!(combine_odds(100, 0, 0, 0), 100);
        assert_eq!(combine_odds(0, 0, 0, 0), 0);
    }
    #[test]
    pub(super) fn range_and_cover_slots_add_in() {
        assert_eq!(combine_odds(60, 0, -15, -10), 35);
    }
    #[test]
    pub(super) fn range_penalty_each_kind() {
        for (cat, r) in [(Cat::Pistol, 8), (Cat::Rifle, 16), (Cat::Cannon, 14), (Cat::Heavy, 14), (Cat::Launcher, 18)] {
            assert_eq!(comfortable_range(cat), Some(r));
            assert_eq!(range_penalty(cat, 0), 0);
            assert_eq!(range_penalty(cat, r), 0);
            assert_eq!(range_penalty(cat, r + 1), -2);
            assert_eq!(range_penalty(cat, r + 10), -20);
        }
        for cat in [Cat::Grenade, Cat::Melee, Cat::Heal] {
            assert_eq!(comfortable_range(cat), None);
            assert_eq!(range_penalty(cat, 30), 0);
        }
    }
    #[test]
    pub(super) fn cover_adds_up() {
        assert_eq!(cover_penalty(0, 0), 0);
        assert_eq!(cover_penalty(1, 0), -10);
        assert_eq!(cover_penalty(0, 1), -25);
        assert_eq!(cover_penalty(2, 1), -45);
        assert_eq!(combine_odds(60, 0, -4, cover_penalty(2, 1)), 11);
        assert_eq!(combine_odds(40, 0, -10, cover_penalty(0, 2)), 0);
    }
    pub(super) fn open_cell(_x: i32, _y: i32) -> LineCell { LineCell::default() }
    #[test]
    pub(super) fn walk_open_line_is_clear() {
        assert_eq!(walk_line(0, 0, 10, 0, open_cell), LineOfFire::default());
        assert_eq!(walk_line(3, 3, 3, 3, open_cell), LineOfFire::default());
    }
    #[test]
    pub(super) fn walk_counts_cover_and_skips_first_square() {
        let rock = |x: i32, y: i32| if y == 0 && (x == 1 || x == 4) { LineCell { heavy: 1, ..Default::default() } }
            else if y == 0 && x == 6 { LineCell { light: 1, smoke: 3, ..Default::default() } } else { LineCell::default() };
        let r = walk_line(0, 0, 10, 0, rock);
        assert_eq!((r.blocked, r.light, r.heavy), (false, 1, 1)); // rock at x=1 ignored
        // End squares never count.
        let ends = |x: i32, _y: i32| if x == 0 || x == 10 { LineCell { heavy: 1, ..Default::default() } } else { LineCell::default() };
        assert_eq!(walk_line(0, 0, 10, 0, ends), LineOfFire::default());
    }
    #[test]
    pub(super) fn walk_blocks_and_smoke_adds_up() {
        let wall = |x: i32, _y: i32| LineCell { blocks: x == 1, ..Default::default() };
        assert!(walk_line(0, 0, 5, 0, wall).blocked); // first square still blocks
        let smoke = |_x: i32, _y: i32| LineCell { smoke: 6, ..Default::default() };
        assert!(!walk_line(0, 0, 3, 0, smoke).blocked); // 12 < 18
        assert!(walk_line(0, 0, 5, 0, smoke).blocked); // 24 >= 18
    }
    #[test]
    pub(super) fn auto_shows_per_round_odds() {
        assert_eq!(odds_text(42, ShotMode::Auto), "42% x3");
        assert_eq!(odds_text(42, ShotMode::Snap), "42%");
        assert_eq!(odds_text(42, ShotMode::Aimed), "42%");
    }

    // ---- Battle rules slice 1: shooting and damage (owner, 2026-11-13, ninth session) ----

    #[test]
    pub(super) fn walk_reports_cover_in_order() {
        let cell = |x: i32, y: i32| match (x, y) {
            (3, 0) => LineCell { heavy: 1, things: [Some(CoverKind::Rock), None, None], ..Default::default() },
            (5, 0) => LineCell { heavy: 1, light: 1, smoke: 2, things: [None, Some(CoverKind::Friend(7)), Some(CoverKind::Smoke)], ..Default::default() },
            (1, 0) => LineCell { heavy: 1, things: [Some(CoverKind::Block), None, None], ..Default::default() },
            _ => LineCell::default(),
        };
        let r = walk_line(0, 0, 9, 0, cell);
        assert_eq!(r.cover, vec![
            CoverThing { kind: CoverKind::Rock, x: 3, y: 0 },
            CoverThing { kind: CoverKind::Friend(7), x: 5, y: 0 },
            CoverThing { kind: CoverKind::Smoke, x: 5, y: 0 },
        ]); // the block in the first square gives no cover
        assert_eq!((r.light, r.heavy), (1, 2));
    }

    #[test]
    pub(super) fn outcome_split_edges() {
        // percent 40, p0 75, a rock (25) then smoke (10).
        let pts = [25, 10];
        assert_eq!(round_outcome(39, 40, 75, &pts), RoundCause::Hit);
        assert_eq!(round_outcome(40, 40, 75, &pts), RoundCause::Cover(0)); // roll == percent
        assert_eq!(round_outcome(64, 40, 75, &pts), RoundCause::Cover(0));
        assert_eq!(round_outcome(65, 40, 75, &pts), RoundCause::Cover(1));
        assert_eq!(round_outcome(74, 40, 75, &pts), RoundCause::Cover(1)); // roll == p0 - 1
        assert_eq!(round_outcome(75, 40, 75, &pts), RoundCause::Stray); // roll == p0
        assert_eq!(round_outcome(99, 40, 75, &pts), RoundCause::Stray);
        // Cover larger than p0: odds 0, p0 20, two friends (25 each). The first takes all of it.
        assert_eq!(round_outcome(0, 0, 20, &[25, 25]), RoundCause::Cover(0));
        assert_eq!(round_outcome(19, 0, 20, &[25, 25]), RoundCause::Cover(0));
        assert_eq!(round_outcome(20, 0, 20, &[25, 25]), RoundCause::Stray);
        // Cut off at p0 between things: percent 10, p0 40, three rocks: shares 10..35, 35..40, none.
        assert_eq!(round_outcome(34, 10, 40, &[25, 25, 25]), RoundCause::Cover(0));
        assert_eq!(round_outcome(35, 10, 40, &[25, 25, 25]), RoundCause::Cover(1));
        assert_eq!(round_outcome(39, 10, 40, &[25, 25, 25]), RoundCause::Cover(1));
        // No cover: every miss is a stray.
        assert_eq!(round_outcome(59, 60, 60, &[]), RoundCause::Hit);
        assert_eq!(round_outcome(60, 60, 60, &[]), RoundCause::Stray);
        // Odds 100 always hit, odds 0 with no cover always stray.
        assert_eq!(round_outcome(99, 100, 100, &[]), RoundCause::Hit);
        assert_eq!(round_outcome(0, 0, 0, &[]), RoundCause::Stray);
    }

    #[test]
    pub(super) fn stray_walk_stops_at_reach_and_skips_ends() {
        // Straight east from (2,12), aimed through the target at (6,12), pistol reach 8.
        let sq = stray_squares((2, 12), (6.0, 12.0), 8, (6, 12));
        assert_eq!(sq, vec![(3, 12), (4, 12), (5, 12), (7, 12), (8, 12), (9, 12), (10, 12)]);
        assert!(!sq.contains(&(2, 12)) && !sq.contains(&(6, 12)));
        // Every square is within reach (rounded straight-line distance), on a slant too.
        for (aim, reach) in [((9.3, 15.1), 16), ((4.0, 3.0), 8), ((20.0, 20.0), 14)] {
            let sq = stray_squares((5, 5), aim, reach, (99, 99));
            assert!(!sq.is_empty());
            for &(x, y) in &sq {
                assert!(((((x - 5).pow(2) + (y - 5).pow(2)) as f32).sqrt().round() as i32) <= reach);
                assert!(in_bounds(x, y));
            }
        }
        // Clipped at the map edge.
        let sq = stray_squares((2, 12), (0.0, 12.0), 16, (99, 99));
        assert_eq!(sq, vec![(1, 12), (0, 12)]);
        // No direction, no reach: nothing.
        assert!(stray_squares((2, 12), (2.0, 12.0), 16, (99, 99)).is_empty());
        assert!(stray_squares((2, 12), (6.0, 12.0), 0, (99, 99)).is_empty());
    }

    #[test]
    pub(super) fn stray_numbers() {
        assert_eq!(stray_unit_odds(false), 50);
        assert_eq!(stray_unit_odds(true), 25);
        assert_eq!(stray_scenery_odds(1), Some(25));
        assert_eq!(stray_scenery_odds(3), Some(25));
        assert_eq!(stray_scenery_odds(5), Some(10));
        for o in [0, 2, 4, 10, 12, 13] { assert_eq!(stray_scenery_odds(o), None); }
        for o in [1, 2, 3, 4, 5] { assert!(obstacle_shot_breakable(o)); }
        for o in [0, 10, 12, 13] { assert!(!obstacle_shot_breakable(o)); }
        // A near miss lands closer than a bad miss.
        assert!(stray_miss_squares(41, 40, 10.0) < stray_miss_squares(99, 40, 10.0));
        let a = stray_aim((10.0, 10.0), 0, 1.0);
        assert!((a.0 - 11.0).abs() < 1e-4 && (a.1 - 10.0).abs() < 1e-4);
        let a = stray_aim((10.0, 10.0), 90, 2.0);
        assert!((a.0 - 10.0).abs() < 1e-4 && (a.1 - 12.0).abs() < 1e-4);
    }

    #[test]
    pub(super) fn damage_roll_is_50_to_150_percent() {
        let mut d = Dice::from_seed(11);
        let (mut lo, mut hi) = (i32::MAX, i32::MIN);
        for _ in 0..5000 {
            let r = roll_damage(&mut d, "t", "damage", 40);
            lo = lo.min(r); hi = hi.max(r);
        }
        assert_eq!((lo, hi), (20, 60));
        let n = d.log().len();
        roll_damage(&mut d, "t", "damage", 40);
        assert_eq!(d.log().len(), n + 1); // one logged roll
        assert_eq!(roll_damage(&mut d, "t", "damage", 0), 0);
    }

    #[test]
    pub(super) fn friendly_fire_morale_fractions() {
        assert_eq!(death_morale_loss(5, 100), 10);
        assert_eq!(friendly_fire_loss(40, Harm::Unhurt), 10);
        assert_eq!(friendly_fire_loss(40, Harm::Hurt), 20);
        assert_eq!(friendly_fire_loss(40, Harm::Killed), 40);
    }

    // ---- A small battle with no window ----

    pub(super) fn unit(side: Side, x: i32, y: i32, weapon: usize) -> Unit {
        Unit {
            side, orig_side: side, x: x as f32, y: y as f32, facing: 0.0, hp: 1000, max_hp: 1000, tu: 100.0, max_tu: 100.0,
            acc: 60, throwing: 65, reactions: 50, armor: 0, armor_class: 1, armor_cur: [0; 5], morale: 100, bravery_mod: 5,
            psi_strength: 0, psi_skill: 0, stun: 0, weapon, ammo: 30, spare: 0, kneeling: false, alive: true,
            path: Vec::new(), anim_phase: 0.0, muzzle: 0.0, hit_flash: 0.0, death_t: 0.0, name: format!("U{}{}", x, y),
            rank: 0, look: Look::random(&mut Rng::new(1)), alien_kind: 0, grenades: 0, smoke_grenades: 0, medkits: 0,
            has_knife: false, has_scanner: false, wounds: 0, soldier_idx: 0, kills: 0, kills_by_kind: [0; 12], times_panicked: 0, shot_flash: 0.0, moved_this_turn: 0.0, reaction_used: false, mind_controlled: false,
            overwatch: false, status: CreatureStatus::default(),
            unit_fear: None, fears_fire: false, fear_triggered: false, worker_lost_id: None,
            unit_species: crate::refugees::Species::Human, lash_pardon_mask: 0,
            worker_state: crate::signposts::WorkerUnitState::default(),
            unit_strength: None, unit_citations: Vec::new(), healed_allies: Vec::new(),
            ranger_free_ow_used: false, breached_door_this_turn: false,
            breacher_free_shot_used: false, guardian_shot_used: false,
            vis_pos: None, vis_facing: None, vis_reactions: Vec::new(),
        }
    }

    pub(super) fn open_battle(seed: u64, units: Vec<Unit>) -> Battle {
        let tiles = (0..TW * TH).map(|_| Tile { h: 0, kind: 0, obstacle: 0, obstacle_hp: 0, smoke: 0, fire: 0, pool: 0, scorched: false, visible: false, explored: false }).collect();
        let mission = MissionSpec {
            name: "TEST".into(), lat: 0.0, lon: 0.0, underwater: false, raid: false, biome: 0, aliens: vec![], tier: 1,
            site: None, reward: 0, final_mission: false, month: Month::May, minute_of_day: 600,
            kind: MissionKind::Normal, gravity: EARTH_GRAVITY,
        };
        Battle {
            dice: Dice::from_seed(seed), fx: Rng::new(1), tiles, units, selected: 0, mode: ShotMode::Snap, phase: Phase::Player,
            turn: 1, hover: (0, 0), cam_yaw: 0.0, cam_zoom: 1.0, cam_pan: Vec2::ZERO, effects: Vec::new(), log: Vec::new(),
            mission, underwater: false, biome: 0, weather: 0, weather_desc: String::new(), sun_dir: Vec3::Y, sun_col: Color::new(1.0, 1.0, 1.0, 1.0),
            ambient: 0.3, fog_col: Color::new(1.0, 1.0, 1.0, 1.0), time: 0.0, alien_timer: 0.0, alien_step: 0, end_timer: 0.0, shots_fired: 0, hits: 0,
            reaction_shots: 0, pending_reaction: None, lmb_press: 0.0, rmb_press: 0.0, input_armed: false, hud_health: false,
            hud_ammo: false, hud_objective: false, selftest: false, target_alien: None, show_help: false, last_click: 0.0,
            move_tiles: Vec::new(), screen_flash: 0.0, victory_applied: false, end_turn_clicked: false, fire_clicked: false,
            reload_clicked: false, kneel_clicked: false, grenade_clicked: false, smoke_clicked: false, medkit_clicked: false, melee_clicked: false,
            inventory_open: false, inventory_selected_slot: 0, inventory_clicked: false, view_level: 2, psi_open: false,
            psi_target: None, probed_alien: None, lvl_up_clicked: false, lvl_down_clicked: false, psi_clicked: false,
            uw_audio_timer: 0.0, gfx_ready: false, dbg_view: 0, lamp_dark: 0, lamp_bright: 0, active_flash_mask: 0, incidents: Vec::new(),
            withdrawn: false, withdraw_armed: false,
            active_hand_flares: Vec::new(), active_sky_flare_turns: 0,
            glow_pools: Vec::new(), suppress_landing_craft: false,
            mission_goal: crate::signposts::MissionGoal::EliminateAll,
            civilians_saved: 0, scripted_goal_done: false, lunar_turns_at_core: 0,
            bond_table: crate::stories_and_agent::BondTable::default(),
            shieldings: Vec::new(),
            footprints: crate::stories_and_agent::FootprintTracker::default(),
            breached_tiles: Vec::new(), split_vote_armed: false,
            weather_sight_rules_enabled: false,
            sky_flare_zones: Vec::new(),
            armed_trip_mines: Vec::new(),
            husk_nodes: Vec::new(),
        }
    }

    pub(super) fn rifle(data: &GameData) -> usize { data.weapons.iter().position(|w| w.name == "SERVICE RIFLE").unwrap() }

    #[test]
    pub(super) fn friendly_fire_morale_and_no_credit() {
        let data = GameData::load();
        let w = rifle(&data);
        let wd = data.weapons[w].clone();
        // 0 shooter, 1 victim, 2 bystander, 3 an alien so the battle is not over.
        let mk = |data_armour: i32, hp: i32| {
            let mut v = unit(Side::Player, 6, 5, w); v.armor_cur = [data_armour; 5]; v.hp = hp; v.max_hp = hp.max(1);
            open_battle(3, vec![unit(Side::Player, 2, 5, w), v, unit(Side::Player, 2, 9, w), unit(Side::Alien, 20, 5, w)])
        };
        // Armour stops it: 25 percent of the death loss (10) = 2.
        let mut b = mk(9999, 1000);
        let mut ev = Vec::new();
        b.hit_unit(&data, 1, 0, &wd, HitVia::Stray, &mut ev);
        assert!(ev.contains(&ShotEvent::FriendlyMorale { victim: 1, harm: Harm::Unhurt, loss: 2 }));
        assert_eq!((b.units[0].morale, b.units[2].morale), (98, 98));
        assert_eq!(b.units[3].morale, 100);
        assert_eq!(b.incidents.len(), 1);
        assert_eq!((b.incidents[0].kind, b.incidents[0].harm), (IncidentKind::FriendlyFire, Harm::Unhurt));
        // Hurt but alive: 50 percent = 5.
        let mut b = mk(0, 1000);
        let mut ev = Vec::new();
        b.hit_unit(&data, 1, 0, &wd, HitVia::Cover, &mut ev);
        assert!(ev.contains(&ShotEvent::FriendlyMorale { victim: 1, harm: Harm::Hurt, loss: 5 }));
        assert_eq!(b.units[2].morale, 95);
        // Killed: the full death loss, no kill, no killer's morale gain.
        let mut b = mk(0, 1);
        let mut ev = Vec::new();
        b.hit_unit(&data, 1, 0, &wd, HitVia::Stray, &mut ev);
        assert!(!b.units[1].alive);
        assert!(ev.contains(&ShotEvent::Died { unit: 1, killer: Some(0), stunned: false, credited: false }));
        assert_eq!(b.units[0].kills, 0);
        assert_eq!((b.units[0].morale, b.units[2].morale), (90, 90));
        assert_eq!(b.incidents[0].harm, Harm::Killed);
    }

    #[test]
    pub(super) fn stray_kill_gives_full_credit() {
        let data = GameData::load();
        let w = rifle(&data);
        let wd = data.weapons[w].clone();
        let mut a = unit(Side::Alien, 8, 5, w); a.hp = 1; a.max_hp = 1;
        let mut b = open_battle(4, vec![unit(Side::Player, 2, 5, w), a, unit(Side::Alien, 20, 20, w)]);
        let mut ev = Vec::new();
        b.hit_unit(&data, 1, 0, &wd, HitVia::Stray, &mut ev);
        assert!(ev.contains(&ShotEvent::Died { unit: 1, killer: Some(0), stunned: false, credited: true }));
        assert_eq!(b.units[0].kills, 1);
        assert_eq!(b.incidents.len(), 1);
        assert_eq!(b.incidents[0].kind, IncidentKind::StrayKill);
    }

    #[test]
    pub(super) fn shots_follow_the_one_roll_and_the_tracer_line() {
        let data = GameData::load();
        let w = rifle(&data);
        // Shooter (2,12); a friend at (5,12) in the line; a rock at (7,12); the target at (10,12);
        // a bystander alien beyond the target at (13,12).
        let mut friend = unit(Side::Player, 5, 12, w); friend.armor_cur = [9999; 5];
        let mut target = unit(Side::Alien, 10, 12, w); target.armor_cur = [9999; 5];
        let mut beyond = unit(Side::Alien, 13, 12, w); beyond.armor_cur = [9999; 5];
        let mut shooter = unit(Side::Player, 2, 12, w); shooter.acc = 140;
        let mut b = open_battle(77, vec![shooter, friend, target, beyond]);
        let rock = tile_idx(7, 12);
        let (mut hits, mut covers, mut strays) = (0, 0, 0);
        for _ in 0..600 {
            b.tiles[rock].obstacle = 1; b.tiles[rock].obstacle_hp = 1_000_000;
            b.units[0].tu = 100.0; b.units[0].ammo = 30;
            let ev = b.resolve_shot(&data, 0, 2, ShotMode::Snap);
            assert!(matches!(ev[0], ShotEvent::Fired { .. }));
            for e in &ev {
                if let ShotEvent::Round { odds, p0, roll, outcome, end, struck, .. } = *e {
                    assert!(in_bounds(end.0, end.1));
                    assert_ne!(struck, Struck::Unit(0)); // never the shooter
                    if roll < odds {
                        hits += 1;
                        assert_eq!((outcome, struck), (RoundOutcome::Hit, Struck::Unit(2)));
                    } else if roll < p0 {
                        covers += 1;
                        // Friend first (25 points), then the rock (25 points).
                        if roll < odds + 25 { assert_eq!((end, struck), ((5, 12), Struck::Unit(1))); }
                        else { assert_eq!((end, struck), ((7, 12), Struck::Scenery { kind: 1 })); }
                    } else {
                        strays += 1;
                        let RoundOutcome::Stray { aim, reach, .. } = outcome else { panic!("expected a stray") };
                        assert_ne!(struck, Struck::Unit(2)); // a stray never hits its own target
                        assert_eq!(reach, 16);
                        // The picture and the rule are the same line.
                        assert!(stray_squares((2, 12), aim, reach, (10, 12)).contains(&end));
                    }
                }
            }
        }
        assert!(hits > 0 && covers > 0 && strays > 0, "hits {} covers {} strays {}", hits, covers, strays);
        assert!(b.incidents.iter().any(|i| i.kind == IncidentKind::FriendlyFire && i.victim == 1));
    }

    #[test]
    pub(super) fn refusals_spend_nothing() {
        let data = GameData::load();
        let w = rifle(&data);
        let mut b = open_battle(5, vec![unit(Side::Player, 2, 12, w), unit(Side::Alien, 10, 12, w)]);
        b.units[0].tu = 0.0;
        let n = b.dice.log().len();
        assert_eq!(b.resolve_shot(&data, 0, 1, ShotMode::Snap), vec![ShotEvent::Refused { shooter: 0, reason: Refusal::NotEnoughTime }]);
        b.units[0].tu = 100.0; b.units[0].ammo = 0;
        assert_eq!(b.resolve_shot(&data, 0, 1, ShotMode::Snap), vec![ShotEvent::Refused { shooter: 0, reason: Refusal::Empty }]);
        b.units[0].ammo = 5;
        b.tiles[tile_idx(6, 12)].obstacle = 4;
        assert_eq!(b.resolve_shot(&data, 0, 1, ShotMode::Snap), vec![ShotEvent::Refused { shooter: 0, reason: Refusal::NoLineOfFire }]);
        assert_eq!((b.units[0].tu, b.units[0].ammo, b.dice.log().len()), (100.0, 5, n));
    }

    #[test]
    pub(super) fn stray_breaks_a_tree() {
        let data = GameData::load();
        let w = rifle(&data);
        let wd = data.weapons[w].clone();
        let mut b = open_battle(6, vec![unit(Side::Player, 2, 12, w), unit(Side::Alien, 10, 12, w)]);
        let t = tile_idx(4, 12);
        b.tiles[t].obstacle = 2; b.tiles[t].obstacle_hp = 1;
        let mut ev = Vec::new();
        assert_eq!(b.strike_scenery(&data, 0, 4, 12, &wd, &mut ev), Struck::Scenery { kind: 2 });
        assert_eq!(b.tiles[t].obstacle, 0);
        assert!(matches!(ev[0], ShotEvent::SceneryHit { change: ObstacleChange::Destroyed { was: 2 }, .. }));
        // The hull cannot be broken by small arms.
        b.tiles[t].obstacle = 10; b.tiles[t].obstacle_hp = 1;
        let mut ev = Vec::new();
        b.strike_scenery(&data, 0, 4, 12, &wd, &mut ev);
        assert_eq!((b.tiles[t].obstacle, b.tiles[t].obstacle_hp), (10, 1));
    }

    #[test]
    pub(super) fn scale_sheet_matches_tile_and_soldier_height() {
        let raw = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/source_assets/scale/scale_sheet.json"
        ))
        .expect("read scale_sheet.json");
        let v: serde_json::Value = serde_json::from_str(&raw).expect("parse scale_sheet.json");
        let square_m = v["anchor"]["square_m"].as_f64().expect("anchor.square_m") as f32;
        let soldier_h = v["anchor"]["soldier_height_m"].as_f64().expect("anchor.soldier_height_m") as f32;
        assert!((TILE - square_m).abs() < 1e-6, "TILE {TILE} != square_m {square_m}");
        let mut mb = MB::new();
        mb.bx(
            vec3(0.0, SOLDIER_HELMET_CENTER_Y * SOLDIER_SCALE, 0.0),
            vec3(0.40, SOLDIER_HELMET_SIZE_Y, 0.36) * SOLDIER_SCALE,
            0.0,
            Color::new(1.0, 1.0, 1.0, 1.0),
            1.0,
        );
        let top_y = mb.lit.v.iter().map(|vx| vx.position.y).fold(f32::NEG_INFINITY, f32::max);
        assert!((top_y - soldier_h).abs() < 1e-5, "helmet top {top_y} != soldier_height_m {soldier_h}");
    }

    #[test]
    pub(super) fn rule_square_m_keeps_stray_spread_unchanged() {
        assert!((RULE_SQUARE_M - 1.65).abs() < 1e-6);
        assert!((TILE - 2.0).abs() < 1e-6);
        assert!((stray_miss_squares(40, 40, 0.2) - (0.45 / 1.65)).abs() < 1e-6);
        assert!((stray_miss_squares(50, 40, 6.0) - 0.9).abs() < 1e-6);
        assert!((stray_miss_squares(55, 40, 9.0) - 1.4625).abs() < 1e-6);
        assert!((stray_miss_squares(60, 40, 10.0) - (2.8 / 1.65)).abs() < 1e-6);
    }

    // ---- Battle rules slice 2 & 3: 8-dir reachable, facing, symmetric OVERWATCH, pure turn start ----

    #[test]
    pub(super) fn reachable_matches_8_dir_path_to() {
        let data = GameData::load();
        let w = rifle(&data);
        // Place mover at (10, 10), an ally at (12, 10), and an alien at (8, 11).
        let mut b = open_battle(
            21,
            vec![
                unit(Side::Player, 10, 10, w),
                unit(Side::Player, 12, 10, w),
                unit(Side::Alien, 8, 11, w),
            ],
        );
        // Add diagonal-pinching walls, elevation steps (h=1, h=2, impassable h=3), and polar snow (kind=9).
        b.tiles[tile_idx(11, 10)].obstacle = 4;
        b.tiles[tile_idx(10, 11)].obstacle = 4; // pinches (11, 11), (11, 9), and (9, 11) diagonals from (10, 10)
        b.tiles[tile_idx(8, 9)].h = 1;
        b.tiles[tile_idx(8, 8)].h = 2;
        b.tiles[tile_idx(7, 8)].h = 3; // impassable height
        b.tiles[tile_idx(10, 8)].kind = 9; // polar snow (+3 TU)
        b.tiles[tile_idx(13, 12)].obstacle = 1;

        let start = (10, 10);
        // Open diagonal (9, 9) costs 4.0 * 1.5 = 6.0 TU: reachable at 6.0, not at 5.9.
        assert!(b.reachable(start, 6.0).contains(&(9, 9)));
        assert!(!b.reachable(start, 5.9).contains(&(9, 9)));
        // Corner-clipped diagonal (11, 9) (blocked by wall at (11, 10)) is NOT reachable in 6.0 TU.
        assert!(!b.reachable(start, 6.0).contains(&(11, 9)));
        // Pinched diagonal (11, 11) cannot be stepped into directly from (10, 10) in 1 diagonal step.
        assert!(!b.reachable(start, 6.0).contains(&(11, 11)));

        for tu in [6.0f32, 14.0, 26.0, 90.0] {
            let reach = b.reachable(start, tu);
            let set: std::collections::HashSet<(i32, i32)> = reach.iter().copied().collect();
            assert_eq!(set.len(), reach.len(), "reachable returned duplicate squares");
            assert!(!set.contains(&start), "start square itself must not appear in reachable");
            if tu >= 90.0 {
                // Verify `.take(90)` truncation is gone both in `reachable` and `refresh_move_tiles`.
                assert!(reach.len() > 200, "expected >200 squares at 90 TU, got {}", reach.len());
                b.units[0].tu = tu;
                b.selected = 0;
                b.phase = Phase::Player;
                b.refresh_move_tiles();
                assert_eq!(b.move_tiles.len(), reach.len());
            }
            for y in 0..TH {
                for x in 0..TW {
                    let goal = (x, y);
                    let path = b.path_to(start, goal, tu);
                    let in_reach = set.contains(&goal);
                    assert_eq!(
                        in_reach,
                        !path.is_empty(),
                        "reachable vs path_to mismatch at {:?} with tu={}",
                        goal,
                        tu
                    );
                    if !path.is_empty() {
                        assert_eq!(*path.last().unwrap(), goal);
                        let mut total = 0.0;
                        let mut prev = start;
                        for &step in &path {
                            assert!(b.can_step_between(prev, step.0, step.1));
                            total += b.walk_cost(step.0, step.1, prev);
                            prev = step;
                        }
                        assert!(total <= tu + 1e-5, "path cost {} exceeded tu {}", total, tu);
                    }
                }
            }
        }
    }

    #[test]
    pub(super) fn facing_angle_matches_forward_vector_and_armor_arc() {
        // 1. Verify `facing_angle(dx, dy)` and `facing_forward` match 3D `(yaw.sin(), 0, yaw.cos())`
        // across all 8 compass directions.
        for (dx, dy) in [
            (0.0f32, 1.0f32),
            (1.0, 0.0),
            (0.0, -1.0),
            (-1.0, 0.0),
            (1.0, 1.0),
            (1.0, -1.0),
            (-1.0, 1.0),
            (-1.0, -1.0),
        ] {
            let yaw = facing_angle(dx, dy);
            let (fx, fy) = facing_forward(yaw);
            let len = (dx * dx + dy * dy).sqrt();
            assert!((fx - dx / len).abs() < 1e-6 && (fy - dy / len).abs() < 1e-6);
        }
        // Moving East (+x) must be +PI/2 (NOT 0.0 from the old `dy.atan2(dx)` bug).
        assert!((facing_angle(1.0, 0.0) - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert!(facing_angle(0.0, 1.0).abs() < 1e-6);

        // 2. Verify `resolve_move` writes `facing_angle(dx, dy)` and `hit_unit` armour arcs
        // (0 front, 1 left, 2 right, 3 rear) align with `(facing.sin(), facing.cos())`.
        let data = GameData::load();
        let w = rifle(&data);
        let wd = data.weapons[w].clone();

        // Check front, rear, and both side arcs around target at (10, 10) when target faces East (+x).
        let target_facing = facing_angle(1.0, 0.0);
        let cases = [
            ((14, 10), 0usize), // Shooter to the East (in front of East-facing target) -> front (0)
            ((6, 10), 3usize),  // Shooter to the West (behind East-facing target)      -> rear (3)
            ((10, 6), 1usize),  // Shooter to the North (-y)                             -> side (1)
            ((10, 14), 2usize), // Shooter to the South (+y)                             -> side (2)
        ];
        for ((sx, sy), expected_loc) in cases {
            let shooter = unit(Side::Alien, sx, sy, w);
            let mut target = unit(Side::Player, 10, 10, w);
            target.facing = target_facing;
            target.armor_cur = [80, 50, 30, 10, 5];
            let before_armour = target.armor_cur;
            let mut b = open_battle(31, vec![target, shooter]);
            let mut ev = Vec::new();
            b.hit_unit(&data, 0, 1, &wd, HitVia::Aimed, &mut ev);
            let loc = ev.iter().find_map(|e| match *e {
                ShotEvent::UnitHit { location, .. } => Some(location),
                _ => None,
            }).expect("expected UnitHit");
            assert_eq!(loc, expected_loc, "shooter at ({}, {}) hit wrong armour arc", sx, sy);
            assert!(b.units[0].armor_cur[expected_loc] < before_armour[expected_loc]);
        }

        // Also confirm walking East via `resolve_move` faces East so an enemy ahead hits FRONT armour.
        let mover = unit(Side::Player, 5, 10, w);
        let enemy = unit(Side::Alien, 12, 10, w);
        let mut b = open_battle(32, vec![mover, enemy]);
        let mev = b.resolve_move(&data, 0, &[(6, 10), (7, 10)]);
        assert_eq!(mev.len(), 2);
        assert!((b.units[0].facing - facing_angle(1.0, 0.0)).abs() < 1e-6);
        let mut sev = Vec::new();
        b.hit_unit(&data, 0, 1, &wd, HitVia::Aimed, &mut sev);
        assert!(sev.iter().any(|e| matches!(*e, ShotEvent::UnitHit { location: 0, .. })));
    }

    #[test]
    pub(super) fn resolve_move_triggers_only_overwatch_reaction_fire_and_stops_on_kill() {
        let data = GameData::load();
        let w = rifle(&data);

        // 1. Non-overwatch enemies must NEVER reaction-fire or draw from `Dice`.
        let mut mover = unit(Side::Player, 4, 12, w);
        mover.reactions = 10;
        let mut watcher = unit(Side::Alien, 10, 12, w);
        watcher.reactions = 95;
        watcher.overwatch = false;
        let mut b = open_battle(41, vec![mover, watcher]);
        let rolls_before = b.dice.log().len();
        let ev = b.resolve_move(&data, 0, &[(5, 12), (6, 12), (7, 12)]);
        assert_eq!(ev.len(), 3);
        assert!(!ev.iter().any(|e| matches!(e, MoveEvent::ReactionShot { .. })));
        assert_eq!(b.dice.log().len(), rolls_before, "non-overwatch move must draw 0 dice rolls");
        assert_eq!((b.units[0].x, b.units[0].y), (7.0, 12.0));

        // 2. With 3 eligible overwatch reactors (scores 90 > 80 > 70 > mover), even when reactor 1
        // misses (`acc = 1`), reactor 2 still fires (no early-break bug), reactor 1 does not fire
        // twice on the same step (no duplicate-shot bug), and at most 2 reaction shots fire per step.
        let mut mover = unit(Side::Player, 4, 12, w);
        mover.reactions = 10;
        mover.armor_cur = [9999; 5];
        let mut r_low = unit(Side::Alien, 10, 10, w);
        r_low.reactions = 70; r_low.acc = 1; r_low.overwatch = true;
        let mut r_top = unit(Side::Alien, 10, 12, w);
        r_top.reactions = 90; r_top.acc = 1; r_top.overwatch = true;
        let mut r_mid = unit(Side::Alien, 10, 14, w);
        r_mid.reactions = 80; r_mid.acc = 1; r_mid.overwatch = true;
        let mut b = open_battle(42, vec![mover, r_low, r_top, r_mid]);
        let ev = b.resolve_move(&data, 0, &[(5, 12)]);
        let reactors: Vec<usize> = ev.iter().filter_map(|e| match e {
            MoveEvent::ReactionShot { reactor, events, .. } => {
                assert!(events.iter().any(|se| matches!(se, ShotEvent::Fired { mode: ShotMode::Snap, .. })));
                Some(*reactor)
            }
            _ => None,
        }).collect();
        // Unit 2 (reactions 90) fires first, then unit 3 (reactions 80); unit 1 (70) is capped out.
        assert_eq!(reactors, vec![2, 3]);
        assert_eq!(b.reaction_shots, 2);
        assert!(!b.dice.log().is_empty());

        // 3. Killing the mover mid-path stops movement immediately on that square.
        let mut fragile = unit(Side::Player, 4, 12, w);
        fragile.hp = 1;
        fragile.max_hp = 1;
        fragile.reactions = 5;
        let mut sniper = unit(Side::Alien, 9, 12, w);
        sniper.reactions = 95;
        sniper.acc = 200; // guaranteed 100% Snap hit
        sniper.overwatch = true;
        let mut b = open_battle(43, vec![fragile, sniper]);
        let ev = b.resolve_move(&data, 0, &[(5, 12), (6, 12), (7, 12), (8, 12)]);
        assert!(!b.units[0].alive, "mover should have been killed by overwatch sniper");
        assert_eq!((b.units[0].x, b.units[0].y), (5.0, 12.0), "mover must stop on the kill square");
        assert_eq!(ev.last(), Some(&MoveEvent::Stopped { unit: 0, at: (5, 12) }));
        let steps_taken = ev.iter().filter(|e| matches!(e, MoveEvent::Step { .. })).count();
        assert_eq!(steps_taken, 1);

        // 4. Symmetric check: a Player soldier on OVERWATCH shoots a moving Alien too.
        let mut guard = unit(Side::Player, 4, 12, w);
        guard.reactions = 95;
        guard.acc = 200;
        guard.overwatch = true;
        let mut runner = unit(Side::Alien, 9, 12, w);
        runner.hp = 1;
        runner.max_hp = 1;
        runner.reactions = 10;
        let mut b = open_battle(44, vec![guard, runner]);
        let ev = b.resolve_move(&data, 1, &[(8, 12), (7, 12)]);
        assert!(!b.units[1].alive);
        assert_eq!((b.units[1].x, b.units[1].y), (8.0, 12.0));
        assert!(ev.iter().any(|e| matches!(e, MoveEvent::ReactionShot { reactor: 0, mover: 1, .. })));
    }

    #[test]
    pub(super) fn resolve_turn_start_bleed_morale_and_panic_is_window_free() {
        let data = GameData::load();
        let w = rifle(&data);

        // Unit 0: bleeds 2 HP (survives), stands in fire=6, morale 80 -> -8 burn + 15 recovery = 87 (capped <=100, no panic).
        let mut u0 = unit(Side::Player, 5, 5, w);
        u0.hp = 30; u0.max_hp = 40; u0.wounds = 2; u0.morale = 80; u0.tu = 12.0; u0.overwatch = true;
        // Unit 1: morale 95 -> +15 caps at 100 (no panic roll).
        let mut u1 = unit(Side::Player, 8, 5, w);
        u1.morale = 95;
        // Unit 2: fatal bleed (`hp = 2, wounds = 3`) -> dies window-free!
        let mut u2 = unit(Side::Player, 11, 5, w);
        u2.hp = 2; u2.max_hp = 30; u2.wounds = 3; u2.bravery_mod = 5; u2.overwatch = true;
        // Unit 3: Alien on overwatch with 24 TU remaining -> must keep its overwatch & TU during Player turn start!
        let mut alien = unit(Side::Alien, 20, 20, w);
        alien.tu = 24.0; alien.overwatch = true;

        let mut b = open_battle(51, vec![u0, u1, u2, alien]);
        b.tiles[tile_idx(5, 5)].fire = 6;
        let rolls_before = b.dice.log().len();
        let ev = b.resolve_turn_start(Side::Player);

        // Turn advanced, own-side overwatch cleared, opposing alien overwatch & reserved TU untouched.
        assert_eq!(b.turn, 2);
        assert!(!b.units[0].overwatch);
        assert!(b.units[3].overwatch);
        assert_eq!(b.units[3].tu, 24.0);

        // Unit 2 bled out and died; Units 0 and 1 took death morale loss (-10), fire burn (-8 on u0), and +15 recovery.
        assert!(!b.units[2].alive && !b.units[2].overwatch);
        assert!(ev.contains(&TurnEvent::Died { unit: 2 }));
        // u0 HP: 30 - 2 (bleed) - 3 (fire=6 -> burn 3) = 25; morale: 80 - 10 (u2 death) - 8 (fire) + 15 = 77.
        assert_eq!(b.units[0].hp, 25);
        assert_eq!(b.units[0].morale, 77);
        assert!(ev.iter().filter(|e| matches!(e, TurnEvent::FireBurned { unit: 0, .. })).count() == 1);
        // u1 morale: 95 - 10 (u2 death) + 15 = 100 (clamped to 100).
        assert_eq!(b.units[1].morale, 100);
        // Both surviving soldiers have morale >= 50, so zero panic dice were drawn.
        assert_eq!(b.dice.log().len(), rolls_before);

        // Steadying-light check: daytime (`minute_of_day = 600`) -> true; midnight (`0`) alone -> false;
        // midnight inside teammate's flashlight cone -> true.
        assert!(b.unit_in_steadying_light(0));
        b.mission.minute_of_day = 0;
        b.tiles[tile_idx(5, 5)].fire = 0;
        b.units[1].facing = facing_angle(1.0, 0.0); // facing East, away from u0 at (5,5)
        assert!(!b.unit_in_steadying_light(0));
        b.units[1].facing = facing_angle(-1.0, 0.0); // facing West toward u0 at (5,5)
        assert!(b.unit_in_steadying_light(0));

        // Low-morale panic check (`morale < 50` after +15 recovery): start at morale 0 -> recovers to 15
        // (`hold_odds = 30`), guaranteed to trigger `TurnEvent::Panicked` across a handful of turns.
        let mut panicked_any = false;
        for seed in 60..80 {
            let mut shaken = unit(Side::Player, 5, 5, w);
            shaken.morale = 0; // after +15 recovery -> 15 (< 50, hold_odds = 30)
            let foe = unit(Side::Alien, 20, 20, w);
            let mut bp = open_battle(seed, vec![shaken, foe]);
            let tev = bp.resolve_turn_start(Side::Player);
            assert_eq!(bp.dice.log()[0].what, "panic hold");
            assert_eq!(bp.dice.log()[0].odds, Some(30));
            if let Some(TurnEvent::Panicked { unit: 0, kind }) = tev.iter().find(|e| matches!(e, TurnEvent::Panicked { .. })) {
                panicked_any = true;
                assert_eq!(bp.units[0].tu, 0.0);
                assert!(!bp.units[0].overwatch);
                if *kind == PanicKind::Berserk {
                    assert_eq!(bp.units[0].morale, 35); // 15 + 20
                } else {
                    assert_eq!(bp.units[0].morale, 15);
                }
            }
        }
        assert!(panicked_any, "expected panic check to fire when morale < 50");
    }

    #[test]
    pub(super) fn selftest_move_draws_zero_dice_and_preserves_snap_roll_stream() {
        let data = GameData::load();
        let w = rifle(&data);
        let soldier = unit(Side::Player, 5, 12, w);
        let mut alien = unit(Side::Alien, 14, 12, w);
        alien.tu = 0.0;
        alien.overwatch = false;

        let mut b = open_battle(99, vec![soldier.clone(), alien.clone()]);
        let mut b_ref = open_battle(99, vec![Unit { x: 7.0, ..soldier }, alien]);

        let path = b.path_to((5, 12), (7, 12), b.units[0].tu);
        assert_eq!(path, vec![(6, 12), (7, 12)]);
        let mev = b.resolve_move(&data, 0, &path);
        assert_eq!(mev.len(), 2);
        assert!(b.dice.log().is_empty(), "turn-1 self-test move must draw 0 dice rolls");
        assert_eq!((b.units[0].x, b.units[0].y), (7.0, 12.0));

        for _ in 0..4 {
            b.units[0].tu = b.units[0].max_tu;
            b.units[0].ammo = 20;
            b_ref.units[0].tu = b_ref.units[0].max_tu;
            b_ref.units[0].ammo = 20;
            let ev_a = b.resolve_shot(&data, 0, 1, ShotMode::Snap);
            let ev_b = b_ref.resolve_shot(&data, 0, 1, ShotMode::Snap);
            assert_eq!(ev_a, ev_b);
        }
        assert_eq!(b.dice.log().len(), b_ref.dice.log().len());
    }

    #[test]
    pub(super) fn ai_path_toward_approaches_occupied_and_distant_targets() {
        let data = GameData::load();
        let w = rifle(&data);
        // Soldier at (3, 12) (occupied), alien far away at (22, 12) inside an enclosure with a south gap.
        let soldier = unit(Side::Player, 3, 12, w);
        let alien = unit(Side::Alien, 22, 12, w);
        let mut b = open_battle(105, vec![soldier, alien]);
        // Block direct West exit at x=20, y=10..=14 except doorway at (20, 15).
        for y in 10..=14 {
            b.tiles[tile_idx(20, y)].obstacle = 12;
        }
        // `path_to` returns empty because (3, 12) is occupied AND > 24 TU away.
        assert!(b.path_to((22, 12), (3, 12), 24.0).is_empty());
        // `path_toward` routes around the wall via the doorway and returns the prefix affordable in 24 TU.
        let steps = b.path_toward((22, 12), (3, 12), 24.0);
        assert!(!steps.is_empty(), "expected non-empty approach path");
        let mut total = 0.0;
        let mut prev = (22, 12);
        for &st in &steps {
            assert!(b.can_step_between(prev, st.0, st.1));
            total += b.walk_cost(st.0, st.1, prev);
            prev = st;
        }
        assert!(total <= 24.0 + 1e-5);
        // Already adjacent to occupied target: must return empty rather than oscillating sideways.
        assert!(b.path_toward((4, 12), (3, 12), 24.0).is_empty());
    }

    #[test]
    pub(super) fn steadying_light_respects_storm_darkness_and_excludes_mind_controlled_aliens() {
        let data = GameData::load();
        let w = rifle(&data);
        let u0 = unit(Side::Player, 5, 5, w);
        let mut mc_alien = unit(Side::Player, 8, 5, w);
        mc_alien.orig_side = Side::Alien;
        mc_alien.mind_controlled = true;
        mc_alien.facing = facing_angle(-1.0, 0.0); // facing directly toward u0
        let mut b = open_battle(106, vec![u0, mc_alien]);
        b.mission.minute_of_day = 0; // midnight
        // Mind-controlled alien has no Hearth flashlight, so u0 is NOT steadied.
        assert!(!b.unit_in_steadying_light(0));
        assert!(!flashlight_on(&b, 1, 1));
        // Real Hearth soldier facing u0 DOES steady u0.
        b.units[1].orig_side = Side::Player;
        b.units[1].mind_controlled = false;
        assert!(b.unit_in_steadying_light(0));

        // Low-sun heavy rain storm (`weather = 1`, `"RAIN STORM"`) drops scene illumination below
        // the `FLASH_SUN_DEG = -2.0` clear-sky threshold even when the sun is slightly above -2 deg.
        b.units[1].facing = facing_angle(1.0, 0.0); // aim flashlight away from u0
        b.mission.lat = 0.0;
        b.mission.lon = 0.0;
        b.mission.month = Month::Mar;
        b.mission.minute_of_day = 362; // ~6:02am solar, sun just above horizon (~0 deg > -2 deg)
        b.weather = 0;
        b.weather_desc = "CLEAR SKIES".into();
        assert!(b.unit_in_steadying_light(0), "clear dawn above -2 deg should count as light");
        b.weather = 1;
        b.weather_desc = "RAIN STORM".into();
        assert!(!b.unit_in_steadying_light(0), "heavy rain storm at low sun should count as dark");
    }

    // ---- Battle rules slice 4 & 5: Reach, creature natural melee, explosions, throws, ground LOF, stun & mind-control finalize ----

    #[test]
    pub(super) fn resolve_reach_refusals_read_rout_panic_and_take_are_window_free() {
        let data = GameData::load();
        let w = rifle(&data);

        let mut user = unit(Side::Player, 4, 10, w);
        user.psi_strength = 80;
        user.psi_skill = 0;
        user.tu = 60.0;
        let mut foe = unit(Side::Alien, 10, 10, w);
        foe.psi_strength = 30;
        let ally = unit(Side::Player, 5, 10, w);
        let mut b = open_battle(201, vec![user, foe, ally]);
        let fx_before = b.fx.0;

        assert_eq!(
            b.resolve_reach(&data, 0, 1, ReachAction::Read),
            vec![ReachEvent::Refused { user: 0, target: 1, action: ReachAction::Read, reason: ReachRefusal::NoSkill }]
        );
        b.units[0].psi_skill = 60;
        assert_eq!(
            b.resolve_reach(&data, 0, 2, ReachAction::Rout),
            vec![ReachEvent::Refused { user: 0, target: 2, action: ReachAction::Rout, reason: ReachRefusal::InvalidTarget }]
        );
        b.tiles[tile_idx(7, 10)].obstacle = 4;
        assert_eq!(
            b.resolve_reach(&data, 0, 1, ReachAction::Take),
            vec![ReachEvent::Refused { user: 0, target: 1, action: ReachAction::Take, reason: ReachRefusal::NoLineOfSight }]
        );
        b.tiles[tile_idx(7, 10)].obstacle = 0;
        b.units[0].tu = 24.0;
        assert_eq!(
            b.resolve_reach(&data, 0, 1, ReachAction::Rout),
            vec![ReachEvent::Refused { user: 0, target: 1, action: ReachAction::Rout, reason: ReachRefusal::NotEnoughTime }]
        );
        assert_eq!(b.units[0].tu, 24.0);
        assert!(b.dice.log().is_empty(), "refused Reach actions must draw 0 dice");
        assert_eq!(b.fx.0, fx_before);

        b.units[0].tu = 60.0;
        b.units[1].hp = 42;
        b.units[1].max_hp = 52;
        b.units[1].tu = 48.0;
        b.units[1].morale = 85;
        let read_ev = b.resolve_reach(&data, 0, 1, ReachAction::Read);
        assert_eq!(b.units[0].tu, 35.0);
        assert_eq!(b.probed_alien, Some(1));
        assert!(b.dice.log().is_empty());
        assert_eq!(
            read_ev,
            vec![ReachEvent::Read {
                user: 0, target: 1, tu_spent: 25, hp: 42, max_hp: 52, tu: 48, morale: 85, psi_strength: 30, weapon: w,
            }]
        );

        let mut saw_rout_panic = false;
        for seed in 210..240 {
            let mut psi_user = unit(Side::Player, 4, 10, w);
            psi_user.psi_strength = 95;
            psi_user.psi_skill = 80;
            let mut target = unit(Side::Alien, 8, 10, w);
            target.psi_strength = 20;
            target.morale = 55;
            let mut br = open_battle(seed, vec![psi_user, target]);
            let fx0 = br.fx.0;
            let rev = br.resolve_reach(&data, 0, 1, ReachAction::Rout);
            assert_eq!(br.fx.0, fx0);
            assert_eq!(br.units[0].tu, 75.0);
            assert_eq!(br.dice.log()[0].what, "reach attack");
            assert_eq!(br.dice.log()[1].what, "panic hold");
            if let ReachEvent::Rout { succeeded: true, morale_drain, morale_left, panic: Some(pkind), .. } = rev[0] {
                saw_rout_panic = true;
                assert!((40..=75).contains(&morale_drain));
                assert_eq!(br.units[1].tu, 0.0);
                if pkind == PanicKind::Berserk {
                    assert_eq!(morale_left, 20);
                } else {
                    assert_eq!(morale_left, 0);
                }
            }
        }
        assert!(saw_rout_panic, "expected Rout below 50 morale to trigger logged panic");

        let mut controller = unit(Side::Player, 4, 10, w);
        controller.psi_strength = 95;
        controller.psi_skill = 80;
        let mut captive = unit(Side::Alien, 7, 10, w);
        captive.psi_strength = 25;
        captive.overwatch = true;
        let mut bt = open_battle(250, vec![controller, captive]);
        let tev = bt.resolve_reach(&data, 0, 1, ReachAction::Take);
        assert!(matches!(tev[0], ReachEvent::Take { succeeded: true, tu_spent: 25, .. }));
        assert_eq!(bt.dice.log().len(), 1);
        assert_eq!(bt.dice.log()[0].what, "reach attack");
        assert_eq!(bt.units[1].side, Side::Player);
        assert!(bt.units[1].mind_controlled);
        assert!(!bt.units[1].overwatch);

        let turn_ev = bt.resolve_turn_start(Side::Alien);
        assert_eq!(bt.units[1].side, Side::Alien);
        assert!(!bt.units[1].mind_controlled);
        assert!(turn_ev.iter().any(|e| matches!(e, TurnEvent::MindControlEnded { unit: 1, morale_left: 70 })));
    }

    #[test]
    pub(super) fn creature_natural_melee_scales_with_ak_melee_and_skips_tender() {
        let data = GameData::load();
        let w = rifle(&data);

        let soldier = unit(Side::Player, 5, 5, w);
        let mut tender = unit(Side::Alien, 6, 5, data.weapons.iter().position(|wd| wd.name == "ARC STYLUS").unwrap());
        tender.alien_kind = 0;
        let mut b_tender = open_battle(301, vec![soldier.clone(), tender]);
        assert!(b_tender.alien_melee_weapon(&data, 1).is_none());
        assert!(b_tender.alien_melee_weapon(&data, 0).is_none());
        let refused = b_tender.resolve_melee(&data, 1, 0);
        assert!(matches!(refused[0], ShotEvent::Refused { shooter: 1, reason: Refusal::NoMode { .. } }));
        assert!(b_tender.dice.log().is_empty());
        assert_eq!(b_tender.units[1].tu, 100.0);

        let nat_idx = data.weapons.iter().position(|wd| wd.name == "NATURAL WEAPON").unwrap();
        let mut gorger = unit(Side::Alien, 8, 5, nat_idx);
        gorger.alien_kind = 7;
        gorger.acc = 130;
        gorger.tu = 70.0;
        gorger.max_tu = 70.0;
        let mut victim = unit(Side::Player, 5, 5, w);
        victim.armor_class = 1;
        victim.armor_cur = [0; 5];

        let mut b = open_battle(302, vec![victim, gorger]);
        let mw = b.alien_melee_weapon(&data, 1).expect("Gorger must have natural melee weapon");
        assert_eq!(mw.cat, Cat::Melee);
        assert_eq!(mw.name, "NATURAL WEAPON");
        assert_eq!(
            b.resolve_melee(&data, 1, 0),
            vec![ShotEvent::Refused { shooter: 1, reason: Refusal::NoLineOfFire }]
        );
        assert!(b.dice.log().is_empty());
        assert_eq!(b.units[1].tu, 70.0);

        b.units[1].x = 6.0;
        b.units[1].y = 6.0;
        let ev = b.resolve_melee(&data, 1, 0);
        assert_eq!(b.units[1].tu, 55.0);
        assert_eq!(b.dice.log()[0].what, "melee");
        assert_eq!(b.dice.log()[1].what, "damage");
        let (raw_roll, dealt) = ev.iter().find_map(|e| match *e {
            ShotEvent::UnitHit { unit: 0, by: 1, roll, damage, stun: false, .. } => Some((roll, damage)),
            _ => None,
        }).expect("expected melee UnitHit");
        assert!((42..=127).contains(&raw_roll));
        assert_eq!(dealt, (raw_roll * 110) / 100);
        assert!(dealt > 33);
    }

    #[test]
    pub(super) fn resolve_explosion_and_throw_handle_scenery_clouds_damage_and_scatter() {
        let data = GameData::load();
        let w = rifle(&data);

        let thrower = unit(Side::Player, 3, 10, w);
        let mut ally = unit(Side::Player, 10, 11, w);
        ally.hp = 200; ally.max_hp = 200; ally.armor_cur = [10, 10, 10, 10, 10];
        let mut enemy = unit(Side::Alien, 10, 10, w);
        enemy.hp = 200; enemy.max_hp = 200; enemy.armor_cur = [0; 5];
        let mut b = open_battle(401, vec![thrower, ally, enemy]);
        b.tiles[tile_idx(10, 10)].obstacle = 4;
        b.tiles[tile_idx(10, 10)].obstacle_hp = 80;
        b.tiles[tile_idx(11, 10)].obstacle = 2;
        b.tiles[tile_idx(11, 10)].obstacle_hp = 40;
        let fx0 = b.fx.0;

        let ex_ev = b.resolve_explosion(&data, 10, 10, 64, 2, Some(0));
        assert_eq!(b.fx.0, fx0);
        assert_eq!(b.tiles[tile_idx(10, 10)].obstacle, 3);
        assert_eq!(b.tiles[tile_idx(11, 10)].obstacle, 0);
        assert!(b.tiles[tile_idx(10, 10)].scorched);
        assert!(b.tiles[tile_idx(10, 10)].smoke > 0);
        assert!(ex_ev.iter().any(|e| matches!(e, ExplosionEvent::SceneryHit { x: 10, y: 10, change: ObstacleChange::Crumbled, .. })));
        assert!(ex_ev.iter().any(|e| matches!(e, ExplosionEvent::SceneryHit { x: 11, y: 10, change: ObstacleChange::Destroyed { was: 2 }, .. })));
        assert!(b.units[1].hp < 200 && b.units[2].hp < 200);
        assert!(b.incidents.iter().any(|inc| inc.kind == IncidentKind::FriendlyFire && inc.victim == 1));

        let fire_ev = b.resolve_explosion(&data, 15, 15, 90, 1, None);
        assert!(b.tiles[tile_idx(15, 15)].fire > 0);
        assert!(fire_ev.iter().any(|e| matches!(e, ExplosionEvent::TileCloud { fire_added, .. } if *fire_added > 0)));

        let mut grenadier = unit(Side::Player, 5, 10, w);
        grenadier.grenades = 0;
        grenadier.smoke_grenades = 1;
        grenadier.tu = 80.0;
        grenadier.max_tu = 80.0;
        let foe = unit(Side::Alien, 20, 20, w);
        let mut bt = open_battle(402, vec![grenadier, foe]);

        assert_eq!(
            bt.resolve_throw(&data, 0, 9, 10, false),
            vec![ThrowEvent::Refused { thrower: 0, smoke: false, reason: ThrowRefusal::NoGrenades }]
        );
        bt.units[0].grenades = 2;
        assert_eq!(
            bt.resolve_throw(&data, 0, 18, 10, false),
            vec![ThrowEvent::Refused { thrower: 0, smoke: false, reason: ThrowRefusal::OutOfRange }]
        );
        assert!(bt.dice.log().is_empty());

        bt.units[0].throwing = 0;
        let tev = bt.resolve_throw(&data, 0, 10, 10, false);
        assert_eq!(bt.units[0].grenades, 1);
        assert_eq!(bt.units[0].tu, 60.0);
        assert_eq!(bt.dice.log()[0].what, "throw");
        assert_eq!(bt.dice.log()[1].what, "throw scatter angle");
        match &tev[0] {
            ThrowEvent::Thrown { aimed_at, landed_at, hit, scatter_angle, explosion, .. } => {
                assert!(!*hit);
                assert!(scatter_angle.is_some());
                assert_eq!(*aimed_at, (10, 10));
                assert_ne!(*landed_at, (10, 10));
                assert!(in_bounds(landed_at.0, landed_at.1));
                assert!(matches!(explosion.first(), Some(ExplosionEvent::Detonated { at, .. }) if *at == *landed_at));
            }
            other => panic!("expected ThrowEvent::Thrown, got {:?}", other),
        }

        bt.units[0].throwing = 120;
        let sev = bt.resolve_throw(&data, 0, 9, 10, true);
        assert_eq!(bt.units[0].smoke_grenades, 0);
        assert!(bt.tiles[tile_idx(9, 10)].smoke > 0);
        assert!(matches!(sev[0], ThrowEvent::Thrown { smoke: true, landed_at: (9, 10), hit: true, scatter_angle: None, .. }));
    }

    #[test]
    pub(super) fn resolve_ground_shot_enforces_lof_and_stops_scatter_at_walls() {
        let data = GameData::load();
        let launcher = data.weapons.iter().position(|w| w.name == "AT LAUNCHER").unwrap();

        let mut shooter = unit(Side::Player, 3, 12, launcher);
        shooter.ammo = 1;
        shooter.tu = 100.0;
        shooter.max_tu = 100.0;
        let foe = unit(Side::Alien, 22, 22, launcher);
        let mut b = open_battle(501, vec![shooter, foe]);

        for wall_kind in [4u8, 12u8] {
            b.tiles[tile_idx(6, 12)].obstacle = wall_kind;
            b.tiles[tile_idx(6, 12)].obstacle_hp = 400;
            let ev = b.resolve_ground_shot(&data, 0, 10, 12, ShotMode::Snap);
            assert_eq!(ev, vec![GroundShotEvent::Refused { shooter: 0, reason: Refusal::NoLineOfFire }]);
            assert_eq!(b.units[0].tu, 100.0);
            assert_eq!(b.units[0].ammo, 1);
            assert!(b.dice.log().is_empty());
        }
        b.tiles[tile_idx(6, 12)].obstacle = 0;
        assert_eq!(
            b.resolve_ground_shot(&data, 0, 10, 12, ShotMode::Auto),
            vec![GroundShotEvent::Refused { shooter: 0, reason: Refusal::NoMode { weapon: launcher, mode: ShotMode::Auto } }]
        );

        b.units[0].acc = 220;
        let hit_ev = b.resolve_ground_shot(&data, 0, 10, 12, ShotMode::Aimed);
        assert_eq!(b.units[0].ammo, 0);
        assert_eq!(b.units[0].tu, 26.0);
        assert_eq!(b.dice.log()[0].what, "ground shot");
        assert!(matches!(hit_ev[0], GroundShotEvent::Fired { aimed_at: (10, 12), impact: (10, 12), scatter_angle: None, .. }));
        assert!(b.tiles[tile_idx(10, 12)].scorched);

        let mut rookie = unit(Side::Player, 3, 12, launcher);
        rookie.acc = 0;
        rookie.ammo = 1;
        let mut b_wall = open_battle(502, vec![rookie, unit(Side::Alien, 22, 22, launcher)]);
        let mut stopped_by_hull = false;
        for seed in 510..560 {
            b_wall.dice = Dice::from_seed(seed);
            b_wall.units[0].tu = 100.0;
            b_wall.units[0].ammo = 1;
            for t in &mut b_wall.tiles { t.smoke = 0; }
            for y in 9..=15 {
                b_wall.tiles[tile_idx(9, y)].obstacle = 12;
                b_wall.tiles[tile_idx(9, y)].obstacle_hp = 400;
            }
            let gev = b_wall.resolve_ground_shot(&data, 0, 8, 12, ShotMode::Snap);
            let GroundShotEvent::Fired { impact, scatter_angle, .. } = &gev[0] else {
                panic!("expected GroundShotEvent::Fired");
            };
            assert!(scatter_angle.is_some());
            assert!(impact.0 <= 9, "scattered rocket teleported past hull wall to {:?}", impact);
            if impact.0 == 9 {
                stopped_by_hull = true;
            }
        }
        assert!(stopped_by_hull);

        let mut shooter_cov = unit(Side::Player, 3, 12, launcher);
        shooter_cov.acc = 110;
        let mut b_cov = open_battle(570, vec![shooter_cov, unit(Side::Alien, 22, 22, launcher)]);
        let mut hit_cover = false;
        for _ in 0..40 {
            for t in &mut b_cov.tiles { t.smoke = 0; }
            b_cov.tiles[tile_idx(6, 12)].obstacle = 1;
            b_cov.tiles[tile_idx(6, 12)].obstacle_hp = 500;
            b_cov.units[0].tu = 100.0;
            b_cov.units[0].ammo = 1;
            let cev = b_cov.resolve_ground_shot(&data, 0, 10, 12, ShotMode::Snap);
            let GroundShotEvent::Fired { odds, p0, roll, impact, scatter_angle, .. } = &cev[0] else {
                panic!("expected GroundShotEvent::Fired");
            };
            if *roll >= *odds && *roll < *p0 {
                assert_eq!(*impact, (6, 12));
                assert!(scatter_angle.is_none());
                hit_cover = true;
            }
        }
        assert!(hit_cover);
    }

    #[test]
    pub(super) fn unified_stun_knockout_and_mind_controlled_finalize_protect_soldiers_zero() {
        let data = GameData::load();
        let w = rifle(&data);
        let baton = data.weapons.iter().position(|wd| wd.name == "STUN BATON").unwrap();
        let baton_def = data.weapons[baton].clone();
        let rifle_def = data.weapons[w].clone();

        let mut u_partial = unit(Side::Alien, 6, 5, w);
        u_partial.max_hp = 40;
        u_partial.hp = 10;
        u_partial.stun = 15;
        assert!(!u_partial.is_stun_knockout());

        let killer = unit(Side::Player, 5, 5, w);
        let mut b_lethal = open_battle(601, vec![killer, u_partial]);
        let mut sev = Vec::new();
        b_lethal.hit_unit(&data, 1, 0, &rifle_def, HitVia::Aimed, &mut sev);
        assert!(!b_lethal.units[1].alive);
        assert!(b_lethal.units[1].hp <= 0);
        assert!(sev.contains(&ShotEvent::Died { unit: 1, killer: Some(0), stunned: false, credited: true }));
        b_lethal.phase = Phase::Victory;
        let (_, kills, lost, caps, _) = b_lethal.resolve_post_battle(&mut []);
        assert_eq!((kills, lost, caps.len()), (1, 0, 0));

        let mut u_stunned = unit(Side::Alien, 6, 5, w);
        u_stunned.alien_kind = 2;
        u_stunned.name = "Lash".into();
        u_stunned.max_hp = 40;
        u_stunned.hp = 10;
        u_stunned.stun = 15;
        let mut b_stun = open_battle(602, vec![unit(Side::Player, 5, 5, baton), u_stunned]);
        let mut sev = Vec::new();
        b_stun.hit_unit(&data, 1, 0, &baton_def, HitVia::Aimed, &mut sev);
        assert!(!b_stun.units[1].alive);
        assert!(b_stun.units[1].is_stun_knockout());
        assert!(sev.contains(&ShotEvent::Died { unit: 1, killer: Some(0), stunned: true, credited: true }));

        let mut u_smoke_ko = unit(Side::Alien, 10, 10, w);
        u_smoke_ko.alien_kind = 0;
        u_smoke_ko.name = "Tender".into();
        u_smoke_ko.max_hp = 24;
        u_smoke_ko.hp = 24;
        u_smoke_ko.stun = 20;
        b_stun.units.push(u_smoke_ko);
        let ex = b_stun.resolve_explosion(&data, 10, 10, 48, 5, Some(0));
        assert!(!b_stun.units[2].alive);
        assert!(b_stun.units[2].is_stun_knockout());
        assert!(ex.contains(&ExplosionEvent::UnitDied { unit: 2, killer: Some(0), stunned: true, credited: true }));

        let mut rng = Rng::new(77);
        let mk_soldier = |id: usize, name: &str, hp: i32, rng: &mut Rng| Soldier {
            id,
            name: name.into(),
            look: Look::random(rng),
            stats: Stats::recruit(rng),
            rank: 1,
            missions: 2,
            kills: 3,
            history: SoldierHistory::default(),
            weapon: w,
            ammo: 30,
            spare: 2,
            armor: 0,
            hp,
            stun: 0,
            wounds: 0,
            dead: false,
            wounded_days: 0,
            assigned: true,
            grenades: 2,
            smoke_grenades: 1,
            medkits: 1,
            tu: 55,
            has_knife: true,
            unfed_days: 0,
        };
        let mut soldiers = vec![
            mk_soldier(1, "SGT HARPER", 40, &mut rng),
            mk_soldier(2, "CPL CHEN", 38, &mut rng),
        ];

        let mut bu0 = unit(Side::Player, 4, 5, w);
        bu0.soldier_idx = 0; bu0.hp = 32; bu0.max_hp = 40; bu0.ammo = 18; bu0.spare = 1;
        bu0.grenades = 1; bu0.smoke_grenades = 1; bu0.medkits = 1; bu0.kills = 1;

        let mut bu1 = unit(Side::Player, 5, 5, w);
        bu1.soldier_idx = 1; bu1.hp = 15; bu1.max_hp = 38; bu1.stun = 42; bu1.alive = false;
        assert!(bu1.is_stun_knockout());

        let mut mc_dead = unit(Side::Player, 12, 5, w);
        mc_dead.orig_side = Side::Alien;
        mc_dead.mind_controlled = true; mc_dead.soldier_idx = 0; mc_dead.alien_kind = 4; mc_dead.name = "Regent".into();
        mc_dead.hp = -5; mc_dead.max_hp = 48; mc_dead.alive = false; mc_dead.ammo = 99; mc_dead.kills = 9;

        let mut mc_live = unit(Side::Player, 14, 5, w);
        mc_live.orig_side = Side::Alien;
        mc_live.mind_controlled = true; mc_live.soldier_idx = 0; mc_live.alien_kind = 2; mc_live.name = "Lash".into();
        mc_live.hp = 52; mc_live.max_hp = 52; mc_live.alive = true; mc_live.ammo = 99; mc_live.grenades = 0;

        let mut bf = open_battle(603, vec![bu0, bu1, mc_dead, mc_live]);
        bf.phase = Phase::Victory;
        let (victory, kills, lost, live_captured, deployed_survivors) = bf.resolve_post_battle(&mut soldiers);
        assert_eq!(deployed_survivors, vec![0, 1]);
        assert!(victory);
        assert_eq!(kills, 1);
        assert_eq!(lost, 0);
        assert_eq!(live_captured.len(), 1);
        assert_eq!(live_captured[0].kind, 2);
        assert!(!soldiers[0].dead);
        assert_eq!(soldiers[0].hp, 32);
        assert_eq!(soldiers[0].ammo, 18);
        assert_eq!(soldiers[0].grenades, 1);
        assert_eq!(soldiers[0].kills, 4);
        assert!(!soldiers[1].dead);
        assert_eq!(soldiers[1].hp, 15);
        assert_eq!(soldiers[1].stun, 0);
    }

    #[test]
    pub(super) fn carbon_symmetric_reach_take_returns_soldier_to_player_and_preserves_roster() {
        let data = GameData::load();
        let w = rifle(&data);
        let mut soldier = unit(Side::Player, 5, 10, w);
        soldier.soldier_idx = 0;
        soldier.psi_strength = 20;
        let mut regent = unit(Side::Alien, 8, 10, w);
        regent.psi_strength = 95;
        regent.psi_skill = 80;

        let mut b = open_battle(701, vec![soldier, regent]);
        let tev = b.resolve_reach(&data, 1, 0, ReachAction::Take);
        assert!(matches!(tev[0], ReachEvent::Take { succeeded: true, .. }));
        assert_eq!(b.units[0].side, Side::Alien);
        assert_eq!(b.units[0].orig_side, Side::Player);
        assert!(b.units[0].mind_controlled);
        assert!(!b.units[0].is_alien_roster());

        let turn_ev = b.resolve_turn_start(Side::Player);
        assert_eq!(b.units[0].side, Side::Player);
        assert!(!b.units[0].mind_controlled);
        assert!(turn_ev.iter().any(|e| matches!(e, TurnEvent::MindControlEnded { unit: 0, morale_left: 70 })));
    }

    #[test]
    pub(super) fn carbon_explosion_protects_craft_hulls_and_applies_underwater_damage_table() {
        let data = GameData::load();
        let w = rifle(&data);
        let mut b = open_battle(702, vec![unit(Side::Player, 2, 2, w), unit(Side::Alien, 20, 20, w)]);
        b.tiles[tile_idx(10, 10)].obstacle = 10; b.tiles[tile_idx(10, 10)].obstacle_hp = 300;
        b.tiles[tile_idx(11, 10)].obstacle = 12; b.tiles[tile_idx(11, 10)].obstacle_hp = 400;
        b.tiles[tile_idx(10, 11)].obstacle = 13; b.tiles[tile_idx(10, 11)].obstacle_hp = 500;
        let ev = b.resolve_explosion(&data, 10, 10, 120, 2, Some(0));
        assert_eq!((b.tiles[tile_idx(10, 10)].obstacle, b.tiles[tile_idx(10, 10)].obstacle_hp), (10, 300));
        assert_eq!((b.tiles[tile_idx(11, 10)].obstacle, b.tiles[tile_idx(11, 10)].obstacle_hp), (12, 400));
        assert_eq!((b.tiles[tile_idx(10, 11)].obstacle, b.tiles[tile_idx(10, 11)].obstacle_hp), (13, 500));
        assert!(ev.iter().any(|e| matches!(e, ExplosionEvent::SceneryHit { kind: 10, change: ObstacleChange::Unbreakable, .. })));

        // Armour class 3 (`Seal`), `dtype = 2` (`Blast`): surface `80%`, underwater `100%` (or test across classes for a guaranteed table diff).
        let diff_class = (0..14u8).find(|&c| damage_modifier(0, 2, c) != damage_modifier(1, 2, c)).expect("expected surface vs water blast diff");
        let mut target_surf = unit(Side::Alien, 10, 10, w);
        target_surf.armor_class = diff_class; target_surf.armor_cur = [0; 5];
        let target_sea = target_surf.clone();
        let mut b_surf = open_battle(703, vec![target_surf]);
        let mut b_sea = open_battle(703, vec![target_sea]);
        b_sea.underwater = true;
        b_surf.resolve_explosion(&data, 10, 10, 80, 2, None);
        b_sea.resolve_explosion(&data, 10, 10, 80, 2, None);
        assert_ne!(b_surf.units[0].hp, b_sea.units[0].hp, "underwater blast must use sea damage_modifier(1, ..)");
    }

    #[test]
    pub(super) fn carbon_throw_blocks_through_sealed_hulls_while_arcing_over_low_cover() {
        let data = GameData::load();
        let w = rifle(&data);
        let mut grenadier = unit(Side::Player, 4, 12, w);
        grenadier.grenades = 2;
        grenadier.throwing = 120;
        let foe = unit(Side::Alien, 20, 20, w);
        let mut b = open_battle(704, vec![grenadier, foe]);

        b.tiles[tile_idx(6, 12)].obstacle = 10;
        assert_eq!(
            b.resolve_throw(&data, 0, 8, 12, false),
            vec![ThrowEvent::Refused { thrower: 0, smoke: false, reason: ThrowRefusal::Blocked }]
        );
        assert_eq!(b.units[0].grenades, 2);
        assert_eq!(b.units[0].tu, 100.0);
        assert!(b.dice.log().is_empty());

        b.tiles[tile_idx(6, 12)].obstacle = 2;
        let ok = b.resolve_throw(&data, 0, 8, 12, false);
        assert!(matches!(ok[0], ThrowEvent::Thrown { landed_at: (8, 12), hit: true, .. }));
        assert_eq!(b.units[0].grenades, 1);
    }

    #[test]
    pub(super) fn carbon_kia_in_nine_soldier_roster_does_not_bleed_into_standby_ninth_soldier_and_records_history() {
        let data = GameData::load();
        let w = rifle(&data);
        let rifle_def = data.weapons[w].clone();
        let mut dice = Dice::from_seed(909);
        let mut next_id = 1;
        let mut soldiers: Vec<Soldier> = (0..9)
            .map(|_| crate::make_soldier_with_dice(&mut dice, &mut next_id, &data))
            .collect();
        let standby_stats_before = soldiers[8].stats.clone();

        // Deploy indices 0..8 (`soldiers[8]` stays at base on standby).
        let mut units = Vec::new();
        #[allow(clippy::needless_range_loop)]
        for idx in 0..8 {
            let mut u = unit(Side::Player, 3 + idx as i32, 12, w);
            u.soldier_idx = idx;
            u.hp = soldiers[idx].hp;
            u.max_hp = soldiers[idx].stats.health;
            units.push(u);
        }
        // Add a Lash (`alien_kind = 2`, 1 HP) and kill it with Soldier 0; make Soldier 0 panic once; kill Soldier 2 KIA.
        let mut lash = unit(Side::Alien, 14, 12, w);
        lash.alien_kind = 2;
        lash.hp = 1;
        lash.max_hp = 52;
        units.push(lash);

        let mut b = open_battle(910, units);
        let mut sev = Vec::new();
        b.hit_unit(&data, 8, 0, &rifle_def, HitVia::Aimed, &mut sev);
        assert_eq!(b.units[0].kills, 1);
        assert_eq!(b.units[0].kills_by_kind[2], 1);

        // Force Soldier 0 panic roll (`morale = 0` -> `hold_odds = 0`, guaranteed panic)
        b.units[0].morale = 0;
        assert!(b.resolve_unit_panic(0).is_some());
        assert_eq!(b.units[0].times_panicked, 1);

        // Soldier 2 falls KIA (`hp = 0, alive = false`)
        b.units[2].hp = 0;
        b.units[2].alive = false;
        b.phase = Phase::Victory;

        let (victory, kills, lost, _, deployed_survivors) = b.resolve_post_battle(&mut soldiers);
        assert_eq!((victory, kills, lost), (true, 1, 1));
        assert_eq!(deployed_survivors, vec![0, 1, 3, 4, 5, 6, 7]);

        crate::update_specific_survivors_after_battle(&mut soldiers, &deployed_survivors, true, lost, false);

        // Deployed KIA Soldier 2 recorded `missions == 1` and `dead == true`:
        assert!(soldiers[2].dead);
        assert_eq!(soldiers[2].missions, 1);
        assert_eq!(soldiers[2].history.missions, 1);

        // Deployed Survivor Soldier 0 recorded `missions == 1`, `kills_by_kind[2] == 1`, `times_panicked == 1`, `friends_lost == 1`:
        assert_eq!(soldiers[0].missions, 1);
        assert_eq!(soldiers[0].history.kills_by_kind[2], 1);
        assert_eq!(soldiers[0].history.times_panicked, 1);
        assert_eq!(soldiers[0].history.friends_lost, 1);

        // Standby 9th Soldier (`soldiers[8]`) who never deployed MUST stay at 0 missions, 0 friends_lost, and unchanged stats!
        assert_eq!(soldiers[8].missions, 0);
        assert_eq!(soldiers[8].history.missions, 0);
        assert_eq!(soldiers[8].history.friends_lost, 0);
        assert_eq!(soldiers[8].stats.firing, standby_stats_before.firing);
        assert_eq!(soldiers[8].stats.bravery, standby_stats_before.bravery);
    }

    #[test]
    pub(super) fn withdraw_evacuates_craft_bay_and_moves_outside_and_taken_to_lost_soldiers_without_index_shift() {
        let data = GameData::load();
        let w = rifle(&data);
        let mut dice = Dice::from_seed(1101);
        let mut next_id = 1;
        let mut soldiers: Vec<Soldier> = (0..7)
            .map(|_| crate::make_soldier_with_dice(&mut dice, &mut next_id, &data))
            .collect();
        for (i, s) in soldiers.iter_mut().enumerate() {
            s.name = format!("SOLDIER_{}", i);
        }
        let s1_id = soldiers[1].id;
        let s3_id = soldiers[3].id;
        let s5_id = soldiers[5].id;
        let s6_id = soldiers[6].id;
        let s0_id = soldiers[0].id;
        let s2_id = soldiers[2].id;
        let s4_id = soldiers[4].id;

        // Deploy indices 0..6 (`soldiers[6]` stays on standby at base):
        // 0: living outside Heron bay at (10, 12) -> LeftBehind
        // 1: living inside Heron bay at (4, 12), wounded (-9 HP, 1 open wound) -> evacuates & gets sickbay rest 5 days
        // 2: living inside Heron bay at (5, 12) BUT mind_controlled by Regent -> Taken
        // 3: KIA (`hp = 0, alive = false`) at (6, 12) -> stays in `soldiers` as `dead = true`
        // 4: stun-unconscious (`hp = 12, stun = 60, alive = false`) inside (3, 12) -> LeftBehind (unconscious, not carried)
        // 5: living on deployment ramp at (8, 13), unhurt -> evacuates with `wounded_days == 0`
        let mut u0 = unit(Side::Player, 10, 12, w);
        u0.soldier_idx = 0; u0.hp = soldiers[0].stats.health; u0.max_hp = soldiers[0].stats.health; u0.kills = 2;
        u0.kills_by_kind[1] = 2;

        let mut u1 = unit(Side::Player, 4, 12, w);
        u1.soldier_idx = 1; u1.max_hp = soldiers[1].stats.health; u1.hp = (u1.max_hp - 9).max(1); u1.wounds = 1;

        let mut u2 = unit(Side::Alien, 5, 12, w);
        u2.orig_side = Side::Player; u2.mind_controlled = true;
        u2.soldier_idx = 2; u2.hp = soldiers[2].stats.health; u2.max_hp = soldiers[2].stats.health;

        let mut u3 = unit(Side::Player, 6, 12, w);
        u3.soldier_idx = 3; u3.hp = 0; u3.max_hp = soldiers[3].stats.health; u3.alive = false;

        let mut u4 = unit(Side::Player, 3, 12, w);
        u4.soldier_idx = 4; u4.hp = 12; u4.max_hp = soldiers[4].stats.health; u4.stun = u4.max_hp + 10; u4.alive = false;
        assert!(u4.is_stun_knockout());

        let mut u5 = unit(Side::Player, 8, 13, w);
        u5.soldier_idx = 5; u5.hp = soldiers[5].stats.health; u5.max_hp = soldiers[5].stats.health;

        let mut regent = unit(Side::Alien, 20, 12, w);
        regent.alien_kind = 4;

        let mut b = open_battle(1102, vec![u0, u1, u2, u3, u4, u5, regent]);
        // Construct Heron hull walls around (1..=6, 10 & 15) and nose (1, 11..=14) to verify evac zone geometry.
        for x in 1..=6 {
            b.tiles[tile_idx(x, 10)].obstacle = 10;
            b.tiles[tile_idx(x, 15)].obstacle = 10;
        }
        for y in 11..=14 {
            b.tiles[tile_idx(1, y)].obstacle = 10;
        }
        assert!(b.is_in_evac_zone(2, 11));
        assert!(b.is_in_evac_zone(8, 14));
        assert!(!b.is_in_evac_zone(1, 12), "nose hull wall is not playable evac zone");
        assert!(!b.is_in_evac_zone(4, 10), "side hull wall is not playable evac zone");
        assert!(!b.is_in_evac_zone(9, 12), "outside ramp is not evac zone");

        let summary = b.resolve_withdraw();
        assert!(b.withdrawn);
        assert_eq!(b.phase, Phase::Defeat);
        assert_eq!(summary.boarded, vec![1, 5]);
        assert_eq!(summary.taken, vec![2]);
        assert_eq!(summary.left_behind, vec![0, 4]);

        let outcome = b.resolve_post_battle_outcome(&mut soldiers);
        assert!(!outcome.victory);
        assert!(outcome.withdrawn);
        assert_eq!(outcome.kia, 1);
        assert_eq!(outcome.lost, 4, "1 KIA + 3 lost alive must count toward 4 total squad losses");
        assert_eq!(outcome.deployed_survivors, vec![1, 5]);
        assert_eq!(
            outcome.lost_alive,
            vec![(0, LostKind::LeftBehind), (2, LostKind::Taken), (4, LostKind::LeftBehind)]
        );

        let mut lost_soldiers = Vec::new();
        crate::apply_post_battle_outcome_to_roster(&mut soldiers, &mut lost_soldiers, &outcome, "CRASH SITE // BURR");

        // 3 lost-alive soldiers moved to `lost_soldiers` in squad order with +1 mission & battle kills preserved:
        assert_eq!(lost_soldiers.len(), 3);
        assert_eq!((lost_soldiers[0].id, lost_soldiers[0].kind, lost_soldiers[0].missions, lost_soldiers[0].kills), (s0_id, LostKind::LeftBehind, 1, 2));
        assert_eq!(lost_soldiers[0].history.kills_by_kind[1], 2);
        assert_eq!(lost_soldiers[0].mission_name, "CRASH SITE // BURR");
        assert_eq!((lost_soldiers[1].id, lost_soldiers[1].kind, lost_soldiers[1].missions), (s2_id, LostKind::Taken, 1));
        assert_eq!((lost_soldiers[2].id, lost_soldiers[2].kind, lost_soldiers[2].missions), (s4_id, LostKind::LeftBehind, 1));

        // Remaining `soldiers` holds [Soldier 1, Soldier 3 (KIA), Soldier 5, Standby Soldier 6] with ZERO index-shift corruption:
        assert_eq!(soldiers.len(), 4);
        assert_eq!(soldiers[0].id, s1_id);
        assert!(!soldiers[0].dead);
        assert_eq!(soldiers[0].missions, 1);
        assert_eq!(soldiers[0].history.friends_lost, 4);
        assert_eq!(soldiers[0].wounded_days, 5, "ceil(9/5) + 1*3 = 2 + 3 = 5 days sickbay rest");

        assert_eq!(soldiers[1].id, s3_id);
        assert!(soldiers[1].dead);
        assert_eq!(soldiers[1].hp, 0);
        assert_eq!(soldiers[1].missions, 1);

        assert_eq!(soldiers[2].id, s5_id);
        assert!(!soldiers[2].dead);
        assert_eq!(soldiers[2].missions, 1);
        assert_eq!(soldiers[2].history.friends_lost, 4);
        assert_eq!(soldiers[2].wounded_days, 0);

        assert_eq!(soldiers[3].id, s6_id);
        assert!(!soldiers[3].dead);
        assert_eq!(soldiers[3].missions, 0, "standby soldier at base must remain untouched");
        assert_eq!(soldiers[3].history.friends_lost, 0);
    }

    #[test]
    pub(super) fn defeat_moves_stun_knockout_soldiers_to_abducted_instead_of_kia() {
        let data = GameData::load();
        let w = rifle(&data);
        let mut dice = Dice::from_seed(1201);
        let mut next_id = 1;
        let mut soldiers: Vec<Soldier> = (0..3)
            .map(|_| crate::make_soldier_with_dice(&mut dice, &mut next_id, &data))
            .collect();
        let s0_id = soldiers[0].id;
        let s1_id = soldiers[1].id;
        let s2_id = soldiers[2].id;

        // Soldier 0: KIA (`hp = 0, alive = false`)
        let mut u0 = unit(Side::Player, 6, 12, w);
        u0.soldier_idx = 0; u0.hp = 0; u0.max_hp = 40; u0.alive = false;
        // Soldier 1: stun-unconscious (`hp = 16 > 0 && stun >= max_hp`) -> Abducted!
        let mut u1 = unit(Side::Player, 7, 12, w);
        u1.soldier_idx = 1; u1.hp = 16; u1.max_hp = 38; u1.stun = 40; u1.alive = false;
        assert!(u1.is_stun_knockout());
        // Soldier 2: Reach-taken by enemy Regent (`hp = 30 > 0, mind_controlled = true`) -> Taken!
        let mut u2 = unit(Side::Alien, 9, 12, w);
        u2.orig_side = Side::Player; u2.mind_controlled = true;
        u2.soldier_idx = 2; u2.hp = 30; u2.max_hp = 36;

        let foe = unit(Side::Alien, 18, 12, w);
        let mut b = open_battle(1202, vec![u0, u1, u2, foe]);
        b.check_end();
        assert_eq!(b.phase, Phase::Defeat);
        assert!(!b.withdrawn);

        let outcome = b.resolve_post_battle_outcome(&mut soldiers);
        assert!(!outcome.victory);
        assert_eq!(outcome.kia, 1);
        assert_eq!(outcome.lost, 3);
        assert!(outcome.deployed_survivors.is_empty());
        assert_eq!(
            outcome.lost_alive,
            vec![(1, LostKind::Abducted), (2, LostKind::Taken)]
        );

        let mut lost_soldiers = Vec::new();
        crate::apply_post_battle_outcome_to_roster(&mut soldiers, &mut lost_soldiers, &outcome, "LANDED CRAFT // BURR");

        assert_eq!(soldiers.len(), 1, "only KIA soldier stays on main roster for memorial record");
        assert_eq!(soldiers[0].id, s0_id);
        assert!(soldiers[0].dead);
        assert_eq!(soldiers[0].hp, 0);

        assert_eq!(lost_soldiers.len(), 2);
        assert_eq!((lost_soldiers[0].id, lost_soldiers[0].kind, lost_soldiers[0].missions), (s1_id, LostKind::Abducted, 1));
        assert_eq!((lost_soldiers[1].id, lost_soldiers[1].kind, lost_soldiers[1].missions), (s2_id, LostKind::Taken, 1));
    }

    #[test]
    pub(super) fn moon_low_gravity_extends_throw_range_and_slows_debris_while_earth_stays_12() {
        let data = GameData::load();
        let w = rifle(&data);
        let mut thrower = unit(Side::Player, 2, 12, w);
        thrower.grenades = 3;
        thrower.throwing = 90;
        let foe = unit(Side::Alien, 24, 24, w);

        let mut b = open_battle(1301, vec![thrower, foe]);
        assert_eq!(b.mission.kind, MissionKind::Normal);
        assert!((b.mission.gravity - EARTH_GRAVITY).abs() < 1e-6);
        assert!((b.max_throw_range() - 12.0).abs() < 1e-6);

        // On Earth (`gravity = 1.0`), an 18-tile throw `(2, 12) -> (20, 12)` is refused with 0 dice drawn.
        assert_eq!(
            b.resolve_throw(&data, 0, 20, 12, false),
            vec![ThrowEvent::Refused { thrower: 0, smoke: false, reason: ThrowRefusal::OutOfRange }]
        );
        assert_eq!(b.units[0].grenades, 3);
        assert!(b.dice.log().is_empty());

        // Switch to lunar low gravity (`MissionKind::Moon`, `gravity = 0.166`): range extends to `22.0`.
        b.mission.kind = MissionKind::Moon;
        b.mission.gravity = MOON_GRAVITY;
        assert!((b.max_throw_range() - 22.0).abs() < 1e-6);

        let ok = b.resolve_throw(&data, 0, 20, 12, false);
        assert!(matches!(ok[0], ThrowEvent::Thrown { aimed_at: (20, 12), .. }));
        assert_eq!(b.units[0].grenades, 2);

        // Beyond 22.0 tiles (`(2, 12) -> (25, 12)` = 23 tiles) is still refused on the Moon.
        b.units[0].tu = 100.0;
        assert_eq!(
            b.resolve_throw(&data, 0, 25, 12, false),
            vec![ThrowEvent::Refused { thrower: 0, smoke: false, reason: ThrowRefusal::OutOfRange }]
        );

        // Debris downward acceleration scales with `mission.gravity`.
        let mut b_earth = open_battle(1302, Vec::new());
        b_earth.effects.push(Effect::Debris { p: vec3(0.0, 5.0, 0.0), v: vec3(0.0, 0.0, 0.0), color: ui::WHITE, t: 0.0, life: 2.0 });
        let mut b_moon = open_battle(1302, Vec::new());
        b_moon.mission.kind = MissionKind::Moon;
        b_moon.mission.gravity = MOON_GRAVITY;
        b_moon.effects.push(Effect::Debris { p: vec3(0.0, 5.0, 0.0), v: vec3(0.0, 0.0, 0.0), color: ui::WHITE, t: 0.0, life: 2.0 });

        b_earth.update_effects(0.5);
        b_moon.update_effects(0.5);
        let Effect::Debris { v: ve, .. } = b_earth.effects[0] else { panic!("expected debris") };
        let Effect::Debris { v: vm, .. } = b_moon.effects[0] else { panic!("expected debris") };
        assert!((ve.y - (-4.9)).abs() < 1e-4);
        assert!((vm.y - (-9.8 * MOON_GRAVITY * 0.5)).abs() < 1e-4);
        assert!(vm.y > ve.y, "lunar debris must accelerate downward slower than Earth debris");
    }

    #[test]
    pub(super) fn creature_status_maul_spike_dazed_melt_kite_mark_and_zero_dice_hooks() {
        let data = GameData::load();
        let w = rifle(&data);

        // 1. Maul `spike_intact` initializes `true` only for land kind 3 (`Maul`), never sea kind 3 (`Deacon`) or other kinds.
        assert!(initial_creature_status(false, 3).spike_intact);
        assert!(!initial_creature_status(true, 3).spike_intact);
        for k in 0..=10 {
            if k != 3 {
                assert!(!initial_creature_status(false, k).spike_intact, "land kind {} should not start with Maul spike", k);
            }
        }

        // 2. Build a battle with a player soldier (dazed=2, melt=2, marked_by_kite=true) and all land creatures 0..=10.
        let mut p = unit(Side::Player, 4, 12, w);
        p.max_tu = 60.0;
        p.tu = 60.0;
        p.armor_cur = [10, 8, 1, 5, 12];
        p.status.dazed = 2;
        p.status.melt = 2;
        p.status.marked_by_kite = true;

        let mut units = vec![p];
        for k in 0..=10usize {
            let mut a = unit(Side::Alien, 15 + (k as i32 % 8), 10 + (k as i32 / 8), w);
            a.alien_kind = k;
            a.status = initial_creature_status(false, k);
            units.push(a);
        }
        let mut b = open_battle(1401, units);

        // While `dazed > 0`, `can_overwatch` is suppressed.
        assert!(!b.can_overwatch(&data, 0));

        // Player turn 1 start:
        // - `melt = 2` wears 2 points off `armor_cur[0..4]` -> `[8, 6, 0, 3, 12]` (under-armour `12` untouched) and decays to `1`.
        // - `dazed = 2` halves refilled `60.0` TU -> `30.0` and decays to `1`.
        // - `marked_by_kite` remains `true` until the next Alien turn start.
        b.resolve_turn_start(Side::Player);
        assert_eq!(b.units[0].armor_cur, [8, 6, 0, 3, 12]);
        assert_eq!(b.units[0].status.melt, 1);
        assert!((b.units[0].tu - 30.0).abs() < 1e-5);
        assert_eq!(b.units[0].status.dazed, 1);
        assert!(b.units[0].status.marked_by_kite);
        assert!(!b.can_overwatch(&data, 0));

        // Alien turn start: clears `marked_by_kite = false` on player units and runs all species turn hooks with ZERO dice draws!
        let dice_before = b.dice.log().len();
        b.resolve_turn_start(Side::Alien);
        assert!(!b.units[0].status.marked_by_kite, "Side::Alien turn start must clear marked_by_kite");
        assert_eq!(b.dice.log().len(), dice_before, "Package 1c creature turn hooks must draw zero dice");
        // Tender (`alien_kind == 0`) AI hook stays a zero-dice fall-through, and Kite (`1`) marks visible soldier with zero dice.
        assert!(!b.apply_creature_ai_hook(&data, 1));
        assert_eq!(b.dice.log().len(), dice_before, "Tender AI hook must draw zero dice");
        assert!(!b.apply_creature_ai_hook(&data, 2));
        assert!(b.units[0].status.marked_by_kite, "Kite AI hook must mark visible player target");
        assert_eq!(b.dice.log().len(), dice_before, "Kite mark hook must draw zero dice");
        assert!(b.units[1 + 3].status.spike_intact, "Maul spike_intact must persist across turns");

        // Player turn 2 start:
        // - `melt = 1` wears 1 point off `armor_cur[0..4]` -> `[7, 5, 0, 2, 12]` and decays to `0`.
        // - `dazed = 1` halves refilled `60.0` TU -> `30.0`, decays to `0`, and keeps `dazed_turn = true`
        //   so overwatch remains blocked across the second dazed turn.
        b.resolve_turn_start(Side::Player);
        assert_eq!(b.units[0].armor_cur, [7, 5, 0, 2, 12]);
        assert_eq!(b.units[0].status.melt, 0);
        assert!((b.units[0].tu - 30.0).abs() < 1e-5);
        assert_eq!(b.units[0].status.dazed, 0);
        assert!(b.units[0].status.dazed_turn);
        assert!(!b.can_overwatch(&data, 0), "overwatch must stay suppressed during a turn that began dazed");

        // Player turn 3 start: `melt == 0` and `dazed == 0` clear `dazed_turn`, leave armour at `[7, 5, 0, 2, 12]`,
        // restore full `60.0` TU, and re-enable overwatch.
        b.resolve_turn_start(Side::Player);
        assert_eq!(b.units[0].armor_cur, [7, 5, 0, 2, 12]);
        assert!(!b.units[0].status.dazed_turn);
        assert!((b.units[0].tu - 60.0).abs() < 1e-5);
        assert!(b.can_overwatch(&data, 0), "overwatch must re-enable on the clean turn after daze expires");
    }

    #[test]
    pub(super) fn dazed_one_turn_floors_odd_tu_and_suppresses_reaction_fire_through_dazed_turn() {
        let data = GameData::load();
        let w = rifle(&data);

        let mut guard = unit(Side::Player, 5, 12, w);
        guard.max_tu = 55.0;
        guard.tu = 55.0;
        guard.reactions = 99;
        guard.acc = 200;
        guard.overwatch = true;
        guard.status.dazed = 1;

        let mut runner = unit(Side::Alien, 9, 12, w);
        runner.hp = 40;
        runner.max_hp = 40;
        runner.reactions = 5;

        let mut b = open_battle(1409, vec![guard, runner]);
        assert!(!b.can_overwatch(&data, 0));
        assert_eq!(actions::reaction_score(&b.units[0]), 0);

        // Dazed turn start: odd 55.0 TU halves and floors to 27.0, dazed decrements 1 -> 0,
        // and dazed_turn stays true so OVERWATCH and reaction fire remain suppressed through the ensuing alien turn.
        b.resolve_turn_start(Side::Player);
        assert!((b.units[0].tu - 27.0).abs() < 1e-6);
        assert_eq!(b.units[0].status.dazed, 0);
        assert!(b.units[0].status.dazed_turn);
        assert!(!b.units[0].overwatch);
        assert!(!b.can_overwatch(&data, 0));
        b.toggle_overwatch(&data, 0);
        assert!(!b.units[0].overwatch);
        assert_eq!(actions::reaction_score(&b.units[0]), 0);

        // Even if overwatch flag were set, blocks_overwatch() gives 0 reaction_score during the ensuing Alien turn.
        b.units[0].overwatch = true;
        b.resolve_turn_start(Side::Alien);
        let ev_dazed = b.resolve_move(&data, 1, &[(8, 12), (7, 12)]);
        assert!(
            !ev_dazed.iter().any(|e| matches!(e, MoveEvent::ReactionShot { .. })),
            "1-turn dazed soldier must not fire reaction shots during the opponent turn immediately following the dazed turn"
        );

        // Next Player turn start with dazed == 0 clears dazed_turn, restores 55.0 TU, and re-enables overwatch + reaction fire.
        b.resolve_turn_start(Side::Player);
        assert!(!b.units[0].status.dazed_turn);
        assert!((b.units[0].tu - 55.0).abs() < 1e-6);
        assert!(b.can_overwatch(&data, 0));
        b.toggle_overwatch(&data, 0);
        assert!(b.units[0].overwatch);
        assert!(actions::reaction_score(&b.units[0]) > 0);

        b.resolve_turn_start(Side::Alien);
        let ev_clean = b.resolve_move(&data, 1, &[(6, 12)]);
        assert!(
            ev_clean.iter().any(|e| matches!(e, MoveEvent::ReactionShot { reactor: 0, mover: 1, .. })),
            "soldier must fire reaction shots again once the dazed turn has passed"
        );
    }

    #[test]
    pub(super) fn non_withdrawn_defeat_marks_conscious_stranded_soldiers_left_behind() {
        let data = GameData::load();
        let w = rifle(&data);
        let mut dice = Dice::from_seed(7701);
        let mut next_id = 1;
        let mut soldiers: Vec<Soldier> = (0..4)
            .map(|_| crate::make_soldier_with_dice(&mut dice, &mut next_id, &data))
            .collect();
        let ids: Vec<usize> = soldiers.iter().map(|s| s.id).collect();

        // s0: KIA
        let mut u0 = unit(Side::Player, 4, 12, w);
        u0.soldier_idx = 0;
        u0.hp = 0;
        u0.alive = false;

        // s1: Stun-unconscious -> Abducted
        let mut u1 = unit(Side::Player, 5, 12, w);
        u1.soldier_idx = 1;
        u1.hp = 20;
        u1.max_hp = 35;
        u1.stun = 40;
        u1.alive = false;

        // s2: Reach mind-controlled -> Taken
        let mut u2 = unit(Side::Player, 6, 12, w);
        u2.soldier_idx = 2;
        u2.hp = 28;
        u2.side = Side::Alien;
        u2.orig_side = Side::Player;
        u2.mind_controlled = true;

        // s3: Conscious & non-taken on a lost field (non-withdrawn Phase::Defeat) -> LeftBehind
        let mut u3 = unit(Side::Player, 3, 12, w);
        u3.soldier_idx = 3;
        u3.hp = 31;
        u3.alive = true;

        let foe = unit(Side::Alien, 18, 18, w);
        let mut b = open_battle(1410, vec![u0, u1, u2, u3, foe]);
        b.phase = Phase::Defeat;
        b.withdrawn = false;

        let outcome = b.resolve_post_battle_outcome(&mut soldiers);
        assert!(!outcome.victory);
        assert!(!outcome.withdrawn);
        assert_eq!(outcome.kia, 1);
        assert_eq!(outcome.lost, 4);
        assert!(outcome.deployed_survivors.is_empty(), "non-withdrawn defeat must not return stranded soldiers as deployed_survivors");
        assert_eq!(
            outcome.lost_alive,
            vec![
                (1, LostKind::Abducted),
                (2, LostKind::Taken),
                (3, LostKind::LeftBehind),
            ]
        );

        let mut lost_soldiers = Vec::new();
        crate::apply_post_battle_outcome_to_roster(&mut soldiers, &mut lost_soldiers, &outcome, "TERROR SITE // ASH");
        assert_eq!(soldiers.len(), 1);
        assert_eq!(soldiers[0].id, ids[0]);
        assert!(soldiers[0].dead);
        assert_eq!(lost_soldiers.len(), 3);
        assert_eq!((lost_soldiers[0].id, lost_soldiers[0].kind, lost_soldiers[0].missions), (ids[1], LostKind::Abducted, 1));
        assert_eq!((lost_soldiers[1].id, lost_soldiers[1].kind, lost_soldiers[1].missions), (ids[2], LostKind::Taken, 1));
        assert_eq!((lost_soldiers[2].id, lost_soldiers[2].kind, lost_soldiers[2].missions), (ids[3], LostKind::LeftBehind, 1));
    }

    #[test]
    pub(super) fn fixed_order_tables_preserve_all_existing_indices_and_append_shotgun_and_knife() {
        let data = GameData::load();
        assert_eq!(data.item(0, 0).name, "SERVICE PISTOL");
        assert_eq!(data.item(0, 2).name, "SERVICE RIFLE");
        assert_eq!(data.item(0, 4).name, "HEAVY RIFLE");
        assert_eq!(data.item(0, 5).name, ".50 MAGAZINE");
        assert_eq!(data.item(0, 6).name, "SHOTGUN");
        assert_eq!((data.item(0, 6).acc, data.item(0, 6).tu, data.item(0, 6).weight), ([0, 74, 92], [0, 26, 48], 5));
        assert_eq!(data.item(0, 7).name, "SHOTGUN SHELLS");
        assert_eq!((data.item(0, 7).damage, data.item(0, 7).damage_type, data.item(0, 7).clip_size, data.item(0, 7).weight), (18, 0, 8, 1));
        assert_eq!(data.item(0, 8).name, "MACHINE GUN");
        assert_eq!(data.item(0, 9).name, "7.62 BELT");
        assert_eq!(data.item(0, 10).name, "KNIFE");
        assert_eq!((data.item(0, 10).damage, data.item(0, 10).damage_type, data.item(0, 10).acc, data.item(0, 10).tu, data.item(0, 10).weight), (24, 6, [0, 110, 0], [0, 14, 0], 1));
        assert_eq!(data.item(0, 11).name, "RESERVED");
        assert_eq!(data.item(0, 12).name, "AT LAUNCHER");
        assert_eq!(data.item(0, 58).name, "TRESTLE WRECK");
        assert_eq!(data.item(0, 69).name, "DISABLED TRESTLE");
        assert_eq!(data.item(0, 72).name, "SPINE");
        assert_eq!(data.item(0, 73).name, "GLOW");
        assert_eq!(data.item(0, 74).name, "SLAG");
        assert_eq!(data.item(0, 74).weight, 4);

        assert_eq!(data.weapons.len(), 34);
        for (idx, name) in [
            (0, "SERVICE PISTOL"),
            (1, "SERVICE RIFLE"),
            (2, "HEAVY RIFLE"),
            (13, "STUN BATON"),
            (14, "DIVE PISTOL"),
            (21, "DIVE KNIFE"),
            (29, "IMPLOSION POD"),
            (30, "NATURAL WEAPON"),
            (31, "NATURAL WEAPON (DEEP)"),
            (32, "SHOTGUN"),
            (33, "KNIFE"),
        ] {
            assert_eq!(data.weapons[idx].name, name, "weapon index {} drifted", idx);
        }
        for (idx, wd) in data.weapons.iter().enumerate() {
            assert_eq!(is_shotgun(wd), idx == 32);
        }
    }

    #[test]
    pub(super) fn shotgun_close_quarters_range_dropoff_stray_cap_and_five_pellet_single_shell_resolution() {
        let data = GameData::load();
        let shg_idx = data.weapons.iter().position(|w| w.name == "SHOTGUN").expect("SHOTGUN");
        let shg_def = &data.weapons[shg_idx];
        let rif_idx = rifle(&data);
        let rif_def = &data.weapons[rif_idx];

        assert_eq!(comfortable_range_for_weapon(shg_def), Some(RANGE_SHOTGUN));
        assert_eq!(comfortable_range_for_weapon(rif_def), Some(RANGE_RIFLE));
        for d in 0..=5 {
            assert_eq!(range_penalty_for_weapon(shg_def, d), 0);
        }
        assert_eq!(range_penalty_for_weapon(shg_def, 6), -6);
        assert_eq!(range_penalty_for_weapon(shg_def, 10), -30);
        assert_eq!(range_penalty_for_weapon(shg_def, 15), -60);
        assert_eq!(range_penalty_for_weapon(rif_def, 15), 0);
        assert_eq!(odds_text_for_weapon(74, ShotMode::Snap, shg_def), "74% x5");
        assert_eq!(odds_text_for_weapon(92, ShotMode::Aimed, shg_def), "92% x5");

        let mut shooter = unit(Side::Player, 5, 10, shg_idx);
        shooter.ammo = 8;
        shooter.max_tu = 100.0;
        shooter.tu = 100.0;
        shooter.acc = 80;
        let close_target = unit(Side::Alien, 8, 10, rif_idx);
        let far_target = unit(Side::Alien, 17, 10, rif_idx);
        let mut b = open_battle(2026_1218, vec![shooter, close_target, far_target]);

        let close_odds = b.shot_odds(&data, 0, 1, ShotMode::Snap);
        let far_odds = b.shot_odds(&data, 0, 2, ShotMode::Snap);
        assert_eq!(close_odds.range, 0);
        assert_eq!(far_odds.range, -42);
        assert!(close_odds.percent > far_odds.percent + 30);

        let auto_ev = b.resolve_shot(&data, 0, 1, ShotMode::Auto);
        assert_eq!(auto_ev, vec![ShotEvent::Refused { shooter: 0, reason: Refusal::NoMode { weapon: shg_idx, mode: ShotMode::Auto } }]);
        assert_eq!(b.units[0].ammo, 8);
        assert_eq!(b.dice.log().len(), 0);

        let snap_ev = b.resolve_shot(&data, 0, 1, ShotMode::Snap);
        assert_eq!(b.units[0].ammo, 7, "5-pellet blast must spend 1 shell, not 5");
        assert!((b.units[0].tu - 74.0).abs() < 1e-5);
        assert_eq!(b.shots_fired, 1);
        assert!(b.hits <= b.shots_fired);
        assert!(snap_ev.iter().any(|e| matches!(e, ShotEvent::Fired { rounds: 5, tu_spent: 26, .. })));
        assert_eq!(snap_ev.iter().filter(|e| matches!(e, ShotEvent::Round { .. })).count(), SHOTGUN_PELLETS as usize);

        // Carbon regression: frail 1 HP target killed on pellet 0 still resolves all 5 simultaneously-fired pellets downrange.
        let mut frail = unit(Side::Alien, 7, 10, rif_idx);
        frail.hp = 1;
        frail.max_hp = 1;
        frail.armor_cur = [0; 5];
        let mut b_frail = open_battle(77, vec![b.units[0].clone(), frail]);
        b_frail.units[0].tu = 100.0;
        b_frail.units[0].acc = 120;
        b_frail.tiles[tile_idx(9, 10)].obstacle = 4;
        b_frail.tiles[tile_idx(9, 10)].obstacle_hp = 80;
        let frail_ev = b_frail.resolve_shot(&data, 0, 1, ShotMode::Aimed);
        assert!(!b_frail.units[1].alive);
        assert_eq!(frail_ev.iter().filter(|e| matches!(e, ShotEvent::Round { .. })).count(), SHOTGUN_PELLETS as usize);
        assert_eq!(frail_ev.iter().filter(|e| matches!(e, ShotEvent::UnitHit { unit: 1, .. })).count(), 1);
        assert_eq!(b_frail.shots_fired, 1);
        assert_eq!(b_frail.hits, 1);

        let aimed_far_ev = b.resolve_shot(&data, 0, 2, ShotMode::Aimed);
        assert_eq!(b.units[0].ammo, 6);
        assert_eq!(b.shots_fired, 2);
        for e in &aimed_far_ev {
            if let ShotEvent::Round { outcome: RoundOutcome::Stray { reach, .. }, end, .. } = *e {
                assert_eq!(reach, RANGE_SHOTGUN);
                let dist = (((end.0 - 5).pow(2) + (end.1 - 10).pow(2)) as f32).sqrt().round() as i32;
                assert!(dist <= RANGE_SHOTGUN);
            }
        }
    }

    #[test]
    pub(super) fn knife_sidearm_strikes_adjacent_hostile_for_14pct_tu_zero_ammo_and_refuses_distant_or_unarmed() {
        let data = GameData::load();
        let rif_idx = rifle(&data);
        let knf_idx = data.weapons.iter().position(|w| w.name == "KNIFE").expect("KNIFE");
        let dive_knf_idx = data.weapons.iter().position(|w| w.name == "DIVE KNIFE").expect("DIVE KNIFE");

        let mut s = unit(Side::Player, 10, 10, rif_idx);
        s.has_knife = true;
        s.ammo = 17;
        s.max_tu = 60.0;
        s.tu = 60.0;
        s.acc = 100;

        let mut adj_foe = unit(Side::Alien, 11, 11, rif_idx);
        adj_foe.hp = 120;
        adj_foe.max_hp = 120;
        let dist_foe = unit(Side::Alien, 12, 10, rif_idx);
        let mut b = open_battle(9911, vec![s, adj_foe, dist_foe]);

        assert!(b.can_melee_sidearm(&data, 0));
        assert_eq!(b.melee_tu_cost(&data, 0), Some(tu_cost(60, 14)));

        let far_ev = b.resolve_melee(&data, 0, 2);
        assert_eq!(far_ev, vec![ShotEvent::Refused { shooter: 0, reason: Refusal::NoLineOfFire }]);
        assert_eq!(b.units[0].ammo, 17);
        assert_eq!(b.dice.log().len(), 0);

        let adj_ev = b.resolve_melee(&data, 0, 1);
        assert!(adj_ev.iter().any(|e| matches!(e, ShotEvent::Fired { weapon, tu_spent: 8, rounds: 1, .. } if *weapon == knf_idx)));
        assert_eq!(b.units[0].ammo, 17);
        assert!((b.units[0].tu - 52.0).abs() < 1e-5);
        assert!(b.units[1].hp < 120);
        assert_eq!(b.units[1].stun, 0);

        // Unarmed without sidearm knife -> Refusal::NoMode
        b.units[0].has_knife = false;
        assert!(!b.can_melee_sidearm(&data, 0));
        let no_knf_ev = b.resolve_melee(&data, 0, 1);
        assert_eq!(no_knf_ev, vec![ShotEvent::Refused { shooter: 0, reason: Refusal::NoMode { weapon: rif_idx, mode: ShotMode::Snap } }]);

        // Underwater sidearm uses DIVE KNIFE
        b.underwater = true;
        b.units[0].has_knife = true;
        let sea_ev = b.resolve_melee(&data, 0, 1);
        assert!(sea_ev.iter().any(|e| matches!(e, ShotEvent::Fired { weapon, .. } if *weapon == dive_knf_idx)));
    }

    #[test]
    pub(super) fn battlefield_loot_counts_glow_pools_corpses_wrecks_maul_cinder_slag_and_gorger_meat() {
        let data = GameData::load();
        let rif_idx = rifle(&data);

        let mut p = unit(Side::Player, 4, 12, rif_idx);
        p.has_knife = true;

        let mk_dead_alien = |kind: usize, fullness: u8| {
            let mut a = unit(Side::Alien, 18, 12, rif_idx);
            a.alien_kind = kind;
            a.alive = false;
            a.hp = 0;
            a.status.fullness = fullness;
            a
        };

        // Slain: Maul fullness=0 (1 Slag), Maul fullness=2 (3 Slag), Maul fullness=9 (capped 4 Slag),
        // Cinder fullness=2 (2 Slag), Lathe machine wreck (3 Spine), Gorger (1 Spine + 4 meat),
        // plus 1 stun-captured Tender (excluded from dead corpse/Slag/Spine loot).
        let mut stunned_tender = unit(Side::Alien, 19, 13, rif_idx);
        stunned_tender.alien_kind = 0;
        stunned_tender.alive = false;
        stunned_tender.hp = 20;
        stunned_tender.max_hp = 20;
        stunned_tender.stun = 25;

        let mut b = open_battle(
            4242,
            vec![
                p,
                mk_dead_alien(3, 0),
                mk_dead_alien(3, 2),
                mk_dead_alien(3, 9),
                mk_dead_alien(10, 2),
                mk_dead_alien(6, 0),
                mk_dead_alien(7, 0),
                stunned_tender,
            ],
        );
        b.phase = Phase::Victory;
        b.tiles[tile_idx(12, 12)].pool = 1;
        b.tiles[tile_idx(13, 12)].pool = 2;
        b.tiles[tile_idx(14, 12)].pool = 1;

        let mut rng = Rng::new(55);
        let mut soldiers = vec![Soldier {
            id: 1,
            name: "Operative".into(),
            look: Look::random(&mut rng),
            stats: Stats::recruit(&mut rng),
            rank: 0,
            missions: 0,
            kills: 0,
            history: SoldierHistory::default(),
            weapon: rif_idx,
            ammo: 30,
            spare: 2,
            armor: 0,
            hp: 40,
            stun: 0,
            wounds: 0,
            dead: false,
            wounded_days: 0,
            assigned: true,
            grenades: 2,
            smoke_grenades: 1,
            medkits: 1,
            tu: 60,
            has_knife: false,
            unfed_days: 0,
        }];

        let out = b.resolve_post_battle_outcome(&mut soldiers);
        assert!(out.victory);
        assert!(soldiers[0].has_knife, "returning survivor persists has_knife");
        assert_eq!(out.live_captured.len(), 1);
        assert_eq!(out.loot.pool_tiles_collected, 3);
        assert_eq!(out.loot.glow_or_brine, BASE_CORE_GLOW + 3 * GLOW_PER_POOL_TILE); // 3 + 6 = 9
        // Spine: 4 base wreck + 5 organic corpses (3 Mauls + 1 Cinder + 1 Gorger) * 1 + 1 Lathe wreck * 3 = 12
        assert_eq!(out.loot.spine_or_nacre, 12);
        // Slag: Maul(1 + 3 + 4) + Cinder(2) = 10
        assert_eq!(out.loot.slag, 10);
        assert_eq!(out.loot.gorger_meat, GORGER_MEAT_PER_CORPSE);
        assert_eq!(out.loot.corpses_by_kind[0], 0, "stunned captive must not double-count as dead corpse");
        assert_eq!(out.loot.corpses_by_kind[3], 3);
        assert_eq!(out.loot.corpses_by_kind[6], 1);
        assert_eq!(out.loot.corpses_by_kind[7], 1);
        assert_eq!(out.loot.corpses_by_kind[10], 1);

        // Defeat or WITHDRAW yields zero battlefield loot.
        b.withdrawn = true;
        let withdrawn_out = b.resolve_post_battle_outcome(&mut soldiers);
        assert_eq!(withdrawn_out.loot, BattleLoot::default());
    }

    #[test]
    pub(super) fn non_shotgun_combat_and_bench_preserve_exact_zero_dice_drift() {
        let cfg = crate::bench::BenchConfig {
            battles: 6,
            seed: 2027,
            tier: None,
            underwater: false,
            max_turns: 40,
            out_path: None,
        };
        let rep = crate::bench::run_bench(&cfg);
        assert_eq!((rep.hearth_wins, rep.hearth_losses, rep.timeouts), (6, 0, 0));
        assert_eq!(rep.total_turns, 27);
        assert_eq!(rep.shots_fired, 274);
        assert_eq!(rep.aimed_hits, 59);
        assert_eq!(rep.stray_rounds, 160);
        assert_eq!(rep.overwatch_reaction_shots, 23);
        assert_eq!(rep.cinders_spawned, 4);
        assert_eq!(rep.wild_remaining, 4);
        assert_eq!(rep.maul_spikes_broken, 5);
        assert_eq!(rep.corpses_eaten, 9);
        assert_eq!(rep.radar_reveals, 3);
        assert_eq!(rep.total_logged_rolls, 887);
        assert!(rep.spine_or_nacre_recovered > 0);
        assert!(rep.glow_or_brine_recovered > 0);

        let sea_cfg = crate::bench::BenchConfig { underwater: true, ..cfg };
        let sea_rep = crate::bench::run_bench(&sea_cfg);
        assert_eq!(sea_rep.hearth_wins, 6);
        assert_eq!(sea_rep.total_turns, 39);
        assert_eq!(sea_rep.shots_fired, 499);
        assert_eq!(sea_rep.aimed_hits, 120);
        assert_eq!(sea_rep.stray_rounds, 357);
        assert_eq!(sea_rep.overwatch_reaction_shots, 83);
        assert_eq!(sea_rep.total_logged_rolls, 1678);
    }

    #[test]
    pub(super) fn package_4a_wild_and_civilian_roster_safety_victory_overwatch_and_reach_expiry() {
        let data = GameData::load();
        let w = rifle(&data);

        // Build a 1-soldier Hearth squad (`soldiers[0]`) plus:
        // - unit 1: dead `Side::Wild` Cinder with `soldier_idx = 0`
        // - unit 2: dead `Side::Civilian` bystander with `soldier_idx = 0`
        // - unit 3: living `Side::Civilian` bystander with `soldier_idx = 0`
        // - unit 4: living `Side::Wild` Cinder (temporarily Reach-taken onto `Side::Player`, `orig_side = Side::Wild`)
        // - unit 5: living `Side::Alien` Tender (`orig_side = Side::Alien`)
        let mut setup_dice = Dice::from_seed(7001);
        let mut next_id = 1usize;
        let mut s0 = crate::make_soldier_with_dice(&mut setup_dice, &mut next_id, &data);
        s0.hp = 40;
        s0.stats.health = 40;
        let mut soldiers = vec![s0];

        let mut p0 = unit(Side::Player, 4, 12, w);
        p0.soldier_idx = 0;
        p0.hp = 37;
        p0.max_hp = 40;
        p0.psi_skill = 60;
        p0.psi_strength = 80;

        let mut wild_dead = unit(Side::Wild, 8, 12, 30);
        wild_dead.alien_kind = 10;
        wild_dead.soldier_idx = 0;
        wild_dead.hp = 0;
        wild_dead.alive = false;

        let mut civ_dead = unit(Side::Civilian, 9, 12, w);
        civ_dead.soldier_idx = 0;
        civ_dead.hp = 0;
        civ_dead.alive = false;

        let mut civ_live = unit(Side::Civilian, 10, 12, w);
        civ_live.soldier_idx = 0;
        civ_live.hp = 25;

        let mut wild_taken = unit(Side::Wild, 12, 12, 30);
        wild_taken.alien_kind = 10;
        wild_taken.side = Side::Player;
        wild_taken.orig_side = Side::Wild;
        wild_taken.mind_controlled = true;
        wild_taken.soldier_idx = 0;

        let mut alien = unit(Side::Alien, 16, 12, w);
        alien.alien_kind = 0;
        alien.hp = 1;

        let mut b = open_battle(7002, vec![p0, wild_dead, civ_dead, civ_live, wild_taken, alien]);
        assert!(b.units[0].is_hearth_soldier());
        assert!(!b.units[1].is_hearth_soldier() && b.units[1].is_alien_species());
        assert!(!b.units[2].is_hearth_soldier() && b.units[2].is_civilian() && !b.units[2].is_alien_species());
        assert!(!b.units[4].is_hearth_soldier() && b.units[4].is_alien_species());

        // Reach targeting refuses Side::Civilian (`InvalidTarget`) while allowing Side::Wild once back on Wild side.
        let civ_reach = b.resolve_reach(&data, 0, 3, ReachAction::Read);
        assert!(matches!(civ_reach.as_slice(), [ReachEvent::Refused { reason: ReachRefusal::InvalidTarget, .. }]));

        // Reach mind_controlled expiry in `resolve_turn_start(Side::Wild)` restores `Wild -> Wild`.
        let wev = b.resolve_turn_start(Side::Wild);
        assert!(wev.iter().any(|e| matches!(e, TurnEvent::MindControlEnded { unit: 4, .. })));
        assert_eq!(b.units[4].side, Side::Wild);
        assert!(!b.units[4].mind_controlled);

        // Overwatch matrix: Player & Alien react to Wild, neither reacts to Civilian, and Wild/Civilian cannot overwatch.
        assert!(opposes_for_overwatch(Side::Player, Side::Alien));
        assert!(opposes_for_overwatch(Side::Player, Side::Wild));
        assert!(!opposes_for_overwatch(Side::Player, Side::Civilian));
        assert!(opposes_for_overwatch(Side::Alien, Side::Player));
        assert!(opposes_for_overwatch(Side::Alien, Side::Wild));
        assert!(!opposes_for_overwatch(Side::Alien, Side::Civilian));
        assert!(!b.can_overwatch(&data, 3));
        assert!(!b.can_overwatch(&data, 4));

        // Wild AI hunts the nearest living non-Wild unit (unit 3 Civilian is 2 tiles away at (10,12)).
        b.units[4].tu = 76.0;
        let wout = b.resolve_wild_unit_step(&data, 4);
        assert!(wout.handled);
        assert!(!wout.moves.is_empty() || !wout.shots.is_empty());
        assert!(b.units[4].x < 12.0, "Wild Cinder must stalk toward nearest non-Wild unit at (10,12)");

        // Killing the last `Side::Alien` unit triggers `Phase::Victory` even while `Side::Wild` and `Side::Civilian` live.
        let mut kev = Vec::new();
        b.units[5].hp = 0;
        b.kill_unit(5, Some(0), &mut kev);
        b.check_end();
        assert_eq!(b.phase, Phase::Victory);
        assert!(b.units[4].alive && b.units[4].side == Side::Wild);

        // Post-battle resolution touches ONLY `soldiers[0]` for unit 0 (never corrupting `soldiers[0]` from dead civ/wild).
        let post = b.resolve_post_battle_outcome(&mut soldiers);
        assert!(post.victory);
        assert_eq!(post.kia, 0);
        assert_eq!(post.lost, 0);
        assert_eq!(post.deployed_survivors, vec![0]);
        assert!(!soldiers[0].dead);
        assert_eq!(soldiers[0].hp, 37);
        assert_eq!(soldiers[0].missions, 1);

        // Withdraw also ignores non-Hearth civilians and wild units.
        b.phase = Phase::Player;
        b.withdrawn = false;
        let wsum = b.resolve_withdraw();
        assert_eq!(wsum.boarded, vec![0]);
        assert!(wsum.left_behind.is_empty());
        assert!(wsum.taken.is_empty());
    }

    #[test]
    pub(super) fn package_4b1_bloat_death_and_ai_burst_choking_cloud_sight_stun_knockout_and_no_reburst() {
        let data = GameData::load();
        let w = rifle(&data);

        // 1. Stun-KO on a Bloat does NOT burst; lethal death bursts ONCE with smoke + choke (`10..=15`) in radius 2.5.
        let p = unit(Side::Player, 4, 12, w);
        let mut bloat_stun = unit(Side::Alien, 8, 6, w);
        bloat_stun.alien_kind = 9;
        bloat_stun.hp = 10;
        bloat_stun.max_hp = 60;
        bloat_stun.stun = 60;

        let mut bloat_kill = unit(Side::Alien, 12, 12, w);
        bloat_kill.alien_kind = 9;
        bloat_kill.hp = 1;

        let mut victim = unit(Side::Player, 13, 12, w);
        victim.max_hp = 14;
        victim.hp = 14;

        let mut bloat_ai = unit(Side::Alien, 13, 15, w);
        bloat_ai.alien_kind = 9;
        bloat_ai.tu = 64.0;

        let mut b = open_battle(7101, vec![p, bloat_stun, bloat_kill, victim, bloat_ai]);

        let mut sev_stun = Vec::new();
        b.kill_unit(1, Some(0), &mut sev_stun);
        assert!(!sev_stun.iter().any(|e| matches!(e, ShotEvent::BloatBurst { .. })), "stun-KO Bloat must not burst");
        assert_eq!(b.tiles[tile_idx(8, 6)].choke(), 0);

        let mut sev_kill = Vec::new();
        b.units[2].hp = 0;
        b.kill_unit(2, Some(0), &mut sev_kill);
        assert_eq!(sev_kill.iter().filter(|e| matches!(e, ShotEvent::BloatBurst { .. })).count(), 1);
        assert!(b.units[2].status.burst_done);
        let center = &b.tiles[tile_idx(12, 12)];
        assert_eq!(center.smoke_density(), BLOAT_CLOUD_PEAK);
        assert_eq!(center.choke(), BLOAT_CLOUD_PEAK);
        let adj = &b.tiles[tile_idx(13, 12)];
        assert!((BLOAT_CLOUD_MIN..=BLOAT_CLOUD_PEAK).contains(&adj.smoke_density()));
        assert!((BLOAT_CLOUD_MIN..=BLOAT_CLOUD_PEAK).contains(&adj.choke()));

        // Calling resolve_bloat_burst again is an idempotent no-op (`burst_done == true`).
        assert_eq!(b.resolve_bloat_burst(2, &mut sev_kill), 0);

        // 2. Sight & LOF: `smoke + choke >= 18` blocks LOF between `(4, 12)` and `(16, 12)` through `(12, 12)`.
        assert!(!b.los(4, 12, 16, 12), "dense Bloat cloud (smoke+choke >= 18) must block LOS");

        // Ordinary smoke grenade explosion keeps `choke == 0` on clean tiles.
        let _ = b.resolve_explosion(&data, 5, 5, 48, 5, Some(0));
        assert!(b.tiles[tile_idx(5, 5)].smoke_density() > 0);
        assert_eq!(b.tiles[tile_idx(5, 5)].choke(), 0);

        // 3. Bloat AI approaches victim at `(13, 12)` and triggers adjacent suicide burst!
        let ai_out = b.resolve_creature_ai_step(&data, 4);
        assert!(ai_out.handled);
        assert!(!b.units[4].alive);
        assert!(b.units[4].status.burst_done);
        assert!(ai_out.shots.iter().any(|e| matches!(e, ShotEvent::BloatBurst { .. })));

        // 4. Turn-start choking stun (`TurnEvent::Choked`) accumulates non-lethally and knocks out at `stun >= max_hp`.
        let tev1 = b.resolve_turn_start(Side::Player);
        assert!(tev1.iter().any(|e| matches!(e, TurnEvent::Choked { unit: 3, knocked_out: false, .. })));
        assert!(b.units[3].alive && b.units[3].stun >= CHOKE_STUN_PER_TURN);
        let tev2 = b.resolve_turn_start(Side::Player);
        assert!(tev2.iter().any(|e| matches!(e, TurnEvent::Choked { unit: 3, knocked_out: true, .. })));
        assert!(!b.units[3].alive && b.units[3].is_stun_knockout(), "choked soldier must be knocked unconscious, not killed");
        assert_eq!(b.units[3].hp, 14);
    }

    #[test]
    pub(super) fn package_4b2_kite_zero_dice_mark_non_lethal_daze_and_lash_indirect_spotted_shot() {
        let data = GameData::load();
        let arc_cutter = data.weapons.iter().position(|w| w.name == "ARC CUTTER").expect("ARC CUTTER");

        // Soldier at `(6, 12)`, blocking wall at `(10, 12)` between soldier and Lash at `(14, 12)`,
        // Kite at `(6, 7)` with clear north-south LOS to soldier `(6, 12)`.
        let mut p = unit(Side::Player, 6, 12, rifle(&data));
        p.hp = 200;
        p.max_hp = 200;
        p.max_tu = 60.0;
        p.tu = 60.0;
        p.overwatch = true;

        let mut kite = unit(Side::Alien, 6, 7, arc_cutter);
        kite.alien_kind = 1;
        kite.acc = 100;

        let mut lash = unit(Side::Alien, 14, 12, arc_cutter);
        lash.alien_kind = 2;
        lash.acc = 95;
        lash.tu = 60.0;
        lash.max_tu = 60.0;

        let mut b = open_battle(7201, vec![p, kite, lash]);
        b.tiles[tile_idx(10, 12)].obstacle = 4;
        b.tiles[tile_idx(10, 12)].obstacle_hp = 80;

        // Before Kite marks soldier, Lash is blocked by the solid wall at `(10, 12)`.
        assert!(!b.los(14, 12, 6, 12));
        assert!(b.shot_odds(&data, 2, 0, ShotMode::Aimed).blocked);

        // Kite AI hook marks the soldier with ZERO dice rolls!
        let rolls_before = b.dice.log().len();
        assert!(!b.apply_creature_ai_hook(&data, 1));
        assert_eq!(b.dice.log().len(), rolls_before);
        assert!(b.units[0].status.marked_by_kite);
        assert!(b.is_spotted_by_kite(0));

        // Now Lash has an unblocked spotted shot with `cover == LASH_SPOTTED_PENALTY (-15)`.
        let lash_odds = b.shot_odds(&data, 2, 0, ShotMode::Aimed);
        assert!(!lash_odds.blocked);
        assert_eq!(lash_odds.cover, LASH_SPOTTED_PENALTY);
        assert!(lash_odds.percent > 0);

        // Lash AI fires the indirect spotted shot through the wall!
        let lash_out = b.resolve_creature_ai_step(&data, 2);
        assert!(lash_out.handled);
        assert!(lash_out.shots.iter().any(|e| matches!(e, ShotEvent::Fired { shooter: 2, target: 0, .. })));

        // Kite hit inflicts 0 HP damage and sets `status.dazed >= 1` + clears `overwatch`.
        let mut kev = Vec::new();
        let wdef = data.weapons[arc_cutter].clone();
        let hp_before = b.units[0].hp;
        b.hit_unit(&data, 0, 1, &wdef, HitVia::Aimed, &mut kev);
        assert_eq!(b.units[0].hp, hp_before, "Kite daze pulse must deal 0 lethal HP damage");
        assert_eq!(b.units[0].status.dazed, 1);
        assert!(!b.units[0].overwatch);

        // Popping smoke on the soldier's tile immediately breaks `is_spotted_by_kite` and blocks Lash!
        b.tiles[tile_idx(6, 12)].set_smoke_density(4);
        assert!(!b.is_spotted_by_kite(0));
        assert!(b.shot_odds(&data, 2, 0, ShotMode::Snap).blocked);

        // Clearing smoke restores spot; killing the Kite immediately breaks `is_spotted_by_kite` again!
        b.tiles[tile_idx(6, 12)].set_smoke_density(0);
        assert!(b.is_spotted_by_kite(0));
        let mut die_ev = Vec::new();
        b.units[1].hp = 0;
        b.kill_unit(1, Some(0), &mut die_ev);
        assert!(!b.is_spotted_by_kite(0));
        b.units[2].tu = 60.0;
        let refused = b.resolve_shot(&data, 2, 0, ShotMode::Snap);
        assert!(matches!(refused.as_slice(), [ShotEvent::Refused { reason: Refusal::NoLineOfFire, .. }]));
    }

    #[test]
    pub(super) fn package_4b3_gorger_buried_immunity_zero_dice_footstep_blast_and_radar_scan() {
        let data = GameData::load();
        let w = rifle(&data);

        // Only land Gorger (`(false, 7)`) starts buried; Tender (`0`) and sea Wreath (`(true, 7)`) do NOT.
        assert!(initial_creature_status(false, 7).buried);
        assert!(!initial_creature_status(false, 0).buried);
        assert!(!initial_creature_status(true, 7).buried);

        let mut p = unit(Side::Player, 4, 12, w);
        p.has_scanner = true;
        p.psi_skill = 50;
        p.psi_strength = 70;
        p.has_knife = true;

        let mut g_near = unit(Side::Alien, 11, 12, 30);
        g_near.alien_kind = 7;
        g_near.status = initial_creature_status(false, 7);

        let mut g_far = unit(Side::Alien, 20, 12, 30);
        g_far.alien_kind = 7;
        g_far.status = initial_creature_status(false, 7);

        let mut b = open_battle(7301, vec![p, g_near, g_far]);
        b.compute_visibility();

        // 1. While buried, ranged shot, melee, and Reach all refuse targeting the Gorger.
        assert!(b.shot_odds(&data, 0, 1, ShotMode::Snap).blocked);
        assert!(matches!(b.resolve_shot(&data, 0, 1, ShotMode::Snap).as_slice(), [ShotEvent::Refused { reason: Refusal::NoLineOfFire, .. }]));
        assert!(matches!(b.resolve_reach(&data, 0, 1, ReachAction::Read).as_slice(), [ReachEvent::Refused { reason: ReachRefusal::NoLineOfSight, .. }]));

        // 2. `resolve_radar_scan` costs 15 TU, draws ZERO dice, unburies `g_near` (dist 7 <= 9), and leaves `g_far` (dist 16 > 9) buried.
        let rolls_before = b.dice.log().len();
        let tu_before = b.units[0].tu;
        let revealed = b.resolve_radar_scan(0).expect("scanner must succeed");
        assert_eq!(b.dice.log().len(), rolls_before, "resolve_radar_scan must draw zero dice");
        assert!((b.units[0].tu - (tu_before - RADAR_SCAN_TU as f32)).abs() < 1e-5);
        assert_eq!(revealed, vec![1]);
        assert!(!b.units[1].status.buried);
        assert!(b.tiles[tile_idx(11, 12)].visible && b.tiles[tile_idx(11, 12)].explored);
        assert!(b.units[2].status.buried);

        // 3. Re-bury `g_near` at `(8, 12)` and step soldier from `(4, 12)` to `(6, 12)` (dist 2 <= GORGER_SENSE_RADIUS): unburies with ZERO dice!
        b.units[1].x = 8.0;
        b.units[1].y = 12.0;
        b.units[1].status.buried = true;
        let rolls_move = b.dice.log().len();
        let _ = b.resolve_move(&data, 0, &[(5, 12), (6, 12)]);
        assert_eq!(b.dice.log().len(), rolls_move, "footstep proximity unbury must draw zero dice");
        assert!(!b.units[1].status.buried, "stepping within 2 squares must unbury Gorger");

        // 4. Blast within 1 square of buried `g_far` at `(20, 12)` unburies it!
        let _ = b.resolve_explosion(&data, 19, 12, 50, 2, Some(0));
        assert!(!b.units[2].status.buried, "explosion within 1 square must unbury Gorger");

        // 5. Gorger killing a Hearth soldier in melee increments `status.fullness`.
        b.units[0].x = 7.0;
        b.units[0].y = 12.0;
        b.units[0].hp = 1;
        b.units[0].armor_cur = [0; 5];
        b.units[1].acc = 120;
        b.units[1].tu = 70.0;
        let mev = b.resolve_melee(&data, 1, 0);
        assert!(mev.iter().any(|e| matches!(e, ShotEvent::Died { unit: 0, .. })));
        assert_eq!(b.units[1].status.fullness, 1);
    }

    #[test]
    pub(super) fn package_4b4_maul_rear_and_blast_spike_break_corpse_eating_magma_blast_and_non_capturable() {
        let data = GameData::load();
        let pistol = rifle(&data);

        // Soldier at `(6, 12)` stands directly behind Maul at `(10, 12)` facing East (`+x`, away from soldier -> rear arc `loc == 3`).
        let mut p = unit(Side::Player, 6, 12, pistol);
        p.acc = 120;
        p.tu = 80.0;

        let mut maul = unit(Side::Alien, 10, 12, 30);
        maul.alien_kind = 3;
        maul.hp = 200;
        maul.max_hp = 200;
        maul.armor_cur = [120, 120, 120, 120, 120]; // stops rifle HP damage, testing min-6 rear-arc spike chip!
        maul.facing = facing_angle(1.0, 0.0);
        maul.status = initial_creature_status(false, 3);
        assert!(maul.status.spike_intact);
        assert_eq!(maul.status.spike_hp, MAUL_SPIKE_HP);

        // Stun-unconscious Hearth soldier at `(11, 12)` (`soldier_idx = 1`) to test Maul feeding turning KO into KIA.
        let mut ko_soldier = unit(Side::Player, 11, 12, pistol);
        ko_soldier.soldier_idx = 1;
        ko_soldier.hp = 15;
        ko_soldier.max_hp = 30;
        ko_soldier.stun = 30;
        ko_soldier.alive = false;

        let mut b = open_battle(7401, vec![p, maul, ko_soldier]);
        let wdef = data.weapons[pistol].clone();

        // Front hit leaves spike_hp untouched (`18`).
        b.units[1].facing = facing_angle(-1.0, 0.0);
        let mut fev = Vec::new();
        b.hit_unit(&data, 1, 0, &wdef, HitVia::Aimed, &mut fev);
        assert_eq!(b.units[1].status.spike_hp, MAUL_SPIKE_HP);
        assert!(b.units[1].status.spike_intact);

        // Turn Maul away (`facing +x` -> rear arc `loc == 3`): 3 rear-arc hits deal min `6` spike damage each (`18 -> 12 -> 6 -> 0`)!
        b.units[1].facing = facing_angle(1.0, 0.0);
        let mut rev = Vec::new();
        for expected in [12u8, 6u8, 0u8] {
            b.hit_unit(&data, 1, 0, &wdef, HitVia::Aimed, &mut rev);
            assert_eq!(b.units[1].status.spike_hp, expected);
        }
        assert!(rev.iter().any(|e| matches!(e, ShotEvent::SpikeBroken { unit: 1 })));
        assert!(!b.units[1].status.spike_intact);
        assert_eq!(b.units[1].side, Side::Wild);
        assert_eq!(b.units[1].orig_side, Side::Wild);

        // Maul feeds on adjacent stun-KO soldier (`unit 2`): `fullness == 1`, `consumed == true`, `hp == 0` (KIA).
        b.units[1].tu = 52.0;
        assert!(b.resolve_eat_corpse(1, 2));
        assert_eq!(b.units[1].status.fullness, 1);
        assert!(b.units[2].status.consumed);
        assert_eq!(b.units[2].hp, 0);

        // Maul magma blast at `(6, 12)` (`dist = 4 <= MAUL_MAGMA_RANGE = 7`) spends 28 TU and ignites fire (`dtype = 1`).
        let blast_ev = b.resolve_maul_magma_blast(&data, 1, 6, 12);
        assert!(!blast_ev.is_empty());
        assert!(b.tiles[tile_idx(6, 12)].fire > 0);

        // Even if stun-KO'd on Victory, Maul is excluded from `live_captured` and yields corpse + Slag salvage instead;
        // meanwhile the devoured KO soldier (`unit 2`) is recorded as KIA (`dead = true`), NOT a survivor.
        b.units[1].hp = 20;
        b.units[1].stun = 250;
        b.units[1].alive = false;
        b.phase = Phase::Victory;

        let mut s_dice = Dice::from_seed(7402);
        let mut nid = 1usize;
        let s0 = crate::make_soldier_with_dice(&mut s_dice, &mut nid, &data);
        let s1 = crate::make_soldier_with_dice(&mut s_dice, &mut nid, &data);
        let mut roster = vec![s0, s1];
        let post = b.resolve_post_battle_outcome(&mut roster);
        assert!(post.live_captured.is_empty(), "Maul can never be captured alive");
        assert_eq!(post.kills, 1);
        assert_eq!(post.loot.corpses_by_kind[3], 1);
        assert_eq!(post.loot.slag, 2); // empty 1 + fullness 1 = 2 Slag
        assert_eq!(post.kia, 1);
        assert!(roster[1].dead);
        assert_eq!(post.deployed_survivors, vec![0]);
    }

    #[test]
    pub(super) fn package_4b5_cinder_birth_from_full_maul_fire_trail_corpse_growth_and_molten_fire_immunity() {
        let data = GameData::load();
        let w = rifle(&data);

        // 1. Verify rewritten Cinder `alien_def(false, 10, tier)` stats and `Side::Wild` spawn in `Battle::new_headless`.
        let ak2 = alien_def(&data, false, 10, 2);
        assert_eq!(ak2.name, "Cinder");
        assert_eq!(ak2.hp, 34 + 2 * 4);
        assert_eq!(ak2.tu, 76);
        assert_eq!(ak2.acc, 62);
        assert_eq!(ak2.reactions, 58);
        assert_eq!(ak2.armor, 20);
        assert_eq!(ak2.armor_class, 6);
        assert_eq!(ak2.armor_locs, [22, 20, 20, 18, 12]);
        assert_eq!(ak2.melee, 46);
        assert!((ak2.scale - 0.55).abs() < 1e-5);

        let mut s_dice = Dice::from_seed(7501);
        let mut nid = 1usize;
        let s0 = crate::make_soldier_with_dice(&mut s_dice, &mut nid, &data);
        let spec = MissionSpec {
            name: "CINDER SPAWN CHECK".into(),
            lat: 0.0,
            lon: 0.0,
            underwater: false,
            raid: false,
            biome: 0,
            aliens: vec![0, 10],
            tier: 2,
            site: None,
            reward: 0,
            final_mission: false,
            month: Month::May,
            minute_of_day: 720,
            kind: MissionKind::Normal,
            gravity: EARTH_GRAVITY,
        };
        let hb = Battle::new_headless(&data, 7501, 1, &[s0], spec, 1);
        let spawned_cinder = hb.units.iter().find(|u| u.is_alien_species() && u.alien_kind == 10).expect("Cinder");
        assert_eq!(spawned_cinder.side, Side::Wild);
        assert_eq!(spawned_cinder.orig_side, Side::Wild);

        // 2. Mid-battle Cinder birth: empty Maul -> 0, fullness 1 -> 1 Cinder, fullness 3 -> 2 Cinders (zero dice).
        let p = unit(Side::Player, 4, 12, w);
        let mut m0 = unit(Side::Alien, 10, 10, 30);
        m0.alien_kind = 3;
        m0.status.fullness = 0;

        let mut m1 = unit(Side::Alien, 12, 12, 30);
        m1.alien_kind = 3;
        m1.status.fullness = 1;

        let mut m3 = unit(Side::Alien, 16, 12, 30);
        m3.alien_kind = 3;
        m3.status.fullness = 3;

        let mut dead_tender = unit(Side::Alien, 14, 12, w);
        dead_tender.alien_kind = 0;
        dead_tender.hp = 0;
        dead_tender.alive = false;

        let mut b = open_battle(7502, vec![p, m0, m1, m3, dead_tender]);
        let rolls_before = b.dice.log().len();
        let mut ev = Vec::new();
        b.units[1].hp = 0;
        b.kill_unit(1, Some(0), &mut ev);
        assert_eq!(b.units.len(), 5, "empty Maul must spawn 0 Cinders");

        b.units[2].hp = 0;
        b.kill_unit(2, Some(0), &mut ev);
        assert_eq!(b.units.len(), 6, "fullness=1 Maul must spawn 1 Cinder");

        b.units[3].hp = 0;
        b.kill_unit(3, Some(0), &mut ev);
        assert_eq!(b.units.len(), 8, "fullness=3 Maul must spawn 2 Cinders");
        assert_eq!(b.dice.log().len(), rolls_before, "Cinder birth must draw zero dice");

        let c_idx = 5usize;
        assert_eq!(b.units[c_idx].side, Side::Wild);
        assert_eq!(b.units[c_idx].orig_side, Side::Wild);
        assert_eq!(b.units[c_idx].alien_kind, 10);
        assert!((b.units[c_idx].tu - CINDER_BIRTH_TU).abs() < 1e-5);

        // 3. Cinder refuses to eat Maul corpses (`unit 2`), leaves `Tile.fire >= 3` as it rolls,
        // devours non-Maul corpse (`unit 4` Tender), grows (`fullness=1, growth=1, +8 HP`), and stays immune to self-burn!
        assert!(!b.can_creature_eat_corpse(c_idx, 2), "Cinder must never eat a Maul corpse");
        assert!(b.can_creature_eat_corpse(c_idx, 4));
        let hp_before = b.units[c_idx].max_hp;
        let _ = b.resolve_move(&data, c_idx, &[(13, 12)]);
        assert!(b.tiles[tile_idx(13, 12)].fire >= CINDER_TRAIL_FIRE);
        assert!(b.resolve_eat_corpse(c_idx, 4));
        assert_eq!(b.units[c_idx].status.fullness, 1);
        assert_eq!(b.units[c_idx].status.growth, 1);
        assert_eq!(b.units[c_idx].max_hp, hp_before + CINDER_GROWTH_HP);
        assert_eq!(b.units[c_idx].alien_kind, 10, "grown Cinder stays a Cinder and never becomes a Maul");

        let wild_tev = b.resolve_turn_start(Side::Wild);
        assert!(!wild_tev.iter().any(|e| matches!(e, TurnEvent::FireBurned { unit, .. } if *unit == c_idx)), "molten Cinder must not burn in its own fire trail");
    }


    #[test]
    pub(super) fn carbon_wave7_owned_scanners_explosion_creature_events_and_wild_bleed_birth_isolation() {
        let data = GameData::load();
        let w = rifle(&data);

        // 1. Owned scanner allocation limits `has_scanner` to actual base stock (0 -> none, 2 -> first two soldiers).
        let s0 = unit(Side::Player, 3, 12, w);
        let s1 = unit(Side::Player, 4, 12, w);
        let s2 = unit(Side::Player, 5, 12, w);
        let mut gorger = unit(Side::Alien, 8, 12, w);
        gorger.alien_kind = 7;
        gorger.status = initial_creature_status(false, 7);
        let mut b_scan = open_battle(7701, vec![s0, s1, s2, gorger]);
        b_scan.assign_owned_scanners(0);
        assert!(!b_scan.units[0].has_scanner && !b_scan.units[1].has_scanner && !b_scan.units[2].has_scanner);
        assert_eq!(b_scan.resolve_radar_scan(0), Err(Refusal::Empty));
        b_scan.assign_owned_scanners(2);
        assert!(b_scan.units[0].has_scanner && b_scan.units[1].has_scanner && !b_scan.units[2].has_scanner);
        assert_eq!(b_scan.resolve_radar_scan(2), Err(Refusal::Empty));
        assert_eq!(b_scan.resolve_radar_scan(1), Ok(vec![3]));

        // 2. Explosion forwards BloatBurst, SpikeBroken, and CinderSpawned into ExplosionEvent.
        let mut bloat = unit(Side::Alien, 10, 10, w);
        bloat.alien_kind = 9;
        bloat.hp = 5;
        bloat.max_hp = 24;
        let mut maul_spike = unit(Side::Alien, 11, 10, w);
        maul_spike.alien_kind = 3;
        maul_spike.hp = 180;
        maul_spike.max_hp = 180;
        maul_spike.status = initial_creature_status(false, 3);
        maul_spike.status.spike_hp = 4;
        let mut maul_full = unit(Side::Alien, 10, 11, w);
        maul_full.alien_kind = 3;
        maul_full.hp = 4;
        maul_full.max_hp = 90;
        maul_full.status = initial_creature_status(false, 3);
        maul_full.status.fullness = 2;
        let mut b_exp = open_battle(7702, vec![unit(Side::Player, 2, 2, w), bloat, maul_spike, maul_full]);
        let ex_ev = b_exp.resolve_explosion(&data, 10, 10, 90, 2, Some(0));
        assert!(ex_ev.iter().any(|e| matches!(e, ExplosionEvent::BloatBurst { unit: 1, .. })));
        assert!(ex_ev.iter().any(|e| matches!(e, ExplosionEvent::SpikeBroken { unit: 2 })));
        assert_eq!(b_exp.units[2].side, Side::Wild);
        assert!(ex_ev.iter().any(|e| matches!(e, ExplosionEvent::CinderSpawned { parent: 3, .. })));

        // 3. Wild Maul bleeding out at Side::Wild turn start spawns Cinder cleanly without subjecting the newborn Cinder to same-tick choke stun.
        let mut wild_maul = unit(Side::Wild, 12, 12, w);
        wild_maul.orig_side = Side::Wild;
        wild_maul.alien_kind = 3;
        wild_maul.hp = 2;
        wild_maul.wounds = 3;
        wild_maul.status.fullness = 1;
        let mut b_wild = open_battle(7703, vec![unit(Side::Player, 3, 12, w), wild_maul]);
        b_wild.tiles[tile_idx(12, 12)].set_choke(12);
        let tev = b_wild.resolve_turn_start(Side::Wild);
        assert!(tev.contains(&TurnEvent::Died { unit: 1 }));
        assert_eq!(b_wild.units.len(), 3, "bleeding full Maul must calve 1 wild Cinder");
        assert_eq!(b_wild.units[2].alien_kind, 10);
        assert_eq!(b_wild.units[2].stun, 0, "newborn Cinder must not suffer same-tick turn-start choke stun");
        assert!((b_wild.units[2].tu - CINDER_BIRTH_TU).abs() < 1e-5);
    }

    #[test]
    pub(super) fn q70_flare_suppresses_fear_of_dark_completely_while_darkness_costs_8() {
        let data = GameData::load();
        let w = rifle(&data);
        let mut s = unit(Side::Player, 6, 6, w);
        s.unit_fear = Some(Fear::Dark);
        s.morale = 70;
        let foe = unit(Side::Alien, 20, 20, w);
        let mut b = open_battle(9101, vec![s, foe]);
        b.mission.minute_of_day = 60; // 1:00am night

        // Unsteadied night: +15 recovery (70 -> 85), then -8 Fear::Dark -> 77.
        let ev1 = b.resolve_turn_start(Side::Player);
        assert!(ev1.iter().any(|e| matches!(e, TurnEvent::FearMoraleLoss { unit: 0, loss: 8, before: 85, after: 77, .. })));
        assert_eq!(b.units[0].morale, 77);
        assert!(b.units[0].fear_triggered);

        // Drop a burning hand flare within 7 squares (at (10, 6), dist 4 <= 7): 0% loss!
        b.active_hand_flares.push((10, 6, 2));
        assert_eq!(b.evaluate_light_steadying(0), LightSteadying::Full);
        let ev2 = b.resolve_turn_start(Side::Player);
        assert!(!ev2.iter().any(|e| matches!(e, TurnEvent::FearMoraleLoss { .. })));
        assert_eq!(b.units[0].morale, 92); // 77 + 15, 0 fear loss
        assert_eq!(b.active_hand_flares[0].2, 1, "flare timer ticks down on player turn");
    }

    #[test]
    pub(super) fn q70_sky_flare_grants_full_steadying_at_night() {
        let data = GameData::load();
        let w = rifle(&data);
        let mut s = unit(Side::Player, 6, 6, w);
        s.unit_fear = Some(Fear::Dark);
        s.morale = 70;
        let mut b = open_battle(9102, vec![s]);
        b.mission.minute_of_day = 120;
        b.active_sky_flare_turns = 1;
        assert_eq!(b.evaluate_light_steadying(0), LightSteadying::Full);
        let ev = b.resolve_turn_start(Side::Player);
        assert!(!ev.iter().any(|e| matches!(e, TurnEvent::FearMoraleLoss { .. })));
        assert_eq!(b.active_sky_flare_turns, 0);
    }

    #[test]
    pub(super) fn q70_flashlight_and_non_feared_fire_halve_loss_while_feared_fire_gives_none() {
        let data = GameData::load();
        let w = rifle(&data);
        let mut dark_soldier = unit(Side::Player, 8, 8, w);
        dark_soldier.unit_fear = Some(Fear::Dark);
        dark_soldier.morale = 70;
        let mut mate = unit(Side::Player, 5, 8, w);
        mate.facing = facing_angle(1.0, 0.0); // shines +X onto (8, 8)
        let mut b = open_battle(9103, vec![dark_soldier, mate]);
        b.mission.minute_of_day = 90;

        assert_eq!(b.evaluate_light_steadying(0), LightSteadying::Half);
        let ev = b.resolve_turn_start(Side::Player);
        assert!(ev.iter().any(|e| matches!(e, TurnEvent::FearMoraleLoss { unit: 0, loss: 4, before: 85, after: 81, .. })));

        // Remove teammate lamp, place fire at (11, 8) (3 sq <= 6): Half steadying unless unit also fears fire.
        b.units[1].alive = false;
        b.tiles[tile_idx(11, 8)].fire = 3;
        assert_eq!(b.evaluate_light_steadying(0), LightSteadying::Half);
        b.units[0].fears_fire = true;
        assert_eq!(b.evaluate_light_steadying(0), LightSteadying::None);
    }

    #[test]
    pub(super) fn q72_human_worker_yields_no_specimen_item_and_routes_to_debrief_and_lost_soldiers() {
        assert_eq!(corpse_item_name(false, ALIEN_KIND_HUMAN_WORKER), None);
        assert_eq!(corpse_item_name(true, ALIEN_KIND_HUMAN_WORKER), None);
        assert_eq!(captive_item_name(false, ALIEN_KIND_HUMAN_WORKER), None);
        assert_eq!(captive_item_name(false, 0), Some("LIVE TENDER"));

        let data = GameData::load();
        let mut dice = Dice::from_seed(9201);
        let mut next_id = 10usize;
        let s0 = crate::make_soldier_with_dice(&mut dice, &mut next_id, &data);
        let s_taken = crate::make_soldier_with_dice(&mut dice, &mut next_id, &data);
        let mut lost_list = vec![LostSoldier::from_soldier(&s_taken, LostKind::Taken, "OP #1")];

        let w = rifle(&data);
        let mut player = unit(Side::Player, 4, 4, w);
        player.soldier_idx = 0;
        player.unit_fear = Some(Fear::Dark);
        player.fear_triggered = true;

        let mut worker_stunned = unit(Side::Alien, 8, 4, w);
        worker_stunned.orig_side = Side::Alien;
        worker_stunned.alien_kind = ALIEN_KIND_HUMAN_WORKER;
        worker_stunned.name = s_taken.name.clone();
        worker_stunned.worker_lost_id = Some(s_taken.id);
        worker_stunned.hp = 12;
        worker_stunned.max_hp = 36;
        worker_stunned.stun = 40;
        worker_stunned.alive = false;

        let mut worker_slain = unit(Side::Alien, 9, 4, w);
        worker_slain.orig_side = Side::Alien;
        worker_slain.alien_kind = ALIEN_KIND_HUMAN_WORKER;
        worker_slain.name = "Civilian Worker".to_string();
        worker_slain.hp = 0;
        worker_slain.alive = false;

        let mut b = open_battle(9202, vec![player, worker_stunned, worker_slain]);
        b.phase = Phase::Victory;
        let mut squad = vec![s0];
        let out = b.resolve_post_battle_outcome(&mut squad);

        assert!(out.live_captured.is_empty(), "Q72: stunned worker must never enter live_captured");
        assert_eq!(out.loot.corpses_by_kind[ALIEN_KIND_HUMAN_WORKER], 0, "Q72: slain worker must never enter corpses_by_kind");
        assert_eq!(out.kills, 0, "Q72: human workers are excluded from alien kill count");
        assert_eq!(out.workers_stunned, 1);
        assert_eq!(out.workers_killed, 1);
        assert_eq!(out.worker_resolutions.len(), 2);
        assert!(squad[0].history.fear_seen, "Q70: triggered fear sets fear_seen on survivor");

        let (st, kl) = apply_worker_resolutions_to_lost_soldiers(&mut lost_list, &out.worker_resolutions);
        assert_eq!((st, kl), (1, 1));
        assert_eq!(lost_list[0].worker_stunned_recovery, Some(true));
    }

    #[test]
    pub(super) fn q73_single_square_cover_tie_break_is_strictly_obstacle_then_friend_then_smoke() {
        let data = GameData::load();
        let w = rifle(&data);
        let shooter = unit(Side::Player, 2, 5, w);
        let friend = unit(Side::Player, 5, 5, w);
        let target = unit(Side::Alien, 9, 5, w);

        // 1. 3-way overlap on square (5, 5): Rock (+25) + Friend (+25) + Smoke (+10) => total cover 60.
        let mut b = open_battle(9301, vec![shooter, friend, target]);
        b.tiles[tile_idx(5, 5)].obstacle = 1; // Rock (heavy +25)
        b.tiles[tile_idx(5, 5)].set_smoke_density(5); // Smoke (light +10)
        let lof = b.line_of_fire(2, 5, 9, 5, Some(Side::Player));
        assert_eq!(
            lof.cover,
            vec![
                CoverThing { kind: CoverKind::Rock, x: 5, y: 5 },
                CoverThing { kind: CoverKind::Friend(1), x: 5, y: 5 },
                CoverThing { kind: CoverKind::Smoke, x: 5, y: 5 },
            ]
        );
        let pts: Vec<i32> = lof.cover.iter().map(|c| cover_points(c.kind)).collect();
        assert_eq!(pts, vec![25, 25, 10]);
        // Suppose percent = 20, p0 = 80:
        // [0..20) -> Hit, [20..45) -> Cover(0) Rock, [45..70) -> Cover(1) Friend(1), [70..80) -> Cover(2) Smoke, >=80 -> Stray.
        assert_eq!(round_outcome(19, 20, 80, &pts), RoundCause::Hit);
        assert_eq!(round_outcome(20, 20, 80, &pts), RoundCause::Cover(0));
        assert_eq!(round_outcome(44, 20, 80, &pts), RoundCause::Cover(0));
        assert_eq!(round_outcome(45, 20, 80, &pts), RoundCause::Cover(1));
        assert_eq!(round_outcome(69, 20, 80, &pts), RoundCause::Cover(1));
        assert_eq!(round_outcome(70, 20, 80, &pts), RoundCause::Cover(2));
        assert_eq!(round_outcome(80, 20, 80, &pts), RoundCause::Stray);

        // 2. Pairwise overlaps: obstacle+friend, obstacle+smoke, friend+smoke.
        b.tiles[tile_idx(5, 5)].set_smoke_density(0);
        let lof_of = b.line_of_fire(2, 5, 9, 5, Some(Side::Player));
        assert_eq!(
            lof_of.cover,
            vec![
                CoverThing { kind: CoverKind::Rock, x: 5, y: 5 },
                CoverThing { kind: CoverKind::Friend(1), x: 5, y: 5 },
            ]
        );

        b.units[1].x = 2.0;
        b.units[1].y = 2.0;
        b.tiles[tile_idx(5, 5)].set_smoke_density(4);
        let lof_os = b.line_of_fire(2, 5, 9, 5, Some(Side::Player));
        assert_eq!(
            lof_os.cover,
            vec![
                CoverThing { kind: CoverKind::Rock, x: 5, y: 5 },
                CoverThing { kind: CoverKind::Smoke, x: 5, y: 5 },
            ]
        );

        b.tiles[tile_idx(5, 5)].obstacle = 0;
        b.units[1].x = 5.0;
        b.units[1].y = 5.0;
        let lof_fs = b.line_of_fire(2, 5, 9, 5, Some(Side::Player));
        assert_eq!(
            lof_fs.cover,
            vec![
                CoverThing { kind: CoverKind::Friend(1), x: 5, y: 5 },
                CoverThing { kind: CoverKind::Smoke, x: 5, y: 5 },
            ]
        );
    }


    #[test]
    fn waves_23_27_multisquare_footprint_path_to_and_wall_clip_guard() {
        let mut maul = unit(Side::Alien, 5, 5, 0);
        maul.orig_side = Side::Alien;
        maul.alien_kind = 3; // 2x2 Maul
        maul.tu = 60.0;
        maul.max_tu = 60.0;
        let mut b = open_battle(2027, vec![maul]);
        assert_eq!(b.occupied_squares_of(0).len(), 4);
        // Moving 1 tile East to (6, 5) overlaps Maul's own (6,5) and (6,6) tiles — must succeed!
        let p_east = b.path_to((5, 5), (6, 5), 60.0);
        assert_eq!(p_east, vec![(6, 5)]);
        // Place a wall at (7, 6) (non-anchor SE square of (6, 5) 2x2 footprint) — step to (6, 5) must be blocked!
        b.tiles[tile_idx(7, 6)].obstacle = 4;
        b.tiles[tile_idx(7, 6)].obstacle_hp = 120;
        assert!(b.path_to((5, 5), (6, 5), 60.0).is_empty());
    }

    #[test]
    fn waves_23_27_lathe_spawns_fresh_brooder_and_fuel_pump_chains() {
        let data = GameData::load();
        let mut lathe = unit(Side::Alien, 8, 8, 0);
        lathe.orig_side = Side::Alien;
        lathe.alien_kind = 6;
        lathe.hp = 105;
        lathe.max_hp = 105;
        lathe.tu = 58.0;
        lathe.max_tu = 58.0;
        lathe.status.work_turns = 2; // next work turn (3rd) finishes a Brooder!
        let player = unit(Side::Player, 2, 2, rifle(&data));
        let mut b = open_battle(2027, vec![player, lathe]);
        let _ = b.resolve_creature_ai_step(&data, 1);
        assert_eq!(b.units.len(), 3);
        let spawned = &b.units[2];
        assert_eq!(spawned.alien_kind, 5);
        let expected_brooder = alien_def(&data, false, 5, b.mission.tier);
        assert_eq!(spawned.hp, expected_brooder.hp);
        assert_eq!(spawned.max_tu, expected_brooder.tu as f32);
        assert_eq!(spawned.armor_class, expected_brooder.armor_class);

        // Fuel pump (obstacle 5) detonates secondary explosion when destroyed, and canopy (6) burns!
        b.tiles[tile_idx(14, 14)].obstacle = 5;
        b.tiles[tile_idx(14, 14)].obstacle_hp = 10;
        b.tiles[tile_idx(15, 14)].obstacle = 6;
        b.tiles[tile_idx(15, 14)].obstacle_hp = 10;
        let ev = b.resolve_explosion(&data, 13, 14, 90, 2, Some(0));
        assert_eq!(b.tiles[tile_idx(14, 14)].obstacle, 0);
        assert_eq!(b.tiles[tile_idx(15, 14)].obstacle, 0);
        assert!(b.tiles[tile_idx(15, 14)].fire >= 6);
        assert!(ev.iter().filter(|e| matches!(e, ExplosionEvent::Detonated { .. })).count() >= 2);
    }

    #[test]
    fn waves_26_refugee_regent_refuses_firearm_lash_pardons_once_and_tender_senses() {
        let data = GameData::load();
        let mut regent = unit(Side::Player, 4, 4, 0);
        regent.unit_species = crate::refugees::Species::Regent;
        regent.weapon = crate::refugees::NO_WEAPON_SLOT;
        regent.psi_strength = 60;
        regent.psi_skill = 38;
        let mut lash = unit(Side::Player, 4, 6, rifle(&data));
        lash.unit_species = crate::refugees::Species::Lash;
        lash.tu = 80.0;
        lash.max_tu = 80.0;
        let mut tender = unit(Side::Player, 12, 12, 0);
        tender.unit_species = crate::refugees::Species::Tender;
        let mut machine = unit(Side::Alien, 18, 12, 0);
        machine.orig_side = Side::Alien;
        machine.alien_kind = 5;
        let mut foe = unit(Side::Alien, 8, 6, 0);
        foe.hp = 200;
        foe.max_hp = 200;
        let mut b = open_battle(2027, vec![regent, lash, tender, machine, foe]);
        // Wall between Tender (12,12) and Brooder machine (18,12)
        b.tiles[tile_idx(15, 12)].obstacle = 4;
        b.tiles[tile_idx(15, 12)].obstacle_hp = 200;
        b.compute_visibility();
        assert!(b.tiles[tile_idx(18, 12)].visible);

        // Regent refuses firearm shot
        let rev = b.resolve_shot(&data, 0, 4, ShotMode::Snap);
        assert!(matches!(rev.first(), Some(ShotEvent::Refused { .. })));

        // Lash pays +12 TU pardon on first shot against target 4, then normal TU on second shot
        let tu0 = b.units[1].tu;
        let _ = b.resolve_shot(&data, 1, 4, ShotMode::Snap);
        let cost1 = (tu0 - b.units[1].tu).round() as i32;
        let tu1 = b.units[1].tu;
        let _ = b.resolve_shot(&data, 1, 4, ShotMode::Snap);
        let cost2 = (tu1 - b.units[1].tu).round() as i32;
        assert_eq!(cost1 - cost2, crate::refugees::LASH_PARDON_EXTRA_TU);
    }


    #[test]
    fn waves_28_30_lunar_vote_ticks_once_per_turn_and_rescue_defeats_when_unwinnable() {
        let mut tender = unit(Side::Player, 13, 12, 0);
        tender.unit_species = crate::refugees::Species::Tender;
        let mut guard = unit(Side::Alien, 2, 2, 0);
        guard.orig_side = Side::Alien;
        let mut b = open_battle(2027, vec![tender, guard]);
        b.mission.final_mission = true;
        b.apply_lunar_farside_layout(77);
        // Destroy 3 of the 4 pylons so active_pylons == 1
        for &(px, py) in &[(10, 13), (16, 13), (13, 10)] {
            b.tiles[tile_idx(px, py)].obstacle = 0;
            b.tiles[tile_idx(px, py)].obstacle_hp = 0;
        }
        // Calling check_end() repeatedly during actions MUST NOT increment lunar_turns_at_core!
        b.check_end();
        b.check_end();
        assert_eq!(b.lunar_turns_at_core, 0);
        assert_eq!(b.phase, Phase::Player);
        // Turn 1 start advances to 1, Turn 2 start advances to 2 -> Victory!
        let _ = b.resolve_turn_start(Side::Player);
        assert_eq!(b.lunar_turns_at_core, 1);
        assert_eq!(b.phase, Phase::Player);
        let _ = b.resolve_turn_start(Side::Player);
        assert_eq!(b.lunar_turns_at_core, 2);
        assert_eq!(b.phase, Phase::Victory);

        // MissionGoal::Rescue transitions immediately to Phase::Defeat when remaining civilians < min_saved
        let p = unit(Side::Player, 5, 12, 0);
        let a = unit(Side::Alien, 20, 12, 0);
        let mut c1 = unit(Side::Civilian, 8, 12, 0);
        c1.orig_side = Side::Civilian;
        let mut br = open_battle(2027, vec![p, a, c1]);
        br.mission_goal = crate::signposts::MissionGoal::Rescue { min_saved: 3 };
        br.civilians_saved = 1; // 1 saved + 1 alive = 2 < 3 -> Defeat!
        br.check_end();
        assert_eq!(br.phase, Phase::Defeat);
    }

    #[test]
    fn waves_28_31_empath_reveals_worker_and_guardian_breacher_ghost_perks_fire() {
        let data = GameData::load();
        let r_idx = rifle(&data);
        let mut empath_guardian = unit(Side::Player, 6, 6, r_idx);
        empath_guardian.unit_strength = Some(Strength::Empath);
        empath_guardian.unit_citations = vec![CitationKind::Guardian, CitationKind::Breacher];
        empath_guardian.medkits = 1;

        let mut ally = unit(Side::Player, 7, 6, r_idx);
        ally.hp = 20;
        ally.max_hp = 40;
        ally.unit_citations = vec![CitationKind::Ghost];

        let mut worker3 = unit(Side::Alien, 10, 6, r_idx);
        worker3.orig_side = Side::Alien;
        worker3.alien_kind = ALIEN_KIND_HUMAN_WORKER;
        worker3.worker_state = crate::signposts::initial_worker_state(3);
        assert!(worker3.is_effective_civilian());

        let mut b = open_battle(2027, vec![empath_guardian, ally, worker3]);
        b.weather = 1; // rain leaves footprints except for Ghost
        b.compute_visibility();
        // Empath within 10 sq + LOS reveals disguised Batch-3 worker
        assert!(!b.units[2].is_effective_civilian());
        assert!(b.units[2].worker_state.revealed);

        // Guardian heals adjacent wounded ally (unit 1), recording healed_allies
        b.use_trauma_kit(&data, 0);
        assert_eq!(b.units[0].healed_allies, vec![1]);

        // Ghost moves in rain without leaving tracks
        let _ = b.resolve_move(&data, 1, &[(7, 7)]);
        assert!(b.footprints.tracks.is_empty());

        // Hostile shoots healed ally (1) -> Guardian (0) fires protective snap shot first!
        let sev = b.resolve_shot(&data, 2, 1, ShotMode::Snap);
        assert!(b.units[0].guardian_shot_used);
        assert!(sev.iter().any(|e| matches!(e, ShotEvent::Fired { shooter: 0, target: 2, .. })));

        // Breacher crosses a breached wall tile and gets 1 free snap shot (0 TU spent)
        b.tiles[tile_idx(6, 7)].obstacle = 4;
        b.tiles[tile_idx(6, 7)].obstacle_hp = 10;
        let _ = b.damage_obstacle(tile_idx(6, 7), 30);
        assert!(b.breached_tiles.contains(&(6, 7)));
        let _ = b.resolve_move(&data, 0, &[(6, 7)]);
        assert!(b.units[0].breached_door_this_turn);
        let tu_before = b.units[0].tu;
        let _ = b.resolve_shot(&data, 0, 2, ShotMode::Snap);
        assert_eq!(b.units[0].tu, tu_before);
        assert!(b.units[0].breacher_free_shot_used);
    }

    #[test]
    fn wave_31_agent_play_session_runs_window_free() {
        let script = b"look
units
overwatch 0
end
quit
";
        let mut out = Vec::new();
        crate::bench::run_agent_play_session(2027, &script[..], &mut out).unwrap();
        let txt = String::from_utf8(out).unwrap();
        assert!(txt.contains("AGENT_PLAY READY seed=2027"));
        assert!(txt.contains("STATE turn=1"));
        assert!(txt.contains("OK overwatch unit=0"));
        assert!(txt.contains("BYE turn="));
    }

    #[test]
    fn carbon_waves_33_36_live_overwatch_sight_mines_husks_cores_and_civilians() {
        let data = GameData::load();
        let w = rifle(&data);

        // 1. F-1: Night Overwatch is blocked beyond unlit 6-sq sight until Sky Flare illuminates target.
        let mut b = open_battle(2027, vec![unit(Side::Player, 4, 8, w), unit(Side::Alien, 14, 8, w)]);
        b.mission.minute_of_day = 60; // 01:00 deep night
        b.weather_sight_rules_enabled = true;
        b.units[0].overwatch = true;
        b.units[0].reactions = 95;
        b.units[1].reactions = 10;
        let _ = b.resolve_move(&data, 1, &[(13, 8)]); // 9 sq away in dark -> no reaction shot
        assert_eq!(b.reaction_shots, 0);

        let _ = b.resolve_launch_sky_flare(0, 13, 8).unwrap();
        b.units[0].tu = 60.0;
        b.units[0].overwatch = true;
        let _ = b.resolve_move(&data, 1, &[(12, 8)]); // lit by sky flare -> Overwatch fires!
        assert!(b.reaction_shots >= 1);

        // 2. F-2: Trip Mine & Husk proximity burst during resolve_move + Neutralising Spray safe clear.
        let mut b2 = open_battle(2028, vec![unit(Side::Player, 4, 8, w), unit(Side::Alien, 8, 8, w)]);
        b2.resolve_place_trip_mine(0, 7, 8).unwrap();
        b2.husk_nodes.push(crate::husks_and_civilians::HuskNode::new(5, 9));
        let hp_before = b2.units[1].hp;
        let _ = b2.resolve_move(&data, 1, &[(7, 8)]);
        assert!(b2.units[1].hp < hp_before);
        assert!(b2.armed_trip_mines.is_empty());

        let _ = b2.resolve_move(&data, 0, &[(5, 8)]); // unsealed step adjacent to Husk (5, 9)
        assert_eq!(b2.units[0].stun, crate::husks_and_civilians::HUSK_CHOKE_STUN);
        b2.husk_nodes.push(crate::husks_and_civilians::HuskNode::new(6, 8));
        b2.units[0].tu = 40.0;
        b2.resolve_use_neutralising_spray(0, 6, 8).unwrap();
        assert!(b2.husk_nodes[1].neutralised);

        // 3. F-4: Intact Brooder/Lathe cores recovered on clean kills, destroyed on explosive kills.
        let mut brooder = unit(Side::Alien, 10, 10, w);
        brooder.alien_kind = 5;
        brooder.alive = false;
        brooder.hp = -10;
        let mut lathe_blasted = unit(Side::Alien, 12, 10, w);
        lathe_blasted.alien_kind = 6;
        lathe_blasted.alive = false;
        lathe_blasted.hp = -5;
        lathe_blasted.status.killed_by_explosion = true;
        let mut b3 = open_battle(2029, vec![unit(Side::Player, 4, 4, w), brooder, lathe_blasted]);
        b3.phase = Phase::Victory;
        let mut roster = Vec::new();
        let out = b3.resolve_post_battle_outcome(&mut roster);
        assert_eq!(out.loot.intact_brooder_cores, 1);
        assert_eq!(out.loot.intact_lathe_cores, 0);

        // 4. F-7: Civilian raid evacuation boards craft and increments civilians_saved.
        let mut civ = unit(Side::Civilian, 4, 13, w);
        civ.status.ordered_to_craft = true;
        let mut b4 = open_battle(2030, vec![unit(Side::Player, 2, 2, w), civ]);
        assert_eq!(b4.step_all_civilians_raid_ai(), 1);
        assert_eq!(b4.civilians_saved, 1);
    }
