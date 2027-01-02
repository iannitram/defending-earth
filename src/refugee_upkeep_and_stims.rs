//! Wave 35: Non-Human refugee Gorger-meat rations and Combat Stim auto-injectors.
//! Zero `Dice` draws.

use crate::data::Soldier;
use crate::refugees::Species;
use crate::Base;

/// Time-unit cost to inject one Combat Stim.
pub const COMBAT_STIM_TU_COST: f32 = 10.0;
/// Stun cleared by a Combat Stim.
pub const COMBAT_STIM_STUN_CLEAR: i32 = 24;
/// Net TU gained after paying the injection cost, clamped to `max_tu`.
pub const COMBAT_STIM_NET_TU: f32 = 16.0;
/// Morale restored by a Combat Stim, clamped to `100`.
pub const COMBAT_STIM_MORALE_GAIN: i32 = 12;
/// Mild stun toxicity added when using the 3rd dose in a single battle (`doses_used_this_battle >= 2`).
pub const COMBAT_STIM_OVERDOSE_STUN: i32 = 6;
/// Maximum doses allowed per operative in a single battle.
pub const COMBAT_STIM_MAX_DOSES: u8 = 3;
/// Gorger meat rations produced by auto-butchering one `GORGER CORPSE`.
pub const GORGER_CORPSE_TO_MEAT: i32 = 6;

/// Summary of one daily refugee upkeep pass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RefugeeRationSummary {
    pub refugees_fed: usize,
    pub refugees_unfed: usize,
    pub corpses_butchered: u32,
    pub meat_consumed: i32,
}

/// Morale penalty for an unfed freed non-Human refugee (`(unfed_days * 6).min(24)`).
pub fn refugee_unfed_morale_penalty(unfed_days: u32) -> i32 {
    unfed_days.saturating_mul(6).min(24) as i32
}

/// Feeds living freed non-Human refugees (`Species::Tender | Lash | Regent`) from
/// base `gorger_meat` stores when `alien_food_researched` is true.
/// Auto-butchers one `"GORGER CORPSE"` -> `+6` `gorger_meat` when meat runs out.
/// Non-lethal: unfed refugees accumulate `unfed_days` and suffer morale decay.
pub fn step_daily_refugee_rations(
    bases: &mut [Base],
    soldiers: &mut [Soldier],
    alien_food_researched: bool,
) -> RefugeeRationSummary {
    let mut summary = RefugeeRationSummary::default();
    for s in soldiers.iter_mut() {
        if s.dead || !matches!(s.history.species, Species::Tender | Species::Lash | Species::Regent) {
            continue;
        }
        let mut fed = false;
        if alien_food_researched {
            if let Some(b) = bases.iter_mut().find(|b| b.gorger_meat > 0) {
                b.gorger_meat -= 1;
                summary.meat_consumed += 1;
                fed = true;
            } else if let Some(b) = bases.iter_mut().find(|b| b.item_count("GORGER CORPSE") > 0) {
                b.remove_item("GORGER CORPSE", 1);
                b.gorger_meat += GORGER_CORPSE_TO_MEAT - 1;
                summary.corpses_butchered += 1;
                summary.meat_consumed += 1;
                fed = true;
            }
        }
        if fed {
            s.unfed_days = 0;
            summary.refugees_fed += 1;
        } else {
            s.unfed_days = s.unfed_days.saturating_add(1);
            summary.refugees_unfed += 1;
        }
    }
    summary
}

/// Structured outcome of applying one Combat Stim auto-injector.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CombatStimOutcome {
    pub new_tu: f32,
    pub new_stun: i32,
    pub new_morale: i32,
    pub doses_used: u8,
    pub toxicity_applied: bool,
}

/// Applies one Combat Stim dose, returning `(new_tu, new_stun, new_morale, new_doses)`.
/// Rejects if `doses_used_this_battle >= 3` or `cur_tu < 10.0`.
pub fn apply_combat_stim(
    cur_tu: f32,
    max_tu: f32,
    cur_stun: i32,
    cur_morale: i32,
    doses_used_this_battle: u8,
) -> Result<(f32, i32, i32, u8), &'static str> {
    if doses_used_this_battle >= COMBAT_STIM_MAX_DOSES {
        return Err("combat stim limit reached for this battle");
    }
    if cur_tu < COMBAT_STIM_TU_COST {
        return Err("not enough TU to inject combat stim");
    }
    let new_tu = (cur_tu + COMBAT_STIM_NET_TU).clamp(0.0, max_tu.max(0.0));
    let mut new_stun = (cur_stun - COMBAT_STIM_STUN_CLEAR).max(0);
    if doses_used_this_battle >= 2 {
        new_stun += COMBAT_STIM_OVERDOSE_STUN;
    }
    let new_morale = (cur_morale + COMBAT_STIM_MORALE_GAIN).clamp(0, 100);
    Ok((new_tu, new_stun, new_morale, doses_used_this_battle + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combat_stim_restores_tu_clears_stun_and_enforces_toxicity_cap() {
        let (tu, stun, morale, doses) = apply_combat_stim(20.0, 50.0, 30, 60, 0).unwrap();
        assert_eq!((tu, stun, morale, doses), (36.0, 6, 72, 1));
        let (tu2, stun2, morale2, doses2) = apply_combat_stim(45.0, 50.0, 6, 95, 2).unwrap();
        assert_eq!((tu2, stun2, morale2, doses2), (50.0, 6, 100, 3));
        assert!(apply_combat_stim(20.0, 50.0, 0, 50, 3).is_err());
        assert!(apply_combat_stim(9.0, 50.0, 0, 50, 0).is_err());
    }

    #[test]
    fn refugee_unfed_penalty_scales_and_caps() {
        assert_eq!(refugee_unfed_morale_penalty(0), 0);
        assert_eq!(refugee_unfed_morale_penalty(2), 12);
        assert_eq!(refugee_unfed_morale_penalty(9), 24);
    }

    #[test]
    fn refugee_rations_auto_butcher_gorger_corpse() {
        let data = crate::data::GameData::load();
        let mut dice = crate::dice::Dice::from_seed(42);
        let mut next_id = 1;
        let mut s = crate::make_soldier_with_dice(&mut dice, &mut next_id, &data);
        s.history.species = Species::Tender;
        let mut base = Base::new("HEARTH".into(), 40.0, -100.0, false);
        base.gorger_meat = 0;
        base.add_item("GORGER CORPSE", 1);
        let mut bases = vec![base];
        let mut soldiers = vec![s];

        let sum = step_daily_refugee_rations(&mut bases, &mut soldiers, true);
        assert_eq!(sum.refugees_fed, 1);
        assert_eq!(sum.corpses_butchered, 1);
        assert_eq!(bases[0].gorger_meat, 5);
        assert_eq!(soldiers[0].unfed_days, 0);
    }
}
