//! Window-free headless tactical test bench (`--bench`).
//!
//! Runs full tactical battles using the exact same `GameData`, `Dice`, and
//! Slice 1–5 `Battle` rule methods as the windowed game, without opening an
//! X11/OpenGL window or loading fonts, textures, or audio.
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use crate::data::{Cat, GameData, LostKind, Month, Soldier, tu_cost};
use crate::debrief_ui::parse_seed_input;
use crate::dice::{Dice, Roll};
use crate::tactical::{
    AiStep, Battle, CoverKind, ExplosionEvent, GroundShotEvent, HitVia, IncidentKind, MoveEvent, ObstacleChange,
    PanicKind, Phase, RADAR_SCAN_RADIUS, RADAR_SCAN_TU, ReachAction, ReachEvent, RoundOutcome, SHOTGUN_PELLETS,
    ShotEvent, ShotMode, Side, Struck, TH, TW, ThrowEvent, TurnEvent,
};
use crate::{MissionSpec, make_soldier_with_dice, roll_alien_with_dice};

pub const DEFAULT_BENCH_BATTLES: usize = 20;
pub const DEFAULT_BENCH_SEED: u64 = 0x5EED_2027;
pub const DEFAULT_BENCH_MAX_TURNS: u32 = 40;
const BENCH_FX_SEED: u64 = 0xBEEF_CAFE_2027_0001;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BenchConfig {
    pub battles: usize,
    pub seed: u64,
    pub tier: Option<u32>,
    pub underwater: bool,
    pub max_turns: u32,
    pub out_path: Option<String>,
    pub skill: BenchSkill,
    /// Deploys the squad with no strengths, fears or earned traits. No flag sets it: it lets a test
    /// hold the plain rules to the numbers they gave before traits had any effect.
    pub plain_soldiers: bool,
}

/// Who plays the squad. `Legacy` is the policy the baseline was made with and the default;
/// the other three follow `SkillKnobs`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BenchSkill {
    #[default]
    Legacy,
    Careless,
    Average,
    Careful,
}

impl BenchSkill {
    pub const fn as_str(self) -> &'static str {
        match self {
            BenchSkill::Legacy => "legacy",
            BenchSkill::Careless => "careless",
            BenchSkill::Average => "average",
            BenchSkill::Careful => "careful",
        }
    }

    fn knobs(self) -> Option<&'static SkillKnobs> {
        match self {
            BenchSkill::Legacy => None,
            BenchSkill::Careless => Some(&CARELESS),
            BenchSkill::Average => Some(&AVERAGE),
            BenchSkill::Careful => Some(&CAREFUL),
        }
    }
}

/// Which reports `--bench-report` asked for. They change only what is printed and written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BenchSections {
    pub summary: bool,
    pub calibration: bool,
    pub coverage: bool,
}

impl Default for BenchSections {
    fn default() -> Self {
        Self { summary: true, calibration: false, coverage: false }
    }
}

fn parse_sections(list: &str) -> Result<BenchSections, String> {
    let mut s = BenchSections { summary: false, calibration: false, coverage: false };
    for word in list.split(',') {
        match word {
            "summary" => s.summary = true,
            "calibration" => s.calibration = true,
            "coverage" => s.coverage = true,
            "all" => s = BenchSections { summary: true, calibration: true, coverage: true },
            _ => {
                return Err(format!(
                    "--bench-report expects summary, calibration, coverage or all, got '{}'",
                    word
                ));
            }
        }
    }
    Ok(s)
}

impl Default for BenchConfig {
    fn default() -> Self {
        Self {
            battles: DEFAULT_BENCH_BATTLES,
            seed: DEFAULT_BENCH_SEED,
            tier: None,
            underwater: false,
            max_turns: DEFAULT_BENCH_MAX_TURNS,
            out_path: None,
            skill: BenchSkill::Legacy,
            plain_soldiers: false,
        }
    }
}

/// Every event the rules can produce that the bench can see, in report order.
pub const COVERAGE_EVENTS: [&str; 85] = [
    // Weapons fire
    "aimed shot hit",
    "aimed shot missed",
    "shotgun blast",
    "cover hit on scenery",
    "cover hit on a friend",
    "stray round",
    "stray through smoke",
    "stray hit a unit",
    "stray struck scenery",
    "stray stopped by high ground",
    "miss with no stray",
    "stray kill",
    "friendly-fire incident",
    "friendly-harm morale loss",
    "wound inflicted",
    "stun damage dealt",
    "unit killed by a hit",
    "unit knocked out by a hit",
    "scenery damaged",
    "scenery crumbled",
    "scenery destroyed",
    "unbreakable scenery struck",
    "reaction shot",
    "move stopped early",
    "melee hit",
    "melee missed",
    // Thrown and launched
    "grenade thrown",
    "smoke thrown",
    "throw on target",
    "throw scattered",
    "ground shot",
    "ground shot scattered",
    "explosion",
    "blast raised smoke",
    "blast started fire",
    // Turn start
    "mind control ended",
    "wound bled",
    "fire burned",
    "morale recovered",
    "death at turn start",
    "choke stun",
    "choke knockout",
    "panic held off",
    "panic: freeze",
    "panic: flee",
    "panic: berserk",
    "ran to the fallen",
    "strength revealed",
    "revealed: BRAVE",
    "revealed: COLD",
    "revealed: EMPATH",
    "revealed: PROTECTIVE",
    "revealed: RECKLESS",
    "revealed: STEADY",
    "revealed: SUPERSTITIOUS",
    "revealed: LONER",
    "fear revealed",
    // Reach
    "Reach read",
    "Reach rout passed",
    "Reach rout failed",
    "Reach take passed",
    "Reach take failed",
    // Creatures
    "alien chose a grenade",
    "alien chose to move closer",
    "alien chose to fire",
    "Bloat burst",
    "Kite mark",
    "Kite daze",
    "Lash indirect shot",
    "Gorger eruption",
    "radar reveal",
    "magma blast",
    "corpse eaten",
    "spike broken",
    "Cinder born",
    "Cinder grown",
    "wild turn",
    // Soldiers and battle end
    "soldier killed",
    "soldier lost: left behind",
    "soldier lost: taken",
    "soldier lost: abducted",
    "enemy captured alive",
    "withdraw",
    "battle won",
    "battle lost",
];

/// How often each of `COVERAGE_EVENTS` happened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Coverage(pub [u32; COVERAGE_EVENTS.len()]);

impl Default for Coverage {
    fn default() -> Self {
        Self([0; COVERAGE_EVENTS.len()])
    }
}

impl Coverage {
    fn add(&mut self, name: &str, n: u32) {
        let i = COVERAGE_EVENTS.iter().position(|e| *e == name).expect("unknown coverage event name");
        self.0[i] += n;
    }

    fn hit(&mut self, name: &str) {
        self.add(name, 1);
    }

    fn merge(&mut self, other: &Coverage) {
        for (a, b) in self.0.iter_mut().zip(other.0.iter()) {
            *a += b;
        }
    }
}

/// Shown against rolled for one roll label and one band of ten points of shown odds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OddsBucket {
    pub tries: u32,
    pub passes: u32,
    /// Sum of the shown odds, out of 100 each.
    pub odds_sum: i64,
    /// Sum of p * (1 - p).
    pub variance: f64,
    /// Rolls shown as 100 that failed, or shown as 0 that passed.
    pub impossible: u32,
}

impl OddsBucket {
    pub fn expected(&self) -> f64 {
        self.odds_sum as f64 / 100.0
    }

    /// Standard deviations between the passes seen and expected. 0 when no pass or fail was possible.
    pub fn z(&self) -> f64 {
        if self.variance > 0.0 {
            (self.passes as f64 - self.expected()) / self.variance.sqrt()
        } else {
            0.0
        }
    }

    pub fn flagged(&self) -> bool {
        self.impossible > 0 || (self.tries >= CALIBRATION_MIN_TRIES && self.z().abs() > CALIBRATION_MAX_Z)
    }
}

pub const CALIBRATION_MIN_TRIES: u32 = 30;
pub const CALIBRATION_MAX_Z: f64 = 3.0;

/// Percent checks, bucketed by (label, band), plus the labels that carry no odds and their counts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Calibration {
    pub buckets: BTreeMap<(&'static str, i32), OddsBucket>,
    pub left_out: BTreeMap<&'static str, u32>,
}

