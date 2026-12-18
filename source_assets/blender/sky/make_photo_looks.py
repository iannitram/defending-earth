"""Measure overcast, storm and night sky states from the three CC0 Poly Haven
2k EXR sky photographs in source_assets/polyhaven/skies/, write raw spherical
measurements to source_assets/blender/sky/photo_states.json, and write the
three calibrated rows (overcast, storm, night) alongside the six untouched
clear rows in assets/sky/looks.txt.

Run:
    OPENCV_IO_ENABLE_OPENEXR=1 python3 source_assets/blender/sky/make_photo_looks.py
"""
import json
import math
import os

os.environ.setdefault("OPENCV_IO_ENABLE_OPENEXR", "1")
import cv2
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
SKIES_DIR = os.path.normpath(os.path.join(HERE, "../../polyhaven/skies"))
LOOKS_PATH = os.path.normpath(os.path.join(HERE, "../../../assets/sky/looks.txt"))
PHOTO_JSON_PATH = os.path.join(HERE, "photo_states.json")

# Reference geometry matching tactical/lighting.rs (`overcast_ground`: 45 deg up,
# neutral 0.15 ground albedo) and gfx.rs (`Light::project_sh` + `Light::level`).
REF_SUN_DIR = np.array([0.5, 0.7071, 0.5], dtype=np.float64)
REF_SUN_DIR = REF_SUN_DIR / np.linalg.norm(REF_SUN_DIR)
REF_GROUND = np.array([0.15, 0.15, 0.15], dtype=np.float64)
LUMA_WEIGHTS = np.array([0.2126, 0.7152, 0.0722], dtype=np.float64)

# Exact hand-set baselines from state_look_hand in src/gfx.rs:
HAND_OVERCAST = {
    "sun": np.array([1.0, 0.98, 0.95], dtype=np.float64) * 1.1,
    "zenith": np.array([0.80, 0.84, 0.90], dtype=np.float64) * 1.5,
    "horizon": np.array([0.70, 0.74, 0.80], dtype=np.float64) * 0.95,
    "glow": np.array([1.0, 1.0, 1.0], dtype=np.float64) * 0.15,
    "diffusion": 1.0,
}
HAND_NIGHT_FULL_MOON = {
    "sun": np.array([0.62, 0.72, 1.0], dtype=np.float64) * 0.056,
    "zenith": np.array([0.25, 0.32, 0.60], dtype=np.float64) * 0.008,
    "horizon": np.array([0.30, 0.34, 0.50], dtype=np.float64) * 0.009,
    "glow": np.zeros(3, dtype=np.float64),
    "diffusion": 0.1,
}

# Frozen clear-sky rows produced by make_looks.py (never altered by this script).
CLEAR_ORDER = ["dawn", "morning", "noon", "afternoon", "golden", "dusk"]


def sh_basis(dx, dy, dz):
    return np.array([
        0.282095,
        0.488603 * dy,
        0.488603 * dz,
        0.488603 * dx,
        1.092548 * dx * dy,
        1.092548 * dy * dz,
        0.315392 * (3.0 * dz * dz - 1.0),
        1.092548 * dx * dz,
        0.546274 * (dx * dx - dy * dy),
    ], dtype=np.float64)


def sky_radiance(d, sun_dir, look, ground):
    dx, dy, dz = d
    if dy >= 0.0:
        up = dy ** 0.45
        c = look["horizon"] * (1.0 - up) + look["zenith"] * up
        dh_len = math.hypot(dx, dz)
        dh = np.array([dx / dh_len, 0.0, dz / dh_len]) if dh_len > 0.0 else np.zeros(3)
        sh_len = math.hypot(sun_dir[0], sun_dir[2])
        sh = np.array([sun_dir[0] / sh_len, 0.0, sun_dir[2] / sh_len]) if sh_len > 0.0 else np.zeros(3)
        toward = max(float(np.dot(dh, sh)), 0.0)
        return c + look["glow"] * (toward ** 3) * ((1.0 - dy) ** 4)
    e_sun = look["sun"] * max(float(sun_dir[1]), 0.0) * (1.0 - look["diffusion"] * 0.6) * 0.75
    e_sky = (look["zenith"] + look["horizon"]) * 0.5 * math.pi
    return ground * (e_sun + e_sky) / math.pi


