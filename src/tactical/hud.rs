use super::*;

pub fn draw(g: &mut Game) {
    let Some(mut b) = g.battle.take() else { return; };
    b.time += 0.0;
    let w = screen_width(); let h = screen_height();
    let cam = make_camera(&b);
    let light = scene_light(&b, g);
    // flashlights: count the frames since dark (drawing only)
    if is_dark(&b, g, &light) {
        b.lamp_dark = b.lamp_dark.saturating_add(1);
        b.lamp_bright = 0;
    } else {
        b.lamp_bright = b.lamp_bright.saturating_add(1);
        if b.lamp_bright > 30 { b.lamp_dark = 0; }
    }
    let flash_pairs = flashlight_pairs(&b, g.dbg_lights);
    // flares, fire and Glow (drawing only): arbitrated into <= 24 moving lamps;
    // the burning hand flare nearest cam.target casts shadows all round
    let hands = hand_flares(&b, g);
    let hand_candidates = hand_flare_candidates(&b, &hands);
    let hand_lamps: Vec<gfx::Lamp> = hand_candidates.iter().map(|c| c.lamp).collect();
    let sky_lamp = sky_flare(&b, g).map(|f| sky_flare_lamp(&f, sun_is_down(&b, g)));
    let flare_meshes = flare_fx(&b, g, &cam, &light);
    let fx_extra = crate::fx_lights::build_battle_fx(&b, g, &cam, &light, sky_lamp, &hand_lamps);
    let (lamps, round) = if g.dbg_fx == 0
        && hand_candidates.is_empty()
        && fx_extra.fire_lamps.is_empty()
        && fx_extra.glow_lamps.is_empty()
        && flash_pairs.len() <= gfx::MAX_LAMPS
    {
        if b.lamp_dark == 0 { b.active_flash_mask = 0; }
        (flash_pairs.into_iter().map(|(_, l)| l).collect(), None)
    } else {
        crate::fx_lights::arbitrate_battle_lamps_q71(
            &mut b,
            cam.target,
            &flash_pairs,
            &hand_candidates,
            &fx_extra.fire_lamps,
            &fx_extra.glow_lamps,
        )
    };
    let mut sm = build_scene(&b, g, &cam);
    if !fx_extra.lit.is_empty() {
        sm.lit.extend(fx_extra.lit);
    }
    // Back-to-front FX_LEVEL order: flat ground Glow pools first, then the further and nearer of fire vs flare plumes.
    let flare_d2 = hands.first().map(|f| f.pos.distance_squared(cam.position));
    let flare_behind_fire = match (flare_d2, fx_extra.fire_depth2) {
        (Some(fd), Some(frd)) => fd > frd,
        _ => false,
    };
    let mut fx = fx_extra.glow_fx;
    if flare_behind_fire {
        fx.extend(flare_meshes);
        fx.extend(fx_extra.fire_fx);
    } else {
        fx.extend(fx_extra.fire_fx);
        fx.extend(flare_meshes);
    }
    let mut gfx = g.gfx.take().unwrap_or_else(|| gfx::Gfx::new(w as u32, h as u32));
    if !b.gfx_ready {
        let half = TILE * 0.5;
        gfx.set_ground_map(TW as u16, TH as u16, &ground_map(&b), vec2(-half, -half), vec2(TW as f32 * TILE, TH as f32 * TILE));
        b.gfx_ready = true;
    }
    let centre = vec3((TW as f32 * 0.5 - 0.5) * TILE, 0.6, (TH as f32 * 0.5 - 0.5) * TILE);
    gfx.set_lamps_round(&lamps, cam.target, round);
    gfx.set_sky_lamp(sky_lamp);
    let smoke = !lamps.is_empty() && b.tiles.iter().any(|t| t.cloud_density() > 0);
    if lamps.is_empty() {
        gfx.set_air(0.0, None);
    } else {
        let half = TILE * 0.5;
        gfx.set_air(air_thickness(&b) * BEAM_SCATTER, Some((TW as u16, TH as u16, &air_map(&b), vec2(-half, -half), vec2(TW as f32 * TILE, TH as f32 * TILE))));
    }
    gfx.shadow_begin(&light, centre, 21.0 * TILE);
    for m in &sm.lit { draw_mesh(m); }
    // the four nearest flashlights cast shadows of their own
    gfx.lamp_shadows(|| for m in &sm.lit { draw_mesh(m); });
    gfx.scene_begin(&cam, &light);
    for m in &sm.lit { draw_mesh(m); }
    gfx.overlay_begin(&light, 0.0);
    for m in &sm.over { draw_mesh(m); }
    // beams show only where rain, snow, dust or smoke is in the air
    gfx.beams(&light, smoke);
    // the flares' sparks and smoke, lit by the flares themselves
    if !fx.is_empty() {
        gfx.overlay_begin(&light, FX_LEVEL);
        for m in &fx { draw_mesh(m); }
    }
    // Lamps and fire are fixed-brightness things; the camera opens up at
    // night, so hold them to a few stops over the scene or they burn white.
    let amb = light.sh[0] * 0.282095 + light.sh[1] * 0.488603;
    let lit = light.look.sun * light.sun_dir.y.max(0.0) + amb;
    let lit_lum = lit.x * 0.2126 + lit.y * 0.7152 + lit.z * 0.0722;
    let glow_k = (lit_lum * GLOW_PER_LIT / GLOW_LEVEL).clamp(0.0, 1.0);
    gfx.overlay_begin(&light, GLOW_LEVEL * glow_k);
    for m in &sm.glow { draw_mesh(m); }
    draw_selection_ring(&b);
    gfx.overlay_begin(&light, 20.0 * glow_k);
    draw_effects_3d(&b);
    let lens = gfx::Lens { ev_bias: light.snow * 0.5 + if sky_lamp.is_some_and(|l| l.shadows) { SKY_NIGHT_STOPS } else { 0.0 }, adapt_secs: if g.screenshot.is_some() { 0.0 } else { 1.5 }, vignette_stops: 0.25, ..Default::default() };
    gfx.finish(get_frame_time(), &lens);
    g.gfx = Some(gfx);
    draw_effects(&b, &cam, &g.ui);
    draw_underwater_fx(&b, &cam);
    // screen tint / muzzle light
    if b.screen_flash > 0.01 {
        draw_rectangle(0.0, 0.0, w, h, Color { r: 1.0, g: 0.75, b: 0.35, a: b.screen_flash * 0.12 });
    }
    draw_unit_overlays(g, &b, &cam);
    draw_hud(g, &mut b);
    // -------- target readout: the shot the current mode would take
    if b.phase == Phase::Player {
        // Unseen aliens (in fog) must not be revealed by the readout.
        let hovered = b.unit_at(b.hover.0, b.hover.1)
            .filter(|&t| !b.units[t].status.buried
                && tile_at(&b, b.units[t].x.round() as i32, b.units[t].y.round() as i32).visible);
        if let Some(ti) = hovered {
            let (target_rect, hint_rect) =
                crate::worker_voice_and_ui::compute_field_target_and_hint_rects(w, h, true);
            if b.units[ti].is_effective_civilian() {
                panel(hint_rect, Color { a: 0.92, ..PANEL }, CYAN);
                g.ui.bold(
                    hint_rect.x + 10.0,
                    hint_rect.y + 20.0,
                    8.5,
                    CYAN,
                    &crate::worker_voice_and_ui::normalize_small_font_kerning_punctuation(
                        "CIVILIAN // PRESS [V] ORDER TO CRAFT (8 TU)",
                    ),
                );
            } else if b.units[ti].is_player_hostile() {
                let u = b.units[b.selected].clone();
                let safe_wpn = u.weapon.min(g.data.weapons.len() - 1);
                let wd = g.data.weapons[safe_wpn].clone();
                let it = g.data.item(wd.game, wd.item);
                let mi = b.mode.idx();
                let cost = it.tu[mi];
                let odds = b.shot_odds(&g.data, b.selected, ti, b.mode);
                let chance = odds_text_for_weapon(odds.percent, b.mode, &wd);
                let los = !odds.blocked;
                let dist = ((b.units[ti].x - u.x).powi(2) + (b.units[ti].y - u.y).powi(2)).sqrt();
                if let (Some(a), Some(c)) = (project(&cam, b.muzzle_pos(b.selected)), project(&cam, b.chest_pos(ti))) {
                    let line = if !los { Color { a: 0.55, ..ui::RED } } else if u.tu >= cost as f32 && u.ammo > 0 { Color { a: 0.7, ..AMBER } } else { Color { a: 0.35, ..DIM } };
                    draw_line(a.x, a.y, c.x, c.y, 1.0, line);
                    draw_circle_lines(c.x, c.y, 13.0, 1.5, line);
                }
                let r = target_rect;
                panel(r, Color { a: 0.94, ..PANEL }, if los { CYAN_DIM } else { ui::RED });
                let target = b.units[ti].clone();
                g.ui.bold(r.x + 10.0, r.y + 18.0, 8.5, ui::RED, &g.ui.fit(8.5, &target.name, r.w - 20.0, true));
                g.ui.text(r.x + 10.0, r.y + 32.0, 8.0, DIM, &format!("HP {}/{}   ARMOUR {}", target.hp.max(0), target.max_hp, target.armor));
                draw_rectangle(r.x + 8.0, r.y + 39.0, r.w - 16.0, 1.0, Color { a: 0.35, ..CYAN_DIM });
                if u.unit_species == crate::refugees::Species::Regent {
                    g.ui.bold(r.x + 10.0, r.y + 56.0, 10.0, CYAN, "REACH ONLY — NO FIREARM");
                    g.ui.text(r.x + 10.0, r.y + 72.0, 7.5, DIM, "PRESS [P] TO OPEN REACH");
                } else if !los {
                    g.ui.bold(r.x + 10.0, r.y + 56.0, 10.0, ui::RED, "NO LINE OF FIRE");
                    g.ui.text(r.x + 10.0, r.y + 72.0, 7.5, DIM, "MOVE TO A CLEAR LANE");
                } else {
                    let ready = u.tu >= cost as f32 && (u.ammo > 0 || wd.infinite);
                    g.ui.bold(r.x + 10.0, r.y + 57.0, 12.0, if ready { CYAN } else { DIM }, &format!("{}  {}", b.mode.label(), chance));
                    g.ui.text(r.x + 96.0, r.y + 57.0, 8.0, if ready { TEXT } else { DIM }, &format!("{} TU", cost));
                    g.ui.text(r.x + 146.0, r.y + 57.0, 8.0, DIM, &format!("{:.0} TILES", dist));
                    g.ui.text(r.x + 10.0, r.y + 74.0, 7.5, DIM, if ready { "RIGHT CLICK TO FIRE" } else { "NOT ENOUGH TU OR AMMO" });
                }
            }
        }
    }
    // log
    let mut y = 58.0;
    for (text, col, age) in b.log.iter().rev().take(5) {
        let a = (1.2 - age / 25.0).clamp(0.25, 1.0);
        let tw = g.ui.width(9.5, text) + 16.0;
        draw_rectangle(w - tw - 12.0, y - 12.0, tw, 16.0, Color { a: 0.55 * a, ..BG });
        g.ui.text(w - tw - 4.0, y, 9.5, Color { a, ..*col }, text);
        y += 17.0;
    }
    // hover reticle
    if b.phase == Phase::Player {
        if let Some((tx, ty)) = Some(b.hover) {
            if in_bounds(tx, ty) {
                let t = tile_at(&b, tx, ty);
                let p = world_pos(tx as f32, ty as f32, t.h) + vec3(0.0, 0.03, 0.0);
                if let Some(sp) = project(&cam, p) {
                    draw_circle_lines(sp.x, sp.y, 8.0, 1.0, Color { a: 0.7, ..CYAN });
                }
            }
        }
    }
    if b.show_help {
        let r = Rect::new(w * 0.16, h * 0.16, w * 0.62, h * 0.62);
        panel(r, PANEL, CYAN);
        g.ui.bold(r.x + 20.0, r.y + 28.0, 18.0, CYAN, "FIELD VIEW CONTROLS");
        let lines = [
            "LEFT CLICK a soldier to select. LEFT CLICK a tile to move.",
            "RIGHT CLICK an alien to fire. 1 / 2 / 3 choose auto, snap, aimed.",
            "K kneel (+15% aim). F knife/melee. C radar/sonar scan. O overwatch. R reload. H kit. G grenade.",
            "TAB next soldier. OVERWATCH uses the snap-shot TU you leave unspent.",
            "SPACE ends your turn. X withdraws to the craft (press twice). Q / E rotate. W A S D pans.",
            "Mouse wheel zooms. The selected soldier is the camera anchor.",
            "Every shot is rolled: accuracy first, then damage against armour.",
            "AP costs, ammo and time units are shown on the control bar.",
        ];
        let mut yy = r.y + 58.0;
        for l in lines { g.ui.text(r.x + 20.0, yy, 11.0, TEXT, l); yy += 21.0; }
        if button(&g.ui, Rect::new(r.x + r.w - 120.0, r.y + r.h - 42.0, 100.0, 28.0), "CLOSE", Btn::Normal, true) { b.show_help = false; }
    }
    if b.inventory_open {
        draw_tactical_inventory(g, &mut b);
    }
    if b.psi_open {
        draw_tactical_psi(g, &mut b);
    }
    g.battle = Some(b);
}

