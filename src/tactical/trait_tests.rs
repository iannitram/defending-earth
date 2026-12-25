//! What each strength and earned trait does in battle (wave W29).
use super::odds_tests::{open_battle, rifle, unit};
use super::*;

const ALIEN_WEAPON: usize = 30;

/// A soldier (100 time units, 1,000 health) with this strength.
fn soldier(data: &GameData, x: i32, y: i32, strength: Option<Strength>) -> Unit {
    let mut u = unit(Side::Player, x, y, rifle(data));
    u.strength = strength;
    u
}

fn revealed(events: &[TurnEvent]) -> Vec<(usize, Strength)> {
    events.iter().filter_map(|e| match *e {
        TurnEvent::StrengthRevealed { unit, strength } => Some((unit, strength)),
        _ => None,
    }).collect()
}

/// The bench's whole report from before traits had any effect (`checks/bench_6_seed2027.txt` as it
/// stood at wave W31), played by a squad with no traits.
#[test]
fn a_soldier_with_no_strength_behaves_exactly_as_before() {
    let rep = crate::bench::run_bench(&crate::bench::BenchConfig { battles: 6, seed: 2027, plain_soldiers: true, ..Default::default() });
    let text = crate::bench::format_bench_report(&rep);
    for line in [
        "Mean turns per battle:    5.50 (33 total turns)",
        "Shots fired:              347",
        "Aimed hits:               89 (25.6% hit rate)",
        "Cover hits:               23 (0 friendly unit, 23 scenery)",
        "Stray rounds:             221 (21 stray unit hits, 2 stray kills)",
        "Friendly-fire incidents:  22",
        "Overwatch reaction shots: 33",
        "Hearth casualties:        15 KIA, 0 lost alive, 0 unconscious, 11 wounded survivors",
        "Enemy casualties:         34 killed, 0 stunned or captured (+2 Cinders calved, 1 wild left)",
        "Panics:                   4",
        "Total logged dice rolls:  1121",
    ] {
        assert!(text.contains(line), "missing: {line}\n{text}");
    }
}

// ---- Job A: aim ----

/// Aim odds of unit 0 at unit 1 with its strength, and with none.
fn with_and_without(b: &mut Battle, data: &GameData, mode: ShotMode) -> (i32, i32) {
    let with = b.shot_odds(data, 0, 1, mode).base;
    let kept = b.units[0].strength.take();
    let without = b.shot_odds(data, 0, 1, mode).base;
    b.units[0].strength = kept;
    (with, without)
}

#[test]
fn steady_aim_does_not_fall_with_wounds() {
    let data = GameData::load();
    let mut b = open_battle(1, vec![soldier(&data, 2, 2, Some(Strength::Steady)), unit(Side::Alien, 8, 2, ALIEN_WEAPON)]);
    let (fresh, same) = with_and_without(&mut b, &data, ShotMode::Snap);
    assert_eq!(fresh, same, "unhurt: nothing to hold steady against");
    b.units[0].hp = 300;
    b.units[0].wounds = 3;
    let (hurt, other) = with_and_without(&mut b, &data, ShotMode::Snap);
    assert_eq!(hurt, fresh);
    assert!(other < fresh);
}

#[test]
fn reckless_shoots_worse_under_fire() {
    let data = GameData::load();
    let mut b = open_battle(2, vec![soldier(&data, 2, 2, Some(Strength::Reckless)), unit(Side::Alien, 8, 2, rifle(&data))]);
    let (calm, plain) = with_and_without(&mut b, &data, ShotMode::Snap);
    assert_eq!(calm, plain);
    // An enemy shot, hit or miss, counts.
    b.units[1].acc = 0;
    let _ = b.resolve_shot(&data, 1, 0, ShotMode::Snap);
    let (under_fire, plain) = with_and_without(&mut b, &data, ShotMode::Snap);
    assert_eq!(under_fire, plain + RECKLESS_UNDER_FIRE_AIM);
}

