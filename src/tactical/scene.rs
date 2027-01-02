#![allow(clippy::approx_constant, clippy::too_many_arguments)]
use super::*;

#[derive(Default)]
pub(super) struct Buf { pub(super) v: Vec<Vertex>, pub(super) i: Vec<u16>, pub(super) done: Vec<Mesh> }
impl Buf {
    pub(super) fn room(&mut self, n: usize) -> u16 {
        if self.v.len() + n > MB_MAX { self.flush(); }
        self.v.len() as u16
    }
    pub(super) fn flush(&mut self) {
        if self.v.is_empty() { return; }
        let m = Mesh { vertices: std::mem::take(&mut self.v), indices: std::mem::take(&mut self.i), texture: None };
        self.done.push(m);
    }
    pub(super) fn finish(mut self) -> Vec<Mesh> { self.flush(); self.done }
}

/// What one frame of the battlefield is made of, by render pass.
pub(super) struct SceneMeshes {
    /// Solid pub(super) things: cast shadows and are lit.
    pub(super) lit: Vec<Mesh>,
    /// See-through matte things (smoke, markers, scorch).
    pub(super) over: Vec<Mesh>,
    /// Things that give off light (fire, craft lights).
    pub(super) glow: Vec<Mesh>,
}

/// Mesh builder. Colours passed in are unlit surface colours; the lighting
/// pipeline (`gfx.rs`) does the shading. Where a piece goes is decided per
/// call: `boost >= 1.5` in `bx` means self-lit, alpha below 1 means
/// see-through, everything else is a solid lit surface of material `mat`.
pub(super) struct MB { pub(super) lit: Buf, pub(super) over: Buf, pub(super) glow: Buf, pub(super) mat: f32,
    /// Colour scale for self-lit pub(super) parts: 1 for fire, lower for lamps.
    pub(super) glow_gain: f32 }
impl MB {
    pub(super) fn new() -> Self { Self { lit: Buf::default(), over: Buf::default(), glow: Buf::default(), mat: gfx::mat::GROUND, glow_gain: LAMP_GAIN } }
    pub(super) fn emit(&mut self, pts: &[Vec3], n: Vec3, col: Color, ao: &[f32], boost: f32) {
        let u8c = |f: f32| (f.clamp(0.0, 1.0) * 255.0) as u8;
        let (buf, solid) = if boost >= 1.5 { (&mut self.glow, false) } else if col.a < 0.99 { (&mut self.over, false) } else { (&mut self.lit, true) };
        let col = if boost >= 1.5 { let k = self.glow_gain; Color::new(col.r * k, col.g * k, col.b * k, col.a) } else { col };
        let base = buf.room(pts.len());
        for (k, p) in pts.iter().enumerate() {
            let a = if solid { ao[k.min(ao.len() - 1)] } else { col.a };
            buf.v.push(Vertex { position: *p, uv: Vec2::ZERO, color: [u8c(col.r), u8c(col.g), u8c(col.b), u8c(a)], normal: vec4(n.x, n.y, n.z, self.mat) });
        }
        if pts.len() == 4 { buf.i.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]); }
        else { buf.i.extend_from_slice(&[base, base + 1, base + 2]); }
    }
    pub(super) fn quad_n(&mut self, p: [Vec3; 4], n: Vec3, col: Color) { self.emit(&p, n, col, &[1.0], 1.0); }
    pub(super) fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, col: Color) {
        let mut n = (b - a).cross(c - a).normalize_or_zero();
        if n.y < -0.5 { n = -n; }
        self.emit(&[a, b, c, d], n, col, &[1.0], 1.0);
    }
    pub(super) fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, col: Color) {
        let mut n = (b - a).cross(c - a).normalize_or_zero();
        if n.y < -0.5 { n = -n; }
        if self.mat == gfx::mat::FOLIAGE { n = Vec3::Y; }
        self.emit(&[a, b, c], n, col, &[1.0], 1.0);
    }
    pub(super) fn bx(&mut self, c: Vec3, s: Vec3, yaw: f32, col: Color, top_boost: f32) {
        let (sy, cy) = (yaw.sin(), yaw.cos());
        let rot = |x: f32, y: f32, z: f32| -> Vec3 { vec3(c.x + x * cy + z * sy, c.y + y, c.z - x * sy + z * cy) };
        let dir = |x: f32, z: f32| -> Vec3 { vec3(x * cy + z * sy, 0.0, -x * sy + z * cy) };
        let hx = s.x * 0.5; let hy = s.y * 0.5; let hz = s.z * 0.5;
        let p = [
            rot(-hx, -hy, -hz), rot(hx, -hy, -hz), rot(hx, hy, -hz), rot(-hx, hy, -hz),
            rot(-hx, -hy, hz), rot(hx, -hy, hz), rot(hx, hy, hz), rot(-hx, hy, hz),
        ];
        // sides darken a little toward their foot, where less sky reaches
        let lo = 0.78;
        self.emit(&[p[3], p[2], p[6], p[7]], Vec3::Y, col, &[1.0], top_boost);
        self.emit(&[p[0], p[1], p[5], p[4]], -Vec3::Y, col, &[0.6], top_boost);
        self.emit(&[p[4], p[5], p[6], p[7]], dir(0.0, 1.0), col, &[lo, lo, 1.0, 1.0], top_boost);
        self.emit(&[p[0], p[3], p[7], p[4]], dir(-1.0, 0.0), col, &[lo, 1.0, 1.0, lo], top_boost);
        self.emit(&[p[1], p[2], p[6], p[5]], dir(1.0, 0.0), col, &[lo, 1.0, 1.0, lo], top_boost);
        self.emit(&[p[0], p[1], p[2], p[3]], dir(0.0, -1.0), col, &[lo, lo, 1.0, 1.0], top_boost);
    }
    /// A soft see-through patch: opacity `a` at the centre, nothing at the rim.
    pub(super) fn fan(&mut self, c: Vec3, ax: Vec3, ay: Vec3, col: Color, a: f32) {
        let u8c = |f: f32| (f.clamp(0.0, 1.0) * 255.0) as u8;
        let buf = &mut self.over;
        let base = buf.room(9);
        let rgb = [u8c(col.r), u8c(col.g), u8c(col.b)];
        buf.v.push(Vertex { position: c, uv: Vec2::ZERO, color: [rgb[0], rgb[1], rgb[2], u8c(a)], normal: vec4(0.0, 1.0, 0.0, 0.0) });
        for k in 0..8 {
            let t = k as f32 * std::f32::consts::FRAC_PI_4;
            buf.v.push(Vertex { position: c + ax * t.cos() + ay * t.sin(), uv: Vec2::ZERO, color: [rgb[0], rgb[1], rgb[2], 0], normal: vec4(0.0, 1.0, 0.0, 0.0) });
        }
        for k in 0..8u16 { buf.i.extend_from_slice(&[base, base + 1 + k, base + 1 + (k + 1) % 8]); }
    }
    pub(super) fn finish(self) -> SceneMeshes { SceneMeshes { lit: self.lit.finish(), over: self.over.finish(), glow: self.glow.finish() } }
}

// The lighting pipeline shades and hazes now; these stay so the many call
// sites keep reading as "this is a surface colour".
pub(super) fn shade(c: Color, _n: Vec3, _sun: Vec3, _ambient: f32) -> Color { c }
pub(super) fn fogged(c: Color, _dist: f32, _fog: Color, _start: f32, _end: f32) -> Color { c }

pub(super) fn mulc(c: Color, f: f32) -> Color { Color { r: (c.r * f).min(1.0), g: (c.g * f).min(1.0), b: (c.b * f).min(1.0), a: c.a } }

/// Blob shadows are gone: real shadows come from the shadow pass.
pub(super) fn cast_shadow(_mb: &mut MB, _base: Vec3, _height: f32, _rx: f32, _rz: f32, _sun: Vec3, _col: Color) {}

pub(super) fn face_quad(mb: &mut MB, bx: f32, bz: f32, half: f32, dx: i32, dz: i32, y0: f32, y1: f32, col: Color) {
    let n = vec3(dx as f32, 0.0, dz as f32);
    let p = match (dx, dz) {
        (-1, 0) => [vec3(bx - half, y1, bz - half), vec3(bx - half, y1, bz + half), vec3(bx - half, y0, bz + half), vec3(bx - half, y0, bz - half)],
        (1, 0) => [vec3(bx + half, y1, bz + half), vec3(bx + half, y1, bz - half), vec3(bx + half, y0, bz - half), vec3(bx + half, y0, bz + half)],
        (0, -1) => [vec3(bx + half, y1, bz - half), vec3(bx - half, y1, bz - half), vec3(bx - half, y0, bz - half), vec3(bx + half, y0, bz - half)],
        _ => [vec3(bx - half, y1, bz + half), vec3(bx + half, y1, bz + half), vec3(bx + half, y0, bz + half), vec3(bx - half, y0, bz + half)],
    };
    mb.quad_n(p, n, col);
}

/// How much further back than the old close camera the long lens sits; the
/// field of view narrows by the same factor so the framing is unchanged.
pub(super) const LENS_BACK: f32 = 3.3;

pub(super) fn make_camera(b: &Battle) -> Camera3D {
    make_camera_view(b, b.dbg_view)
}

/// `view`: 0 as played, 1 wide, 2 tele, 3 low (debug presets).
pub(super) fn make_camera_view(b: &Battle, view: u8) -> Camera3D {
    let cx = (TW as f32 * 0.5) * TILE;
    let cz = (TH as f32 * 0.5) * TILE;
    let yaw = b.cam_yaw;
    let zoom = match view { 1 => 0.40, 2 => 1.9, _ => b.cam_zoom.max(0.35) };
    let dist = 16.0 / zoom;
    let height = (11.0 / zoom.sqrt() + 2.6) * if view == 3 { 0.42 } else { 1.0 };
    let focus = b.units.get(b.selected).filter(|u| u.draw_alive()).map(|u| { let (ux, uy) = u.draw_xy(); vec3(ux * TILE, 0.0, uy * TILE) });
    let mut center = focus.unwrap_or(vec3(cx, 0.0, cz));
    center += (vec3(cx, 0.0, cz) - center) * 0.42;
    center.x += b.cam_pan.x; center.z += b.cam_pan.y;
    let off = vec3(yaw.sin() * dist, height, yaw.cos() * dist) * LENS_BACK;
    let range = off.length();
    Camera3D {
        position: center + off,
        target: center,
        up: vec3(0.0, 1.0, 0.0),
        fovy: 14f32.to_radians(),
        z_near: (range - 70.0).max(4.0),
        z_far: range + 420.0,
        ..Default::default()
    }
}

pub(super) fn project(cam: &Camera3D, p: Vec3) -> Option<Vec2> {
    let m = cam.matrix();
    let clip = m * vec4(p.x, p.y, p.z, 1.0);
    if clip.w <= 0.01 { return None; }
    let ndc = vec3(clip.x / clip.w, clip.y / clip.w, clip.z / clip.w);
    Some(vec2((ndc.x * 0.5 + 0.5) * screen_width(), (1.0 - (ndc.y * 0.5 + 0.5)) * screen_height()))
}

pub(super) fn unproject(cam: &Camera3D, p: Vec2, z: f32) -> Vec3 {
    let inv = cam.matrix().inverse();
    let v = inv * vec4(2.0 * p.x / screen_width() - 1.0, 1.0 - 2.0 * p.y / screen_height(), z, 1.0);
    vec3(v.x / v.w, v.y / v.w, v.z / v.w)
}

pub(super) fn screen_to_tile(b: &Battle, p: Vec2) -> Option<(i32, i32)> {
    let cam = make_camera(b);
    let near = unproject(&cam, p, -1.0);
    let mut far = unproject(&cam, p, 1.0);
    let dir = (far - near).normalize();
    if dir.y.abs() < 0.001 { return None; }
    let mut y = 0.0;
    let mut out = (0, 0);
    for _ in 0..3 {
        let t = (y - near.y) / dir.y;
        far = near + dir * t;
        let tx = (far.x / TILE).round() as i32;
        let ty = (far.z / TILE).round() as i32;
        if !in_bounds(tx, ty) { return None; }
        out = (tx, ty);
        y = tile_at(b, tx, ty).h as f32 * 0.62;
    }
    Some(out)
}

pub(super) fn mixc(a: Color, b: Color, t: f32) -> Color {
    Color { r: a.r + (b.r - a.r) * t, g: a.g + (b.g - a.g) * t, b: a.b + (b.b - a.b) * t, a: a.a + (b.a - a.a) * t }
}

pub(super) fn ridge(w: f32, base: f32, amp: f32, seed: u32, col: Color, step: f32) {
    let mut x = -step;
    let mut prev_y = base - fbm(x * 0.004, 0.0, seed) * amp;
    while x < w + step {
        let nx = x + step;
        let ny = base - fbm(nx * 0.004, 0.0, seed) * amp - vnoise(nx * 0.02, 0.0, seed + 9) * amp * 0.25;
        draw_triangle(vec2(x, prev_y), vec2(nx, ny), vec2(nx, base + 90.0), col);
        draw_triangle(vec2(x, prev_y), vec2(nx, base + 90.0), vec2(x, base + 90.0), col);
        x = nx; prev_y = ny;
    }
}

pub(super) fn sky(b: &Battle) {
    let w = screen_width(); let h = screen_height();
    if b.underwater {
        grad_v(Rect::new(0.0, 0.0, w, h), Color { r: 0.030, g: 0.185, b: 0.215, a: 1.0 }, Color { r: 0.002, g: 0.014, b: 0.026, a: 1.0 });
        for i in 0..22 {
            let f = i as f32 / 22.0;
            let y = f * h * 0.26;
            draw_rectangle(0.0, y, w, h * 0.26 / 22.0 + 1.0, Color { r: 0.30, g: 0.72, b: 0.78, a: 0.028 * (1.0 - f) });
        }
        for i in 0..26 {
            let fi = i as f32;
            let y = 10.0 + fi * 7.0 + (b.time * 5.0 + fi).sin() * 4.0;
            let x0 = ((fi * 137.0 + b.time * 22.0).sin() * 0.5 + 0.5) * w;
            draw_line(x0 - 140.0, y, x0 + 140.0, y + 6.0, 1.0, Color { r: 0.55, g: 0.95, b: 1.0, a: 0.035 });
        }
        for i in 0..16 {
            let x = (i as f32 * 89.0 + b.time * 8.0).rem_euclid(w + 320.0) - 160.0;
            let a = 0.014 + 0.010 * (i as f32 * 1.7 + b.time * 0.7).sin().abs();
            draw_triangle(vec2(x, 0.0), vec2(x + 90.0, 0.0), vec2(x + 290.0, h), Color { r: 0.35, g: 0.85, b: 0.92, a });
        }
        draw_rectangle(0.0, 0.0, w, h, Color { r: 0.0, g: 0.05, b: 0.08, a: 0.10 });
    } else {
        let is_night = b.ambient < 0.32;
        let (top, mid, bot) = if is_night {
            (Color::new(0.01, 0.02, 0.06, 1.0), Color::new(0.03, 0.05, 0.12, 1.0), Color::new(0.06, 0.08, 0.16, 1.0))
        } else {
            match b.biome {
                7 | 8 => (Color::new(0.10, 0.16, 0.27, 1.0), Color::new(0.46, 0.42, 0.38, 1.0), Color::new(0.74, 0.56, 0.36, 1.0)),
                9 => (Color::new(0.07, 0.13, 0.25, 1.0), Color::new(0.38, 0.48, 0.60, 1.0), Color::new(0.66, 0.74, 0.82, 1.0)),
                6 => (Color::new(0.05, 0.11, 0.15, 1.0), Color::new(0.24, 0.35, 0.29, 1.0), Color::new(0.47, 0.52, 0.42, 1.0)),
                _ => (Color::new(0.06, 0.13, 0.24, 1.0), Color::new(0.36, 0.43, 0.47, 1.0), Color::new(0.62, 0.58, 0.48, 1.0)),
            }
        };
        grad_v(Rect::new(0.0, 0.0, w, h), top, mid);
        if is_night {
            for i in 0..60 {
                let sx = ((i as f32 * 37.1).sin() * 0.5 + 0.5) * w;
                let sy = ((i as f32 * 53.7).cos() * 0.5 + 0.5) * h * 0.45;
                let sz = 0.8 + ((i % 3) as f32) * 0.4;
                let alpha = 0.4 + ((b.time * 2.0 + i as f32).sin() * 0.3).abs();
                draw_circle(sx, sy, sz, Color { r: 0.9, g: 0.95, b: 1.0, a: alpha });
            }
        }
        for i in 0..18 {
            let f = i as f32 / 18.0;
            let y = h * (0.24 + f * 0.30);
            draw_rectangle(0.0, y, w, h * 0.30 / 18.0 + 2.0, Color { r: bot.r, g: bot.g, b: bot.b, a: 0.030 + f * 0.020 });
        }
        let sx = w * 0.78; let sy = h * 0.155;
        if is_night {
            draw_circle(sx, sy, 22.0, Color::new(0.90, 0.93, 0.98, 1.0));
            glow(sx, sy, 80.0, Color::new(0.6, 0.75, 1.0, 1.0), 0.4);
        } else {
            for i in 0..16 {
                let f = i as f32 / 16.0;
                draw_circle(sx, sy, 34.0 + f * 150.0, Color { r: 1.0, g: 0.76, b: 0.44, a: 0.010 * (1.0 - f) });
            }
            glow(sx, sy, 150.0, Color::new(1.0, 0.82, 0.55, 1.0), 0.75);
            draw_circle(sx, sy, 26.0, Color::new(1.0, 0.96, 0.84, 1.0));
            draw_circle(sx, sy, 40.0, Color { r: 1.0, g: 0.86, b: 0.60, a: 0.20 });
        }
        for layer in 0..2 {
            for i in 0..9 {
                let fi = i as f32;
                let drift = b.time * (2.2 + layer as f32 * 1.4);
                let cx = (fi * 233.0 + drift + layer as f32 * 117.0) % (w + 460.0) - 230.0;
                let cy = h * (0.10 + layer as f32 * 0.055) + (fi * 37.0).sin() * 14.0;
                let cw = 150.0 + (fi * 53.0).sin().abs() * 120.0;
                for j in 0..5 {
                    let jf = j as f32;
                    draw_ellipse(cx + jf * cw * 0.20, cy + (jf * 1.7).sin() * 5.0, cw * (0.45 - jf * 0.055), 9.0 + jf, 0.0,
                        Color { r: 1.0, g: 0.93, b: 0.84, a: 0.035 + layer as f32 * 0.012 });
                }
            }
        }
        ridge(w, h * 0.50, 78.0, 17, Color { r: 0.19, g: 0.25, b: 0.27, a: 0.55 }, 38.0);
        ridge(w, h * 0.54, 54.0, 41, Color { r: 0.15, g: 0.22, b: 0.22, a: 0.70 }, 30.0);
        ridge(w, h * 0.58, 34.0, 73, Color { r: 0.10, g: 0.17, b: 0.16, a: 0.85 }, 24.0);
        for i in 0..14 {
            let f = i as f32 / 14.0;
            draw_rectangle(0.0, h * (0.36 + f * 0.12), w, h * 0.12 / 14.0 + 2.0, Color { r: 0.55, g: 0.58, b: 0.55, a: 0.018 });
        }
    }
}