pub(super) fn draw_hud(g: &mut Game, b: &mut Battle) {
    let w = screen_width(); let h = screen_height();
    let bar_h = 96.0;
    let y0 = h - bar_h;
    draw_rectangle(0.0, y0, w, bar_h, Color { r: 0.008, g: 0.024, b: 0.034, a: 0.97 });
    draw_rectangle(0.0, y0, w, 1.0, Color { a: 0.6, ..CYAN });
    b.hud_health = true; b.hud_ammo = true; b.hud_objective = true;
    if let Some(u) = b.units.get(b.selected).cloned() {
        // portrait
        let pr = Rect::new(10.0, y0 + 10.0, 60.0, 76.0);
        draw_rectangle(pr.x, pr.y, pr.w, pr.h, Color { a: 0.85, ..BG });
        ui::portrait(&g.ui, pr, u.look, b.time, false);
        g.ui.bold(78.0, y0 + 21.0, 12.0, TEXT, &u.name);
        g.ui.text(78.0, y0 + 35.0, 8.5, DIM, &format!("{} // {}", RANKS[u.rank as usize], if u.kneeling { "KNEELING" } else { "STANDING" }));
        g.ui.text(78.0, y0 + 51.0, 8.0, DIM, "TU");
        bar(Rect::new(92.0, y0 + 45.0, 78.0, 5.0), u.tu, u.max_tu, CYAN, Color { a: 0.3, ..BLACK });
        g.ui.text(174.0, y0 + 51.0, 8.0, CYAN, &format!("{:.0}/{:.0}", u.tu, u.max_tu));
        g.ui.text(78.0, y0 + 65.0, 8.0, DIM, "HP");
        bar(Rect::new(92.0, y0 + 59.0, 78.0, 5.0), u.hp as f32, u.max_hp as f32, if u.hp * 2 < u.max_hp { ui::RED } else { ui::GREEN }, Color { a: 0.3, ..BLACK });
        g.ui.text(174.0, y0 + 65.0, 8.0, ui::GREEN, &format!("{}/{}", u.hp, u.max_hp));
        g.ui.text(78.0, y0 + 80.0, 8.0, DIM, &format!("ARM {}  MOR {}  WND {}", u.armor_cur[0], u.morale, u.wounds));

        // weapon block
        let wx = 240.0;
        let wdef = g.data.weapons[u.weapon].clone();
        // Wave 48: 2D vector weapon silhouette icon
        let ico_r = Rect::new(wx, y0 + 8.0, 40.0, 22.0);
        draw_rectangle(ico_r.x, ico_r.y, ico_r.w, ico_r.h, Color { r: 0.015, g: 0.032, b: 0.044, a: 0.90 });
        draw_rectangle_lines(ico_r.x, ico_r.y, ico_r.w, ico_r.h, 0.75, Color { a: 0.35, ..CYAN_DIM });
        for rc in crate::gear_and_base_visuals::build_weapon_icon(wdef.name) {
            draw_rectangle(
                ico_r.x + rc.x * ico_r.w,
                ico_r.y + rc.y * ico_r.h,
                (rc.w * ico_r.w).max(1.5),
                (rc.h * ico_r.h).max(1.5),
                Color::new(rc.color[0], rc.color[1], rc.color[2], rc.color[3]),
            );
        }
        g.ui.bold(wx + 46.0, y0 + 20.0, 12.5, AMBER, wdef.name);
        g.ui.text(wx, y0 + 35.0, 8.0, DIM, &format!("{} // DMG{}", g.data.ammo_name(&wdef), g.data.weapon_damage(&wdef)));
        g.ui.text(wx, y0 + 51.0, 11.0, if u.ammo > 0 { TEXT } else { ui::RED }, &format!("AMMO {}/{}", u.ammo, g.data.clip_size(&wdef)));
        g.ui.text(wx + 108.0, y0 + 51.0, 8.0, DIM, &format!("SPARE {}", u.spare));
        let mut bx = wx;
        for m in [ShotMode::Auto, ShotMode::Snap, ShotMode::Aimed] {
            let mi = m.idx();
            let wa = g.data.item(wdef.game, wdef.item).acc[mi] as i32;
            let cost = g.data.item(wdef.game, wdef.item).tu[mi];
            let target = b.unit_at(b.hover.0, b.hover.1)
                .filter(|&t| b.units[t].is_player_hostile()
                    && !b.units[t].status.buried
                    && tile_at(b, b.units[t].x.round() as i32, b.units[t].y.round() as i32).visible);
            // No target, no number: only the real shot_odds figure is ever shown.
            let chance = match target {
                Some(t) if wa > 0 => {
                    let o = b.shot_odds(&g.data, b.selected, t, m);
                    // Blocked line: the shot is refused, so show no number.
                    if o.blocked { String::new() } else { odds_text_for_weapon(o.percent, m, &wdef) }
                }
                Some(_) => "0%".to_string(),
                None => String::new(),
            };
            let r = Rect::new(bx, y0 + 58.0, 72.0, 30.0);
            let enabled = wa > 0 && u.tu >= cost as f32 && (u.ammo > 0 || wdef.infinite);
            let hover = r.contains(vec2(mouse_position().0, mouse_position().1));
            draw_rectangle(r.x, r.y, r.w, r.h, if b.mode == m { Color { r: 0.08, g: 0.22, b: 0.24, a: 1.0 } } else if hover { Color { a: 0.15, ..PANEL_2 } } else { Color { a: 0.3, ..PANEL } });
            draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, if b.mode == m { CYAN } else { Color { a: 0.35, ..CYAN_DIM } });
            g.ui.center(r.x + r.w * 0.5, r.y + 12.0, 8.5, if enabled { if b.mode == m { CYAN } else { TEXT } } else { DIM }, m.label());
            g.ui.center(r.x + r.w * 0.5, r.y + 23.0, 7.5, if enabled { AMBER } else { DIM }, &if chance.is_empty() { format!("{}TU", cost) } else { format!("{} {}TU", chance, cost) });
            if hover && is_mouse_button_released(MouseButton::Left) && wa > 0 { b.withdraw_armed = false; b.mode = m; }
            bx += 75.0;
        }
        let can_blade = b.can_melee_sidearm(&g.data, b.selected)
            && b.melee_tu_cost(&g.data, b.selected).map(|c| u.tu >= c as f32).unwrap_or(false);
        let blade_label = if wdef.cat == Cat::Melee { "MELEE [F]" } else { "KNIFE [F]" };
        let can_scan = b.phase == Phase::Player && u.alive && u.has_scanner && u.tu >= RADAR_SCAN_TU as f32;
        if button(&g.ui, Rect::new(bx + 2.0, y0 + 60.0, 42.0, 26.0), "FIRE", Btn::Danger, true) { b.fire_clicked = true; }
        if button(&g.ui, Rect::new(bx + 46.0, y0 + 60.0, 54.0, 26.0), blade_label, Btn::Normal, can_blade) { b.melee_clicked = true; }
        if button(&g.ui, Rect::new(bx + 102.0, y0 + 60.0, 46.0, 26.0), "RELOAD", Btn::Normal, true) { b.reload_clicked = true; }
        if button(&g.ui, Rect::new(bx + 150.0, y0 + 60.0, 42.0, 26.0), "KNEEL", Btn::Normal, true) { b.kneel_clicked = true; }
        if button(&g.ui, Rect::new(bx + 194.0, y0 + 60.0, 50.0, 26.0), "GRENADE", Btn::Normal, b.units[b.selected].grenades > 0) { b.grenade_clicked = true; }
        if button(&g.ui, Rect::new(bx + 246.0, y0 + 60.0, 42.0, 26.0), "SMOKE", Btn::Normal, b.units[b.selected].smoke_grenades > 0) { b.smoke_clicked = true; }
        if button(&g.ui, Rect::new(bx + 290.0, y0 + 60.0, 48.0, 26.0), "SCAN [C]", Btn::Normal, can_scan) {
            b.withdraw_armed = false;
            g.audio.play_click();
            let sel = b.selected;
            b.radar_scan(g, sel);
        }
        if button(&g.ui, Rect::new(bx + 340.0, y0 + 60.0, 48.0, 26.0), "GEAR [I]", if b.inventory_open { Btn::Amber } else { Btn::Primary }, true) { b.inventory_clicked = true; }
        if button(&g.ui, Rect::new(bx + 390.0, y0 + 60.0, 44.0, 26.0), "REACH", if b.psi_open { Btn::Amber } else { Btn::Primary }, true) { b.psi_clicked = true; }

        // -------- squad strip
        let players: Vec<usize> = b.units.iter().enumerate()
            .filter(|(_, u)| u.side == Side::Player)
            .map(|(i, _)| i).collect();
        if !players.is_empty() {
            let sq_x = (bx + 440.0).max(740.0);
            let sq_label_y = y0 + 10.0;
            g.ui.label(sq_x, sq_label_y, 8.0, DIM, "SQUAD");
            let right_edge = w - 318.0;
            let step = ((right_edge - sq_x) / players.len() as f32).clamp(34.0, 60.0);
            for (k, pi) in players.iter().enumerate() {
                let u = &b.units[*pi];
                let r = Rect::new(sq_x + k as f32 * step, y0 + 16.0, step - 4.0, 44.0);
                let selected = *pi == b.selected;
                let hover = r.contains(vec2(mouse_position().0, mouse_position().1));
                draw_rectangle(r.x, r.y, r.w, r.h, if selected { Color { r: 0.05, g: 0.19, b: 0.21, a: 1.0 } } else if hover { Color { a: 0.16, ..PANEL_2 } } else { Color { a: 0.08, ..PANEL } });
                if selected { draw_rectangle(r.x, r.y, r.w, 2.0, CYAN); }
                draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, if selected { CYAN } else { Color { a: 0.3, ..CYAN_DIM } });
                let short = u.name.split_whitespace().last().unwrap_or("?");
                let fit_w = if u.overwatch { r.w - 22.0 } else { r.w - 9.0 };
                g.ui.text(r.x + 5.0, r.y + 12.0, 8.0, if u.alive { TEXT } else { ui::RED }, &g.ui.fit(8.0, short, fit_w.max(12.0), false));
                if u.overwatch && u.alive {
                    g.ui.bold(r.x + r.w - 16.0, r.y + 12.0, 6.5, AMBER, "OW");
                }
                let hp_col = if u.hp * 2 < u.max_hp { ui::RED } else if u.hp * 4 < u.max_hp * 3 { AMBER } else { ui::GREEN };
                bar(Rect::new(r.x + 5.0, r.y + 20.0, r.w - 10.0, 4.0), u.hp as f32, u.max_hp as f32, hp_col, Color { a: 0.3, ..BLACK });
                bar(Rect::new(r.x + 5.0, r.y + 28.0, r.w - 10.0, 4.0), u.tu, u.max_tu, CYAN, Color { a: 0.3, ..BLACK });
                g.ui.text(r.x + 5.0, r.y + 40.0, 6.5, DIM, &format!("{}/{}", u.hp.max(0), u.max_hp));
                if hover && is_mouse_button_released(MouseButton::Left) { b.withdraw_armed = false; b.selected = *pi; b.refresh_move_tiles(); }
            }
            // equipment + OVERWATCH state + Wave 48 FLARE / SPRAY / MINE buttons under the strip
            let can_ow = b.can_overwatch(&g.data, b.selected);
            let on_ow = b.units.get(b.selected).map(|u| u.alive && u.overwatch).unwrap_or(false) && can_ow;
            let sy = y0 + 78.0;
            let ex = sq_x + 4.0;
            let can_ord = b.phase == Phase::Player && u.alive && !b.inventory_open && !b.psi_open;
            let (hx, hy) = if in_bounds(b.hover.0, b.hover.1) {
                b.hover
            } else {
                (u.x.round() as i32, u.y.round() as i32)
            };
            if button(&g.ui, Rect::new(ex, y0 + 64.0, 44.0, 22.0), "FLR [Y]", Btn::Amber, can_ord && !b.underwater) {
                b.withdraw_armed = false;
                let sel = b.selected;
                match b.resolve_launch_sky_flare(sel, hx, hy) {
                    Ok(z) => {
                        g.audio.play_click();
                        b.log(format!("SKY FLARE LAUNCHED AT ({}, {}) — {} TURNS.", z.x, z.y, z.turns_left), AMBER);
                    }
                    Err(e) => b.log(format!("SKY FLARE: {}", e.to_ascii_uppercase()), DIM),
                }
            }
            if button(&g.ui, Rect::new(ex + 46.0, y0 + 64.0, 44.0, 22.0), "SPR [U]", Btn::Primary, can_ord) {
                b.withdraw_armed = false;
                let sel = b.selected;
                let (ux, uy) = (u.x.round() as i32, u.y.round() as i32);
                match b.resolve_use_neutralising_spray(sel, ux, uy) {
                    Ok(res) => {
                        g.audio.play_click();
                        b.log(
                            format!("SPRAY DEPLOYED AT ({}, {}): {} POOLS, {} FIRES QUENCHED.", ux, uy, res.pools_cleared, res.fires_quenched),
                            CYAN,
                        );
                    }
                    Err(e) => b.log(format!("SPRAY: {}", e.to_ascii_uppercase()), DIM),
                }
            }
            if button(&g.ui, Rect::new(ex + 92.0, y0 + 64.0, 44.0, 22.0), "MIN [M]", Btn::Normal, can_ord) {
                b.withdraw_armed = false;
                let sel = b.selected;
                let within = b.units.get(sel).is_some_and(|su| {
                    let dx = su.x.round() as i32 - hx;
                    let dy = su.y.round() as i32 - hy;
                    (dx * dx + dy * dy) <= 2
                });
                if !within {
                    b.log("TRIP MINE: TARGET MUST BE ADJACENT (<= 1.5 TILES).", DIM);
                } else {
                    match b.resolve_place_trip_mine(sel, hx, hy) {
                        Ok(m) => {
                            g.audio.play_click();
                            b.log(format!("TRIP MINE ARMED AT ({}, {}).", m.x, m.y), AMBER);
                        }
                        Err(e) => b.log(format!("TRIP MINE: {}", e.to_ascii_uppercase()), DIM),
                    }
                }
            }
            if button(&g.ui, Rect::new(ex + 138.0, y0 + 64.0, 44.0, 22.0), "STM [J]", Btn::Normal, can_ord) {
                b.withdraw_armed = false;
                let sel = b.selected;
                let doses = b.units.get(sel).map(|su| su.status.stim_doses_used).unwrap_or(0);
                match b.resolve_use_combat_stim(sel, doses) {
                    Ok(out) => {
                        g.audio.play_click();
                        let col = if out.toxicity_applied { AMBER } else { ui::GREEN };
                        let sfx = if out.toxicity_applied { " (OVERDOSE TOXICITY!)" } else { "" };
                        b.log(
                            format!("COMBAT STIM #{}: TU {:.0}, STUN {}, MORALE {}{}.", out.doses_used, out.new_tu, out.new_stun, out.new_morale, sfx),
                            col,
                        );
                    }
                    Err(e) => b.log(format!("COMBAT STIM: {}", e.to_ascii_uppercase()), DIM),
                }
            }
            if let Some(su) = b.units.get(b.selected) {
                g.ui.text(ex + 186.0, sy, 6.8, DIM, &format!("G{} S{} K{}", su.grenades, su.smoke_grenades, su.medkits));
            }
            let (ow_col, ow_txt) = if on_ow {
                (AMBER, "OW [O]")
            } else if can_ow {
                (CYAN, "OW RDY [O]")
            } else {
                (DIM, "NO OW")
            };
            g.ui.text(ex + 236.0, sy, 6.8, ow_col, ow_txt);
        }

        // operation / overwatch / withdraw / end turn (right)
        let rx = w - 304.0;
        let mname = b.mission.name.clone();
        g.ui.label(rx, y0 + 17.0, 8.0, DIM, "OPERATION");
        g.ui.bold(rx, y0 + 31.0, 9.0, TEXT, &g.ui.fit(9.0, &mname, 292.0, true));
        let env = if b.underwater {
            "UNDERWATER // DIVE GEAR".to_string()
        } else {
            format!("ENV // {}", b.weather_desc)
        };
        g.ui.text(rx, y0 + 44.0, 7.5, if b.underwater { CYAN } else { DIM }, &g.ui.fit(7.5, &env, 292.0, false));
        let wild_n = b.alive_wild();
        let flares_n = b.sky_flare_zones.iter().filter(|z| z.turns_left > 0).count();
        let mines_n = b.armed_trip_mines.len();
        let husks_n = b.husk_nodes.iter().filter(|h| !h.burst && !h.neutralised).count();
        let mut hostiles_line = if wild_n > 0 {
            format!("T{} HOST {} (+{}W) REA {}", b.turn, b.alive_aliens(), wild_n, b.reaction_shots)
        } else {
            format!("T{} HOST {} REA {}", b.turn, b.alive_aliens(), b.reaction_shots)
        };
        if flares_n > 0 {
            hostiles_line.push_str(&format!(" FLR:{}", flares_n));
        }
        if mines_n > 0 {
            hostiles_line.push_str(&format!(" MIN:{}", mines_n));
        }
        if husks_n > 0 {
            hostiles_line.push_str(&format!(" HSK:{}", husks_n));
        }
        g.ui.text(rx, y0 + 56.0, 7.5, DIM, &g.ui.fit(7.5, &hostiles_line, 292.0, false));
        let can_cmd = b.phase == Phase::Player && !b.inventory_open && !b.psi_open;
        let can_ow_btn = can_cmd
            && b.units.get(b.selected).map(|su| su.alive && (su.overwatch || b.can_overwatch(&g.data, b.selected))).unwrap_or(false);
        let ow_active = b.units.get(b.selected).map(|su| su.alive && su.overwatch).unwrap_or(false);
        let ow_label = if ow_active { "OVERWATCH ON" } else { "OVERWATCH [O]" };
        if button(&g.ui, Rect::new(rx, y0 + 63.0, 96.0, 24.0), ow_label, if ow_active { Btn::Amber } else { Btn::Normal }, can_ow_btn) {
            b.withdraw_armed = false;
            g.audio.play_click();
            b.toggle_overwatch(&g.data, b.selected);
        }
        let wd_label = if b.withdraw_armed { "CONFIRM [X]" } else { "WITHDRAW [X]" };
        if button(&g.ui, Rect::new(rx + 100.0, y0 + 63.0, 96.0, 24.0), wd_label, if b.withdraw_armed { Btn::Danger } else { Btn::Normal }, can_cmd) {
            g.audio.play_click();
            b.press_withdraw(g);
        }
        if button(&g.ui, Rect::new(rx + 200.0, y0 + 63.0, 92.0, 24.0), "END TURN", Btn::Amber, b.phase == Phase::Player) { b.end_turn_clicked = true; }
    }
    // turn banner
    let bw = 190.0;
    draw_rectangle(w * 0.5 - bw * 0.5, 0.0, bw, 28.0, Color { r: 0.008, g: 0.025, b: 0.038, a: 0.94 });
    let banner_col = if b.phase == Phase::Player { CYAN } else if b.withdrawn { AMBER } else { ui::RED };
    let banner_txt = if b.phase == Phase::Player { "YOUR TURN" } else if b.phase == Phase::Alien { "ALIEN TURN" } else if b.phase == Phase::Victory { "VICTORY" } else if b.withdrawn { "WITHDRAWN" } else { "DEFEAT" };
    g.ui.center(w * 0.5, 19.0, 11.0, banner_col, banner_txt);
    let (obj_col, obj) = if b.withdraw_armed && b.phase == Phase::Player {
        (AMBER, "PRESS WITHDRAW [X] AGAIN TO EVACUATE CRAFT (ESC TO CANCEL)")
    } else if b.underwater {
        (DIM, "ELIMINATE ALL HOSTILES // DIVE GEAR ON")
    } else {
        (DIM, "ELIMINATE ALL HOSTILES")
    };
    g.ui.center(w * 0.5, 40.0, 8.0, obj_col, obj);

    // Multi-level floor view controls on top right
    draw_rectangle(w - 180.0, 8.0, 170.0, 28.0, Color { r: 0.01, g: 0.02, b: 0.03, a: 0.85 });
    draw_rectangle_lines(w - 180.0, 8.0, 170.0, 28.0, 1.0, Color { a: 0.45, ..CYAN_DIM });
    g.ui.bold(w - 172.0, 25.0, 9.5, CYAN, &format!("FLOOR LVL {}", b.view_level));
    if button(&g.ui, Rect::new(w - 85.0, 11.0, 34.0, 22.0), "LVL ▼", Btn::Ghost, b.view_level > 0) { b.lvl_down_clicked = true; }
    if button(&g.ui, Rect::new(w - 45.0, 11.0, 34.0, 22.0), "LVL ▲", Btn::Ghost, b.view_level < 2) { b.lvl_up_clicked = true; }

    // small control hint, tucked under the top banner on its own dark strip
    draw_rectangle(0.0, 46.0, w, 15.0, Color { r: 0.01, g: 0.02, b: 0.03, a: 0.55 });
    g.ui.text(10.0, 57.0, 7.5, Color { a: 0.85, ..TEXT }, "LMB MOVE  RMB FIRE  1-3 MODE  K KNEEL  F MELEE  C SCAN  O OVERWATCH  R RELOAD  H KIT  G GRENADE  I GEAR  P REACH  X WITHDRAW  [/] LEVEL  TAB NEXT  SPACE END TURN");
}