#[test]
fn under_fire_lasts_from_one_turn_through_the_next() {
    let data = GameData::load();
    let mut b = open_battle(3, vec![
        soldier(&data, 2, 2, None), unit(Side::Alien, 8, 2, rifle(&data)), soldier(&data, 2, 3, None),
    ]);
    // Friendly fire is not enemy fire.
    let _ = b.resolve_shot(&data, 2, 0, ShotMode::Snap);
    assert!(!b.units[0].under_fire());
    let _ = b.resolve_turn_start(&data, Side::Alien);
    let _ = b.resolve_shot(&data, 1, 0, ShotMode::Snap);
    assert!(b.units[0].under_fire() && !b.units[2].under_fire());
    let _ = b.resolve_turn_start(&data, Side::Player);
    assert!(b.units[0].under_fire(), "shot at since their last turn began");
    let _ = b.resolve_turn_start(&data, Side::Alien);
    assert!(!b.units[0].under_fire(), "nothing since the turn just played began");
    let _ = b.resolve_turn_start(&data, Side::Player);
    assert!(!b.units[0].under_fire());
}

#[test]
fn superstitious_gains_aim_with_the_same_weapon_up_to_ten() {
    let data = GameData::load();
    let mut b = open_battle(4, vec![soldier(&data, 2, 2, Some(Strength::Superstitious)), unit(Side::Alien, 8, 2, ALIEN_WEAPON)]);
    b.units[0].trusted_weapon = rifle(&data);
    for (missions, aim) in [(0, 0), (1, 1), (7, 7), (10, 10), (25, 10)] {
        b.units[0].trusted_missions = missions;
        let (with, without) = with_and_without(&mut b, &data, ShotMode::Snap);
        assert_eq!(with - without, aim, "{missions} missions");
    }
    b.units[0].trusted_weapon += 1;
    let (with, without) = with_and_without(&mut b, &data, ShotMode::Snap);
    assert_eq!(with, without, "another weapon starts again");
}

#[test]
fn missions_with_the_same_weapon_are_counted_after_each_battle() {
    let data = GameData::load();
    let mut dice = Dice::from_seed(5);
    let mut squad = vec![crate::make_soldier_with_dice(&mut dice, &mut 1, &data)];
    let spec = open_battle(5, vec![]).mission;
    let play = |squad: &mut Vec<Soldier>| {
        let mut b = Battle::new_headless(&data, 5, 1, squad, spec.clone(), 1);
        let carried = (b.units[0].trusted_weapon == b.units[0].weapon, b.units[0].trusted_missions);
        b.phase = Phase::Victory;
        let out = b.resolve_post_battle_outcome(squad);
        crate::apply_post_battle_outcome_to_roster(squad, &mut Vec::new(), &out, "T");
        carried
    };
    play(&mut squad);
    assert_eq!((squad[0].history.weapon_carried, squad[0].history.missions_with_weapon), (squad[0].weapon, 1));
    assert_eq!(play(&mut squad), (true, 1), "the count goes into the next battle");
    assert_eq!(squad[0].history.missions_with_weapon, 2);
    squad[0].weapon += 1;
    play(&mut squad);
    assert_eq!((squad[0].history.weapon_carried, squad[0].history.missions_with_weapon), (squad[0].weapon, 1));
}

#[test]
fn loner_aims_better_alone_and_worse_in_a_crowd() {
    let data = GameData::load();
    let mut b = open_battle(6, vec![
        soldier(&data, 10, 10, Some(Strength::Loner)), unit(Side::Alien, 16, 10, ALIEN_WEAPON),
        soldier(&data, 10, 15, None), soldier(&data, 10, 20, None),
    ]);
    let mut change = |a: (i32, i32), c: (i32, i32)| {
        for (i, p) in [(2, a), (3, c)] { b.units[i].x = p.0 as f32; b.units[i].y = p.1 as f32; }
        let (with, without) = with_and_without(&mut b, &data, ShotMode::Snap);
        with - without
    };
    assert_eq!(change((10, 15), (10, 20)), LONER_ALONE_AIM);
    assert_eq!(change((10, 14), (10, 20)), 0, "someone at 4 squares");
    assert_eq!(change((10, 12), (10, 20)), 0, "one person is no crowd");
    assert_eq!(change((10, 12), (9, 10)), LONER_CROWD_AIM);
}