pub(super) fn terrain_color_for(t: &Tile, b: &Battle, x: i32, y: i32) -> Color {
    let mut c = biome_ground(t.kind, x, y, 1234);
    if b.underwater {
        let cau = (b.time * 1.3 + x as f32 * 1.15 - y as f32 * 0.75).sin() * 0.5 + 0.5;
        c = Color { r: c.r + 0.005 + cau * 0.020, g: c.g + 0.010 + cau * 0.045, b: c.b + 0.012 + cau * 0.050, a: 1.0 };
    }
    c
}

pub(super) fn build_scene(b: &Battle, g: &Game, cam: &Camera3D) -> SceneMeshes {
    let mut mb = MB::new();
    let sun = b.sun_dir;
    let ambient = b.ambient;
    let fog = b.fog_col;
    let cam_pos = cam.position;
    // the country around the battlefield, in the battlefield's average colour
    let gcol = ground_average(b);
    let half = TILE * 0.5;
    let (x0, z0) = (-half, -half);
    let (x1, z1) = (TW as f32 * TILE - half, TH as f32 * TILE - half);
    let ap = 300.0;
    for (a, c) in [
        (vec2(x0 - ap, z0 - ap), vec2(x1 + ap, z0)),
        (vec2(x0 - ap, z1), vec2(x1 + ap, z1 + ap)),
        (vec2(x0 - ap, z0), vec2(x0, z1)),
        (vec2(x1, z0), vec2(x1 + ap, z1)),
    ] {
        mb.quad_n([vec3(a.x, 0.0, a.y), vec3(a.x, 0.0, c.y), vec3(c.x, 0.0, c.y), vec3(c.x, 0.0, a.y)], Vec3::Y, gcol);
    }
    for y in 0..TH {
        for x in 0..TW {
            let t = &b.tiles[tile_idx(x, y)];
            if t.h > b.view_level { continue; }
            mb.mat = gfx::mat::GROUND;
            let base_y = t.h as f32 * 0.62;
            let bx = x as f32 * TILE; let bz = y as f32 * TILE;
            let half = TILE * 0.5;
            let mut c = terrain_color_for(t, b, x, y);
            let grain = fbm(x as f32 * 2.7, y as f32 * 2.7, 91) * 0.14 + fbm(x as f32 * 6.3, y as f32 * 6.3, 137) * 0.06;
            c = mulc(c, 0.95 + grain);
            if !b.underwater && t.kind != 9 {
                let patch = fbm(x as f32 * 0.31, y as f32 * 0.31, 17);
                let dry = ((patch - 0.46).max(0.0) * 0.55).min(0.28);
                c = mixc(c, Color::new(0.40, 0.37, 0.20, 1.0), dry);
            }
            if b.underwater {
                let ca = (b.time * 1.3 + x as f32 * 1.15 - y as f32 * 0.75).sin() * 0.5 + 0.5;
                c = Color { r: c.r + ca * 0.020, g: c.g + ca * 0.055, b: c.b + ca * 0.060, a: 1.0 };
            } else if t.kind == 9 {
                c = mixc(c, Color::new(0.88, 0.92, 0.96, 1.0), 0.35);
            }
            let top = shade(c, vec3(0.0, 1.0, 0.0), sun, ambient);
            let dist = ((bx - cam_pos.x).powi(2) + (bz - cam_pos.z).powi(2)).sqrt();
            let vis = 1.0;
            let top = Color { r: top.r * vis, g: top.g * vis, b: top.b * vis, a: 1.0 };
            let top = fogged(top, dist, fog, 32.0, 88.0);
            mb.quad(vec3(bx - half, base_y, bz + half), vec3(bx + half, base_y, bz + half), vec3(bx + half, base_y, bz - half), vec3(bx - half, base_y, bz - half), top);
            if t.visible && t.obstacle == 0 && t.h < 2 {
                mb.mat = gfx::mat::FOLIAGE;
                let tufts = if b.underwater { 6 } else { match t.kind { 9 => 0, 4 | 7 | 8 => 2, 5 => 3, 11 => 5, _ => 6 } };
                let tuft_season = season_at(b.mission.month, b.mission.lat);
                for k in 0..tufts {
                    let hs = hash2(x * 5 + k, y * 7 - k, 991);
                    let fx = ((hs & 255) as f32 / 255.0 - 0.5) * 1.32;
                    let fz = (((hs >> 8) & 255) as f32 / 255.0 - 0.5) * 1.32;
                    let px = bx + fx; let pz = bz + fz;
                    let tall = 0.09 + ((hs >> 16) & 63) as f32 / 540.0;
                    let hue = ((hs >> 22) & 31) as f32 / 31.0;
                    let gc = if b.underwater {
                        Color::new(0.08 + hue * 0.05, 0.42 + hue * 0.16, 0.38 + hue * 0.12, 1.0)
                    } else if t.kind == 7 || t.kind == 8 {
                        Color::new(0.55, 0.45 + hue * 0.06, 0.25, 1.0)
                    } else if t.kind == 9 {
                        Color::new(0.74, 0.80, 0.84, 1.0)
                    } else if t.kind == 6 || t.kind == 2 {
                        Color::new(0.10 + hue * 0.05, 0.36 + hue * 0.10, 0.12, 1.0)
                    } else if t.kind == 11 || t.kind == 5 {
                        Color::new(0.33 + hue * 0.08, 0.33 + hue * 0.06, 0.17, 1.0)
                    } else if t.kind == 1 {
                        mulc(ground_site(b, x, y).0, 0.86 + hue * 0.10)
                    } else if tuft_season == 0 {
                        Color::new(0.38 + hue * 0.05, 0.36 + hue * 0.04, 0.20, 1.0)
                    } else if tuft_season == 3 {
                        Color::new(0.32 + hue * 0.08, 0.37 + hue * 0.06, 0.16, 1.0)
                    } else {
                        Color::new(0.19 + hue * 0.06, 0.38 + hue * 0.12, 0.16, 1.0)
                    };
                    let gc = Color { r: gc.r * vis, g: gc.g * vis, b: gc.b * vis, a: 1.0 };
                    let sway = (b.time * 1.6 + fx * 3.0 + fz * 2.0).sin() * 0.018;
                    mb.tri(vec3(px - 0.030, base_y + 0.012, pz), vec3(px + 0.030, base_y + 0.012, pz), vec3(px + sway, base_y + 0.012 + tall, pz + sway), gc);
                    mb.tri(vec3(px, base_y + 0.012, pz - 0.030), vec3(px, base_y + 0.012, pz + 0.030), vec3(px + sway, base_y + 0.012 + tall * 0.78, pz), gc);
                }
            }
            mb.mat = gfx::mat::GROUND;
            let wave49_biome = biome_kind_for(b.biome);
            let wave49_season = season_kind_for(season_at(b.mission.month, b.mission.lat));
            let wave49_pal = crate::biome_props_and_dress::biome_season_palette(wave49_biome, wave49_season);
            if !b.underwater && t.kind == 1 && t.obstacle == 0 && t.visible {
                for off in crate::biome_props_and_dress::crop_row_offsets(x, y, wave49_season) {
                    let rc = mixc(Color::new(wave49_pal.foliage_rgb[0], wave49_pal.foliage_rgb[1], wave49_pal.foliage_rgb[2], 1.0), c, 0.35);
                    mb.bx(
                        vec3(bx + off[0] * 0.45, base_y + 0.02 + off[1] * 0.25, bz + off[2] * 0.45),
                        vec3(0.18, 0.04 + off[1].abs() * 0.10, 0.85),
                        0.0,
                        mulc(rc, vis),
                        1.02,
                    );
                }
            }
            for (dx, dz) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                let nx = x + dx; let ny = y + dz;
                let nh = if in_bounds(nx, ny) { b.tiles[tile_idx(nx, ny)].h as f32 * 0.62 } else { base_y - 0.62 };
                if nh < base_y {
                    let nrm = vec3(dx as f32, 0.0, dz as f32);
                    let _ = nrm; let lit = 1.0;
                    let soil = mixc(c, Color::new(0.34, 0.27, 0.19, 1.0), 0.55);
                    let col = fogged(mulc(soil, lit * vis), dist, fog, 32.0, 88.0);
                    let y0 = nh; let y1 = base_y;
                    let ym = y0 + (y1 - y0) * 0.58;
                    face_quad(&mut mb, bx, bz, half, dx, dz, ym, y1, mulc(col, 1.04));
                    face_quad(&mut mb, bx, bz, half, dx, dz, y0, ym, mulc(col, 0.70));
                    let h_diff = ((y1 - y0) / 0.62).round().clamp(1.0, 4.0) as i32;
                    if !b.underwater && dist < 44.0 {
                        for cb in crate::biome_props_and_dress::build_beveled_cliff_boxes(h_diff, wave49_biome).into_iter().take(2) {
                            let ox = dx as f32 * (half - 0.06) + dz as f32 * cb.offset[0] * 0.28;
                            let oz = dz as f32 * (half - 0.06) + dx as f32 * cb.offset[0] * 0.28;
                            let cc = Color::new(cb.color[0] * vis, cb.color[1] * vis, cb.color[2] * vis, 1.0);
                            mb.bx(
                                vec3(bx + ox, y0 + (cb.offset[1] * 0.35).clamp(0.08, (y1 - y0) * 0.85), bz + oz),
                                vec3(cb.size[0].min(0.45), cb.size[1].min(0.45), cb.size[2].min(0.45)),
                                cb.yaw,
                                cc,
                                1.0,
                            );
                        }
                    }
                }
            }
            if t.scorched {
                let scorch_col = mulc(Color::new(0.06, 0.06, 0.05, 0.82), vis);
                let base = vec3(bx, base_y + 0.008, bz);
                mb.bx(base, vec3(TILE * 0.72, 0.005, TILE * 0.72), 0.2, scorch_col, 0.85);
            }
            if t.obstacle != 0 {
                let base = vec3(bx, base_y, bz);
                let sh_h = match t.obstacle { 2 => 1.9, 3 => 0.9, 4 => 2.2, _ => 1.7 };
                cast_shadow(&mut mb, base, sh_h, 0.62, 0.52, sun, Color { r: 0.0, g: 0.0, b: 0.0, a: 0.30 * vis });
                mb.mat = match t.obstacle { 13 => gfx::mat::METAL, 10 | 12 => gfx::mat::HULL, _ => gfx::mat::BUILT };
                match t.obstacle {
                    1..=4 => draw_prop(&mut mb, b, t.obstacle, base, x, y),
                    10 => {
                        // Heron / Gannet hull bulkhead wall
                        let hull_col = if b.underwater { Color::new(0.16, 0.24, 0.30, 1.0) } else { Color::new(0.22, 0.26, 0.24, 1.0) };
                        mb.bx(base + vec3(0.0, 1.10, 0.0), vec3(1.48, 2.20, 0.50), 0.0, mulc(hull_col, vis), 1.25);
                        mb.bx(base + vec3(0.0, 2.15, 0.0), vec3(1.52, 0.12, 0.56), 0.0, mulc(hull_col, 1.3 * vis), 1.15);
                        mb.bx(base + vec3(0.0, 0.15, 0.26), vec3(1.40, 0.18, 0.02), 0.0, mulc(Color::new(0.85, 0.75, 0.15, 1.0), vis), 1.3);
                    }
                    12 => {
                        // Enemy craft hull wall (lattice)
                        let alien_col = if b.underwater { Color::new(0.15, 0.30, 0.35, 1.0) } else { Color::new(0.14, 0.11, 0.18, 1.0) };
                        let pulse = (b.time * 2.2 + bx * 0.4 + bz * 0.4).sin() * 0.12 + 0.88;
                        mb.bx(base + vec3(0.0, 1.20, 0.0), vec3(1.48, 2.40, 0.52), 0.0, mulc(alien_col, vis * pulse), 1.35);
                        let glow_col = if b.underwater { Color::new(0.2, 0.9, 0.85, 1.0) } else { Color::new(0.75, 0.35, 1.0, 1.0) };
                        mb.bx(base + vec3(0.0, 1.20, 0.27), vec3(0.18, 1.80, 0.03), 0.0, mulc(glow_col, pulse * vis), 2.2);
                        mb.bx(base + vec3(0.0, 2.35, 0.0), vec3(1.56, 0.14, 0.60), 0.0, mulc(alien_col, 1.4 * vis), 1.2);
                    }
                    13 => {
                        // Enemy power plant (electrolyte cell)
                        let base_col = mulc(Color::new(0.20, 0.18, 0.26, 1.0), vis);
                        mb.bx(base + vec3(0.0, 0.40, 0.0), vec3(1.10, 0.80, 1.10), 0.0, base_col, 1.2);
                        let p_glow = (b.time * 4.0).sin() * 0.2 + 0.8;
                        let core_col = if b.underwater { Color::new(0.2, 0.95, 0.9, 1.0) } else { Color::new(0.9, 0.3, 1.0, 1.0) };
                        mb.bx(base + vec3(0.0, 1.30, 0.0), vec3(0.55 * p_glow, 0.80 * p_glow, 0.55 * p_glow), b.time * 1.5, mulc(core_col, vis), 3.0);
                        let ring_col = mulc(Color::new(0.65, 0.70, 0.80, 1.0), vis);
                        mb.bx(base + vec3(0.0, 1.30, 0.0), vec3(0.95, 0.12, 0.95), b.time * -2.2, ring_col, 1.3);
                        mb.bx(base + vec3(0.0, 1.30, 0.0), vec3(0.85, 0.10, 0.85), b.time * 2.8, ring_col, 1.3);
                    }
                    _ => {
                        let col = if b.underwater { Color::new(0.20, 0.78, 0.82, 1.0) } else { Color::new(0.48, 0.36, 0.68, 1.0) };
                        mb.bx(base + vec3(0.0, 0.80, 0.0), vec3(0.30, 1.60, 0.30), 0.3, mulc(col, vis), 1.50);
                        mb.bx(base + vec3(0.22, 1.30, 0.10), vec3(0.18, 0.70, 0.18), -0.4, mulc(mulc(col, 1.25), vis), 1.55);
                    }
                }
            }
            mb.mat = gfx::mat::BUILT;
            let s_den = t.smoke_density();
            if s_den > 0 {
                let s_vis = (s_den as f32 / 15.0).clamp(0.1, 1.0);
                let smoke_col = mulc(if b.underwater {
                    Color::new(0.12, 0.32, 0.35, 0.22 + s_vis * 0.30)
                } else {
                    Color::new(0.42, 0.42, 0.45, 0.18 + s_vis * 0.32)
                }, vis);
                let puffs = (s_den as i32 / 4).max(1);
                for pi in 0..puffs {
                    let bob = (b.time * 1.5 + (x * 4 + y * 7 + pi * 6) as f32).sin() * 0.12;
                    let py = base_y + 0.32 + pi as f32 * 0.42 + bob;
                    let psz = 0.60 + pi as f32 * 0.22;
                    let ox = ((x * 9 + pi * 13) as f32 * 0.3).sin() * 0.22;
                    let oz = ((y * 11 + pi * 15) as f32 * 0.3).cos() * 0.22;
                    mb.bx(vec3(bx + ox, py, bz + oz), vec3(psz, psz * 0.65, psz), b.time * 0.3 + pi as f32, smoke_col, 1.0);
                }
            }
            let c_den = t.choke();
            if c_den > 0 {
                let c_vis = (c_den as f32 / 15.0).clamp(0.12, 1.0);
                let choke_col = mulc(Color::new(0.60, 0.72, 0.18, 0.22 + c_vis * 0.34), vis);
                let puffs = (c_den as i32 / 5).max(1);
                for pi in 0..puffs {
                    let bob = (b.time * 1.9 + (x * 6 + y * 5 + pi * 7) as f32).sin() * 0.10;
                    let py = base_y + 0.26 + pi as f32 * 0.34 + bob;
                    let psz = 0.66 + pi as f32 * 0.20;
                    let ox = ((x * 11 + pi * 17) as f32 * 0.35).cos() * 0.24;
                    let oz = ((y * 13 + pi * 19) as f32 * 0.35).sin() * 0.24;
                    mb.bx(vec3(bx + ox, py, bz + oz), vec3(psz, psz * 0.55, psz), -b.time * 0.35 + pi as f32, choke_col, 1.0);
                }
            }
            if t.fire > 0 {
                let flick = (b.time * 14.0 + (x * 5 + y * 9) as f32).sin() * 0.18 + 0.85;
                let f_vis = (t.fire as f32 / 15.0).clamp(0.2, 1.0);
                let fire_col = mulc(Color::new(1.0, 0.45 * flick, 0.06, 0.75 + f_vis * 0.2), vis);
                let ember_col = mulc(Color::new(1.0, 0.82, 0.25, 0.95), vis);
                let fy = base_y + 0.28 * flick;
                mb.glow_gain = 1.0;
                mb.bx(vec3(bx, fy, bz), vec3(0.55 * flick, 0.72 * flick, 0.55 * flick), b.time * 2.5, fire_col, 1.5);
                let ey = base_y + 0.85 + ((b.time * 3.0 + x as f32 * 0.4).fract() * 0.7);
                mb.bx(vec3(bx + ((b.time * 3.8).sin() * 0.22), ey, bz + ((b.time * 3.8).cos() * 0.22)), vec3(0.08, 0.08, 0.08), 0.0, ember_col, 2.0);
                mb.glow_gain = LAMP_GAIN;
            }
        }
    }
    if b.phase == Phase::Player {
        for &(x, y) in &b.move_tiles {
            let t = &b.tiles[tile_idx(x, y)];
            let yy = t.h as f32 * 0.62 + 0.018;
            let bx = x as f32 * TILE; let bz = y as f32 * TILE;
            let half = TILE * 0.46;
            mb.quad(vec3(bx - half, yy, bz + half), vec3(bx + half, yy, bz + half), vec3(bx + half, yy, bz - half), vec3(bx - half, yy, bz - half), Color::new(0.22, 0.68, 0.82, 0.22));
        }
    }
    if !b.suppress_landing_craft {
        mb.mat = gfx::mat::HULL;
        draw_landing_craft(&mut mb, b, sun, ambient, cam_pos, fog);
    }
    for gp in &b.glow_pools {
        if gp.turns_left > 0 && in_bounds(gp.x, gp.y) {
            let t = tile_at(b, gp.x, gp.y);
            if t.visible && t.h <= b.view_level {
                let p = world_pos(gp.x as f32, gp.y as f32, t.h) + vec3(0.0, 0.03, 0.0);
                mb.glow_gain = 1.0;
                mb.bx(p, vec3(1.15, 0.04, 1.15), b.time * 0.4, Color::new(0.18, 0.92, 0.85, 0.88), 1.6);
                mb.glow_gain = LAMP_GAIN;
            }
        }
    }
    // Wave 48: Armed trip mines, Registrar Husk nodes, and descending Sky Flares
    for mine in &b.armed_trip_mines {
        if in_bounds(mine.x, mine.y) {
            let t = tile_at(b, mine.x, mine.y);
            if t.h <= b.view_level {
                let base = world_pos(mine.x as f32, mine.y as f32, t.h);
                mb.mat = gfx::mat::METAL;
                for gb in crate::gear_and_base_visuals::build_material_or_ordnance_mesh("TRIP MINE") {
                    let boost = if gb.emissive > 0.1 { 2.2 } else { 1.15 };
                    mb.bx(
                        base + vec3(gb.offset[0], gb.offset[1] + 0.03, gb.offset[2]),
                        vec3(gb.size[0], gb.size[1], gb.size[2]),
                        gb.yaw,
                        Color::new(gb.color[0], gb.color[1], gb.color[2], gb.color[3]),
                        boost,
                    );
                }
            }
        }
    }
    for h in &b.husk_nodes {
        if !h.burst && in_bounds(h.x, h.y) {
            let t = tile_at(b, h.x, h.y);
            if t.h <= b.view_level {
                let base = world_pos(h.x as f32, h.y as f32, t.h);
                let pulse = 0.88 + (b.time * 2.4 + h.x as f32 * 0.7).sin() * 0.12;
                let (pod_col, vent_col, vent_boost) = if h.neutralised {
                    (Color::new(0.20, 0.19, 0.18, 1.0), Color::new(0.32, 0.30, 0.28, 1.0), 1.0)
                } else {
                    let gl = crate::craft_and_lunar_scene::GLOW_LIME_RGB;
                    (Color::new(0.26, 0.20, 0.16, 1.0), Color::new(gl[0], gl[1], gl[2], 1.0), 2.1 * pulse)
                };
                mb.mat = gfx::mat::BUILT;
                mb.bx(base + vec3(0.0, 0.42, 0.0), vec3(0.68, 0.84, 0.62), 0.35, pod_col, 1.12);
                mb.bx(base + vec3(0.0, 0.90, 0.0), vec3(0.46, 0.34, 0.42), -0.4, mulc(pod_col, 1.18), 1.18);
                mb.glow_gain = 1.0;
                mb.bx(base + vec3(0.18, 0.62, 0.22), vec3(0.16, 0.24, 0.14), 0.2, vent_col, vent_boost);
                mb.bx(base + vec3(-0.18, 0.56, -0.20), vec3(0.14, 0.20, 0.14), -0.2, vent_col, vent_boost);
                mb.glow_gain = LAMP_GAIN;
            }
        }
    }
    for zone in &b.sky_flare_zones {
        if zone.turns_left > 0 && in_bounds(zone.x, zone.y) {
            let t = tile_at(b, zone.x, zone.y);
            let hover_y = 3.2 + (b.time * 0.9 + zone.x as f32).sin().abs() * 0.55;
            let base = world_pos(zone.x as f32, zone.y as f32, t.h) + vec3(0.0, hover_y, 0.0);
            mb.glow_gain = 1.0;
            for gb in crate::gear_and_base_visuals::build_material_or_ordnance_mesh("SKY FLARE") {
                let boost = if gb.emissive > 0.1 { 2.8 } else { 1.15 };
                mb.bx(
                    base + vec3(gb.offset[0], gb.offset[1], gb.offset[2]),
                    vec3(gb.size[0].max(0.09), gb.size[1].max(0.09), gb.size[2].max(0.09)),
                    gb.yaw + b.time * 0.4,
                    Color::new(gb.color[0], gb.color[1], gb.color[2], gb.color[3]),
                    boost,
                );
            }
            mb.glow_gain = LAMP_GAIN;
        }
    }
    mb.mat = gfx::mat::BUILT;
    for u in &b.units {
        if !u.draw_alive() && u.status.consumed { continue; }
        if u.draw_alive() && u.status.buried { continue; }
        let (ux, uy) = u.draw_xy();
        let tx = ux.round() as i32; let ty = uy.round() as i32;
        let t = tile_at(b, tx, ty);
        if t.h > b.view_level { continue; }
        let by = t.h as f32 * 0.62 + 0.02;
        let base = vec3(ux * TILE, by, uy * TILE);
        if !u.draw_alive() {
            cast_shadow(&mut mb, base, 0.25, 0.70, 0.55, sun, Color { r: 0.0, g: 0.0, b: 0.0, a: 0.25 });
            continue;
        }
        let hh = if u.is_alien_species() { 1.75 } else { 1.62 };
        cast_shadow(&mut mb, base, hh, 0.50, 0.42, sun, Color { r: 0.0, g: 0.0, b: 0.0, a: 0.30 });
        for i in 0..10 {
            let a0 = i as f32 / 10.0 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / 10.0 * std::f32::consts::TAU;
            mb.tri(base + vec3(0.0, 0.012, 0.0),
                base + vec3(a0.cos() * 0.34, 0.012, a0.sin() * 0.28),
                base + vec3(a1.cos() * 0.34, 0.012, a1.sin() * 0.28),
                Color { r: 0.0, g: 0.0, b: 0.0, a: 0.20 });
        }
    }
    for (ui, u) in b.units.iter().enumerate() {
        let (ux, uy) = u.draw_xy();
        let tx = ux.round() as i32; let ty = uy.round() as i32;
        let t = tile_at(b, tx, ty);
        if t.h > b.view_level { continue; }
        let base = world_pos(ux, uy, t.h);
        if !u.draw_alive() {
            if u.status.consumed {
                continue;
            }
            let fall = (u.death_t * 1.5).min(1.0);
            let col = if u.is_hearth_soldier() {
                Color::new(0.18, 0.22, 0.18, 1.0)
            } else if u.is_civilian() {
                Color::new(0.24, 0.26, 0.32, 1.0)
            } else {
                Color::new(0.25, 0.16, 0.12, 1.0)
            };
            mb.bx(base + vec3(0.0, 0.10, 0.0), vec3(0.7, 0.18 + (1.0 - fall) * 0.5, 1.3), u.draw_facing(), col, 1.1);
            continue;
        }
        if u.status.buried {
            if t.visible {
                mb.mat = gfx::mat::GROUND;
                let tremor = (b.time * 3.2 + ux * 1.9 + uy * 2.3).sin() * 0.015;
                let soil = Color::new(0.32, 0.25, 0.17, 1.0);
                mb.bx(base + vec3(0.0, 0.03 + tremor.max(0.0), 0.0), vec3(0.78, 0.06, 0.68), b.time * 0.15, soil, 1.05);
                mb.fan(base + vec3(0.0, 0.08, 0.0), vec3(0.55, 0.0, 0.0), vec3(0.0, 0.0, 0.55), Color::new(0.52, 0.44, 0.32, 1.0), 0.18);
            }
            continue;
        }
        if u.mind_controlled {
            let halo_p = base + vec3(0.0, 1.85, 0.0);
            mb.bx(halo_p, vec3(0.45, 0.06, 0.45), b.time * 3.0, Color::new(0.85, 0.25, 1.0, 0.85), 2.5);
        }
        mb.mat = gfx::mat::BUILT;
        if u.is_hearth_soldier() {
            draw_soldier(&mut mb, b, g, u, base, sun, ambient, cam_pos, fog, flashlight_on(b, g.dbg_lights, ui));
        } else if u.is_civilian() {
            draw_civilian(&mut mb, b, u, base, sun, ambient, cam_pos, fog);
        } else {
            mb.mat = gfx::mat::SKIN;
            draw_alien(&mut mb, b, g, u, base, sun, ambient, cam_pos);
        }
    }
    draw_flare_solids(&mut mb, b, g, cam);
    draw_weather(&mut mb, b, cam);
    mb.finish()
}

