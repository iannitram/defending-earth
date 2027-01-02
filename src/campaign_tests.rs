    use super::*;

    #[test]
    fn monthly_tick_pact_signing_records_negative_delta_then_zero_thereafter() {
        let mut dice = Dice::from_seed(71);
        let mut funds = 500_000i64;
        let mut last_funding = 0i64;
        let bases = vec![Base::new("HEARTH-1".into(), 40.0, -105.0, false)];
        let mut soldiers = Vec::new();
        let mut nations = vec![
            NationState {
                name: "NORTHERN UNION".into(),
                game: 0,
                funding: 240_000,
                satisfaction: 18,
                panic: 65,
                defence_activity: 0,
                alien_activity: 100, // net_act = -100 -> satisfaction 3 (< 15), panic 83 (>= 70) -> signs separate terms!
                pact_signed: false,
                last_delta: 0,
                lat: 45.0,
                lon: -90.0,
            },
            NationState {
                name: "PACIFIC COMMONWEALTH".into(),
                game: 0,
                funding: 180_000,
                satisfaction: 60,
                panic: 20,
                defence_activity: 0,
                alien_activity: 0,
                pact_signed: false,
                last_delta: 0,
                lat: 35.0,
                lon: 139.0,
            },
        ];

        let mut food0 = 0i64;
        let mut scrub0 = 0i64;
        let (rep1, _) = run_monthly_review(
            Month::Jan, 2027, 100, &mut funds, &mut last_funding, &mut food0, &mut scrub0, &mut nations, &bases, &mut soldiers, &mut dice,
        );
        assert!(nations[0].pact_signed);
        assert_eq!(nations[0].funding, 0);
        assert_eq!(nations[0].last_delta, -240_000, "pact signing month must record -old_funding");
        assert_eq!(rep1.nation_changes[0], ("NORTHERN UNION".into(), 0, -240_000));
        assert_eq!(rep1.total_funding, 180_000);

        // Following month: already-signed nation stays at 0 funding and records 0 delta.
        nations[0].alien_activity = 50;
        let (rep2, _) = run_monthly_review(
            Month::Feb, 2027, 100, &mut funds, &mut last_funding, &mut food0, &mut scrub0, &mut nations, &bases, &mut soldiers, &mut dice,
        );
        assert_eq!(nations[0].funding, 0);
        assert_eq!(nations[0].last_delta, 0);
        assert_eq!(nations[0].alien_activity, 0);
        assert_eq!(rep2.nation_changes[0], ("NORTHERN UNION".into(), 0, 0));
    }

    #[test]
    fn daily_tick_live_study_removes_captive_frees_holding_and_filters_studied_entries() {
        let mut base = Base::new("HEARTH-1".into(), 40.0, -105.0, false);
        base.add_facility_direct(FacilityType::Holding, 2, 0, 0);
        assert_eq!(base.holding_cap(), 8);

        let captives: Vec<CapturedAlienSpec> = (0..8)
            .map(|i| CapturedAlienSpec {
                kind: if i == 0 { 4 } else { 0 },
                name: if i == 0 { "Regent".into() } else { "Tender".into() },
                underwater: false,
                studied: false,
            })
            .collect();
        let (admitted, lost) = base.admit_live_captives(captives);
        assert_eq!((admitted, lost), (8, 0));
        assert_eq!(base.live_captive_count(), 8);
        assert!(base.has_live_captive_matching("REGENT"));

        // Completing `STUDY_REGENT` consumes and removes the Regent, freeing 1 holding slot!
        assert!(base.consume_studied_captive("REGENT"));
        assert!(!base.has_live_captive_matching("REGENT"));
        assert_eq!(base.live_captive_count(), 7);
        assert_eq!(base.captured_aliens.len(), 7);

        // New live captive can now be admitted into the freed 8th slot.
        let (adm2, lost2) = base.admit_live_captives(vec![CapturedAlienSpec {
            kind: 2,
            name: "Lash".into() ,
            underwater: false,
            studied: false,
        }]);
        assert_eq!((adm2, lost2), (1, 0));
        assert_eq!(base.live_captive_count(), 8);

        // Defensive hygiene: a legacy `studied: true` entry is ignored by live count, matching, and sale.
        base.captured_aliens[0].studied = true;
        assert_eq!(base.live_captive_count(), 7);
        assert!(base.sell_one_live_captive());
        assert_eq!(base.live_captive_count(), 6);
    }

    #[test]
    fn finish_battle_updates_missions_history_unhurt_health_gain_sickbay_rest_and_recovery() {
        let data = GameData::load();
        let mut dice = Dice::from_seed(88);
        let mut next_id = 1;
        let mut soldiers: Vec<Soldier> = (0..3)
            .map(|_| make_soldier_with_dice(&mut dice, &mut next_id, &data))
            .collect();

        // Soldier 0: unhurt survivor (`hp == stats.health, wounds == 0`).
        let s0_hp0 = soldiers[0].stats.health;
        // Soldier 1: damaged & wounded survivor (`-8` HP, `2` open wounds).
        let s1_hp0 = soldiers[1].stats.health;
        soldiers[1].hp = s1_hp0 - 8;
        soldiers[1].wounds = 2;
        // Soldier 2: already resting in sickbay (`wounded_days = 4`) -> did NOT deploy!
        soldiers[2].wounded_days = 4;

        update_deployed_survivors_after_battle(&mut soldiers, true, 1);

        // Soldier 0 gained +1 mission, +1 friend_lost, +1 stats.health AND current hp bumped so rest == 0!
        assert_eq!(soldiers[0].missions, 1);
        assert_eq!(soldiers[0].history.missions, 1);
        assert_eq!(soldiers[0].history.friends_lost, 1);
        assert_eq!(soldiers[0].stats.health, (s0_hp0 + 1).min(80));
        assert_eq!(soldiers[0].hp, soldiers[0].stats.health);
        assert_eq!(soldiers[0].wounded_days, 0);
        assert_eq!(soldiers[0].history.times_wounded, 0);

        // Soldier 1 gained +1 mission, +1 times_wounded, and `wounded_days = ceil(8/5) + 2*3 = 2 + 6 = 8`.
        assert_eq!(soldiers[1].missions, 1);
        assert_eq!(soldiers[1].history.missions, 1);
        assert_eq!(soldiers[1].history.times_wounded, 1);
        assert_eq!(soldiers[1].wounded_days, 8);

        // Soldier 2 was already in sickbay and did not deploy -> untouched (`missions == 0`).
        assert_eq!(soldiers[2].missions, 0);
        assert_eq!(soldiers[2].wounded_days, 4);

        // Simulate daily_tick wound countdown on Soldier 1 until recovered.
        for _ in 0..8 {
            if soldiers[1].wounded_days > 0 {
                soldiers[1].wounded_days -= 1;
                if soldiers[1].wounded_days == 0 {
                    soldiers[1].hp = soldiers[1].stats.health;
                    soldiers[1].wounds = 0;
                }
            }
        }
        assert_eq!(soldiers[1].wounded_days, 0);
        assert_eq!(soldiers[1].hp, soldiers[1].stats.health);
        assert_eq!(soldiers[1].wounds, 0);
    }

    #[test]
    fn roll_alien_never_spawns_land_trestle_preserves_sea_hulk_and_has_no_tech_gate() {
        let mut dice = Dice::from_seed(1234);
        for tier in 0..=10 {
            for _ in 0..200 {
                let kind = roll_alien_with_dice(&mut dice, false, tier);
                assert_ne!(kind, 8, "land roll_alien spawned reserved Trestle kind 8 at tier {}", tier);
            }
        }
        let mut saw_sea_hulk = false;
        for _ in 0..200 {
            if roll_alien_with_dice(&mut dice, true, 6) == 8 {
                saw_sea_hulk = true;
                break;
            }
        }
        assert!(saw_sea_hulk, "underwater tier 6+ must still spawn kind 8 (sea Hulk)");

        // Confirm no research topic or blueprint gates on Trestle.
        for t in RESEARCH_SURFACE.iter().chain(RESEARCH_WATER.iter()) {
            assert!(!t.id.contains("TRESTLE"));
            assert!(!t.prereqs.iter().any(|p| p.contains("TRESTLE")));
        }
        for bp in WORKSHOP_BLUEPRINTS.iter() {
            assert!(!bp.tech_req.contains("TRESTLE"));
        }
    }

    #[test]
    fn recovery_days_for_soldier_formula_and_bounds() {
        assert_eq!(recovery_days_for_soldier(40, 40, 0), 0);
        assert_eq!(recovery_days_for_soldier(42, 40, 0), 0);
        assert_eq!(recovery_days_for_soldier(39, 40, 0), 1);
        assert_eq!(recovery_days_for_soldier(35, 40, 0), 1);
        assert_eq!(recovery_days_for_soldier(34, 40, 0), 2);
        assert_eq!(recovery_days_for_soldier(40, 40, 1), 3);
        assert_eq!(recovery_days_for_soldier(1, 80, 6), RECOVERY_MAX_DAYS);
    }

    #[test]
    fn mission_kind_gravity_mapping_and_story_flags_idempotency() {
        assert_eq!(MissionKind::default(), MissionKind::Normal);
        assert_eq!(MissionSpec::kind_and_gravity_for(false, false), (MissionKind::Normal, EARTH_GRAVITY));
        assert_eq!(MissionSpec::kind_and_gravity_for(false, true), (MissionKind::Normal, EARTH_GRAVITY));
        assert_eq!(MissionSpec::kind_and_gravity_for(true, true), (MissionKind::Normal, EARTH_GRAVITY));
        assert_eq!(MissionSpec::kind_and_gravity_for(true, false), (MissionKind::Moon, MOON_GRAVITY));
        assert!((MissionKind::Signpost.default_gravity() - EARTH_GRAVITY).abs() < 1e-6);
        assert!((MissionKind::Moon.default_gravity() - MOON_GRAVITY).abs() < 1e-6);

        let mut flags = Vec::new();
        assert!(!story_flag_contains(&flags, "FIRST_SOLDIER_READ"));
        assert!(story_flag_insert(&mut flags, "FIRST_SOLDIER_READ"));
        assert!(story_flag_contains(&flags, "FIRST_SOLDIER_READ"));
        assert!(!story_flag_insert(&mut flags, "FIRST_SOLDIER_READ"), "duplicate story flag insert must return false");
        assert_eq!(flags.len(), 1);
        assert!(story_flag_insert(&mut flags, "FIRST_WORDS"));
        assert_eq!(flags, vec!["FIRST_SOLDIER_READ".to_string(), "FIRST_WORDS".to_string()]);
    }

    #[test]
    fn lost_soldier_from_soldier_preserves_identity_look_stats_rank_and_history() {
        let data = GameData::load();
        let mut dice = Dice::from_seed(555);
        let mut next_id = 42;
        let mut s = make_soldier_with_dice(&mut dice, &mut next_id, &data);
        s.rank = 3;
        s.missions = 5;
        s.kills = 7;
        s.history.missions = 5;
        s.history.times_wounded = 2;
        s.history.times_panicked = 1;
        s.history.friends_lost = 3;
        s.history.kills_by_kind[4] = 2;

        let lost = LostSoldier::from_soldier(&s, LostKind::Taken, "CITY RAID // THORN");
        assert_eq!(lost.id, 42);
        assert_eq!(lost.name, s.name);
        assert_eq!(lost.look, s.look);
        assert_eq!(lost.stats, s.stats);
        assert_eq!(lost.rank, 3);
        assert_eq!(lost.missions, 5);
        assert_eq!(lost.kills, 7);
        assert_eq!(lost.history, s.history);
        assert_eq!(lost.kind, LostKind::Taken);
        assert_eq!(lost.mission_name, "CITY RAID // THORN");
    }

    #[test]
    fn workshop_slag_gating_deduction_starting_kit_and_give_slag_cli_flag() {
        let surf = Base::new("HEARTH ALPHA".into(), 40.0, -105.0, false);
        assert_eq!(surf.item_count("SHOTGUN"), 4);
        assert_eq!(surf.item_count("SHOTGUN SHELLS"), 16);
        assert_eq!(surf.item_count("KNIFE"), 8);
        assert_eq!(surf.slag, 0);

        assert_eq!(parse_give_slag_arg("25"), Some(25));
        assert_eq!(parse_give_slag_arg("-4"), None);
        assert_eq!(parse_give_slag_arg("abc"), None);

        let mut sea = Base::new("HEARTH DEEP".into(), 20.0, -40.0, true);
        let mut bases = vec![surf, sea.clone()];
        apply_give_slag_to_bases(&mut bases, 25);
        assert_eq!(bases[0].slag, 25);
        assert_eq!(bases[1].slag, 0, "--give-slag only grants Slag to surface bases");
        let _ = &mut sea;

        let mut slag_bp = WORKSHOP_BLUEPRINTS[0].clone();
        slag_bp.id = "TEST_HARNESS";
        slag_bp.name = "LASH HARNESS";
        slag_bp.game = 0;
        slag_bp.engineer_hours = 400;
        slag_bp.cost = 25_000;
        slag_bp.structure = 6;
        slag_bp.power = 3;
        slag_bp.slag = 5;
        slag_bp.tech_req = "";
        let cost_txt = base::format_blueprint_cost(&slag_bp);
        assert!(cost_txt.contains("+ 5 SLAG"));

        let mut b = Base::new("WORKSHOP TEST".into(), 40.0, -105.0, false);
        b.lattice = 10;
        b.electrolyte = 10;
        b.slag = 4;
        let mut funds = 100_000i64;
        assert!(!base::can_afford_blueprint(funds, &b, &slag_bp));
        assert!(!base::start_blueprint_production(&mut funds, &mut b, &slag_bp));

        b.slag = 5;
        assert!(base::can_afford_blueprint(funds, &b, &slag_bp));
        assert!(base::start_blueprint_production(&mut funds, &mut b, &slag_bp));
        assert_eq!(funds, 75_000);
        assert_eq!(b.lattice, 4);
        assert_eq!(b.electrolyte, 7);
        assert_eq!(b.slag, 0);
        assert_eq!(b.active_production.as_ref().map(|p| p.blueprint_id.as_str()), Some("TEST_HARNESS"));
    }

    #[test]
    fn credit_battle_loot_to_base_and_market_species_corpse_and_slag_prices() {
        let mut surf = Base::new("HEARTH ALPHA".into(), 40.0, -105.0, false);
        let spine0 = surf.lattice;
        let glow0 = surf.electrolyte;

        let mut corpses = [0u32; 12];
        corpses[0] = 2;
        corpses[3] = 1;
        corpses[6] = 1;
        corpses[7] = 2;
        let loot = tactical::BattleLoot {
            spine_or_nacre: 12,
            glow_or_brine: 9,
            slag: 4,
            gorger_meat: 8,
            pool_tiles_collected: 3,
            corpses_by_kind: corpses,
            intact_brooder_cores: 0,
            intact_lathe_cores: 0,
        };
        credit_battle_loot_to_base(&mut surf, false, &loot, 6);
        assert_eq!(surf.lattice, spine0 + 12);
        assert_eq!(surf.electrolyte, glow0 + 9);
        assert_eq!(surf.slag, 4);
        assert_eq!(surf.gorger_meat, 8);
        assert_eq!(surf.item_count("ALIEN CORPSE"), 0);
        assert_eq!(surf.item_count("TENDER CORPSE"), 2);
        assert_eq!(surf.item_count("MAUL CORPSE"), 1);
        assert_eq!(surf.item_count("LATHE WRECK"), 1);
        assert_eq!(surf.item_count("GORGER CORPSE"), 2);

        assert_eq!(SLAG_SELL_PRICE, 22_000);
        for kind in 0..=10 {
            let cname = tactical::corpse_item_name(false, kind).expect("surface corpse");
            let p = salvage_item_sell_price(cname).expect("surface corpse price");
            assert!((12_000..=45_000).contains(&p));
        }
        for kind in 0..=8 {
            let cname = tactical::corpse_item_name(true, kind).expect("sea corpse");
            let p = salvage_item_sell_price(cname).expect("sea corpse price");
            assert!((12_000..=45_000).contains(&p));
        }
    }

    #[test]
    fn package_5a_catalog_lengths_barracks_desc_capacities_and_alien_food_topic() {
        assert_eq!(FACILITY_CATALOG.len(), 20);
        let barracks = facility_def(FacilityType::Barracks);
        assert!(!barracks.desc.to_lowercase().contains("mess"));
        assert_eq!(barracks.living_cap, 48);

        let mess = facility_def(FacilityType::MessHall);
        assert_eq!((mess.name_surface, mess.name_water, mess.cost, mess.build_days, mess.upkeep, mess.mess_cap), ("MESS HALL", "GALLEY", 300_000, 12, 10_000, 48));

        let scrub = facility_def(FacilityType::ScrubRoom);
        assert_eq!((scrub.name_surface, scrub.name_water, scrub.cost, scrub.build_days, scrub.upkeep, scrub.scrub_cap), ("SCRUB ROOM", "SCRUB BAY", 600_000, 18, 18_000, 15));

        let ref_q = facility_def(FacilityType::RefugeeQuarters);
        assert_eq!((ref_q.name_surface, ref_q.name_water, ref_q.cost, ref_q.build_days, ref_q.upkeep, ref_q.refugee_cap), ("REFUGEE QUARTERS", "REFUGEE BERTHS", 400_000, 16, 11_000, 12));

        assert_eq!(RESEARCH_SURFACE.len(), 24);
        let af = RESEARCH_SURFACE.iter().find(|t| t.id == "ALIEN_FOOD").expect("ALIEN_FOOD");
        assert_eq!((af.name, af.points, af.prereqs, af.category), ("REFUGEE RATIONS", 150, &["STUDY_TENDER"][..], "Biology"));
        let cr = RESEARCH_SURFACE.iter().find(|t| t.id == "CONTROL_REMOVAL").expect("CONTROL_REMOVAL");
        assert_eq!((cr.name, cr.points, cr.category), ("CONTROL HARDWARE REMOVAL", 260, "Biology"));
    }

    #[test]
    fn package_5a_daily_hunger_morale_slow_wound_healing_and_non_lethal_starvation() {
        let data = GameData::load();
        let mut dice = Dice::from_seed(909);
        let mut next_id = 1;
        let mut bases = vec![Base::new("HEARTH ALPHA".into(), 40.0, -105.0, false)];
        assert_eq!(bases[0].mess_capacity(), 48);
        assert_eq!(bases[0].meals, STARTING_BASE_MEALS);

        let mut soldiers: Vec<Soldier> = (0..4)
            .map(|_| make_soldier_with_dice(&mut dice, &mut next_id, &data))
            .collect();
        soldiers[0].wounded_days = 4;
        soldiers[0].hp = 10;
        let mut funds = 500_000i64;
        let mut food_spent = 0i64;

        // Fed day: all 4 eat (240 -> 236 meals), unfed_days == 0, starting morale == 100, wounded_days heals 1 full day (4 -> 3).
        let (unfed0, _) = run_daily_hunger_and_wounds(&mut bases, &mut soldiers, &mut funds, &mut food_spent, 1);
        assert_eq!(unfed0, 0);
        assert_eq!(bases[0].meals, STARTING_BASE_MEALS - 4);
        assert_eq!(soldiers[0].unfed_days, 0);
        assert_eq!(starting_battle_morale(soldiers[0].unfed_days), 100);
        assert_eq!(soldiers[0].wounded_days, 3);

        // Sabotage MessHall dark (`disabled_days = 5`): mess_capacity drops to 0, soldiers go unfed, heal at half speed, and never die.
        for f in &mut bases[0].facilities {
            if f.ftype == FacilityType::MessHall {
                f.disabled_days = 5;
            }
        }
        assert_eq!(bases[0].mess_capacity(), 0);

        // 6 consecutive unfed days (`days_elapsed = 1..=6`): 3 even days -> 3 wound-days healed (3 -> 0), nobody dies!
        for day in 1..=6u32 {
            let (unfed, _) = run_daily_hunger_and_wounds(&mut bases, &mut soldiers, &mut funds, &mut food_spent, day);
            assert_eq!(unfed, 4);
            if day == 1 {
                assert_eq!(soldiers[0].wounded_days, 3, "odd unfed day must skip wound healing");
            }
        }
        assert_eq!(soldiers[0].wounded_days, 0);
        assert!(soldiers.iter().all(|s| !s.dead && s.unfed_days == 6));
        assert_eq!(starting_battle_morale(soldiers[1].unfed_days), 80);
    }

    #[test]
    fn package_5a_derived_production_infection_daily_scrubbing_floor_and_monthly_report() {
        let mut base = Base::new("HEARTH ALPHA".into(), 40.0, -105.0, false);
        base.add_facility_direct(FacilityType::ScrubRoom, 0, 3, 0);
        assert_eq!(base.scrub_capacity(), 15);

        let bp = WORKSHOP_BLUEPRINTS.iter().find(|b| b.id == "SEALED_FRAME").expect("SEALED_FRAME");
        assert!(is_derived_blueprint(Some(bp)));
        base.infection = (base.infection + 2 * INFECTION_PER_DERIVED_ITEM).min(100);
        assert_eq!(base.infection, 16);

        let mut funds = 500_000i64;
        let mut month_food_spent = MEAL_RESUPPLY_BATCH as i64 * MEAL_COST_PER_UNIT; // $6,000
        funds -= month_food_spent;
        let mut month_scrub_spent = 0i64;
        let mut story_flags = Vec::new();
        let mut scrub_dice = Dice::from_seed(111);

        for _ in 0..10 {
            run_daily_scrub_and_infection(&mut base, &mut funds, &mut month_scrub_spent, &mut story_flags, &mut scrub_dice);
        }
        assert_eq!(base.infection, INFECTION_FLOOR_ONCE_INFECTED);
        assert_eq!(month_scrub_spent, 15 * SCRUB_COST_PER_POINT);

        let funds_before_eom = funds;
        let mut dice = Dice::from_seed(303);
        let mut last_funding = 0i64;
        let mut nations = vec![NationState {
            name: "CANADA".into(),
            game: 0,
            lat: 45.4,
            lon: -75.7,
            funding: 300_000,
            satisfaction: 60,
            pact_signed: false,
            last_delta: 0,
            defence_activity: 0,
            alien_activity: 0,
            panic: 15,
        }];
        let mut soldiers = Vec::new();
        let bases = vec![base];
        let expected_eom_bills = bases[0].monthly_upkeep()
            + bases[0].craft.iter().map(|c| craft_def(c.ctype).upkeep).sum::<i64>()
            + (bases[0].scientists as i64 * 30_000)
            + (bases[0].engineers as i64 * 25_000);

        let (rep, _) = run_monthly_review(
            Month::Jan,
            2027,
            100,
            &mut funds,
            &mut last_funding,
            &mut month_food_spent,
            &mut month_scrub_spent,
            &mut nations,
            &bases,
            &mut soldiers,
            &mut dice,
        );
        assert_eq!(month_food_spent, 0);
        assert_eq!(month_scrub_spent, 0);
        assert_eq!(rep.food_maint, 6_000);
        assert_eq!(rep.scrub_maint, 6_000);
        assert_eq!(rep.total_expenses, expected_eom_bills + 12_000);
        assert_eq!(rep.net_balance, rep.total_funding - rep.total_expenses);
        assert_eq!(funds, funds_before_eom + rep.total_funding - expected_eom_bills);
    }

    #[test]
    fn package_5a_low_risk_sabotage_outcomes_fallbacks_recovery_and_high_risk_flag() {
        let mut base = Base::new("HEARTH ALPHA".into(), 40.0, -105.0, false);
        assert_eq!(base.craft_cap(), 2);
        let msg0 = apply_low_risk_sabotage(&mut base, 0).expect("module sabotage");
        assert!(msg0.contains("DARK FOR 5 DAYS"));
        assert_eq!(base.facilities[1].disabled_days, 5);
        assert_eq!(base.craft_cap(), 1);

        base.active_research = Some(ActiveResearch {
            tech_id: "LATTICE".into(),
            scientists: 10,
            progress: 15,
            total_points: 220 * 24,
        });
        let msg1 = apply_low_risk_sabotage(&mut base, 1).expect("research sabotage");
        assert!(msg1.contains("-25 PTS"));
        assert_eq!(base.active_research.as_ref().unwrap().progress, 0);

        base.active_research = None;
        let msg_fallback = apply_low_risk_sabotage(&mut base, 1).expect("fallback to craft grounding");
        assert!(msg_fallback.contains("GROUNDED FOR 4 DAYS"));
        assert_eq!(base.craft[0].grounded_days, 4);
        assert!(!base.craft[0].ready);

        let mut flags = Vec::new();
        let mut funds = 0i64;
        let mut scrub_spent = 0i64;
        let mut dice = Dice::from_seed(505);
        base.infection = INFECTION_HIGH_RISK_MIN;
        run_daily_scrub_and_infection(&mut base, &mut funds, &mut scrub_spent, &mut flags, &mut dice);
        assert!(story_flag_contains(&flags, "HIGH_INFECTION_RISK"));
    }

    #[test]
    fn carbon_grounded_transport_blocks_deployment_offline_workshop_blocks_orders_and_slag_counts_derived() {
        let mut surf = Base::new("HEARTH ALPHA".into(), 40.0, -105.0, false);
        assert!(bases_have_ready_transport(std::slice::from_ref(&surf), false));

        let msg_swift = apply_low_risk_sabotage(&mut surf, 2).expect("ground interceptor");
        assert!(msg_swift.contains("SWIFT-1 GROUNDED"));
        assert!(bases_have_ready_transport(std::slice::from_ref(&surf), false));

        let msg_heron = apply_low_risk_sabotage(&mut surf, 2).expect("ground transport");
        assert!(msg_heron.contains("HERON-1 GROUNDED"));
        assert!(!bases_have_ready_transport(std::slice::from_ref(&surf), false));

        surf.craft[1].grounded_days = 0;
        surf.craft[1].ready = true;
        assert!(bases_have_ready_transport(std::slice::from_ref(&surf), false));

        surf.engineers = 18;
        surf.lattice = 20;
        let mut funds = 200_000i64;
        let carrier_bp = WORKSHOP_BLUEPRINTS.iter().find(|bp| bp.id == "LATTICE_CARRIER").expect("LATTICE_CARRIER");

        for f in &mut surf.facilities {
            if f.ftype == FacilityType::Workshop {
                f.disabled_days = 5;
            }
        }
        assert_eq!(surf.workshop_cap(), 0);
        assert!(!base::can_afford_blueprint(funds, &surf, carrier_bp));
        assert!(!base::start_blueprint_production(&mut funds, &mut surf, carrier_bp));

        for f in &mut surf.facilities {
            if f.ftype == FacilityType::Workshop {
                f.disabled_days = 0;
            }
        }
        assert!(surf.workshop_cap() >= 18);
        assert!(base::start_blueprint_production(&mut funds, &mut surf, carrier_bp));
        assert_eq!(surf.active_production.as_ref().map(|p| p.engineers), Some(18));

        let mut slag_only = carrier_bp.clone();
        slag_only.structure = 0;
        slag_only.power = 0;
        slag_only.slag = 3;
        assert!(is_derived_blueprint(Some(&slag_only)));
    }

    #[test]
    fn package_3a_isolated_trait_dealing_land_excludes_sea_fears_hidden_until_seen_and_zero_dice_drift() {
        let data = GameData::load();
        let mut dice = Dice::from_seed(2027);
        let mut next_id = 1usize;
        let mut s = make_soldier_with_dice(&mut dice, &mut next_id, &data);
        assert_eq!(dice.log().len(), 1, "make_soldier_with_dice must draw only the 1 recruit generator roll");
        assert!(!s.history.strength_seen);
        assert!(!s.history.fear_seen);
        assert_eq!(s.display_strength(), "UNKNOWN");
        assert_eq!(s.display_fear(), "UNKNOWN");
        assert!(!s.history.fear.is_sea_only());

        s.history.strength_seen = true;
        s.history.fear_seen = true;
        assert_eq!(s.display_strength(), s.history.strength.name());
        assert_eq!(s.display_fear(), s.history.fear.name());
        assert!(!s.history.strength.trigger_desc().is_empty());
        assert!(!s.history.strength.effect_desc().is_empty());
        assert!(!s.history.fear.trigger_desc().is_empty());
        assert!(!s.history.fear.effect_desc().is_empty());

        let mut seen_strengths = [false; 8];
        let mut seen_land_fears = [false; 6];
        for sid in 1..=500 {
            let (st, fr) = deal_soldier_traits(2027, sid, false);
            assert!(!fr.is_sea_only(), "land trait dealing must exclude Water and Sharks");
            let si = Strength::ALL.iter().position(|&x| x == st).unwrap();
            let fi = Fear::ALL.iter().position(|&x| x == fr).unwrap();
            seen_strengths[si] = true;
            seen_land_fears[fi] = true;
            assert_eq!(deal_soldier_traits(2027, sid, false), (st, fr), "deterministic per (campaign_seed, soldier_id)");
        }
        assert!(seen_strengths.iter().all(|&b| b), "all 8 strengths must be dealable");
        assert_eq!(seen_land_fears, [true, true, true, true, false, false]);

        let mut seen_sea_fears = [false; 6];
        for sid in 1..=500 {
            let (_, fr) = deal_soldier_traits(2027, sid, true);
            let fi = Fear::ALL.iter().position(|&x| x == fr).unwrap();
            seen_sea_fears[fi] = true;
        }
        assert_eq!(seen_sea_fears, [true, true, true, true, true, true], "sea campaigns include Water and Sharks");
    }

    #[test]
    fn package_3d_and_3e_earned_traits_and_six_stage_portrait_wear_derivation() {
        let data = GameData::load();
        let mut dice = Dice::from_seed(91);
        let mut next_id = 1usize;
        let mut soldiers: Vec<Soldier> = (0..2)
            .map(|_| make_soldier_with_dice(&mut dice, &mut next_id, &data))
            .collect();

        // Check all 6 portrait stages (`0..=5`)
        for &(m, expected_stage) in &[(0, 0), (1, 1), (2, 1), (3, 2), (5, 2), (6, 3), (9, 3), (10, 4), (14, 4), (15, 5), (32, 5)] {
            soldiers[0].missions = m;
            assert_eq!(PortraitWear::from_soldier(&soldiers[0]).stage, expected_stage);
        }

        soldiers[0].missions = 0;
        soldiers[0].hp -= 6;
        soldiers[0].wounds = 1;
        soldiers[1].dead = true;
        // Soldier 0 is the sole returning survivor while 1 comrade was lost -> LoneSurvivor!
        update_specific_survivors_after_battle(&mut soldiers, &[0], true, 1, true);
        assert!(soldiers[0].history.earned_traits.contains(&EarnedTrait::LoneSurvivor));
        assert_eq!(soldiers[0].history.times_wounded, 1);

        // Milestone checks without duplicates
        soldiers[0].missions = 5;
        soldiers[0].kills = 8;
        soldiers[0].history.kills_by_kind[3] = 3; // 3 Maul kills -> ApexHunter
        soldiers[0].history.ribbons[RibbonKind::Medic.index()] = 2; // FieldSurgeon
        soldiers[0].history.ribbons[RibbonKind::Shotgun.index()] = 2; // BreachVeteran
        let newly = evaluate_earned_traits(&mut soldiers[0], false);
        assert!(newly.contains(&EarnedTrait::IronNerve));
        assert!(newly.contains(&EarnedTrait::Deadeye));
        assert!(newly.contains(&EarnedTrait::FieldSurgeon));
        assert!(newly.contains(&EarnedTrait::BreachVeteran));
        assert!(newly.contains(&EarnedTrait::ApexHunter));
        assert!(evaluate_earned_traits(&mut soldiers[0], true).is_empty(), "never grant duplicate earned traits");

        // ShellShocked at times_panicked >= 3 + PortraitWear event marks
        soldiers[0].history.times_panicked = 3;
        soldiers[0].history.times_wounded = 7;
        soldiers[0].history.deployments = 2;
        soldiers[0].missions = 16;
        let newly2 = evaluate_earned_traits(&mut soldiers[0], false);
        assert_eq!(newly2, vec![EarnedTrait::ShellShocked]);
        let wear = PortraitWear::from_soldier(&soldiers[0]);
        assert_eq!(wear.stage, 5);
        assert_eq!(wear.scars, 4, "scars clamp at 4");
        assert!(wear.shell_shocked);
        assert!(wear.veteran_mark);
        assert!(!wear.memorial_desaturated);

        // KIA and LostSoldier both derive memorial_desaturated = true
        assert!(PortraitWear::from_soldier(&soldiers[1]).memorial_desaturated);
        let mia = LostSoldier::from_soldier(&soldiers[0], LostKind::Taken, "CITY RAID");
        let mia_wear = PortraitWear::from_lost_soldier(&mia);
        assert!(mia_wear.memorial_desaturated);
        assert_eq!(mia_wear.stage, 5);
        assert_eq!(mia_wear.scars, 4);
    }

    #[test]
    fn package_3f_eleven_ribbons_five_levels_deed_history_and_four_citations_with_zero_dice() {
        let data = GameData::load();
        let mut dice = Dice::from_seed(404);
        let mut next_id = 1usize;
        let mut s = make_soldier_with_dice(&mut dice, &mut next_id, &data);
        let mut known_citations = Vec::new();

        // Advance all 11 ribbons to Level 2 (`5` pts across 2 missions: `+3` then `+2`) and verify all 4 Citations unlock!
        let full_deeds = SoldierBattleDeeds {
            rifle_deeds: 2,
            shotgun_deeds: 2,
            knife_deeds: 2,
            explosives_deeds: 2,
            medic_deeds: 2,
            scout_deeds: 2,
            overwatch_deeds: 2,
            reach_deeds: 2,
            survivor_deeds: 2,
            creatures_deeds: 2,
            charmed_deeds: 2,
            weapon_name: "SERVICE RIFLE".to_string(),
            creatures_note: Some("Captured live TENDER specimen".to_string()),
            charmed_note: Some("Stray round felled LASH".to_string()),
            survivor_note: Some("Survived combat carrying field wounds".to_string()),
        };

        let (aw1, cit1) = award_soldier_ribbons(&mut s, &full_deeds, "CRASH SITE // SPORE", "JANUARY 03 2027", &mut known_citations);
        assert_eq!(aw1.len(), 11, "all 11 ribbons reach L1 at 3 pts");
        assert!(cit1.is_empty(), "citations require L2+");
        assert!(RibbonKind::ALL.iter().all(|&rk| s.ribbon_level(rk) == 1));

        let (aw2, cit2) = award_soldier_ribbons(&mut s, &full_deeds, "CITY RAID // THORN", "JANUARY 09 2027", &mut known_citations);
        assert_eq!(aw2.len(), 11, "all 11 ribbons reach L2 at 6 pts");
        assert_eq!(cit2.len(), 4, "all 4 starting citations unlock at L2 pairs");
        for ck in CitationKind::ALL {
            assert!(s.history.citations.contains(&ck));
            assert!(known_citations.contains(&ck));
        }

        // Advance RIFLE all the way to Level 5 (cap at 5, recording every level 1..=5 in ribbon_history)
        let rifle_heavy = SoldierBattleDeeds {
            rifle_deeds: 3, // +4 pts per battle
            weapon_name: "SERVICE RIFLE".to_string(),
            ..Default::default()
        };
        for m in 3..=7 {
            award_soldier_ribbons(
                &mut s,
                &rifle_heavy,
                &format!("OP #{}", m),
                "FEBRUARY 2027",
                &mut known_citations,
            );
        }
        assert_eq!(s.ribbon_level(RibbonKind::Rifle), 5);
        let rifle_levels: Vec<u8> = s
            .history
            .ribbon_history
            .iter()
            .filter(|a| a.ribbon == RibbonKind::Rifle)
            .map(|a| a.level)
            .collect();
        assert_eq!(rifle_levels, vec![1, 2, 3, 4, 5]);

        // Also test `award_post_battle_ribbons` reading real `PostBattleOutcome`, `Roll` log, `Incident`s, and KIA mission stamping:
        let mut s_live = make_soldier_with_dice(&mut dice, &mut next_id, &data);
        let mut s_kia = make_soldier_with_dice(&mut dice, &mut next_id, &data);
        s_kia.dead = true;
        s_live.weapon = data.weapons.iter().position(|w| w.name == "SHOTGUN").expect("SHOTGUN");
        s_live.kills = 2;
        // Killing a Tender (`kind 0`, person) does NOT count as beast kill, while live Tender capture DOES count toward CREATURES!
        s_live.history.kills_by_kind[0] = 2;
        s_live.history.pre_battle_medkits = 2;
        s_live.medkits = 1;
        s_live.history.pre_battle_grenades = 2;
        s_live.grenades = 1;
        let shooter_name = s_live.name.clone();
        let mut squad = vec![s_live, s_kia];

        let outcome = tactical::PostBattleOutcome {
            victory: true,
            withdrawn: false,
            kills: 2,
            kia: 1,
            lost: 1,
            live_captured: vec![CapturedAlienSpec {
                kind: 0,
                name: "Tender".to_string(),
                underwater: false,
                studied: false,
            }],
            deployed_survivors: vec![0],
            lost_alive: Vec::new(),
            loot: tactical::BattleLoot::default(),
            workers_stunned: 0,
            workers_killed: 0,
            worker_resolutions: Vec::new(),
        };
        let rolls = vec![Roll {
            who: shooter_name.clone(),
            what: "shot",
            odds: Some(18),
            roll: 11,
            passed: Some(true),
        }];
        let incidents = vec![tactical::Incident {
            kind: tactical::IncidentKind::StrayKill,
            turn: 2,
            shooter: 0,
            victim: 9,
            shooter_name,
            victim_name: "Lash".to_string(),
            shooter_soldier: Some(0),
            victim_soldier: None,
            harm: tactical::Harm::Killed,
        }];
        let mut book = Vec::new();
        let (awarded, _) = award_post_battle_ribbons(
            &mut squad,
            &[0],
            &data,
            false,
            &outcome,
            &rolls,
            &incidents,
            "LANDING SITE // BURR",
            "JANUARY 14 2027",
            &mut book,
        );
        assert!(!awarded.is_empty());
        assert_eq!(squad[0].ribbon_level(RibbonKind::Shotgun), 1);
        assert_eq!(squad[0].ribbon_level(RibbonKind::Medic), 1);
        assert_eq!(squad[0].ribbon_level(RibbonKind::Explosives), 1);
        assert_eq!(squad[0].ribbon_level(RibbonKind::Survivor), 1);
        assert_eq!(squad[0].ribbon_level(RibbonKind::Creatures), 1, "live Tender capture awards CREATURES L1");
        assert_eq!(squad[0].ribbon_level(RibbonKind::Charmed), 1, "stray kill + 18% hit awards CHARMED L1");
        assert_eq!(squad[1].history.kia_mission, "LANDING SITE // BURR");
    }
