//! Window-free headless tactical test bench (`--bench`).
//!
//! Runs full tactical battles using the exact same `GameData`, `Dice`, and
//! Slice 1–5 `Battle` rule methods as the windowed game, without opening an
//! X11/OpenGL window or loading fonts, textures, or audio.
use std::path::Path;

use crate::data::{Cat, GameData, Month, Soldier, tu_cost};
use crate::debrief_ui::parse_seed_input;
use crate::dice::{Dice, Roll};
use crate::tactical::{
    Battle, CoverKind, GroundShotEvent, HitVia, IncidentKind, MoveEvent, Phase, RADAR_SCAN_RADIUS,
    RADAR_SCAN_TU, ReachAction, ReachEvent, RoundOutcome, ShotEvent, ShotMode, Side, Struck, TH,
    TW, ThrowEvent, TurnEvent, alien_def,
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
}

#[derive(Clone, Debug, PartialEq)]
pub struct BenchReport {
    pub seed: u64,
    pub underwater: bool,
    pub tier: Option<u32>,
    pub max_turns: u32,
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
    pub report_digest_hex: String,
    pub battles: Vec<SingleBattleSummary>,
}

/// Parses command-line arguments to detect `--bench` mode before any window opens.
/// Returns `Ok(None)` when `--bench` is not requested, `Ok(Some(cfg))` when valid,
/// or `Err(reason)` on malformed `--bench*` arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillBenchConfig {
    pub battles: usize,
    pub seed: u64,
    pub tier: Option<u32>,
    pub underwater: bool,
    pub max_turns: u32,
    pub skill: crate::skill_bots::SkillSelection,
    pub out_path: Option<String>,
}

/// Parses `--bench [N] --skill <rookie|regular|veteran|commander|all>` CLI invocations
/// (Carbon `F-9`: rejects empty or `--`-prefixed flag values on `--skill` and `--bench-out`).
pub fn parse_skill_bench_args(args: &[String]) -> Result<Option<SkillBenchConfig>, String> {
    let has_skill = args.iter().skip(1).any(|a| a == "--skill");
    if !has_skill {
        return Ok(None);
    }
    let has_bench = args.iter().skip(1).any(|a| a == "--bench");
    if !has_bench {
        return Err("--skill requires --bench".to_string());
    }
    let mut battles = DEFAULT_BENCH_BATTLES;
    let mut seed = DEFAULT_BENCH_SEED;
    let mut tier = None;
    let mut underwater = false;
    let mut max_turns = DEFAULT_BENCH_MAX_TURNS;
    let mut skill_opt: Option<crate::skill_bots::SkillSelection> = None;
    let mut out_path = None;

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
                        battles = n;
                        i += 2;
                        continue;
                    }
                }
                i += 1;
            }
            "--skill" => {
                let Some(val) = args.get(i + 1) else {
                    return Err("--skill requires rookie|regular|veteran|commander|all".to_string());
                };
                if val.is_empty() || val.starts_with("--") {
                    return Err("--skill requires rookie|regular|veteran|commander|all".to_string());
                }
                let parsed = crate::skill_bots::SkillSelection::parse(val).ok_or_else(|| {
                    format!("--skill expects rookie|regular|veteran|commander|all, got '{}'", val)
                })?;
                skill_opt = Some(parsed);
                i += 2;
            }
            "--seed" => {
                let Some(val) = args.get(i + 1) else {
                    return Err("--seed requires a numeric seed value".to_string());
                };
                let parsed = parse_seed_input(val)
                    .ok_or_else(|| format!("--seed expects decimal or 0x hex u64, got '{}'", val))?;
                seed = parsed;
                i += 2;
            }
            "--bench-tier" => {
                let Some(val) = args.get(i + 1) else {
                    return Err("--bench-tier requires a tier in 1..=6".to_string());
                };
                let t = val
                    .parse::<u32>()
                    .map_err(|_| format!("--bench-tier expects 1..=6, got '{}'", val))?;
                if !(1..=6).contains(&t) {
                    return Err(format!("--bench-tier must be in 1..=6, got {}", t));
                }
                tier = Some(t);
                i += 2;
            }
            "--bench-sea" => {
                underwater = true;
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
                max_turns = mt;
                i += 2;
            }
            "--bench-out" => {
                let Some(val) = args.get(i + 1) else {
                    return Err("--bench-out requires an output JSON file path".to_string());
                };
                if val.is_empty() || val.starts_with("--") {
                    return Err("--bench-out requires an output JSON file path".to_string());
                }
                out_path = Some(val.clone());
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
    let skill = skill_opt.ok_or_else(|| "--skill requires a tier value".to_string())?;
    Ok(Some(SkillBenchConfig {
        battles,
        seed,
        tier,
        underwater,
        max_turns,
        skill,
        out_path,
    }))
}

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