pub(super) fn draw_selection_ring(b: &Battle) {
    if let Some(u) = b.units.get(b.selected) {
        if u.draw_alive() && u.side == Side::Player {
            let (ux, uy) = u.draw_xy();
            let base = world_pos(ux, uy, tile_at(b, ux.round() as i32, uy.round() as i32).h);
            let r = 0.72;
            for i in 0..24 {
                let a0 = i as f32 / 24.0 * std::f32::consts::TAU;
                let a1 = (i + 1) as f32 / 24.0 * std::f32::consts::TAU;
                draw_line_3d(base + vec3(a0.cos() * r, 0.03, a0.sin() * r), base + vec3(a1.cos() * r, 0.03, a1.sin() * r), Color::new(0.3, 0.9, 1.0, 0.9));
            }
        }
    }
}

/// What the standing things on a battlefield are made of, per biome.
pub(super) struct Dress { pub(super) rock: Color, pub(super) moss: Option<Color>, pub(super) block: Color, pub(super) wall: Color, pub(super) roof: Color, pub(super) window: Color }

pub(super) fn dress(biome: u8) -> Dress {
    let c = |r: f32, g: f32, b: f32| Color::new(r, g, b, 1.0);
    match biome {
        // farmland: fieldstone, hay, red barn boards under tin
        1 => Dress { rock: c(0.42, 0.40, 0.36), moss: Some(c(0.30, 0.36, 0.18)), block: c(0.66, 0.55, 0.29), wall: c(0.40, 0.15, 0.11), roof: c(0.40, 0.42, 0.43), window: c(0.08, 0.09, 0.10) },
        // mountain: granite, dry-stone walls under slate
        5 => Dress { rock: c(0.46, 0.45, 0.43), moss: None, block: c(0.42, 0.41, 0.39), wall: c(0.44, 0.43, 0.40), roof: c(0.22, 0.23, 0.25), window: c(0.07, 0.08, 0.09) },
        // rain forest: dark wet rock, logs, weathered tin under rust
        2 | 6 => Dress { rock: c(0.25, 0.27, 0.21), moss: Some(c(0.16, 0.33, 0.12)), block: c(0.25, 0.18, 0.12), wall: c(0.36, 0.42, 0.40), roof: c(0.42, 0.24, 0.14), window: c(0.05, 0.07, 0.07) },
        // desert: sandstone and mud brick, flat parapets
        4 | 7 | 8 => Dress { rock: c(0.62, 0.42, 0.28), moss: None, block: c(0.66, 0.50, 0.33), wall: c(0.64, 0.50, 0.35), roof: c(0.69, 0.55, 0.39), window: c(0.10, 0.07, 0.05) },
        // ice: dark outcrop, ice blocks, orange station panels
        9 => Dress { rock: c(0.20, 0.20, 0.22), moss: None, block: c(0.70, 0.82, 0.92), wall: c(0.78, 0.33, 0.10), roof: c(0.72, 0.74, 0.76), window: c(0.06, 0.09, 0.12) },
        // northern forest: lichened boulders, log stacks, cabins
        11 => Dress { rock: c(0.44, 0.44, 0.40), moss: Some(c(0.52, 0.50, 0.30)), block: c(0.33, 0.24, 0.16), wall: c(0.30, 0.21, 0.14), roof: c(0.28, 0.30, 0.30), window: c(0.07, 0.08, 0.09) },
        _ => Dress { rock: c(0.40, 0.38, 0.34), moss: Some(c(0.20, 0.34, 0.16)), block: c(0.36, 0.31, 0.22), wall: c(0.50, 0.45, 0.37), roof: c(0.30, 0.17, 0.13), window: c(0.10, 0.20, 0.24) },
    }
}

/// A faceted cone standing on `base`.
pub(super) fn cone(mb: &mut MB, base: Vec3, r: f32, h: f32, col: Color, sides: usize, yaw: f32) {
    let apex = base + vec3(0.0, h, 0.0);
    for k in 0..sides {
        let a0 = yaw + k as f32 / sides as f32 * std::f32::consts::TAU;
        let a1 = yaw + (k + 1) as f32 / sides as f32 * std::f32::consts::TAU;
        let am = (a0 + a1) * 0.5;
        let n = vec3(am.cos() * h, r, am.sin() * h).normalize();
        mb.emit(&[base + vec3(a0.cos() * r, 0.0, a0.sin() * r), base + vec3(a1.cos() * r, 0.0, a1.sin() * r), apex], n, col, &[0.55, 0.55, 1.0], 1.0);
    }
}