#[test]
fn lone_survivor_and_deadeye_add_aim() {
    let data = GameData::load();
    let mut b = open_battle(7, vec![soldier(&data, 2, 2, None), unit(Side::Alien, 8, 2, ALIEN_WEAPON)]);
    let aim = |b: &Battle, m| b.shot_odds(&data, 0, 1, m).base;
    let (snap, aimed) = (aim(&b, ShotMode::Snap), aim(&b, ShotMode::Aimed));
    b.units[0].earned = vec![EarnedTrait::Deadeye];
    assert_eq!((aim(&b, ShotMode::Snap), aim(&b, ShotMode::Aimed)), (snap, aimed + DEADEYE_AIM));
    b.units[0].earned = vec![EarnedTrait::LoneSurvivor];
    assert_eq!((aim(&b, ShotMode::Snap), aim(&b, ShotMode::Aimed)), (snap + LONE_SURVIVOR_AIM, aimed + LONE_SURVIVOR_AIM));
}

#[test]
fn breach_veteran_aims_better_within_three_squares() {
    let data = GameData::load();
    let mut b = open_battle(8, vec![soldier(&data, 2, 2, None), unit(Side::Alien, 5, 2, ALIEN_WEAPON)]);
    let plain = b.shot_odds(&data, 0, 1, ShotMode::Snap).base;
    b.units[0].earned = vec![EarnedTrait::BreachVeteran];
    assert_eq!(b.shot_odds(&data, 0, 1, ShotMode::Snap).base, plain + BREACH_VETERAN_AIM);
    b.units[1].y = 3.0;
    assert_eq!(b.shot_odds(&data, 0, 1, ShotMode::Snap).base, plain, "3.2 squares off");
}

#[test]
fn an_aim_strength_is_revealed_only_when_it_changes_the_result() {
    let data = GameData::load();
    let mut b = open_battle(9, vec![soldier(&data, 2, 2, Some(Strength::Steady)), unit(Side::Alien, 8, 2, ALIEN_WEAPON)]);
    let _ = b.resolve_shot(&data, 0, 1, ShotMode::Snap);
    assert!(b.notices.is_empty() && !b.units[0].strength_seen, "unhurt: it changed nothing");
    b.units[0].wounds = 2;
    let _ = b.shot_odds(&data, 0, 1, ShotMode::Snap);
    assert!(b.notices.is_empty(), "looking at the odds reveals nothing");
    let rolls = b.dice.log().len();
    b.units[0].tu = 0.0;
    let _ = b.resolve_shot(&data, 0, 1, ShotMode::Snap);
    assert!(b.notices.is_empty() && b.dice.log().len() == rolls, "a refused shot reveals nothing");
    b.units[0].tu = 100.0;
    let _ = b.resolve_shot(&data, 0, 1, ShotMode::Snap);
    assert_eq!(revealed(&b.take_notices()), [(0, Strength::Steady)]);
    let _ = b.resolve_shot(&data, 0, 1, ShotMode::Snap);
    assert!(b.take_notices().is_empty(), "told once");
}

// ---- Job B: morale, panic and Reach ----

/// Morale of one soldier with this strength and these earned traits, tested for panic at `morale`.
/// Returns the odds rolled against (`None` when there was no test) and the reveals.
fn panic_test(data: &GameData, strength: Option<Strength>, earned: Vec<EarnedTrait>, morale: i32) -> (Option<i32>, Vec<(usize, Strength)>) {
    let mut b = open_battle(20, vec![soldier(data, 2, 2, strength)]);
    b.units[0].earned = earned;
    b.units[0].morale = morale;
    let _ = b.resolve_unit_panic(0);
    let odds = b.dice.log().first().map(|r| { assert_eq!(r.what, "panic hold"); r.odds.unwrap() });
    (odds, revealed(&b.take_notices()))
}

