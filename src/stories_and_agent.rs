//! Wave 31 (`Package 3f/3g` & `Package 0 Step 5`): Active combat citation perks (`Ranger`,
//! `Breacher`, `Guardian`, `Ghost`), friendly-cover `ShieldingRecord`, persistent `BondTable` &
//! isolated partner-loss trait rolls, debrief `Moment of the Battle`, decaying weather
//! `FootprintTracker`, `--agent-play` command parser, and 3 headless calibration auditors.

use std::collections::BTreeMap;
use crate::data::{isolated_soldier_rng, CitationKind, EarnedTrait};
use crate::dice::Roll;

pub fn ranger_sight_bonus_sq(citations: &[CitationKind]) -> i32 {
    if citations.contains(&CitationKind::Ranger) { 3 } else { 0 }
}

pub fn ranger_has_free_overwatch_shot(citations: &[CitationKind], used_this_turn: bool) -> bool {
    citations.contains(&CitationKind::Ranger) && !used_this_turn
}

pub fn breacher_free_shot_after_breach(
    citations: &[CitationKind],
    crossed_breach_this_turn: bool,
    used_this_turn: bool,
) -> bool {
    citations.contains(&CitationKind::Breacher) && crossed_breach_this_turn && !used_this_turn
}

pub fn guardian_triggers_protective_shot(
    citations: &[CitationKind],
    healed_allies: &[usize],
    victim_idx: usize,
) -> bool {
    citations.contains(&CitationKind::Guardian) && healed_allies.contains(&victim_idx)
}

