#![allow(clippy::approx_constant)]
use super::*;

/// Average ground colour of the battlefield, for the country around it.
pub(super) fn ground_average(b: &Battle) -> Color {
    let (mut r, mut gg, mut bl) = (0.0, 0.0, 0.0);
    for y in 0..TH { for x in 0..TW {
        let c = ground_albedo(b, x, y);
        r += c.r; gg += c.g; bl += c.b;
    }}
    let n = (TW * TH) as f32;
    Color::new(r / n, gg / n, bl / n, 1.0)
}

/// Unlit colour of one ground tile.
pub(super) fn ground_albedo(b: &Battle, x: i32, y: i32) -> Color { ground_site(b, x, y).0 }

/// Colour and surface type of one ground tile, from the biome, the season
/// and where the tile lies. Type: 0 open ground (grass, or sand in the
/// desert), 85 ploughed soil, 168 crop rows, 255 packed earth, gravel, rock.
pub(super) fn ground_site(b: &Battle, x: i32, y: i32) -> (Color, u8) {
    let t = &b.tiles[tile_idx(x, y)];
    let c0 = biome_ground(t.kind, x, y, 1234);
    if b.underwater { return (c0, 255); }
    let n = vnoise(x as f32 * 0.55, y as f32 * 0.55, 1234) * 0.18 + 0.91;
    let col = |r: f32, g: f32, bl: f32| Color::new(r * n, g * n, bl * n, 1.0);
    let season = season_at(b.mission.month, b.mission.lat);
    let (xf, yf) = (x as f32, y as f32);
    let patch = fbm(xf * 0.31, yf * 0.31, 17);
    let dry = ((patch - 0.46).max(0.0) * 0.55).min(0.28);
    // grass through the year: fresh in spring, yellowing in autumn, dead in winter
    let grass = |c: Color| -> Color {
        match season {
            0 => mixc(c, Color::new(0.42, 0.39, 0.25, 1.0), 0.55),
            1 => mixc(c, Color::new(0.30, 0.47, 0.18, 1.0), 0.35),
            3 => mixc(c, Color::new(0.44, 0.41, 0.22, 1.0), 0.35),
            _ => c,
        }
    };
    match t.kind {
        1 => {
            // farmland: a track, and fields each with its own use this season
            let fx = (x + 3).div_euclid(8);
            let fy = (y + 2).div_euclid(6);
            if (x + 3).rem_euclid(16) == 0 { return (col(0.48, 0.43, 0.34), 255); }
            match hash2(fx, fy, 555) % 4 {
                0 => match season {
                    0 => (col(0.33, 0.26, 0.19), 85),
                    1 => (col(0.33, 0.46, 0.20), 168),
                    2 => (col(0.62, 0.54, 0.27), 168),
                    _ => (col(0.58, 0.50, 0.30), 0),
                },
                1 => (col(0.34, 0.27, 0.19), 85),
                2 => (grass(mixc(col(0.37, 0.44, 0.23), Color::new(0.50, 0.46, 0.26, 1.0), if season == 2 { 0.3 } else { 0.0 })), 0),
                _ => match season {
                    0 => (col(0.40, 0.38, 0.24), 0),
                    1 => (col(0.40, 0.48, 0.22), 168),
                    2 => (col(0.30, 0.44, 0.18), 168),
                    _ => (col(0.36, 0.28, 0.20), 85),
                },
            }
        }
        5 => {
            if fbm(xf * 0.23, yf * 0.23, 301) > 0.42 { (col(0.43, 0.42, 0.40), 255) } else { (grass(col(0.33, 0.38, 0.22)), 0) }
        }
        2 | 6 => (mixc(col(0.19, 0.29, 0.12), col(0.27, 0.23, 0.14), ((patch - 0.5).max(0.0) * 2.0).min(0.6)), 0),
        4 | 7 | 8 => {
            if fbm(xf * 0.19, yf * 0.19, 77) > 0.56 { (col(0.55, 0.46, 0.34), 255) } else { (mixc(col(0.71, 0.57, 0.39), col(0.74, 0.52, 0.33), patch), 0) }
        }
        9 => (col(0.60, 0.72, 0.82), 255),
        11 => {
            if fbm(xf * 0.27, yf * 0.27, 211) > 0.60 { (col(0.41, 0.40, 0.37), 255) } else { (mixc(col(0.33, 0.33, 0.19), col(0.40, 0.30, 0.18), patch), 0) }
        }
        _ => (grass(mixc(c0, Color::new(0.40, 0.37, 0.20, 1.0), dry)), 0),
    }
}

/// The per-tile colour and surface-type map the ground shader reads.
pub(super) fn ground_map(b: &Battle) -> Vec<u8> {
    let mut m = vec![0u8; (TW * TH * 4) as usize];
    for y in 0..TH { for x in 0..TW {
        let t = &b.tiles[tile_idx(x, y)];
        let _ = t;
        let (c, ty) = ground_site(b, x, y);
        let o = ((y * TW + x) * 4) as usize;
        m[o] = (c.r.clamp(0.0, 1.0) * 255.0) as u8;
        m[o + 1] = (c.g.clamp(0.0, 1.0) * 255.0) as u8;
        m[o + 2] = (c.b.clamp(0.0, 1.0) * 255.0) as u8;
        m[o + 3] = ty;
    }}
    m
}

