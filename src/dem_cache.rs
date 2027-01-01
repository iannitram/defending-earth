//! Wave 24 — Live `DEM1` v1 runtime model cache, `24 Hz` skinning, LOD selection,
//! and tactical presentation header / overlay fixes.

use macroquad::models::Vertex;
use macroquad::prelude::{Color, Vec2, Vec3, Vec4};

use crate::data::Date;
use crate::gfx::mat;
use crate::model::{DemModel, DemVertices, DEM_MAX_VERTS};

/// Disables the legacy CRT vignette and scanline pass over the 3D tactical lens.
pub const APPLY_LEGACY_TACTICAL_CRT_OVERLAY: bool = false;

/// Distance threshold in metres above which units switch from `LOD0` to `LOD1`.
pub const LOD1_DISTANCE_M: f32 = 38.0;

/// Emissive gain threshold (`u16`, fixed-point 1/256 where 256 == 1.0x and 384 == 1.5x)
/// above which a triangle routes to the glow batch.
pub const EMISSIVE_GAIN_THRESHOLD: u16 = 384;

const CREATURE_SLOTS: usize = 12;

/// Maps an active surface creature kind (or `11` for the human worker) to its `.dem` slug.
pub fn unit_slug_for_kind(kind: usize) -> Option<&'static str> {
    match kind {
        0 => Some("tender"),
        1 => Some("kite"),
        2 => Some("lash"),
        3 => Some("maul"),
        4 => Some("regent"),
        5 => Some("taker"),
        6 => Some("builder"),
        7 => Some("gorger"),
        9 => Some("bloat"),
        10 => Some("cinder"),
        11 => Some("soldier"),
        _ => None,
    }
}

/// Ordered search paths for a unit `.dem` asset slug.
pub fn unit_search_paths(slug: &str) -> [String; 3] {
    if slug == "soldier" {
        [
            "assets/models/soldier.dem".to_string(),
            "assets/soldiers/soldier.dem".to_string(),
            "source_assets/blender/soldier/body_kit/soldier.dem".to_string(),
        ]
    } else {
        [
            format!("assets/models/{slug}.dem"),
            format!("assets/creatures/{slug}.dem"),
            format!("source_assets/blender/creatures/{slug}/{slug}.dem"),
        ]
    }
}

/// Lazy-loaded cache of `DEM1` models.
/// Missing assets are cached as `Some(None)` so fresh CI clones never re-hit `std::fs` per frame.
pub struct DemModelCache {
    soldier: Option<Option<DemModel>>,
    creatures: [Option<Option<DemModel>>; CREATURE_SLOTS],
}

impl Default for DemModelCache {
    fn default() -> Self {
        Self::new()
    }
}

impl DemModelCache {
    pub fn new() -> Self {
        Self {
            soldier: None,
            creatures: [
                None, None, None, None, None, None, None, None, None, None, None, None,
            ],
        }
    }

    pub fn load_from_paths(paths: &[String]) -> Option<DemModel> {
        for path in paths {
            let Ok(bytes) = std::fs::read(path) else {
                continue;
            };
            if let Ok(model) = DemModel::from_bytes(&bytes) {
                return Some(model);
            }
        }
        None
    }

    pub fn soldier(&mut self) -> Option<&DemModel> {
        if self.soldier.is_none() {
            let paths = unit_search_paths("soldier");
            self.soldier = Some(Self::load_from_paths(&paths));
        }
        self.soldier.as_ref().and_then(|entry| entry.as_ref())
    }

    pub fn creature(&mut self, kind: usize) -> Option<&DemModel> {
        if kind >= CREATURE_SLOTS {
            return None;
        }
        if kind == 11 {
            return self.soldier();
        }
        if self.creatures[kind].is_none() {
            let loaded = unit_slug_for_kind(kind).and_then(|slug| {
                let paths = unit_search_paths(slug);
                Self::load_from_paths(&paths)
            });
            self.creatures[kind] = Some(loaded);
        }
        self.creatures[kind].as_ref().and_then(|entry| entry.as_ref())
    }

    pub fn is_attempt_cached(&self, kind: usize) -> bool {
        if kind == 11 {
            return self.soldier.is_some();
        }
        self.creatures.get(kind).is_some_and(Option::is_some)
    }

