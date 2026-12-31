#!/usr/bin/env python3
"""Clean-folder release verification for Defending Earth (stdlib only, python3 -P safe)."""

from __future__ import annotations

import argparse
import json
import os
import pathlib
import shutil
import stat
import subprocess
import sys
import tempfile

REQUIRED_DEPOT_KEYS = (
    "name",
    "display_name",
    "repo",
    "branch",
    "kind",
    "replaces",
    "fork",
    "upstream",
    "license",
    "default_for",
    "icon",
    "about",
    "platforms",
    "package",
    "stability",
    "upstream_latest",
    "installers",
    "original_release_date",
    "game_description",
    "save_games",
    "save_paths",
)

IGNORED_DIRS = {".git", "target", "dist", "__pycache__"}
TEXT_SUFFIXES = {
    ".md",
    ".txt",
    ".json",
    ".toml",
    ".yaml",
    ".yml",
    ".rs",
    ".py",
    ".sh",
    ".ps1",
    ".desktop",
    ".plist",
    ".svg",
}


def snapshot_tree(root: pathlib.Path) -> set[str]:
    entries: set[str] = set()
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = sorted(d for d in dirnames if d not in IGNORED_DIRS)
        rel_dir = pathlib.Path(dirpath).relative_to(root)
        for name in dirnames:
            entries.add((rel_dir / name).as_posix() + "/")
        for name in sorted(filenames):
            entries.add((rel_dir / name).as_posix())
    return entries


def forbidden_tokens() -> tuple[tuple[str, str], ...]:
    return (
        ("macOS user home path", "/" + "Users" + "/"),
        ("Linux user home path", "/" + "home" + "/"),
        ("Windows local drive path", "B" + ":" + "\\"),
        ("private brand token", "po" + "tn"),
    )


def run_step(cmd: list[str], cwd: pathlib.Path, env: dict[str, str], label: str) -> None:
    print(f"[releasecheck] running {label}: {' '.join(cmd)}")
    proc = subprocess.run(cmd, cwd=str(cwd), env=env, text=True, capture_output=True)
    if proc.returncode != 0:
        sys.stderr.write(f"ERROR: {label} failed (exit {proc.returncode})\n")
        if proc.stdout:
            sys.stderr.write(f"--- stdout ---\n{proc.stdout}\n")
        if proc.stderr:
            sys.stderr.write(f"--- stderr ---\n{proc.stderr}\n")
        raise SystemExit(proc.returncode)


def validate_depot_entry(repo_root: pathlib.Path) -> None:
    depot_path = repo_root / "docs" / "hangar-depot-entry.json"
    if not depot_path.is_file():
        raise SystemExit(f"ERROR: missing {depot_path}")
    data = json.loads(depot_path.read_text(encoding="utf-8"))
    if not isinstance(data, dict):
        raise SystemExit("ERROR: docs/hangar-depot-entry.json must be a JSON object")
    missing = [key for key in REQUIRED_DEPOT_KEYS if key not in data]
    if missing:
        raise SystemExit(f"ERROR: hangar-depot-entry.json missing keys: {', '.join(missing)}")
    if data["name"] != "defending-earth":
        raise SystemExit(f"ERROR: hangar-depot-entry.json name mismatch: {data['name']!r}")
    save_paths = data["save_paths"]
    if not isinstance(save_paths, dict):
        raise SystemExit("ERROR: hangar-depot-entry.json save_paths must be an object")
    for label, token in forbidden_tokens()[:3]:
        for platform, value in save_paths.items():
            if isinstance(value, str) and token in value:
                raise SystemExit(
                    f"ERROR: hangar-depot-entry.json save_paths[{platform!r}] contains forbidden {label}"
                )
    print("[releasecheck] docs/hangar-depot-entry.json validated")


def validate_save_relay(repo_root: pathlib.Path) -> None:
    relay_path = repo_root / "assets" / "save-relay.json"
    if not relay_path.is_file():
        raise SystemExit(f"ERROR: missing {relay_path}")
    data = json.loads(relay_path.read_text(encoding="utf-8"))
    if not isinstance(data, dict) or data.get("id") != "defending-earth":
        raise SystemExit("ERROR: assets/save-relay.json must be a JSON object with \"id\": \"defending-earth\"")
    print("[releasecheck] assets/save-relay.json validated")


def scan_r01_hygiene(repo_root: pathlib.Path) -> None:
    tokens = forbidden_tokens()
    violations: list[str] = []
    for dirpath, dirnames, filenames in os.walk(repo_root):
        dirnames[:] = sorted(d for d in dirnames if d not in IGNORED_DIRS)
        for fname in sorted(filenames):
            path = pathlib.Path(dirpath) / fname
            if path.suffix.lower() not in TEXT_SUFFIXES or fname == "Cargo.lock":
                continue
            try:
                content = path.read_text(encoding="utf-8")
            except UnicodeDecodeError:
                continue
            lowered = content.lower()
            rel = path.relative_to(repo_root).as_posix()
            for label, token in tokens:
                matched = token.lower() in lowered if label == "private brand token" else token in content
                if matched:
                    violations.append(f"{rel}: contains forbidden {label}")
    if violations:
        raise SystemExit("ERROR: R01 hygiene violations found:\n  - " + "\n  - ".join(violations))
    print("[releasecheck] R01 hygiene scan passed across repository")