// ------------------------------------------------------------ flashlights
// Drawing only. Nothing here is read by a rule.

/// The lamp sits this far above the soldier's feet and in front (metres).
pub(super) const FLASH_UP: f32 = 1.2;
pub(super) const FLASH_FWD: f32 = 0.3;
/// The beam points where the soldier faces, tilted down by this much.
pub(super) const FLASH_TILT_DEG: f32 = 4.0;
/// Full brightness inside the first angle from the centre line, nothing
/// outside the second (degrees).
pub(super) const FLASH_INNER_DEG: f32 = 9.0;
pub(super) const FLASH_OUTER_DEG: f32 = 20.0;
pub(super) const FLASH_REACH: f32 = 32.0;
/// A slightly cool white.
pub(super) const FLASH_COLOUR: Vec3 = Vec3::new(0.92, 0.96, 1.0);
/// The lamp's strength is worked out from this: how bright white, flat
/// ground is in the beam this many metres ahead of the soldier.
pub(super) const FLASH_POOL: f32 = 0.07;
pub(super) const FLASH_POOL_AT: f32 = 10.0;
/// The light starts this far in front of the lamp, so it does not burn out
/// the soldier's own weapon. Nothing nearer casts a shadow in it either.
pub(super) const FLASH_START: f32 = 1.0;
/// The flashlights come on when the sun is this far below the horizon
/// (degrees), or when the battlefield is as dark as a clear sky is then.
pub(super) const FLASH_SUN_DEG: f32 = -2.0;
/// Share of the weather's haze that shows up as a beam in the air.
pub(super) const BEAM_SCATTER: f32 = 0.3;

/// How thick the weather makes the air, per metre (the same numbers
/// `scene_light` uses for the haze the weather adds). 0 in clear air.
pub(super) fn air_thickness(b: &Battle) -> f32 {
    if b.underwater { return 0.0; }
    let heavy = weather_heavy(b);
    match b.weather {
        1 => if heavy { 0.0030 } else { 0.0016 },
        2 | 3 => if heavy { 0.0040 } else { 0.0020 },
        _ => 0.0,
    }
}

/// Smoke and ground height per tile, for beams (`gfx::Gfx::set_air`).
pub(super) fn air_map(b: &Battle) -> Vec<u8> {
    let mut m = vec![0u8; (TW * TH * 4) as usize];
    for y in 0..TH { for x in 0..TW {
        let t = &b.tiles[tile_idx(x, y)];
        let o = ((y * TW + x) * 4) as usize;
        m[o] = t.smoke.min(15) * 17;
        m[o + 1] = (t.h as f32 * 0.62 / 8.0 * 255.0).clamp(0.0, 255.0) as u8;
        m[o + 3] = 255;
    }}
    m
}

/// Is it dark enough on this battlefield for flashlights? True when the
/// sun is more than 2 degrees below the horizon, or when weather has made
/// the light as dim as a clear sky is at that point.
pub(super) fn is_dark(b: &Battle, g: &Game, light: &gfx::Light) -> bool {
    if b.underwater { return false; }
    let (year, day) = g.dbg_clock.map(|c| (c.year, c.day)).unwrap_or((g.date.year, g.date.day));
    let m = sky::Moment::new(year, b.mission.month as i32 + 1, day.clamp(1, 28), b.mission.minute_of_day as f32);
    if m.sun_at(b.mission.lat, b.mission.lon).elevation.to_degrees() < FLASH_SUN_DEG { return true; }
    let morning = m.solar_minute(b.mission.lon) < 720.0;
    light.level() <= gfx::clear_level_at(FLASH_SUN_DEG, morning, light.ground)
}

/// Is this unit's flashlight on this frame? `mode` is `--lights`: 0 auto,
/// 1 on, 2 off. In auto each soldier waits 3 to 9 frames after dark, a
/// wait fixed by the soldier's number, so they do not all switch on at once.
pub(super) fn flashlight_on(b: &Battle, mode: u8, i: usize) -> bool {
    let u = &b.units[i];
    if u.side != Side::Player || u.is_alien_roster() || !u.draw_alive() { return false; }
    match mode {
        1 => true,
        2 => false,
        _ => b.lamp_dark >= 3 + (i as u32 * 3) % 7,
    }
}

/// This frame's flashlights: one for each living soldier of ours whose
/// lamp is on and who is drawn (not above the viewed level).
pub(super) fn flashlights(b: &Battle, mode: u8) -> Vec<gfx::Lamp> {
    let mut out = Vec::new();
    if mode == 2 { return out; }
    let tilt = FLASH_TILT_DEG.to_radians();
    let mut lamp = gfx::Lamp::cone(Vec3::ZERO, Vec3::Z, FLASH_COLOUR, 1.0, FLASH_REACH, FLASH_INNER_DEG.to_radians(), FLASH_OUTER_DEG.to_radians());
    lamp.start = FLASH_START;
    // strength: what makes white, flat ground FLASH_POOL bright at FLASH_POOL_AT
    let ahead = FLASH_POOL_AT - FLASH_FWD;
    let d = (ahead * ahead + FLASH_UP * FLASH_UP).sqrt();
    let off = ((FLASH_UP / ahead).atan() - tilt).abs();
    let share = lamp.falloff(d, off) * (FLASH_UP / d);
    if share <= 0.0 { return out; }
    lamp.strength = FLASH_POOL / share;
    for (i, u) in b.units.iter().enumerate() {
        if !flashlight_on(b, mode, i) { continue; }
        let (ux, uy) = u.draw_xy();
        let t = tile_at(b, ux.round() as i32, uy.round() as i32);
        if t.h > b.view_level { continue; }
        let (fx, fz) = facing_forward(u.draw_facing());
        let f = vec3(fx, 0.0, fz);
        lamp.pos = world_pos(ux, uy, t.h) + f * FLASH_FWD + vec3(0.0, FLASH_UP, 0.0);
        lamp.dir = (f * tilt.cos() - Vec3::Y * tilt.sin()).normalize();
        out.push(lamp);
    }
    out
}

