"""Deterministic generator for the 11 × 5 ribbon bars, design sheet, and
example ribbon boards in source_assets/ribbons/.

Uses only Python standard library, numpy, and Pillow (PIL), plus the project's
bundled DejaVu Sans fonts in assets/ui.ttf and assets/ui_bold.ttf.
Run:
    python3 source_assets/ribbons/build.py
"""
import json
import math
import os
import numpy as np
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
SPEC_PATH = os.path.join(HERE, "ribbons.json")
BARS_DIR = os.path.join(HERE, "bars")
FONT_REG = os.path.normpath(os.path.join(HERE, "../../assets/ui.ttf"))
FONT_BOLD = os.path.normpath(os.path.join(HERE, "../../assets/ui_bold.ttf"))


def hex_to_rgb(h):
    h = h.lstrip("#")
    return np.array([int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16)], dtype=np.float64) / 255.0


def srgb_to_lin(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def lin_to_srgb(c):
    c = np.clip(c, 0.0, 1.0)
    return np.where(c <= 0.0031308, 12.92 * c, 1.055 * (c ** (1.0 / 2.4)) - 0.055)


def smooth_noise_1d(n, scale, rng):
    """Band-limited 1D yarn variation via smoothstep-interpolated control points."""
    k = max(4, int(math.ceil(n / scale)) + 2)
    pts = np.clip(rng.standard_normal(k), -1.8, 1.8)
    x = np.arange(n, dtype=np.float64) / scale
    i0 = np.floor(x).astype(np.int32)
    f = x - i0
    u = f * f * (3.0 - 2.0 * f)
    return pts[i0] * (1.0 - u) + pts[i0 + 1] * u


def build_cloth_base(spec, ribbon, rng_seed):
    """Render 660 x 160 woven ribbed cloth inside a 700 x 200 RGBA canvas."""
    bar_cfg = spec["bar"]
    W = bar_cfg["canvas_width_px"]
    H = bar_cfg["canvas_height_px"]
    M = bar_cfg["margin_px"]
    aw = bar_cfg["active_width_px"]
    ah = bar_cfg["active_height_px"]
    w_mm = bar_cfg["width_mm"]
    px_per_mm = aw / w_mm

    rng = np.random.default_rng(rng_seed)

    xs = np.arange(aw, dtype=np.float64) + 0.5
    ys = np.arange(ah, dtype=np.float64) + 0.5
    xx, yy = np.meshgrid(xs, ys)

    # Fine vertical ribbed weave pitch (~0.25 mm = 4.75 px) running top-to-bottom
    # with subtle warp tension undulation.
    rib_period = 4.75
    weft_period = 3.10
    warp_wave = 0.18 * np.sin(yy / 22.0 + smooth_noise_1d(aw, 30.0, rng)[None, :] * 1.1)
    xx_w = xx + warp_wave

    # 1. Base & vertical colour stripes locked to woven thread columns with subtle weft tooth.
    base_lin = srgb_to_lin(hex_to_rgb(ribbon["base"]))
    albedo = np.broadcast_to(base_lin, (ah, aw, 3)).copy()
    edge_soft_mm = 0.40 / px_per_mm
    weft_row = np.floor(yy / weft_period)
    for st in ribbon["stripes"]:
        st_col = srgb_to_lin(hex_to_rgb(st["colour"]))
        s0 = st["start_mm"]
        s1 = s0 + st["width_mm"]
        tooth = ((np.sin(weft_row * 19.13 + s0 * 53.7) * 43758.5453) % 1.0 - 0.5) * (0.30 / px_per_mm)
        xm = (xx_w / px_per_mm) + tooth
        left_w = np.clip((xm - (s0 - edge_soft_mm)) / (2.0 * edge_soft_mm), 0.0, 1.0)
        right_w = np.clip(((s1 + edge_soft_mm) - xm) / (2.0 * edge_soft_mm), 0.0, 1.0)
        mask = (left_w * right_w)[..., None]
        albedo = albedo * (1.0 - mask) + st_col[None, None, :] * mask

    # 2. Tactile vertical rib geometry + alternating half-offset cross-weft threads.
    rib_idx = np.floor(xx_w / rib_period).astype(np.int32)
    rib_u = (xx_w / rib_period) - np.floor(xx_w / rib_period)
    rib_phase = rib_u * (2.0 * math.pi)
    weft_phase = (yy / weft_period + 0.5 * (rib_idx & 1)) * (2.0 * math.pi)

    nx_weave = 0.30 * np.sin(rib_phase)
    ny_weave = 0.14 * np.sin(weft_phase)

    # 3D cloth wrap over the flat mounting bar (top edge catches upper-left light, bottom edge turns away).
    v_norm = (ys - ah * 0.5) / (ah * 0.5)
    u_norm = (xs - aw * 0.5) / (aw * 0.5)
    ny_pillow = 0.38 * (v_norm ** 3)[:, None]
    nx_pillow = 0.18 * (u_norm ** 7)[None, :]

    nx = nx_weave + nx_pillow
    ny = ny_weave + ny_pillow
    nz = np.sqrt(np.maximum(1.0 - nx * nx - ny * ny, 0.05))

    lx, ly, lz = -0.38, -0.46, 0.8025
    l_norm = math.sqrt(lx * lx + ly * ly + lz * lz)
    lx, ly, lz = lx / l_norm, ly / l_norm, lz / l_norm
    ndl = np.clip(nx * lx + ny * ly + nz * lz, 0.0, 1.0)

    # Clean bounded yarn-to-yarn variation (no blotchy stains on pale MEDIC/SCOUT cloth).
    rib_id_clamped = np.clip(rib_idx, 0, int(aw / rib_period) + 4)
    warp_yarn_var = np.clip(rng.standard_normal(rib_id_clamped.max() + 2), -2.0, 2.0)[rib_id_clamped] * 0.016
    weft_yarn_var = smooth_noise_1d(ah, 3.1, rng)[:, None] * 0.011
    fibre_noise = np.clip(rng.standard_normal((ah, aw)), -2.2, 2.2) * 0.008

    rib_crown = 1.0 - (2.0 * np.abs(rib_u - 0.5)) ** 2.2
    weft_crown = 0.5 + 0.5 * np.cos(weft_phase - math.pi)
    groove_ao = 0.85 + 0.15 * rib_crown * (0.72 + 0.28 * weft_crown)

    shade = (0.34 + 0.78 * (ndl ** 0.88)) * groove_ao * (1.0 + warp_yarn_var + weft_yarn_var + fibre_noise)

    # Rolled selvedge edge lighting: subtle upper-left catchlight ridge ~1.8 px inside top/left fold
    # so even black EXPLOSIVES bars separate cleanly from the #23272a dark board backing,
    # paired with tucked bottom/right fold darkening.
    top_ridge = 0.08 * np.exp(-((yy - 2.0) ** 2) / 2.6) * rib_crown
    left_ridge = 0.05 * np.exp(-((xx - 2.0) ** 2) / 2.6)
    bot_tuck = 0.20 * np.exp(-(ah - yy) / 2.4)
    right_tuck = 0.12 * np.exp(-(aw - xx) / 2.2)
    outer_pinch = 0.12 * np.exp(-np.minimum(np.minimum(xx, aw - xx), np.minimum(yy, ah - yy)) / 1.1)

    cloth_lin = albedo * (shade * (1.0 - bot_tuck) * (1.0 - right_tuck) * (1.0 - outer_pinch))[..., None]
    cloth_lin += (albedo * 0.55 + 0.018) * (top_ridge + left_ridge)[..., None]

    # Soft woven edge alpha strictly inside the 660 x 160 active box (20 px margin stays 100% alpha=0).
    dx_edge = np.minimum(xx, aw - xx)
    dy_edge = np.minimum(yy, ah - yy)
    scallop_y = 0.30 * (1.0 - rib_crown)
    scallop_x = 0.22 * (1.0 - weft_crown)
    alpha_x = np.clip((dx_edge - scallop_x) / 1.15, 0.0, 1.0)
    alpha_y = np.clip((dy_edge - scallop_y) / 1.25, 0.0, 1.0)
    corner_r = 1.6
    cx = np.maximum(corner_r - dx_edge, 0.0)
    cy = np.maximum(corner_r - dy_edge, 0.0)
    alpha_corner = np.clip(1.0 - (np.hypot(cx, cy) - corner_r) / 1.1, 0.0, 1.0)
    alpha = alpha_x * alpha_y * alpha_corner

    return cloth_lin, alpha, px_per_mm, (W, H, M, aw, ah)


def add_metal_frame(cloth_lin, alpha, spec, px_per_mm, dims):
    """Add Level-5 0.6 mm matte dull grey-brown (#7d776c) square-corner frame."""
    W, H, M, aw, ah = dims
    metal_lin = srgb_to_lin(hex_to_rgb(spec["metal"]["colour"]))
    fw = spec["metal"]["frame_width_mm"] * px_per_mm  # 0.6 mm = 11.31 px

    xs = np.arange(aw, dtype=np.float64) + 0.5
    ys = np.arange(ah, dtype=np.float64) + 0.5
    xx, yy = np.meshgrid(xs, ys)

    d_left, d_right, d_top, d_bot = xx, aw - xx, yy, ah - yy
    d_outer = np.minimum(np.minimum(d_left, d_right), np.minimum(d_top, d_bot))
    sd_inner = np.minimum(np.minimum(d_left - fw, d_right - fw), np.minimum(d_top - fw, d_bot - fw))

    outer_cov = np.clip((d_outer + 0.15) / 0.85, 0.0, 1.0)
    inner_open = np.clip((sd_inner + 0.45) / 0.90, 0.0, 1.0)
    frame_mask = 1.0 - inner_open

    # Crisp recessed contact shadow cast onto cloth inside the 0.6 mm raised metal frame.
    in_x = (xx >= fw) & (xx <= aw - fw)
    in_y = (yy >= fw) & (yy <= ah - fw)
    crevice_ao = 0.46 * np.exp(-np.maximum(sd_inner, 0.0) / 1.8)
    cast_top = 0.30 * np.exp(-np.maximum(d_top - fw, 0.0) / 4.2) * ((d_top >= fw) & in_x)
    cast_left = 0.25 * np.exp(-np.maximum(d_left - fw, 0.0) / 3.8) * ((d_left >= fw) & in_y)
    cloth_shadow = 1.0 - np.clip(crevice_ao + cast_top + cast_left, 0.0, 0.65) * (sd_inner > -0.6)
    shaded_cloth = cloth_lin * cloth_shadow[..., None]

    is_horiz = np.minimum(d_top, d_bot) < np.minimum(d_left, d_right)
    bevel_out = 2.4
    bevel_in = 2.4
    nx_f = np.zeros_like(xx)
    ny_f = np.zeros_like(yy)

    ny_f += np.where(is_horiz & (d_top < d_bot), -1.0, 0.0) * np.clip((bevel_out - d_top) / bevel_out, 0.0, 1.0) * 0.58
    ny_f += np.where(is_horiz & (d_bot <= d_top), 1.0, 0.0) * np.clip((bevel_out - d_bot) / bevel_out, 0.0, 1.0) * 0.58
    nx_f += np.where((~is_horiz) & (d_left < d_right), -1.0, 0.0) * np.clip((bevel_out - d_left) / bevel_out, 0.0, 1.0) * 0.58
    nx_f += np.where((~is_horiz) & (d_right <= d_left), 1.0, 0.0) * np.clip((bevel_out - d_right) / bevel_out, 0.0, 1.0) * 0.58

    ny_f += np.where(is_horiz & (d_top < d_bot), 1.0, 0.0) * np.clip((bevel_in - (fw - d_top)) / bevel_in, 0.0, 1.0) * (d_top <= fw) * 0.60
    ny_f += np.where(is_horiz & (d_bot <= d_top), -1.0, 0.0) * np.clip((bevel_in - (fw - d_bot)) / bevel_in, 0.0, 1.0) * (d_bot <= fw) * 0.60
    nx_f += np.where((~is_horiz) & (d_left < d_right), 1.0, 0.0) * np.clip((bevel_in - (fw - d_left)) / bevel_in, 0.0, 1.0) * (d_left <= fw) * 0.60
    nx_f += np.where((~is_horiz) & (d_right <= d_left), -1.0, 0.0) * np.clip((bevel_in - (fw - d_right)) / bevel_in, 0.0, 1.0) * (d_right <= fw) * 0.60

    bar_t = np.where(
        is_horiz,
        np.where(d_top < d_bot, d_top / fw, 1.0 - d_bot / fw),
        np.where(d_left < d_right, d_left / fw, 1.0 - d_right / fw),
    )
    crown_slope = (0.5 - np.clip(bar_t, 0.0, 1.0)) * 0.24
    ny_f += np.where(is_horiz, -crown_slope, 0.0)
    nx_f += np.where(~is_horiz, -crown_slope, 0.0)

    mitre = np.minimum(
        np.minimum(np.abs(d_left - d_top), np.abs(d_right - d_top)),
        np.minimum(np.abs(d_left - d_bot), np.abs(d_right - d_bot)),
    )
    in_corner = (np.minimum(d_left, d_right) <= fw + 0.5) & (np.minimum(d_top, d_bot) <= fw + 0.5)
    mitre_groove = 1.0 - 0.20 * np.clip(1.0 - mitre / 1.0, 0.0, 1.0) * in_corner

    rng = np.random.default_rng(9001)
    grain_h = smooth_noise_1d(aw, 9.0, rng)[None, :] * 0.012 + np.clip(rng.standard_normal((ah, 1)), -2.0, 2.0) * 0.008
    grain_v = smooth_noise_1d(ah, 9.0, rng)[:, None] * 0.012 + np.clip(rng.standard_normal((1, aw)), -2.0, 2.0) * 0.008
    grain = np.where(is_horiz, grain_h, grain_v) + np.clip(rng.standard_normal((ah, aw)), -2.0, 2.0) * 0.007

    nz_f = np.sqrt(np.maximum(1.0 - nx_f * nx_f - ny_f * ny_f, 0.08))
    lx, ly, lz = -0.42, -0.50, 0.7574
    ndl = np.clip(nx_f * lx + ny_f * ly + nz_f * lz, 0.0, 1.0)
    hx, hy, hz = lx, ly, lz + 1.0
    hl = math.sqrt(hx * hx + hy * hy + hz * hz)
    ndh = np.clip((nx_f * hx + ny_f * hy + nz_f * hz) / hl, 0.0, 1.0)

    metal_shade = (0.27 + 0.88 * ndl) * mitre_groove * (1.0 + grain)
    soft_sheen = 0.068 * (ndh ** 9.0)
    frame_rgb = metal_lin[None, None, :] * metal_shade[..., None] + soft_sheen[..., None] * np.array([1.0, 0.98, 0.95])

    out_lin = shaded_cloth * (1.0 - frame_mask[..., None]) + frame_rgb * frame_mask[..., None]
    out_alpha = np.where(frame_mask > 0.5, outer_cov, np.minimum(alpha, outer_cov))
    return out_lin, out_alpha


def add_metal_studs(img_lin, alpha, studs_mm, spec, px_per_mm, dims):
    """Add low-dome 2.2 mm dull grey-brown (#7d776c) matte metal studs."""
    if not studs_mm:
        return img_lin, alpha
    W, H, M, aw, ah = dims
    metal_lin = srgb_to_lin(hex_to_rgb(spec["metal"]["colour"]))
    rad_px = 0.5 * spec["metal"]["stud_diameter_mm"] * px_per_mm  # 20.74 px radius

    xs = np.arange(aw, dtype=np.float64) + 0.5
    ys = np.arange(ah, dtype=np.float64) + 0.5
    xx, yy = np.meshgrid(xs, ys)
    cy = ah * 0.5

    lx, ly, lz = -0.44, -0.52, 0.7321
    hx, hy, hz = lx, ly, lz + 1.0
    hl = math.sqrt(hx * hx + hy * hy + hz * hz)
    hx, hy, hz = hx / hl, hy / hl, hz / hl

    rng = np.random.default_rng(4242)
    micro = np.clip(rng.standard_normal((ah, aw)), -2.0, 2.0) * 0.013

    out_lin = img_lin.copy()
    for x_mm in studs_mm:
        cx = x_mm * px_per_mm
        dx = xx - cx
        dy = yy - cy
        r = np.hypot(dx, dy)

        # 360-degree cloth pinch dimple around the pinned stud + tiny soft shadow down-right
        # so every stud reads cleanly even over SCOUT's green/sand stripe borders at 96 px!
        sdx = xx - (cx + 2.2)
        sdy = yy - (cy + 2.5)
        sr = np.hypot(sdx, sdy)
        drop_sh = 0.38 * np.clip(1.0 - (sr - rad_px * 0.88) / (rad_px * 0.40), 0.0, 1.0)
        pinch_ao = 0.48 * np.exp(-np.maximum(r - rad_px * 0.96, 0.0) / 2.8) * (r >= rad_px * 0.85)
        sh_factor = 1.0 - np.clip(drop_sh + pinch_ao, 0.0, 0.64)
        out_lin *= sh_factor[..., None]

        cov = np.clip((rad_px + 0.55 - r) / 1.1, 0.0, 1.0)
        if not np.any(cov > 0):
            continue

        # Low dome geometry with stamped vertical rim collar at u in [0.88, 1.0].
        u = np.clip(r / rad_px, 0.0, 1.0)
        slope = 0.64 * u * (1.0 + 0.24 * (u ** 3))
        inv_r = np.where(r > 1e-5, 1.0 / r, 0.0)
        nx = dx * inv_r * slope
        ny = dy * inv_r * slope
        nz = np.sqrt(np.maximum(1.0 - nx * nx - ny * ny, 0.06))

        ndl = np.clip(nx * lx + ny * ly + nz * lz, 0.0, 1.0)
        ndh = np.clip(nx * hx + ny * hy + nz * hz, 0.0, 1.0)

        # Dark burnished seating rim + clear matte upper-left dome shading (still matte, never shiny/gold).
        rim_collar = 1.0 - 0.42 * (u ** 4.0)
        diffuse = (0.22 + 0.94 * ndl) * rim_collar * (1.0 + micro)
        highlight = 0.135 * (ndh ** 11.0) * (1.0 - 0.50 * (u ** 3))
        stud_rgb = metal_lin[None, None, :] * diffuse[..., None] + highlight[..., None] * np.array([1.0, 0.99, 0.96])

        out_lin = out_lin * (1.0 - cov[..., None]) + stud_rgb * cov[..., None]

    return out_lin, alpha


def render_bar(spec, ribbon, level):
    """Render a full 700 x 200 RGBA PIL Image for (ribbon, level)."""
    seed = ribbon["order"] * 100 + level
    cloth_lin, alpha, px_per_mm, dims = build_cloth_base(spec, ribbon, seed)
    W, H, M, aw, ah = dims
    lvl_cfg = spec["levels"][str(level)]

    cur_lin, cur_alpha = cloth_lin, alpha
    if lvl_cfg["frame"]:
        cur_lin, cur_alpha = add_metal_frame(cur_lin, cur_alpha, spec, px_per_mm, dims)
    if lvl_cfg["studs_mm"]:
        cur_lin, cur_alpha = add_metal_studs(cur_lin, cur_alpha, lvl_cfg["studs_mm"], spec, px_per_mm, dims)

    srgb = (lin_to_srgb(cur_lin) * 255.0 + 0.5).astype(np.uint8)
    a_u8 = (np.clip(cur_alpha, 0.0, 1.0) * 255.0 + 0.5).astype(np.uint8)

    canvas = np.zeros((H, W, 4), dtype=np.uint8)
    canvas[M : M + ah, M : M + aw, :3] = srgb
    canvas[M : M + ah, M : M + aw, 3] = a_u8
    return Image.fromarray(canvas, mode="RGBA")


def render_board(spec, bar_images, entries):
    """Render a ribbon board on #23272a matte backing.
    `entries` is a list of (ribbon_id, level); automatically sorted by fixed table order."""
    order_map = {r["id"]: r["order"] for r in spec["ribbons"]}
    sorted_entries = sorted(entries, key=lambda item: order_map[item[0]])

    bar_cfg = spec["bar"]
    board_cfg = spec["board"]
    M = bar_cfg["margin_px"]
    aw = bar_cfg["active_width_px"]
    ah = bar_cfg["active_height_px"]
    px_per_mm = aw / bar_cfg["width_mm"]

    cols = board_cfg["columns"]
    gap = int(round(board_cfg["gap_mm"] * px_per_mm))
    outer = int(round(board_cfg["outer_margin_mm"] * px_per_mm))

    n = len(sorted_entries)
    n_rows = (n + cols - 1) // cols
    actual_cols = min(n, cols)

    bw = outer * 2 + actual_cols * aw + (actual_cols - 1) * gap
    bh = outer * 2 + n_rows * ah + (n_rows - 1) * gap

    bg_rgb = hex_to_rgb(board_cfg["backing_colour"])
    rng = np.random.default_rng(777)
    noise = np.clip(rng.standard_normal((bh, bw, 1)), -2.0, 2.0) * 0.004
    bg_arr = np.clip(bg_rgb[None, None, :] + noise, 0.0, 1.0)
    xs = np.arange(bw, dtype=np.float64) + 0.5
    ys = np.arange(bh, dtype=np.float64) + 0.5
    xx, yy = np.meshgrid(xs, ys)
    top_lit = 1.0 + 0.05 * np.exp(-yy / 2.0) + 0.035 * np.exp(-xx / 2.0)
    bot_sh = 1.0 - 0.07 * np.exp(-(bh - yy) / 2.2) - 0.05 * np.exp(-(bw - xx) / 2.2)
    bg_u8 = np.dstack([
        (np.clip(bg_arr * (top_lit * bot_sh)[..., None], 0.0, 1.0) * 255.0 + 0.5).astype(np.uint8),
        np.full((bh, bw, 1), 255, dtype=np.uint8),
    ])
    board_np = bg_u8.astype(np.float64)

    placements = []
    for row_idx in range(n_rows):
        row_items = sorted_entries[row_idx * cols : (row_idx + 1) * cols]
        k = len(row_items)
        row_w = k * aw + (k - 1) * gap
        x0 = (bw - row_w) // 2
        y0 = outer + row_idx * (ah + gap)
        for col_idx, (rid, lvl) in enumerate(row_items):
            bx = x0 + col_idx * (aw + gap)
            by = y0
            placements.append((bx, by, bar_images[(rid, lvl)].crop((M, M, M + aw, M + ah))))

    for bx, by, crop in placements:
        a = np.array(crop, dtype=np.float64)[..., 3] / 255.0
        sx0 = min(bx + 3, bw)
        sy0 = min(by + 4, bh)
        sw = min(aw, bw - sx0)
        sh = min(ah, bh - sy0)
        if sw > 0 and sh > 0:
            sh_mask = a[:sh, :sw][..., None] * 0.42
            board_np[sy0 : sy0 + sh, sx0 : sx0 + sw, :3] *= (1.0 - sh_mask)

    board = Image.fromarray(np.clip(board_np + 0.5, 0, 255).astype(np.uint8), mode="RGBA")
    for bx, by, crop in placements:
        board.alpha_composite(crop, (bx, by))
    return board.convert("RGB")


def render_sheet_all(spec, bar_images):
    """Render 11 rows x 5 columns grid with row names on left and level numbers on top on mid-grey."""
    M = spec["bar"]["margin_px"]
    aw = spec["bar"]["active_width_px"]
    ah = spec["bar"]["active_height_px"]

    cell_w = aw // 2  # 330 px
    cell_h = ah // 2  # 80 px
    col_gap = 22
    row_gap = 18
    left_label_w = 210
    top_header_h = 72
    pad = 28

    sw = pad * 2 + left_label_w + 5 * cell_w + 4 * col_gap
    sh = pad * 2 + top_header_h + 11 * cell_h + 10 * row_gap

    sheet = Image.new("RGBA", (sw, sh), (118, 122, 126, 255))
    draw = ImageDraw.Draw(sheet)

    font_hdr = ImageFont.truetype(FONT_BOLD, 24)
    font_row = ImageFont.truetype(FONT_BOLD, 21)

    for col in range(5):
        lvl = col + 1
        cx = pad + left_label_w + col * (cell_w + col_gap) + cell_w // 2
        label = str(lvl)
        bbox = draw.textbbox((0, 0), label, font=font_hdr)
        tw = bbox[2] - bbox[0]
        draw.text((cx - tw // 2, pad + 18), label, fill=(242, 242, 240, 255), font=font_hdr)

    for r_idx, r in enumerate(spec["ribbons"]):
        ry = pad + top_header_h + r_idx * (cell_h + row_gap)
        name = r["name"]
        bbox = draw.textbbox((0, 0), name, font=font_row)
        th = bbox[3] - bbox[1]
        draw.text((pad + 6, ry + (cell_h - th) // 2 - 2), name, fill=(244, 244, 242, 255), font=font_row)

        for col in range(5):
            lvl = col + 1
            cx = pad + left_label_w + col * (cell_w + col_gap)
            crop = bar_images[(r["id"], lvl)].crop((M, M, M + aw, M + ah))
            thumb = crop.resize((cell_w, cell_h), Image.Resampling.LANCZOS)
            sh_alpha = thumb.split()[3].point(lambda p: int(p * 0.32))
            sh_img = Image.new("RGBA", (cell_w, cell_h), (18, 20, 22, 0))
            sh_img.putalpha(sh_alpha)
            sheet.alpha_composite(sh_img, (cx + 2, ry + 3))
            sheet.alpha_composite(thumb, (cx, ry))

    return sheet.convert("RGB")


def downsample_small_board(board_img, target_w):
    """Linear-light area-averaged downsample to 96 px wide so thin stripes,
    studs, and Level-5 frames preserve accurate energy and contrast at icon scale."""
    target_h = max(1, int(round(board_img.height * (target_w / board_img.width))))
    arr_srgb = np.asarray(board_img, dtype=np.float64) / 255.0
    arr_lin = srgb_to_lin(arr_srgb)
    channels = []
    for c in range(3):
        ch_img = Image.fromarray(arr_lin[..., c].astype(np.float32), mode="F")
        ch_res = ch_img.resize((target_w, target_h), Image.Resampling.BOX)
        channels.append(np.asarray(ch_res, dtype=np.float64))
    small_lin = np.stack(channels, axis=-1)
    small_u8 = (lin_to_srgb(small_lin) * 255.0 + 0.5).astype(np.uint8)
    return Image.fromarray(small_u8, mode="RGB")


def main():
    with open(SPEC_PATH, "r", encoding="utf-8") as f:
        spec = json.load(f)

    os.makedirs(BARS_DIR, exist_ok=True)
    bar_images = {}
    for r in spec["ribbons"]:
        for level in range(1, 6):
            img = render_bar(spec, r, level)
            bar_images[(r["id"], level)] = img
            out_path = os.path.join(BARS_DIR, f"{r['id']}_{level}.png")
            img.save(out_path, "PNG")

    sheet = render_sheet_all(spec, bar_images)
    sheet.save(os.path.join(HERE, "sheet_all.png"), "PNG")

    board_full = render_board(spec, bar_images, [(r["id"], 1) for r in spec["ribbons"]])
    board_full.save(os.path.join(HERE, "board_full.png"), "PNG")

    board_a = render_board(spec, bar_images, [("rifle", 4), ("medic", 2), ("survivor", 1)])
    board_a.save(os.path.join(HERE, "board_example_a.png"), "PNG")

    board_b = render_board(
        spec,
        bar_images,
        [("overwatch", 5), ("scout", 3), ("rifle", 2), ("creatures", 2), ("charmed", 1)],
    )
    board_b.save(os.path.join(HERE, "board_example_b.png"), "PNG")

    small_w = spec["board"]["small_preview_width_px"]
    board_small = downsample_small_board(board_b, small_w)
    board_small.save(os.path.join(HERE, "board_small.png"), "PNG")

    print(f"Generated {len(bar_images)} ribbon bars, sheet_all.png ({sheet.size}), "
          f"board_full.png ({board_full.size}), board_example_a.png ({board_a.size}), "
          f"board_example_b.png ({board_b.size}), board_small.png ({board_small.size}).")


if __name__ == "__main__":
    main()