def is_inside(child: pathlib.Path, parent: pathlib.Path) -> bool:
    try:
        child.resolve().relative_to(parent.resolve())
        return True
    except ValueError:
        return False


def main() -> int:
    parser = argparse.ArgumentParser(description="Clean-folder release check for Defending Earth")
    parser.add_argument("--binary", required=True, help="Path to compiled defending_earth binary")
    parser.add_argument("--repo-root", required=True, help="Path to repository root")
    parser.add_argument("--seed", type=int, default=2027, help="Deterministic seed (default: 2027)")
    parser.add_argument(
        "--with-selftest",
        action="store_true",
        help="Run --self-test via xvfb-run when DISPLAY is unset",
    )
    args = parser.parse_args()

    binary_src = pathlib.Path(args.binary).resolve()
    repo_root = pathlib.Path(args.repo_root).resolve()

    if not binary_src.is_file():
        raise SystemExit(f"ERROR: binary not found: {binary_src}")
    if not repo_root.is_dir():
        raise SystemExit(f"ERROR: repo root not found: {repo_root}")

    validate_depot_entry(repo_root)
    validate_save_relay(repo_root)
    scan_r01_hygiene(repo_root)

    launch_dir = pathlib.Path(tempfile.mkdtemp(prefix="de_releasecheck_launch_")).resolve()
    data_dir = pathlib.Path(tempfile.mkdtemp(prefix="de_releasecheck_data_")).resolve()
    try:
        if is_inside(launch_dir, repo_root):
            raise SystemExit(f"ERROR: temp launch dir must be outside repo root: {launch_dir}")

        staged_binary = launch_dir / binary_src.name
        shutil.copy2(binary_src, staged_binary)
        if os.name != "nt":
            mode = staged_binary.stat().st_mode
            staged_binary.chmod(mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)

        launch_before = sorted(p.name for p in launch_dir.iterdir())
        if launch_before != [staged_binary.name]:
            raise SystemExit(f"ERROR: unexpected initial files in launch dir: {launch_before}")
        repo_before = snapshot_tree(repo_root)

        env = os.environ.copy()
        env["DEFENDING_EARTH_DATA_DIR"] = str(data_dir)
        env["XDG_DATA_HOME"] = str(data_dir)
        if os.name == "nt":
            env["APPDATA"] = str(data_dir)
            env["LOCALAPPDATA"] = str(data_dir)

        run_step(
            [str(staged_binary), "--bench", "4", "--seed", str(args.seed)],
            cwd=launch_dir,
            env=env,
            label="bench",
        )
        run_step(
            [str(staged_binary), "--bench-campaigns", "10", "--seed", str(args.seed)],
            cwd=launch_dir,
            env=env,
            label="bench-campaigns",
        )

        selftest_out = data_dir / "selftest_out.json"
        if os.environ.get("DISPLAY"):
            run_step(
                [str(staged_binary), "--self-test", str(selftest_out)],
                cwd=launch_dir,
                env=env,
                label="self-test",
            )
        elif args.with_selftest and shutil.which("xvfb-run"):
            run_step(
                ["xvfb-run", "-a", str(staged_binary), "--self-test", str(selftest_out)],
                cwd=launch_dir,
                env=env,
                label="self-test (xvfb-run)",
            )
        else:
            print("[releasecheck] skipping --self-test (no DISPLAY and xvfb-run not enabled/available)")

        if selftest_out.exists():
            selftest_data = json.loads(selftest_out.read_text(encoding="utf-8"))
            if selftest_data.get("passed") is not True:
                raise SystemExit(f"ERROR: self-test output did not report passed=true: {selftest_data}")
            print("[releasecheck] --self-test JSON reports passed=true")

        launch_after = sorted(p.name for p in launch_dir.iterdir())
        extra_in_launch = [name for name in launch_after if name != staged_binary.name]
        if extra_in_launch:
            raise SystemExit(
                f"ERROR: clean launch directory was polluted with extra entries: {extra_in_launch}"
            )

        repo_after = snapshot_tree(repo_root)
        repo_added = sorted(repo_after - repo_before)
        if repo_added:
            raise SystemExit(
                f"ERROR: repo root gained unexpected entries during releasecheck: {repo_added}"
            )

        print("[releasecheck] PASS: clean launch dir and repo root stayed spotless")
        return 0
    finally:
        shutil.rmtree(launch_dir, ignore_errors=True)
        shutil.rmtree(data_dir, ignore_errors=True)


if __name__ == "__main__":
    raise SystemExit(main())