pub(super) fn biome_kind_for(biome: u8) -> crate::biome_props_and_dress::BiomeKind {
    use crate::biome_props_and_dress::BiomeKind;
    match biome {
        1 => BiomeKind::Temperate,
        2 | 6 => BiomeKind::Tropical,
        4 | 7 | 8 => BiomeKind::Arid,
        5 | 11 => BiomeKind::Boreal,
        9 => BiomeKind::Tundra,
        3 => BiomeKind::Industrial,
        _ => BiomeKind::Urban,
    }
}

pub(super) fn season_kind_for(season: u8) -> crate::biome_props_and_dress::SeasonKind {
    use crate::biome_props_and_dress::SeasonKind;
    match season {
        0 => SeasonKind::Winter,
        1 => SeasonKind::Spring,
        2 => SeasonKind::Summer,
        _ => SeasonKind::Autumn,
    }
}

/// Rocks, trees, blocks and walls, dressed for the biome and the season.
/// What stands where is the map's business; this only decides how it looks.
pub(super) fn draw_prop(mb: &mut MB, b: &Battle, kind: u8, base: Vec3, x: i32, y: i32) {
    let c = |r: f32, g: f32, bl: f32| Color::new(r, g, bl, 1.0);
    let hs = hash2(x, y, 4477);
    let r1 = (hs & 255) as f32 / 255.0;
    let r2 = ((hs >> 8) & 255) as f32 / 255.0;
    let r3 = ((hs >> 16) & 255) as f32 / 255.0;
    let yaw = r1 * 6.283;
    let tile_hp = tile_at(b, x, y).obstacle_hp;
    let dmg_scale = if tile_hp > 0
        && crate::breakable::breakable_state_for_hp(kind, tile_hp)
            == crate::breakable::BreakableState::Damaged
    {
        0.74
    } else {
        1.0
    };
    let sc = (0.85 + r2 * 0.35) * dmg_scale;
    let biome = if b.underwater { 0 } else { b.biome };
    let bkind = biome_kind_for(biome);
    let skind = season_kind_for(season_at(b.mission.month, b.mission.lat));
    let pal = crate::biome_props_and_dress::biome_season_palette(bkind, skind);
    let reg = crate::biome_props_and_dress::regional_dress_for_latlon(b.mission.lat, b.mission.lon);
    let storm_level = if b.weather >= 2 { 2 } else { b.weather };
    let sway_xz = crate::biome_props_and_dress::tree_wind_sway_offset(b.time, x, y, storm_level);
    let sway = vec3(sway_xz[0], 0.0, sway_xz[1]);
    let spec_clamp = crate::biome_props_and_dress::clamped_foliage_specular(32.0, 1.30).max(1.0);
    let d = dress(biome);
    mb.mat = gfx::mat::BUILT;
    match kind {
        1 => {
            let big = if biome == 5 { 1.18 } else { 1.0 };
            let s = sc * big;
            for fb in crate::biome_props_and_dress::faceted_boulder_boxes(hs, bkind).into_iter().take(4) {
                let fc = Color::new(
                    (fb.color[0] * 0.55 + d.rock.r * 0.45).clamp(0.0, 1.0),
                    (fb.color[1] * 0.55 + d.rock.g * 0.45).clamp(0.0, 1.0),
                    (fb.color[2] * 0.55 + d.rock.b * 0.45).clamp(0.0, 1.0),
                    1.0,
                );
                mb.bx(
                    base + vec3(fb.offset[0] * s, fb.offset[1] * s, fb.offset[2] * s),
                    vec3(fb.size[0] * s, fb.size[1] * s, fb.size[2] * s),
                    fb.yaw + yaw,
                    fc,
                    1.15,
                );
            }
            if let Some(m) = d.moss {
                mb.bx(base + vec3(-0.10, 0.56 * s + 0.03, 0.06), vec3(0.50 * s, 0.05, 0.46 * s), 0.2 + yaw, m, 1.05);
            }
        }
        2 => {
            if b.underwater {
                mb.bx(base + vec3(0.0, 0.60, 0.0), vec3(0.22, 1.25, 0.22), 0.0, c(0.10, 0.20, 0.18), 1.10);
                mb.mat = gfx::mat::FOLIAGE;
                let green = c(0.09, 0.40, 0.33);
                mb.bx(base + vec3(0.0, 1.37, 0.0) + sway * 0.6, vec3(1.30, 0.56, 1.18), 0.18, green, spec_clamp);
                mb.bx(base + vec3(0.16, 1.72, 0.04) + sway, vec3(0.96, 0.44, 0.90), -0.42, mulc(green, 1.14), spec_clamp);
                mb.bx(base + vec3(-0.20, 1.58, -0.10) + sway * 0.8, vec3(0.82, 0.40, 0.78), 0.62, mulc(green, 0.86), spec_clamp);
                return;
            }
            let season = season_at(b.mission.month, b.mission.lat);
            let pal_leaf = c(pal.foliage_rgb[0], pal.foliage_rgb[1], pal.foliage_rgb[2]);
            match biome {
                5 | 11 => {
                    // conifer: pine on the mountain, narrow spruce in the north
                    let (r, h, green) = if biome == 11 { (0.50, 2.7, mixc(c(0.07, 0.17, 0.11), pal_leaf, 0.35)) } else { (0.64, 2.4, mixc(c(0.09, 0.21, 0.12), pal_leaf, 0.35)) };
                    mb.bx(base + vec3(0.0, 0.25, 0.0), vec3(0.18, 0.50, 0.18), yaw, c(0.22, 0.15, 0.10), 1.10);
                    mb.mat = gfx::mat::FOLIAGE;
                    for k in 0..3 {
                        let f = k as f32;
                        cone(mb, base + vec3(0.0, (0.32 + f * h * 0.25) * sc, 0.0) + sway * (0.4 + f * 0.3), r * (1.0 - f * 0.27) * sc, h * 0.44 * sc, mulc(green, 1.0 + f * 0.10), 7, yaw + f * 0.4);
                    }
                }
                2 | 6 => {
                    // rain forest: pale tall trunk, buttress, broad dark crown, ferns below
                    mb.bx(base + vec3(0.0, 1.15 * sc, 0.0), vec3(0.26, 2.3 * sc, 0.26), yaw, c(0.30, 0.25, 0.18), 1.10);
                    mb.bx(base + vec3(0.0, 0.20, 0.0), vec3(0.52, 0.40, 0.52), yaw + 0.6, c(0.26, 0.21, 0.15), 1.10);
                    mb.mat = gfx::mat::FOLIAGE;
                    let green = mixc(c(0.07, 0.26, 0.09), pal_leaf, 0.35);
                    mb.bx(base + vec3(0.0, 2.45 * sc, 0.0) + sway * 0.7, vec3(1.75, 0.60, 1.60), yaw, green, spec_clamp);
                    mb.bx(base + vec3(0.22, 2.90 * sc, 0.06) + sway, vec3(1.25, 0.50, 1.20), yaw - 0.5, mulc(green, 1.18), spec_clamp);
                    mb.bx(base + vec3(-0.30, 2.70 * sc, -0.16) + sway * 0.8, vec3(1.05, 0.45, 1.00), yaw + 0.6, mulc(green, 0.84), spec_clamp);
                    mb.bx(base + vec3(0.38, 0.30, -0.32), vec3(0.70, 0.45, 0.60), yaw * 3.0, c(0.11, 0.33, 0.11), spec_clamp);
                }
                4 | 7 | 8 => {
                    if r3 < 0.35 {
                        // dead scrub: bleached sticks
                        let stick = c(0.47, 0.40, 0.30);
                        for k in 0..5 {
                            let a = yaw + k as f32 * 1.257;
                            mb.bx(base + vec3(a.cos() * 0.16, 0.22 + k as f32 * 0.14, a.sin() * 0.16), vec3(0.62 - k as f32 * 0.07, 0.05, 0.05), a, stick, 1.1);
                        }
                    } else {
                        // thorn tree: thin trunk, flat crown
                        mb.bx(base + vec3(0.0, 0.55 * sc, 0.0), vec3(0.14, 1.10 * sc, 0.14), yaw, c(0.36, 0.28, 0.20), 1.10);
                        mb.mat = gfx::mat::FOLIAGE;
                        let green = mixc(c(0.33, 0.36, 0.19), pal_leaf, 0.35);
                        mb.bx(base + vec3(0.0, 1.16 * sc, 0.0) + sway * 0.7, vec3(1.35, 0.16, 1.20), yaw, green, spec_clamp);
                        mb.bx(base + vec3(0.15, 1.31 * sc, 0.05) + sway, vec3(0.85, 0.14, 0.80), yaw + 0.5, mulc(green, 1.15), spec_clamp);
                    }
                }
                9 => {
                    // no trees on the ice: a pinnacle of it instead
                    let ice = c(0.66, 0.80, 0.90);
                    cone(mb, base, 0.60 * sc, 1.9 * sc, ice, 5, yaw);
                    cone(mb, base + vec3(0.36, 0.0, 0.22), 0.36, 1.0, mulc(ice, 0.92), 4, yaw + 1.0);
                }
                _ => {
                    // broadleaf: in leaf, turning, or bare
                    let bark = c(0.21, 0.14, 0.09);
                    mb.bx(base + vec3(0.0, 0.60 * sc, 0.0), vec3(0.22, 1.25 * sc, 0.22), yaw, bark, 1.10);
                    let leaf = match season {
                        0 => None,
                        1 => Some(mixc(c(0.20, 0.40, 0.13), pal_leaf, 0.40)),
                        2 => Some(mixc(if biome == 1 { c(0.17, 0.34, 0.13) } else { c(0.14, 0.33, 0.13) }, pal_leaf, 0.40)),
                        _ => Some(mixc([c(0.52, 0.30, 0.09), c(0.58, 0.46, 0.12), c(0.40, 0.20, 0.09), c(0.30, 0.36, 0.13)][((hs >> 24) & 3) as usize], pal_leaf, 0.35)),
                    };
                    match leaf {
                        Some(green) => {
                            mb.mat = gfx::mat::FOLIAGE;
                            mb.bx(base + vec3(0.0, 1.37 * sc, 0.0) + sway * 0.6, vec3(1.30 * sc, 0.56, 1.18 * sc), 0.18 + yaw, green, spec_clamp);
                            mb.bx(base + vec3(0.16, 1.72 * sc, 0.04) + sway, vec3(0.96 * sc, 0.44, 0.90 * sc), -0.42 + yaw, mulc(green, 1.14), spec_clamp);
                            mb.bx(base + vec3(-0.20, 1.58 * sc, -0.10) + sway * 0.8, vec3(0.82 * sc, 0.40, 0.78 * sc), 0.62 + yaw, mulc(green, 0.86), spec_clamp);
                        }
                        None => {
                            for k in 0..7 {
                                let a = yaw + k as f32 * 0.898;
                                let hgt = (1.05 + k as f32 * 0.13) * sc;
                                let len = 0.95 - k as f32 * 0.09;
                                mb.bx(base + vec3(a.cos() * len * 0.3, hgt, -a.sin() * len * 0.3) + sway * 0.25, vec3(len, 0.06, 0.06), a, bark, 1.1);
                            }
                            mb.bx(base + vec3(0.0, 1.55 * sc, 0.0) + sway * 0.2, vec3(0.12, 0.9 * sc, 0.12), yaw, bark, 1.1);
                        }
                    }
                }
            }
        }
        3 => match biome {
            1 => {
                // hay bale with its two bindings
                let by = yaw * 0.08;
                mb.bx(base + vec3(0.0, 0.42, 0.0), vec3(1.10, 0.84, 0.90), by, d.block, 1.2);
                for o in [-0.28f32, 0.28] {
                    mb.bx(base + vec3(o * by.cos(), 0.42, -o * by.sin()), vec3(0.05, 0.87, 0.93), by, mulc(d.block, 0.62), 1.1);
                }
            }
            2 | 6 | 11 => {
                // stacked logs, pale at the cut ends
                let by: f32 = if r3 < 0.5 { 0.0 } else { 1.5708 };
                let (dx, dz) = (by.cos(), -by.sin());
                for (o, yy) in [(-0.20f32, 0.17f32), (0.20, 0.17), (0.0, 0.50)] {
                    let p = base + vec3(-dz * o, yy, dx * o);
                    mb.bx(p, vec3(1.40, 0.34, 0.34), by, d.block, 1.15);
                    for e in [-0.71f32, 0.71] {
                        mb.bx(p + vec3(dx * e, 0.0, dz * e), vec3(0.02, 0.28, 0.28), by, c(0.62, 0.50, 0.33), 1.1);
                    }
                }
            }
            5 => {
                mb.bx(base + vec3(0.0, 0.34, 0.0), vec3(1.02, 0.68, 0.90), 0.4 + yaw, d.block, 1.22);
                mb.bx(base + vec3(0.18, 0.74, -0.08), vec3(0.60, 0.22, 0.56), yaw - 0.3, mulc(d.block, 1.10), 1.15);
            }
            _ => {
                // Town/industrial scatter clutter props
                for cb in crate::biome_props_and_dress::build_clutter_prop_boxes((hs as usize) % 30).into_iter().take(4) {
                    mb.bx(
                        base + vec3(cb.offset[0] * 0.65, cb.offset[1] * 0.65, cb.offset[2] * 0.65),
                        vec3(cb.size[0] * 0.75, cb.size[1] * 0.75, cb.size[2] * 0.75),
                        cb.yaw + yaw * 0.25,
                        Color::new(cb.color[0], cb.color[1], cb.color[2], 1.0),
                        1.15,
                    );
                }
            }
        },
        _ => {
            // Regional wall segment with breakable damage state & street sign strokes
            let ws = crate::biome_props_and_dress::wall_visual_state(kind, tile_hp);
            let wall_rgb = [
                (d.wall.r * 0.55 + reg.wall_rgb[0] * 0.45).clamp(0.0, 1.0),
                (d.wall.g * 0.55 + reg.wall_rgb[1] * 0.45).clamp(0.0, 1.0),
                (d.wall.b * 0.55 + reg.wall_rgb[2] * 0.45).clamp(0.0, 1.0),
            ];
            let roof_rgb = [
                (d.roof.r * 0.55 + reg.roof_rgb[0] * 0.45).clamp(0.0, 1.0),
                (d.roof.g * 0.55 + reg.roof_rgb[1] * 0.45).clamp(0.0, 1.0),
                (d.roof.b * 0.55 + reg.roof_rgb[2] * 0.45).clamp(0.0, 1.0),
            ];
            for wb in crate::biome_props_and_dress::build_wall_segment_boxes(ws, wall_rgb, roof_rgb).into_iter().take(4) {
                mb.bx(
                    base + vec3(wb.offset[0], wb.offset[1], wb.offset[2]),
                    vec3(wb.size[0], wb.size[1], wb.size[2]),
                    wb.yaw,
                    Color::new(wb.color[0], wb.color[1], wb.color[2], 1.0),
                    1.15,
                );
            }
            if (x + y) % 5 == 0 {
                let sbg = Color::new(reg.sign_bg_rgb[0], reg.sign_bg_rgb[1], reg.sign_bg_rgb[2], 1.0);
                mb.bx(base + vec3(0.0, 1.48, 0.28), vec3(0.66, 0.22, 0.04), 0.0, sbg, 1.12);
                for st in crate::biome_props_and_dress::build_street_sign_strokes(reg.script).into_iter().take(4) {
                    let cx = (st[0] + st[2]) * 0.5 - 0.5;
                    let cy = 0.5 - (st[1] + st[3]) * 0.5;
                    let lw = ((st[2] - st[0]).abs() * 0.56).max(0.03);
                    let lh = ((st[3] - st[1]).abs() * 0.16).max(0.025);
                    mb.bx(base + vec3(cx * 0.56, 1.48 + cy * 0.16, 0.305), vec3(lw, lh, 0.015), 0.0, c(0.95, 0.95, 0.92), 1.2);
                }
            }
            for sxx in [-0.42f32, 0.42] {
                mb.bx(base + vec3(sxx, 0.85, 0.26), vec3(0.24, 0.30, 0.04), 0.0, d.window, 1.45);
            }
        }
    }
}

/// One steady pseudo-random number in 0..1 per (particle, channel).
pub(super) fn hashf(i: u32, k: u32) -> f32 {
    let mut h = i.wrapping_mul(0x9E37_79B1) ^ k.wrapping_mul(0x85EB_CA77);
    h ^= h >> 15; h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12; h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0xFF_FFFF) as f32 / 16_777_216.0
}

