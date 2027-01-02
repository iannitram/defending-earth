//! Wave 17a — End-to-End `1.0` Deterministic Soak & Integration Test Suite.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use macroquad::prelude::{Vec3, vec3};
use serde_json::json;

use defending_earth::bench::{BenchConfig, run_bench};
use defending_earth::breakable::{
    BreakableState, OnBreak, aabb_fits_footprint_2m, breakable_state_for_hp, prop_break_spec,
    step_breakable_damage,
};
use defending_earth::campaign_bench::{CampaignBenchConfig, run_campaign_bench};
use defending_earth::creatures_vis::{
    ACTIVE_SURFACE_CREATURE_KINDS, CreaturePose, cinder_side_m, human_worker_visual_spec,
    resolve_creature_pose, surface_creature_visual_spec,
};
use defending_earth::data::{CitationKind, GameData, LostKind, LostSoldier};
use defending_earth::design_tokens::{
    BORDER, FOCUS_RING, FocusGroup, INK, INK_MUTED, SURFACE, contrast_ratio, format_time_12h,
    layout_conflict_two_card_modal, layout_open_elsewhere_modal, rings_never_touch,
};
use defending_earth::dice::{Dice, DiceSnapshot};
use defending_earth::fx_lights::{FlashlightCandidate, HandFlareCandidate, arbitrate_lamps_q71};
use defending_earth::gfx::Lamp;
use defending_earth::make_soldier_with_dice;
use defending_earth::relay::{
    RelayBootOutcome, RelayPushOutcome, SaveRelaySession, should_disable_relay_for_args,
};
use defending_earth::saves::{
    BookOfCitations, IRON_MAN_SLOT, SaveEnvelope, SaveError, UserDataPaths,
};
use defending_earth::tactical::{
    ALIEN_KIND_HUMAN_WORKER, FEAR_DARK_MORALE_LOSS, LightSteadying, WorkerResolution,
    apply_worker_resolutions_to_lost_soldiers, captive_item_name, corpse_item_name,
    fear_of_dark_morale_loss,
};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("de_soak_1_0_{label}_{pid}_{id}"));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create isolated temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn temp_user_paths(tmp: &TempDir) -> UserDataPaths {
    let data_root = tmp.path().join("userdata");
    let fake_repo = tmp.path().join("repo");
    let fake_cwd = tmp.path().join("cwd");
    fs::create_dir_all(&data_root).unwrap();
    fs::create_dir_all(&fake_repo).unwrap();
    fs::create_dir_all(&fake_cwd).unwrap();
    UserDataPaths::from_validated_root(
        data_root,
        Some(fake_repo.as_path()),
        Some(fake_cwd.as_path()),
    )
    .unwrap()
}