// ----------------------------------------------------------------- flares
// Drawing only. Nothing here is read by a rule. Flares as things a soldier
// carries and throws are not built yet: for now the only flares are the
// ones the debug flag `--fx` asks for (`hand_flares`, `sky_flare`).

/// `--fx` bits.
pub(super) const FX_FLARE: u8 = 1;
pub(super) const FX_SKYFLARE: u8 = 2;

pub(crate) fn tile_ground_color(b: &Battle, x: i32, y: i32) -> Color { ground_albedo(b, x, y) }
pub(crate) fn battle_wind_dir(b: &Battle) -> Vec3 { wind_dir(b) }
pub(crate) fn battle_weather_heavy(b: &Battle) -> bool { weather_heavy(b) }
pub(crate) fn battle_season(b: &Battle) -> u8 { season_at(b.mission.month, b.mission.lat) }

pub(super) fn flashlight_pairs(b: &Battle, mode: u8) -> Vec<(usize, gfx::Lamp)> {
    let lamps = flashlights(b, mode);
    b.units.iter().enumerate()
        .filter(|&(i, u)| { let (ux, uy) = u.draw_xy(); flashlight_on(b, mode, i) && tile_at(b, ux.round() as i32, uy.round() as i32).h <= b.view_level })
        .map(|(i, _)| i)
        .zip(lamps)
        .collect()
}

// The hand flare.
/// Its light sits this far above the ground it lies on (metres).
pub(super) const FLARE_LIGHT_UP: f32 = 0.8;
/// A hard red.
pub(super) const FLARE_COLOUR: Vec3 = Vec3::new(1.0, 0.13, 0.09);
/// The light fades to nothing this far out (metres).
pub(super) const FLARE_REACH: f32 = 14.0;
/// The strength is worked out from this: how bright white, flat ground is
/// this many metres from the flare (8 on the brief's scale, divided by 35).
pub(super) const FLARE_GROUND: f32 = 0.5;
pub(super) const FLARE_GROUND_AT: f32 = 2.0;
/// Fast flicker: this share of the light comes and goes, this many times a second.
pub(super) const FLARE_FLICKER: f32 = 0.15;
pub(super) const FLARE_FLICKER_HZ: f32 = 11.0;
/// Slow swell on top: this share, about this many times a second.
pub(super) const FLARE_SWELL: f32 = 0.05;
pub(super) const FLARE_SWELL_HZ: f32 = 2.0;
/// The white-hot spot is this far across (metres). It is drawn at 40 on
/// the brightness scale (the `EMISSIVE` material's fixed level).
pub(super) const FLARE_CORE: f32 = 0.06;
/// Sparks: how many places there are for one, how long one lives (seconds),
/// how high the highest fly (metres), how big one is drawn (metres).
pub(super) const FLARE_SPARKS: u32 = 10;
pub(super) const FLARE_SPARK_LIFE: f32 = 0.33;
pub(super) const FLARE_SPARK_UP: f32 = 0.3;
pub(super) const FLARE_SPARK_SIZE: f32 = 0.025;
/// Smoke column: gone by this height (metres), rising this fast (metres a
/// second), this many soft patches, this thick at the foot and at the top
/// (metres across, halved), this opaque at its thickest, and blown this far
/// sideways by the top (metres).
pub(super) const FLARE_SMOKE_TOP: f32 = 4.0;
pub(super) const FLARE_SMOKE_RISE: f32 = 0.9;
pub(super) const FLARE_SMOKE_PUFFS: u32 = 18;
pub(super) const FLARE_SMOKE_R0: f32 = 0.04;
pub(super) const FLARE_SMOKE_R1: f32 = 0.34;
pub(super) const FLARE_SMOKE_ALPHA: f32 = 0.20;
pub(super) const FLARE_SMOKE_LEAN: f32 = 1.3;
/// The scorched spot under it is this far across (metres, halved).
pub(super) const FLARE_SCORCH_R: f32 = 0.22;
/// The debug hand flare lies this many squares from the middle of the map,
/// toward where the camera stands when a battle starts (its starting turn).
pub(super) const FLARE_DEBUG_SQUARES: f32 = 4.0;
pub(super) const FLARE_DEBUG_YAW: f32 = 0.72;