/// Which way the wind blows on this battlefield (level, unit length).
pub(super) fn wind_dir(b: &Battle) -> Vec3 {
    let a = (hash2(b.mission.lat as i32, b.mission.lon as i32, 91) & 1023) as f32 / 1023.0 * std::f32::consts::TAU;
    vec3(a.cos(), 0.0, a.sin())
}

/// Rain, snow and dust as things in the air over the battlefield, lit by
/// the scene's light and hidden by whatever stands in front of them. The
/// camera's shutter is 1/100 s, so snow and dust are drawn as streaks as long
/// as they travel in that time; rain uses 1/30 s so it reads as rain.
pub(super) fn draw_weather(mb: &mut MB, b: &Battle, cam: &Camera3D) {
    if b.underwater || b.weather == 0 || b.weather > 3 { return; }
    let heavy = weather_heavy(b);
    let fwd = (cam.target - cam.position).normalize();
    let cx = TW as f32 * 0.5 * TILE;
    let cz = TH as f32 * 0.5 * TILE;
    let span = 64.0f32;
    let top = 20.0f32;
    let wind = wind_dir(b);
    let perp = vec3(-wind.z, 0.0, wind.x);
    let t = b.time;
    let ground_y = |x: f32, z: f32| -> f32 {
        let (tx, ty) = ((x / TILE).round() as i32, (z / TILE).round() as i32);
        if in_bounds(tx, ty) { b.tiles[tile_idx(tx, ty)].h as f32 * 0.62 } else { 0.0 }
    };
    // a particle's place in the box: carried by the wind, falling, wrapping round
    let place = |i: u32, ws: f32, fall: f32| -> Vec3 {
        let x = cx - span * 0.5 + (hashf(i, 0) * span + wind.x * ws * t).rem_euclid(span);
        let z = cz - span * 0.5 + (hashf(i, 2) * span + wind.z * ws * t).rem_euclid(span);
        let y = top - (hashf(i, 1) * top + t * fall).rem_euclid(top);
        vec3(x, y, z)
    };
    // low sheets of something blowing along the ground
    let drift = |mb: &mut MB, n: u32, speed: f32, height: f32, col: Color, alpha: f32| {
        for i in 0..n {
            let sp = speed * (0.7 + 0.6 * hashf(i, 11));
            let along = (hashf(i, 12) * span + sp * t).rem_euclid(span) - span * 0.5;
            let across = (hashf(i, 13) - 0.5) * span;
            let mut c = vec3(cx, 0.0, cz) + wind * along + perp * across;
            c.y = ground_y(c.x, c.z) + 0.25 + hashf(i, 14) * height;
            let l = 3.0 + 4.0 * hashf(i, 15);
            let w = 0.7 + 0.9 * hashf(i, 16);
            let a = alpha * (1.0 - (along.abs() / (span * 0.5)).powi(4)) * (0.6 + 0.4 * hashf(i, 17));
            mb.fan(c, wind * l, perp * w, col, a);
        }
    };
    match b.weather {
        1 => {
            let n = if heavy { 14000 } else { 8000 };
            let ws = if heavy { 6.0 } else { 2.5 };
            let vel = wind * ws + vec3(0.0, -9.0, 0.0);
            let axis = vel.normalize();
            // rain is the one thing the 1/100 s shutter would freeze into dots;
            // drawn at 1/30 s so it reads as rain from this far away
            let len = vel.length() / 30.0;
            let side = axis.cross(fwd).normalize() * 0.007;
            let col = Color::new(0.80, 0.85, 0.92, if heavy { 0.26 } else { 0.20 });
            for i in 0..n {
                let p = place(i, ws, 9.0 * (0.85 + 0.3 * hashf(i, 3)));
                if p.y < ground_y(p.x, p.z) { continue; }
                let q = p - axis * len;
                mb.emit(&[p - side, p + side, q + side, q - side], Vec3::Y, col, &[1.0], 1.0);
            }
            // each drop that lands throws up a small crown for a moment
            let m = if heavy { 2600 } else { 1500 };
            for i in 0..m {
                let cyc = t * 4.0 + hashf(i, 7) * 10.0;
                let k = cyc.floor() as u32;
                let ph = cyc.fract();
                let j = i.wrapping_add(k.wrapping_mul(977));
                let x = cx - span * 0.5 + hashf(j, 8) * span;
                let z = cz - span * 0.5 + hashf(j, 9) * span;
                let y = ground_y(x, z) + 0.02;
                let r = 0.02 + 0.05 * ph;
                let c = Color::new(0.85, 0.88, 0.92, (1.0 - ph) * 0.16);
                mb.emit(&[vec3(x - r, y, z - r), vec3(x + r, y, z - r), vec3(x + r, y, z + r), vec3(x - r, y, z + r)], Vec3::Y, c, &[1.0], 1.0);
            }
        }
        2 => {
            let n = if heavy { 16000 } else { 10000 };
            let ws = if heavy { 7.0 } else { 1.2 };
            let fall = if heavy { 1.6 } else { 1.1 };
            let vel = wind * ws + vec3(0.0, -fall, 0.0);
            let axis = vel.normalize();
            let len = vel.length() / 100.0;
            let side = axis.cross(fwd).normalize();
            let col = Color::new(0.96, 0.97, 1.0, 0.85);
            for i in 0..n {
                let mut p = place(i, ws, fall * (0.8 + 0.4 * hashf(i, 3)));
                p += perp * ((t * 1.3 + i as f32).sin() * 0.15);
                if p.y < ground_y(p.x, p.z) { continue; }
                let s = 0.015 + 0.012 * hashf(i, 4);
                let (a, w) = (axis * (s + len * 0.5), side * s);
                mb.emit(&[p - a - w, p - a + w, p + a + w, p + a - w], Vec3::Y, col, &[1.0], 1.0);
            }
            if heavy { drift(mb, 420, 9.0, 1.2, Color::new(0.93, 0.95, 0.98, 1.0), 0.16); }
        }
        _ => {
            let speed = if heavy { 9.0 } else { 5.0 };
            let sand = Color::new(0.72, 0.58, 0.40, 1.0);
            drift(mb, if heavy { 520 } else { 260 }, speed, if heavy { 3.5 } else { 2.0 }, sand, if heavy { 0.11 } else { 0.07 });
            // grains hopping along just above the ground
            let n = if heavy { 5000 } else { 2500 };
            let len = speed / 100.0;
            let side = wind.cross(fwd).normalize() * 0.008;
            let col = Color::new(0.78, 0.64, 0.45, 0.5);
            for i in 0..n {
                let mut p = place(i, speed * (0.8 + 0.4 * hashf(i, 3)), 0.0);
                p.y = ground_y(p.x, p.z) + 0.03 + hashf(i, 5).powi(3) * 0.6;
                let q = p - wind * len;
                mb.emit(&[p - side, p + side, q + side, q - side], Vec3::Y, col, &[1.0], 1.0);
            }
        }
    }
}

pub(super) fn draw_landing_craft(mb: &mut MB, b: &Battle, sun: Vec3, ambient: f32, cam_pos: Vec3, fog: Color) {
    let dist_player = ((4.5 * TILE - cam_pos.x).powi(2) + (12.5 * TILE - cam_pos.z).powi(2)).sqrt();
    let apply_p = |c: Color| fogged(shade(c, vec3(0.0, 1.0, 0.0), sun, ambient), dist_player, fog, 24.0, 90.0);

    // --- 1. PLAYER TRANSPORT (Heron or Gannet)
    // Centered around x: 4.0 * TILE, z: 12.5 * TILE. Troop bay x: 2..6, z: 11..14
    let pcx = 4.0 * TILE;
    let pcz = 12.5 * TILE;
    let phull = if b.underwater {
        Color::new(0.14, 0.22, 0.28, 1.0)
    } else {
        Color::new(0.20, 0.24, 0.21, 1.0)
    };
    let ptrim = if b.underwater {
        Color::new(0.85, 0.70, 0.15, 1.0)
    } else {
        Color::new(0.12, 0.14, 0.13, 1.0)
    };

    // Roof superstructure over fuselage
    // The roof lifts away while any of our people are under it.
    let under = |cx: f32, cz: f32, hx: f32, hz: f32| b.units.iter().any(|u| u.alive && u.side == Side::Player
        && (u.x * TILE - cx).abs() < hx && (u.y * TILE - cz).abs() < hz);
    if !under(pcx, pcz, 3.3 * TILE, 2.4 * TILE) {
        mb.bx(vec3(pcx, 2.45, pcz), vec3(6.2 * TILE, 0.18, 4.4 * TILE), 0.0, apply_p(phull), 1.15);
        mb.bx(vec3(pcx, 2.70, pcz), vec3(4.8 * TILE, 0.35, 1.8 * TILE), 0.0, apply_p(mulc(phull, 1.15)), 1.2);
    }

    // Front Cockpit Canopy (angled nose glass)
    let nose_x = 1.0 * TILE;
    let canopy_col = if b.underwater { Color::new(0.10, 0.30, 0.35, 1.0) } else { Color::new(0.12, 0.22, 0.28, 1.0) };
    mb.bx(vec3(nose_x, 1.65, pcz), vec3(1.4 * TILE, 1.4, 2.2 * TILE), 0.0, apply_p(canopy_col), 1.3);
    mb.bx(vec3(nose_x, 1.65, pcz), vec3(1.44 * TILE, 0.08, 2.24 * TILE), 0.0, apply_p(ptrim), 1.2);

    // Delta Wings / Hydrofoils extending outward
    mb.bx(vec3(pcx - 0.2 * TILE, 1.80, pcz - 3.2 * TILE), vec3(2.8 * TILE, 0.14, 2.2 * TILE), -0.15, apply_p(phull), 1.1);
    mb.bx(vec3(pcx - 0.2 * TILE, 1.80, pcz + 3.2 * TILE), vec3(2.8 * TILE, 0.14, 2.2 * TILE), 0.15, apply_p(phull), 1.1);

    // Twin Propulsion Engines (VTOL Turbines / Ducted Propellers)
    for z_side in [-3.2f32, 3.2f32] {
        let epos = vec3(pcx - 0.5 * TILE, 1.95, pcz + z_side * TILE);
        mb.mat = gfx::mat::METAL;
        mb.bx(epos, vec3(2.2 * TILE, 0.75, 0.75 * TILE), 0.0, apply_p(mulc(ptrim, 1.2)), 1.3);
        mb.mat = gfx::mat::HULL;
        let thrust_glow = Color::new(0.2, 0.85, 1.0, 0.85);
        mb.bx(epos + vec3(-1.15 * TILE, 0.0, 0.0), vec3(0.15, 0.55 * TILE, 0.55 * TILE), 0.0, thrust_glow, 2.5);
    }

    // Rear Deployment Ramp (x: 6.8..8.2, z: 12.0..13.0)
    let ramp_x = 7.5 * TILE;
    mb.bx(vec3(ramp_x, 0.12, pcz), vec3(1.6 * TILE, 0.06, 1.8 * TILE), 0.0, apply_p(Color::new(0.28, 0.28, 0.26, 1.0)), 1.1);
    for ki in 0..4 {
        let kx = ramp_x - 0.6 * TILE + ki as f32 * 0.4 * TILE;
        mb.bx(vec3(kx, 0.16, pcz), vec3(0.08, 0.01, 1.7 * TILE), 0.0, apply_p(Color::new(0.85, 0.72, 0.12, 1.0)), 1.2);
    }

    // --- 2. ENEMY CRAFT (UFO or USO)
    let acx = 22.0 * TILE;
    let acz = 13.0 * TILE;
    let dist_alien = ((acx - cam_pos.x).powi(2) + (acz - cam_pos.z).powi(2)).sqrt();
    let apply_a = |c: Color| fogged(shade(c, vec3(0.0, 1.0, 0.0), sun, ambient), dist_alien, fog, 24.0, 90.0);

    let alien_hull = if b.underwater {
        Color::new(0.12, 0.28, 0.32, 1.0)
    } else {
        Color::new(0.15, 0.12, 0.19, 1.0)
    };

    // Upper hull dome
    let open_top = under(acx, acz, 3.1 * TILE, 3.3 * TILE);
    if !open_top {
        mb.bx(vec3(acx, 2.65, acz), vec3(5.8 * TILE, 0.22, 6.2 * TILE), 0.0, apply_a(alien_hull), 1.25);
        mb.bx(vec3(acx + 0.5 * TILE, 3.10, acz), vec3(2.6 * TILE, 0.65, 2.6 * TILE), 0.0, apply_a(mulc(alien_hull, 1.25)), 1.4);
    }
    let bio_eye = if b.underwater { Color::new(0.1, 0.95, 0.85, 1.0) } else { Color::new(0.95, 0.35, 1.0, 1.0) };
    let p_pulse = (b.time * 3.0).sin() * 0.2 + 0.8;
    if !open_top { mb.bx(vec3(acx + 0.5 * TILE, 3.45, acz), vec3(1.2 * TILE, 0.12, 1.2 * TILE), 0.0, mulc(bio_eye, p_pulse), 2.8); }

    // Perimeter Bioluminescent Beacon Nodes
    for i in 0..8 {
        let ang = i as f32 / 8.0 * std::f32::consts::TAU;
        let px = acx + ang.cos() * 3.2 * TILE;
        let pz = acz + ang.sin() * 3.4 * TILE;
        let pulse = ((b.time * 2.8 + i as f32 * 0.8).sin() * 0.3 + 0.7).clamp(0.4, 1.0);
        let node_col = if b.underwater { Color::new(0.2, 0.9, 0.85, 1.0) } else { Color::new(0.85, 0.4, 1.0, 1.0) };
        mb.bx(vec3(px, 1.5, pz), vec3(0.25, 0.25, 0.25), 0.0, mulc(node_col, pulse), 2.5);
    }

    // Airlock Portal Gateway
    let gate_x = 18.5 * TILE;
    mb.bx(vec3(gate_x, 1.15, acz - 1.1 * TILE), vec3(0.40, 2.30, 0.40), 0.0, apply_a(mulc(alien_hull, 1.3)), 1.2);
    mb.bx(vec3(gate_x, 1.15, acz + 1.1 * TILE), vec3(0.40, 2.30, 0.40), 0.0, apply_a(mulc(alien_hull, 1.3)), 1.2);
    mb.bx(vec3(gate_x, 2.35, acz), vec3(0.45, 0.30, 2.5 * TILE), 0.0, apply_a(mulc(alien_hull, 1.4)), 1.2);
    let barrier_col = if b.underwater { Color::new(0.15, 0.85, 0.9, 0.35) } else { Color::new(0.8, 0.3, 0.95, 0.35) };
    let barrier_flick = (b.time * 6.0).sin() * 0.08 + 0.35;
    mb.bx(vec3(gate_x, 1.15, acz), vec3(0.08, 2.20, 2.0 * TILE), 0.0, Color { a: barrier_flick, ..barrier_col }, 1.8);

    // Wave 50: Phase 9 procedural player transport accent (Heron / Gannet), botanical enemy craft hull,
    // regional civilian vehicle on urban/raid maps, and 0.166 g lunar dust motes on Lunar finale.
    let p_type = if b.underwater { crate::data::CraftType::Gannet } else { crate::data::CraftType::Heron };
    for cb in crate::craft_and_lunar_scene::build_player_craft_mesh(p_type, 1.0, b.time * 8.0).into_iter().take(6) {
        let boost = if cb.emissive > 0.1 { 2.0 } else { 1.1 };
        mb.bx(
            vec3(pcx + cb.offset[0] * 0.85, 0.20 + cb.offset[1] * 0.65, pcz + cb.offset[2] * 0.85),
            vec3(cb.size[0] * 0.55, cb.size[1] * 0.55, cb.size[2] * 0.55),
            cb.yaw,
            apply_p(Color::new(cb.color[0], cb.color[1], cb.color[2], cb.color[3])),
            boost,
        );
    }
    let ufo_kind = match b.mission.tier {
        0 | 1 => crate::UfoKind::Spore,
        2 => crate::UfoKind::Burr,
        3 => crate::UfoKind::Thorn,
        4 => crate::UfoKind::Rhizome,
        _ => crate::UfoKind::Taproot,
    };
    let hull_state = if b.mission.raid {
        crate::craft_and_lunar_scene::CraftHullState::Landed
    } else {
        crate::craft_and_lunar_scene::CraftHullState::Crashed
    };
    for eb in crate::craft_and_lunar_scene::build_enemy_craft_mesh(ufo_kind, hull_state, b.time).into_iter().take(6) {
        let boost = if eb.emissive > 0.1 { 2.2 } else { 1.12 };
        mb.bx(
            vec3(acx + eb.offset[0] * 0.72, 0.22 + eb.offset[1] * 0.65, acz + eb.offset[2] * 0.72),
            vec3(eb.size[0] * 0.55, eb.size[1] * 0.55, eb.size[2] * 0.55),
            eb.yaw,
            apply_a(Color::new(eb.color[0], eb.color[1], eb.color[2], eb.color[3])),
            boost,
        );
    }
    if !b.underwater && !b.mission.final_mission && (b.biome == 0 || b.biome == 3 || b.mission.raid) {
        let reg = crate::biome_props_and_dress::regional_dress_for_latlon(b.mission.lat, b.mission.lon);
        let vx = 10.5 * TILE;
        let vz = match reg.drive_side {
            crate::biome_props_and_dress::DriveSide::Left => 9.6 * TILE,
            crate::biome_props_and_dress::DriveSide::Right => 10.6 * TILE,
        };
        let vkind = crate::craft_and_lunar_scene::ALL_CIVILIAN_VEHICLES_8
            [((b.mission.tier as usize) + (b.biome as usize)) % crate::craft_and_lunar_scene::ALL_CIVILIAN_VEHICLES_8.len()];
        for vb in crate::craft_and_lunar_scene::build_civilian_vehicle_mesh(
            vkind,
            crate::craft_and_lunar_scene::VehicleState::Parked,
            reg.drive_side,
        ).into_iter().take(6) {
            let boost = if vb.emissive > 0.1 { 1.9 } else { 1.1 };
            mb.bx(
                vec3(vx + vb.offset[0] * 0.8, 0.08 + vb.offset[1] * 0.8, vz + vb.offset[2] * 0.8),
                vec3(vb.size[0] * 0.8, vb.size[1] * 0.8, vb.size[2] * 0.8),
                vb.yaw,
                Color::new(vb.color[0], vb.color[1], vb.color[2], vb.color[3]),
                boost,
            );
        }
    }
    if b.mission.final_mission && !b.underwater {
        let amber = crate::craft_and_lunar_scene::REGISTRAR_AMBER_RGB;
        mb.glow_gain = 1.0;
        for di in 0..8u32 {
            let t = (b.time * 0.45 + di as f32 * 0.37).rem_euclid(2.4);
            let ang = di as f32 * 0.785;
            let origin = [pcx + ang.cos() * 2.2, 0.25, pcz + ang.sin() * 2.2];
            let vel = [ang.cos() * 0.9, 1.45 + (di % 3) as f32 * 0.25, ang.sin() * 0.9];
            let dp = crate::craft_and_lunar_scene::lunar_dust_pos(origin, vel, t);
            mb.bx(
                vec3(dp[0], dp[1].max(0.05), dp[2]),
                vec3(0.09, 0.09, 0.09),
                t * 1.2,
                Color::new(amber[0], amber[1], amber[2], 0.75),
                1.2,
            );
        }
        mb.glow_gain = LAMP_GAIN;
    }
}