fn snapshot_dir_entries(dir: &Path) -> BTreeSet<String> {
    let mut entries = BTreeSet::new();
    if let Ok(read) = fs::read_dir(dir) {
        for entry in read.flatten() {
            entries.insert(entry.file_name().to_string_lossy().into_owned());
        }
    }
    entries
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RollSample {
    campaign_check: bool,
    campaign_roll: (bool, i32),
    campaign_range: i32,
    battle_check: bool,
    battle_range: i32,
    battle_index: usize,
    child_cursor_a: u64,
    child_cursor_b: u64,
}

fn run_mixed_roll_step(campaign: &mut Dice, battle: &mut Dice, step: u32) -> RollSample {
    let pct = (15 + (step * 7) % 70) as i32;
    let c_check = campaign.check("campaign", "soak check", pct);
    let c_roll = campaign.check_roll("campaign", "soak roll", pct);
    let c_range = campaign.range("campaign", "soak range", -12, 37);

    let b_check = battle.check("battle", "soak check", pct);
    let b_range = battle.range("battle", "soak range", 0, 100);
    let b_index = battle.index("battle", "soak index", 12);

    let mut rng_a = campaign.child_stream("soak_stream_a");
    let _ = rng_a.next_u32();
    campaign.advance_child_cursor("soak_stream_a", &rng_a, 1);
    let child_cursor_a = campaign.child_streams()["soak_stream_a"].draws;

    let mut rng_b = battle.child_stream("soak_stream_b");
    let _ = rng_b.next_u32();
    let _ = rng_b.next_u32();
    battle.advance_child_cursor("soak_stream_b", &rng_b, 2);
    let child_cursor_b = battle.child_streams()["soak_stream_b"].draws;

    RollSample {
        campaign_check: c_check,
        campaign_roll: c_roll,
        campaign_range: c_range,
        battle_check: b_check,
        battle_range: b_range,
        battle_index: b_index,
        child_cursor_a,
        child_cursor_b,
    }
}

#[test]
fn soak_fixed_dice_mid_mission_save_reload_is_roll_for_roll_identical() {
    let tmp = TempDir::new("fixed_dice");
    let paths = temp_user_paths(&tmp);

    let campaign_seed = 0x50A4_1000_0001u64;
    let mut campaign_dice = Dice::from_seed(campaign_seed);
    let mut battle_dice = Dice::for_battle(campaign_seed, 3);

    for step in 0..40u32 {
        let _ = run_mixed_roll_step(&mut campaign_dice, &mut battle_dice, step);
    }

    let _gen_a = campaign_dice.generator("mission_spawn");
    let _gen_b = battle_dice.generator("turn_ai");

    let camp_snap: DiceSnapshot = campaign_dice.snapshot();
    let battle_snap: DiceSnapshot = battle_dice.snapshot();

    let env = SaveEnvelope::new(
        "slot_1",
        false,
        true,
        campaign_seed,
        3,
        7,
        "2026-12-30T23:55:00Z",
        camp_snap,
        Some(battle_snap),
        json!({"phase": "mid_mission", "turn": 7}),
    )
    .unwrap();
    let saved_path = env.save_atomic(&paths).unwrap();
    assert!(saved_path.exists());

    let mut expected_samples = Vec::with_capacity(60);
    for step in 40..100u32 {
        expected_samples.push(run_mixed_roll_step(&mut campaign_dice, &mut battle_dice, step));
    }
    let expected_camp_state = campaign_dice.rng_state();
    let expected_battle_state = battle_dice.rng_state();

    let reloaded = SaveEnvelope::load_verified(&paths, "slot_1").unwrap();
    let mut restored_camp = Dice::from_snapshot(&reloaded.campaign_dice);
    let mut restored_battle = Dice::from_snapshot(&reloaded.battle_dice.unwrap());

    let mut actual_samples = Vec::with_capacity(60);
    for step in 40..100u32 {
        actual_samples.push(run_mixed_roll_step(&mut restored_camp, &mut restored_battle, step));
    }

    assert_eq!(actual_samples, expected_samples);
    assert_eq!(restored_camp.rng_state(), expected_camp_state);
    assert_eq!(restored_battle.rng_state(), expected_battle_state);
}

#[test]
fn soak_iron_man_single_slot_atomic_lifecycle_and_crash_recovery() {
    let tmp = TempDir::new("iron_man");
    let paths = temp_user_paths(&tmp);
    let seed = 0x1A00_4A00_0045u64;

    for bad_slot in ["slot_1", "slot_2", "slot_8", "autosave"] {
        let camp = Dice::from_seed(seed);
        assert!(SaveEnvelope::new(
            bad_slot,
            true,
            true,
            seed,
            1,
            1,
            "12:00pm",
            camp.snapshot(),
            None,
            json!({}),
        )
        .is_err());
    }

    let mut primary_path = PathBuf::new();
    for turn in 1..=5u32 {
        let mut camp = Dice::from_seed(seed ^ u64::from(turn));
        let _ = camp.range("campaign", "turn step", 1, 100);
        let env = SaveEnvelope::new(
            IRON_MAN_SLOT,
            true,
            true,
            seed,
            1,
            turn,
            "12:05pm",
            camp.snapshot(),
            None,
            json!({"iron_man_turn": turn}),
        )
        .unwrap();
        primary_path = env.save_atomic(&paths).unwrap();
    }

    for slot_idx in 1..=8u8 {
        let branch_slot = format!("slot_{slot_idx}");
        let camp = Dice::from_seed(seed);
        let branch_env = SaveEnvelope::new(
            &branch_slot,
            false,
            true,
            seed,
            1,
            5,
            "12:06pm",
            camp.snapshot(),
            None,
            json!({}),
        )
        .unwrap();
        assert!(branch_env.save_atomic(&paths).is_err());
    }

    fs::write(&primary_path, b"{\"truncated\":").unwrap();
    let recovered = SaveEnvelope::load_verified(&paths, IRON_MAN_SLOT).unwrap();
    assert_eq!(recovered.campaign_seed, seed);
    assert!(recovered.turn_number == 4 || recovered.turn_number == 5);

    SaveEnvelope::wipe_iron_man_slot(&paths).unwrap();
    assert!(matches!(
        SaveEnvelope::load_verified(&paths, IRON_MAN_SLOT),
        Err(SaveError::NotFound(_)) | Err(_)
    ));
}

#[test]
fn soak_q70_q71_q72_q73_settled_1_0_rules_contracts() {
    assert_eq!(FEAR_DARK_MORALE_LOSS, 8);
    assert_eq!(fear_of_dark_morale_loss(FEAR_DARK_MORALE_LOSS, LightSteadying::Full), 0);
    assert_eq!(fear_of_dark_morale_loss(FEAR_DARK_MORALE_LOSS, LightSteadying::Half), 4);
    assert_eq!(fear_of_dark_morale_loss(FEAR_DARK_MORALE_LOSS, LightSteadying::None), 8);

    let flares = [
        HandFlareCandidate {
            lamp: Lamp::point(vec3(4.0, 0.8, 0.0), vec3(1.0, 0.2, 0.1), 1.0, 14.0),
            tile_coords: (2, 0),
            entity_id: 20,
        },
        HandFlareCandidate {
            lamp: Lamp::point(vec3(4.0, 0.8, 0.0), vec3(1.0, 0.2, 0.1), 1.0, 14.0),
            tile_coords: (2, 0),
            entity_id: 10,
        },
    ];
    let flashlights: [FlashlightCandidate; 0] = [];
    let arb = arbitrate_lamps_q71(Vec3::ZERO, &flares, &[], &[], &flashlights);
    assert_eq!(arb.round, Some(0));

    let fire_lamps: Vec<Lamp> = (0..6)
        .map(|i| Lamp::point(vec3(i as f32 * 2.0, 1.2, 0.0), vec3(1.0, 0.55, 0.22), 1.2, 16.0))
        .collect();
    let glow_lamps: Vec<Lamp> = (0..8)
        .map(|i| Lamp::point(vec3(i as f32 * 1.5, 0.35, 3.0), vec3(0.78, 0.90, 0.12), 0.9, 6.0))
        .collect();
    let arb_points = arbitrate_lamps_q71(Vec3::ZERO, &[], &fire_lamps, &glow_lamps, &[]);
    assert_eq!(arb_points.round, None);

    assert_eq!(corpse_item_name(false, ALIEN_KIND_HUMAN_WORKER), None);
    assert_eq!(captive_item_name(false, ALIEN_KIND_HUMAN_WORKER), None);

    let data = GameData::load();
    let mut d1 = Dice::from_seed(0xC0FF_EE45u64);
    let mut id1 = 1usize;
    let s1 = make_soldier_with_dice(&mut d1, &mut id1, &data);

    let lost_entry = LostSoldier::from_soldier(&s1, LostKind::Taken, "OP #1".to_string());
    let lost_id = lost_entry.id;
    let mut lost = vec![lost_entry];
    let resolutions = [WorkerResolution {
        worker_name: s1.name.clone(),
        lost_soldier_id: Some(lost_id),
        stunned: true,
    }];
    let (stunned_cnt, killed_cnt) = apply_worker_resolutions_to_lost_soldiers(&mut lost, &resolutions);
    assert_eq!((stunned_cnt, killed_cnt), (1, 0));
    assert_eq!(lost[0].worker_stunned_recovery, Some(true));

    assert_eq!(ACTIVE_SURFACE_CREATURE_KINDS.len(), 10);
    for kind in ACTIVE_SURFACE_CREATURE_KINDS {
        let spec = surface_creature_visual_spec(kind).unwrap();
        if kind == 10 {
            assert!(!spec.has_registrar_hardware);
        }
    }
    assert!(cinder_side_m(0) > 0.0);
    assert_eq!(human_worker_visual_spec().kind, ALIEN_KIND_HUMAN_WORKER);
    assert_eq!(resolve_creature_pose(true, false, true, 0, false, false), CreaturePose::BuriedSign);

    let mut citations = BookOfCitations::default();
    assert!(citations.record_first_earned(CitationKind::Ranger, &s1.name, "OP #2", "JAN 2027"));
}

#[test]
fn soak_tactical_bench_and_campaign_bench_are_bit_identical_across_repeated_runs() {
    let seed_a = 0xB34C_0001_0008u64;
    let seed_b = 0xB34C_0002_0008u64;

    let bench_a1 = run_bench(&BenchConfig { seed: seed_a, battles: 8, ..Default::default() });
    let bench_a2 = run_bench(&BenchConfig { seed: seed_a, battles: 8, ..Default::default() });
    assert_eq!(bench_a1.report_digest_hex, bench_a2.report_digest_hex);

    let bench_b = run_bench(&BenchConfig { seed: seed_b, battles: 8, ..Default::default() });
    assert_ne!(bench_a1.report_digest_hex, bench_b.report_digest_hex);

    let camp_a1 = run_campaign_bench(&CampaignBenchConfig { seed: seed_a, campaigns: 25, out_path: None });
    let camp_a2 = run_campaign_bench(&CampaignBenchConfig { seed: seed_a, campaigns: 25, out_path: None });
    assert_eq!(camp_a1.report_digest_hex, camp_a2.report_digest_hex);

    let camp_b = run_campaign_bench(&CampaignBenchConfig { seed: seed_b, campaigns: 25, out_path: None });
    assert_ne!(camp_a1.report_digest_hex, camp_b.report_digest_hex);
}

#[test]
fn soak_headless_modes_enforce_zero_relay_calls_and_zero_cwd_writes() {
    let tmp = TempDir::new("headless_cwd");
    let paths = temp_user_paths(&tmp);
    let cwd = std::env::current_dir().unwrap();
    let before = snapshot_dir_entries(&cwd);

    for flag in ["--demo", "--self-test", "--bench", "--bench-campaigns", "--ai-test", "--screenshot"] {
        let args = vec!["defending_earth".to_string(), flag.to_string()];
        assert!(should_disable_relay_for_args(&args).is_some());
        let mut session = SaveRelaySession::from_cli_args(&args, paths.clone());
        assert!(matches!(session.pull_on_boot(), RelayBootOutcome::DisabledHeadless { .. }));
        assert!(matches!(session.push_on_save(), RelayPushOutcome::DisabledHeadless { .. }));
        assert!(matches!(session.push_on_exit(), RelayPushOutcome::DisabledHeadless { .. }));
        assert_eq!(session.live_calls(), 0);
    }

    assert_eq!(snapshot_dir_entries(&cwd), before);
}

#[test]
fn soak_shared_design_tokens_contrast_safe_focus_and_1280x800_1920x1080_layouts() {
    assert!(contrast_ratio(INK, SURFACE) >= 16.0);
    assert!(contrast_ratio(INK_MUTED, SURFACE) >= 9.5);
    assert!(contrast_ratio(FOCUS_RING, SURFACE) >= 10.0);
    assert!(contrast_ratio(BORDER, SURFACE) >= 3.0);

    assert_eq!(format_time_12h(19, 12), "7:12pm");
    assert_eq!(FocusGroup::new_safe_default(3).index, 0);

    for (w, h) in [(1280.0_f32, 800.0_f32), (1920.0_f32, 1080.0_f32)] {
        let conflict = layout_conflict_two_card_modal(w, h);
        assert!(rings_never_touch(&conflict.buttons));
        let open_elsewhere = layout_open_elsewhere_modal(w, h);
        assert!(rings_never_touch(&open_elsewhere.buttons));
    }
}

#[test]
fn soak_breakable_state_transitions_and_2m_footprint_bounds() {
    assert!(aabb_fits_footprint_2m([-0.9, 0.0, -0.9], [0.9, 1.5, 0.9], 1, 1, 0.15));
    assert!(!aabb_fits_footprint_2m([-1.8, 0.0, -1.8], [1.8, 1.5, 1.8], 1, 1, 0.15));

    let tree = prop_break_spec(2);
    assert_eq!(breakable_state_for_hp(2, tree.max_hp), BreakableState::Intact);
    let (_, after_1, hp_mid, fx_1) = step_breakable_damage(2, tree.max_hp, 22);
    assert_eq!(after_1, BreakableState::Damaged);
    assert_eq!(fx_1, None);
    let (_, after_2, hp_zero, fx_2) = step_breakable_damage(2, hp_mid, hp_mid + 10);
    assert_eq!(hp_zero, 0);
    assert_eq!(after_2, BreakableState::Destroyed);
    assert!(matches!(fx_2, Some(OnBreak::Burn { .. })));
}

#[test]
fn soak_user_data_paths_os_resolution_and_repo_cwd_isolation() {
    let tmp = TempDir::new("os_paths");
    let override_root = tmp.path().join("override_data");
    let repo_dir = tmp.path().join("game_repo");
    let cwd = tmp.path().join("launch_cwd");
    for dir in [&override_root, &repo_dir, &cwd] {
        fs::create_dir_all(dir).unwrap();
    }

    for os in ["linux", "macos", "windows"] {
        let resolved = UserDataPaths::resolve_for_os(
            os,
            Some(override_root.as_path()),
            None,
            None,
            None,
            Some(repo_dir.as_path()),
            Some(cwd.as_path()),
        )
        .unwrap();
        assert!(resolved.root.starts_with(&override_root));
    }
    assert!(UserDataPaths::from_validated_root(
        repo_dir.join("saves"),
        Some(repo_dir.as_path()),
        Some(cwd.as_path())
    )
    .is_err());
}

#[test]
fn wave43_agent_play_ordnance_stim_and_evac_orders() {
    let script = "\
look
flare 0 12 12
spray 0 12 12
mine 0 5 5
stim 0
evac 99
look
quit
";
    let mut out = Vec::new();
    defending_earth::bench::run_agent_play_session(2027, script.as_bytes(), &mut out)
        .expect("agent-play session should succeed");
    let text = String::from_utf8(out).expect("utf-8 output");
    assert!(text.contains("OK flare unit=0"), "{text}");
    assert!(text.contains("OK spray unit=0"), "{text}");
    assert!(text.contains("OK mine unit=0"), "{text}");
    assert!(text.contains("OK stim unit=0"), "{text}");
    assert!(text.contains("ERR invalid civilian unit"), "{text}");
    assert!(text.contains("flares=1 mines=1"), "{text}");
    assert!(text.contains("husks="), "{text}");
    assert!(text.contains("BYE turn="), "{text}");
}

#[test]
fn wave44_husk_lifecycle_and_raid_evac_satisfaction_bonus() {
    let mut nations = vec![defending_earth::data::NationState {
        name: "TEST CHARTER".into(),
        game: 0,
        lat: 40.0,
        lon: -105.0,
        funding: 200_000,
        satisfaction: 60,
        pact_signed: false,
        last_delta: 0,
        defence_activity: 0,
        alien_activity: 0,
        panic: 10,
    }];
    let delta = defending_earth::apply_raid_evac_satisfaction_bonus(&mut nations, 40.2, -104.8, 2);
    assert_eq!(delta, 30);
    assert_eq!(nations[0].satisfaction, 90);

    let mut husk = defending_earth::husks_and_civilians::HuskNode::new(20, 12);
    assert!(!defending_earth::husks_and_civilians::damage_husk(&mut husk, 22));
    assert_eq!(husk.hp, 20);
    assert!(defending_earth::husks_and_civilians::neutralise_husk_with_spray_or_fire(&mut husk));
    assert!(husk.neutralised);
}

#[test]
fn wave45_workshop_ordnance_and_stim_completion_delivery() {
    let mut base = defending_earth::Base::new("HEARTH-1".into(), 40.0, -105.0, false);
    assert_eq!(
        defending_earth::deliver_workshop_ordnance_item(&mut base, "NEUTRALISING_SPRAY"),
        Some(("NEUTRALISING SPRAY", 2))
    );
    assert_eq!(
        defending_earth::deliver_workshop_ordnance_item(&mut base, "SKY_FLARE"),
        Some(("SKY FLARE", 2))
    );
    assert_eq!(
        defending_earth::deliver_workshop_ordnance_item(&mut base, "COMBAT_STIM"),
        Some(("COMBAT STIM", 2))
    );
    assert_eq!(base.item_count("NEUTRALISING SPRAY"), 2);
    assert_eq!(base.item_count("SKY FLARE"), 2);
    assert_eq!(base.item_count("COMBAT STIM"), 2);
}

#[test]
fn wave45_campaign_bench_auditors_zero_violations() {
    let cfg = defending_earth::campaign_bench::CampaignBenchConfig {
        campaigns: 12,
        seed: 2027,
        out_path: None,
    };
    let rep = defending_earth::campaign_bench::run_campaign_bench(&cfg);
    assert_eq!(rep.dice_zero_pct_violations, 0);
    assert_eq!(rep.dice_hundred_pct_violations, 0);
    assert_eq!(rep.rule_zero_fire_count, 0);
    let txt = defending_earth::campaign_bench::format_campaign_bench_report(&rep);
    assert!(txt.contains("audits: dice_zero_pct_violations=0"), "{txt}");
    assert!(txt.contains("wave34-45:"), "{txt}");
}

#[test]
fn wave47_bench_6_seed_2027_exact_887_rolls() {
    let cfg = defending_earth::bench::BenchConfig {
        battles: 6,
        seed: 2027,
        tier: None,
        underwater: false,
        max_turns: 40,
        out_path: None,
    };
    let rep = defending_earth::bench::run_bench(&cfg);
    assert_eq!(rep.total_logged_rolls, 887);
}