// The sky flare.
/// It starts this high over the map and sinks this fast (metres, metres a second).
pub(super) const SKY_START_H: f32 = 70.0;
pub(super) const SKY_SINK: f32 = 1.2;
/// It never comes lower than this above the ground (metres). When it burns
/// out is a rule, and not built yet.
pub(super) const SKY_FLOOR: f32 = 2.0;
/// It swings this far to each side (metres), once every this many seconds.
pub(super) const SKY_SWING: f32 = 2.0;
pub(super) const SKY_SWING_SECS: f32 = 5.0;
/// The wind carries it this fast (metres a second).
pub(super) const SKY_DRIFT: f32 = 0.4;
/// A warm white with a little red.
pub(super) const SKY_COLOUR: Vec3 = Vec3::new(1.0, 0.86, 0.78);
/// Open ground under it is this share as bright as under an overcast day,
/// when the flare is this high (metres).
pub(super) const SKY_SHARE: f32 = 1.0 / 40.0;
pub(super) const SKY_SHARE_AT: f32 = 45.0;
/// Stops the camera holds back while a sky flare lights the night, so it still reads as night.
pub(super) const SKY_NIGHT_STOPS: f32 = -1.5;
/// Flicker: this share of the light, changing between these two rates (times a second).
pub(super) const SKY_FLICKER: f32 = 0.08;
pub(super) const SKY_FLICKER_HZ: (f32, f32) = (6.0, 9.0);
/// The white-hot point is drawn this far across (metres), at 40 on the scale.
pub(super) const SKY_CORE: f32 = 0.3;
/// The parachute: this far across, hanging this far above the flare (metres).
pub(super) const SKY_CHUTE: f32 = 1.0;
pub(super) const SKY_CHUTE_UP: f32 = 1.6;
/// Its smoke trail: this long (metres), this many soft patches, this opaque at the flare.
pub(super) const SKY_SMOKE_LEN: f32 = 7.0;
pub(super) const SKY_SMOKE_PUFFS: u32 = 12;
pub(super) const SKY_SMOKE_ALPHA: f32 = 0.22;
/// The debug sky flare is at this height when the battle starts (metres).
pub(super) const SKY_DEBUG_H: f32 = 45.0;

/// Sparks and lit smoke are drawn against this brightness: a vertex colour
/// of full white comes out this bright (white-hot).
pub(super) const FX_LEVEL: f32 = 40.0;
/// Share of the light that falls on smoke which it throws back.
pub(super) const FX_SMOKE_WHITE: f32 = 0.6;

/// A smooth number between 0 and 1 that takes a new random value `hz`
/// times a second. Never a regular pulse.
pub(super) fn flicker_noise(t: f32, hz: f32, seed: u32) -> f32 {
    let x = t.max(0.0) * hz;
    let i = x.floor();
    let f = x - i;
    let u = f * f * (3.0 - 2.0 * f);
    let a = hashf(i as u32, seed);
    a + (hashf(i as u32 + 1, seed) - a) * u
}

/// A hand flare burning on the ground: where it lies, its grid square, deterministic entity ID, and flicker seed.
pub(super) struct HandFlare {
    pub(super) pos: Vec3,
    pub(super) tile: (i32, i32),
    pub(super) entity_id: u32,
    pub(super) seed: u32,
}

/// A sky flare: where it hangs now, the point its parachute is at, and how
/// long it has burned (seconds).
pub(super) struct SkyFlare { pub(super) pos: Vec3, pub(super) chute: Vec3, pub(super) age: f32 }

/// The hand flares burning this frame: rule-active `b.active_hand_flares` plus `--fx flare`.
pub(super) fn hand_flares(b: &Battle, g: &Game) -> Vec<HandFlare> {
    let mut out = Vec::new();
    if b.underwater {
        return out;
    }
    for (idx, &(fx, fy, turns)) in b.active_hand_flares.iter().enumerate() {
        if turns > 0 && in_bounds(fx, fy) {
            out.push(HandFlare {
                pos: world_pos(fx as f32, fy as f32, b.tiles[tile_idx(fx, fy)].h),
                tile: (fx, fy),
                entity_id: (idx as u32).saturating_add(1),
                seed: hash2(fx, fy, 0xF1A2_E001).max(1),
            });
        }
    }
    if g.dbg_fx & FX_FLARE == 0 {
        return out;
    }
    let (cx, cy) = (TW / 2, TH / 2);
    let tx = cx + (FLARE_DEBUG_YAW.sin() * FLARE_DEBUG_SQUARES).round() as i32;
    let ty = cy + (FLARE_DEBUG_YAW.cos() * FLARE_DEBUG_SQUARES).round() as i32;
    // the nearest open square to that one, so it never lies inside a rock or a wall
    let mut best: Option<(i32, i32, i32)> = None;
    for y in 0..TH { for x in 0..TW {
        if b.tiles[tile_idx(x, y)].obstacle != 0 { continue; }
        let d = (x - tx) * (x - tx) + (y - ty) * (y - ty);
        if best.is_none_or(|(bd, _, _)| d < bd) { best = Some((d, x, y)); }
    }}
    if let Some((_, x, y)) = best {
        out.push(HandFlare {
            pos: world_pos(x as f32, y as f32, b.tiles[tile_idx(x, y)].h),
            tile: (x, y),
            entity_id: u32::MAX,
            seed: 7,
        });
    }
    out
}