/// Parses `--bench-campaigns [N]` CLI invocations (`--seed <S>`, `--bench-out <PATH>`).
pub fn parse_campaign_bench_args(
    args: &[String],
) -> Result<Option<crate::campaign_bench::CampaignBenchConfig>, String> {
    if !args.iter().skip(1).any(|a| a == "--bench-campaigns") {
        return Ok(None);
    }
    let mut cfg = crate::campaign_bench::CampaignBenchConfig::default();
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--bench-campaigns" => {
                if let Some(next) = args.get(i + 1) {
                    if !next.starts_with("--") {
                        let n = next.parse::<usize>().map_err(|_| {
                            format!("--bench-campaigns expects a positive integer, got '{next}'")
                        })?;
                        if n == 0 {
                            return Err("--bench-campaigns count must be at least 1".to_string());
                        }
                        cfg.campaigns = n;
                        i += 2;
                        continue;
                    }
                }
                i += 1;
            }
            "--seed" => {
                let Some(val) = args.get(i + 1) else {
                    return Err("--seed requires a numeric seed value".to_string());
                };
                let parsed = parse_seed_input(val)
                    .ok_or_else(|| format!("--seed cannot parse '{val}'"))?;
                cfg.seed = parsed;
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
            other if other.starts_with("--bench") => {
                return Err(format!("unknown campaign bench flag '{other}'"));
            }
            _ => {
                i += 1;
            }
        }
    }
    Ok(Some(cfg))
}

fn fnv1a64_hex(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Entry hook called at the top of `fn main()` before `macroquad::Window::from_config`.
/// Returns `Some(exit_code)` if `--bench` or `--bench-campaigns` handled the invocation, or `None` for normal windowed launch.
pub fn parse_agent_play_args(args: &[String]) -> Result<Option<u64>, String> {
    if !args.iter().any(|a| a == "--agent-play") {
        return Ok(None);
    }
    let mut seed = DEFAULT_BENCH_SEED;
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--agent-play" => {
                i += 1;
            }
            "--seed" => {
                let raw = args.get(i + 1).ok_or("--seed requires a value")?;
                seed = parse_seed_input(raw).ok_or_else(|| format!("invalid --seed '{raw}'"))?;
                i += 2;
            }
            other => return Err(format!("unknown --agent-play flag '{other}'")),
        }
    }
    Ok(Some(seed))
}