def light_level(look, sun_dir=REF_SUN_DIR, ground=REF_GROUND):
    """Exact replica of gfx::Light::project_sh() and gfx::Light::level()."""
    nt, np_ = 24, 48
    coeffs = np.zeros((9, 3), dtype=np.float64)
    for i in range(nt):
        ct = 1.0 - 2.0 * (i + 0.5) / nt
        st = math.sqrt(max(0.0, 1.0 - ct * ct))
        for j in range(np_):
            ph = (j + 0.5) / np_ * (2.0 * math.pi)
            d = (st * math.cos(ph), ct, st * math.sin(ph))
            rad = sky_radiance(d, sun_dir, look, ground)
            coeffs += sh_basis(*d)[:, None] * rad[None, :]
    w = 4.0 * math.pi / (nt * np_)
    lobe = np.array([1.0, 2.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0, 0.25, 0.25, 0.25, 0.25, 0.25])
    coeffs *= (w * lobe)[:, None]
    amb = coeffs[0] * 0.282095 + coeffs[1] * 0.488603
    lit = look["sun"] * max(float(sun_dir[1]), 0.0) + amb
    return float(np.dot(lit, LUMA_WEIGHTS))


def measure_exr(path):
    """Measure zenith, horizon, sunward horizon glow, flat upper-hemisphere
    irradiance, and directional sun/cloud-patch normal irradiance from an
    equirectangular linear EXR sky photograph (matching clear_states.json)."""
    bgr = cv2.imread(path, cv2.IMREAD_UNCHANGED)
    if bgr is None:
        raise FileNotFoundError(f"Could not read EXR: {path}")
    # OpenCV loads EXR channels in BGR(A) order; swap to RGB immediately.
    rgb = bgr[..., [2, 1, 0]].astype(np.float64)
    finite = bool(np.isfinite(rgb).all())
    if not finite:
        rgb = np.nan_to_num(rgb, nan=0.0, posinf=0.0, neginf=0.0)

    h, w, _ = rgb.shape
    el = (0.5 - (np.arange(h) + 0.5) / h) * math.pi
    az = ((np.arange(w) + 0.5) / w) * (2.0 * math.pi)
    el_deg = np.degrees(el)
    az_deg = np.degrees(az)
    d_omega = np.broadcast_to((np.cos(el)[:, None]) * (math.pi / h) * (2.0 * math.pi / w), (h, w))

    # Locate brightest point in upper hemisphere (above 2 deg horizon band).
    luma = rgb @ LUMA_WEIGHTS
    pr, pc = np.unravel_index(np.argmax(np.where((el_deg > 2.0)[:, None], luma, -1.0)), (h, w))
    peak_el = float(el[pr])
    peak_az = float(az[pc])

    # 1. Zenith: solid-angle mean over el >= 70 deg (identical to clear_states.json).
    m_zen = el_deg >= 70.0
    zenith = (rgb[m_zen] * d_omega[m_zen][..., None]).sum(axis=(0, 1)) / d_omega[m_zen].sum()

    # 2. Horizon (|daz| >= 90 deg) and sunward glow band (|daz| <= 30 deg) over el in [3, 11] deg.
    daz = np.abs(((az_deg - math.degrees(peak_az) + 180.0) % 360.0) - 180.0)
    m_hel = (el_deg >= 3.0) & (el_deg <= 11.0)
    m_away = daz >= 90.0
    m_glow = daz <= 30.0
    w_away = d_omega[np.ix_(m_hel, m_away)]
    w_glow = d_omega[np.ix_(m_hel, m_glow)]
    horizon = (rgb[np.ix_(m_hel, m_away)] * w_away[..., None]).sum(axis=(0, 1)) / w_away.sum()
    glow = (rgb[np.ix_(m_hel, m_glow)] * w_glow[..., None]).sum(axis=(0, 1)) / w_glow.sum()

    # 3. Upper-hemisphere flat-surface irradiance: integral_{el > 0} L * sin(el) * d_omega.
    m_up = np.broadcast_to((el > 0.0)[:, None], (h, w))
    sin_el = np.broadcast_to(np.sin(el)[:, None], (h, w))
    sky_irr_flat = (rgb[m_up] * (sin_el[m_up] * d_omega[m_up])[:, None]).sum(axis=0)

    # 4. Direct / bright-patch normal irradiance above the anti-sunward sky dome at each elevation.
    bg_row = rgb[:, m_away, :].mean(axis=1, keepdims=True)
    excess = np.maximum(rgb - bg_row, 0.0)
    dirs = np.stack([
        np.cos(el)[:, None] * np.cos(az)[None, :],
        np.sin(el)[:, None] * np.ones_like(az)[None, :],
        np.cos(el)[:, None] * np.sin(az)[None, :],
    ], axis=-1)
    svec = np.array([
        math.cos(peak_el) * math.cos(peak_az),
        math.sin(peak_el),
        math.cos(peak_el) * math.sin(peak_az),
    ])
    cos_ang = np.maximum((dirs * svec).sum(axis=-1), 0.0)
    sun_irr_normal = (excess[m_up] * (cos_ang[m_up] * d_omega[m_up])[:, None]).sum(axis=0)

    return {
        "file": os.path.basename(path),
        "el": round(math.degrees(peak_el), 4),
        "az": round(math.degrees(peak_az), 4),
        "zenith": [float(x) for x in zenith],
        "horizon": [float(x) for x in horizon],
        "glow": [float(x) for x in glow],
        "sky_irr_flat": [float(x) for x in sky_irr_flat],
        "sun_irr_normal": [float(x) for x in sun_irr_normal],
        "finite": finite,
        "max": float(rgb.max()),
    }