#[test]
fn brave_does_not_test_panic_at_40_morale() {
    let data = GameData::load();
    let brave = Some(Strength::Brave);
    assert_eq!(panic_test(&data, None, vec![], 40), (Some(80), vec![]));
    assert_eq!(panic_test(&data, brave, vec![], 40), (None, vec![(0, Strength::Brave)]));
    assert_eq!(panic_test(&data, brave, vec![], 35), (None, vec![(0, Strength::Brave)]));
    assert_eq!(panic_test(&data, brave, vec![], 34), (Some(68), vec![]), "tested like anyone");
    assert_eq!(panic_test(&data, brave, vec![], 50), (None, vec![]), "nobody is tested at 50");
}

#[test]
fn shell_shocked_tests_panic_below_65_morale() {
    let data = GameData::load();
    let shock = || vec![EarnedTrait::ShellShocked];
    assert_eq!(panic_test(&data, None, vec![], 64).0, None);
    assert_eq!(panic_test(&data, None, shock(), 65).0, None);
    // The odds to hold stay twice the morale, so from 50 up the test cannot fail (told to the owner).
    assert_eq!(panic_test(&data, None, shock(), 64).0, Some(100));
    // Which rule wins for a BRAVE soldier is to settle; until then neither applies.
    assert_eq!(panic_test(&data, Some(Strength::Brave), shock(), 50), (None, vec![]));
    assert_eq!(panic_test(&data, Some(Strength::Brave), shock(), 49), (Some(98), vec![]));
}

#[test]
fn iron_nerve_holds_panic_more_often() {
    let data = GameData::load();
    assert_eq!(panic_test(&data, None, vec![EarnedTrait::IronNerve], 30).0, Some(60 + IRON_NERVE_HOLD));
    assert_eq!(panic_test(&data, None, vec![EarnedTrait::IronNerve], 45).0, Some(100));
}

#[test]
fn cold_loses_no_morale_when_a_squadmate_dies() {
    let data = GameData::load();
    let mut b = open_battle(21, vec![
        soldier(&data, 2, 2, Some(Strength::Cold)), soldier(&data, 3, 2, None), soldier(&data, 4, 2, None),
    ]);
    // Being near friendly fire is no death: it costs a COLD soldier what it costs anyone.
    b.side_morale_loss(Side::Player, 2, 4, None);
    assert_eq!((b.units[0].morale, b.units[1].morale), (96, 96));
    b.units[2].hp = 0;
    b.kill_unit(2, None, &mut Vec::new());
    assert_eq!(b.units[0].morale, 96);
    assert!(b.units[1].morale < 96);
    assert_eq!(revealed(&b.take_notices()), [(0, Strength::Cold)]);
}

#[test]
fn superstitious_loses_double_morale_when_a_squadmate_dies_close_by() {
    let data = GameData::load();
    let s = Some(Strength::Superstitious);
    let mut b = open_battle(22, vec![
        soldier(&data, 2, 2, s), soldier(&data, 11, 2, s), soldier(&data, 6, 2, None), soldier(&data, 7, 2, None),
    ]);
    b.units[2].hp = 0;
    b.kill_unit(2, None, &mut Vec::new());
    let loss = 100 - b.units[3].morale;
    assert!(loss > 0);
    assert_eq!(b.units[0].morale, 100 - loss * SUPERSTITIOUS_DEATH_FACTOR, "4 squares off");
    assert_eq!(b.units[1].morale, 100 - loss, "5 squares off");
    assert_eq!(revealed(&b.take_notices()), [(0, Strength::Superstitious)]);
}

#[test]
fn cold_slows_the_morale_recovery_of_squadmates_close_by() {
    let data = GameData::load();
    let mut b = open_battle(23, vec![
        soldier(&data, 2, 2, Some(Strength::Cold)), soldier(&data, 5, 2, None), soldier(&data, 6, 2, None),
    ]);
    for u in &mut b.units { u.morale = 95; }
    let ev = b.resolve_turn_start(&data, Side::Player);
    assert_eq!(revealed(&ev), [], "all back to 100 either way");
    for u in &mut b.units { u.morale = 60; }
    let ev = b.resolve_turn_start(&data, Side::Player);
    assert_eq!([0, 1, 2].map(|i| b.units[i].morale), [75, 70, 75]);
    assert_eq!(revealed(&ev), [(0, Strength::Cold)]);
}

