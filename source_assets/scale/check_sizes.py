#!/usr/bin/env python3
"""Check every finished Blender model size.json against scale_sheet.json."""

import json
import math
import os
from pathlib import Path
import sys

sys.dont_write_bytecode = True

MAX_TRIANGLES = 40_000
HEIGHT_TOLERANCE = 0.05
EPS = 1e-6


def load_sheet(sheet_path: Path) -> dict:
    with sheet_path.open("r", encoding="utf-8") as f:
        return json.load(f)


def overhang_allowed_names(sheet: dict) -> set[str]:
    """Return thing names listed in sheet['cheats'] that permit overhang."""
    things = sheet.get("things", {})
    cheats = sheet.get("cheats", [])
    allowed: set[str] = set()
    for line in cheats:
        low = line.lower()
        # Exclude contrast notes stating that items stand inside one square.
        if "stand inside" in low:
            continue
        words = {tok.strip(".,;:!?()[]\"'") for tok in low.split()}
        for name in things:
            base = name.lower()
            if base in words or f"{base}'s" in words or f"{base}s" in words:
                allowed.add(name)
    return allowed


def declared_footprints(entry: dict) -> list[list[int]]:
    out: list[list[int]] = []
    for key, val in entry.items():
        if (key == "footprint" or key.startswith("footprint_")) and isinstance(val, list) and len(val) == 2:
            out.append([int(val[0]), int(val[1])])
    return out


def check_sheet_self(sheet: dict) -> list[tuple[str, str, str, bool]]:
    """Run scale-sheet self-checks. Returns (check_name, measured, rule, passed)."""
    anchor = sheet["anchor"]
    derived = sheet["derived"]
    soldier_h = float(anchor["soldier_height_m"])
    soldier_w = float(derived["soldier_with_kit_width_m"])
    door_w = float(derived["door_width_m"])
    door_h = float(derived["door_height_m"])
    low_cover = float(derived["low_cover_height_m"])
    full_cover = float(derived["full_cover_height_m"])

    return [
        (
            "soldier width fits door",
            f"{soldier_w:.2f} m vs {door_w:.2f} m",
            "soldier_with_kit_width_m < door_width_m",
            soldier_w < door_w,
        ),
        (
            "soldier height fits door",
            f"{soldier_h:.2f} m vs {door_h:.2f} m",
            "soldier_height_m < door_height_m",
            soldier_h < door_h,
        ),
        (
            "cover brackets soldier height",
            f"{low_cover:.2f} m < {soldier_h:.2f} m < {full_cover:.2f} m",
            "low_cover_height_m < soldier_height_m < full_cover_height_m",
            low_cover < soldier_h < full_cover,
        ),
    ]


def format_table(headers: list[str], rows: list[list[str]]) -> str:
    widths = [len(h) for h in headers]
    for row in rows:
        for i, cell in enumerate(row):
            widths[i] = max(widths[i], len(cell))

    def fmt_row(cells: list[str]) -> str:
        return "| " + " | ".join(cell.ljust(widths[i]) for i, cell in enumerate(cells)) + " |"

    sep = "| " + " | ".join("-" * w for w in widths) + " |"
    lines = [fmt_row(headers), sep]
    for row in rows:
        lines.append(fmt_row(row))
    return "\n".join(lines)