impl Calibration {
    pub fn add_rolls(&mut self, rolls: &[Roll]) {
        for r in rolls {
            let (Some(odds), Some(passed)) = (r.odds, r.passed) else {
                *self.left_out.entry(r.what).or_default() += 1;
                continue;
            };
            let shown = odds.clamp(0, 100);
            let b = self.buckets.entry((r.what, shown / 10 * 10)).or_default();
            let p = shown as f64 / 100.0;
            b.tries += 1;
            b.passes += u32::from(passed);
            b.odds_sum += shown as i64;
            b.variance += p * (1.0 - p);
            if (shown == 100 && !passed) || (shown == 0 && passed) {
                b.impossible += 1;
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BenchOutcomeKind {
    HearthWin,
    HearthLoss,
    Timeout,
}

impl BenchOutcomeKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            BenchOutcomeKind::HearthWin => "hearth_win",
            BenchOutcomeKind::HearthLoss => "hearth_loss",
            BenchOutcomeKind::Timeout => "timeout",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SingleBattleSummary {
    pub battle_number: u32,
    pub tier: u32,
    pub underwater: bool,
    pub outcome: BenchOutcomeKind,
    pub turns: u32,
    pub shots_fired: u32,
    pub aimed_hits: u32,
    pub cover_hits_friend: u32,
    pub cover_hits_scenery: u32,
    pub stray_rounds: u32,
    pub stray_unit_hits: u32,
    pub friendly_fire_incidents: u32,
    pub stray_kill_incidents: u32,
    pub overwatch_reaction_shots: u32,
    pub hearth_deployed: u32,
    pub hearth_kia: u32,
    pub hearth_lost_alive: u32,
    pub hearth_unconscious: u32,
    pub hearth_wounded: u32,
    pub aliens_deployed: u32,
    pub cinders_spawned: u32,
    pub aliens_killed: u32,
    pub aliens_stunned_captured: u32,
    pub wild_remaining: u32,
    pub aliens_remaining: u32,
    pub wild_turns: u32,
    pub bloat_bursts: u32,
    pub choke_stuns: u32,
    pub maul_spikes_broken: u32,
    pub corpses_eaten: u32,
    pub radar_reveals: u32,
    pub panics: u32,
    pub spine_or_nacre_recovered: i32,
    pub glow_or_brine_recovered: i32,
    pub slag_recovered: i32,
    pub gorger_meat_recovered: i32,
    pub glow_pools_collected: u32,
    pub logged_rolls: usize,
    pub coverage: Coverage,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BenchReport {
    pub seed: u64,
    pub underwater: bool,
    pub tier: Option<u32>,
    pub max_turns: u32,
    pub skill: BenchSkill,
    pub battles_run: usize,
    pub hearth_wins: u32,
    pub hearth_losses: u32,
    pub timeouts: u32,
    pub total_turns: u32,
    pub mean_turns: f64,
    pub shots_fired: u32,
    pub aimed_hits: u32,
    pub hit_rate_pct: f64,
    pub cover_hits_friend: u32,
    pub cover_hits_scenery: u32,
    pub stray_rounds: u32,
    pub stray_unit_hits: u32,
    pub friendly_fire_incidents: u32,
    pub stray_kill_incidents: u32,
    pub overwatch_reaction_shots: u32,
    pub hearth_kia: u32,
    pub hearth_lost_alive: u32,
    pub hearth_unconscious: u32,
    pub hearth_wounded: u32,
    pub cinders_spawned: u32,
    pub aliens_killed: u32,
    pub aliens_stunned_captured: u32,
    pub wild_remaining: u32,
    pub wild_turns: u32,
    pub bloat_bursts: u32,
    pub choke_stuns: u32,
    pub maul_spikes_broken: u32,
    pub corpses_eaten: u32,
    pub radar_reveals: u32,
    pub panics: u32,
    pub spine_or_nacre_recovered: i32,
    pub glow_or_brine_recovered: i32,
    pub slag_recovered: i32,
    pub gorger_meat_recovered: i32,
    pub glow_pools_collected: u32,
    pub total_logged_rolls: usize,
    pub battles: Vec<SingleBattleSummary>,
    pub calibration: Calibration,
    pub coverage: Coverage,
}

/// Parses command-line arguments to detect `--bench` mode before any window opens.
/// Returns `Ok(None)` when `--bench` is not requested, `Ok(Some(cfg))` when valid,
/// or `Err(reason)` on malformed `--bench*` arguments.
pub fn parse_bench_args(args: &[String]) -> Result<Option<BenchConfig>, String> {
    let has_bench = args.iter().skip(1).any(|a| a == "--bench");
    let has_bench_sub = args
        .iter()
        .skip(1)
        .any(|a| a.starts_with("--bench-") && a != "--bench");
    if !has_bench {
        if has_bench_sub {
            return Err("--bench-* options require --bench".to_string());
        }
        return Ok(None);
    }

    let mut cfg = BenchConfig::default();
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--bench" => {
                if let Some(next) = args.get(i + 1) {
                    if !next.starts_with("--") {
                        let n = next
                            .parse::<usize>()
                            .map_err(|_| format!("--bench expects a battle count, got '{}'", next))?;
                        if n == 0 {
                            return Err("--bench battle count must be at least 1".to_string());
                        }
                        cfg.battles = n;
                        i += 2;
                        continue;
                    }
                }
                cfg.battles = DEFAULT_BENCH_BATTLES;
                i += 1;
            }
            "--seed" => {
                let Some(val) = args.get(i + 1) else {
                    return Err("--seed requires a numeric seed value".to_string());
                };
                let parsed = parse_seed_input(val)
                    .ok_or_else(|| format!("--seed expects decimal or 0x hex u64, got '{}'", val))?;
                cfg.seed = parsed;
                i += 2;
            }
            "--bench-tier" => {
                let Some(val) = args.get(i + 1) else {
                    return Err("--bench-tier requires a tier in 1..=6".to_string());
                };
                let tier = val
                    .parse::<u32>()
                    .map_err(|_| format!("--bench-tier expects 1..=6, got '{}'", val))?;
                if !(1..=6).contains(&tier) {
                    return Err(format!("--bench-tier must be in 1..=6, got {}", tier));
                }
                cfg.tier = Some(tier);
                i += 2;
            }
            "--bench-sea" => {
                cfg.underwater = true;
                i += 1;
            }
            "--bench-max-turns" => {
                let Some(val) = args.get(i + 1) else {
                    return Err("--bench-max-turns requires a positive turn limit".to_string());
                };
                let mt = val
                    .parse::<u32>()
                    .map_err(|_| format!("--bench-max-turns expects a positive integer, got '{}'", val))?;
                if mt == 0 {
                    return Err("--bench-max-turns must be at least 1".to_string());
                }
                cfg.max_turns = mt;
                i += 2;
            }
            "--bench-out" => {
                let Some(val) = args.get(i + 1) else {
                    return Err("--bench-out requires an output JSON file path".to_string());
                };
                if val.is_empty() || val.starts_with("--") {
                    return Err("--bench-out requires an output JSON file path".to_string());
                }
                cfg.out_path = Some(val.clone());
                i += 2;
            }
            "--bench-skill" => {
                cfg.skill = match args.get(i + 1).map(String::as_str) {
                    Some("careless") => BenchSkill::Careless,
                    Some("average") => BenchSkill::Average,
                    Some("careful") => BenchSkill::Careful,
                    other => {
                        return Err(format!(
                            "--bench-skill expects careless, average or careful, got '{}'",
                            other.unwrap_or("nothing")
                        ));
                    }
                };
                i += 2;
            }
            "--bench-report" => {
                let Some(val) = args.get(i + 1) else {
                    return Err("--bench-report requires a list such as calibration,coverage".to_string());
                };
                parse_sections(val)?; // read again by `bench_sections`
                i += 2;
            }
            other if other.starts_with("--bench-") => {
                return Err(format!("unknown bench flag '{}'", other));
            }
            _ => {
                i += 1;
            }
        }
    }
    Ok(Some(cfg))
}

/// The reports the last `--bench-report` asks for; the summary alone without the flag.
/// `parse_bench_args` rejects a bad list first.
pub fn bench_sections(args: &[String]) -> BenchSections {
    args.iter()
        .rposition(|a| a == "--bench-report")
        .and_then(|i| args.get(i + 1))
        .and_then(|list| parse_sections(list).ok())
        .unwrap_or_default()
}

/// Entry hook called at the top of `fn main()` before `macroquad::Window::from_config`.
/// Returns `Some(exit_code)` if `--bench` handled the invocation, or `None` for normal windowed launch.
pub fn try_run_cli_from_env() -> Option<i32> {
    let args: Vec<String> = std::env::args().collect();
    match parse_bench_args(&args) {
        Ok(None) => None,
        Err(err) => {
            eprintln!("defending-earth --bench: {}", err);
            Some(2)
        }
        Ok(Some(cfg)) => {
            let report = run_bench(&cfg);
            let sections = bench_sections(&args);
            print!("{}", format_bench_output(&report, sections));
            if let Some(out_path) = &cfg.out_path {
                let json = bench_report_to_json_with(&report, sections);
                let p = Path::new(out_path);
                if let Some(parent) = p.parent() {
                    if !parent.as_os_str().is_empty() {
                        if let Err(e) = std::fs::create_dir_all(parent) {
                            eprintln!("defending-earth --bench: cannot create '{}': {}", parent.display(), e);
                            return Some(1);
                        }
                    }
                }
                if let Err(e) = std::fs::write(p, json) {
                    eprintln!("defending-earth --bench: cannot write '{}': {}", p.display(), e);
                    return Some(1);
                }
            }
            Some(0)
        }
    }
}

#[derive(Default)]
struct RoundEventCounter {
    cover_hits_friend: u32,
    cover_hits_scenery: u32,
    stray_rounds: u32,
    stray_unit_hits: u32,
    stray_unit_hit_events: u32,
    bloat_bursts: u32,
    choke_stuns: u32,
    maul_spikes_broken: u32,
    corpses_eaten: u32,
    radar_reveals: u32,
    wild_turns: u32,
    coverage: Coverage,
    /// Who landed each weapon hit; creature kinds are looked up when the battle ends.
    hit_by: Vec<usize>,
    /// Rounds that missed with no stray, melee included.
    no_stray_rounds: u32,
}

/// What a unit looked like just before an alien-side step, for events that leave no `AiStep` entry.
struct UnitBefore {
    buried: bool,
    marked: bool,
}

fn snapshot_units(b: &Battle) -> Vec<UnitBefore> {
    b.units
        .iter()
        .map(|u| UnitBefore { buried: u.status.buried, marked: u.status.marked_by_kite })
        .collect()
}

impl RoundEventCounter {
    fn observe_shots(&mut self, events: &[ShotEvent]) {
        for e in events {
            match *e {
                ShotEvent::Fired { rounds, .. } => {
                    if rounds == SHOTGUN_PELLETS {
                        self.coverage.hit("shotgun blast");
                    }
                }
                ShotEvent::Round { outcome, struck, .. } => match outcome {
                    RoundOutcome::Hit => {}
                    RoundOutcome::NoStray => self.no_stray_rounds += 1,
                    RoundOutcome::CoverHit { cover } => match cover.kind {
                        CoverKind::Friend(_) => {
                            self.cover_hits_friend += 1;
                            self.coverage.hit("cover hit on a friend");
                        }
                        CoverKind::Rock | CoverKind::Block | CoverKind::Crystal => {
                            self.cover_hits_scenery += 1;
                            self.coverage.hit("cover hit on scenery");
                        }
                        CoverKind::Smoke => {}
                    },
                    RoundOutcome::Stray { from_smoke, .. } => {
                        self.stray_rounds += 1;
                        self.coverage.hit("stray round");
                        if from_smoke {
                            self.coverage.hit("stray through smoke");
                        }
                        match struck {
                            Struck::Unit(_) => {
                                self.stray_unit_hits += 1;
                                self.coverage.hit("stray hit a unit");
                            }
                            Struck::Scenery { .. } => self.coverage.hit("stray struck scenery"),
                            Struck::Ground => self.coverage.hit("stray stopped by high ground"),
                            Struck::Nothing => {}
                        }
                    }
                },
                ShotEvent::UnitHit { by, via, stun, wound, damage, .. } => {
                    if via == HitVia::Stray {
                        self.stray_unit_hit_events += 1;
                    }
                    self.hit_by.push(by);
                    if stun && damage > 0 {
                        self.coverage.hit("stun damage dealt");
                    }
                    if wound > 0 {
                        self.coverage.hit("wound inflicted");
                    }
                }
                ShotEvent::SceneryHit { change, .. } => self.observe_scenery(change),
                ShotEvent::FriendlyMorale { .. } => self.coverage.hit("friendly-harm morale loss"),
                ShotEvent::Died { stunned, .. } => self.observe_death(stunned),
                ShotEvent::BloatBurst { .. } => {
                    self.bloat_bursts += 1;
                }
                ShotEvent::SpikeBroken { .. } => {
                    self.maul_spikes_broken += 1;
                }
                ShotEvent::Refused { .. } | ShotEvent::PassRoll { .. } | ShotEvent::CinderSpawned { .. } => {}
            }
        }
    }

    fn observe_scenery(&mut self, change: ObstacleChange) {
        self.coverage.hit(match change {
            ObstacleChange::Damaged => "scenery damaged",
            ObstacleChange::Crumbled => "scenery crumbled",
            ObstacleChange::Destroyed { .. } => "scenery destroyed",
            ObstacleChange::Unbreakable => "unbreakable scenery struck",
        });
    }

    fn observe_death(&mut self, stunned: bool) {
        self.coverage.hit(if stunned { "unit knocked out by a hit" } else { "unit killed by a hit" });
    }

    fn observe_moves(&mut self, events: &[MoveEvent]) {
        for e in events {
            match e {
                MoveEvent::ReactionShot { events: sev, .. } => {
                    self.coverage.hit("reaction shot");
                    self.observe_shots(sev);
                }
                MoveEvent::Stopped { .. } => self.coverage.hit("move stopped early"),
                MoveEvent::Step { .. } => {}
            }
        }
    }

    fn observe_panic(&mut self, kind: PanicKind) {
        self.coverage.hit(match kind {
            PanicKind::Freeze => "panic: freeze",
            PanicKind::Flee => "panic: flee",
            PanicKind::Berserk => "panic: berserk",
        });
    }

    fn observe_turn_events(&mut self, events: &[TurnEvent]) {
        for e in events {
            match *e {
                TurnEvent::MindControlEnded { .. } => self.coverage.hit("mind control ended"),
                TurnEvent::WoundBled { .. } => self.coverage.hit("wound bled"),
                TurnEvent::FireBurned { .. } => self.coverage.hit("fire burned"),
                TurnEvent::MoraleRecovered { .. } => self.coverage.hit("morale recovered"),
                TurnEvent::Died { .. } => self.coverage.hit("death at turn start"),
                TurnEvent::Choked { knocked_out, .. } => {
                    self.choke_stuns += 1;
                    self.coverage.hit("choke stun");
                    if knocked_out {
                        self.coverage.hit("choke knockout");
                    }
                }
                TurnEvent::Panicked { kind, .. } => self.observe_panic(kind),
                TurnEvent::RanToFallen { ref moves, .. } => {
                    self.coverage.hit("ran to the fallen");
                    self.observe_moves(moves);
                }
                TurnEvent::StrengthRevealed { strength, .. } => {
                    self.coverage.hit("strength revealed");
                    self.coverage.hit(&format!("revealed: {}", strength.name()));
                }
                TurnEvent::FearRevealed { .. } => self.coverage.hit("fear revealed"),
            }
        }
    }

    fn observe_reaches(&mut self, events: &[ReachEvent]) {
        for e in events {
            match *e {
                ReachEvent::Refused { .. } => {}
                ReachEvent::Read { .. } => self.coverage.hit("Reach read"),
                ReachEvent::Rout { succeeded, panic, .. } => {
                    self.coverage.hit(if succeeded { "Reach rout passed" } else { "Reach rout failed" });
                    if let Some(kind) = panic {
                        self.observe_panic(kind);
                    }
                }
                ReachEvent::Take { succeeded, .. } => {
                    self.coverage.hit(if succeeded { "Reach take passed" } else { "Reach take failed" });
                }
            }
        }
    }

    fn observe_throws(&mut self, events: &[ThrowEvent]) {
        for e in events {
            if let ThrowEvent::Thrown { smoke, hit, explosion, .. } = e {
                self.coverage.hit(if *smoke { "smoke thrown" } else { "grenade thrown" });
                self.coverage.hit(if *hit { "throw on target" } else { "throw scattered" });
                self.observe_explosions(explosion);
            }
        }
    }

    fn observe_ground_shots(&mut self, events: &[GroundShotEvent]) {
        for e in events {
            if let GroundShotEvent::Fired { scatter_angle, explosion, .. } = e {
                self.coverage.hit("ground shot");
                if scatter_angle.is_some() {
                    self.coverage.hit("ground shot scattered");
                }
                self.observe_explosions(explosion);
            }
        }
    }

    fn observe_explosions(&mut self, events: &[ExplosionEvent]) {
        for e in events {
            match *e {
                ExplosionEvent::Detonated { .. } => self.coverage.hit("explosion"),
                ExplosionEvent::SceneryHit { change, .. } => self.observe_scenery(change),
                ExplosionEvent::TileCloud { smoke_added, fire_added, .. } => {
                    if smoke_added > 0 {
                        self.coverage.hit("blast raised smoke");
                    }
                    if fire_added > 0 {
                        self.coverage.hit("blast started fire");
                    }
                }
                ExplosionEvent::UnitHit { stun, damage, .. } => {
                    if stun && damage > 0 {
                        self.coverage.hit("stun damage dealt");
                    }
                }
                ExplosionEvent::FriendlyMorale { .. } => self.coverage.hit("friendly-harm morale loss"),
                ExplosionEvent::UnitDied { stunned, .. } => self.observe_death(stunned),
                ExplosionEvent::BloatBurst { .. } => self.bloat_bursts += 1,
                ExplosionEvent::SpikeBroken { .. } => self.maul_spikes_broken += 1,
                ExplosionEvent::CinderSpawned { .. } => {}
            }
        }
    }

    fn observe_ai_step(&mut self, step: &AiStep) {
        self.observe_turn_events(&step.turns);
        self.observe_reaches(&step.reaches);
        self.observe_throws(&step.throws);
        self.observe_moves(&step.moves);
        self.observe_shots(&step.shots);
        self.corpses_eaten += step.corpses_eaten.len() as u32;
        for e in &step.explosions {
            // Only the Maul's magma blast puts an explosion straight into a step.
            if matches!(e, ExplosionEvent::Detonated { .. }) {
                self.coverage.hit("magma blast");
            }
        }
        self.observe_explosions(&step.explosions);
    }

    /// Land creature events that only show as a change on the board. Reads the battle, changes nothing.
    fn observe_creatures(&mut self, b: &Battle, before: &[UnitBefore], step: &AiStep, underwater: bool) {
        if underwater {
            return;
        }
        for (u, was) in b.units.iter().zip(before) {
            if u.status.marked_by_kite && !was.marked {
                self.coverage.hit("Kite mark");
            }
        }
        let Some(i) = step.unit else { return };
        let u = &b.units[i];
        if !u.is_alien_species() {
            return;
        }
        for e in &step.shots {
            let ShotEvent::Fired { shooter, from, at, .. } = *e else { continue };
            if shooter != i {
                continue;
            }
            if u.alien_kind == 2 && !b.los(from.0, from.1, at.0, at.1) {
                self.coverage.hit("Lash indirect shot");
            }
            if u.alien_kind == 7 && before.get(i).is_some_and(|w| w.buried) {
                self.coverage.hit("Gorger eruption");
                break;
            }
        }
    }

    /// The counts that come from the dice log and from the board as the battle ended.
    fn finish_coverage(&mut self, b: &Battle, rolls: &[Roll], underwater: bool) {
        let mut melee_missed = 0u32;
        for r in rolls {
            let name = match (r.what, r.passed) {
                ("shot", Some(true)) => "aimed shot hit",
                ("shot", Some(false)) => "aimed shot missed",
                ("melee", Some(true)) => "melee hit",
                ("melee", Some(false)) => {
                    melee_missed += 1;
                    "melee missed"
                }
                ("panic hold", Some(true)) => "panic held off",
                ("alien throws grenade", Some(true)) => "alien chose a grenade",
                ("alien moves closer", Some(true)) => "alien chose to move closer",
                ("alien fires", Some(true)) => "alien chose to fire",
                _ => continue,
            };
            self.coverage.hit(name);
        }
        self.coverage.add("miss with no stray", self.no_stray_rounds.saturating_sub(melee_missed));
        for inc in &b.incidents {
            self.coverage.hit(match inc.kind {
                IncidentKind::FriendlyFire => "friendly-fire incident",
                IncidentKind::StrayKill => "stray kill",
            });
        }
        if !underwater {
            for &by in &self.hit_by {
                let u = &b.units[by];
                if u.is_alien_species() && u.alien_kind == 1 {
                    self.coverage.hit("Kite daze");
                }
            }
        }
        // Read from the board: a death at turn start bursts or calves without leaving an event.
        for u in &b.units {
            if u.status.burst_done {
                self.coverage.hit("Bloat burst");
            }
            self.coverage.add("Cinder grown", u.status.growth as u32);
        }
        self.coverage.add("radar reveal", self.radar_reveals);
        self.coverage.add("corpse eaten", self.corpses_eaten);
        self.coverage.add("spike broken", self.maul_spikes_broken);
        self.coverage.add("wild turn", self.wild_turns);
        if b.withdrawn {
            self.coverage.hit("withdraw");
        }
    }
}

fn weapon_index_by_name(data: &GameData, name: &str) -> usize {
    data.weapons.iter().position(|w| w.name == name).unwrap_or(0)
}

/// Equips a newly recruited Hearth soldier with tier-appropriate surface or underwater weapons and armour.
pub fn equip_soldier_for_tier(
    data: &GameData,
    soldier: &mut Soldier,
    slot: usize,
    tier: u32,
    underwater: bool,
) {
    let wname = if underwater {
        match tier {
            0..=2 => match slot {
                0..=4 => "DIVE RIFLE",
                5 => "HEAVY DIVE RIFLE",
                6 => "DIVE MG",
                _ => "TORPEDO TUBE",
            },
            3..=4 => match slot {
                0..=4 => "CAV RIFLE",
                5 | 6 => "CAV HEAVY GUN",
                _ => "TORPEDO TUBE",
            },
            _ => match slot {
                0..=3 => "PRESSURE BORE",
                4 | 5 => "PRESSURE RAM",
                6 => "SNARE PROJECTOR",
                _ => "TORPEDO TUBE",
            },
        }
    } else {
        match tier {
            0..=2 => match slot {
                0..=4 => "SERVICE RIFLE",
                5 => "HEAVY RIFLE",
                6 => "MACHINE GUN",
                _ => "AT LAUNCHER",
            },
            3..=4 => match slot {
                0..=4 => "CORED RIFLE",
                5 | 6 => "CORED HEAVY GUN",
                _ => "AT LAUNCHER",
            },
            _ => match slot {
                0..=4 => "ARC CUTTER",
                5 | 6 => "ARC TORCH",
                _ => "AT LAUNCHER",
            },
        }
    };

    let w = weapon_index_by_name(data, wname);
    let wd = &data.weapons[w];
    soldier.weapon = w;
    soldier.ammo = if wd.infinite { 0 } else { data.clip_size(wd).max(1) };
    soldier.spare = if wd.cat == Cat::Launcher { 3 } else { 2 };
    soldier.armor = if underwater {
        if tier >= 5 { 5 } else if tier >= 3 { 4 } else { 3 }
    } else if tier >= 5 {
        2
    } else if tier >= 3 {
        1
    } else {
        0
    };
    soldier.grenades = 2;
    soldier.smoke_grenades = 1;
    soldier.medkits = 1;
    if tier >= 4 && slot == 0 {
        soldier.stats.psi_skill = 35 + (tier as i32) * 5;
        soldier.stats.psi_strength = soldier.stats.psi_strength.max(55);
    }
}

fn find_matching_site(data: &GameData, lat: f32, lon: f32, want_water: bool) -> (f32, f32) {
    if data.is_water(lat, lon) == want_water {
        return (lat, lon);
    }
    for r in 1..48 {
        for i in 0..16 {
            let a = i as f32 / 16.0 * std::f32::consts::TAU;
            let la = (lat + a.cos() * r as f32 * 2.0).clamp(-78.0, 80.0);
            let lo = lon + a.sin() * r as f32 * 2.0;
            if data.is_water(la, lo) == want_water {
                return (la, lo);
            }
        }
    }
    (lat, lon)
}

fn build_bench_setup(
    data: &GameData,
    setup_dice: &mut Dice,
    next_id: &mut usize,
    battle_number: u32,
    tier: u32,
    underwater: bool,
) -> (Vec<Soldier>, MissionSpec) {
    let mut soldiers = Vec::with_capacity(8);
    for slot in 0..8 {
        let mut s = make_soldier_with_dice(setup_dice, next_id, data);
        equip_soldier_for_tier(data, &mut s, slot, tier, underwater);
        soldiers.push(s);
    }

    let raw_lat = setup_dice.range("campaign", "bench site lat", -55, 62) as f32;
    let raw_lon = setup_dice.range("campaign", "bench site lon", -179, 180) as f32;
    let (lat, lon) = find_matching_site(data, raw_lat, raw_lon, underwater);
    let biome = if underwater { 13 } else { data.terrain_at(lat, lon) };

    let months = [
        Month::Jan,
        Month::Feb,
        Month::Mar,
        Month::Apr,
        Month::May,
        Month::Jun,
        Month::Jul,
        Month::Aug,
        Month::Sep,
        Month::Oct,
        Month::Nov,
        Month::Dec,
    ];
    let month = months[setup_dice.index("campaign", "bench month", months.len())];
    let minute_of_day = setup_dice.range("campaign", "bench minute", 0, 1439);

    let min_aliens = (3 + tier as i32 / 2).clamp(4, 7);
    let max_aliens = (4 + tier as i32 * 2 / 3).clamp(min_aliens, 8);
    let alien_count = setup_dice.range("campaign", "bench aliens", min_aliens, max_aliens) as usize;
    let mut aliens = Vec::with_capacity(alien_count);
    for _ in 0..alien_count {
        aliens.push(roll_alien_with_dice(setup_dice, underwater, tier));
    }

    let spec = MissionSpec {
        name: format!(
            "BENCH #{} // TIER {} {}",
            battle_number,
            tier,
            if underwater { "DEEP" } else { "SURFACE" }
        ),
        lat,
        lon,
        underwater,
        raid: tier >= 4 && battle_number % 3 == 0,
        biome,
        aliens,
        tier,
        site: None,
        reward: 160_000 + tier as i64 * 25_000,
        final_mission: false,
        month,
        minute_of_day,
        kind: crate::data::MissionKind::Normal,
        gravity: crate::data::EARTH_GRAVITY,
        goal: crate::data::MissionGoal::EliminateAll,
    };
    (soldiers, spec)
}

fn mode_tu_cost(data: &GameData, b: &Battle, unit_idx: usize, mode: ShotMode) -> Option<i32> {
    let u = b.units.get(unit_idx)?;
    let wd = data.weapons.get(u.weapon)?;
    let it = data.item(wd.game, wd.item);
    let acc = it.acc[mode.idx()] as i32;
    if acc <= 0 {
        return None;
    }
    Some(tu_cost(u.max_tu as i32, it.tu[mode.idx()]))
}

fn friendly_near_tile(b: &Battle, side: Side, tx: i32, ty: i32, safe_dist: f32) -> bool {
    let r2 = safe_dist * safe_dist;
    b.units.iter().any(|u| {
        u.alive
            && u.side == side
            && ((u.x - tx as f32).powi(2) + (u.y - ty as f32).powi(2)) <= r2
    })
}

/// True when a living squadmate stands directly on the integer Bresenham ray from `shooter` to `(tx, ty)`.
fn friend_on_ray(b: &Battle, shooter: usize, tx: i32, ty: i32) -> bool {
    let s = &b.units[shooter];
    let (mut x, mut y) = (s.x.round() as i32, s.y.round() as i32);
    if (x, y) == (tx, ty) {
        return false;
    }
    let dx = (tx - x).abs();
    let dy = (ty - y).abs();
    let sx = if x < tx { 1 } else { -1 };
    let sy = if y < ty { 1 } else { -1 };
    let mut err = dx - dy;
    let mut first_after_start = true;
    for _ in 0..79 {
        let e2 = 2 * err;
        if e2 > -dy {
            err -= dy;
            x += sx;
        }
        if e2 < dx {
            err += dx;
            y += sy;
        }
        if (x, y) == (tx, ty) {
            break;
        }
        if !first_after_start {
            for (j, other) in b.units.iter().enumerate() {
                if j != shooter
                    && other.alive
                    && other.side == s.side
                    && other.x.round() as i32 == x
                    && other.y.round() as i32 == y
                {
                    return true;
                }
            }
        }
        first_after_start = false;
    }
    false
}

fn visible_enemies_for(b: &Battle, unit_idx: usize) -> Vec<(usize, f32)> {
    let u = &b.units[unit_idx];
    let (ux, uy) = (u.x.round() as i32, u.y.round() as i32);
    let mut list = Vec::new();
    for (j, other) in b.units.iter().enumerate() {
        if !other.alive || other.status.buried {
            continue;
        }
        let is_enemy = match u.side {
            Side::Player => other.is_player_hostile(),
            Side::Alien => matches!(other.side, Side::Player | Side::Wild),
            Side::Wild => other.side != Side::Wild,
            Side::Civilian => false,
        };
        if !is_enemy {
            continue;
        }
        let (ox, oy) = (other.x.round() as i32, other.y.round() as i32);
        if b.los(ux, uy, ox, oy) {
            let d = ((other.x - u.x).powi(2) + (other.y - u.y).powi(2)).sqrt();
            list.push((j, d));
        }
    }
    list.sort_by(|a, c| a.1.partial_cmp(&c.1).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.0.cmp(&c.0)));
    list
}

/// Deterministic window-free tactical policy for Joint Task Force HEARTH soldiers.
/// Drives every action purely through Slice 1–5 rule APIs (`use_trauma_kit`, `resolve_reload`,
/// `resolve_reach`, `resolve_melee`, `resolve_throw`, `resolve_ground_shot`, `resolve_shot`,
/// `resolve_move`, `kneel`, and `can_overwatch`).
fn step_hearth_turn_headless(b: &mut Battle, data: &GameData, counter: &mut RoundEventCounter) {
    let unit_count = b.units.len();
    for i in 0..unit_count {
        if b.phase != Phase::Player {
            break;
        }
        if !b.units[i].alive || b.units[i].side != Side::Player {
            continue;
        }
        let mut tried_reach = false;
        let mut tried_throw = false;
        let mut tried_sidestep = false;
        let mut tried_scan = false;

        for _action_step in 0..8 {
            if b.phase != Phase::Player || !b.units[i].alive || b.units[i].side != Side::Player {
                break;
            }
            if b.units[i].tu < 4.0 {
                break;
            }

            // 1. Treat open bleeding wounds or heavy HP loss with a trauma kit.
            if (b.units[i].wounds > 0 || b.units[i].hp * 2 <= b.units[i].max_hp)
                && b.units[i].medkits > 0
                && b.units[i].tu >= 10.0
            {
                let before = b.units[i].medkits;
                b.use_trauma_kit(data, i);
                if b.units[i].medkits < before {
                    continue;
                }
            }

            // 2. Reload empty magazine when spare clips remain.
            let w_idx = b.units[i].weapon;
            let wd = data.weapons[w_idx].clone();
            if !wd.infinite && b.units[i].ammo <= 0 {
                if b.resolve_reload(data, i) {
                    continue;
                }
            }

            // 2b. Use HANDHELD RADAR / SONAR when a buried contact lurks within scan radius.
            if !tried_scan && b.units[i].has_scanner && b.units[i].tu >= (RADAR_SCAN_TU + 16) as f32 {
                let (ux, uy) = (b.units[i].x.round() as i32, b.units[i].y.round() as i32);
                let r2 = RADAR_SCAN_RADIUS * RADAR_SCAN_RADIUS;
                let buried_nearby = b.units.iter().any(|u| {
                    u.alive
                        && u.status.buried
                        && u.is_player_hostile()
                        && ((u.x.round() as i32 - ux).pow(2) + (u.y.round() as i32 - uy).pow(2) <= r2)
                });
                if buried_nearby {
                    tried_scan = true;
                    if let Ok(revealed) = b.resolve_radar_scan(i) {
                        if !b.can_overwatch(data, i) {
                            b.units[i].overwatch = false;
                        }
                        counter.radar_reveals += revealed.len() as u32;
                    }
                }
            }

            // 3. Evaluate visible hostiles.
            let visible = visible_enemies_for(b, i);
            if let Some(&(ti, dist)) = visible.first() {
                let (tx, ty) = (b.units[ti].x.round() as i32, b.units[ti].y.round() as i32);

                // 3a. Reach-trained soldier attempts Take or Rout once per turn.
                if !tried_reach && b.units[i].psi_skill > 0 && b.units[i].tu >= 25.0 {
                    tried_reach = true;
                    let r_act = if b.units[ti].morale < 55 {
                        ReachAction::Take
                    } else {
                        ReachAction::Rout
                    };
                    let rev = b.resolve_reach(data, i, ti, r_act);
                    counter.observe_reaches(&rev);
                    if rev.iter().any(|e| !matches!(e, ReachEvent::Refused { .. })) {
                        b.check_end();
                        continue;
                    }
                }

                // 3b. Close-quarters melee if holding a melee weapon next to the enemy.
                if wd.cat == Cat::Melee && dist <= 1.7 {
                    let mev = b.resolve_melee(data, i, ti);
                    counter.observe_shots(&mev);
                    if mev.iter().any(|e| matches!(e, ShotEvent::Fired { .. })) {
                        b.compute_visibility();
                        b.check_end();
                        continue;
                    }
                }

                // 3c. Heavy launcher ground shot when clear of friendly troops.
                if wd.cat == Cat::Launcher && (wd.infinite || b.units[i].ammo > 0) {
                    if !friendly_near_tile(b, Side::Player, tx, ty, 4.5)
                        && !friend_on_ray(b, i, tx, ty)
                    {
                        let aimed_ok = mode_tu_cost(data, b, i, ShotMode::Aimed)
                            .map(|c| b.units[i].tu >= c as f32)
                            .unwrap_or(false);
                        let gmode = if aimed_ok { ShotMode::Aimed } else { ShotMode::Snap };
                        let gev = b.resolve_ground_shot(data, i, tx, ty, gmode);
                        counter.observe_ground_shots(&gev);
                        if gev.iter().any(|e| matches!(e, GroundShotEvent::Fired { .. })) {
                            b.check_end();
                            continue;
                        }
                    }
                }

                // 3d. Frag grenade against clustered enemies or cover-heavy positions when safe.
                let clustered = b
                    .units
                    .iter()
                    .filter(|u| {
                        u.alive
                            && u.is_player_hostile()
                            && !u.status.buried
                            && ((u.x - tx as f32).powi(2) + (u.y - ty as f32).powi(2)) <= 9.0
                    })
                    .count()
                    >= 2;
                let snap_odds = b.shot_odds(data, i, ti, ShotMode::Snap);
                let max_hearth_throw = (b.max_throw_range() - 1.0).max(4.5);
                if !tried_throw
                    && b.units[i].grenades > 0
                    && (4.5..=max_hearth_throw).contains(&dist)
                    && (clustered || snap_odds.blocked || snap_odds.percent < 28)
                    && !friendly_near_tile(b, Side::Player, tx, ty, 4.2)
                {
                    tried_throw = true;
                    let tev = b.resolve_throw(data, i, tx, ty, false);
                    counter.observe_throws(&tev);
                    if tev.iter().any(|e| matches!(e, ThrowEvent::Thrown { .. })) {
                        b.check_end();
                        continue;
                    }
                }

                // 3e. Pick best unblocked target, strongly preferring a clear lane with no squadmate in front.
                let mut best_clear: Option<(usize, f32, i32)> = None;
                let mut best_crowded: Option<(usize, f32, i32)> = None;
                for &(cand, cdist) in &visible {
                    let odds = b.shot_odds(data, i, cand, ShotMode::Snap);
                    if odds.blocked {
                        continue;
                    }
                    let (cx, cy) = (
                        b.units[cand].x.round() as i32,
                        b.units[cand].y.round() as i32,
                    );
                    if !friend_on_ray(b, i, cx, cy) {
                        if best_clear.map(|bt| odds.percent > bt.2).unwrap_or(true) {
                            best_clear = Some((cand, cdist, odds.percent));
                        }
                    } else if best_crowded.map(|bt| odds.percent > bt.2).unwrap_or(true) {
                        best_crowded = Some((cand, cdist, odds.percent));
                    }
                }

                // If every visible enemy has a teammate directly on the firing line, try a 1-2 tile lateral sidestep first.
                if best_clear.is_none() && best_crowded.is_some() && !tried_sidestep && b.units[i].tu >= 18.0 {
                    tried_sidestep = true;
                    let (sx, sy) = (b.units[i].x.round() as i32, b.units[i].y.round() as i32);
                    let candidates = [
                        (sx, sy - 1),
                        (sx, sy + 1),
                        (sx + 1, sy - 1),
                        (sx + 1, sy + 1),
                        (sx, sy - 2),
                        (sx, sy + 2),
                    ];
                    let mut stepped = false;
                    for &(nx, ny) in &candidates {
                        if nx <= 1 || ny <= 1 || nx >= TW - 2 || ny >= TH - 2 {
                            continue;
                        }
                        let path = b.path_to((sx, sy), (nx, ny), 10.0);
                        if !path.is_empty() {
                            let mev = b.resolve_move(data, i, &path);
                            counter.observe_moves(&mev);
                            b.check_end();
                            stepped = true;
                            break;
                        }
                    }
                    if stepped {
                        continue;
                    }
                }

                let target_choice = best_clear
                    .map(|(t, d, p)| (t, d, p, true))
                    .or_else(|| best_crowded.filter(|(_, _, p)| *p >= 38).map(|(t, d, p)| (t, d, p, false)));

                if let Some((shoot_ti, sdist, _, lane_clear)) = target_choice {
                    let auto_cost = mode_tu_cost(data, b, i, ShotMode::Auto);
                    let snap_cost = mode_tu_cost(data, b, i, ShotMode::Snap);
                    let aimed_cost = mode_tu_cost(data, b, i, ShotMode::Aimed);

                    let chosen_mode = if lane_clear {
                        auto_cost.and_then(|ac| {
                            let a_odds = b.shot_odds(data, i, shoot_ti, ShotMode::Auto);
                            if sdist <= 8.5
                                && b.units[i].tu >= ac as f32
                                && (wd.infinite || b.units[i].ammo >= 3)
                                && a_odds.percent >= 26
                            {
                                Some(ShotMode::Auto)
                            } else {
                                None
                            }
                        })
                    } else {
                        None
                    }
                    .or_else(|| {
                        if let Some(mc) = aimed_cost {
                            let m_odds = b.shot_odds(data, i, shoot_ti, ShotMode::Aimed);
                            let sc = snap_cost.unwrap_or(999);
                            if (!lane_clear || sdist >= 12.0 || b.units[i].tu >= (mc + sc) as f32)
                                && b.units[i].tu >= mc as f32
                                && m_odds.percent > 0
                            {
                                if !b.units[i].kneeling && b.units[i].tu >= (mc + 4) as f32 {
                                    b.kneel(data, i);
                                }
                                return Some(ShotMode::Aimed);
                            }
                        }
                        None
                    })
                    .or_else(|| {
                        snap_cost.and_then(|sc| {
                            if b.units[i].tu >= sc as f32 {
                                Some(ShotMode::Snap)
                            } else {
                                None
                            }
                        })
                    });

                    if let Some(mode) = chosen_mode {
                        if (wd.infinite || b.units[i].ammo > 0) && wd.cat != Cat::Launcher {
                            let sev = b.resolve_shot(data, i, shoot_ti, mode);
                            counter.observe_shots(&sev);
                            if sev.iter().any(|e| matches!(e, ShotEvent::Fired { .. })) {
                                b.compute_visibility();
                                b.check_end();
                                continue;
                            }
                        }
                    }
                }

                // 3f. Line of fire blocked or crowded: step closer toward a flanking angle.
                if dist > 2.5 && b.units[i].tu >= 10.0 {
                    let from = (b.units[i].x.round() as i32, b.units[i].y.round() as i32);
                    let reserve = b.snap_shot_cost(data, i).unwrap_or(0) as f32;
                    let budget = if b.units[i].tu > reserve + 8.0 {
                        b.units[i].tu - reserve
                    } else {
                        b.units[i].tu
                    };
                    let flank_y = (ty + if i % 2 == 0 { -2 } else { 2 }).clamp(2, TH - 3);
                    let path = b.path_toward(from, (tx, flank_y), budget);
                    if !path.is_empty() {
                        let steps: Vec<(i32, i32)> = path.into_iter().take(4).collect();
                        let mev = b.resolve_move(data, i, &steps);
                        counter.observe_moves(&mev);
                        b.check_end();
                        continue;
                    }
                }
                break;
            } else {
                // 4. No enemy in sight: advance toward the nearest unburied hostile (or patrol toward
                // the enemy craft search zone when only buried contacts remain), reserving snap TU
                // when practical so soldiers finish their advance ready on OVERWATCH.
                let nearest_alien = b
                    .units
                    .iter()
                    .filter(|u| u.alive && u.side == Side::Alien && !u.status.buried)
                    .min_by(|a, c| {
                        let da = (a.x - b.units[i].x).powi(2) + (a.y - b.units[i].y).powi(2);
                        let dc = (c.x - b.units[i].x).powi(2) + (c.y - b.units[i].y).powi(2);
                        da.partial_cmp(&dc).unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .map(|u| (u.x.round() as i32, u.y.round() as i32))
                    .or_else(|| {
                        b.units
                            .iter()
                            .filter(|u| u.alive && u.is_player_hostile())
                            .min_by(|a, c| {
                                let da = (a.x - b.units[i].x).powi(2) + (a.y - b.units[i].y).powi(2);
                                let dc = (c.x - b.units[i].x).powi(2) + (c.y - b.units[i].y).powi(2);
                                da.partial_cmp(&dc).unwrap_or(std::cmp::Ordering::Equal)
                            })
                            .map(|u| (u.x.round() as i32, u.y.round() as i32))
                    });

                let Some(goal) = nearest_alien else {
                    break;
                };
                if b.units[i].kneeling && b.units[i].tu >= 16.0 {
                    b.kneel(data, i);
                }
                let from = (b.units[i].x.round() as i32, b.units[i].y.round() as i32);
                let reserve = b.snap_shot_cost(data, i).unwrap_or(0) as f32;
                let mut budget = if b.units[i].tu > reserve + 10.0 {
                    b.units[i].tu - reserve
                } else {
                    b.units[i].tu
                };
                // Fan out across lanes once past the transport ramp so soldiers form a firing line rather than a queue.
                let lane_offset = ((i as i32 % 5) - 2) * 2;
                let target_sq = (goal.0, (goal.1 + lane_offset).clamp(2, TH - 3));
                let mut path = b.path_toward(from, target_sq, budget);
                if path.is_empty() && budget < b.units[i].tu {
                    budget = b.units[i].tu;
                    path = b.path_toward(from, goal, budget);
                }
                if path.is_empty() {
                    break;
                }
                let steps: Vec<(i32, i32)> = path.into_iter().take(6).collect();
                let mev = b.resolve_move(data, i, &steps);
                counter.observe_moves(&mev);
                b.check_end();
                if mev.is_empty() {
                    break;
                }
            }
        }

        // End of soldier's turn: kneel if spare TU allows while keeping OVERWATCH ready.
        if b.phase == Phase::Player && b.units[i].alive && b.units[i].side == Side::Player {
            let snap_need = b.snap_shot_cost(data, i).unwrap_or(999) as f32;
            if !b.units[i].kneeling && b.units[i].tu >= snap_need + 4.0 {
                b.kneel(data, i);
            }
            if b.can_overwatch(data, i) {
                b.units[i].overwatch = true;
            }
        }
    }
}

/// How a scripted player picks between a snap and an aimed shot.
#[derive(Clone, Copy, Debug, PartialEq)]
enum AimRule {
    AlwaysSnap,
    /// Snap under this many squares, aimed from there on.
    ByRange(f32),
    /// Aimed only when its shown odds beat the snap shot's by this many points.
    ByGain(i32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum KneelRule {
    Never,
    /// Kneels if the chosen shot is still affordable afterwards.
    WhenAffordable,
    /// Kneels first, then picks the shot, if a snap shot is still affordable afterwards.
    First,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum OverwatchRule {
    Never,
    IfAffordable,
    /// Never spends the time units of one snap shot on anything else.
    Reserve,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum GrenadeRule {
    Never,
    Cluster,
    ClusterClearOfFriends,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum HealRule {
    Never,
    BelowHalf,
    AnyHurt,
}

/// The habits of one scripted player (W16 card).
#[derive(Clone, Copy, Debug, PartialEq)]
struct SkillKnobs {
    aim: AimRule,
    /// Lowest shown odds it will fire at.
    min_odds: i32,
    fires_past_friend: bool,
    kneel: KneelRule,
    overwatch: OverwatchRule,
    grenade: GrenadeRule,
    heal: HealRule,
    stops_in_cover: bool,
    /// Throws smoke on itself when shot at with no shot worth taking.
    smokes_when_pinned: bool,
    withdraws: bool,
}

const AVERAGE_SNAP_RANGE: f32 = 6.0; // to settle (bench)
const CAREFUL_AIM_GAIN: i32 = 15; // to settle (bench)
const AVERAGE_MIN_ODDS: i32 = 20; // to settle (bench)
const CAREFUL_MIN_ODDS: i32 = 35; // to settle (bench)
/// Turns the careful player spends walking to the craft before it leaves anyway.
const WITHDRAW_MAX_TURNS: u32 = 6; // to settle (bench)
/// Smoke canisters the third soldier carries under the three skills.
const SKILL_SMOKE_CANISTERS: u8 = 2; // to settle (bench)
/// Reach of a frag grenade's blast as the player judges it. `resolve_explosion` gives power 64
/// a radius of 3.2; keep the two in step.
const FRAG_BLAST_SQUARES: f32 = 3.2; // to settle (bench)

const CARELESS: SkillKnobs = SkillKnobs {
    aim: AimRule::AlwaysSnap,
    min_odds: 0,
    fires_past_friend: true,
    kneel: KneelRule::Never,
    overwatch: OverwatchRule::Never,
    grenade: GrenadeRule::Never,
    heal: HealRule::Never,
    stops_in_cover: false,
    smokes_when_pinned: false,
    withdraws: false,
};

const AVERAGE: SkillKnobs = SkillKnobs {
    aim: AimRule::ByRange(AVERAGE_SNAP_RANGE),
    min_odds: AVERAGE_MIN_ODDS,
    fires_past_friend: true,
    kneel: KneelRule::WhenAffordable,
    overwatch: OverwatchRule::IfAffordable,
    grenade: GrenadeRule::Cluster,
    heal: HealRule::BelowHalf,
    stops_in_cover: false,
    smokes_when_pinned: false,
    withdraws: false,
};

const CAREFUL: SkillKnobs = SkillKnobs {
    aim: AimRule::ByGain(CAREFUL_AIM_GAIN),
    min_odds: CAREFUL_MIN_ODDS,
    fires_past_friend: false,
    kneel: KneelRule::First,
    overwatch: OverwatchRule::Reserve,
    grenade: GrenadeRule::ClusterClearOfFriends,
    heal: HealRule::AnyHurt,
    stops_in_cover: true,
    smokes_when_pinned: true,
    withdraws: true,
};

/// What a scripted player remembers from one turn to the next.
#[derive(Default)]
struct SkillMemory {
    /// Squad units an enemy has fired at since their last turn.
    shot_at: BTreeSet<usize>,
    /// Turns spent walking to the craft; 0 while still fighting.
    withdraw_turns: u32,
}

impl SkillMemory {
    fn note_shots(&mut self, b: &Battle, events: &[ShotEvent]) {
        for e in events {
            if let ShotEvent::Fired { shooter, target, .. } = *e {
                if b.units[shooter].side != Side::Player {
                    self.shot_at.insert(target);
                }
            }
        }
    }

    fn note_moves(&mut self, b: &Battle, events: &[MoveEvent]) {
        for e in events {
            if let MoveEvent::ReactionShot { events: shots, .. } = e {
                self.note_shots(b, shots);
            }
        }
    }
}

/// The squad's shotgun and extra smoke for the three skills, so the coverage report can tell
/// what the game cannot do from what the squad never tries. The shotgun stays ashore.
fn issue_skill_loadout(data: &GameData, soldiers: &mut [Soldier], underwater: bool) {
    if !underwater {
        if let Some(s) = soldiers.get_mut(1) {
            s.weapon = weapon_index_by_name(data, "SHOTGUN");
            s.ammo = data.clip_size(&data.weapons[s.weapon]).max(1);
        }
    }
    if let Some(s) = soldiers.get_mut(2) {
        s.smoke_grenades = SKILL_SMOKE_CANISTERS;
    }
}

/// A living squad friend the shot rules count on the line from `shooter` to `target`.
fn friend_in_line(b: &Battle, data: &GameData, shooter: usize, target: usize) -> bool {
    [ShotMode::Snap, ShotMode::Aimed, ShotMode::Auto].iter().any(|&mode| {
        b.shot_detail(data, shooter, target, mode).1.iter().any(|c| matches!(c.kind, CoverKind::Friend(_)))
    })
}

/// The better of the snap and aimed odds the player would be shown.
fn best_shown_odds(b: &Battle, data: &GameData, shooter: usize, target: usize) -> i32 {
    let snap = b.shot_odds(data, shooter, target, ShotMode::Snap);
    if snap.blocked {
        return 0;
    }
    snap.percent.max(b.shot_odds(data, shooter, target, ShotMode::Aimed).percent)
}

/// Whom this player would shoot at: the best shown odds among the enemies it is willing to fire on.
fn skill_target(
    b: &Battle,
    data: &GameData,
    shooter: usize,
    k: &SkillKnobs,
    visible: &[(usize, f32)],
) -> Option<(usize, f32)> {
    let mut best: Option<(usize, f32, i32)> = None;
    for &(t, dist) in visible {
        if b.shot_odds(data, shooter, t, ShotMode::Snap).blocked {
            continue;
        }
        if !k.fires_past_friend && friend_in_line(b, data, shooter, t) {
            continue;
        }
        let odds = best_shown_odds(b, data, shooter, t);
        if best.is_none_or(|x| odds > x.2) {
            best = Some((t, dist, odds));
        }
    }
    best.map(|(t, dist, _)| (t, dist))
}

/// The shot this player takes now, or `None` if it cannot pay for one or the odds are too low.
/// `reserve` is time units it will not spend.
fn skill_mode(
    b: &Battle,
    data: &GameData,
    shooter: usize,
    target: usize,
    dist: f32,
    k: &SkillKnobs,
    reserve: f32,
) -> Option<ShotMode> {
    let tu = b.units[shooter].tu;
    let affordable =
        |m| mode_tu_cost(data, b, shooter, m).is_some_and(|c| tu >= c as f32 + reserve);
    let odds = |m| b.shot_odds(data, shooter, target, m).percent;
    let mut mode = match k.aim {
        AimRule::AlwaysSnap => ShotMode::Snap,
        AimRule::ByRange(near) => {
            if dist >= near && affordable(ShotMode::Aimed) { ShotMode::Aimed } else { ShotMode::Snap }
        }
        AimRule::ByGain(gain) => {
            if affordable(ShotMode::Aimed) && odds(ShotMode::Aimed) - odds(ShotMode::Snap) >= gain {
                ShotMode::Aimed
            } else {
                ShotMode::Snap
            }
        }
    };
    if mode_tu_cost(data, b, shooter, mode).is_none() {
        mode = ShotMode::Aimed;
    }
    (affordable(mode) && odds(mode) >= k.min_odds).then_some(mode)
}

fn wants_trauma_kit(b: &Battle, i: usize, rule: HealRule) -> bool {
    let u = &b.units[i];
    u.medkits > 0
        && u.tu >= 10.0
        && hurt_enough(b, i, rule)
}

/// True when unit `i` is hurt enough for a player with `rule` to spend a trauma kit on them.
fn hurt_enough(b: &Battle, i: usize, rule: HealRule) -> bool {
    let u = &b.units[i];
    match rule {
        HealRule::Never => false,
        HealRule::BelowHalf => u.hp * 2 < u.max_hp,
        HealRule::AnyHurt => u.hp < u.max_hp || u.wounds > 0,
    }
}

/// Treats the first hurt friend beside unit `i`, unless `i` is hurt enough to need the kit. True when done.
fn heal_a_neighbour(b: &mut Battle, data: &GameData, i: usize, rule: HealRule) -> bool {
    if hurt_enough(b, i, rule) {
        return false;
    }
    let patient = (0..b.units.len()).find(|&j| j != i && b.can_treat(i, j) && hurt_enough(b, j, rule));
    patient.is_some_and(|j| b.resolve_heal(data, i, j).is_ok())
}

/// True when the game's shot rules put cover between `enemy` and unit `i` standing on `square`.
fn covered_at(b: &mut Battle, data: &GameData, i: usize, enemy: usize, square: (i32, i32)) -> bool {
    let was = (b.units[i].x, b.units[i].y);
    (b.units[i].x, b.units[i].y) = (square.0 as f32, square.1 as f32);
    let odds = b.shot_odds(data, enemy, i, ShotMode::Snap);
    (b.units[i].x, b.units[i].y) = was;
    !odds.blocked && odds.cover != 0
}

/// The unburied enemy nearest to unit `i`, seen or not (as the legacy policy advances).
fn nearest_enemy(b: &Battle, i: usize) -> Option<usize> {
    let (x, y) = (b.units[i].x, b.units[i].y);
    let d2 = |j: &usize| (b.units[*j].x - x).powi(2) + (b.units[*j].y - y).powi(2);
    let pick = |want: &dyn Fn(usize) -> bool| {
        (0..b.units.len())
            .filter(|&j| b.units[j].alive && want(j))
            .min_by(|a, c| d2(a).partial_cmp(&d2(c)).unwrap_or(std::cmp::Ordering::Equal))
    };
    pick(&|j| b.units[j].side == Side::Alien && !b.units[j].status.buried)
        .or_else(|| pick(&|j| b.units[j].is_player_hostile()))
}

fn is_squad_up(b: &Battle, i: usize) -> bool {
    let u = &b.units[i];
    u.alive && u.side == Side::Player
}

/// One soldier's turn for a scripted skill. Every action goes through the game's rule methods.
fn step_skill_soldier(
    b: &mut Battle,
    data: &GameData,
    i: usize,
    k: &SkillKnobs,
    mem: &mut SkillMemory,
    counter: &mut RoundEventCounter,
) {
    let mut tried_reach = false;
    let mut tried_throw = false;
    let mut tried_smoke = false;
    let mut tried_scan = false;
    let mut in_cover = false;

    for _action_step in 0..8 {
        if b.phase != Phase::Player || !is_squad_up(b, i) || b.units[i].tu < 4.0 {
            break;
        }
        if wants_trauma_kit(b, i, k.heal) {
            let before = b.units[i].medkits;
            b.use_trauma_kit(data, i);
            if b.units[i].medkits < before {
                continue;
            }
        }
        if heal_a_neighbour(b, data, i, k.heal) {
            continue;
        }

        let wd = data.weapons[b.units[i].weapon].clone();
        if !wd.infinite && b.units[i].ammo <= 0 && b.resolve_reload(data, i) {
            continue;
        }

        if !tried_scan && b.units[i].has_scanner && b.units[i].tu >= (RADAR_SCAN_TU + 16) as f32 {
            let (ux, uy) = (b.units[i].x.round() as i32, b.units[i].y.round() as i32);
            let r2 = RADAR_SCAN_RADIUS * RADAR_SCAN_RADIUS;
            let buried_nearby = b.units.iter().any(|u| {
                u.alive
                    && u.status.buried
                    && u.is_player_hostile()
                    && ((u.x.round() as i32 - ux).pow(2) + (u.y.round() as i32 - uy).pow(2) <= r2)
            });
            if buried_nearby {
                tried_scan = true;
                if let Ok(revealed) = b.resolve_radar_scan(i) {
                    if !b.can_overwatch(data, i) {
                        b.units[i].overwatch = false;
                    }
                    counter.radar_reveals += revealed.len() as u32;
                }
            }
        }

        let reserve = if k.overwatch == OverwatchRule::Reserve {
            b.snap_shot_cost(data, i).unwrap_or(0) as f32
        } else {
            0.0
        };
        let visible = visible_enemies_for(b, i);
        let throw_cost = (b.units[i].max_tu / 4.0).max(1.0);

        // Smoke on its own square when pinned down.
        if k.smokes_when_pinned
            && !tried_smoke
            && mem.shot_at.contains(&i)
            && b.units[i].smoke_grenades > 0
            && b.units[i].tu >= throw_cost + reserve
            && !visible.iter().any(|&(t, _)| {
                !friend_in_line(b, data, i, t) && best_shown_odds(b, data, i, t) >= k.min_odds
            })
        {
            tried_smoke = true;
            let (x, y) = (b.units[i].x.round() as i32, b.units[i].y.round() as i32);
            let tev = b.resolve_throw(data, i, x, y, true);
            counter.observe_throws(&tev);
            if tev.iter().any(|e| matches!(e, ThrowEvent::Thrown { .. })) {
                b.compute_visibility();
                b.check_end();
                continue;
            }
        }

        if let Some(&(first, first_dist)) = visible.first() {
            if !tried_reach && b.units[i].psi_skill > 0 && b.units[i].tu >= 25.0 + reserve {
                tried_reach = true;
                let act = if b.units[first].morale < 55 { ReachAction::Take } else { ReachAction::Rout };
                let rev = b.resolve_reach(data, i, first, act);
                counter.observe_reaches(&rev);
                if rev.iter().any(|e| !matches!(e, ReachEvent::Refused { .. })) {
                    b.check_end();
                    continue;
                }
            }

            if wd.cat == Cat::Melee && first_dist <= 1.7 {
                let mev = b.resolve_melee(data, i, first);
                counter.observe_shots(&mev);
                if mev.iter().any(|e| matches!(e, ShotEvent::Fired { .. })) {
                    b.compute_visibility();
                    b.check_end();
                    continue;
                }
            }

            // Frag grenade at two or more enemies in one blast.
            if k.grenade != GrenadeRule::Never
                && !tried_throw
                && b.units[i].grenades > 0
                && b.units[i].tu >= throw_cost + reserve
            {
                let aim = visible.iter().find_map(|&(t, dist)| {
                    let (tx, ty) = (b.units[t].x.round() as i32, b.units[t].y.round() as i32);
                    let caught = visible
                        .iter()
                        .filter(|&&(o, _)| {
                            (b.units[o].x - tx as f32).powi(2) + (b.units[o].y - ty as f32).powi(2)
                                <= FRAG_BLAST_SQUARES * FRAG_BLAST_SQUARES
                        })
                        .count();
                    let safe = k.grenade != GrenadeRule::ClusterClearOfFriends
                        || !friendly_near_tile(b, Side::Player, tx, ty, FRAG_BLAST_SQUARES);
                    (caught >= 2 && safe && dist <= b.max_throw_range()).then_some((tx, ty))
                });
                if let Some((tx, ty)) = aim {
                    tried_throw = true;
                    let tev = b.resolve_throw(data, i, tx, ty, false);
                    counter.observe_throws(&tev);
                    if tev.iter().any(|e| matches!(e, ThrowEvent::Thrown { .. })) {
                        b.check_end();
                        continue;
                    }
                }
            }

            if wd.cat == Cat::Launcher {
                // Launchers fire at the ground, never close enough to catch the squad.
                let (tx, ty) = (b.units[first].x.round() as i32, b.units[first].y.round() as i32);
                if (wd.infinite || b.units[i].ammo > 0)
                    && !friendly_near_tile(b, Side::Player, tx, ty, 4.5)
                    && (k.fires_past_friend || !friend_on_ray(b, i, tx, ty))
                {
                    let tu = b.units[i].tu;
                    let aimed = k.aim != AimRule::AlwaysSnap
                        && mode_tu_cost(data, b, i, ShotMode::Aimed).is_some_and(|c| tu >= c as f32);
                    let mode = if aimed { ShotMode::Aimed } else { ShotMode::Snap };
                    if b.ground_shot_odds(data, i, tx, ty, mode).percent >= k.min_odds {
                        let gev = b.resolve_ground_shot(data, i, tx, ty, mode);
                        counter.observe_ground_shots(&gev);
                        if gev.iter().any(|e| matches!(e, GroundShotEvent::Fired { .. })) {
                            b.check_end();
                            continue;
                        }
                    }
                }
            } else if let Some((t, dist)) = skill_target(b, data, i, k, &visible) {
                if wd.infinite || b.units[i].ammo > 0 {
                    if k.kneel == KneelRule::First
                        && !b.units[i].kneeling
                        && best_shown_odds(b, data, i, t) >= k.min_odds
                        && mode_tu_cost(data, b, i, ShotMode::Snap)
                            .is_some_and(|c| b.units[i].tu >= (c + 4) as f32 + reserve)
                    {
                        b.kneel(data, i);
                    }
                    if let Some(mode) = skill_mode(b, data, i, t, dist, k, reserve) {
                        if k.kneel == KneelRule::WhenAffordable
                            && !b.units[i].kneeling
                            && mode_tu_cost(data, b, i, mode)
                                .is_some_and(|c| b.units[i].tu >= (c + 4) as f32)
                        {
                            b.kneel(data, i);
                        }
                        let sev = b.resolve_shot(data, i, t, mode);
                        counter.observe_shots(&sev);
                        if sev.iter().any(|e| matches!(e, ShotEvent::Fired { .. })) {
                            b.compute_visibility();
                            b.check_end();
                            continue;
                        }
                    }
                }
            }
            if first_dist <= 2.5 {
                break;
            }
        }

        // No shot taken: go straight at the nearest enemy.
        if in_cover {
            break;
        }
        let Some(enemy) = nearest_enemy(b, i) else { break };
        if b.units[i].kneeling && b.units[i].tu >= 16.0 + reserve {
            b.kneel(data, i);
        }
        let from = (b.units[i].x.round() as i32, b.units[i].y.round() as i32);
        let goal = (b.units[enemy].x.round() as i32, b.units[enemy].y.round() as i32);
        let mut steps = b.path_toward(from, goal, b.units[i].tu - reserve);
        steps.truncate(6);
        if k.stops_in_cover {
            if let Some(n) = steps.iter().position(|&sq| covered_at(b, data, i, enemy, sq)) {
                steps.truncate(n + 1);
                in_cover = true;
            }
        }
        if steps.is_empty() {
            break;
        }
        let mev = b.resolve_move(data, i, &steps);
        counter.observe_moves(&mev);
        mem.note_moves(b, &mev);
        b.check_end();
        if mev.is_empty() {
            break;
        }
    }

    if k.overwatch != OverwatchRule::Never
        && b.phase == Phase::Player
        && is_squad_up(b, i)
        && b.can_overwatch(data, i)
    {
        b.units[i].overwatch = true;
    }
}

/// The shortest way from unit `i` to a free square of the evacuation zone, any number of turns long.
fn path_to_craft(b: &Battle, i: usize) -> Option<Vec<(i32, i32)>> {
    let from = (b.units[i].x.round() as i32, b.units[i].y.round() as i32);
    let mut best: Option<(f32, Vec<(i32, i32)>)> = None;
    for x in 0..TW {
        for y in 0..TH {
            if !b.is_in_evac_zone(x, y) {
                continue;
            }
            let path = b.path_to(from, (x, y), f32::MAX);
            if path.is_empty() {
                continue;
            }
            let mut prev = from;
            let cost: f32 = path
                .iter()
                .map(|&(px, py)| {
                    let c = b.walk_cost(px, py, prev);
                    prev = (px, py);
                    c
                })
                .sum();
            if best.as_ref().is_none_or(|(c, _)| cost < *c) {
                best = Some((cost, path));
            }
        }
    }
    best.map(|(_, p)| p)
}

/// One turn of walking the squad to the craft, then WITHDRAW once all who can get there are aboard
/// or after `WITHDRAW_MAX_TURNS`.
fn step_withdraw(
    b: &mut Battle,
    data: &GameData,
    k: &SkillKnobs,
    mem: &mut SkillMemory,
    counter: &mut RoundEventCounter,
) {
    mem.withdraw_turns += 1;
    for i in 0..b.units.len() {
        if b.phase != Phase::Player || !is_squad_up(b, i) {
            continue;
        }
        if wants_trauma_kit(b, i, k.heal) {
            b.use_trauma_kit(data, i);
        }
        heal_a_neighbour(b, data, i, k.heal);
        let here = (b.units[i].x.round() as i32, b.units[i].y.round() as i32);
        if !b.is_in_evac_zone(here.0, here.1) {
            if let Some(path) = path_to_craft(b, i) {
                if b.units[i].kneeling && b.units[i].tu >= 16.0 {
                    b.kneel(data, i);
                }
                let (mut prev, mut spent, mut n) = (here, 0.0, 0);
                for &(x, y) in &path {
                    spent += b.walk_cost(x, y, prev);
                    if spent > b.units[i].tu {
                        break;
                    }
                    prev = (x, y);
                    n += 1;
                }
                if n > 0 {
                    let mev = b.resolve_move(data, i, &path[..n]);
                    counter.observe_moves(&mev);
                    mem.note_moves(b, &mev);
                    b.check_end();
                }
            }
        }
        if b.phase == Phase::Player && is_squad_up(b, i) && b.can_overwatch(data, i) {
            b.units[i].overwatch = true;
        }
    }
    if b.phase != Phase::Player {
        return;
    }
    let waiting = (0..b.units.len()).any(|i| {
        is_squad_up(b, i)
            && !b.is_in_evac_zone(b.units[i].x.round() as i32, b.units[i].y.round() as i32)
            && path_to_craft(b, i).is_some()
    });
    if !waiting || mem.withdraw_turns >= WITHDRAW_MAX_TURNS {
        b.resolve_withdraw();
    }
}

/// The squad's half of a turn for one of the three scripted skills.
fn step_skill_turn(
    b: &mut Battle,
    data: &GameData,
    k: &SkillKnobs,
    mem: &mut SkillMemory,
    counter: &mut RoundEventCounter,
) {
    let deployed = b.units.iter().filter(|u| u.is_hearth_soldier()).count();
    let up = (0..b.units.len()).filter(|&i| is_squad_up(b, i)).count();
    if k.withdraws && (mem.withdraw_turns > 0 || up * 2 <= deployed) {
        step_withdraw(b, data, k, mem, counter);
    } else {
        for i in 0..b.units.len() {
            if b.phase != Phase::Player {
                break;
            }
            if is_squad_up(b, i) {
                step_skill_soldier(b, data, i, k, mem, counter);
                mem.shot_at.remove(&i);
            }
        }
    }
}

/// Runs one self-contained headless battle and returns both its summary metrics and logged `Roll`s.
pub fn run_single_battle_headless(
    data: &GameData,
    campaign_seed: u64,
    battle_number: u32,
    soldiers: Vec<Soldier>,
    spec: MissionSpec,
    max_turns: u32,
    fx_seed: u64,
) -> (SingleBattleSummary, Vec<Roll>) {
    let skill = BenchSkill::Legacy;
    run_single_battle_as(data, campaign_seed, battle_number, soldiers, spec, max_turns, fx_seed, skill, false)
}

#[allow(clippy::too_many_arguments)]
fn run_single_battle_as(
    data: &GameData,
    campaign_seed: u64,
    battle_number: u32,
    mut soldiers: Vec<Soldier>,
    spec: MissionSpec,
    max_turns: u32,
    fx_seed: u64,
    skill: BenchSkill,
    plain_soldiers: bool,
) -> (SingleBattleSummary, Vec<Roll>) {
    let tier = spec.tier;
    let underwater = spec.underwater;
    let mut b = Battle::new_headless(data, campaign_seed, battle_number, &soldiers, spec, fx_seed);
    debug_assert_eq!(b.tiles.len(), (TW * TH) as usize);
    if plain_soldiers {
        for u in &mut b.units {
            (u.strength, u.fear) = (None, None);
            u.earned.clear();
        }
    }

    let hearth_deployed = b.units.iter().filter(|u| u.is_hearth_soldier()).count() as u32;
    let aliens_deployed = b.units.iter().filter(|u| u.is_alien_species()).count() as u32;
    let mut counter = RoundEventCounter::default();
    let mut memory = SkillMemory::default();

    b.check_end();
    while !matches!(b.phase, Phase::Victory | Phase::Defeat) {
        // Player half of the turn
        match skill.knobs() {
            None => step_hearth_turn_headless(&mut b, data, &mut counter),
            Some(k) => step_skill_turn(&mut b, data, k, &mut memory, &mut counter),
        }
        counter.observe_turn_events(&b.take_notices());
        b.check_end();
        if matches!(b.phase, Phase::Victory | Phase::Defeat) {
            break;
        }

        // Alien turn start (bleed, fire burn, choke stun, morale recovery, fear/bond hooks, panic)
        let aev = b.resolve_turn_start(data, Side::Alien);
        counter.observe_turn_events(&aev);
        b.check_end();
        if matches!(b.phase, Phase::Victory | Phase::Defeat) {
            break;
        }

        // Aliens, then wild creatures: the same rule code as the windowed game (`update_ai`)
        loop {
            let before = snapshot_units(&b);
            let Some(step) = b.resolve_alien_side_step(data) else { break };
            counter.observe_ai_step(&step);
            memory.note_shots(&b, &step.shots);
            counter.observe_creatures(&b, &before, &step, underwater);
            b.check_end();
            if step.wild_turn_started && b.phase == Phase::Alien && b.alive_wild() > 0 {
                counter.wild_turns += 1;
            }
        }
        if matches!(b.phase, Phase::Victory | Phase::Defeat) {
            break;
        }

        if b.turn >= max_turns {
            break;
        }

        // Advance to next Player turn
        let pev = b.resolve_turn_start(data, Side::Player);
        counter.observe_turn_events(&pev);
        b.check_end();
    }

    debug_assert_eq!(
        counter.stray_unit_hits, counter.stray_unit_hit_events,
        "stray round unit strikes must match HitVia::Stray UnitHit events"
    );

    let outcome = match b.phase {
        Phase::Victory => BenchOutcomeKind::HearthWin,
        Phase::Defeat => BenchOutcomeKind::HearthLoss,
        Phase::Player | Phase::Alien => BenchOutcomeKind::Timeout,
    };

    let post = b.resolve_post_battle_outcome(&mut soldiers);
    let victory = post.victory;
    let kills = post.kills;
    let hearth_kia = post.kia;
    let hearth_lost_alive = post.lost_alive.len() as u32;
    let live_captured = post.live_captured;
    let loot = post.loot;
    let hearth_unconscious = b
        .units
        .iter()
        .filter(|u| u.is_hearth_soldier() && !u.alive && u.is_stun_knockout())
        .count() as u32;
    let hearth_wounded = b
        .units
        .iter()
        .filter(|u| {
            u.is_hearth_soldier()
                && (u.alive || u.is_stun_knockout())
                && (u.hp < u.max_hp || u.wounds > 0)
        })
        .count() as u32;

    let total_species = b.units.iter().filter(|u| u.is_alien_species()).count() as u32;
    let cinders_spawned = total_species.saturating_sub(aliens_deployed);
    let aliens_stunned_captured = if victory {
        live_captured.len() as u32
    } else {
        b.units
            .iter()
            .filter(|u| u.is_alien_species() && !b.is_non_capturable_species(u) && !u.alive && u.is_stun_knockout())
            .count() as u32
    };
    let wild_remaining = b
        .units
        .iter()
        .filter(|u| {
            u.is_alien_species()
                && u.alive
                && (u.side == Side::Wild || (victory && u.mind_controlled && b.is_non_capturable_species(u)))
        })
        .count() as u32;
    let aliens_remaining = (aliens_deployed + cinders_spawned)
        .saturating_sub(kills)
        .saturating_sub(aliens_stunned_captured)
        .saturating_sub(wild_remaining);

    let friendly_fire_incidents = b
        .incidents
        .iter()
        .filter(|inc| inc.kind == IncidentKind::FriendlyFire)
        .count() as u32;
    let stray_kill_incidents = b
        .incidents
        .iter()
        .filter(|inc| inc.kind == IncidentKind::StrayKill)
        .count() as u32;
    let panics = b.units.iter().map(|u| u.times_panicked).sum();
    let rolls = b.dice.take_log();
    counter.finish_coverage(&b, &rolls, underwater);
    let cov = &mut counter.coverage;
    cov.add("Cinder born", cinders_spawned);
    cov.add("soldier killed", hearth_kia);
    for (_, kind) in &post.lost_alive {
        cov.hit(match kind {
            LostKind::LeftBehind => "soldier lost: left behind",
            LostKind::Taken => "soldier lost: taken",
            LostKind::Abducted => "soldier lost: abducted",
        });
    }
    cov.add("enemy captured alive", aliens_stunned_captured);
    match outcome {
        BenchOutcomeKind::HearthWin => cov.hit("battle won"),
        BenchOutcomeKind::HearthLoss => cov.hit("battle lost"),
        BenchOutcomeKind::Timeout => {}
    }

    let summary = SingleBattleSummary {
        battle_number,
        tier,
        underwater,
        outcome,
        turns: b.turn,
        shots_fired: b.shots_fired,
        aimed_hits: b.hits,
        cover_hits_friend: counter.cover_hits_friend,
        cover_hits_scenery: counter.cover_hits_scenery,
        stray_rounds: counter.stray_rounds,
        stray_unit_hits: counter.stray_unit_hits,
        friendly_fire_incidents,
        stray_kill_incidents,
        overwatch_reaction_shots: b.reaction_shots,
        hearth_deployed,
        hearth_kia,
        hearth_lost_alive,
        hearth_unconscious,
        hearth_wounded,
        aliens_deployed,
        cinders_spawned,
        aliens_killed: kills,
        aliens_stunned_captured,
        wild_remaining,
        aliens_remaining,
        wild_turns: counter.wild_turns,
        bloat_bursts: counter.bloat_bursts,
        choke_stuns: counter.choke_stuns,
        maul_spikes_broken: counter.maul_spikes_broken,
        corpses_eaten: counter.corpses_eaten,
        radar_reveals: counter.radar_reveals,
        panics,
        spine_or_nacre_recovered: loot.spine_or_nacre,
        glow_or_brine_recovered: loot.glow_or_brine,
        slag_recovered: loot.slag,
        gorger_meat_recovered: loot.gorger_meat,
        glow_pools_collected: loot.pool_tiles_collected,
        logged_rolls: rolls.len(),
        coverage: counter.coverage,
    };
    (summary, rolls)
}

/// Executes a full multi-battle headless benchmark run from `cfg`.
pub fn run_bench(cfg: &BenchConfig) -> BenchReport {
    let data = GameData::load();
    run_bench_with_data(&data, cfg)
}

/// Same as `run_bench`, reusing an already-loaded `GameData` (fast for multi-test suites).
pub fn run_bench_with_data(data: &GameData, cfg: &BenchConfig) -> BenchReport {
    let mut setup_dice = Dice::from_seed(cfg.seed);
    let mut next_id = 1usize;

    let mut hearth_wins = 0u32;
    let mut hearth_losses = 0u32;
    let mut timeouts = 0u32;
    let mut total_turns = 0u32;
    let mut shots_fired = 0u32;
    let mut aimed_hits = 0u32;
    let mut cover_hits_friend = 0u32;
    let mut cover_hits_scenery = 0u32;
    let mut stray_rounds = 0u32;
    let mut stray_unit_hits = 0u32;
    let mut friendly_fire_incidents = 0u32;
    let mut stray_kill_incidents = 0u32;
    let mut overwatch_reaction_shots = 0u32;
    let mut hearth_kia = 0u32;
    let mut hearth_lost_alive = 0u32;
    let mut hearth_unconscious = 0u32;
    let mut hearth_wounded = 0u32;
    let mut cinders_spawned = 0u32;
    let mut aliens_killed = 0u32;
    let mut aliens_stunned_captured = 0u32;
    let mut wild_remaining = 0u32;
    let mut wild_turns = 0u32;
    let mut bloat_bursts = 0u32;
    let mut choke_stuns = 0u32;
    let mut maul_spikes_broken = 0u32;
    let mut corpses_eaten = 0u32;
    let mut radar_reveals = 0u32;
    let mut panics = 0u32;
    let mut spine_or_nacre_recovered = 0i32;
    let mut glow_or_brine_recovered = 0i32;
    let mut slag_recovered = 0i32;
    let mut gorger_meat_recovered = 0i32;
    let mut glow_pools_collected = 0u32;
    let mut total_logged_rolls = 0usize;
    let mut battles = Vec::with_capacity(cfg.battles);
    let mut calibration = Calibration::default();
    let mut coverage = Coverage::default();

    for idx in 0..cfg.battles {
        let battle_number = (idx + 1) as u32;
        let tier = cfg.tier.unwrap_or((idx as u32 % 6) + 1);
        let (mut soldiers, spec) = build_bench_setup(
            data,
            &mut setup_dice,
            &mut next_id,
            battle_number,
            tier,
            cfg.underwater,
        );
        let fx_seed = BENCH_FX_SEED ^ (battle_number as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        if cfg.skill != BenchSkill::Legacy {
            issue_skill_loadout(data, &mut soldiers, cfg.underwater);
        }
        let (summary, rolls) = run_single_battle_as(
            data,
            cfg.seed,
            battle_number,
            soldiers,
            spec,
            cfg.max_turns,
            fx_seed,
            cfg.skill,
            cfg.plain_soldiers,
        );

        match summary.outcome {
            BenchOutcomeKind::HearthWin => hearth_wins += 1,
            BenchOutcomeKind::HearthLoss => hearth_losses += 1,
            BenchOutcomeKind::Timeout => timeouts += 1,
        }
        total_turns += summary.turns;
        shots_fired += summary.shots_fired;
        aimed_hits += summary.aimed_hits;
        cover_hits_friend += summary.cover_hits_friend;
        cover_hits_scenery += summary.cover_hits_scenery;
        stray_rounds += summary.stray_rounds;
        stray_unit_hits += summary.stray_unit_hits;
        friendly_fire_incidents += summary.friendly_fire_incidents;
        stray_kill_incidents += summary.stray_kill_incidents;
        overwatch_reaction_shots += summary.overwatch_reaction_shots;
        hearth_kia += summary.hearth_kia;
        hearth_lost_alive += summary.hearth_lost_alive;
        hearth_unconscious += summary.hearth_unconscious;
        hearth_wounded += summary.hearth_wounded;
        cinders_spawned += summary.cinders_spawned;
        aliens_killed += summary.aliens_killed;
        aliens_stunned_captured += summary.aliens_stunned_captured;
        wild_remaining += summary.wild_remaining;
        wild_turns += summary.wild_turns;
        bloat_bursts += summary.bloat_bursts;
        choke_stuns += summary.choke_stuns;
        maul_spikes_broken += summary.maul_spikes_broken;
        corpses_eaten += summary.corpses_eaten;
        radar_reveals += summary.radar_reveals;
        panics += summary.panics;
        spine_or_nacre_recovered += summary.spine_or_nacre_recovered;
        glow_or_brine_recovered += summary.glow_or_brine_recovered;
        slag_recovered += summary.slag_recovered;
        gorger_meat_recovered += summary.gorger_meat_recovered;
        glow_pools_collected += summary.glow_pools_collected;
        total_logged_rolls += summary.logged_rolls;
        calibration.add_rolls(&rolls);
        coverage.merge(&summary.coverage);
        battles.push(summary);
    }

    let mean_turns = if cfg.battles > 0 {
        total_turns as f64 / cfg.battles as f64
    } else {
        0.0
    };
    let hit_rate_pct = if shots_fired > 0 {
        aimed_hits as f64 * 100.0 / shots_fired as f64
    } else {
        0.0
    };

    BenchReport {
        seed: cfg.seed,
        underwater: cfg.underwater,
        tier: cfg.tier,
        max_turns: cfg.max_turns,
        skill: cfg.skill,
        battles_run: cfg.battles,
        hearth_wins,
        hearth_losses,
        timeouts,
        total_turns,
        mean_turns,
        shots_fired,
        aimed_hits,
        hit_rate_pct,
        cover_hits_friend,
        cover_hits_scenery,
        stray_rounds,
        stray_unit_hits,
        friendly_fire_incidents,
        stray_kill_incidents,
        overwatch_reaction_shots,
        hearth_kia,
        hearth_lost_alive,
        hearth_unconscious,
        hearth_wounded,
        cinders_spawned,
        aliens_killed,
        aliens_stunned_captured,
        wild_remaining,
        wild_turns,
        bloat_bursts,
        choke_stuns,
        maul_spikes_broken,
        corpses_eaten,
        radar_reveals,
        panics,
        spine_or_nacre_recovered,
        glow_or_brine_recovered,
        slag_recovered,
        gorger_meat_recovered,
        glow_pools_collected,
        total_logged_rolls,
        battles,
        calibration,
        coverage,
    }
}

/// Formats `report` as a plain-English human-readable summary table for terminal output.
pub fn format_bench_report(r: &BenchReport) -> String {
    let theatre = if r.underwater {
        "Underwater (Undertow)"
    } else {
        "Surface (Landfall)"
    };
    let tier_desc = match r.tier {
        Some(t) => format!("Fixed tier {}", t),
        None => "Cycling tiers 1 to 6".to_string(),
    };
    let cover_total = r.cover_hits_friend + r.cover_hits_scenery;
    let skill_line = match r.skill {
        BenchSkill::Legacy => String::new(),
        s => format!("Squad skill:              {}\n", s.as_str()),
    };
    format!(
        "\
DEFENDING EARTH — HEADLESS TACTICAL TEST BENCH
Seed:                     {} (0x{:X})
Theatre:                  {}
{}Tier schedule:            {} (turn cap {})
Battles run:              {}
Hearth outcomes:          {} wins, {} losses, {} timeouts
Mean turns per battle:    {:.2} ({} total turns)
Shots fired:              {}
Aimed hits:               {} ({:.1}% hit rate)
Cover hits:               {} ({} friendly unit, {} scenery)
Stray rounds:             {} ({} stray unit hits, {} stray kills)
Friendly-fire incidents:  {}
Overwatch reaction shots: {}
Hearth casualties:        {} KIA, {} lost alive, {} unconscious, {} wounded survivors
Enemy casualties:         {} killed, {} stunned or captured (+{} Cinders calved, {} wild left)
Creature activity:        {} wild turns, {} Bloat bursts ({} choke stuns), {} spikes broken, {} corpses eaten, {} radar reveals
Panics:                   {}
Salvage recovered:        {} structure, {} power, {} Slag, {} Gorger meat ({} Glow pools)
Total logged dice rolls:  {}
",
        r.seed,
        r.seed,
        theatre,
        skill_line,
        tier_desc,
        r.max_turns,
        r.battles_run,
        r.hearth_wins,
        r.hearth_losses,
        r.timeouts,
        r.mean_turns,
        r.total_turns,
        r.shots_fired,
        r.aimed_hits,
        r.hit_rate_pct,
        cover_total,
        r.cover_hits_friend,
        r.cover_hits_scenery,
        r.stray_rounds,
        r.stray_unit_hits,
        r.stray_kill_incidents,
        r.friendly_fire_incidents,
        r.overwatch_reaction_shots,
        r.hearth_kia,
        r.hearth_lost_alive,
        r.hearth_unconscious,
        r.hearth_wounded,
        r.aliens_killed,
        r.aliens_stunned_captured,
        r.cinders_spawned,
        r.wild_remaining,
        r.wild_turns,
        r.bloat_bursts,
        r.choke_stuns,
        r.maul_spikes_broken,
        r.corpses_eaten,
        r.radar_reveals,
        r.panics,
        r.spine_or_nacre_recovered,
        r.glow_or_brine_recovered,
        r.slag_recovered,
        r.gorger_meat_recovered,
        r.glow_pools_collected,
        r.total_logged_rolls,
    )
}

/// Shown odds against rolled results, one row per roll label and band.
pub fn format_calibration(c: &Calibration) -> String {
    let mut out = String::from("\nSHOWN AGAINST ROLLED (percent checks only)\n");
    let _ = writeln!(out, "{:<22} {:>7} {:>7} {:>7} {:>10} {:>7}", "label", "shown", "tries", "passes", "expected", "z");
    let mut flags = 0;
    for (&(label, band), b) in &c.buckets {
        let shown = if band >= 100 { "100".to_string() } else { format!("{}-{}", band, band + 9) };
        let _ = write!(
            out,
            "{:<22} {:>7} {:>7} {:>7} {:>10.1} {:>7.2}",
            label, shown, b.tries, b.passes, b.expected(), b.z()
        );
        if b.flagged() {
            flags += 1;
            out.push_str("  FLAGGED");
        }
        if b.impossible > 0 {
            let _ = write!(out, " ({} impossible results)", b.impossible);
        }
        out.push('\n');
    }
    let _ = writeln!(
        out,
        "Flagged: {} (|z| over {} with at least {} tries, or a sure thing that came up wrong)",
        flags, CALIBRATION_MAX_Z, CALIBRATION_MIN_TRIES
    );
    let left: Vec<String> = c.left_out.iter().map(|(label, n)| format!("{} ({})", label, n)).collect();
    let _ = writeln!(out, "Left out, no odds: {}", left.join(", "));
    out
}

/// Every event in `COVERAGE_EVENTS` with its count over the run.
pub fn format_coverage(c: &Coverage) -> String {
    let mut out = String::from("\nEVENT COVERAGE\n");
    for (name, &n) in COVERAGE_EVENTS.iter().zip(c.0.iter()) {
        let _ = write!(out, "{:<30} {:>7}", name, n);
        if n == 0 {
            out.push_str("  NEVER FIRED");
        }
        out.push('\n');
    }
    out
}

/// The text `--bench` prints: the reports asked for, in a fixed order.
pub fn format_bench_output(r: &BenchReport, sections: BenchSections) -> String {
    let mut out = String::new();
    if sections.summary {
        out.push_str(&format_bench_report(r));
    }
    if sections.calibration {
        out.push_str(&format_calibration(&r.calibration));
    }
    if sections.coverage {
        out.push_str(&format_coverage(&r.coverage));
    }
    out
}

/// `bench_report_to_json`, plus the `calibration` and `coverage` keys when asked for.
pub fn bench_report_to_json_with(r: &BenchReport, sections: BenchSections) -> String {
    let base = bench_report_to_json(r);
    if !sections.calibration && !sections.coverage {
        return base;
    }
    let Ok(serde_json::Value::Object(mut doc)) = serde_json::from_str(&base) else { return base };
    if sections.calibration {
        let buckets: Vec<serde_json::Value> = r
            .calibration
            .buckets
            .iter()
            .map(|(&(label, band), b)| {
                serde_json::json!({
                    "label": label,
                    "shown_from": band,
                    "tries": b.tries,
                    "passes": b.passes,
                    "expected": b.expected(),
                    "z": b.z(),
                    "impossible": b.impossible,
                    "flagged": b.flagged(),
                })
            })
            .collect();
        doc.insert("calibration".into(), serde_json::json!({
            "buckets": buckets,
            "left_out": r.calibration.left_out.iter().map(|(k, v)| (k.to_string(), serde_json::Value::from(*v))).collect::<serde_json::Map<_, _>>(),
        }));
    }
    if sections.coverage {
        let events: Vec<serde_json::Value> = COVERAGE_EVENTS
            .iter()
            .zip(r.coverage.0.iter())
            .map(|(name, &count)| serde_json::json!({ "event": name, "count": count }))
            .collect();
        doc.insert("coverage".into(), events.into());
    }
    serde_json::to_string_pretty(&serde_json::Value::Object(doc)).unwrap_or(base)
}

/// Serializes `report` to pretty-printed JSON (`--bench-out`).
pub fn bench_report_to_json(r: &BenchReport) -> String {
    let battle_rows: Vec<serde_json::Value> = r
        .battles
        .iter()
        .map(|b| {
            let mut m = serde_json::Map::new();
            m.insert("battle_number".into(), b.battle_number.into());
            m.insert("tier".into(), b.tier.into());
            m.insert("underwater".into(), b.underwater.into());
            m.insert("outcome".into(), b.outcome.as_str().into());
            m.insert("turns".into(), b.turns.into());
            m.insert("shots_fired".into(), b.shots_fired.into());
            m.insert("aimed_hits".into(), b.aimed_hits.into());
            m.insert("cover_hits_friend".into(), b.cover_hits_friend.into());
            m.insert("cover_hits_scenery".into(), b.cover_hits_scenery.into());
            m.insert("stray_rounds".into(), b.stray_rounds.into());
            m.insert("stray_unit_hits".into(), b.stray_unit_hits.into());
            m.insert("friendly_fire_incidents".into(), b.friendly_fire_incidents.into());
            m.insert("stray_kill_incidents".into(), b.stray_kill_incidents.into());
            m.insert("overwatch_reaction_shots".into(), b.overwatch_reaction_shots.into());
            m.insert("hearth_deployed".into(), b.hearth_deployed.into());
            m.insert("hearth_kia".into(), b.hearth_kia.into());
            m.insert("hearth_lost_alive".into(), b.hearth_lost_alive.into());
            m.insert("hearth_unconscious".into(), b.hearth_unconscious.into());
            m.insert("hearth_wounded".into(), b.hearth_wounded.into());
            m.insert("aliens_deployed".into(), b.aliens_deployed.into());
            m.insert("cinders_spawned".into(), b.cinders_spawned.into());
            m.insert("aliens_killed".into(), b.aliens_killed.into());
            m.insert("aliens_stunned_captured".into(), b.aliens_stunned_captured.into());
            m.insert("wild_remaining".into(), b.wild_remaining.into());
            m.insert("aliens_remaining".into(), b.aliens_remaining.into());
            m.insert("wild_turns".into(), b.wild_turns.into());
            m.insert("bloat_bursts".into(), b.bloat_bursts.into());
            m.insert("choke_stuns".into(), b.choke_stuns.into());
            m.insert("maul_spikes_broken".into(), b.maul_spikes_broken.into());
            m.insert("corpses_eaten".into(), b.corpses_eaten.into());
            m.insert("radar_reveals".into(), b.radar_reveals.into());
            m.insert("panics".into(), b.panics.into());
            m.insert("spine_or_nacre_recovered".into(), b.spine_or_nacre_recovered.into());
            m.insert("glow_or_brine_recovered".into(), b.glow_or_brine_recovered.into());
            m.insert("slag_recovered".into(), b.slag_recovered.into());
            m.insert("gorger_meat_recovered".into(), b.gorger_meat_recovered.into());
            m.insert("glow_pools_collected".into(), b.glow_pools_collected.into());
            m.insert("logged_rolls".into(), b.logged_rolls.into());
            serde_json::Value::Object(m)
        })
        .collect();

    let mut doc = serde_json::Map::new();
    doc.insert("seed".into(), r.seed.into());
    doc.insert("seed_hex".into(), format!("0x{:X}", r.seed).into());
    doc.insert("underwater".into(), r.underwater.into());
    doc.insert("tier".into(), match r.tier {
        Some(t) => t.into(),
        None => serde_json::Value::Null,
    });
    doc.insert("max_turns".into(), r.max_turns.into());
    if r.skill != BenchSkill::Legacy {
        doc.insert("skill".into(), r.skill.as_str().into());
    }
    doc.insert("battles_run".into(), r.battles_run.into());
    doc.insert("hearth_wins".into(), r.hearth_wins.into());
    doc.insert("hearth_losses".into(), r.hearth_losses.into());
    doc.insert("timeouts".into(), r.timeouts.into());
    doc.insert("total_turns".into(), r.total_turns.into());
    doc.insert("mean_turns".into(), ((r.mean_turns * 1000.0).round() / 1000.0).into());
    doc.insert("shots_fired".into(), r.shots_fired.into());
    doc.insert("aimed_hits".into(), r.aimed_hits.into());
    doc.insert("hit_rate_pct".into(), ((r.hit_rate_pct * 100.0).round() / 100.0).into());
    doc.insert("cover_hits".into(), serde_json::json!({
        "total": r.cover_hits_friend + r.cover_hits_scenery,
        "friend": r.cover_hits_friend,
        "scenery": r.cover_hits_scenery,
    }));
    doc.insert("stray_rounds".into(), r.stray_rounds.into());
    doc.insert("stray_unit_hits".into(), r.stray_unit_hits.into());
    doc.insert("friendly_fire_incidents".into(), r.friendly_fire_incidents.into());
    doc.insert("stray_kill_incidents".into(), r.stray_kill_incidents.into());
    doc.insert("overwatch_reaction_shots".into(), r.overwatch_reaction_shots.into());
    doc.insert("hearth_kia".into(), r.hearth_kia.into());
    doc.insert("hearth_lost_alive".into(), r.hearth_lost_alive.into());
    doc.insert("hearth_unconscious".into(), r.hearth_unconscious.into());
    doc.insert("hearth_wounded".into(), r.hearth_wounded.into());
    doc.insert("cinders_spawned".into(), r.cinders_spawned.into());
    doc.insert("aliens_killed".into(), r.aliens_killed.into());
    doc.insert("aliens_stunned_captured".into(), r.aliens_stunned_captured.into());
    doc.insert("wild_remaining".into(), r.wild_remaining.into());
    doc.insert("wild_turns".into(), r.wild_turns.into());
    doc.insert("bloat_bursts".into(), r.bloat_bursts.into());
    doc.insert("choke_stuns".into(), r.choke_stuns.into());
    doc.insert("maul_spikes_broken".into(), r.maul_spikes_broken.into());
    doc.insert("corpses_eaten".into(), r.corpses_eaten.into());
    doc.insert("radar_reveals".into(), r.radar_reveals.into());
    doc.insert("panics".into(), r.panics.into());
    doc.insert("spine_or_nacre_recovered".into(), r.spine_or_nacre_recovered.into());
    doc.insert("glow_or_brine_recovered".into(), r.glow_or_brine_recovered.into());
    doc.insert("slag_recovered".into(), r.slag_recovered.into());
    doc.insert("gorger_meat_recovered".into(), r.gorger_meat_recovered.into());
    doc.insert("glow_pools_collected".into(), r.glow_pools_collected.into());
    doc.insert("total_logged_rolls".into(), r.total_logged_rolls.into());
    doc.insert("battles".into(), serde_json::Value::Array(battle_rows));
    serde_json::to_string_pretty(&serde_json::Value::Object(doc)).unwrap_or_else(|_| "{}".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn svec(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn cli_parser_handles_defaults_flags_and_errors() {
        // Non-bench invocations return Ok(None) so normal windowed flags pass straight through.
        assert_eq!(parse_bench_args(&svec(&["defending_earth"])), Ok(None));
        assert_eq!(
            parse_bench_args(&svec(&["defending_earth", "--seed", "99", "--demo", "tactical"])),
            Ok(None)
        );

        // Bare `--bench` uses deterministic default seed and 20 battles.
        let cfg = parse_bench_args(&svec(&["defending_earth", "--bench"]))
            .expect("valid")
            .expect("some");
        assert_eq!(cfg.battles, DEFAULT_BENCH_BATTLES);
        assert_eq!(cfg.seed, DEFAULT_BENCH_SEED);
        assert_eq!(cfg.tier, None);
        assert!(!cfg.underwater);
        assert_eq!(cfg.max_turns, DEFAULT_BENCH_MAX_TURNS);
        assert_eq!(cfg.out_path, None);

        // `--bench` followed immediately by another `--` flag also defaults to 20 battles.
        let cfg2 = parse_bench_args(&svec(&[
            "defending_earth",
            "--bench",
            "--seed",
            "0x42",
            "--bench-tier",
            "4",
            "--bench-sea",
            "--bench-max-turns",
            "25",
            "--bench-out",
            "/tmp/test_bench.json",
        ]))
        .expect("valid")
        .expect("some");
        assert_eq!(cfg2.battles, 20);
        assert_eq!(cfg2.seed, 0x42);
        assert_eq!(cfg2.tier, Some(4));
        assert!(cfg2.underwater);
        assert_eq!(cfg2.max_turns, 25);
        assert_eq!(cfg2.out_path.as_deref(), Some("/tmp/test_bench.json"));

        // Invalid options return clean errors.
        assert!(parse_bench_args(&svec(&["defending_earth", "--bench-sea"])).is_err());
        assert!(parse_bench_args(&svec(&["defending_earth", "--bench", "0"])).is_err());
        assert!(parse_bench_args(&svec(&["defending_earth", "--bench", "10", "--bench-tier", "7"])).is_err());
        assert!(parse_bench_args(&svec(&["defending_earth", "--bench", "10", "--bench-tier", "0"])).is_err());
        assert!(parse_bench_args(&svec(&["defending_earth", "--bench", "10", "--bench-max-turns", "0"])).is_err());
        assert!(parse_bench_args(&svec(&["defending_earth", "--bench", "10", "--bench-bogus"])).is_err());
    }

    #[test]
    fn identical_seeds_reproduce_identical_reports_and_differ_across_seeds() {
        let data = GameData::load();
        let cfg_a = BenchConfig {
            battles: 6,
            seed: 4242,
            tier: None,
            underwater: false,
            max_turns: 30,
            out_path: None,
            skill: BenchSkill::Legacy,
            plain_soldiers: false,
        };
        let rep_a1 = run_bench_with_data(&data, &cfg_a);
        let rep_a2 = run_bench_with_data(&data, &cfg_a);
        assert_eq!(rep_a1, rep_a2);
        assert_eq!(bench_report_to_json(&rep_a1), bench_report_to_json(&rep_a2));

        let cfg_b = BenchConfig { seed: 4243, ..cfg_a };
        let rep_b = run_bench_with_data(&data, &cfg_b);
        assert_ne!(rep_a1, rep_b);
    }

    #[test]
    fn single_battle_has_zero_fx_stream_dependency() {
        let data = GameData::load();
        let mut setup_a = Dice::from_seed(777);
        let mut id_a = 1usize;
        let (soldiers_a, spec_a) = build_bench_setup(&data, &mut setup_a, &mut id_a, 1, 3, false);

        let mut setup_b = Dice::from_seed(777);
        let mut id_b = 1usize;
        let (soldiers_b, spec_b) = build_bench_setup(&data, &mut setup_b, &mut id_b, 1, 3, false);

        let (sum_1, rolls_1) =
            run_single_battle_headless(&data, 777, 1, soldiers_a, spec_a, 35, 0x0000_0001);
        let (sum_2, rolls_2) =
            run_single_battle_headless(&data, 777, 1, soldiers_b, spec_b, 35, 0xFFFF_EEEE_DDDD_CCCC);

        assert_eq!(sum_1, sum_2, "visual fx_seed must never alter tactical rules or outcomes");
        assert_eq!(rolls_1.len(), rolls_2.len());
        for (ra, rb) in rolls_1.iter().zip(rolls_2.iter()) {
            assert_eq!(
                (&ra.who, ra.what, ra.odds, ra.roll, ra.passed),
                (&rb.who, rb.what, rb.odds, rb.roll, rb.passed)
            );
        }
    }

    #[test]
    fn multi_battle_accounting_invariants_hold_on_land_and_underwater() {
        let data = GameData::load();
        for (underwater, seed) in [(false, 101u64), (true, 202u64)] {
            let cfg = BenchConfig {
                battles: 6,
                seed,
                tier: None,
                underwater,
                max_turns: 35,
                out_path: None,
                skill: BenchSkill::Legacy,
            plain_soldiers: false,
            };
            let rep = run_bench_with_data(&data, &cfg);

            assert_eq!(
                rep.battles_run,
                (rep.hearth_wins + rep.hearth_losses + rep.timeouts) as usize
            );
            assert_eq!(rep.battles.len(), 6);
            assert!(rep.shots_fired > 0, "expected shots fired in 6 battles");
            assert!(rep.total_logged_rolls > 0, "expected logged rule rolls");
            assert!(rep.aimed_hits <= rep.shots_fired);
            assert!(rep.stray_unit_hits <= rep.stray_rounds);

            let mut sum_rolls = 0usize;
            let mut sum_turns = 0u32;
            for (idx, b) in rep.battles.iter().enumerate() {
                assert_eq!(b.tier, (idx as u32 % 6) + 1);
                assert_eq!(b.underwater, underwater);
                assert!(b.turns >= 1 && b.turns <= cfg.max_turns);
                assert_eq!(b.hearth_deployed, 8);
                assert!(b.hearth_kia + b.hearth_unconscious <= b.hearth_deployed);
                assert!(b.hearth_kia + b.hearth_lost_alive <= b.hearth_deployed);
                assert!(b.hearth_wounded <= b.hearth_deployed - b.hearth_kia);
                assert_eq!(
                    b.aliens_deployed + b.cinders_spawned,
                    b.aliens_killed + b.aliens_stunned_captured + b.wild_remaining + b.aliens_remaining
                );
                if b.outcome == BenchOutcomeKind::HearthWin {
                    assert_eq!(b.aliens_remaining, 0);
                    assert_eq!(b.hearth_lost_alive, 0);
                }
                if b.outcome == BenchOutcomeKind::HearthLoss {
                    assert_eq!(b.hearth_kia + b.hearth_lost_alive, b.hearth_deployed);
                }
                assert!(b.aimed_hits + b.cover_hits_friend + b.cover_hits_scenery + b.stray_rounds <= b.shots_fired);
                sum_rolls += b.logged_rolls;
                sum_turns += b.turns;
            }
            assert_eq!(sum_rolls, rep.total_logged_rolls);
            assert_eq!(sum_turns, rep.total_turns);

            // Confirm text and JSON formatters produce well-formed output.
            let text = format_bench_report(&rep);
            assert!(text.contains("DEFENDING EARTH — HEADLESS TACTICAL TEST BENCH"));
            let json_str = bench_report_to_json(&rep);
            let parsed: serde_json::Value =
                serde_json::from_str(&json_str).expect("bench JSON must parse");
            assert_eq!(parsed["battles_run"].as_u64(), Some(6));
            assert_eq!(parsed["underwater"].as_bool(), Some(underwater));
        }
    }

    #[test]
    fn fixed_tier_and_turn_cap_timeout_behave_deterministically() {
        let data = GameData::load();
        let cfg = BenchConfig {
            battles: 3,
            seed: 909,
            tier: Some(5),
            underwater: true,
            max_turns: 1,
            out_path: None,
            skill: BenchSkill::Legacy,
            plain_soldiers: false,
        };
        let rep = run_bench_with_data(&data, &cfg);
        assert_eq!(rep.battles_run, 3);
        for b in &rep.battles {
            assert_eq!(b.tier, 5);
            assert!(b.underwater);
            assert_eq!(b.turns, 1);
        }
        assert_eq!(rep.hearth_wins + rep.hearth_losses + rep.timeouts, 3);
    }

    #[test]
    fn bench_defeat_accounting_separates_kia_from_abducted_and_taken_without_double_counting() {
        let data = GameData::load();
        let mut setup_dice = Dice::from_seed(0xC0DE_5001);
        let mut next_id = 1usize;
        let (mut soldiers, spec) = build_bench_setup(&data, &mut setup_dice, &mut next_id, 1, 2, false);
        let mut b = Battle::new_headless(&data, 0xC0DE_5001, 1, &soldiers, spec, 0xBEEF);

        // 8 deployed soldiers on a non-withdrawn defeat:
        // - 3 KIA (hp = 0, alive = false)
        // - 2 stun-unconscious -> Abducted (hp > 0, stun = max_hp, alive = false)
        // - 2 Reach-controlled -> Taken (hp > 0, side = Side::Alien, mind_controlled = true)
        // - 1 conscious stranded -> LeftBehind (hp > 0, alive = true)
        let player_indices: Vec<usize> = b
            .units
            .iter()
            .enumerate()
            .filter(|(_, u)| !u.is_alien_roster())
            .map(|(idx, _)| idx)
            .collect();
        assert_eq!(player_indices.len(), 8);

        for &u in &player_indices[0..3] {
            b.units[u].hp = 0;
            b.units[u].alive = false;
        }
        for &u in &player_indices[3..5] {
            b.units[u].hp = 12;
            b.units[u].stun = b.units[u].max_hp;
            b.units[u].alive = false;
        }
        for &u in &player_indices[5..7] {
            b.units[u].hp = 20;
            b.units[u].side = Side::Alien;
            b.units[u].mind_controlled = true;
            b.units[u].alive = true;
        }
        b.units[player_indices[7]].hp = 18;
        b.units[player_indices[7]].alive = true;
        b.phase = Phase::Defeat;

        let post = b.resolve_post_battle_outcome(&mut soldiers);
        let hearth_unconscious = b
            .units
            .iter()
            .filter(|u| !u.is_alien_roster() && !u.alive && u.is_stun_knockout())
            .count() as u32;
        assert_eq!(post.kia, 3);
        assert_eq!(post.lost_alive.len(), 5);
        assert_eq!(post.lost, 8);
        assert_eq!(hearth_unconscious, 2);
        assert!(post.kia + hearth_unconscious <= 8, "KIA must never double-count stun-unconscious soldiers");
        assert_eq!(post.kia + post.lost_alive.len() as u32, 8);
    }

    #[test]
    fn calibration_flags_a_rigged_bucket_and_passes_a_fair_one() {
        let roll = |what, odds, passed| Roll {
            who: "t".to_string(),
            what,
            odds: Some(odds),
            roll: 0,
            passed: Some(passed),
        };
        let mut rolls = Vec::new();
        for i in 0..100 {
            rolls.push(roll("fair", 50, i % 2 == 0));
            rolls.push(roll("rigged", 55, i % 10 != 0));
        }
        rolls.push(roll("sure", 100, false));
        rolls.push(roll("never", 0, true));
        rolls.push(Roll { who: "t".to_string(), what: "damage", odds: None, roll: 4, passed: None });
        let mut c = Calibration::default();
        c.add_rolls(&rolls);

        let fair = &c.buckets[&("fair", 50)];
        assert_eq!((fair.tries, fair.passes, fair.odds_sum), (100, 50, 5000));
        assert!(fair.z().abs() < 0.001 && !fair.flagged());
        let rigged = &c.buckets[&("rigged", 50)];
        assert_eq!((rigged.tries, rigged.passes), (100, 90));
        assert!(rigged.z() > CALIBRATION_MAX_Z && rigged.flagged());
        assert!(c.buckets[&("sure", 100)].flagged());
        assert!(c.buckets[&("never", 0)].flagged());
        assert_eq!(c.left_out.get("damage"), Some(&1));
        let text = format_calibration(&c);
        assert_eq!(text.matches("  FLAGGED").count(), 3);
    }

    #[test]
    fn coverage_lists_every_event_name_once_and_marks_zeroes() {
        let mut names = COVERAGE_EVENTS.to_vec();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), COVERAGE_EVENTS.len());

        let mut c = Coverage::default();
        c.add("wild turn", 3);
        let text = format_coverage(&c);
        for name in COVERAGE_EVENTS {
            let lines: Vec<&str> = text.lines().filter(|l| l.starts_with(&format!("{:<30} ", name))).collect();
            assert_eq!(lines.len(), 1, "{}", name);
            assert_eq!(lines[0].ends_with("NEVER FIRED"), name != "wild turn", "{}", name);
        }

        // A real run counts what the summary counts.
        let data = GameData::load();
        let rep = run_bench_with_data(&data, &BenchConfig { battles: 3, seed: 11, ..BenchConfig::default() });
        let count = |name: &str| rep.coverage.0[COVERAGE_EVENTS.iter().position(|e| *e == name).unwrap()];
        assert_eq!(count("stray round"), rep.stray_rounds);
        assert_eq!(count("cover hit on scenery"), rep.cover_hits_scenery);
        assert_eq!(count("reaction shot"), rep.overwatch_reaction_shots);
        assert_eq!(count("battle won"), rep.hearth_wins);
        assert_eq!(count("battle lost"), rep.hearth_losses);
    }

    #[test]
    fn default_report_is_unchanged_by_the_new_flag() {
        let args = |extra: &[&str]| {
            let mut args = svec(&["defending_earth", "--bench", "2", "--seed", "5"]);
            args.extend(svec(extra));
            args
        };
        let parse = |extra: &[&str]| parse_bench_args(&args(extra)).map(|c| c.expect("bench"));
        let plain = parse(&[]).expect("valid");
        assert_eq!(plain, parse(&["--bench-report", "all"]).expect("valid"));
        let off = bench_sections(&args(&[]));
        assert_eq!(off, bench_sections(&args(&["--bench-report", "summary"])));
        assert_eq!(bench_sections(&args(&["--bench-report", "calibration,coverage"])),
            BenchSections { summary: false, calibration: true, coverage: true });
        assert!(parse(&["--bench-report", "bogus"]).is_err());
        assert!(parse(&["--bench-report"]).is_err());

        let rep = run_bench(&plain);
        assert_eq!(format_bench_output(&rep, off), format_bench_report(&rep));
        assert_eq!(bench_report_to_json_with(&rep, off), bench_report_to_json(&rep));
        assert!(!bench_report_to_json(&rep).contains("\"calibration\""));

        let all = bench_sections(&args(&["--bench-report", "all"]));
        assert!(format_bench_output(&rep, all).starts_with(&format_bench_report(&rep)));
        let json: serde_json::Value = serde_json::from_str(&bench_report_to_json_with(&rep, all)).expect("json");
        assert!(json["calibration"]["buckets"].is_array() && json["coverage"].is_array());
    }

    fn open_field(data: &GameData) -> Battle {
        let mut setup = Dice::from_seed(31);
        let mut next_id = 1usize;
        let (soldiers, spec) = build_bench_setup(data, &mut setup, &mut next_id, 1, 1, false);
        let mut b = Battle::new_headless(data, 31, 1, &soldiers, spec, 1);
        for t in b.tiles.iter_mut() {
            t.obstacle = 0;
            t.h = 0;
        }
        b
    }

    #[test]
    fn careful_never_fires_through_a_friend() {
        let data = GameData::load();
        let mut b = open_field(&data);
        let enemy = b.units.iter().position(|u| u.side == Side::Alien).expect("an alien");
        for (j, u) in b.units.iter_mut().enumerate() {
            u.alive = j <= 1 || j == enemy;
        }
        for (j, x) in [(0, 5), (1, 8), (enemy, 11)] {
            (b.units[j].x, b.units[j].y) = (x as f32, 10.0);
        }
        let visible = [(enemy, 6.0)];
        assert!(friend_in_line(&b, &data, 0, enemy));
        assert_eq!(skill_target(&b, &data, 0, &CAREFUL, &visible), None);
        assert_eq!(skill_target(&b, &data, 0, &AVERAGE, &visible), Some((enemy, 6.0)));
        assert_eq!(skill_target(&b, &data, 0, &CARELESS, &visible), Some((enemy, 6.0)));

        // With the friend out of the way the careful player takes the target.
        b.units[1].y = 16.0;
        assert_eq!(skill_target(&b, &data, 0, &CAREFUL, &visible), Some((enemy, 6.0)));
    }

    #[test]
    fn careless_never_goes_on_overwatch() {
        let data = GameData::load();
        for seed in 0..3u64 {
            let mut setup = Dice::from_seed(seed);
            let mut next_id = 1usize;
            let (soldiers, spec) = build_bench_setup(&data, &mut setup, &mut next_id, 1, 1, false);
            let mut b = Battle::new_headless(&data, seed, 1, &soldiers, spec, 1);
            let mut memory = SkillMemory::default();
            let mut counter = RoundEventCounter::default();
            for _ in 0..3 {
                step_skill_turn(&mut b, &data, &CARELESS, &mut memory, &mut counter);
                assert!(b.units.iter().all(|u| u.side != Side::Player || !u.overwatch));
                b.resolve_turn_start(&data, Side::Alien);
                while b.resolve_alien_side_step(&data).is_some() {}
                b.resolve_turn_start(&data, Side::Player);
            }
        }
    }

    #[test]
    fn each_skill_is_deterministic_for_a_seed() {
        let data = GameData::load();
        for (name, skill) in [
            ("careless", BenchSkill::Careless),
            ("average", BenchSkill::Average),
            ("careful", BenchSkill::Careful),
        ] {
            let cfg = parse_bench_args(&svec(&["x", "--bench", "4", "--seed", "4242", "--bench-skill", name]))
                .expect("valid")
                .expect("bench");
            assert_eq!(cfg.skill, skill);
            let a = run_bench_with_data(&data, &cfg);
            assert_eq!(a, run_bench_with_data(&data, &cfg), "{}", name);
            assert!(format_bench_report(&a).contains(&format!("Squad skill:              {}\n", name)));
        }
        assert!(parse_bench_args(&svec(&["x", "--bench", "--bench-skill", "legacy"])).is_err());
        assert!(parse_bench_args(&svec(&["x", "--bench", "--bench-skill"])).is_err());
    }
}