#[test]
fn cold_resists_reach_and_empath_yields_to_it() {
    let data = GameData::load();
    // The same attack roll each time (same seed); only the target's strength differs.
    let rout = |strength, seed| {
        let mut b = open_battle(seed, vec![unit(Side::Alien, 5, 2, ALIEN_WEAPON), soldier(&data, 2, 2, strength)]);
        (b.units[0].psi_strength, b.units[0].psi_skill, b.units[1].psi_strength) = (50, 50, 40);
        let ev = b.resolve_reach(&data, 0, 1, ReachAction::Rout);
        let ReachEvent::Rout { defence, succeeded, .. } = ev[0] else { panic!("{ev:?}") };
        (defence, succeeded, !revealed(&b.take_notices()).is_empty())
    };
    let (mut saved, mut broken) = (0, 0);
    for seed in 0..60 {
        let (plain, hit, told) = rout(None, seed);
        assert!(!told);
        let cold = rout(Some(Strength::Cold), seed);
        assert_eq!((cold.0, cold.2), (plain + COLD_REACH_DEFENCE, cold.1 != hit), "revealed only when it flips the result");
        saved += (hit && !cold.1) as i32;
        let empath = rout(Some(Strength::Empath), seed);
        assert_eq!((empath.0, empath.2), (plain + EMPATH_REACH_DEFENCE, empath.1 != hit));
        broken += (!hit && empath.1) as i32;
    }
    assert!(saved > 0 && broken > 0);
}

#[test]
fn empath_loses_morale_when_a_civilian_dies_in_sight() {
    let data = GameData::load();
    let mut b = open_battle(24, vec![
        soldier(&data, 2, 2, Some(Strength::Empath)), soldier(&data, 2, 3, None),
        unit(Side::Civilian, 6, 2, 0), unit(Side::Civilian, 6, 12, 0),
    ]);
    for x in 0..TW { b.tiles[tile_idx(x, 8)].h = 3; }
    b.units[3].hp = 0;
    b.kill_unit(3, None, &mut Vec::new());
    assert_eq!(b.units[0].morale, 100, "behind a cliff");
    b.units[2].hp = 0;
    b.kill_unit(2, None, &mut Vec::new());
    assert_eq!((b.units[0].morale, b.units[1].morale), (100 - EMPATH_CIVILIAN_LOSS, 100));
    assert_eq!(revealed(&b.take_notices()), [(0, Strength::Empath)]);
}

#[test]
fn shell_shock_wears_off_after_five_calm_missions() {
    let data = GameData::load();
    let mut dice = Dice::from_seed(25);
    let mut squad = vec![crate::make_soldier_with_dice(&mut dice, &mut 1, &data)];
    let spec = open_battle(25, vec![]).mission;
    let play = |squad: &mut Vec<Soldier>, panics: u32| {
        let mut b = Battle::new_headless(&data, 25, 1, squad, spec.clone(), 1);
        b.units[0].times_panicked = panics;
        b.phase = Phase::Victory;
        let out = b.resolve_post_battle_outcome(squad);
        crate::apply_post_battle_outcome_to_roster(squad, &mut Vec::new(), &out, "T");
        squad[0].history.earned_traits.contains(&EarnedTrait::ShellShocked)
    };
    assert!(play(&mut squad, 3));
    for _ in 0..4 { assert!(play(&mut squad, 0)); }
    assert!(play(&mut squad, 1), "a panic starts the count again");
    for _ in 0..4 { assert!(play(&mut squad, 0)); }
    assert!(!play(&mut squad, 0));
    assert_eq!(squad[0].history.times_panicked, 0);
    assert!(!play(&mut squad, 1), "one new panic does not bring it back");
}