/// How bright a hand flare is this instant, around 1: a fast flicker on a slow swell.
pub(super) fn hand_flare_flicker(b: &Battle, f: &HandFlare) -> f32 {
    let fast = 1.0 - FLARE_FLICKER + FLARE_FLICKER * flicker_noise(b.time, FLARE_FLICKER_HZ, f.seed);
    let slow = 1.0 + FLARE_SWELL * (flicker_noise(b.time, FLARE_SWELL_HZ, f.seed + 100) * 2.0 - 1.0);
    fast * slow
}

/// The strength a hand flare's lamp needs so that white, flat ground
/// `FLARE_GROUND_AT` metres away is `FLARE_GROUND` bright.
pub(super) fn hand_flare_strength() -> f32 {
    let lamp = gfx::Lamp::point(Vec3::ZERO, FLARE_COLOUR, 1.0, FLARE_REACH);
    let d = (FLARE_GROUND_AT * FLARE_GROUND_AT + FLARE_LIGHT_UP * FLARE_LIGHT_UP).sqrt();
    let share = lamp.falloff(d, 0.0) * (FLARE_LIGHT_UP / d);
    if share > 0.0 { FLARE_GROUND / share } else { 0.0 }
}

/// The lamps of this frame's hand flares.
pub(super) fn hand_flare_lamps(b: &Battle, flares: &[HandFlare]) -> Vec<gfx::Lamp> {
    let s = hand_flare_strength();
    flares.iter().map(|f| {
        let mut lamp = gfx::Lamp::point(f.pos + vec3(0.0, FLARE_LIGHT_UP, 0.0), FLARE_COLOUR, s * hand_flare_flicker(b, f), FLARE_REACH);
        // glows in rain, snow, dust and smoke
        lamp.beam = true;
        lamp
    }).collect()
}

/// Converts this frame's burning hand flares into `Q71` candidates with `(tile_x, tile_y, entity_id)`.
pub(super) fn hand_flare_candidates(b: &Battle, flares: &[HandFlare]) -> Vec<crate::fx_lights::HandFlareCandidate> {
    hand_flare_lamps(b, flares)
        .into_iter()
        .zip(flares.iter())
        .map(|(lamp, f)| crate::fx_lights::HandFlareCandidate {
            lamp,
            tile_coords: f.tile,
            entity_id: f.entity_id,
        })
        .collect()
}

/// The sky flare hanging over this battlefield, if there is one (`b.active_sky_flare_turns > 0` or `--fx skyflare`).
pub(super) fn sky_flare(b: &Battle, g: &Game) -> Option<SkyFlare> {
    if b.underwater {
        return None;
    }
    let live_zone = b.sky_flare_zones.iter().rev().find(|z| z.turns_left > 0);
    if live_zone.is_none() && b.active_sky_flare_turns == 0 && g.dbg_fx & FX_SKYFLARE == 0 {
        return None;
    }
    let age0 = (SKY_START_H - SKY_DEBUG_H) / SKY_SINK;
    let age = age0 + b.time;
    let (cx, cy) = match live_zone {
        Some(z) => (z.x.clamp(0, TW - 1), z.y.clamp(0, TH - 1)),
        None => (TW / 2, TH / 2),
    };
    let mid = world_pos(cx as f32, cy as f32, b.tiles[tile_idx(cx, cy)].h);
    let wind = wind_dir(b);
    let side = vec3(-wind.z, 0.0, wind.x);
    let ph = age / SKY_SWING_SECS * std::f32::consts::TAU;
    // a pendulum across the wind, with a smaller, slower sway along it
    let swing = side * (ph.sin() * SKY_SWING) + wind * ((ph * 0.37 + 1.0).sin() * SKY_SWING * 0.25);
    let h = (SKY_START_H - SKY_SINK * age).max(SKY_FLOOR);
    let hang = mid + wind * (SKY_DRIFT * (age - age0)) + vec3(0.0, h, 0.0);
    Some(SkyFlare { pos: hang + swing, chute: hang + swing * 0.35 + vec3(0.0, SKY_CHUTE_UP, 0.0), age })
}

/// How bright the sky flare is this instant, around 1.
pub(super) fn sky_flare_flicker(f: &SkyFlare) -> f32 {
    let n = 0.5 * (flicker_noise(f.age, SKY_FLICKER_HZ.0, 31) + flicker_noise(f.age, SKY_FLICKER_HZ.1, 32));
    1.0 - SKY_FLICKER + SKY_FLICKER * n
}

/// How bright white, level, open ground is under an overcast day sky (the
/// sun 45 degrees up behind the cloud), as the scene shader lights it.
pub(super) fn overcast_ground() -> f32 {
    static LEVEL: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *LEVEL.get_or_init(|| {
        let look = gfx::state_look(sky::SkyState::Overcast, 0.0);
        let l = gfx::Light::new(vec3(0.5, 0.7071, 0.5), look, Vec3::splat(0.15));
        let c = l.look.sun * (l.sun_dir.y / std::f32::consts::PI) + l.sh[0] * 0.282095 + l.sh[1] * 0.488603;
        c.x * 0.2126 + c.y * 0.7152 + c.z * 0.0722
    })
}

/// The sky flare as the lighting pipeline wants it. `sun_down` says whether
/// it may take the sun's shadow picture.
pub(super) fn sky_flare_lamp(f: &SkyFlare, sun_down: bool) -> gfx::SkyLamp {
    let strength = overcast_ground() * SKY_SHARE * SKY_SHARE_AT * SKY_SHARE_AT * sky_flare_flicker(f);
    gfx::SkyLamp { pos: f.pos, colour: SKY_COLOUR, strength, shadows: sun_down }
}