/// Runs a deterministic window-free tactical session reading `AgentOrder` lines from `input`
/// and writing plain-text state observations to `output` (`--agent-play`).
pub fn run_agent_play_session<R: std::io::BufRead, W: std::io::Write>(
    seed: u64,
    mut input: R,
    mut output: W,
) -> std::io::Result<()> {
    let data = GameData::load();
    let mut camp_dice = Dice::from_seed(seed);
    let mut next_id = 1usize;
    let mut soldiers: Vec<Soldier> = (0..4)
        .map(|_| make_soldier_with_dice(&mut camp_dice, &mut next_id, &data))
        .collect();
    for s in &mut soldiers {
        s.assigned = true;
    }
    let aliens: Vec<u8> = (0..4)
        .map(|_| roll_alien_with_dice(&mut camp_dice, false, 1))
        .collect();
    let spec = MissionSpec {
        name: "AGENT-PLAY // SECTOR 01".into(),
        lat: 39.7,
        lon: -104.9,
        underwater: false,
        raid: false,
        biome: 0,
        aliens,
        tier: 1,
        site: None,
        reward: 150_000,
        final_mission: false,
        month: Month::May,
        minute_of_day: 780,
        kind: crate::MissionKind::Normal,
        gravity: crate::EARTH_GRAVITY,
    };
    let mut b = Battle::new_headless(&data, seed, 1, &soldiers, spec, BENCH_FX_SEED);
    writeln!(
        output,
        "AGENT_PLAY READY seed={} turn={} phase={:?} squad={} hostiles={}",
        seed,
        b.turn,
        b.phase,
        b.alive_players(),
        b.alive_aliens()
    )?;
    let mut line = String::new();
    loop {
        if matches!(b.phase, Phase::Victory | Phase::Defeat) {
            writeln!(
                output,
                "BATTLE_END phase={:?} turn={} shots={} hits={}",
                b.phase, b.turn, b.shots_fired, b.hits
            )?;
            break;
        }
        line.clear();
        let n = input.read_line(&mut line)?;
        if n == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        match crate::stories_and_agent::parse_agent_order(trimmed) {
            Err(e) => writeln!(output, "ERR {e}")?,
            Ok(crate::stories_and_agent::AgentOrder::Quit) => {
                writeln!(output, "BYE turn={}", b.turn)?;
                break;
            }
            Ok(crate::stories_and_agent::AgentOrder::Look) => {
                writeln!(
                    output,
                    "STATE turn={} phase={:?} alive_players={} alive_aliens={} flares={} mines={} husks={}",
                    b.turn,
                    b.phase,
                    b.alive_players(),
                    b.alive_aliens(),
                    b.sky_flare_zones.len(),
                    b.armed_trip_mines.len(),
                    b.husk_nodes.iter().filter(|h| !h.neutralised && !h.burst).count()
                )?;
            }
            Ok(crate::stories_and_agent::AgentOrder::Units) => {
                for (idx, u) in b.units.iter().enumerate() {
                    if !u.alive {
                        continue;
                    }
                    let (ux, uy) = (u.x.round() as i32, u.y.round() as i32);
                    let vis = u.side == Side::Player
                        || (ux >= 0 && uy >= 0 && ux < TW && uy < TH && b.tiles[(uy * TW + ux) as usize].visible);
                    if vis {
                        writeln!(
                            output,
                            "UNIT {} side={:?} name=\"{}\" pos=({},{}) hp={}/{} tu={:.0}",
                            idx, u.side, u.name, ux, uy, u.hp, u.max_hp, u.tu
                        )?;
                    }
                }
            }
            Ok(crate::stories_and_agent::AgentOrder::Move { unit, x, y }) => {
                if unit < b.units.len() && b.units[unit].side == Side::Player && b.units[unit].alive {
                    let start = (b.units[unit].x.round() as i32, b.units[unit].y.round() as i32);
                    let p = b.path_to(start, (x, y), b.units[unit].tu);
                    let mev = b.resolve_move(&data, unit, &p);
                    writeln!(output, "OK move steps={} events={}", p.len(), mev.len())?;
                } else {
                    writeln!(output, "ERR invalid player unit")?;
                }
            }
            Ok(crate::stories_and_agent::AgentOrder::Shoot { unit, target, mode }) => {
                let sm = match mode {
                    "aim" => ShotMode::Aimed,
                    "auto" => ShotMode::Auto,
                    _ => ShotMode::Snap,
                };
                let sev = b.resolve_shot(&data, unit, target, sm);
                writeln!(output, "OK shoot events={}", sev.len())?;
            }
            Ok(crate::stories_and_agent::AgentOrder::Overwatch { unit }) => {
                if unit < b.units.len() && b.units[unit].side == Side::Player && b.can_overwatch(&data, unit) {
                    b.units[unit].overwatch = true;
                    writeln!(output, "OK overwatch unit={unit}")?;
                } else {
                    writeln!(output, "ERR cannot overwatch")?;
                }
            }
            Ok(crate::stories_and_agent::AgentOrder::Throw { unit, x, y, smoke }) => {
                let tev = b.resolve_throw(&data, unit, x, y, smoke);
                writeln!(output, "OK throw events={}", tev.len())?;
            }
            Ok(crate::stories_and_agent::AgentOrder::Flare { unit, x, y }) => {
                match b.resolve_launch_sky_flare(unit, x, y) {
                    Ok(z) => writeln!(output, "OK flare unit={unit} at=({},{}) turns={}", z.x, z.y, z.turns_left)?,
                    Err(e) => writeln!(output, "ERR {e}")?,
                }
            }
            Ok(crate::stories_and_agent::AgentOrder::Spray { unit, x, y }) => {
                match b.resolve_use_neutralising_spray(unit, x, y) {
                    Ok(r) => writeln!(output, "OK spray unit={unit} pools={} fires={}", r.pools_cleared, r.fires_quenched)?,
                    Err(e) => writeln!(output, "ERR {e}")?,
                }
            }
            Ok(crate::stories_and_agent::AgentOrder::Mine { unit, x, y }) => {
                match b.resolve_place_trip_mine(unit, x, y) {
                    Ok(m) => writeln!(output, "OK mine unit={unit} at=({},{}) power={}", m.x, m.y, m.power)?,
                    Err(e) => writeln!(output, "ERR {e}")?,
                }
            }
            Ok(crate::stories_and_agent::AgentOrder::Stim { unit }) => {
                let doses = b.units.get(unit).map(|u| u.status.stim_doses_used).unwrap_or(0);
                match b.resolve_use_combat_stim(unit, doses) {
                    Ok(out) => writeln!(
                        output,
                        "OK stim unit={unit} tu={:.0} stun={} morale={} doses={}",
                        out.new_tu, out.new_stun, out.new_morale, out.doses_used
                    )?,
                    Err(e) => writeln!(output, "ERR {e}")?,
                }
            }
            Ok(crate::stories_and_agent::AgentOrder::Evac { civilian }) => {
                if let Some(u) = b.units.get_mut(civilian) {
                    if u.alive && u.side == Side::Civilian {
                        u.status.ordered_to_craft = true;
                        writeln!(output, "OK evac civilian={civilian}")?;
                    } else {
                        writeln!(output, "ERR invalid civilian unit")?;
                    }
                } else {
                    writeln!(output, "ERR invalid civilian unit")?;
                }
            }
            Ok(crate::stories_and_agent::AgentOrder::Withdraw) => {
                let sum = b.resolve_withdraw();
                writeln!(output, "OK withdraw boarded={}", sum.boarded.len())?;
            }
            Ok(crate::stories_and_agent::AgentOrder::EndTurn) => {
                let _ = b.resolve_turn_start(Side::Alien);
                for ai in 0..b.units.len() {
                    if b.phase != Phase::Alien {
                        break;
                    }
                    if b.units[ai].alive && b.units[ai].side == Side::Alien {
                        let _ = b.resolve_creature_ai_step(&data, ai);
                    }
                }
                let _ = b.step_all_civilians_raid_ai();
                b.check_end();
                if b.phase == Phase::Alien {
                    let _ = b.resolve_turn_start(Side::Player);
                    b.check_end();
                }
                writeln!(output, "OK end_turn now_turn={} phase={:?}", b.turn, b.phase)?;
            }
        }
    }
    Ok(())
}