pub(super) fn draw_tactical_inventory(g: &mut Game, b: &mut Battle) {
    let sw = screen_width();
    let sh = screen_height();

    // Dark backdrop overlay
    draw_rectangle(0.0, 0.0, sw, sh, Color { r: 0.0, g: 0.01, b: 0.02, a: 0.84 });

    let pw = 860.0f32.min(sw - 32.0);
    let ph = 590.0f32.min(sh - 32.0);
    let px = (sw - pw) * 0.5;
    let py = (sh - ph) * 0.5;
    let modal = Rect::new(px, py, pw, ph);

    panel(modal, Color { r: 0.02, g: 0.06, b: 0.09, a: 0.98 }, CYAN);
    draw_rectangle(modal.x, modal.y, modal.w, 40.0, Color { r: 0.04, g: 0.12, b: 0.16, a: 0.95 });
    draw_rectangle(modal.x, modal.y + 40.0, modal.w, 1.0, CYAN_DIM);

    let Some(u) = b.units.get(b.selected).cloned() else { return; };

    g.ui.bold(modal.x + 16.0, modal.y + 26.0, 13.0, CYAN, "TACTICAL INVENTORY & EQUIPMENT PAPERDOLL // TIME UNIT COSTS");
    let close_btn = Rect::new(modal.x + modal.w - 110.0, modal.y + 8.0, 96.0, 26.0);
    if button(&g.ui, close_btn, "CLOSE [ESC]", Btn::Danger, true) {
        g.audio.play_click();
        b.inventory_open = false;
        return;
    }

    // Soldier status banner
    let sy = modal.y + 52.0;
    let pr = Rect::new(modal.x + 16.0, sy, 54.0, 68.0);
    draw_rectangle(pr.x, pr.y, pr.w, pr.h, Color { a: 0.85, ..BG });
    ui::portrait(&g.ui, pr, u.look, b.time, false);

    let bx = modal.x + 80.0;
    g.ui.bold(bx, sy + 16.0, 14.0, TEXT, &u.name);
    g.ui.text(bx, sy + 30.0, 9.5, DIM, &format!("{} // ARMOR: {} (AC {})", RANKS[u.rank as usize], ARMORS[u.armor as usize % ARMORS.len()].name, u.armor_class));

    let wdef = g.data.weapons[u.weapon].clone();
    let w_wt = g.data.item(wdef.game, wdef.item).weight as i32;
    let arm_wt = ARMORS[u.armor as usize % ARMORS.len()].weight;
    let ammo_wt = (u.spare + 1) * 2;
    let gren_wt = u.grenades as i32 * 3;
    let smoke_wt = u.smoke_grenades as i32 * 2;
    let med_wt = u.medkits as i32 * 5;
    let total_wt = w_wt + arm_wt + ammo_wt + gren_wt + smoke_wt + med_wt;
    let strength = 45;
    let encumbered = total_wt > strength;

    g.ui.text(bx, sy + 48.0, 9.0, CYAN, &format!("TU: {:.0} / {:.0}", u.tu, u.max_tu));
    bar(Rect::new(bx + 75.0, sy + 41.0, 70.0, 6.0), u.tu, u.max_tu, CYAN, Color { a: 0.3, ..BLACK });

    g.ui.text(bx + 160.0, sy + 48.0, 9.0, ui::GREEN, &format!("HP: {} / {}", u.hp, u.max_hp));
    bar(Rect::new(bx + 225.0, sy + 41.0, 70.0, 6.0), u.hp as f32, u.max_hp as f32, ui::GREEN, Color { a: 0.3, ..BLACK });

    let wt_col = if encumbered { ui::RED } else { ui::GREEN };
    g.ui.text(bx + 310.0, sy + 48.0, 9.0, wt_col, &format!("WEIGHT: {}kg / {}kg", total_wt, strength));
    g.ui.text(bx + 440.0, sy + 48.0, 8.5, if encumbered { ui::RED } else { DIM }, if encumbered { "OVERBURDENED" } else { "OPTIMAL LOAD" });

    // -------------------------------------------------------------
    // PAPERDOLL EQUIPMENT GRID (Left column: 410px wide)
    // -------------------------------------------------------------
    let grid_x = modal.x + 16.0;
    let grid_y = sy + 76.0;
    g.ui.bold(grid_x, grid_y + 12.0, 11.0, CYAN, "COMBAT READY SLOTS (BODY PAPERDOLL)");

    // Slot 0: RIGHT HAND (Primary Weapon)
    let rh_r = Rect::new(grid_x, grid_y + 22.0, 196.0, 72.0);
    panel(rh_r, Color { a: 0.7, ..PANEL_2 }, CYAN);
    g.ui.bold(rh_r.x + 8.0, rh_r.y + 16.0, 9.5, CYAN, "RIGHT HAND [PRIMARY]");
    g.ui.bold(rh_r.x + 8.0, rh_r.y + 32.0, 11.0, TEXT, wdef.name);
    g.ui.text(rh_r.x + 8.0, rh_r.y + 46.0, 8.5, DIM, &format!("AMMO: {}/{}  //  DMG: {}", u.ammo, g.data.clip_size(&wdef), g.data.weapon_damage(&wdef)));
    if button(&g.ui, Rect::new(rh_r.x + 8.0, rh_r.y + 51.0, 86.0, 17.0), "RELOAD (-15 TU)", Btn::Normal, u.tu >= 15.0 && u.spare > 0 && u.ammo < g.data.clip_size(&wdef)) {
        b.units[b.selected].tu -= 15.0;
        let clip = g.data.clip_size(&wdef);
        let need = clip - b.units[b.selected].ammo;
        b.units[b.selected].ammo = (b.units[b.selected].ammo + need).min(clip);
        b.units[b.selected].spare -= 1;
        g.audio.play_reload();
        b.log("RELOADED FROM SPARE MAG.", CYAN);
    }
    if button(&g.ui, Rect::new(rh_r.x + 98.0, rh_r.y + 51.0, 90.0, 17.0), "TO PACK (-12 TU)", Btn::Ghost, u.tu >= 12.0) {
        b.units[b.selected].tu -= 12.0;
        g.audio.play_equip();
        b.log("STOWED WEAPON TO BACKPACK.", DIM);
    }

    // Slot 1: LEFT HAND (Off-hand / Tactical device)
    let lh_r = Rect::new(grid_x + 204.0, grid_y + 22.0, 196.0, 72.0);
    panel(lh_r, Color { a: 0.7, ..PANEL_2 }, CYAN_DIM);
    g.ui.bold(lh_r.x + 8.0, lh_r.y + 16.0, 9.5, CYAN, "LEFT HAND [OFFHAND]");
    let offhand_item = if u.grenades > 0 { "FRAG GRENADE [READY]" } else if u.smoke_grenades > 0 { "SMOKE CANISTER" } else { "EMPTY (FREE HAND)" };
    g.ui.bold(lh_r.x + 8.0, lh_r.y + 32.0, 10.5, if u.grenades > 0 || u.smoke_grenades > 0 { AMBER } else { DIM }, offhand_item);
    g.ui.text(lh_r.x + 8.0, lh_r.y + 46.0, 8.5, DIM, "QUICK DRAW / UTILITY");
    if u.grenades > 0
        && button(&g.ui, Rect::new(lh_r.x + 8.0, lh_r.y + 51.0, 88.0, 17.0), "PRIME (-14 TU)", Btn::Normal, u.tu >= 14.0) {
            b.units[b.selected].tu -= 14.0;
            g.audio.play_equip();
            b.log("FRAG GRENADE FUSE SET [0 TURNS].", AMBER);
        }

    // Shoulders
    let sh_y = grid_y + 102.0;
    let r_sh = Rect::new(grid_x, sh_y, 196.0, 48.0);
    panel(r_sh, Color { a: 0.6, ..PANEL }, CYAN_DIM);
    g.ui.bold(r_sh.x + 8.0, r_sh.y + 14.0, 9.0, CYAN, "R. SHOULDER [MAG 1]");
    let has_mag1 = u.spare > 0;
    let mag1_str = format!("{} CLIP (2kg)", wdef.short);
    g.ui.text(r_sh.x + 8.0, r_sh.y + 28.0, 9.5, TEXT, if has_mag1 { &mag1_str } else { "EMPTY" });
    if button(&g.ui, Rect::new(r_sh.x + 104.0, r_sh.y + 12.0, 84.0, 22.0), "DRAW (-3 TU)", Btn::Ghost, u.tu >= 3.0 && has_mag1) {
        b.units[b.selected].tu -= 3.0;
        g.audio.play_equip();
        b.log("DRAWN MAG FROM SHOULDER HARNESS.", CYAN);
    }

    let l_sh = Rect::new(grid_x + 204.0, sh_y, 196.0, 48.0);
    panel(l_sh, Color { a: 0.6, ..PANEL }, CYAN_DIM);
    g.ui.bold(l_sh.x + 8.0, l_sh.y + 14.0, 9.0, CYAN, "L. SHOULDER [MAG 2]");
    let has_mag2 = u.spare > 1;
    let mag2_str = format!("{} CLIP (2kg)", wdef.short);
    g.ui.text(l_sh.x + 8.0, l_sh.y + 28.0, 9.5, TEXT, if has_mag2 { &mag2_str } else { "EMPTY" });
    if button(&g.ui, Rect::new(l_sh.x + 104.0, l_sh.y + 12.0, 84.0, 22.0), "DRAW (-3 TU)", Btn::Ghost, u.tu >= 3.0 && has_mag2) {
        b.units[b.selected].tu -= 3.0;
        g.audio.play_equip();
        b.log("DRAWN MAG FROM SHOULDER HARNESS.", CYAN);
    }

    // Belt Slots (4 slots)
    let belt_y = sh_y + 56.0;
    g.ui.bold(grid_x, belt_y + 12.0, 10.0, CYAN, "TACTICAL BELT HARNESS (4 TU EQUIP COST)");
    let bw = 94.0;
    let belt_slots = [
        ("BELT 1", if u.grenades > 0 { "FRAG GRENADE" } else { "EMPTY" }, u.grenades > 0),
        ("BELT 2", if u.smoke_grenades > 0 { "SMOKE CAN." } else { "EMPTY" }, u.smoke_grenades > 0),
        ("BELT 3", if u.spare > 2 { "EXTRA MAG" } else { "EMPTY" }, u.spare > 2),
        ("BELT 4", "TRIP MINE", false),
    ];
    for (i, (slabel, sitem, has_item)) in belt_slots.iter().enumerate() {
        let br = Rect::new(grid_x + i as f32 * (bw + 8.0), belt_y + 18.0, bw, 52.0);
        panel(br, Color { a: 0.6, ..PANEL }, if *has_item { CYAN_DIM } else { Color { a: 0.25, ..DIM } });
        g.ui.bold(br.x + 6.0, br.y + 14.0, 8.5, CYAN, slabel);
        g.ui.text(br.x + 6.0, br.y + 28.0, 8.0, if *has_item { TEXT } else { DIM }, sitem);
        if button(&g.ui, Rect::new(br.x + 6.0, br.y + 32.0, br.w - 12.0, 16.0), "TAKE (-4 TU)", Btn::Ghost, *has_item && u.tu >= 4.0) {
            b.units[b.selected].tu -= 4.0;
            g.audio.play_equip();
            b.log("DRAWN FROM BELT HARNESS.", CYAN);
        }
    }

    // Legs / Thigh Holsters
    let leg_y = belt_y + 78.0;
    let r_leg = Rect::new(grid_x, leg_y, 196.0, 44.0);
    panel(r_leg, Color { a: 0.6, ..PANEL }, CYAN_DIM);
    g.ui.bold(r_leg.x + 8.0, r_leg.y + 14.0, 9.0, CYAN, "RIGHT THIGH HOLSTER");
    g.ui.text(r_leg.x + 8.0, r_leg.y + 28.0, 8.5, if u.has_knife { AMBER } else { DIM }, if u.has_knife { if b.underwater { "DIVE KNIFE [F] (14% TU)" } else { "COMBAT KNIFE [F] (14% TU)" } } else { "EMPTY SHEATH" });

    let l_leg = Rect::new(grid_x + 204.0, leg_y, 196.0, 44.0);
    panel(l_leg, Color { a: 0.6, ..PANEL }, CYAN_DIM);
    g.ui.bold(l_leg.x + 8.0, l_leg.y + 14.0, 9.0, CYAN, "LEFT THIGH POUCH");
    let scanner_txt = if u.has_scanner {
        if b.underwater { "HANDHELD SONAR [C] (15 TU)" } else { "HANDHELD RADAR [C] (15 TU)" }
    } else {
        "UTILITY / FLARE (-4 TU)"
    };
    g.ui.text(l_leg.x + 8.0, l_leg.y + 28.0, 8.5, if u.has_scanner { CYAN } else { TEXT }, scanner_txt);

    // -------------------------------------------------------------
    // RIGHT COLUMN: BACKPACK COMPARTMENTS & FIELD ACTIONS
    // -------------------------------------------------------------
    let right_x = modal.x + 430.0;
    let right_w = modal.w - 446.0;

    g.ui.bold(right_x, grid_y + 12.0, 11.0, CYAN, "BACKPACK GRID & FIELD ACTIONS (8-12 TU)");

    // Backpack 2x2 Grid Slots
    let bp_slots = [
        ("PACK 1", if u.medkits > 0 { "TRAUMA KIT" } else { "EMPTY COMPARTMENT" }, u.medkits > 0),
        ("PACK 2", if u.grenades > 2 { "FRAG GRENADE" } else { "EMPTY COMPARTMENT" }, u.grenades > 2),
        ("PACK 3", if u.smoke_grenades > 2 { "SMOKE CHARGE" } else { "EMPTY COMPARTMENT" }, u.smoke_grenades > 2),
        ("PACK 4", "RATIONS // FLARE", true),
    ];
    let bp_w = (right_w - 12.0) * 0.5;
    for (i, (bplabel, bpitem, bphas)) in bp_slots.iter().enumerate() {
        let col = i % 2;
        let row = i / 2;
        let bpr = Rect::new(right_x + col as f32 * (bp_w + 10.0), grid_y + 22.0 + row as f32 * 54.0, bp_w, 48.0);
        panel(bpr, Color { a: 0.65, ..PANEL_2 }, if *bphas { CYAN_DIM } else { Color { a: 0.25, ..DIM } });
        g.ui.bold(bpr.x + 6.0, bpr.y + 14.0, 8.5, CYAN, bplabel);
        g.ui.text(bpr.x + 6.0, bpr.y + 28.0, 8.5, if *bphas { TEXT } else { DIM }, bpitem);
        if button(&g.ui, Rect::new(bpr.x + bpr.w - 74.0, bpr.y + 24.0, 68.0, 18.0), "EQUIP (-8 TU)", Btn::Ghost, *bphas && u.tu >= 8.0) {
            b.units[b.selected].tu -= 8.0;
            g.audio.play_equip();
            b.log("RETRIEVED ITEM FROM BACKPACK.", CYAN);
        }
    }

    // Medical Field Treatment Controls
    let med_y = grid_y + 140.0;
    draw_rectangle(right_x, med_y - 6.0, right_w, 1.0, Color { a: 0.35, ..CYAN_DIM });
    g.ui.bold(right_x, med_y + 12.0, 11.0, ui::GREEN, "TRAUMA KIT (10 TU EACH)");

    let has_med = u.medkits > 0;
    let med_btn_w = (right_w - 16.0) / 3.0;

    // Heal wound
    let heal_ok = has_med && u.tu >= 10.0 && (u.wounds > 0 || u.hp < u.max_hp);
    if button(&g.ui, Rect::new(right_x, med_y + 20.0, med_btn_w, 36.0), "TREAT WOUND\n-10 TU", Btn::Primary, heal_ok) {
        b.units[b.selected].tu -= 10.0;
        if b.units[b.selected].wounds > 0 { b.units[b.selected].wounds -= 1; }
        b.units[b.selected].hp = (b.units[b.selected].hp + 12).min(b.units[b.selected].max_hp);
        g.audio.play_equip();
        b.log("WOUND TREATED (+12 HP).", ui::GREEN);
    }

    // Adrenaline
    let stim_ok = has_med && u.tu >= 10.0;
    if button(&g.ui, Rect::new(right_x + med_btn_w + 8.0, med_y + 20.0, med_btn_w, 36.0), "ADRENALINE\n-10 TU", Btn::Normal, stim_ok) {
        b.units[b.selected].tu = (b.units[b.selected].tu + 15.0).min(b.units[b.selected].max_tu);
        b.units[b.selected].stun = (b.units[b.selected].stun - 20).max(0);
        g.audio.play_equip();
        b.log("ADRENALINE GIVEN. STUN CLEARED.", CYAN);
    }

    // Pain killer
    let pain_ok = has_med && u.tu >= 10.0 && u.morale < 100;
    if button(&g.ui, Rect::new(right_x + (med_btn_w + 8.0) * 2.0, med_y + 20.0, med_btn_w, 36.0), "ANALGESIC\n-10 TU", Btn::Normal, pain_ok) {
        b.units[b.selected].tu -= 10.0;
        b.units[b.selected].morale = (b.units[b.selected].morale + 25).min(100);
        g.audio.play_equip();
        b.log("ANALGESIC APPLIED (+25 MORALE).", AMBER);
    }

    // Demolitions & Ordnance Arming
    let ord_y = med_y + 68.0;
    draw_rectangle(right_x, ord_y - 6.0, right_w, 1.0, Color { a: 0.35, ..CYAN_DIM });
    g.ui.bold(right_x, ord_y + 12.0, 11.0, AMBER, "ORDNANCE ARMING & DETONATION FUSES (14 TU)");

    let prime_he_ok = u.grenades > 0 && u.tu >= 14.0;
    if button(&g.ui, Rect::new(right_x, ord_y + 20.0, (right_w - 8.0) * 0.5, 30.0), "SET FUSE (0 TURNS)", Btn::Amber, prime_he_ok) {
        b.units[b.selected].tu -= 14.0;
        g.audio.play_equip();
        b.log("FRAG GRENADE SET TO IMPACT.", AMBER);
    }

    let prime_smk_ok = u.smoke_grenades > 0 && u.tu >= 14.0;
    if button(&g.ui, Rect::new(right_x + (right_w - 8.0) * 0.5 + 8.0, ord_y + 20.0, (right_w - 8.0) * 0.5, 30.0), "PRIME SMOKE (0 TURNS)", Btn::Normal, prime_smk_ok) {
        b.units[b.selected].tu -= 14.0;
        g.audio.play_equip();
        b.log("SMOKE CANISTER FUSE ARMED.", CYAN);
    }

    // Ground items at current tile
    let gnd_y = ord_y + 62.0;
    draw_rectangle(right_x, gnd_y - 6.0, right_w, 1.0, Color { a: 0.35, ..CYAN_DIM });
    g.ui.bold(right_x, gnd_y + 12.0, 11.0, TEXT, "GROUND AT CURRENT POSITION [FLOOR]");
    let gnd_r = Rect::new(right_x, gnd_y + 18.0, right_w, 42.0);
    panel(gnd_r, Color { a: 0.5, ..PANEL }, Color { a: 0.3, ..CYAN_DIM });
    g.ui.text(gnd_r.x + 8.0, gnd_r.y + 16.0, 8.5, DIM, &format!("POSITION ({:.0}, {:.0}) // DROP TO FLOOR: 2 TU", u.x, u.y));
    g.ui.text(gnd_r.x + 8.0, gnd_r.y + 30.0, 8.5, TEXT, "NO UNCLAIMED SALVAGE ON THIS TILE.");
    if b.selected < b.units.len() && !b.can_overwatch(&g.data, b.selected) {
        b.units[b.selected].overwatch = false;
    }
}