/// Is the sun below the horizon on this battlefield?
pub(super) fn sun_is_down(b: &Battle, g: &Game) -> bool {
    if b.underwater { return false; }
    let (year, day) = g.dbg_clock.map(|c| (c.year, c.day)).unwrap_or((g.date.year, g.date.day));
    let m = sky::Moment::new(year, b.mission.month as i32 + 1, day.clamp(1, 28), b.mission.minute_of_day as f32);
    m.sun_at(b.mission.lat, b.mission.lon).elevation < 0.0
}

/// The solid parts of the flares: the hand flare's body, white-hot spot and
/// scorched ground; the sky flare's white-hot point and parachute.
pub(super) fn draw_flare_solids(mb: &mut MB, b: &Battle, g: &Game, cam: &Camera3D) {
    let fwd = (cam.target - cam.position).normalize();
    let right = fwd.cross(Vec3::Y).normalize();
    let up = right.cross(fwd);
    let old = mb.mat;
    for f in hand_flares(b, g) {
        let k = hand_flare_flicker(b, &f);
        // scorched ground: an uneven dark patch, lit like any other surface
        mb.mat = gfx::mat::BUILT;
        let c = f.pos + vec3(0.0, 0.012, 0.0);
        let rim = |i: u32| {
            let a = i as f32 / 10.0 * std::f32::consts::TAU;
            c + vec3(a.cos(), 0.0, a.sin()) * (FLARE_SCORCH_R * (0.7 + 0.5 * hashf(i % 10, f.seed + 5)))
        };
        for i in 0..10 { mb.emit(&[c, rim(i + 1), rim(i)], Vec3::Y, Color::new(0.045, 0.04, 0.035, 1.0), &[1.0], 1.0); }
        // the spent tube, lying on the ground
        let yaw = hashf(f.seed, 9) * std::f32::consts::TAU;
        let along = vec3(yaw.sin(), 0.0, yaw.cos());
        mb.bx(f.pos + vec3(0.0, 0.03, 0.0) - along * 0.09, vec3(0.035, 0.035, 0.18), yaw, Color::new(0.30, 0.07, 0.06, 1.0), 1.0);
        // the white-hot spot at its burning end: a little brighter and dimmer with the flicker
        mb.mat = gfx::mat::EMISSIVE;
        let w = (0.55 + 0.45 * k).min(1.0);
        mb.bx(f.pos + vec3(0.0, 0.035 + FLARE_CORE * 0.5, 0.0) + along * 0.02, Vec3::splat(FLARE_CORE), yaw, Color::new(w, w * 0.93, w * 0.88, 1.0), 1.0);
    }
    if let Some(f) = sky_flare(b, g) {
        let k = sky_flare_flicker(&f);
        mb.mat = gfx::mat::EMISSIVE;
        let r = SKY_CORE * 0.5;
        mb.emit(&[f.pos - right * r - up * r, f.pos + right * r - up * r, f.pos + right * r + up * r, f.pos - right * r + up * r], -fwd, Color::new(k, k * 0.97, k * 0.93, 1.0), &[1.0], 1.0);
        // the parachute: a small dark dome
        mb.mat = gfx::mat::BUILT;
        let top = f.chute + vec3(0.0, SKY_CHUTE * 0.3, 0.0);
        let rim = |i: u32| {
            let a = i as f32 / 8.0 * std::f32::consts::TAU;
            f.chute + vec3(a.cos(), 0.0, a.sin()) * (SKY_CHUTE * 0.5)
        };
        for i in 0..8 {
            let (p, q) = (rim(i), rim(i + 1));
            let n = ((p + q) * 0.5 - f.chute + vec3(0.0, SKY_CHUTE * 0.8, 0.0)).normalize();
            mb.emit(&[top, q, p], n, Color::new(0.10, 0.11, 0.10, 1.0), &[1.0], 1.0);
        }
    }
    mb.mat = old;
}