def raw_look(rec, diffusion):
    horizon = np.array(rec["horizon"], dtype=np.float64)
    glow_band = np.array(rec["glow"], dtype=np.float64)
    return {
        "sun": np.array(rec["sun_irr_normal"], dtype=np.float64) / math.pi,
        "zenith": np.array(rec["zenith"], dtype=np.float64),
        "horizon": horizon,
        "glow": np.maximum(glow_band - horizon, 0.0),
        "diffusion": diffusion,
    }


def scale_look(look, factor, tint=None):
    t = np.ones(3, dtype=np.float64) if tint is None else np.asarray(tint, dtype=np.float64)
    return {
        "sun": look["sun"] * factor * t,
        "zenith": look["zenith"] * factor * t,
        "horizon": look["horizon"] * factor * t,
        "glow": look["glow"] * factor * t,
        "diffusion": look["diffusion"],
    }


def format_row(name, look):
    vals = list(look["sun"]) + list(look["zenith"]) + list(look["horizon"]) + list(look["glow"])
    return name + " " + " ".join("%.4f" % max(v, 0.0) for v in vals)


def read_existing_clear_rows(path):
    rows = {}
    with open(path, "r", encoding="utf-8") as f:
        for line in f:
            s = line.strip()
            if not s or s.startswith("#"):
                continue
            key = s.split()[0]
            if key in CLEAR_ORDER:
                rows[key] = s
    missing = [k for k in CLEAR_ORDER if k not in rows]
    if missing:
        raise RuntimeError(f"Missing clear sky rows in {path}: {missing}")
    return [rows[k] for k in CLEAR_ORDER]


def main():
    sources = {
        "overcast": os.path.join(SKIES_DIR, "overcast_soil_puresky_2k.exr"),
        "storm": os.path.join(SKIES_DIR, "mud_road_puresky_2k.exr"),
        "night": os.path.join(SKIES_DIR, "kloppenheim_02_puresky_2k.exr"),
    }
    measured = {state: measure_exr(path) for state, path in sources.items()}
    with open(PHOTO_JSON_PATH, "w", encoding="utf-8") as f:
        json.dump(measured, f, indent=1)
        f.write("\n")

    # 1. Overcast: measured colours/balance scaled so overall Light::level matches hand-set Overcast.
    ov_raw = raw_look(measured["overcast"], diffusion=1.0)
    target_ov_level = light_level(HAND_OVERCAST)
    k_ov = target_ov_level / light_level(ov_raw)
    ov_cal = scale_look(ov_raw, k_ov)

    # 2. Storm: measured numbers scaled to 30% of calibrated overcast brightness, then R*0.90, B*1.08.
    st_raw = raw_look(measured["storm"], diffusion=1.0)
    k_st = (0.30 * light_level(ov_cal)) / light_level(st_raw)
    st_cal = scale_look(st_raw, k_st, tint=[0.90, 1.00, 1.08])

    # 3. Night: measured colours scaled so overall Light::level matches hand-set Night at full moon.
    ni_raw = raw_look(measured["night"], diffusion=0.1)
    target_ni_level = light_level(HAND_NIGHT_FULL_MOON)
    k_ni = target_ni_level / light_level(ni_raw)
    ni_cal = scale_look(ni_raw, k_ni)

    clear_lines = read_existing_clear_rows(LOOKS_PATH)
    header = (
        "# state  sun rgb  zenith rgb  horizon rgb  glow rgb   "
        "(linear, white-balanced; clear states from make_looks.py, overcast/storm/night from make_photo_looks.py)"
    )
    out_lines = (
        [header]
        + clear_lines
        + [
            format_row("overcast", ov_cal),
            format_row("storm", st_cal),
            format_row("night", ni_cal),
        ]
    )
    with open(LOOKS_PATH, "w", encoding="utf-8") as f:
        f.write("\n".join(out_lines) + "\n")

    print("\n".join(out_lines))
    print(
        f"\nLevels (45 deg ref): overcast={light_level(ov_cal):.6f} (hand={target_ov_level:.6f}), "
        f"storm={light_level(st_cal):.6f} ({light_level(st_cal)/light_level(ov_cal)*100:.2f}% of overcast), "
        f"night_full={light_level(ni_cal):.6f} (hand={target_ni_level:.6f})"
    )


if __name__ == "__main__":
    main()