pub(super) fn draw_tactical_psi(g: &mut Game, b: &mut Battle) {
    let sw = screen_width();
    let sh = screen_height();
    draw_rectangle(0.0, 0.0, sw, sh, Color { r: 0.0, g: 0.01, b: 0.02, a: 0.85 });

    let pw = 840.0f32.min(sw - 32.0);
    let ph = 540.0f32.min(sh - 40.0);
    let px = (sw - pw) * 0.5;
    let py = (sh - ph) * 0.5;

    draw_rectangle(px, py, pw, ph, Color { r: 0.02, g: 0.05, b: 0.08, a: 0.98 });
    draw_rectangle_lines(px, py, pw, ph, 2.0, CYAN);

    // Title bar
    draw_rectangle(px, py, pw, 36.0, Color { r: 0.04, g: 0.12, b: 0.16, a: 1.0 });
    draw_rectangle_lines(px, py, pw, 36.0, 1.0, CYAN_DIM);
    g.ui.bold(px + 16.0, py + 23.0, 13.0, CYAN, "REACH // SELECT A TARGET");

    let sel_idx = b.selected;
    let (sel_name, sel_psi_str, sel_psi_skl, sel_tu) = if let Some(u) = b.units.get(sel_idx) {
        (u.name.clone(), u.psi_strength, u.psi_skill, u.tu)
    } else {
        ("NONE".to_string(), 0, 0, 0.0)
    };

    g.ui.text(px + 16.0, py + 56.0, 9.5, TEXT, &format!("OPERATIVE: {}   REACH-STRENGTH: {}   REACH-SKILL: {}   AVAILABLE TU: {:.0}", sel_name, sel_psi_str, sel_psi_skl, sel_tu));
    g.ui.text(px + 16.0, py + 72.0, 8.5, DIM, "Each action costs 25 TU: your Reach strength and skill against the target's. Pick a hostile you can see.");

    let list_y = py + 86.0;
    let list_h = ph - 140.0;
    draw_rectangle(px + 12.0, list_y, pw - 24.0, list_h, Color { a: 0.15, ..PANEL });
    draw_rectangle_lines(px + 12.0, list_y, pw - 24.0, list_h, 1.0, Color { a: 0.3, ..CYAN_DIM });

    let hostiles: Vec<usize> = b.units.iter().enumerate()
        .filter(|(_, u)| u.is_player_hostile() && u.alive && !u.status.buried)
        .map(|(i, _)| i).collect();

    let mut row_y = list_y + 8.0;
    let (u_x, u_y) = if let Some(u) = b.units.get(sel_idx) { (u.x, u.y) } else { (0.0, 0.0) };

    let mut action_probe = None;
    let mut action_panic = None;
    let mut action_control = None;

    if hostiles.is_empty() {
        g.ui.center(px + pw * 0.5, list_y + list_h * 0.5, 11.0, DIM, "NO DETECTED HOSTILES IN SENSORY RANGE.");
    }

    for &ai in hostiles.iter().take(6) {
        let alien = &b.units[ai];
        let dist = ((alien.x - u_x).powi(2) + (alien.y - u_y).powi(2)).sqrt();
        let rr = Rect::new(px + 16.0, row_y, pw - 32.0, 54.0);
        let hover = rr.contains(vec2(mouse_position().0, mouse_position().1));
        draw_rectangle(rr.x, rr.y, rr.w, rr.h, if hover { Color { a: 0.16, ..PANEL_2 } } else { Color { a: 0.08, ..PANEL } });
        draw_rectangle_lines(rr.x, rr.y, rr.w, rr.h, 1.0, Color { a: 0.25, ..CYAN_DIM });

        g.ui.bold(rr.x + 10.0, rr.y + 18.0, 11.0, AMBER, &format!("HOSTILE #{} // {}", ai + 1, alien.name.to_uppercase()));
        g.ui.text(rr.x + 10.0, rr.y + 32.0, 8.5, DIM, &format!("DIST: {:.1} TILES   ARMOR: {}   MORALE: {}", dist, alien.armor_cur[0], alien.morale));

        if b.probed_alien == Some(ai) {
            g.ui.bold(rr.x + 10.0, rr.y + 46.0, 8.5, CYAN, &format!("READ: HP {}/{} | TU {:.0} | REACH-STR {} | WPN {}", alien.hp, alien.max_hp, alien.tu, alien.psi_strength, g.data.weapons[alien.weapon].name));
        }

        // Action buttons
        let btn_y = rr.y + 12.0;
        let can_act = sel_tu >= 25.0;
        if button(&g.ui, Rect::new(rr.right() - 290.0, btn_y, 90.0, 28.0), "READ [25TU]", Btn::Normal, can_act) {
            action_probe = Some(ai);
        }
        if button(&g.ui, Rect::new(rr.right() - 194.0, btn_y, 90.0, 28.0), "ROUT [25TU]", Btn::Amber, can_act) {
            action_panic = Some(ai);
        }
        if button(&g.ui, Rect::new(rr.right() - 98.0, btn_y, 92.0, 28.0), "TAKE [25TU]", Btn::Danger, can_act) {
            action_control = Some(ai);
        }

        row_y += 60.0;
    }

    if let Some(target) = action_probe {
        b.execute_psi_probe(g, sel_idx, target);
    }
    if let Some(target) = action_panic {
        b.execute_psi_panic(g, sel_idx, target);
    }
    if let Some(target) = action_control {
        b.execute_psi_control(g, sel_idx, target);
    }

    if button(&g.ui, Rect::new(px + pw - 130.0, py + ph - 42.0, 116.0, 30.0), "CLOSE [ESC]", Btn::Normal, true) || is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::P) {
        b.psi_open = false;
        g.audio.play_click();
    }
}