#[test]
fn a_morale_strength_is_revealed_only_when_it_changes_the_result() {
    let data = GameData::load();
    let mut b = open_battle(26, vec![soldier(&data, 2, 2, Some(Strength::Cold)), soldier(&data, 20, 20, None)]);
    // At 0 morale there is nothing to lose, so COLD changes nothing.
    b.units[0].morale = 0;
    b.units[1].hp = 0;
    b.kill_unit(1, None, &mut Vec::new());
    assert!(b.take_notices().is_empty() && !b.units[0].strength_seen);
}

// ---- Job C: actions ----

#[test]
fn reckless_gets_more_time_units_with_an_enemy_in_sight() {
    let data = GameData::load();
    let mut b = open_battle(40, vec![
        soldier(&data, 2, 2, Some(Strength::Reckless)), soldier(&data, 2, 4, None), unit(Side::Alien, 8, 2, ALIEN_WEAPON),
    ]);
    for x in 0..TW { b.tiles[tile_idx(x, 6)].h = 3; }
    b.units[2].y = 12.0;
    let ev = b.resolve_turn_start(&data, Side::Player);
    assert_eq!((b.units[0].tu, revealed(&ev)), (100.0, vec![]), "nobody in sight");
    b.units[2].y = 2.0;
    let ev = b.resolve_turn_start(&data, Side::Player);
    assert_eq!((b.units[0].tu, b.units[1].tu), (115.0, 100.0));
    assert_eq!(revealed(&ev), [(0, Strength::Reckless)]);
}

/// 0: PROTECTIVE soldier. 1: their squadmate. 2: an alien with a rifle that cannot miss the squadmate.
fn guarded(data: &GameData, seed: u64) -> Battle {
    let mut b = open_battle(seed, vec![
        soldier(data, 4, 4, Some(Strength::Protective)), soldier(data, 4, 8, None), unit(Side::Alien, 8, 8, rifle(data)),
    ]);
    b.units[2].acc = 1000;
    let _ = b.resolve_turn_start(data, Side::Alien);
    b
}

fn shots_by(events: &[ShotEvent], who: usize) -> usize {
    events.iter().filter(|e| matches!(e, ShotEvent::Fired { shooter, .. } if *shooter == who)).count()
}

#[test]
fn protective_fires_back_once_per_enemy_turn() {
    let data = GameData::load();
    let mut b = guarded(&data, 41);
    assert!(!b.units[0].overwatch);
    let plain = b.shot_odds(&data, 0, 2, ShotMode::Snap).percent;
    let ev = b.resolve_shot(&data, 2, 1, ShotMode::Snap);
    assert_eq!((shots_by(&ev, 2), shots_by(&ev, 0)), (1, 1));
    let odds = ev.iter().find_map(|e| match *e { ShotEvent::Round { shooter: 0, odds, .. } => Some(odds), _ => None });
    assert_eq!(odds, Some(plain + PROTECTIVE_RETURN_AIM));
    assert_eq!(b.shot_odds(&data, 0, 2, ShotMode::Snap).percent, plain, "the bonus is for that shot only");
    assert_eq!(b.units[0].tu, 100.0 - b.snap_shot_cost(&data, 0).unwrap() as f32);
    assert_eq!(revealed(&b.take_notices()), [(0, Strength::Protective)]);
    b.units[2].tu = 100.0;
    let ev = b.resolve_shot(&data, 2, 1, ShotMode::Snap);
    assert_eq!((shots_by(&ev, 2), shots_by(&ev, 0)), (1, 0), "once");
    let _ = b.resolve_turn_start(&data, Side::Player);
    let _ = b.resolve_turn_start(&data, Side::Alien);
    let ev = b.resolve_shot(&data, 2, 1, ShotMode::Snap);
    assert_eq!(shots_by(&ev, 0), 1, "again in the next enemy turn");
}

