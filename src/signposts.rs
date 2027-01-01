//! Wave 28 (`Package 7a & 7b`): Five campaign signposts, mission goals (`EliminateAll`, `Rescue`,
//! `Scripted`), Batch `1..=3` `kind = 11` Human Worker state & `Empath` disguise reveal, and
//! Soldier Pool face-privacy guard (`is_pool_private`).

use crate::data::{LostSoldier, Strength};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MissionGoal {
    #[default]
    EliminateAll,
    Rescue { min_saved: u8 },
    Scripted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd,Ord, Hash)]
pub enum SignpostId {
    FirstWords,
    TheSplitVote,
    TheSameFace,
    RollCall,
    TheOpenDoor,
}

impl SignpostId {
    pub fn story_flag(self) -> &'static str {
        match self {
            Self::FirstWords => "SIGNPOST_FIRST_WORDS",
            Self::TheSplitVote => "SIGNPOST_SPLIT_VOTE",
            Self::TheSameFace => "SIGNPOST_SAME_FACE",
            Self::RollCall => "SIGNPOST_ROLL_CALL",
            Self::TheOpenDoor => "SIGNPOST_OPEN_DOOR",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::FirstWords => "FIRST WORDS",
            Self::TheSplitVote => "THE SPLIT VOTE",
            Self::TheSameFace => "THE SAME FACE",
            Self::RollCall => "ROLL CALL",
            Self::TheOpenDoor => "THE OPEN DOOR",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignpostShape {
    StoryScreen { title: String, lines: Vec<String> },
    ArmNextBattleMoment(SignpostId),
    SpawnMission { id: SignpostId, site_name: String, goal: MissionGoal },
    TriggerBaseInteriorBattle { id: SignpostId, site_name: String },
}

pub fn build_first_words_lines(squad: &[String], logs: &[String]) -> Vec<String> {
    let mut tok = Vec::new();
    for s in squad.iter().chain(logs.iter()) {
        for r in s.split(|c: char| !c.is_alphanumeric() && c != '-' && c != '\'') {
            let t = r.trim_matches(|c: char| c == '-' || c == '\'');
            if t.len() >= 3 && !tok.iter().any(|x: &String| x.eq_ignore_ascii_case(t)) {
                tok.push(t.to_string());
            }
        }
    }
    if tok.is_empty() {
        tok.extend(["HEARTH", "SECTOR", "HOLD"].into_iter().map(str::to_string));
    }
    let p = |i: usize| tok[i % tok.len()].as_str();
    vec![
        format!("{}... {}?", p(0), p(1)),
        format!("{}. {}.", p(2), p(0)),
        format!("{} — {} — {}", p(1), p(3), p(2)),
        format!("{}... {}", p(3), p(4)),
    ]
}

/// Pool-face privacy (`Package 7a / 10a`): personal Soldier Pool operatives (`pool_id.is_some()`)
/// are never mass-cloned across `THE SAME FACE` enemy squads.
pub fn is_pool_private(lost: &LostSoldier) -> bool {
    lost.history.pool_id.is_some()
}

/// Picks the highest-ranked non-recovered procedural `LostSoldier` (`!is_pool_private`) for
/// `THE SAME FACE`. Returns `None` if only pool-private or already-recovered soldiers exist.
pub fn select_same_face_template(lost: &[LostSoldier]) -> Option<&LostSoldier> {
    let mut best: Option<&LostSoldier> = None;
    for c in lost {
        if is_pool_private(c) || c.worker_stunned_recovery == Some(true) {
            continue;
        }
        if best.is_none_or(|b| c.rank > b.rank) {
            best = Some(c);
        }
    }
    best
}

#[allow(clippy::too_many_arguments)]
pub fn evaluate_signpost_triggers(
    has_live_capture: bool,
    studied_regent: bool,
    lost: &[LostSoldier],
    worker_batch: u8,
    high_infection: bool,
    fired: impl Fn(&str) -> bool,
    squad_names: &[String],
    recent_logs: &[String],
) -> Vec<(SignpostId, SignpostShape)> {
    let mut out = Vec::new();
    if has_live_capture && !fired(SignpostId::FirstWords.story_flag()) {
        out.push((
            SignpostId::FirstWords,
            SignpostShape::StoryScreen {
                title: SignpostId::FirstWords.title().into(),
                lines: build_first_words_lines(squad_names, recent_logs),
            },
        ));
    }
    if studied_regent && !fired(SignpostId::TheSplitVote.story_flag()) {
        out.push((
            SignpostId::TheSplitVote,
            SignpostShape::ArmNextBattleMoment(SignpostId::TheSplitVote),
        ));
    }
    if select_same_face_template(lost).is_some() && !fired(SignpostId::TheSameFace.story_flag()) {
        out.push((
            SignpostId::TheSameFace,
            SignpostShape::SpawnMission {
                id: SignpostId::TheSameFace,
                site_name: "SIGNAL ECHO // THE SAME FACE".into(),
                goal: MissionGoal::EliminateAll,
            },
        ));
    }
    if worker_batch >= 2 && !fired(SignpostId::RollCall.story_flag()) {
        out.push((
            SignpostId::RollCall,
            SignpostShape::SpawnMission {
                id: SignpostId::RollCall,
                site_name: "RELAY YARD // ROLL CALL".into(),
                goal: MissionGoal::Rescue { min_saved: 3 },
            },
        ));
    }
    if high_infection && !fired(SignpostId::TheOpenDoor.story_flag()) {
        out.push((
            SignpostId::TheOpenDoor,
            SignpostShape::TriggerBaseInteriorBattle {
                id: SignpostId::TheOpenDoor,
                site_name: "BASE INTERIOR // THE OPEN DOOR".into(),
            },
        ));
    }
    out
}

pub fn check_mission_goal(
    goal: MissionGoal,
    hostiles_alive: usize,
    civilians_saved: u8,
    civilians_alive_on_field: u8,
    scripted_done: bool,
) -> Option<bool> {
    match goal {
        MissionGoal::EliminateAll => (hostiles_alive == 0).then_some(true),
        MissionGoal::Rescue { min_saved } => {
            if civilians_saved >= min_saved && hostiles_alive == 0 {
                Some(true)
            } else if civilians_saved.saturating_add(civilians_alive_on_field) < min_saved {
                Some(false)
            } else if hostiles_alive == 0 {
                Some(civilians_saved.saturating_add(civilians_alive_on_field) >= min_saved)
            } else {
                None
            }
        }
        MissionGoal::Scripted => scripted_done.then_some(true),
    }
}

pub fn worker_batch_for_progress(soldiers_read: usize, months_elapsed: u32) -> u8 {
    if soldiers_read == 0 {
        0
    } else if months_elapsed >= 6 || soldiers_read >= 5 {
        3
    } else if months_elapsed >= 3 || soldiers_read >= 2 {
        2
    } else {
        1
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorkerUnitState {
    pub batch: u8,
    pub disguised_as_civilian: bool,
    pub clinging_to_unit: Option<usize>,
    pub revealed: bool,
}

pub const WORKER_BREAK_FREE_TU: i32 = 14;
pub const ORDER_CIVILIAN_TO_CRAFT_TU: i32 = 8;
pub const EMPATH_REVEAL_RADIUS_TILES: i32 = 10;

pub fn initial_worker_state(batch: u8) -> WorkerUnitState {
    let disguised = batch >= 3;
    WorkerUnitState {
        batch,
        disguised_as_civilian: disguised,
        clinging_to_unit: None,
        revealed: !disguised,
    }
}

/// Checks whether a soldier with `Strength::Empath` reveals a disguised Batch-3 worker within
/// `EMPATH_REVEAL_RADIUS_TILES` (`dist_squared <= 100`) and clear LOS.
pub fn empath_reveals_disguised_worker(
    strength: Strength,
    dist_squared: i32,
    has_los: bool,
    st: &WorkerUnitState,
) -> bool {
    strength == Strength::Empath
        && has_los
        && dist_squared <= EMPATH_REVEAL_RADIUS_TILES * EMPATH_REVEAL_RADIUS_TILES
        && st.disguised_as_civilian
        && !st.revealed
}

pub fn reveal_disguised_worker(st: &mut WorkerUnitState) {
    st.disguised_as_civilian = false;
    st.revealed = true;
}

pub fn apply_worker_cling(_worker_idx: usize, target_idx: usize, st: &mut WorkerUnitState) -> i32 {
    st.clinging_to_unit = Some(target_idx);
    reveal_disguised_worker(st);
    18
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{Look, LostKind, Rng, SoldierHistory, Stats};

    fn fake_lost(id: usize, rank: u8, pool_id: Option<u64>) -> LostSoldier {
        let mut r = Rng::new(id as u64 + 10);
        LostSoldier {
            id,
            name: format!("Operative-{id}"),
            look: Look::random(&mut r),
            stats: Stats::recruit(&mut r),
            rank,
            missions: 2,
            kills: 3,
            history: SoldierHistory {
                pool_id,
                ..SoldierHistory::default()
            },
            kind: LostKind::Taken,
            mission_name: "SECTOR".into(),
            worker_stunned_recovery: None,
        }
    }

    #[test]
    fn signposts_pool_privacy_goals_and_empath_reveal() {
        let pool_op = fake_lost(1, 5, Some(99));
        let proc_low = fake_lost(2, 2, None);
        let proc_high = fake_lost(3, 4, None);
        assert!(is_pool_private(&pool_op));
        assert!(!is_pool_private(&proc_high));
        // Pool-private rank 5 is excluded; procedural rank 4 is chosen.
        let list = [pool_op, proc_low, proc_high];
        assert_eq!(select_same_face_template(&list).unwrap().id, 3);

        assert!(build_first_words_lines(&[], &[])[0].contains("HEARTH"));
        assert_eq!(
            evaluate_signpost_triggers(true, true, &list, 2, true, |_| false, &[], &[]).len(),
            5
        );
        assert_eq!(
            check_mission_goal(MissionGoal::Rescue { min_saved: 3 }, 2, 1, 1, false),
            Some(false)
        );
        assert_eq!(
            check_mission_goal(MissionGoal::Rescue { min_saved: 3 }, 0, 2, 1, false),
            Some(true)
        );
        assert_eq!(worker_batch_for_progress(1, 6), 3);

        let mut w = initial_worker_state(3);
        assert!(w.disguised_as_civilian && !w.revealed);
        assert!(empath_reveals_disguised_worker(Strength::Empath, 64, true, &w));
        assert!(!empath_reveals_disguised_worker(Strength::Empath, 144, true, &w));
        reveal_disguised_worker(&mut w);
        assert!(!w.disguised_as_civilian && w.revealed);

        let mut w2 = initial_worker_state(1);
        assert_eq!(apply_worker_cling(0, 2, &mut w2), 18);
        assert_eq!(w2.clinging_to_unit, Some(2));
        assert_eq!((WORKER_BREAK_FREE_TU, ORDER_CIVILIAN_TO_CRAFT_TU), (14, 8));
    }
}