pub(super) fn skin_color(i: u8) -> Color {
    match i {
        0 => Color::new(0.96, 0.82, 0.72, 1.0),
        1 => Color::new(0.88, 0.70, 0.56, 1.0),
        2 => Color::new(0.77, 0.57, 0.42, 1.0),
        3 => Color::new(0.64, 0.45, 0.32, 1.0),
        4 => Color::new(0.46, 0.31, 0.22, 1.0),
        _ => Color::new(0.31, 0.20, 0.15, 1.0),
    }
}

/// Standing height of a drawn soldier from ground (`base.y`) to top of helmet, in metres
/// (`anchor.soldier_height_m` in `source_assets/scale/scale_sheet.json`; was 1.71 m).
pub(super) const SOLDIER_HEIGHT_M: f32 = 1.80;
pub(super) const SOLDIER_HELMET_CENTER_Y: f32 = 1.62;
pub(super) const SOLDIER_HELMET_SIZE_Y: f32 = 0.18;
pub(super) const SOLDIER_RAW_HEIGHT_M: f32 = SOLDIER_HELMET_CENTER_Y + SOLDIER_HELMET_SIZE_Y * 0.5;
pub(super) const SOLDIER_SCALE: f32 = SOLDIER_HEIGHT_M / SOLDIER_RAW_HEIGHT_M;

fn append_dem_batch_to_mb(mb: &mut MB, batch: crate::dem_cache::DemTransformedBatch) {
    if !batch.lit_verts.is_empty() && batch.lit_verts.len() <= MB_MAX {
        let base_idx = mb.lit.room(batch.lit_verts.len());
        mb.lit.v.extend(batch.lit_verts);
        for idx in batch.lit_indices {
            mb.lit.i.push(base_idx.saturating_add(idx));
        }
    }
    if !batch.glow_verts.is_empty() && batch.glow_verts.len() <= MB_MAX {
        let base_idx = mb.glow.room(batch.glow_verts.len());
        mb.glow.v.extend(batch.glow_verts);
        for idx in batch.glow_indices {
            mb.glow.i.push(base_idx.saturating_add(idx));
        }
    }
}

pub(super) fn draw_soldier(mb: &mut MB, b: &Battle, g: &Game, u: &Unit, base: Vec3, sun: Vec3, ambient: f32, cam_pos: Vec3, fog: Color, lamp_on: bool) {
    if u.unit_species != crate::refugees::Species::Human {
        if let Some(ak_idx) = u.unit_species.alien_kind_index() {
            let mut proxy = u.clone();
            proxy.alien_kind = ak_idx;
            draw_alien(mb, b, g, &proxy, base, sun, ambient, cam_pos);
            return;
        }
    }
    {
        let mut cache = g.dem_models.borrow_mut();
        if let Some(model) = cache.soldier() {
            let cam_dist = base.distance(cam_pos);
            let lod = crate::dem_cache::select_dem_lod(cam_dist, false, model);
            let (clip, looped) = crate::dem_cache::select_dem_clip(crate::dem_cache::UnitAnimQuery {
                is_soldier_rig: true,
                moving: !u.path.is_empty(),
                kneeling: u.kneeling,
                attacking: u.muzzle > 0.05,
                hurt: u.hit_flash > 0.05,
                dead: !u.draw_alive(),
            });
            let arm_def = &ARMORS[u.armor as usize % ARMORS.len()];
            let tint = if u.armor > 0 { arm_def.color } else { [0.85, 0.92, 0.86] };
            let batch = crate::dem_cache::sample_transformed_dem_batch(
                model,
                clip,
                b.time + u.anim_phase * 0.1,
                looped,
                lod,
                base,
                u.draw_facing(),
                tint,
            );
            if !batch.lit_verts.is_empty() {
                append_dem_batch_to_mb(mb, batch);
                return;
            }
        }
    }
    let armored = u.armor > 0;
    let arm_def = &ARMORS[u.armor as usize % ARMORS.len()];
    let uniform = if armored {
        Color::new(arm_def.color[0], arm_def.color[1], arm_def.color[2], 1.0)
    } else {
        Color::new(0.18, 0.25, 0.19, 1.0)
    };
    let skin = skin_color(u.look.skin);
    let moving = !u.path.is_empty();
    let bob = if moving { (u.anim_phase * 2.0).sin().abs() * 0.06 } else { (u.anim_phase * 0.6).sin() * 0.015 };
    let yaw = u.draw_facing();
    let leg_swing = if moving { (u.anim_phase * 2.0).sin() * 0.20 } else { 0.0 };
    let dist = ((base.x - cam_pos.x).powi(2) + (base.z - cam_pos.z).powi(2)).sqrt();
    let apply = |c: Color| fogged(shade(c, vec3(0.0, 1.0, 0.0), sun, ambient), dist, fog, 18.0, 52.0);
    let sbx = |mb: &mut MB, off: Vec3, sz: Vec3, col: Color, boost: f32| {
        mb.bx(base + off * SOLDIER_SCALE, sz * SOLDIER_SCALE, yaw, col, boost);
    };

    // 1. LEGS & GREAVES
    for side in [-1.0f32, 1.0] {
        let swing = leg_swing * side;
        let p = vec3(side * 0.16, 0.36 + bob, swing);
        sbx(mb, p, vec3(0.20, 0.68, 0.22), apply(mulc(uniform, 0.75)), 1.1);
        sbx(mb, p + vec3(0.0, -0.36, 0.05), vec3(0.22, 0.16, 0.34), apply(Color::new(0.08, 0.08, 0.08, 1.0)), 1.0);
        if u.armor == 2 || u.armor == 4 || u.armor == 5 {
            sbx(mb, p + vec3(side * 0.08, -0.05, 0.08), vec3(0.08, 0.46, 0.10), apply(mulc(uniform, 1.25)), 1.2);
        }
    }

    // 2. TORSO & ARMOR PLATING
    sbx(mb, vec3(0.0, 0.95 + bob, 0.0), vec3(0.52, 0.66, 0.32), apply(uniform), 1.16);

    match u.armor {
        0 => {
            // Webbing harness straps
            sbx(mb, vec3(0.0, 0.98 + bob, 0.165), vec3(0.42, 0.44, 0.02), apply(Color::new(0.12, 0.14, 0.12, 1.0)), 1.0);
        }
        1 => {
            // Lattice carrier - plate front and back
            sbx(mb, vec3(0.0, 1.02 + bob, 0.17), vec3(0.38, 0.36, 0.06), apply(Color::new(0.44, 0.52, 0.48, 1.0)), 1.25);
        }
        2 => {
            // Sealed frame - shell breastplate and core housing
            sbx(mb, vec3(0.0, 1.02 + bob, 0.18), vec3(0.40, 0.40, 0.06), apply(Color::new(0.46, 0.58, 0.64, 1.0)), 1.3);
            sbx(mb, vec3(0.0, 1.05 + bob, 0.21), vec3(0.14, 0.14, 0.04), Color::new(0.25, 0.85, 1.0, 1.0), 2.5);
        }
        3 => {
            // Dive rig - chest plate and twin rebreather bottles
            sbx(mb, vec3(0.0, 1.00 + bob, 0.17), vec3(0.36, 0.40, 0.05), apply(Color::new(0.18, 0.44, 0.54, 1.0)), 1.25);
            for bx_side in [-0.12f32, 0.12f32] {
                sbx(mb, vec3(bx_side, 0.98 + bob, -0.20), vec3(0.10, 0.44, 0.10), apply(Color::new(0.85, 0.80, 0.22, 1.0)), 1.2);
            }
        }
        4 => {
            // Nacre dive rig - nacre plate over the rig
            sbx(mb, vec3(0.0, 1.02 + bob, 0.18), vec3(0.42, 0.42, 0.07), apply(Color::new(0.16, 0.36, 0.52, 1.0)), 1.3);
            sbx(mb, vec3(0.0, 1.04 + bob, 0.22), vec3(0.12, 0.12, 0.04), Color::new(0.3, 0.95, 0.85, 1.0), 2.2);
            for bx_side in [-0.13f32, 0.13f32] {
                sbx(mb, vec3(bx_side, 0.98 + bob, -0.21), vec3(0.11, 0.46, 0.11), apply(Color::new(0.20, 0.40, 0.55, 1.0)), 1.25);
            }
        }
        _ => {
            // Deep frame - thrust pack and trim fins
            sbx(mb, vec3(0.0, 1.04 + bob, 0.19), vec3(0.44, 0.42, 0.07), apply(Color::new(0.24, 0.30, 0.42, 1.0)), 1.35);
            sbx(mb, vec3(0.0, 1.05 + bob, 0.23), vec3(0.14, 0.14, 0.04), Color::new(0.4, 0.85, 1.0, 1.0), 2.6);
            for tx_side in [-0.16f32, 0.16f32] {
                sbx(mb, vec3(tx_side, 1.08 + bob, -0.22), vec3(0.12, 0.38, 0.12), apply(Color::new(0.26, 0.32, 0.42, 1.0)), 1.25);
                sbx(mb, vec3(tx_side, 0.86 + bob, -0.22), vec3(0.09, 0.06, 0.09), Color::new(0.4, 0.9, 1.0, 1.0), 2.8);
            }
            sbx(mb, vec3(0.0, 1.18 + bob, -0.26), vec3(0.70, 0.08, 0.14), apply(Color::new(0.28, 0.34, 0.45, 1.0)), 1.2);
        }
    }
    for ab in crate::gear_and_base_visuals::build_armor_mesh(u.armor as usize).into_iter().take(4) {
        let boost = if ab.emissive > 0.1 { 2.0 } else { 1.18 };
        sbx(
            mb,
            vec3(ab.offset[0] * 0.55, 0.55 + ab.offset[1] * 0.50 + bob, ab.offset[2] * 0.55),
            vec3(ab.size[0] * 0.50, ab.size[1] * 0.50, ab.size[2] * 0.50),
            apply(Color::new(ab.color[0], ab.color[1], ab.color[2], ab.color[3])),
            boost,
        );
    }

    // 3. ARMS & SHOULDERS
    let aim = if u.muzzle > 0.0 || u.shot_flash > 0.0 { 1.0 } else { 0.0 };
    for side in [-1.0f32, 1.0] {
        let p = vec3(side * 0.36, 1.05 + bob, 0.12 + aim * 0.25);
        sbx(mb, p, vec3(0.15, 0.58, 0.15), apply(mulc(uniform, 0.9)), 1.1);
        let pad_col = if armored { mulc(uniform, 1.28) } else { mulc(uniform, 1.15) };
        sbx(mb, vec3(side * 0.34, 1.20 + bob, 0.0), vec3(0.22, 0.18, 0.32), apply(pad_col), 1.25);
    }

    // 4. HEAD & FACE / HELMET
    mb.mat = gfx::mat::SKIN;
    sbx(mb, vec3(0.0, 1.49 + bob, 0.0), vec3(0.36, 0.36, 0.32), apply(skin), 1.25);
    sbx(mb, vec3(0.0, 1.47 + bob, 0.16), vec3(0.24, 0.16, 0.03), apply(mulc(skin, 0.90)), 1.0);
    for side in [-1.0f32, 1.0] {
        sbx(mb, vec3(side * 0.075, 1.51 + bob, 0.18), vec3(0.055, 0.04, 0.02), apply(Color::new(0.05, 0.06, 0.06, 1.0)), 1.0);
        sbx(mb, vec3(side * 0.075, 1.475 + bob, 0.175), vec3(0.07, 0.018, 0.02), apply(Color::new(0.55, 0.30, 0.25, 1.0)), 1.0);
    }

    mb.mat = gfx::mat::BUILT;
    if armored {
        sbx(mb, vec3(0.0, SOLDIER_HELMET_CENTER_Y + bob, 0.0), vec3(0.40, SOLDIER_HELMET_SIZE_Y, 0.36), apply(mulc(uniform, 1.2)), 1.25);
        let visor_col = if u.armor >= 3 { Color::new(0.9, 0.75, 0.2, 1.0) } else { Color::new(0.25, 0.75, 0.95, 1.0) };
        sbx(mb, vec3(0.0, 1.50 + bob, 0.16), vec3(0.28, 0.10, 0.04), Color { a: 0.95, ..visor_col }, 1.6);
    } else {
        let hair = if u.look.hair_color == 0 { Color::new(0.08, 0.07, 0.06, 1.0) } else if u.look.hair_color >= 6 { Color::new(0.55, 0.55, 0.52, 1.0) } else { Color::new(0.22, 0.15, 0.09, 1.0) };
        sbx(mb, vec3(0.0, 1.675 + bob, -0.02), vec3(0.38, 0.07, 0.34), apply(hair), 1.15);
    }

    // 5. TACTICAL GEAR & LOADOUT ITEMS
    if u.grenades > 0 {
        let g_col = apply(Color::new(0.26, 0.34, 0.22, 1.0));
        sbx(mb, vec3(-0.11, 0.96 + bob, 0.18), vec3(0.08, 0.12, 0.08), g_col, 1.2);
        if u.grenades > 1 {
            sbx(mb, vec3(-0.11, 0.82 + bob, 0.18), vec3(0.08, 0.12, 0.08), g_col, 1.2);
        }
    }
    if u.smoke_grenades > 0 {
        sbx(mb, vec3(0.22, 0.72 + bob, 0.0), vec3(0.08, 0.15, 0.08), apply(Color::new(0.80, 0.80, 0.84, 1.0)), 1.15);
    }
    if u.medkits > 0 {
        let mbox = vec3(-0.24, 0.72 + bob, 0.0);
        sbx(mb, mbox, vec3(0.08, 0.16, 0.16), apply(Color::new(0.90, 0.90, 0.92, 1.0)), 1.2);
        sbx(mb, mbox + vec3(-0.042, 0.0, 0.0), vec3(0.01, 0.09, 0.03), Color::new(0.88, 0.15, 0.15, 1.0), 1.4);
        sbx(mb, mbox + vec3(-0.042, 0.0, 0.0), vec3(0.01, 0.03, 0.09), Color::new(0.88, 0.15, 0.15, 1.0), 1.4);
    }

    // 6. EQUIPPED WEAPON 3D MODEL (Wave 48: gear_and_base_visuals 4-step DesignStep mesh)
    mb.mat = gfx::mat::METAL;
    let wdef = &g.data.weapons[u.weapon % g.data.weapons.len()];
    let wp = vec3(0.20, 1.05 + bob, 0.33 + aim * 0.3);
    let tracer_c = Color::new(wdef.tracer[0], wdef.tracer[1], wdef.tracer[2], 1.0);
    let wmesh = crate::gear_and_base_visuals::build_weapon_mesh(wdef.name);
    if !wmesh.is_empty() {
        for wb in wmesh.into_iter().take(6) {
            let boost = if wb.emissive > 0.1 { 2.2 } else { 1.18 };
            sbx(
                mb,
                wp + vec3(wb.offset[0] * 0.85, wb.offset[1] * 0.85, wb.offset[2] * 0.85),
                vec3(wb.size[0].max(0.03) * 0.9, wb.size[1].max(0.03) * 0.9, wb.size[2].max(0.04) * 0.9),
                apply(Color::new(wb.color[0], wb.color[1], wb.color[2], wb.color[3])),
                boost,
            );
        }
        sbx(mb, wp + vec3(0.0, 0.02, 0.24), vec3(0.04, 0.04, 0.06), tracer_c, 1.6);
    } else {
        let dark_metal = apply(Color::new(0.18, 0.19, 0.20, 1.0));
        sbx(mb, wp, vec3(0.10, 0.12, 0.40), dark_metal, 1.1);
    }

    // 7. FLASHLIGHT. The light itself is a `gfx::Lamp` (see `flashlights`);
    // here only the lamp's face is drawn: a tiny bright point seen from the
    // front, with a dark back so it does not show from behind.
    if lamp_on {
        let f = vec3(yaw.sin(), 0.0, yaw.cos());
        let r = vec3(yaw.cos(), 0.0, -yaw.sin()) * 0.03;
        let up = vec3(0.0, 0.03, 0.0);
        let c = base + f * FLASH_FWD + vec3(0.0, FLASH_UP, 0.0);
        mb.mat = gfx::mat::EMISSIVE;
        mb.emit(&[c - r - up, c + r - up, c + r + up, c - r + up], f, Color::new(FLASH_COLOUR.x, FLASH_COLOUR.y, FLASH_COLOUR.z, 1.0), &[1.0], 1.0);
        mb.mat = gfx::mat::METAL;
        let k = c - f * 0.006;
        mb.emit(&[k - r - up, k + r - up, k + r + up, k - r + up], -f, Color::new(0.10, 0.10, 0.11, 1.0), &[1.0], 1.0);
    }
    // The old stand-in (a glowing square on the ground) is kept only for
    // `--lights off`, so that mode draws exactly what the game drew before.
    if crate::gear_and_base_visuals::should_draw_legacy_lamp_ground_square(g.dbg_lights != 2) && g.dbg_lights == 2 && ambient < 0.38 {
        let f_dir = vec3(yaw.sin(), 0.0, yaw.cos());
        let light_spot = base + f_dir * 1.8 + vec3(0.0, 0.02, 0.0);
        let beam_c = Color::new(0.85, 0.92, 1.0, (0.38 - ambient) * 0.7);
        mb.bx(light_spot, vec3(1.2, 0.005, 1.2), yaw, beam_c, 1.5);
    }

    // Team indicator overhead
    sbx(mb, vec3(0.0, 1.78 + bob, 0.0), vec3(0.10, 0.10, 0.10), Color::new(0.3, 0.9, 1.0, 1.0), 2.0);
}