/// The flares' sparks and smoke: see-through things that take their light
/// from the flares, drawn against `FX_LEVEL`. Empty when no flare burns.
pub(super) fn flare_fx(b: &Battle, g: &Game, cam: &Camera3D, light: &gfx::Light) -> Vec<Mesh> {
    let hands = hand_flares(b, g);
    let sky_f = sky_flare(b, g);
    let mut buf = Buf::default();
    if hands.is_empty() && sky_f.is_none() { return buf.finish(); }
    let fwd = (cam.target - cam.position).normalize();
    let right = fwd.cross(Vec3::Y).normalize();
    let up = right.cross(fwd);
    let wind = wind_dir(b);
    let side = vec3(-wind.z, 0.0, wind.x);
    // light falling on a puff of smoke at `p`: the sky and sun, plus each flare
    let amb = light.sh[0] * 0.282095 + light.sh[1] * 0.488603;
    let day = light.look.sun * (light.sun_dir.y.max(0.0) / std::f32::consts::PI) + amb;
    let hand_s = hand_flare_strength();
    let hand_k: Vec<f32> = hands.iter().map(|f| hand_flare_flicker(b, f)).collect();
    let sky_l = sky_f.as_ref().map(|f| sky_flare_lamp(f, false));
    let lit_at = |p: Vec3| -> Vec3 {
        let mut c = day;
        for (f, k) in hands.iter().zip(&hand_k) {
            let d2 = (f.pos + vec3(0.0, FLARE_LIGHT_UP, 0.0)).distance_squared(p);
            let x = (d2.sqrt() / FLARE_REACH).min(1.0);
            c += FLARE_COLOUR * (hand_s * k * (1.0 - x * x * x * x).powi(2) / d2.max(0.04));
        }
        if let Some(s) = &sky_l { c += s.colour * (s.strength / s.pos.distance_squared(p).max(1.0)); }
        c
    };
    // vertex colours are stored after gamma; full white is FX_LEVEL
    let enc = |c: Vec3| -> [u8; 3] {
        let e = |v: f32| ((v / FX_LEVEL).clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8;
        [e(c.x), e(c.y), e(c.z)]
    };
    let vert = |p: Vec3, c: [u8; 3], a: f32| Vertex { position: p, uv: Vec2::ZERO, color: [c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0) as u8], normal: vec4(0.0, 1.0, 0.0, 0.0) };
    // one soft patch of smoke: `a` opaque at the centre, nothing at the rim
    let puff = |buf: &mut Buf, p: Vec3, ax: Vec3, ay: Vec3, a: f32| {
        let c = enc(lit_at(p) * FX_SMOKE_WHITE);
        let base = buf.room(9);
        buf.v.push(vert(p, c, a));
        for k in 0..8 {
            let t = k as f32 * std::f32::consts::FRAC_PI_4;
            buf.v.push(vert(p + ax * t.cos() + ay * t.sin(), c, 0.0));
        }
        for k in 0..8u16 { buf.i.extend_from_slice(&[base, base + 1 + k, base + 1 + (k + 1) % 8]); }
    };
    for f in &hands {
        // smoke: patches that rise, widen, thin out and lean with the wind
        for i in 0..FLARE_SMOKE_PUFFS {
            let x = i as f32 / FLARE_SMOKE_PUFFS as f32 + b.time * FLARE_SMOKE_RISE / FLARE_SMOKE_TOP;
            let (round, u) = (x.floor() as u32, x.fract());
            let y = u * FLARE_SMOKE_TOP;
            let r = FLARE_SMOKE_R0 + (FLARE_SMOKE_R1 - FLARE_SMOKE_R0) * u;
            // each patch wanders a little off the line, more the higher it is
            let wob = side * ((hashf(i + round * 31, f.seed + 1) - 0.5) * 0.5 * u) + wind * ((hashf(i + round * 31, f.seed + 2) - 0.5) * 0.4 * u);
            let p = f.pos + vec3(0.0, 0.08 + y, 0.0) + wind * (FLARE_SMOKE_LEAN * u * u) + wob;
            let a = FLARE_SMOKE_ALPHA * (1.0 - u).powf(1.5) * (u / 0.04).min(1.0);
            puff(&mut buf, p, right * r, up * (r + 0.2), a);
        }
        // sparks: each place throws one, waits a moment, throws the next
        for i in 0..FLARE_SPARKS {
            let period = FLARE_SPARK_LIFE * (1.0 + 0.5 * hashf(i, f.seed + 3));
            let x = b.time / period + hashf(i, f.seed + 4);
            let (round, age) = (x.floor() as u32, x.fract() * period);
            if age > FLARE_SPARK_LIFE { continue; }
            let key = i + round * 17;
            let ang = hashf(key, f.seed + 6) * std::f32::consts::TAU;
            // thrown up fast enough to top out at the wanted height, pulled back by gravity
            let top = FLARE_SPARK_UP * (0.35 + 0.65 * hashf(key, f.seed + 7));
            let vy = (2.0 * 9.8 * top).sqrt();
            let vh = 0.25 + 0.9 * hashf(key, f.seed + 8);
            let p = f.pos + vec3(ang.cos() * vh * age, 0.07 + (vy * age - 4.9 * age * age).max(0.0), ang.sin() * vh * age);
            // white at first, red as it cools
            let cool = age / FLARE_SPARK_LIFE;
            let c = enc(vec3(1.0, 1.0 - 0.6 * cool, 1.0 - 0.8 * cool) * (FX_LEVEL * (1.0 - 0.7 * cool)));
            let s = FLARE_SPARK_SIZE * 0.5;
            let base = buf.room(4);
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                buf.v.push(vert(p + right * (s * dx) + up * (s * dy), c, 1.0));
            }
            buf.i.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
    if let Some(f) = &sky_f {
        // the trail: smoke left behind above the sinking flare, carried off by the wind
        for i in 0..SKY_SMOKE_PUFFS {
            let x = i as f32 / SKY_SMOKE_PUFFS as f32 + f.age * SKY_SINK / SKY_SMOKE_LEN;
            let (round, u) = (x.floor() as u32, x.fract());
            let r = 0.12 + 0.75 * u;
            let wob = side * ((hashf(i + round * 29, 41) - 0.5) * 0.9 * u);
            let p = f.pos + vec3(0.0, 0.25 + u * SKY_SMOKE_LEN, 0.0) + wind * (1.6 * u * u) + wob;
            let a = SKY_SMOKE_ALPHA * (1.0 - u).powf(1.3) * (u / 0.05).min(1.0);
            puff(&mut buf, p, right * r, up * (r + 0.35), a);
        }
    }
    buf.finish()
}

/// The light on this battlefield: from the mission's date, time and place
/// on land; a fixed hand-made look under water.
pub(super) fn scene_light(b: &Battle, g: &Game) -> gfx::Light {
    if b.underwater {
        let v = |r: f32, gr: f32, bl: f32, k: f32| vec3(r, gr, bl) * k;
        let look = gfx::SkyLook {
            sun: v(0.35, 0.85, 0.95, 1.6), zenith: v(0.10, 0.45, 0.55, 0.55), horizon: v(0.03, 0.20, 0.26, 0.40),
            glow: Vec3::ZERO, haze: 0.0055, diffusion: 0.55,
        };
        return gfx::Light::new(vec3(-0.16, 0.95, 0.10).normalize(), look, vec3(0.03, 0.12, 0.13));
    }
    if b.mission.final_mission {
        // Wave 50: AD-08 airless Lunar Far-Side lighting rig (pitch-black vacuum zenith, cold Earthshine rim,
        // warm Registrar amber pylon glow, zero atmospheric haze).
        let rig = crate::craft_and_lunar_scene::lunar_farside_lighting(4, b.time);
        let look = gfx::SkyLook {
            sun: vec3(
                rig.pylon_amber_rgb[0] * rig.pylon_intensity * 0.25,
                rig.pylon_amber_rgb[1] * rig.pylon_intensity * 0.25,
                rig.pylon_amber_rgb[2] * rig.pylon_intensity * 0.25,
            ),
            zenith: vec3(rig.sky_rgb[0], rig.sky_rgb[1], rig.sky_rgb[2]),
            horizon: vec3(
                rig.earthshine_rim_rgb[0],
                rig.earthshine_rim_rgb[1],
                rig.earthshine_rim_rgb[2],
            ),
            glow: vec3(
                rig.core_radiance_rgb[0] * 0.12,
                rig.core_radiance_rgb[1] * 0.12,
                rig.core_radiance_rgb[2] * 0.12,
            ),
            haze: 0.0,
            diffusion: 0.0,
        };
        let mut l = gfx::Light::new(
            vec3(0.28, 0.34, -0.90).normalize(),
            look,
            vec3(0.05, 0.055, 0.065),
        );
        l.time = b.time;
        return l;
    }
    let (year, day) = g.dbg_clock.map(|c| (c.year, c.day)).unwrap_or((g.date.year, g.date.day));
    let m = sky::Moment::new(year, b.mission.month as i32 + 1, day.clamp(1, 28), b.mission.minute_of_day as f32);
    let heavy = weather_heavy(b);
    // cloud cover, storm, wetness and the haze the weather itself adds
    let (cover, storm, wet, haze_w) = match b.weather {
        1 => (1.0, if heavy { 0.8 } else { 0.3 }, 1.0, if heavy { 0.0030 } else { 0.0016 }),
        2 => (if heavy { 1.0 } else { 0.9 }, if heavy { 0.35 } else { 0.0 }, 0.0, if heavy { 0.0040 } else { 0.0020 }),
        3 => (if heavy { 0.55 } else { 0.25 }, 0.0, 0.0, if heavy { 0.0040 } else { 0.0020 }),
        _ => (match b.biome { 2 | 6 => 0.2, _ => 0.0 }, 0.0, 0.0, 0.0),
    };
    let snow = snow_amount(b);
    let ga = ground_average(b);
    let gv = vec3(ga.r, ga.g, ga.b).lerp(vec3(0.80, 0.84, 0.88), snow);
    let l0 = gfx::light_at(m, b.mission.lat, b.mission.lon, cover, storm, gv * 0.5);
    let mut look = l0.look;
    // air: dry and thin in desert, mountain and ice; thick over rain forest
    let air = match b.biome { 4 | 7 | 8 => 0.6, 2 | 6 => 2.5, 9 => 0.5, 5 => 0.6, _ => 1.0 };
    look.haze = (look.haze * air).max(haze_w);
    if b.weather == 3 {
        // dust in the air warms and flattens the light
        let k = if heavy { 0.7 } else { 0.4 };
        let tint = vec3(1.0, 0.84, 0.62);
        let lum = |v: Vec3| v.x * 0.2126 + v.y * 0.7152 + v.z * 0.0722;
        look.zenith = look.zenith.lerp(tint * lum(look.zenith) * 1.1, k);
        look.horizon = look.horizon.lerp(tint * lum(look.horizon) * 1.1, k);
        look.sun *= Vec3::ONE.lerp(tint * 0.8, k);
        look.diffusion = look.diffusion.max(k * 0.6);
    }
    if b.weather == 1 && heavy {
        // lightning somewhere above the cloud lights the whole deck for a frame or two
        let strike = (b.time * 0.11).sin() * (b.time * 0.37).cos();
        if strike > 0.995 { look.zenith += vec3(2.0, 2.3, 3.0); }
    }
    let mut l = gfx::Light::new(l0.sun_dir, look, l0.ground);
    l.wet = wet;
    l.snow = snow;
    l.sand = if matches!(b.biome, 4 | 7 | 8) { 1.0 } else { 0.0 };
    l.rain = if b.weather == 1 { 1.0 } else { 0.0 };
    l.time = b.time;
    l
}