pub fn try_run_cli_from_env() -> Option<i32> {
    let args: Vec<String> = std::env::args().collect();
    match parse_agent_play_args(&args) {
        Ok(None) => {}
        Err(err) => {
            eprintln!("defending-earth --agent-play: {err}");
            return Some(2);
        }
        Ok(Some(seed)) => {
            let stdin = std::io::stdin();
            let stdout = std::io::stdout();
            return match run_agent_play_session(seed, stdin.lock(), stdout.lock()) {
                Ok(()) => Some(0),
                Err(e) => {
                    eprintln!("defending-earth --agent-play I/O error: {e}");
                    Some(1)
                }
            };
        }
    }
    match parse_campaign_bench_args(&args) {
        Ok(None) => {}
        Err(err) => {
            eprintln!("defending-earth --bench-campaigns: {err}");
            return Some(2);
        }
        Ok(Some(cfg)) => {
            let report = crate::campaign_bench::run_campaign_bench(&cfg);
            print!("{}", crate::campaign_bench::format_campaign_bench_report(&report));
            if let Some(out_path) = &cfg.out_path {
                let json = crate::campaign_bench::campaign_bench_report_to_json(&report);
                let p = Path::new(out_path);
                if let Some(parent) = p.parent() {
                    if !parent.as_os_str().is_empty() {
                        if let Err(e) = std::fs::create_dir_all(parent) {
                            eprintln!(
                                "defending-earth --bench-campaigns: cannot create '{}': {}",
                                parent.display(),
                                e
                            );
                            return Some(1);
                        }
                    }
                }
                if let Err(e) = std::fs::write(p, json) {
                    eprintln!(
                        "defending-earth --bench-campaigns: cannot write '{}': {}",
                        p.display(),
                        e
                    );
                    return Some(1);
                }
            }
            return Some(if report.all_gates_passed { 0 } else { 1 });
        }
    }
    match parse_skill_bench_args(&args) {
        Ok(None) => {}
        Err(err) => {
            eprintln!("defending-earth --bench --skill: {}", err);
            return Some(2);
        }
        Ok(Some(cfg)) => {
            let data = GameData::load();
            let report = match cfg.skill {
                crate::skill_bots::SkillSelection::All => {
                    crate::skill_bots::run_skill_calibration_matrix(
                        &data,
                        cfg.battles,
                        cfg.seed,
                        cfg.tier,
                        cfg.underwater,
                        cfg.max_turns,
                    )
                }
                crate::skill_bots::SkillSelection::Single(sk) => {
                    let row = crate::skill_bots::run_skill_tier_bench(
                        &data,
                        cfg.battles,
                        cfg.seed,
                        cfg.tier,
                        cfg.underwater,
                        cfg.max_turns,
                        sk,
                    );
                    crate::skill_bots::SkillMatrixReport {
                        seed: cfg.seed,
                        underwater: cfg.underwater,
                        tier: cfg.tier,
                        max_turns: cfg.max_turns,
                        battles_per_skill: cfg.battles,
                        tiers: vec![row],
                    }
                }
            };
            print!("{}", crate::skill_bots::format_skill_matrix_report(&report));
            if let Some(out_path) = &cfg.out_path {
                let json = crate::skill_bots::skill_matrix_report_to_json(&report);
                let p = Path::new(out_path);
                if let Some(parent) = p.parent() {
                    if !parent.as_os_str().is_empty() {
                        if let Err(e) = std::fs::create_dir_all(parent) {
                            eprintln!(
                                "defending-earth --bench --skill: cannot create '{}': {}",
                                parent.display(),
                                e
                            );
                            return Some(1);
                        }
                    }
                }
                if let Err(e) = std::fs::write(p, json) {
                    eprintln!(
                        "defending-earth --bench --skill: cannot write '{}': {}",
                        p.display(),
                        e
                    );
                    return Some(1);
                }
            }
            return Some(0);
        }
    }
    match parse_bench_args(&args) {
        Ok(None) => None,
        Err(err) => {
            eprintln!("defending-earth --bench: {}", err);
            Some(2)
        }
        Ok(Some(cfg)) => {
            let report = run_bench(&cfg);
            print!("{}", format_bench_report(&report));
            if let Some(out_path) = &cfg.out_path {
                let json = bench_report_to_json(&report);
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
pub(crate) struct RoundEventCounter {
    cover_hits_friend: u32,
    cover_hits_scenery: u32,
    stray_rounds: u32,
    stray_unit_hits: u32,
    stray_unit_hit_events: u32,
    bloat_bursts: u32,
    choke_stuns: u32,
    maul_spikes_broken: u32,
    corpses_eaten: u32,
    pub(crate) radar_reveals: u32,
    wild_turns: u32,
}

impl RoundEventCounter {
    pub(crate) fn observe_shots(&mut self, events: &[ShotEvent]) {
        for e in events {
            match *e {
                ShotEvent::Round { outcome, struck, .. } => match outcome {
                    RoundOutcome::Hit | RoundOutcome::NoStray => {}
                    RoundOutcome::CoverHit { cover } => match cover.kind {
                        CoverKind::Friend(_) => self.cover_hits_friend += 1,
                        CoverKind::Rock | CoverKind::Block | CoverKind::Crystal => {
                            self.cover_hits_scenery += 1
                        }
                        CoverKind::Smoke => {}
                    },
                    RoundOutcome::Stray { .. } => {
                        self.stray_rounds += 1;
                        if matches!(struck, Struck::Unit(_)) {
                            self.stray_unit_hits += 1;
                        }
                    }
                },
                ShotEvent::UnitHit { via: HitVia::Stray, .. } => {
                    self.stray_unit_hit_events += 1;
                }
                ShotEvent::BloatBurst { .. } => {
                    self.bloat_bursts += 1;
                }
                ShotEvent::SpikeBroken { .. } => {
                    self.maul_spikes_broken += 1;
                }
                _ => {}
            }
        }
    }

    pub(crate) fn observe_moves(&mut self, events: &[MoveEvent]) {
        for e in events {
            if let MoveEvent::ReactionShot { events: sev, .. } = e {
                self.observe_shots(sev);
            }
        }
    }

    pub(crate) fn observe_turn_events(&mut self, events: &[TurnEvent]) {
        for e in events {
            if matches!(e, TurnEvent::Choked { .. }) {
                self.choke_stuns += 1;
            }
        }
    }

    pub(crate) fn observe_explosions(&mut self, events: &[crate::tactical::ExplosionEvent]) {
        for e in events {
            match *e {
                crate::tactical::ExplosionEvent::BloatBurst { .. } => self.bloat_bursts += 1,
                crate::tactical::ExplosionEvent::SpikeBroken { .. } => self.maul_spikes_broken += 1,
                _ => {}
            }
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

pub(crate) fn build_bench_setup(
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
        raid: tier >= 4 && battle_number.is_multiple_of(3),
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
    };
    (soldiers, spec)
}

pub(crate) fn mode_tu_cost(data: &GameData, b: &Battle, unit_idx: usize, mode: ShotMode) -> Option<i32> {
    let u = b.units.get(unit_idx)?;
    let wd = data.weapons.get(u.weapon)?;
    let it = data.item(wd.game, wd.item);
    let acc = it.acc[mode.idx()] as i32;
    if acc <= 0 {
        return None;
    }
    Some(tu_cost(u.max_tu as i32, it.tu[mode.idx()]))
}

pub(crate) fn friendly_near_tile(b: &Battle, side: Side, tx: i32, ty: i32, safe_dist: f32) -> bool {
    let r2 = safe_dist * safe_dist;
    b.units.iter().any(|u| {
        u.alive
            && u.side == side
            && ((u.x - tx as f32).powi(2) + (u.y - ty as f32).powi(2)) <= r2
    })
}

/// True when a living squadmate stands directly on the integer Bresenham ray from `shooter` to `(tx, ty)`.
pub(crate) fn friend_on_ray(b: &Battle, shooter: usize, tx: i32, ty: i32) -> bool {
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

pub(crate) fn visible_enemies_for(b: &Battle, unit_idx: usize) -> Vec<(usize, f32)> {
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
            if !wd.infinite && b.units[i].ammo <= 0
                && b.resolve_reload(data, i) {
                    continue;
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
                if wd.cat == Cat::Launcher && (wd.infinite || b.units[i].ammo > 0)
                    && !friendly_near_tile(b, Side::Player, tx, ty, 4.5)
                        && !friend_on_ray(b, i, tx, ty)
                    {
                        let aimed_ok = mode_tu_cost(data, b, i, ShotMode::Aimed)
                            .map(|c| b.units[i].tu >= c as f32)
                            .unwrap_or(false);
                        let gmode = if aimed_ok { ShotMode::Aimed } else { ShotMode::Snap };
                        let gev = b.resolve_ground_shot(data, i, tx, ty, gmode);
                        for ge in &gev {
                            if let GroundShotEvent::Fired { explosion, .. } = ge {
                                counter.observe_explosions(explosion);
                            }
                        }
                        if gev.iter().any(|e| matches!(e, GroundShotEvent::Fired { .. })) {
                            b.check_end();
                            continue;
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
                    for te in &tev {
                        if let ThrowEvent::Thrown { explosion, .. } = te {
                            counter.observe_explosions(explosion);
                        }
                    }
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

/// Pure window-free alien AI step mirroring `Battle::update_ai` without the `0.40 s` screen pacing timer.
pub fn step_alien_ai_headless(b: &mut Battle, data: &GameData) {
    let mut dummy = RoundEventCounter::default();
    step_alien_ai_with_counter(b, data, &mut dummy);
}

pub(crate) fn step_wild_ai_with_counter(b: &mut Battle, data: &GameData, counter: &mut RoundEventCounter) {
    if b.phase != Phase::Alien {
        return;
    }
    counter.wild_turns += 1;
    let mut wi = 0usize;
    while wi < b.units.len() {
        if b.phase != Phase::Alien {
            break;
        }
        if b.units[wi].alive && b.units[wi].side == Side::Wild && b.units[wi].tu > 0.0 {
            let out = b.resolve_wild_unit_step(data, wi);
            counter.observe_moves(&out.moves);
            counter.observe_shots(&out.shots);
            counter.corpses_eaten += out.corpses_eaten.len() as u32;
            counter.observe_explosions(&out.explosions);
            b.compute_visibility();
            b.check_end();
        }
        wi += 1;
    }
}

pub(crate) fn step_alien_ai_with_counter(b: &mut Battle, data: &GameData, counter: &mut RoundEventCounter) {
    if b.phase != Phase::Alien {
        return;
    }
    let unit_len = b.units.len();
    for i in 0..unit_len {
        if b.phase != Phase::Alien {
            break;
        }
        if !b.units[i].alive || b.units[i].side != Side::Alien || b.units[i].tu <= 0.0 {
            continue;
        }
        let creature_out = b.resolve_creature_ai_step(data, i);
        if creature_out.handled {
            counter.observe_moves(&creature_out.moves);
            counter.observe_shots(&creature_out.shots);
            counter.corpses_eaten += creature_out.corpses_eaten.len() as u32;
            counter.observe_explosions(&creature_out.explosions);
            b.compute_visibility();
            b.check_end();
            if i < b.units.len() && b.units[i].alive && b.units[i].side == Side::Alien && b.can_overwatch(data, i) {
                b.units[i].overwatch = true;
            }
            continue;
        }

        let mut best: Option<(usize, f32)> = None;
        for j in 0..b.units.len() {
            if !matches!(b.units[j].side, Side::Player | Side::Wild) || !b.units[j].alive || b.units[j].status.buried {
                continue;
            }
            let d = ((b.units[j].x - b.units[i].x).powi(2) + (b.units[j].y - b.units[i].y).powi(2)).sqrt();
            if !b.los(
                b.units[i].x.round() as i32,
                b.units[i].y.round() as i32,
                b.units[j].x.round() as i32,
                b.units[j].y.round() as i32,
            ) {
                continue;
            }
            if best.map(|cur| d < cur.1).unwrap_or(true) {
                best = Some((j, d));
            }
        }

        let ak = alien_def(data, b.underwater, b.units[i].alien_kind as u8, b.mission.tier);
        if let Some((ti, dist)) = best {
            if b.units[i].psi_strength > 0 && b.units[i].psi_skill > 0 && b.units[i].tu >= 25.0 {
                let rev = b.resolve_reach(data, i, ti, ReachAction::Rout);
                if rev.iter().any(|e| matches!(e, ReachEvent::Rout { succeeded: true, .. })) {
                    if b.can_overwatch(data, i) {
                        b.units[i].overwatch = true;
                    }
                    continue;
                }
            }
            if ak.melee > 0 && dist <= 1.7 {
                let mev = b.resolve_melee(data, i, ti);
                counter.observe_shots(&mev);
                if mev.iter().any(|e| matches!(e, ShotEvent::Fired { .. })) {
                    b.compute_visibility();
                    b.check_end();
                    if b.units[i].alive && b.can_overwatch(data, i) {
                        b.units[i].overwatch = true;
                    }
                    continue;
                }
            }
            if b.units[i].grenades > 0
                && (3.5..=b.max_throw_range()).contains(&dist)
                && b.units[i].tu >= (b.units[i].max_tu / 4.0).max(1.0)
                && {
                    let n = b.units[i].name.clone();
                    b.dice.check(&n, "alien throws grenade", 50)
                }
            {
                let (tx, ty) = (b.units[ti].x.round() as i32, b.units[ti].y.round() as i32);
                let _ = b.resolve_throw(data, i, tx, ty, false);
                b.check_end();
                if b.units[i].alive && b.can_overwatch(data, i) {
                    b.units[i].overwatch = true;
                }
                continue;
            }
            if dist > 1.6
                && b.units[i].tu >= 12.0
                && {
                    let n = b.units[i].name.clone();
                    b.dice.check(&n, "alien moves closer", 40)
                }
            {
                let from = (b.units[i].x.round() as i32, b.units[i].y.round() as i32);
                let path = b.path_toward(
                    from,
                    (b.units[ti].x.round() as i32, b.units[ti].y.round() as i32),
                    b.units[i].tu * 0.6,
                );
                if !path.is_empty() {
                    let steps: Vec<(i32, i32)> = path.into_iter().take(3).collect();
                    let mev = b.resolve_move(data, i, &steps);
                    counter.observe_moves(&mev);
                    b.check_end();
                    if b.units[i].alive && b.can_overwatch(data, i) {
                        b.units[i].overwatch = true;
                    }
                    continue;
                }
            }
            let n = b.units[i].name.clone();
            if b.dice.check(&n, "alien fires", 78) {
                let wd = &data.weapons[b.units[i].weapon];
                let it = data.item(wd.game, wd.item);
                let mode = if it.acc[1] > 0 {
                    ShotMode::Snap
                } else if it.acc[0] > 0 {
                    ShotMode::Auto
                } else {
                    ShotMode::Aimed
                };
                let sev = b.resolve_shot(data, i, ti, mode);
                counter.observe_shots(&sev);
                if sev.iter().any(|e| matches!(e, ShotEvent::Fired { .. })) {
                    b.compute_visibility();
                    b.check_end();
                }
            }
        } else {
            let target = b
                .units
                .iter()
                .filter(|u| u.side == Side::Player && u.alive)
                .min_by(|a, c| {
                    let da = (a.x - b.units[i].x).powi(2) + (a.y - b.units[i].y).powi(2);
                    let dc = (c.x - b.units[i].x).powi(2) + (c.y - b.units[i].y).powi(2);
                    da.partial_cmp(&dc).unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|u| (u.x.round() as i32, u.y.round() as i32));
            if let Some((tx, ty)) = target {
                let from = (b.units[i].x.round() as i32, b.units[i].y.round() as i32);
                let path = b.path_toward(from, (tx, ty), b.units[i].tu);
                if !path.is_empty() {
                    let steps: Vec<(i32, i32)> = path.into_iter().take(4).collect();
                    let mev = b.resolve_move(data, i, &steps);
                    counter.observe_moves(&mev);
                    if !b.underwater && i < b.units.len() && b.units[i].alive && b.units[i].alien_kind == 1 {
                        b.kite_mark_visible_target(i);
                    }
                    b.check_end();
                }
            }
        }

        if b.units[i].alive && b.can_overwatch(data, i) {
            b.units[i].overwatch = true;
        }
    }

    if b.phase == Phase::Alien {
        for idx in 0..b.units.len() {
            if b.units[idx].side == Side::Alien && b.units[idx].alive && b.can_overwatch(data, idx) {
                b.units[idx].overwatch = true;
            }
        }
    }
}

/// Runs one self-contained headless battle and returns both its summary metrics and logged `Roll`s.
pub fn run_single_battle_headless(
    data: &GameData,
    campaign_seed: u64,
    battle_number: u32,
    mut soldiers: Vec<Soldier>,
    spec: MissionSpec,
    max_turns: u32,
    fx_seed: u64,
) -> (SingleBattleSummary, Vec<Roll>) {
    let tier = spec.tier;
    let underwater = spec.underwater;
    let mut b = Battle::new_headless(data, campaign_seed, battle_number, &soldiers, spec, fx_seed);
    debug_assert_eq!(b.tiles.len(), (TW * TH) as usize);

    let hearth_deployed = b.units.iter().filter(|u| u.is_hearth_soldier()).count() as u32;
    let aliens_deployed = b.units.iter().filter(|u| u.is_alien_species()).count() as u32;
    let mut counter = RoundEventCounter::default();

    b.check_end();
    while !matches!(b.phase, Phase::Victory | Phase::Defeat) {
        // Player half of the turn
        step_hearth_turn_headless(&mut b, data, &mut counter);
        b.check_end();
        if matches!(b.phase, Phase::Victory | Phase::Defeat) {
            break;
        }

        // Alien turn start (bleed, fire burn, choke stun, morale recovery, fear/bond hooks, panic)
        let aev = b.resolve_turn_start(Side::Alien);
        counter.observe_turn_events(&aev);
        b.check_end();
        if matches!(b.phase, Phase::Victory | Phase::Defeat) {
            break;
        }

        // Alien AI commands
        step_alien_ai_with_counter(&mut b, data, &mut counter);
        b.check_end();
        if matches!(b.phase, Phase::Victory | Phase::Defeat) {
            break;
        }

        // Wild sub-turn (broken-spike Mauls and Cinders hunt nearest non-Wild living unit)
        if b.has_wild_turn_units() {
            let wev = b.resolve_turn_start(Side::Wild);
            counter.observe_turn_events(&wev);
            b.check_end();
            if matches!(b.phase, Phase::Victory | Phase::Defeat) {
                break;
            }
            if b.alive_wild() > 0 {
                step_wild_ai_with_counter(&mut b, data, &mut counter);
                b.check_end();
                if matches!(b.phase, Phase::Victory | Phase::Defeat) {
                    break;
                }
            }
        }

        if b.turn >= max_turns {
            break;
        }

        // Advance to next Player turn
        let pev = b.resolve_turn_start(Side::Player);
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

    for idx in 0..cfg.battles {
        let battle_number = (idx + 1) as u32;
        let tier = cfg.tier.unwrap_or((idx as u32 % 6) + 1);
        let (soldiers, spec) = build_bench_setup(
            data,
            &mut setup_dice,
            &mut next_id,
            battle_number,
            tier,
            cfg.underwater,
        );
        let fx_seed = BENCH_FX_SEED ^ (battle_number as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let (summary, _rolls) = run_single_battle_headless(
            data,
            cfg.seed,
            battle_number,
            soldiers,
            spec,
            cfg.max_turns,
            fx_seed,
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

    let mut report = BenchReport {
        seed: cfg.seed,
        underwater: cfg.underwater,
        tier: cfg.tier,
        max_turns: cfg.max_turns,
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
        report_digest_hex: String::new(),
        battles,
    };
    let canonical_json = bench_report_to_json(&report);
    report.report_digest_hex = fnv1a64_hex(canonical_json.as_bytes());
    report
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
    format!(
        "\
DEFENDING EARTH — HEADLESS TACTICAL TEST BENCH
Seed:                     {} (0x{:X})
Theatre:                  {}
Tier schedule:            {} (turn cap {})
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
    fn parse_campaign_bench_args_parses_counts_seed_and_out_path() {
        let none = parse_campaign_bench_args(&["defending_earth".into(), "--bench".into(), "4".into()]).unwrap();
        assert!(none.is_none());

        let cfg = parse_campaign_bench_args(&[
            "defending_earth".into(),
            "--bench-campaigns".into(),
            "25".into(),
            "--seed".into(),
            "2027".into(),
            "--bench-out".into(),
            "out.json".into(),
        ])
        .unwrap()
        .expect("campaign bench config");
        assert_eq!(cfg.campaigns, 25);
        assert_eq!(cfg.seed, 2027);
        assert_eq!(cfg.out_path.as_deref(), Some("out.json"));
    }

    #[test]
    fn parse_skill_bench_args_enforces_carbon_f9_flag_validation() {
        let ok = parse_skill_bench_args(&svec(&[
            "defending_earth",
            "--bench",
            "8",
            "--skill",
            "all",
            "--seed",
            "2027",
            "--bench-out",
            "/tmp/skill_out/matrix.json",
        ]))
        .expect("valid")
        .expect("some");
        assert_eq!(ok.battles, 8);
        assert_eq!(ok.seed, 2027);
        assert_eq!(ok.skill, crate::skill_bots::SkillSelection::All);
        assert_eq!(ok.out_path.as_deref(), Some("/tmp/skill_out/matrix.json"));

        // Carbon F-9: missing/flag-prefixed `--bench-out` or `--skill` must error cleanly.
        assert!(parse_skill_bench_args(&svec(&["defending_earth", "--skill", "all"])).is_err());
        assert!(parse_skill_bench_args(&svec(&["defending_earth", "--bench", "4", "--skill", "--seed"])).is_err());
        assert!(parse_skill_bench_args(&svec(&[
            "defending_earth",
            "--bench",
            "4",
            "--skill",
            "veteran",
            "--bench-out",
            "--seed",
        ])).is_err());
        assert!(parse_skill_bench_args(&svec(&[
            "defending_earth",
            "--bench",
            "4",
            "--skill",
            "veteran",
            "--bench-out",
            "",
        ])).is_err());
    }
}