#[test]
fn protective_needs_sight_time_and_an_enemy_attacker() {
    let data = GameData::load();
    // Not enough time units.
    let mut b = guarded(&data, 42);
    b.units[0].tu = 1.0;
    assert_eq!(shots_by(&b.resolve_shot(&data, 2, 1, ShotMode::Snap), 0), 0);
    assert!(!b.units[0].returned_fire && b.take_notices().is_empty());
    // A cliff between them and the squadmate.
    let mut b = guarded(&data, 42);
    b.tiles[tile_idx(4, 6)].h = 3;
    assert_eq!(shots_by(&b.resolve_shot(&data, 2, 1, ShotMode::Snap), 0), 0);
    // Hit themselves: no squadmate was hit.
    let mut b = guarded(&data, 42);
    assert_eq!(shots_by(&b.resolve_shot(&data, 2, 0, ShotMode::Snap), 0), 0);
    // Shot by our own side.
    let mut b = guarded(&data, 42);
    b.units[2].side = Side::Player;
    assert_eq!(shots_by(&b.resolve_shot(&data, 2, 1, ShotMode::Snap), 0), 0);
}

#[test]
fn a_return_shot_can_cut_a_burst_short() {
    let data = GameData::load();
    let auto = data.weapons.iter().position(|w| {
        !is_shotgun(w) && matches!(w.cat, Cat::Rifle | Cat::Heavy) && w.env == Env::Surface && data.item(w.game, w.item).acc[ShotMode::Auto.idx()] > 0
    }).unwrap();
    let mut b = guarded(&data, 43);
    b.units[2].weapon = auto;
    b.units[2].hp = 1;
    b.units[0].acc = 1000;
    let ev = b.resolve_shot(&data, 2, 1, ShotMode::Auto);
    assert!(!b.units[2].alive);
    let rounds = ev.iter().filter(|e| matches!(e, ShotEvent::Round { shooter: 2, .. })).count();
    assert_eq!(rounds, 1, "the dead fire no more");
}

#[test]
fn a_return_shot_in_an_enemy_step_is_reported_with_that_step() {
    let data = GameData::load();
    for seed in 0..40 {
        let mut b = guarded(&data, seed);
        b.resolve_alien_side(&data);
        assert!(b.notices.is_empty() && !b.units[0].strength_seen, "not told before it is shown");
        let mut told = Vec::new();
        while let Some(step) = b.show_next_ai_frame() { told.extend(revealed(&step.turns)); }
        if told.is_empty() { continue; }
        assert_eq!(told, [(0, Strength::Protective)]);
        assert!(b.units[0].strength_seen);
        return;
    }
    panic!("the alien never hit anyone in 40 battles");
}

/// 0: PROTECTIVE at (2, 2). 1: a squadmate who has just gone down in sight at (10, 2).
fn one_down(data: &GameData, morale: i32) -> Battle {
    let mut b = open_battle(44, vec![soldier(data, 2, 2, Some(Strength::Protective)), soldier(data, 10, 2, None), unit(Side::Alien, 25, 25, 0)]);
    b.units[2].tu = 0.0;
    b.units[1].hp = 0;
    b.kill_unit(1, None, &mut Vec::new());
    b.units[0].morale = morale;
    b
}

fn hold_rolls(b: &Battle) -> Vec<Option<i32>> {
    b.dice.log().iter().filter(|r| r.what == "protective hold").map(|r| r.odds).collect()
}

#[test]
fn protective_runs_to_the_fallen_on_a_failed_hold() {
    let data = GameData::load();
    let mut b = one_down(&data, 100);
    let run = b.resolve_protective_run(&data, 0);
    assert_eq!((run, hold_rolls(&b)), (None, vec![Some(100)]), "steady: holds");
    assert_eq!(b.square_of(0), (2, 2));

    let mut b = one_down(&data, 0);
    let run = b.resolve_protective_run(&data, 0).expect("0 morale never holds");
    let TurnEvent::RanToFallen { unit: 0, fallen: 1, start_xy: (2.0, 2.0), ref moves } = run else { panic!("{run:?}") };
    assert!(moves.len() >= 7);
    assert_eq!(b.square_of(0), (9, 2), "the nearest free square beside them");
    assert_eq!(b.units[0].tu, 100.0 - 7.0 * 4.0);
    assert_eq!(revealed(&b.take_notices()), [(0, Strength::Protective)]);
    assert_eq!(b.resolve_protective_run(&data, 0), None);
    assert_eq!(hold_rolls(&b).len(), 1, "one roll for one fall");
}