pub(super) fn draw_civilian(mb: &mut MB, b: &Battle, u: &Unit, base: Vec3, sun: Vec3, ambient: f32, cam_pos: Vec3, fog: Color) {
    let reg = crate::biome_props_and_dress::regional_dress_for_latlon(b.mission.lat, b.mission.lon);
    let jacket = match u.look.hair_color % 4 {
        0 => Color::new(
            (0.24 * 0.5 + reg.wall_rgb[0] * 0.5).clamp(0.0, 1.0),
            (0.34 * 0.5 + reg.roof_rgb[1] * 0.5).clamp(0.0, 1.0),
            (0.46 * 0.5 + reg.sign_bg_rgb[2] * 0.5).clamp(0.0, 1.0),
            1.0,
        ),
        1 => Color::new(0.46, 0.36, 0.24, 1.0),
        2 => Color::new(0.30, 0.38, 0.30, 1.0),
        _ => Color::new(0.44, 0.26, 0.24, 1.0),
    };
    let near_glow = b.glow_pools.iter().any(|gp| gp.turns_left > 0 && (gp.x - u.x.round() as i32).abs() <= 1 && (gp.y - u.y.round() as i32).abs() <= 1)
        || b.husk_nodes.iter().any(|h| !h.burst && h.neutralised && (h.x - u.x.round() as i32).abs() <= 1 && (h.y - u.y.round() as i32).abs() <= 1);
    let melt_stacks = if near_glow { 2 } else { 0 };
    let trousers = Color::new(0.16, 0.18, 0.22, 1.0);
    let skin = skin_color(u.look.skin);
    let moving = !u.path.is_empty();
    let bob = if moving { (u.anim_phase * 2.0).sin().abs() * 0.05 } else { (u.anim_phase * 0.6).sin() * 0.012 };
    let yaw = u.draw_facing();
    let leg_swing = if moving { (u.anim_phase * 2.0).sin() * 0.18 } else { 0.0 };
    let dist = ((base.x - cam_pos.x).powi(2) + (base.z - cam_pos.z).powi(2)).sqrt();
    let apply = |c: Color| fogged(shade(c, vec3(0.0, 1.0, 0.0), sun, ambient), dist, fog, 18.0, 52.0);
    let sbx = |mb: &mut MB, off: Vec3, sz: Vec3, col: Color, boost: f32| {
        mb.bx(base + off * SOLDIER_SCALE, sz * SOLDIER_SCALE, yaw, col, boost);
    };
    for side in [-1.0f32, 1.0] {
        let p = vec3(side * 0.14, 0.36 + bob, leg_swing * side);
        sbx(mb, p, vec3(0.18, 0.68, 0.20), apply(trousers), 1.05);
        sbx(mb, p + vec3(0.0, -0.36, 0.04), vec3(0.19, 0.14, 0.30), apply(Color::new(0.10, 0.09, 0.08, 1.0)), 1.0);
    }
    sbx(mb, vec3(0.0, 0.94 + bob, 0.0), vec3(0.46, 0.64, 0.28), apply(jacket), 1.12);
    for ob in crate::biome_props_and_dress::build_civilian_outfit_boxes(u.look.hair_color % 4, melt_stacks).into_iter().take(4) {
        let boost = if ob.emissive > 0.1 { 1.8 } else { 1.1 };
        sbx(
            mb,
            vec3(ob.offset[0] * 0.65, 0.45 + ob.offset[1] * 0.60 + bob, ob.offset[2] * 0.65),
            vec3(ob.size[0] * 0.72, ob.size[1] * 0.72, ob.size[2] * 0.72),
            apply(Color::new(ob.color[0], ob.color[1], ob.color[2], ob.color[3])),
            boost,
        );
    }
    if melt_stacks > 0 {
        let gm = crate::biome_props_and_dress::GLOW_MELT_RGBA;
        sbx(mb, vec3(0.0, 0.96 + bob, 0.17), vec3(0.32, 0.28, 0.04), Color::new(gm[0], gm[1], gm[2], gm[3]), 1.9);
    }
    for side in [-1.0f32, 1.0] {
        sbx(mb, vec3(side * 0.31, 0.96 + bob, 0.04), vec3(0.13, 0.56, 0.13), apply(mulc(jacket, 0.92)), 1.08);
    }
    mb.mat = gfx::mat::SKIN;
    sbx(mb, vec3(0.0, 1.47 + bob, 0.0), vec3(0.34, 0.34, 0.30), apply(skin), 1.2);
    mb.mat = gfx::mat::BUILT;
    let hair = if u.look.hair_color == 0 { Color::new(0.08, 0.07, 0.06, 1.0) } else { Color::new(0.26, 0.18, 0.11, 1.0) };
    sbx(mb, vec3(0.0, 1.65 + bob, -0.02), vec3(0.36, 0.07, 0.32), apply(hair), 1.1);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_alien(mb: &mut MB, b: &Battle, g: &Game, u: &Unit, base: Vec3, sun: Vec3, ambient: f32, cam_pos: Vec3) {
    if !b.underwater && !u.status.buried {
        let mut cache = g.dem_models.borrow_mut();
        if let Some(model) = cache.creature(u.alien_kind) {
            let lod = crate::dem_cache::select_dem_lod(base.distance(cam_pos), false, model);
            let (clip, looped) = crate::dem_cache::select_dem_clip(crate::dem_cache::UnitAnimQuery {
                is_soldier_rig: u.alien_kind == 11,
                moving: !u.path.is_empty(),
                kneeling: false,
                attacking: u.muzzle > 0.05,
                hurt: u.hit_flash > 0.05,
                dead: !u.draw_alive(),
            });
            let batch = crate::dem_cache::sample_transformed_dem_batch(
                model,
                clip,
                b.time + u.anim_phase * 0.1,
                looped,
                lod,
                base,
                u.draw_facing(),
                [1.0, 1.0, 1.0],
            );
            if !batch.lit_verts.is_empty() {
                append_dem_batch_to_mb(mb, batch);
                return;
            }
        }
    }
    let ak = alien_def(&g.data, b.underwater, u.alien_kind as u8, b.mission.tier);
    let body = Color::new(ak.body[0], ak.body[1], ak.body[2], 1.0);
    let accent = Color::new(ak.accent[0], ak.accent[1], ak.accent[2], 1.0);
    let float = ak.float;
    let bob = if float { (b.time * 1.6 + u.anim_phase).sin() * 0.12 + 0.25 } else { (u.anim_phase * 0.8).sin() * 0.02 };
    let base = base + vec3(0.0, bob, 0.0);
    let s = ak.scale * if !b.underwater && u.alien_kind == 10 {
        1.0 + (u.status.growth.min(5) as f32) * 0.16
    } else {
        1.0
    };
    let yaw = u.draw_facing();
    let apply = |c: Color| shade(c, vec3(0.0, 1.0, 0.0), sun, ambient);
    if !b.underwater && u.status.buried {
        // Buried Gorger surface heave / disturbed-earth telltale mound
        let heave = (b.time * 2.4 + u.anim_phase).sin() * 0.03 + 0.11;
        let dirt = apply(Color::new(0.42, 0.34, 0.24, 1.0));
        mb.bx(base + vec3(0.0, heave * 0.5, 0.0), vec3(1.10, heave, 1.10), yaw, dirt, 1.05);
        mb.bx(base + vec3(0.18, heave * 0.9, -0.14), vec3(0.46, heave * 0.8, 0.44), yaw + 0.6, dirt, 1.12);
        return;
    }
    if !b.underwater && u.alien_kind == ALIEN_KIND_HUMAN_WORKER {
        // Human Worker (Package 7b / Q72): weathered civilian work-gear silhouette with subtle temple implant pip
        let spec = crate::creatures_vis::human_worker_visual_spec();
        let h_scale = (spec.height_m / 1.78).clamp(0.85, 1.15);
        for side in [-1.0f32, 1.0] {
            mb.bx(base + vec3(side * 0.16 * h_scale, 0.42 * h_scale, 0.0), vec3(0.18 * h_scale, 0.80 * h_scale, 0.18 * h_scale), yaw, apply(Color::new(0.26, 0.28, 0.31, 1.0)), 1.08);
        }
        mb.bx(base + vec3(0.0, 1.06 * h_scale, 0.0), vec3(0.50 * h_scale, 0.62 * h_scale, 0.28 * h_scale), yaw, apply(body), 1.15);
        mb.bx(base + vec3(0.0, 1.54 * h_scale, 0.0), vec3(0.28 * h_scale, 0.30 * h_scale, 0.28 * h_scale), yaw, apply(accent), 1.22);
        for side in [-1.0f32, 1.0] {
            mb.bx(base + vec3(side * 0.34 * h_scale, 1.04 * h_scale, 0.04), vec3(0.13 * h_scale, 0.56 * h_scale, 0.13 * h_scale), yaw, apply(body), 1.10);
        }
        let pip = Color::new(spec.emissive_rgb[0], spec.emissive_rgb[1], spec.emissive_rgb[2], 1.0);
        mb.bx(base + vec3(0.15 * h_scale, 1.58 * h_scale, 0.08 * h_scale), vec3(0.04, 0.04, 0.04), yaw, pip, 2.0);
        return;
    }
    if !b.underwater && u.alien_kind == 10 {
        // Cinder: wild glowing molten stone cube with zero Registrar hardware
        let roll_yaw = yaw + if !u.path.is_empty() { u.anim_phase * 1.5 } else { 0.0 };
        let pulse = (b.time * 5.0 + u.anim_phase).sin() * 0.15 + 0.85;
        let core = Color::new(1.0, 0.48 * pulse, 0.10, 1.0);
        mb.bx(base + vec3(0.0, 0.46 * s, 0.0), vec3(0.78 * s, 0.78 * s, 0.78 * s), roll_yaw, apply(body), 1.15);
        mb.bx(base + vec3(0.0, 0.46 * s, 0.0), vec3(0.84 * s, 0.26 * s, 0.84 * s), roll_yaw, core, 2.3);
        mb.bx(base + vec3(0.0, 0.46 * s, 0.0), vec3(0.28 * s, 0.84 * s, 0.84 * s), roll_yaw, core, 2.3);
    } else if ak.melee > 25 {
        // low quadruped / crawler (Maul, Brooder, Gorger, Bell, Silt, Wreath)
        mb.bx(base + vec3(0.0, 0.42 * s, 0.0), vec3(1.15 * s, 0.55 * s, 0.55 * s), yaw, apply(body), 1.2);
        mb.bx(base + vec3(0.0, 0.58 * s, 0.48 * s), vec3(0.45 * s, 0.40 * s, 0.40 * s), yaw, apply(accent), 1.3);
        for side in [-1.0f32, 1.0] {
            for f in [-1.0f32, 1.0] {
                mb.bx(base + vec3(side * 0.50 * s, 0.28 * s, f * 0.30 * s), vec3(0.14 * s, 0.55 * s, 0.14 * s), yaw, apply(Color { r: body.r * 0.7, g: body.g * 0.7, b: body.b * 0.7, a: 1.0 }), 1.0);
            }
        }
        // talons
        for side in [-1.0f32, 1.0] {
            mb.bx(base + vec3(side * 0.30 * s, 0.45 * s, 0.62 * s), vec3(0.08 * s, 0.08 * s, 0.40 * s), yaw, apply(accent), 1.2);
        }
        if !b.underwater && u.alien_kind == 3 {
            // Maul molten belly seam + dorsal Registrar control spike (when intact)
            mb.bx(base + vec3(0.0, 0.46 * s, -0.05 * s), vec3(0.32 * s, 0.58 * s, 0.46 * s), yaw, Color::new(0.95, 0.42, 0.10, 1.0), 2.0);
            if u.status.spike_intact {
                mb.mat = gfx::mat::METAL;
                mb.bx(base + vec3(0.0, 0.92 * s, -0.10 * s), vec3(0.16 * s, 0.56 * s, 0.16 * s), yaw, apply(Color::new(0.08, 0.08, 0.10, 1.0)), 1.25);
                mb.bx(base + vec3(0.0, 1.16 * s, -0.10 * s), vec3(0.20 * s, 0.08 * s, 0.20 * s), yaw, Color::new(0.82, 0.30, 1.0, 1.0), 2.4);
                mb.mat = gfx::mat::SKIN;
            }
        }
    } else if float && (ak.name == "Lathe" || ak.name == "Lamp") {
        mb.bx(base + vec3(0.0, 0.55 * s, 0.0), vec3(1.65 * s, 0.22 * s, 1.65 * s), yaw, apply(body), 1.15);
        mb.bx(base + vec3(0.0, 0.72 * s, 0.0), vec3(0.95 * s, 0.45 * s, 0.95 * s), yaw, apply(Color { r: body.r * 1.15, g: body.g * 1.15, b: body.b * 1.15, a: 1.0 }), 1.3);
        mb.bx(base + vec3(0.0, 0.72 * s, 0.55 * s), vec3(0.22 * s, 0.16 * s, 0.18 * s), yaw, apply(accent), 1.4);
    } else {
        // humanoid
        for side in [-1.0f32, 1.0] {
            mb.bx(base + vec3(side * 0.20 * s, 0.38 * s, 0.0), vec3(0.20 * s, 0.72 * s, 0.20 * s), yaw, apply(Color { r: body.r * 0.78, g: body.g * 0.78, b: body.b * 0.78, a: 1.0 }), 1.1);
        }
        mb.bx(base + vec3(0.0, 1.00 * s, 0.0), vec3(0.60 * s, 0.66 * s, 0.36 * s), yaw, apply(body), 1.18);
        mb.bx(base + vec3(0.0, 1.30 * s, 0.02), vec3(0.42 * s, 0.20 * s, 0.30 * s), yaw, apply(accent), 1.25);
        mb.bx(base + vec3(0.0, 1.52 * s, 0.0), vec3(0.38 * s, 0.36 * s, 0.32 * s), yaw, apply(accent), 1.3);
        for side in [-1.0f32, 1.0] {
            mb.bx(base + vec3(side * 0.42 * s, 1.10 * s, 0.10), vec3(0.14 * s, 0.60 * s, 0.14 * s), yaw, apply(body), 1.1);
        }
        // alien weapon
        mb.bx(base + vec3(0.24 * s, 1.08 * s, 0.36 * s), vec3(0.10 * s, 0.12 * s, 0.58 * s), yaw, apply(Color::new(0.3, 0.4, 0.35, 1.0)), 1.2);
        // eyes
        for side in [-1.0f32, 1.0] {
            mb.bx(base + vec3(side * 0.09 * s, 1.54 * s, 0.16 * s), vec3(0.08 * s, 0.07 * s, 0.03 * s), yaw, Color::new(0.9, 0.95, 0.4, 1.0), 1.5);
        }
    }
}

/// Tracers and blast streaks: drawn in the glowing overlay pass.
pub(super) fn draw_effects_3d(b: &Battle) {
    for e in &b.effects {
        match e {
            Effect::Tracer { a, b: bb, color, t, life } => {
                let f = (t / life).min(1.0);
                let a2 = *a;
                let b2 = *a + (*bb - *a) * f;
                draw_line_3d(a2, b2, Color { a: (1.0 - f) * 0.9, ..*color });
                for off in [vec3(0.02, 0.0, 0.0), vec3(-0.02, 0.0, 0.0), vec3(0.0, 0.02, 0.0)] {
                    draw_line_3d(a2 + off, b2 + off, Color { a: (1.0 - f) * 0.35, ..*color });
                }
            }
            Effect::Explosion { p, t, life, radius } => {
                let f = (t / life).min(1.0);
                let rr = radius * (0.2 + f * 1.1);
                for i in 0..10 {
                    let ang = i as f32 / 10.0 * std::f32::consts::TAU;
                    let rr2 = rr * (0.5 + 0.5 * i as f32 / 10.0);
                    let pp = *p + vec3(ang.cos() * rr2, 0.2 + f * 1.2, ang.sin() * rr2);
                    draw_line_3d(*p + vec3(0.0, 0.2, 0.0), pp, Color { r: 1.0, g: 0.5, b: 0.15, a: 1.0 - f });
                }
            }
            _ => {}
        }
    }
}

pub(super) fn draw_effects(b: &Battle, cam: &Camera3D, ui: &Ui) {
    for e in &b.effects {
        match e {
            Effect::Tracer { a, b: bb, color, t, life } => {
                let f = (t / life).min(1.0);
                let a2 = *a;
                let b2 = *a + (*bb - *a) * f.min(1.0);
                let _ = a2;
                if let Some(p) = project(cam, b2) { glow(p.x, p.y, 12.0, *color, (1.0 - f) * 0.6); }
            }
            Effect::Explosion { p, t, life, radius } => {
                let f = (t / life).min(1.0);
                let rr = radius * (0.2 + f * 1.1);
                if let Some(sp) = project(cam, *p) {
                    let s = (rr / (1.0 + (sp - vec2(screen_width() * 0.5, screen_height() * 0.5)).length() / 200.0)) * 60.0;
                    glow(sp.x, sp.y, s * 1.6, Color::new(1.0, 0.55, 0.15, 1.0), (1.0 - f) * 1.4);
                    draw_circle(sp.x, sp.y, s * 0.6 * (1.0 - f), Color { r: 1.0, g: 0.9, b: 0.6, a: (1.0 - f) * 0.8 });
                }
            }
            Effect::Flash { p, t, life, color, size } => {
                let f = (t / life).min(1.0);
                if let Some(sp) = project(cam, *p) { glow(sp.x, sp.y, size * 40.0, *color, (1.0 - f) * 1.2); }
            }
            Effect::Text { p, text, color, t, life } => {
                let f = (t / life).min(1.0);
                if let Some(sp) = project(cam, *p) {
                    ui.bcenter(sp.x, sp.y - f * 30.0, 13.0, Color { a: 1.0 - f, ..*color }, text);
                }
            }
            Effect::Debris { p, color, t, life, .. } => {
                let f = (t / life).min(1.0);
                if let Some(sp) = project(cam, *p) {
                    let sz = (4.0 * (1.0 - f * 0.4)).max(1.0);
                    draw_rectangle(sp.x - sz * 0.5, sp.y - sz * 0.5, sz, sz, Color { a: 1.0 - f * 0.5, ..*color });
                }
            }
        }
    }
}

pub(super) fn draw_unit_overlays(g: &mut Game, b: &Battle, cam: &Camera3D) {
    let ui = &g.ui;
    let (mx, my) = mouse_position();
    for (i, u) in b.units.iter().enumerate() {
        if !u.draw_alive() || u.status.buried { continue; }
        let (ux, uy) = u.draw_xy();
        let tx = ux.round() as i32; let ty = uy.round() as i32;
        let t = tile_at(b, tx, ty);
        if !t.visible && u.side != Side::Player { continue; }
        let p = world_pos(ux, uy, t.h) + vec3(0.0, 2.0 * if u.is_alien_species() { 1.15 } else { 1.0 }, 0.0);
        if let Some(sp) = project(cam, p) {
            let w = 44.0;
            let frac = (u.hp as f32 / u.max_hp.max(1) as f32).clamp(0.0, 1.0);
            let col = match u.side {
                Side::Player => ui::GREEN,
                Side::Wild => AMBER,
                Side::Civilian => CYAN,
                Side::Alien => ui::RED,
            };
            draw_rectangle(sp.x - w * 0.5, sp.y - 8.0, w, 4.0, Color { a: 0.7, ..BLACK });
            draw_rectangle(sp.x - w * 0.5, sp.y - 8.0, w * frac, 4.0, col);
            draw_rectangle_lines(sp.x - w * 0.5, sp.y - 8.0, w, 4.0, 1.0, Color { a: 0.4, ..col });
            let d = vec2(sp.x, sp.y).distance(vec2(mx, my));
            if d < 30.0 && u.is_player_hostile() {
                let chance = if b.selected < b.units.len() {
                    let o = b.shot_odds(&g.data, b.selected, i, b.mode);
                    // A blocked line is never rolled, so no number is shown.
                    if o.blocked { "NO LINE".to_string() } else { odds_text_for_weapon(o.percent, b.mode, &g.data.weapons[b.units[b.selected].weapon]) }
                } else { "0%".to_string() };
                let label = format!("{}  {}  HP {}", u.name, chance, u.hp);
                let tw = ui.width(11.0, &label) + 14.0;
                draw_rectangle(sp.x - tw * 0.5, sp.y - 28.0, tw, 17.0, Color { a: 0.85, ..BG });
                ui.center(sp.x, sp.y - 16.0, 11.0, AMBER, &label);
            }
            if i == b.selected && u.side == Side::Player {
                ui.center(sp.x, sp.y - 26.0, 9.0, CYAN, &u.name);
            }
        }
    }
}

/// Surface atmosphere: warm late-afternoon sun, volumetric shafts and
/// drifting dust. This sits over the 3-D mesh so the battlefield reads as a
/// place rather than a board.
pub(super) fn draw_underwater_fx(b: &Battle, cam: &Camera3D) {
    if !b.underwater { return; }
    let w = screen_width(); let h = screen_height();

    // 1. Thermocline / halocline optical distortion bands (shimmering refraction ribbons)
    for i in 0..12 {
        let fi = i as f32;
        let y0 = (fi * 92.0 + b.time * 6.0).rem_euclid(h + 80.0) - 40.0;
        let band_h = 32.0 + (fi * 2.1).sin().abs() * 24.0;
        let alpha = 0.015 + 0.010 * (fi * 1.7 + b.time * 0.9).sin().abs();
        draw_rectangle(0.0, y0, w, band_h, Color::new(0.08, 0.45, 0.55, alpha));
    }

    // 2. Slow caustic bands, like sunlight bent through surface waves
    for i in 0..20 {
        let fi = i as f32;
        let y0 = (fi * 55.0 + b.time * 11.0).rem_euclid(h + 120.0) - 60.0;
        let amp = 12.0 + (fi * 2.7).sin() * 6.0;
        let alpha = 0.024 + 0.014 * (fi * 1.9 + b.time * 0.8).sin().abs();
        let mut prev = vec2(0.0, y0);
        let mut x = 0.0;
        while x < w {
            let yy = y0 + (x * 0.018 + b.time * 0.75 + fi).sin() * amp;
            let p = vec2(x, yy);
            if x > 0.0 { draw_line(prev.x, prev.y, p.x, p.y, 1.4, Color { r: 0.35, g: 0.92, b: 0.98, a: alpha }); }
            prev = p; x += 24.0;
        }
    }

    // 3. Ascending atmospheric bubbles with organic wobble and refraction highlights
    for i in 0..65 {
        let seed = i as f32 * 17.31;
        let rise_speed = 42.0 + (i % 7) as f32 * 14.0;
        let progress = (b.time * rise_speed + seed * 83.0).rem_euclid(h + 100.0);
        let y = (h + 50.0) - progress;
        let wobble = (b.time * 3.8 + seed * 23.1).sin() * (6.0 + (i % 5) as f32 * 3.0);
        let x = (((seed * 73.7).fract()) * w + wobble).rem_euclid(w);
        let r = 2.2 + (i % 6) as f32 * 1.4;

        // Outer refraction membrane
        draw_circle(x, y, r + 0.8, Color::new(0.25, 0.80, 0.95, 0.12));
        // Translucent bubble body
        draw_circle(x, y, r, Color::new(0.15, 0.65, 0.85, 0.28));
        // Top-left specular glint / caustic glint
        draw_circle(x - r * 0.32, y - r * 0.32, (r * 0.36).max(0.7), Color::new(0.92, 0.98, 1.0, 0.75));
        // Bottom rim caustics bounce
        draw_circle(x + r * 0.25, y + r * 0.25, (r * 0.22).max(0.5), Color::new(0.35, 0.92, 1.0, 0.35));
    }

    // 4. Diver respiration bubble streams from living player units
    for u in &b.units {
        if u.is_hearth_soldier() && u.draw_alive() {
            let (ux, uy) = u.draw_xy();
            let th = tile_at(b, ux.round() as i32, uy.round() as i32).h;
            let breath_p = world_pos(ux, uy, th) + vec3(0.0, 1.3 * SOLDIER_SCALE, 0.0);
            if let Some(sp) = project(cam, breath_p) {
                let phase = (b.time * 0.85 + u.x * 3.1).fract();
                if phase < 0.55 {
                    for bi in 0..4 {
                        let bif = bi as f32;
                        let by = sp.y - phase * 80.0 - bif * 10.0;
                        let bx = sp.x + (b.time * 6.5 + bif * 2.2).sin() * 6.0;
                        let br = 1.8 + bif * 0.45;
                        draw_circle(bx, by, br + 0.8, Color::new(0.25, 0.85, 0.95, 0.18));
                        draw_circle(bx, by, br, Color::new(0.80, 0.96, 1.0, 0.60));
                        draw_circle(bx - br * 0.3, by - br * 0.3, (br * 0.35).max(0.6), Color::new(1.0, 1.0, 1.0, 0.85));
                    }
                }
            }
        }
    }

    // 5. Hydrothermal vent bubble plumes (concentrated rising micro-bubble columns)
    for vent_idx in 0..3 {
        let vent_x = match vent_idx { 0 => w * 0.22, 1 => w * 0.58, _ => w * 0.84 };
        for k in 0..14 {
            let kf = k as f32;
            let v_speed = 70.0 + kf * 8.0;
            let vy = (h + 20.0) - (b.time * v_speed + kf * 37.0).rem_euclid(h + 40.0);
            let vx = vent_x + (b.time * 5.0 + kf * 13.0).sin() * (4.0 + kf * 0.8);
            let vr = 1.2 + (k % 3) as f32 * 0.8;
            draw_circle(vx, vy, vr + 0.5, Color::new(0.3, 0.9, 0.95, 0.18));
            draw_circle(vx, vy, vr, Color::new(0.85, 0.98, 1.0, 0.60));
        }
    }

    // 6. Drifting bioluminescent marine snow and abyssal plankton
    for i in 0..120 {
        let seed = i as f32 * 13.7;
        let x = (seed.sin() * 0.5 + 0.5) * w + (b.time * 5.0 * (i % 3 + 1) as f32) % w;
        let y = ((seed.cos() * 0.5 + 0.5) + b.time * 0.018 * (i % 4 + 1) as f32) % 1.0 * h;
        let r = 0.7 + (i % 4) as f32 * 0.40;
        let pulse = 0.5 + 0.5 * (b.time * 2.5 + seed).sin();
        let glow_alpha = 0.04 + 0.03 * pulse;
        let core_alpha = 0.22 + 0.18 * pulse;
        draw_circle(x % w, y, r + 1.6, Color { r: 0.35, g: 0.85, b: 0.95, a: glow_alpha });
        draw_circle(x % w, y, r, Color { r: 0.75, g: 0.95, b: 1.0, a: core_alpha });
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wave_51_mb_max_vertex_budget_and_auto_flush() {
        const {
            assert!(MB_MAX <= 60_000);
            assert!(MB_MAX < u16::MAX as usize);
        }
        let mut mb = MB::new();
        // Stress test: player craft, enemy craft, civilian vehicles, regional props, soldier gear & ordnance.
        for _ in 0..160 {
            for cb in crate::craft_and_lunar_scene::build_player_craft_mesh(crate::data::CraftType::Heron, 1.0, 0.5).into_iter().take(6) {
                mb.bx(vec3(cb.offset[0], cb.offset[1], cb.offset[2]), vec3(cb.size[0], cb.size[1], cb.size[2]), cb.yaw, Color::new(cb.color[0], cb.color[1], cb.color[2], 1.0), 1.0);
            }
            for eb in crate::craft_and_lunar_scene::build_enemy_craft_mesh(crate::UfoKind::Taproot, crate::craft_and_lunar_scene::CraftHullState::Landed, 1.0).into_iter().take(6) {
                mb.bx(vec3(eb.offset[0], eb.offset[1], eb.offset[2]), vec3(eb.size[0], eb.size[1], eb.size[2]), eb.yaw, Color::new(eb.color[0], eb.color[1], eb.color[2], 1.0), 1.0);
            }
            for wb in crate::gear_and_base_visuals::build_weapon_mesh("Lattice Rifle").into_iter().take(6) {
                mb.bx(vec3(wb.offset[0], wb.offset[1], wb.offset[2]), vec3(wb.size[0], wb.size[1], wb.size[2]), wb.yaw, Color::new(wb.color[0], wb.color[1], wb.color[2], 1.0), 1.0);
            }
            for gb in crate::gear_and_base_visuals::build_material_or_ordnance_mesh("TRIP MINE") {
                mb.bx(vec3(gb.offset[0], gb.offset[1], gb.offset[2]), vec3(gb.size[0], gb.size[1], gb.size[2]), gb.yaw, Color::new(gb.color[0], gb.color[1], gb.color[2], 1.0), 1.0);
            }
        }
        let meshes = mb.finish();
        assert!(!meshes.lit.is_empty());
        for m in meshes.lit.iter().chain(meshes.over.iter()).chain(meshes.glow.iter()) {
            assert!(m.vertices.len() <= MB_MAX, "mesh exceeded MB_MAX: {}", m.vertices.len());
            assert!(m.vertices.len() <= u16::MAX as usize, "mesh exceeded u16::MAX: {}", m.vertices.len());
            assert!(m.indices.len() % 3 == 0);
        }
    }
}