    pub fn insert_cached(&mut self, kind: Option<usize>, model: Option<DemModel>) {
        match kind {
            None | Some(11) => self.soldier = Some(model),
            Some(k) if k < CREATURE_SLOTS => self.creatures[k] = Some(model),
            Some(_) => {}
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitAnimQuery {
    pub is_soldier_rig: bool,
    pub moving: bool,
    pub kneeling: bool,
    pub attacking: bool,
    pub hurt: bool,
    pub dead: bool,
}

pub fn select_dem_clip(q: UnitAnimQuery) -> (&'static str, bool) {
    if q.dead {
        ("death", false)
    } else if q.hurt {
        ("hit", false)
    } else if q.attacking {
        if q.is_soldier_rig {
            ("aim", true)
        } else {
            ("attack", false)
        }
    } else if q.moving {
        if q.is_soldier_rig {
            ("run", true)
        } else {
            ("move", true)
        }
    } else if q.kneeling && q.is_soldier_rig {
        ("kneel", true)
    } else {
        ("idle", true)
    }
}

pub fn select_dem_lod(cam_distance_m: f32, shadow_pass: bool, model: &DemModel) -> usize {
    if (shadow_pass || cam_distance_m > LOD1_DISTANCE_M) && model.lod1.index_count > 0 {
        1
    } else {
        0
    }
}

#[derive(Clone, Debug, Default)]
pub struct DemTransformedBatch {
    pub lit_verts: Vec<Vertex>,
    pub lit_indices: Vec<u16>,
    pub glow_verts: Vec<Vertex>,
    pub glow_indices: Vec<u16>,
}

pub fn transform_pos_yaw_translate(pos: [f32; 3], yaw_rad: f32, origin: Vec3) -> Vec3 {
    let (s, c) = yaw_rad.sin_cos();
    Vec3::new(
        pos[0] * c + pos[2] * s + origin.x,
        pos[1] + origin.y,
        -pos[0] * s + pos[2] * c + origin.z,
    )
}

pub fn transform_normal_yaw(nrm: [f32; 3], yaw_rad: f32) -> Vec3 {
    let (s, c) = yaw_rad.sin_cos();
    let v = Vec3::new(nrm[0] * c + nrm[2] * s, nrm[1], -nrm[0] * s + nrm[2] * c);
    if v.length_squared() > 1e-8 {
        v.normalize()
    } else {
        Vec3::Y
    }
}

fn unpack_normal_i8(n: [i8; 4]) -> [f32; 3] {
    let v = Vec3::new(
        (n[0] as f32) / 127.0,
        (n[1] as f32) / 127.0,
        (n[2] as f32) / 127.0,
    );
    if v.length_squared() > 1e-8 {
        let u = v.normalize();
        [u.x, u.y, u.z]
    } else {
        [0.0, 1.0, 0.0]
    }
}

pub fn skin_pos_and_normal_u8(
    pos: [f32; 3],
    nrm: [f32; 3],
    joints: [u8; 4],
    weights_u8: [u8; 4],
    palette: &[[[f32; 4]; 3]],
) -> ([f32; 3], [f32; 3]) {
    let mut out_p = [0.0_f32; 3];
    let mut out_n = [0.0_f32; 3];
    let mut w_sum = 0.0_f32;

    for i in 0..4 {
        let w = (weights_u8[i] as f32) / 255.0;
        if w <= 0.0 {
            continue;
        }
        let Some(m) = palette.get(joints[i] as usize) else {
            continue;
        };
        out_p[0] += w * (m[0][0] * pos[0] + m[0][1] * pos[1] + m[0][2] * pos[2] + m[0][3]);
        out_p[1] += w * (m[1][0] * pos[0] + m[1][1] * pos[1] + m[1][2] * pos[2] + m[1][3]);
        out_p[2] += w * (m[2][0] * pos[0] + m[2][1] * pos[1] + m[2][2] * pos[2] + m[2][3]);

        out_n[0] += w * (m[0][0] * nrm[0] + m[0][1] * nrm[1] + m[0][2] * nrm[2]);
        out_n[1] += w * (m[1][0] * nrm[0] + m[1][1] * nrm[1] + m[1][2] * nrm[2]);
        out_n[2] += w * (m[2][0] * nrm[0] + m[2][1] * nrm[1] + m[2][2] * nrm[2]);
        w_sum += w;
    }

    if w_sum <= 1e-6 {
        (pos, nrm)
    } else {
        let inv = 1.0 / w_sum;
        (
            [out_p[0] * inv, out_p[1] * inv, out_p[2] * inv],
            [out_n[0] * inv, out_n[1] * inv, out_n[2] * inv],
        )
    }
}

fn tint_rgba(color: [u8; 4], ao: u8, tint_mul: [f32; 3]) -> [u8; 4] {
    [
        (f32::from(color[0]) * tint_mul[0]).clamp(0.0, 255.0).round() as u8,
        (f32::from(color[1]) * tint_mul[1]).clamp(0.0, 255.0).round() as u8,
        (f32::from(color[2]) * tint_mul[2]).clamp(0.0, 255.0).round() as u8,
        ao,
    ]
}

fn is_emissive_tri(mats: [u8; 3], gains: [u16; 3]) -> bool {
    let emissive_id = mat::EMISSIVE.round() as u8;
    for i in 0..3 {
        if mats[i] == emissive_id || gains[i] >= EMISSIVE_GAIN_THRESHOLD {
            return true;
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
pub fn sample_transformed_dem_batch(
    model: &DemModel,
    clip_name: &str,
    time_sec: f32,
    looped: bool,
    lod: usize,
    world_origin: Vec3,
    yaw_rad: f32,
    tint_mul: [f32; 3],
) -> DemTransformedBatch {
    let mut batch = DemTransformedBatch::default();
    let clip_idx = model
        .clips
        .iter()
        .position(|c| c.name == clip_name)
        .unwrap_or(0);
    let palette = if model.bones.is_empty() || model.clips.is_empty() {
        Vec::new()
    } else {
        model.evaluate_clip_palette(clip_idx, time_sec, looped)
    };
    let submesh = if lod == 1 && model.lod1.index_count > 0 {
        &model.lod1
    } else {
        &model.lod0
    };

    let start = submesh.first_index as usize;
    let count = submesh.index_count as usize;
    let end = start.saturating_add(count).min(model.indices.len());
    if start >= end {
        return batch;
    }

    let dummy_v = Vertex {
        position: Vec3::ZERO,
        uv: Vec2::ZERO,
        color: [255, 255, 255, 255],
        normal: Vec4::ZERO,
    };

    for tri in model.indices[start..end].as_chunks::<3>().0 {
        if batch.lit_verts.len() + batch.glow_verts.len() + 3 > DEM_MAX_VERTS {
            break;
        }

        let mut verts = [dummy_v; 3];
        let mut mats = [0_u8; 3];
        let mut gains = [0_u16; 3];
        let mut valid = true;

        for (corner, &idx_u16) in tri.iter().enumerate() {
            let idx = idx_u16 as usize;
            let (raw_p, raw_n, uv_u16, col, ao, mat_id, gain) = match &model.vertices {
                DemVertices::Static(sv) => {
                    let Some(v) = sv.get(idx) else {
                        valid = false;
                        break;
                    };
                    (
                        v.pos,
                        unpack_normal_i8(v.normal_i8),
                        v.uv,
                        v.color_rgba,
                        v.ao,
                        v.mat,
                        v.emissive_gain_u16,
                    )
                }
                DemVertices::Skinned(sv) => {
                    let Some(v) = sv.get(idx) else {
                        valid = false;
                        break;
                    };
                    let base_n = unpack_normal_i8(v.base.normal_i8);
                    let (sp, sn) = if !palette.is_empty() {
                        skin_pos_and_normal_u8(v.base.pos, base_n, v.joints, v.weights, &palette)
                    } else {
                        (v.base.pos, base_n)
                    };
                    (
                        sp,
                        sn,
                        v.base.uv,
                        v.base.color_rgba,
                        v.base.ao,
                        v.base.mat,
                        v.base.emissive_gain_u16,
                    )
                }
            };

            let wp = transform_pos_yaw_translate(raw_p, yaw_rad, world_origin);
            let wn = transform_normal_yaw(raw_n, yaw_rad);
            let c_rgba = tint_rgba(col, ao, tint_mul);
            let uv = Vec2::new(
                (uv_u16[0] as f32) / 65535.0,
                (uv_u16[1] as f32) / 65535.0,
            );
            let _ = Color::from_rgba(c_rgba[0], c_rgba[1], c_rgba[2], c_rgba[3]);
            verts[corner] = Vertex {
                position: wp,
                uv,
                color: c_rgba,
                normal: Vec4::new(wn.x, wn.y, wn.z, f32::from(mat_id)),
            };
            mats[corner] = mat_id;
            gains[corner] = gain;
        }

        if !valid {
            continue;
        }

        if is_emissive_tri(mats, gains) {
            let base = batch.glow_verts.len() as u16;
            batch.glow_verts.extend_from_slice(&verts);
            batch.glow_indices.extend_from_slice(&[base, base + 1, base + 2]);
        } else {
            let base = batch.lit_verts.len() as u16;
            batch.lit_verts.extend_from_slice(&verts);
            batch.lit_indices.extend_from_slice(&[base, base + 1, base + 2]);
        }
    }

    batch
}

/// Formats the situation-globe header date, honoring `--clock` overrides via
/// `crate::sky::parse_clock` instead of freezing on `campaign_date`.
pub fn format_situation_header_date(
    campaign_date: Date,
    dbg_clock_override: Option<&str>,
) -> String {
    if let Some(raw) = dbg_clock_override {
        let trimmed = raw.trim();
        if let Some(moment) = crate::sky::parse_clock(trimmed) {
            return format!(
                "{:04}-{:02}-{:02} {}",
                moment.year,
                moment.month,
                moment.day,
                crate::sky::clock_text(moment.minute)
            );
        }
    }
    campaign_date.pretty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Month;
    use crate::model::{
        DemAnimClip, DemBone, DemLodSubmesh, DemSkinnedVertex, DemStaticVertex,
    };

    fn synthetic_skinned_model() -> DemModel {
        let base = DemStaticVertex {
            pos: [0.0, 1.0, 0.0],
            normal_i8: [0, 127, 0, 0],
            uv: [0, 0],
            ao: 240,
            mat: 1,
            tint_mask: 0,
            color_rgba: [200, 180, 160, 255],
            emissive_gain_u16: 0,
            reserved: 0,
        };
        let glow_v = DemStaticVertex {
            mat: 6,
            emissive_gain_u16: 512,
            ..base
        };
        DemModel {
            scale_id: "soldier".into(),
            footprint: [1, 1],
            aabb_min: [-0.4, 0.0, -0.4],
            aabb_max: [0.4, 1.8, 0.4],
            lod0: DemLodSubmesh {
                first_index: 0,
                index_count: 6,
            },
            lod1: DemLodSubmesh {
                first_index: 0,
                index_count: 3,
            },
            bones: vec![DemBone {
                parent: -1,
                rest_matrix: [
                    [1.0, 0.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0, 0.0],
                    [0.0, 0.0, 1.0, 0.0],
                ],
            }],
            vertices: DemVertices::Skinned(vec![
                DemSkinnedVertex {
                    base,
                    joints: [0, 0, 0, 0],
                    weights: [255, 0, 0, 0],
                },
                DemSkinnedVertex {
                    base: DemStaticVertex {
                        pos: [0.5, 1.0, 0.0],
                        ..base
                    },
                    joints: [0, 0, 0, 0],
                    weights: [255, 0, 0, 0],
                },
                DemSkinnedVertex {
                    base: DemStaticVertex {
                        pos: [0.0, 1.5, 0.0],
                        ..base
                    },
                    joints: [0, 0, 0, 0],
                    weights: [255, 0, 0, 0],
                },
                DemSkinnedVertex {
                    base: glow_v,
                    joints: [0, 0, 0, 0],
                    weights: [255, 0, 0, 0],
                },
            ]),
            indices: vec![0, 1, 2, 0, 1, 3],
            clips: vec![DemAnimClip {
                name: "idle".into(),
                frame_count: 1,
                bone_frames: vec![[
                    [1.0, 0.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0, 0.25],
                    [0.0, 0.0, 1.0, 0.0],
                ]],
            }],
        }
    }

    #[test]
    fn unit_slugs_cover_all_active_creatures_and_skip_reserved_trestle() {
        assert_eq!(unit_slug_for_kind(0), Some("tender"));
        assert_eq!(unit_slug_for_kind(5), Some("taker"));
        assert_eq!(unit_slug_for_kind(6), Some("builder"));
        assert_eq!(unit_slug_for_kind(8), None);
        assert_eq!(unit_slug_for_kind(11), Some("soldier"));
    }

    #[test]
    fn clip_selector_matches_baked_soldier_and_creature_clips() {
        assert_eq!(
            select_dem_clip(UnitAnimQuery {
                is_soldier_rig: true,
                moving: true,
                kneeling: false,
                attacking: false,
                hurt: false,
                dead: false,
            }),
            ("run", true)
        );
        assert_eq!(
            select_dem_clip(UnitAnimQuery {
                is_soldier_rig: false,
                moving: true,
                kneeling: false,
                attacking: false,
                hurt: false,
                dead: false,
            }),
            ("move", true)
        );
        assert_eq!(
            select_dem_clip(UnitAnimQuery {
                is_soldier_rig: true,
                moving: false,
                kneeling: true,
                attacking: false,
                hurt: false,
                dead: false,
            }),
            ("kneel", true)
        );
        assert_eq!(
            select_dem_clip(UnitAnimQuery {
                is_soldier_rig: false,
                moving: false,
                kneeling: false,
                attacking: false,
                hurt: false,
                dead: true,
            }),
            ("death", false)
        );
    }

    #[test]
    fn lod_selector_uses_lod1_for_far_and_shadow() {
        let m = synthetic_skinned_model();
        assert_eq!(select_dem_lod(20.0, false, &m), 0);
        assert_eq!(select_dem_lod(45.0, false, &m), 1);
        assert_eq!(select_dem_lod(12.0, true, &m), 1);
    }

    #[test]
    fn transformed_batch_skins_and_splits_lit_and_glow() {
        let m = synthetic_skinned_model();
        let batch = sample_transformed_dem_batch(
            &m,
            "idle",
            0.0,
            true,
            0,
            Vec3::new(4.0, 0.0, 6.0),
            0.0,
            [1.0, 1.0, 1.0],
        );
        assert_eq!(batch.lit_verts.len(), 3);
        assert_eq!(batch.glow_verts.len(), 3);
        assert!((batch.lit_verts[0].position.y - 1.25).abs() < 1e-4);
        assert!((batch.lit_verts[0].position.x - 4.0).abs() < 1e-4);
    }

    #[test]
    fn cache_remembers_missing_entries_without_panicking() {
        let mut cache = DemModelCache::new();
        cache.insert_cached(Some(8), None);
        assert!(cache.is_attempt_cached(8));
        assert!(cache.creature(8).is_none());
    }

    #[test]
    fn clock_override_updates_globe_header_date() {
        let campaign = Date {
            year: 2027,
            month: Month::Jan,
            day: 1,
            minute: 720,
        };
        let plain = format_situation_header_date(campaign, None);
        let overridden = format_situation_header_date(campaign, Some("2027-06-21 8am"));
        assert_ne!(plain, overridden);
        assert!(overridden.contains("2027-06-21"));
    }

    #[test]
    fn legacy_crt_overlay_is_disabled() {
        const { assert!(!APPLY_LEGACY_TACTICAL_CRT_OVERLAY); }
    }

    #[test]
    fn real_dem_assets_load_and_skin_when_built_on_disk() {
        let mut cache = DemModelCache::new();
        if let Some(soldier) = cache.soldier() {
            let b = sample_transformed_dem_batch(
                soldier,
                "idle",
                0.1,
                true,
                0,
                Vec3::ZERO,
                0.5,
                [1.0, 1.0, 1.0],
            );
            assert!(!b.lit_verts.is_empty());
            assert!(b.lit_verts.len() + b.glow_verts.len() <= DEM_MAX_VERTS);
        }
    }
}