#[test]
fn protective_rolls_to_hold_at_their_turn_start_only_for_what_they_saw() {
    let data = GameData::load();
    let mut b = one_down(&data, 60);
    let _ = b.resolve_turn_start(&data, Side::Player);
    assert_eq!(hold_rolls(&b), [Some(75)], "their own morale, after recovery");
    let _ = b.resolve_turn_start(&data, Side::Alien);
    let _ = b.resolve_turn_start(&data, Side::Player);
    assert_eq!(hold_rolls(&b).len(), 1);
    // Out of sight: no roll.
    let mut b = open_battle(45, vec![soldier(&data, 2, 2, Some(Strength::Protective)), soldier(&data, 10, 2, None)]);
    for y in 0..TH { b.tiles[tile_idx(6, y)].h = 3; }
    b.units[1].hp = 0;
    b.kill_unit(1, None, &mut Vec::new());
    let _ = b.resolve_turn_start(&data, Side::Player);
    assert!(hold_rolls(&b).is_empty());
}

#[test]
fn a_run_to_the_fallen_draws_overwatch_fire() {
    let data = GameData::load();
    let mut b = one_down(&data, 0);
    (b.units[2].x, b.units[2].y, b.units[2].weapon) = (6.0, 8.0, rifle(&data));
    (b.units[2].overwatch, b.units[2].tu, b.units[2].reactions, b.units[0].reactions) = (true, 100.0, 100, 1);
    let Some(TurnEvent::RanToFallen { moves, .. }) = b.resolve_protective_run(&data, 0) else { panic!("did not run") };
    assert!(moves.iter().any(|m| matches!(m, MoveEvent::ReactionShot { reactor: 2, .. })));
}

#[test]
fn field_surgeon_heals_18() {
    let data = GameData::load();
    let mut b = open_battle(46, vec![soldier(&data, 2, 2, None), soldier(&data, 3, 2, None)]);
    b.units[0].earned = vec![EarnedTrait::FieldSurgeon];
    for u in &mut b.units { u.medkits = 1; u.hp = 100; }
    // The hands that hold the kit decide, not the patient.
    assert_eq!(b.resolve_heal(&data, 0, 1).unwrap().hp_gained, FIELD_SURGEON_HEAL);
    assert_eq!(b.resolve_heal(&data, 1, 0).unwrap().hp_gained, KIT_HEAL);
}

#[test]
fn apex_hunter_hurts_the_big_creatures_more() {
    let data = GameData::load();
    let hit = |kind: usize, earned: Vec<EarnedTrait>, underwater: bool| {
        let mut b = open_battle(47, vec![soldier(&data, 2, 2, None), unit(Side::Alien, 8, 2, ALIEN_WEAPON)]);
        b.underwater = underwater;
        b.units[0].earned = earned;
        b.units[1].alien_kind = kind;
        b.hit_unit_with_power(&data, 1, 0, 0, 200, 0, HitVia::Aimed, &mut Vec::new());
        1000 - b.units[1].hp
    };
    let apex = || vec![EarnedTrait::ApexHunter];
    for kind in 0..=10 {
        let plain = hit(kind, vec![], false);
        let want = if [3, 5, 6, 7].contains(&kind) { plain * 115 / 100 } else { plain };
        assert!(plain >= 100);
        assert_eq!(hit(kind, apex(), false), want, "kind {kind}");
    }
    assert_eq!(hit(3, apex(), true), hit(3, vec![], true), "land creatures only");
}

#[test]
fn an_action_strength_is_revealed_only_when_it_changes_the_result() {
    let data = GameData::load();
    // Held the line, so nobody saw anything. Already beside the fallen, so there was nowhere to run.
    let mut b = one_down(&data, 100);
    assert_eq!(b.resolve_protective_run(&data, 0), None);
    assert!(b.take_notices().is_empty() && !b.units[0].strength_seen);
    let mut b = one_down(&data, 0);
    b.units[0].x = 9.0;
    assert_eq!(b.resolve_protective_run(&data, 0), None);
    assert!(b.take_notices().is_empty() && !b.units[0].strength_seen);
}