def check_models(sheet: dict, blender_dir: Path, root_dir: Path) -> tuple[list[list[str]], bool]:
    square_m = float(sheet["anchor"]["square_m"])
    things: dict = sheet["things"]
    cheat_names = overhang_allowed_names(sheet)

    size_files: list[Path] = []
    if blender_dir.exists():
        size_files = sorted(p for p in blender_dir.rglob("size*.json") if p.is_file())

    seen_things: set[str] = set()
    rows: list[list[str]] = []
    all_ok = True
    required_keys = ("name", "width_m", "depth_m", "height_m", "footprint_squares", "triangles")

    for path in size_files:
        try:
            rel_label = str(path.relative_to(root_dir))
        except ValueError:
            rel_label = str(path)

        try:
            with path.open("r", encoding="utf-8") as f:
                data = json.load(f)
        except Exception as exc:
            all_ok = False
            rows.append(["?", rel_label, "-", "-", "-", "-", f"FAIL (bad JSON: {exc})"])
            continue

        missing = [k for k in required_keys if k not in data]
        if missing:
            all_ok = False
            name_val = str(data.get("name", "?"))
            rows.append([name_val, rel_label, "-", "-", "-", "-", f"FAIL (missing {', '.join(missing)})"])
            continue

        name = str(data["name"])
        try:
            width_m = float(data["width_m"])
            depth_m = float(data["depth_m"])
            height_m = float(data["height_m"])
            fp_raw = data["footprint_squares"]
            if not (isinstance(fp_raw, list) and len(fp_raw) == 2):
                raise ValueError("footprint_squares must be [w, d]")
            fp = [int(fp_raw[0]), int(fp_raw[1])]
            triangles = int(data["triangles"])
        except Exception as exc:
            all_ok = False
            rows.append([name, rel_label, "-", "-", "-", "-", f"FAIL (invalid field: {exc})"])
            continue

        if not all(math.isfinite(v) and v >= 0.0 for v in (width_m, depth_m, height_m)) or triangles < 0:
            all_ok = False
            rows.append([name, rel_label, "-", "-", "-", "-", "FAIL (non-finite or negative size)"])
            continue

        notes: list[str] = []
        failed = False

        if name not in things:
            failed = True
            notes.append("unknown thing")
            target_h_text = "-"
        else:
            seen_things.add(name)
            entry = things[name]
            valid_fps = declared_footprints(entry)
            if fp not in valid_fps:
                failed = True
                notes.append(f"footprint {fp[0]}x{fp[1]} not in {valid_fps}")

            max_w = fp[0] * square_m
            max_d = fp[1] * square_m
            over_w = width_m > max_w + EPS
            over_d = depth_m > max_d + EPS
            if over_w or over_d:
                if name in cheat_names:
                    notes.append("allowed overhang")
                else:
                    failed = True
                    if over_w:
                        notes.append(f"width {width_m:.3f} m > {max_w:.2f} m")
                    if over_d:
                        notes.append(f"depth {depth_m:.3f} m > {max_d:.2f} m")

            if "height_m" in entry:
                target_h = float(entry["height_m"])
                target_h_text = f"{height_m:.3f} / {target_h:.2f} m"
                if abs(height_m - target_h) > HEIGHT_TOLERANCE * target_h + EPS:
                    failed = True
                    pct = ((height_m - target_h) / target_h) * 100.0 if target_h > 0 else 0.0
                    notes.append(f"height off by {pct:+.1f}% (limit +-5%)")
            else:
                target_h_text = f"{height_m:.3f} m (n/a)"

        if triangles > MAX_TRIANGLES:
            failed = True
            notes.append(f"triangles {triangles:,} > {MAX_TRIANGLES:,}")

        if failed:
            all_ok = False
            status = "FAIL: " + "; ".join(notes)
        elif notes:
            status = "PASS (" + "; ".join(notes) + ")"
        else:
            status = "PASS"

        fp_box = f"{fp[0]}x{fp[1]} ({fp[0] * square_m:.1f}x{fp[1] * square_m:.1f} m)"
        wd_text = f"{width_m:.3f} x {depth_m:.3f} m"
        rows.append([
            name,
            rel_label,
            fp_box,
            wd_text,
            target_h_text,
            f"{triangles:,}",
            status,
        ])

    for name, entry in things.items():
        if name in seen_things:
            continue
        fp = entry.get("footprint", [0, 0])
        fp_box = f"{fp[0]}x{fp[1]} ({fp[0] * square_m:.1f}x{fp[1] * square_m:.1f} m)"
        target_h = f"- / {float(entry['height_m']):.2f} m" if "height_m" in entry else "-"
        rows.append([
            name,
            "-",
            fp_box,
            "-",
            target_h,
            "-",
            "not modelled yet",
        ])

    return rows, all_ok


def build_report(sheet: dict, blender_dir: Path, root_dir: Path) -> tuple[str, bool]:
    sheet_checks = check_sheet_self(sheet)
    sheet_ok = all(ok for _, _, _, ok in sheet_checks)
    sheet_rows = [
        [label, measured, rule, "PASS" if ok else "FAIL"]
        for label, measured, rule, ok in sheet_checks
    ]
    sheet_table = format_table(["Sheet check", "Measured", "Rule", "Status"], sheet_rows)

    model_rows, models_ok = check_models(sheet, blender_dir, root_dir)
    model_table = format_table(
        ["Thing", "File", "Footprint", "Width x depth", "Height", "Triangles", "Status"],
        model_rows,
    )

    overall_ok = sheet_ok and models_ok
    verdict = "PASS" if overall_ok else "FAIL"
    square_m = float(sheet["anchor"]["square_m"])

    lines = [
        "# Model Size Check Report",
        "",
        f"Result: **{verdict}** (square size `{square_m:.1f} m`, triangle limit `{MAX_TRIANGLES:,}`, height allowance `+-5%`).",
        "",
        "## Scale sheet checks",
        "",
        sheet_table,
        "",
        "## Model checks",
        "",
        model_table,
        "",
    ]
    return "\n".join(lines), overall_ok


def parse_cli(argv: list[str], default_sheet: Path, default_blender: Path, default_report: Path) -> tuple[Path, Path, Path]:
    sheet_path = default_sheet
    blender_dir = default_blender
    report_path = default_report
    i = 0
    while i < len(argv):
        arg = argv[i]
        if arg in ("-h", "--help"):
            print("Usage: check_sizes.py [--blender-dir <path>] [--sheet <path>] [--report <path>]")
            sys.exit(0)
        elif arg == "--blender-dir" and i + 1 < len(argv):
            blender_dir = Path(argv[i + 1])
            i += 2
        elif arg == "--sheet" and i + 1 < len(argv):
            sheet_path = Path(argv[i + 1])
            i += 2
        elif arg == "--report" and i + 1 < len(argv):
            report_path = Path(argv[i + 1])
            i += 2
        else:
            sys.stderr.write(f"Unknown or incomplete option: {arg}\n")
            sys.exit(2)
    return sheet_path, blender_dir, report_path


def main(argv: list[str] | None = None) -> int:
    here = Path(os.path.abspath(__file__)).parent
    root_dir = here.parent.parent
    default_sheet = here / "scale_sheet.json"
    default_blender = root_dir / "source_assets" / "blender"
    default_report = here / "size_report.md"

    args = sys.argv[1:] if argv is None else argv
    sheet_path, blender_dir, report_path = parse_cli(args, default_sheet, default_blender, default_report)

    sheet = load_sheet(sheet_path.resolve())
    report_text, ok = build_report(sheet, blender_dir.resolve(), root_dir)
    print(report_text, end="")
    report_path.parent.mkdir(parents=True, exist_ok=True)
    report_path.write_text(report_text, encoding="utf-8")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
