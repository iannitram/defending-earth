use defending_earth::gfx::Geo;
use defending_earth::model::{DemModel, DemVertices, DEM_MAX_BONES, DEM_MAX_VERTS};
use macroquad::prelude::{Color, Vec3};
use serde_json::Value;
use std::path::PathBuf;

const SCALE_SHEET_JSON: &str = include_str!("../source_assets/scale/scale_sheet.json");

const EXPECTED_UNITS: &[(&str, f32)] = &[
    ("regent", 0.35),
    ("tender", 0.35),
    ("lash", 1.60),
    ("gorger", 0.35),
    ("kite", 0.35),
    ("bloat", 0.35),
    ("maul", 0.35),
    ("cinder", 0.35),
    ("taker", 0.20),
    ("builder", 0.35),
    ("soldier", 0.35),
];

fn dem_asset_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("DE_DEM_ASSET_DIR") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir);
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("dem_models")
}

fn assert_finite_geo(unit: &str, label: &str, lit: &Geo, glow: &Geo) {
    assert!(
        !lit.v.is_empty() || !glow.v.is_empty(),
        "{unit} ({label}): emit_to_geo produced zero vertices"
    );
    for (idx, v) in lit.v.iter().chain(glow.v.iter()).enumerate() {
        assert!(
            v.position.x.is_finite() && v.position.y.is_finite() && v.position.z.is_finite(),
            "{unit} ({label}): vertex {idx} has non-finite position {:?}",
            v.position
        );
    }
}

#[test]
fn dem_assets_smoke() {
    let dir = dem_asset_dir();
    let require_all = std::env::var("DE_DEM_REQUIRE_ALL")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);

    if !dir.is_dir() {
        if require_all {
            panic!("DE_DEM_REQUIRE_ALL is set but DEM directory does not exist: {}", dir.display());
        }
        eprintln!(
            "dem_assets_smoke: skipping (directory not present: {}; set DE_DEM_ASSET_DIR to validate)",
            dir.display()
        );
        return;
    }

    let present_count = EXPECTED_UNITS
        .iter()
        .filter(|(name, _)| dir.join(format!("{name}.dem")).is_file())
        .count();

    if present_count == 0 {
        if require_all {
            panic!("DE_DEM_REQUIRE_ALL is set but no expected .dem files found in {}", dir.display());
        }
        eprintln!(
            "dem_assets_smoke: skipping (no .dem assets found in {})",
            dir.display()
        );
        return;
    }

    let sheet: Value =
        serde_json::from_str(SCALE_SHEET_JSON).expect("scale_sheet.json must be valid JSON");
    let things = sheet["things"]
        .as_object()
        .expect("scale_sheet.json must contain a 'things' object");

    let mut validated = 0usize;
    for &(unit, max_overhang_m) in EXPECTED_UNITS {
        let path = dir.join(format!("{unit}.dem"));
        if !path.is_file() {
            if require_all {
                panic!("missing required DEM asset: {}", path.display());
            }
            eprintln!("dem_assets_smoke: skipping absent unit {unit} ({})", path.display());
            continue;
        }

        let bytes = std::fs::read(&path)
            .unwrap_or_else(|e| panic!("failed reading {}: {e}", path.display()));
        let model = DemModel::from_bytes(&bytes)
            .unwrap_or_else(|e| panic!("{unit}: DemModel::from_bytes failed: {e:?}"));

        assert!(
            model.vertices.is_skinned(),
            "{unit}: expected skinned DEM1 model"
        );
        let vert_len = match &model.vertices {
            DemVertices::Skinned(v) => v.len(),
            DemVertices::Static(_) => unreachable!(),
        };
        assert!(
            vert_len > 0 && vert_len <= DEM_MAX_VERTS,
            "{unit}: invalid vertex count {vert_len}"
        );
        assert!(
            model.bones.len() >= 4 && model.bones.len() <= DEM_MAX_BONES,
            "{unit}: bone count {} out of expected 4..={DEM_MAX_BONES}",
            model.bones.len()
        );
        assert!(
            model.clips.len() >= 5,
            "{unit}: expected at least 5 animation clips, found {}",
            model.clips.len()
        );

        model
            .validate_skinning_weights()
            .unwrap_or_else(|e| panic!("{unit}: validate_skinning_weights failed: {e}"));
        model
            .validate_two_metre_footprint(max_overhang_m)
            .unwrap_or_else(|e| {
                panic!("{unit}: validate_two_metre_footprint({max_overhang_m}) failed: {e}")
            });

        if let Some(expected_fp) = things.get(unit).and_then(|t| t["footprint"].as_array()) {
            let fp0 = expected_fp[0].as_u64().unwrap_or(0) as u8;
            let fp1 = expected_fp[1].as_u64().unwrap_or(0) as u8;
            assert_eq!(
                model.footprint,
                [fp0, fp1],
                "{unit}: DEM footprint {:?} does not match scale_sheet.json [{fp0}, {fp1}]",
                model.footprint
            );
        }

        for &(label, t) in &[("t=0.0", 0.0_f32), ("t=0.35", 0.35_f32)] {
            let palette = model.evaluate_clip_palette(0, t, true);
            assert_eq!(
                palette.len(),
                model.bones.len(),
                "{unit} ({label}): pose palette length mismatch"
            );
            let mut lit = Geo::new();
            let mut glow = Geo::new();
            let emitted = model
                .emit_to_geo(
                    false,
                    Vec3::ZERO,
                    0.0,
                    1.0,
                    Color::from_rgba(255, 255, 255, 255),
                    Some(&palette),
                    &mut lit,
                    &mut glow,
                )
                .unwrap_or_else(|e| panic!("{unit} ({label}): emit_to_geo failed: {e:?}"));
            assert!(emitted > 0, "{unit} ({label}): emitted 0 triangles");
            assert_finite_geo(unit, label, &lit, &glow);
        }

        validated += 1;
    }

    assert!(validated > 0, "expected at least one validated .dem asset");
    eprintln!("dem_assets_smoke: validated {validated}/{} DEM assets", EXPECTED_UNITS.len());
}