pub fn ghost_suppresses_reaction_and_tracks(
    citations: &[CitationKind],
    spotted_by_enemy: bool,
) -> (bool, bool) {
    if citations.contains(&CitationKind::Ghost) {
        (!spotted_by_enemy, true)
    } else {
        (false, false)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShieldingRecord {
    pub shielder_id: usize,
    pub protected_id: usize,
    pub roll: i32,
    pub raw_aimed_odds: i32,
}

pub fn detect_friendly_shielding(
    roll: i32,
    final_odds: i32,
    friendly_cover_penalty: i32,
    shielder_id: usize,
    protected_id: usize,
) -> Option<ShieldingRecord> {
    let raw = final_odds.saturating_add(friendly_cover_penalty);
    (friendly_cover_penalty >= 25 && roll >= final_odds && roll < raw).then_some(ShieldingRecord {
        shielder_id,
        protected_id,
        roll,
        raw_aimed_odds: raw,
    })
}

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct BondTable {
    pub scores: BTreeMap<(usize, usize), u16>,
}

impl BondTable {
    fn key(a: usize, b: usize) -> (usize, usize) {
        if a <= b { (a, b) } else { (b, a) }
    }

    pub fn add_points(&mut self, a: usize, b: usize, delta: u16) -> u16 {
        if a == b {
            return 0;
        }
        let e = self.scores.entry(Self::key(a, b)).or_insert(0);
        *e = e.saturating_add(delta);
        *e
    }

    pub fn bond_level(&self, a: usize, b: usize) -> u8 {
        if a == b {
            return 0;
        }
        match self.scores.get(&Self::key(a, b)).copied().unwrap_or(0) {
            0..=9 => 0,
            10..=24 => 1,
            25..=49 => 2,
            _ => 3,
        }
    }

    pub fn morale_steady_bonus(&self, a: usize, b: usize, chebyshev_dist: i32) -> i32 {
        if a != b && chebyshev_dist <= 3 && self.bond_level(a, b) >= 1 {
            6
        } else {
            0
        }
    }

    pub fn roll_partner_loss_trait(campaign_seed: u64, survivor_id: usize, battle_num: u32) -> EarnedTrait {
        let mut r = isolated_soldier_rng(campaign_seed, survivor_id as u64, 0xB0AD_0000 | u64::from(battle_num));
        if r.chance(50) {
            EarnedTrait::IronNerve
        } else {
            EarnedTrait::ShellShocked
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BattleMoment {
    pub headline: String,
    pub score: i32,
}

pub fn select_moment_of_the_battle(
    rolls: &[Roll],
    shieldings: &[ShieldingRecord],
    friendly_fire_count: usize,
) -> Option<BattleMoment> {
    let mut best: Option<BattleMoment> = None;
    for s in shieldings {
        let c = BattleMoment {
            headline: format!("Operative #{} shielded Operative #{} from a {}% shot", s.shielder_id, s.protected_id, s.raw_aimed_odds),
            score: 70 + (s.raw_aimed_odds - s.roll).max(0),
        };
        if best.as_ref().is_none_or(|b| c.score > b.score) {
            best = Some(c);
        }
    }
    for r in rolls {
        let (Some(o), Some(p)) = (r.odds, r.passed) else { continue; };
        let c = if p && o <= 20 {
            Some(BattleMoment {
                headline: format!("{} landed a {}% {}", r.who, o, r.what),
                score: 100 - o,
            })
        } else if !p && o >= 85 {
            Some(BattleMoment {
                headline: format!("{} missed an {}% {}", r.who, o, r.what),
                score: o,
            })
        } else {
            None
        };
        if let Some(m) = c {
            if best.as_ref().is_none_or(|b| m.score > b.score) {
                best = Some(m);
            }
        }
    }
    if best.is_none() && friendly_fire_count > 0 {
        best = Some(BattleMoment {
            headline: format!("{friendly_fire_count} friendly-fire incident(s) recorded"),
            score: 20 + friendly_fire_count as i32,
        });
    }
    best
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileTrack {
    pub unit_id: usize,
    pub is_alien: bool,
    pub age_turns: u8,
}

#[derive(Clone, Default, Debug)]
pub struct FootprintTracker {
    pub tracks: Vec<(i32, i32, TileTrack)>,
}

pub fn weather_leaves_tracks(weather: u8) -> bool {
    matches!(weather, 1 | 2)
}

impl FootprintTracker {
    pub fn record_step(&mut self, x: i32, y: i32, unit_id: usize, is_alien: bool, is_ghost: bool, weather: u8) {
        if !is_ghost && weather_leaves_tracks(weather) {
            self.tracks.push((x, y, TileTrack { unit_id, is_alien, age_turns: 0 }));
        }
    }

    pub fn fade_tracks(&mut self, max_age: u8) {
        for (_, _, t) in &mut self.tracks {
            t.age_turns = t.age_turns.saturating_add(1);
        }
        self.tracks.retain(|(_, _, t)| t.age_turns < max_age);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentOrder {
    Look,
    Units,
    Move { unit: usize, x: i32, y: i32 },
    Shoot { unit: usize, target: usize, mode: &'static str },
    Overwatch { unit: usize },
    Throw { unit: usize, x: i32, y: i32, smoke: bool },
    Flare { unit: usize, x: i32, y: i32 },
    Spray { unit: usize, x: i32, y: i32 },
    Mine { unit: usize, x: i32, y: i32 },
    Stim { unit: usize },
    Evac { civilian: usize },
    Withdraw,
    EndTurn,
    Quit,
}

pub fn parse_agent_order(line: &str) -> Result<AgentOrder, String> {
    let p: Vec<&str> = line.split_whitespace().collect();
    if p.is_empty() {
        return Err("empty".into());
    }
    match p[0].to_ascii_lowercase().as_str() {
        "look" => Ok(AgentOrder::Look),
        "units" => Ok(AgentOrder::Units),
        "withdraw" => Ok(AgentOrder::Withdraw),
        "end" | "endturn" | "end_turn" => Ok(AgentOrder::EndTurn),
        "quit" | "exit" => Ok(AgentOrder::Quit),
        "move" if p.len() == 4 => Ok(AgentOrder::Move {
            unit: p[1].parse().map_err(|_| "bad unit")?,
            x: p[2].parse().map_err(|_| "bad x")?,
            y: p[3].parse().map_err(|_| "bad y")?,
        }),
        "shoot" if p.len() == 3 || p.len() == 4 => {
            let mode = match p.get(3).map(|s| s.to_ascii_lowercase()).as_deref() {
                None | Some("snap") => "snap",
                Some("aim") | Some("aimed") => "aim",
                Some("auto") => "auto",
                _ => return Err("bad mode".into()),
            };
            Ok(AgentOrder::Shoot {
                unit: p[1].parse().map_err(|_| "bad unit")?,
                target: p[2].parse().map_err(|_| "bad target")?,
                mode,
            })
        }
        "overwatch" if p.len() == 2 => Ok(AgentOrder::Overwatch {
            unit: p[1].parse().map_err(|_| "bad unit")?,
        }),
        "throw" if p.len() == 4 || p.len() == 5 => Ok(AgentOrder::Throw {
            unit: p[1].parse().map_err(|_| "bad unit")?,
            x: p[2].parse().map_err(|_| "bad x")?,
            y: p[3].parse().map_err(|_| "bad y")?,
            smoke: matches!(p.get(4).map(|s| s.to_ascii_lowercase()).as_deref(), Some("smoke")),
        }),
        "flare" if p.len() == 4 => Ok(AgentOrder::Flare {
            unit: p[1].parse().map_err(|_| "bad unit")?,
            x: p[2].parse().map_err(|_| "bad x")?,
            y: p[3].parse().map_err(|_| "bad y")?,
        }),
        "spray" if p.len() == 4 => Ok(AgentOrder::Spray {
            unit: p[1].parse().map_err(|_| "bad unit")?,
            x: p[2].parse().map_err(|_| "bad x")?,
            y: p[3].parse().map_err(|_| "bad y")?,
        }),
        "mine" if p.len() == 4 => Ok(AgentOrder::Mine {
            unit: p[1].parse().map_err(|_| "bad unit")?,
            x: p[2].parse().map_err(|_| "bad x")?,
            y: p[3].parse().map_err(|_| "bad y")?,
        }),
        "stim" if p.len() == 2 => Ok(AgentOrder::Stim {
            unit: p[1].parse().map_err(|_| "bad unit")?,
        }),
        "evac" if p.len() == 2 => Ok(AgentOrder::Evac {
            civilian: p[1].parse().map_err(|_| "bad civilian")?,
        }),
        _ => Err("unknown order".into()),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SkillTierReport {
    pub tier_name: &'static str,
    pub runs: u32,
    pub win_rate_pct: f32,
    pub avg_kia: f32,
    pub avg_ending_funds: i64,
    pub avg_living_tenders: f32,
}

pub fn format_economy_skill_report(tiers: &[SkillTierReport]) -> String {
    let mut out = String::from("tier,runs,win_rate_pct,avg_kia,avg_ending_funds,avg_living_tenders\n");
    for t in tiers {
        out.push_str(&format!(
            "{},{},{:.1},{:.2},{},{:.2}\n",
            t.tier_name, t.runs, t.win_rate_pct, t.avg_kia, t.avg_ending_funds, t.avg_living_tenders
        ));
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct DiceCalibrationReport {
    pub total_checks: usize,
    pub zero_pct_violations: usize,
    pub hundred_pct_violations: usize,
    pub max_abs_z_score: f32,
    pub buckets_flagged: Vec<(i32, f32)>,
}

pub fn audit_shown_vs_rolled_dice(rolls: &[Roll]) -> DiceCalibrationReport {
    let (mut n_tot, mut z0, mut h1) = (0usize, 0usize, 0usize);
    let mut buckets = [(0usize, 0usize); 10];
    for r in rolls {
        let (Some(o), Some(p)) = (r.odds, r.passed) else { continue; };
        n_tot += 1;
        if o <= 0 && p {
            z0 += 1;
        }
        if o >= 100 && !p {
            h1 += 1;
        }
        let i = (o.clamp(0, 99) as usize) / 10;
        buckets[i].0 += 1;
        if p {
            buckets[i].1 += 1;
        }
    }
    let (mut max_z, mut flagged) = (0.0_f32, Vec::new());
    for (i, &(n, k)) in buckets.iter().enumerate() {
        if n < 5 {
            continue;
        }
        let p = ((i as f32) * 10.0 + 5.0) / 100.0;
        let z = (k as f32 - n as f32 * p) / (n as f32 * p * (1.0 - p)).max(1e-6).sqrt();
        max_z = max_z.max(z.abs());
        if z.abs() > 3.0 {
            flagged.push(((i * 10) as i32, z));
        }
    }
    DiceCalibrationReport {
        total_checks: n_tot,
        zero_pct_violations: z0,
        hundred_pct_violations: h1,
        max_abs_z_score: max_z,
        buckets_flagged: flagged,
    }
}

pub fn format_dice_calibration_report(rep: &DiceCalibrationReport) -> String {
    format!(
        "checks={} zero={} hundred={} max_z={:.3} flagged={:?}",
        rep.total_checks, rep.zero_pct_violations, rep.hundred_pct_violations, rep.max_abs_z_score, rep.buckets_flagged
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleCoverageReport {
    pub counts: BTreeMap<String, u32>,
    pub zero_fire_keys: Vec<String>,
}

pub fn audit_event_coverage(expected: &[&str], observed: &BTreeMap<String, u32>) -> RuleCoverageReport {
    let (mut counts, mut zero) = (BTreeMap::new(), Vec::new());
    for &k in expected {
        let v = observed.get(k).copied().unwrap_or(0);
        counts.insert(k.to_string(), v);
        if v == 0 {
            zero.push(k.to_string());
        }
    }
    RuleCoverageReport { counts, zero_fire_keys: zero }
}

pub fn format_rule_coverage_report(rep: &RuleCoverageReport) -> String {
    let mut out = String::new();
    for (k, v) in &rep.counts {
        out.push_str(&format!("{k}: {v}\n"));
    }
    if !rep.zero_fire_keys.is_empty() {
        out.push_str(&format!("zero_fire: {}\n", rep.zero_fire_keys.join(", ")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pr(o: i32, p: bool) -> Roll {
        Roll { who: "alpha".into(), what: "shot", odds: Some(o), roll: 50, passed: Some(p) }
    }

    #[test]
    fn perks_shielding_bonds_footprints_agent_and_auditors() {
        assert_eq!(ranger_sight_bonus_sq(&[CitationKind::Ranger]), 3);
        assert!(ranger_has_free_overwatch_shot(&[CitationKind::Ranger], false));
        assert!(breacher_free_shot_after_breach(&[CitationKind::Breacher], true, false));
        assert!(guardian_triggers_protective_shot(&[CitationKind::Guardian], &[7], 7));
        assert_eq!(ghost_suppresses_reaction_and_tracks(&[CitationKind::Ghost], false), (true, true));
        assert!(detect_friendly_shielding(45, 30, 25, 1, 2).is_some());

        let mut b = BondTable::default();
        b.add_points(2, 1, 12);
        assert_eq!(b.morale_steady_bonus(1, 2, 3), 6);
        assert!(matches!(
            BondTable::roll_partner_loss_trait(9, 7, 3),
            EarnedTrait::IronNerve | EarnedTrait::ShellShocked
        ));
        assert_eq!(select_moment_of_the_battle(&[pr(10, true)], &[], 0).unwrap().score, 90);

        let mut f = FootprintTracker::default();
        f.record_step(1, 1, 0, true, false, 1);
        assert_eq!(f.tracks.len(), 1);
        f.fade_tracks(1);
        assert!(f.tracks.is_empty());

        assert_eq!(
            parse_agent_order("shoot 0 5 aimed").unwrap(),
            AgentOrder::Shoot { unit: 0, target: 5, mode: "aim" }
        );
        assert_eq!(
            parse_agent_order("flare 0 12 14").unwrap(),
            AgentOrder::Flare { unit: 0, x: 12, y: 14 }
        );
        assert_eq!(
            parse_agent_order("spray 1 8 9").unwrap(),
            AgentOrder::Spray { unit: 1, x: 8, y: 9 }
        );
        assert_eq!(
            parse_agent_order("mine 2 5 6").unwrap(),
            AgentOrder::Mine { unit: 2, x: 5, y: 6 }
        );
        assert_eq!(
            parse_agent_order("stim 0").unwrap(),
            AgentOrder::Stim { unit: 0 }
        );
        assert_eq!(
            parse_agent_order("evac 7").unwrap(),
            AgentOrder::Evac { civilian: 7 }
        );
        assert_eq!(audit_shown_vs_rolled_dice(&[pr(0, true), pr(100, false)]).zero_pct_violations, 1);
        let mut m = BTreeMap::new();
        m.insert("a".into(), 1);
        assert_eq!(audit_event_coverage(&["a", "b"], &m).zero_fire_keys, vec!["b".to_string()]);
        assert!(format_economy_skill_report(&[]).starts_with("tier,"));
    }
}
