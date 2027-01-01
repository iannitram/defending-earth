#!/usr/bin/env bash
# Regenerate all Blender source renders, ribbons, rigged DEM1 v1 binaries, and verify.
# Usage:
#   scripts/rebuild_blender_assets.sh
#   BLENDER=/path/to/blender DEM_OUT_DIR=target/dem_models RENDER_SHEET=1 scripts/rebuild_blender_assets.sh

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BLENDER="${BLENDER:-blender}"
DEM_OUT_DIR="${DEM_OUT_DIR:-${REPO_ROOT}/target/dem_models}"
MPFB_VERSION="v2.0.18"
MPFB_DIR="${REPO_ROOT}/source_assets/mpfb2_cc0"
RENDER_SHEET="${RENDER_SHEET:-0}"

echo "[rebuild] Repo root: ${REPO_ROOT}"
echo "[rebuild] Blender:   ${BLENDER}"
echo "[rebuild] DEM out:   ${DEM_OUT_DIR}"

# 1. Fetch MPFB2 v2.0.18 CC0 data (3dobjs, targets, mesh_metadata, LICENSE*) if absent.
if [ ! -d "${MPFB_DIR}/3dobjs" ] || [ ! -d "${MPFB_DIR}/targets" ] || [ ! -d "${MPFB_DIR}/mesh_metadata" ]; then
  echo "[rebuild] Fetching MPFB2 ${MPFB_VERSION} CC0 assets into ${MPFB_DIR} ..."
  mkdir -p "${MPFB_DIR}"
  TMP_DIR="$(mktemp -d)"
  trap 'rm -rf "${TMP_DIR}"' EXIT
  TAR_URL="https://github.com/makehumancommunity/mpfb2/archive/refs/tags/${MPFB_VERSION}.tar.gz"
  curl -fsSL "${TAR_URL}" -o "${TMP_DIR}/mpfb2.tar.gz"
  tar -xzf "${TMP_DIR}/mpfb2.tar.gz" -C "${TMP_DIR}"
  SRC_ROOT="$(find "${TMP_DIR}" -maxdepth 1 -type d -name 'mpfb2-*' | head -n 1)"
  if [ -z "${SRC_ROOT}" ]; then
    echo "ERROR: extracted MPFB2 archive directory not found" >&2
    exit 1
  fi
  DATA_SRC="${SRC_ROOT}/src/mpfb/data"
  if [ ! -d "${DATA_SRC}" ]; then
    DATA_SRC="${SRC_ROOT}"
  fi
  for sub in 3dobjs targets mesh_metadata; do
    if [ -d "${DATA_SRC}/${sub}" ]; then
      rm -rf "${MPFB_DIR:?}/${sub}"
      cp -R "${DATA_SRC}/${sub}" "${MPFB_DIR}/${sub}"
    fi
  done
  find "${SRC_ROOT}" -maxdepth 4 -type f \( -iname 'LICENSE*' -o -iname 'COPYING*' \) -exec cp {} "${MPFB_DIR}/" \;
  PY_COUNT="$(find "${MPFB_DIR}" -type f -name '*.py' | wc -l | tr -d ' ')"
  if [ "${PY_COUNT}" -ne 0 ]; then
    echo "ERROR: expected 0 .py files in ${MPFB_DIR}, found ${PY_COUNT}" >&2
    exit 1
  fi
  rm -rf "${TMP_DIR}"
  trap - EXIT
  echo "[rebuild] MPFB2 CC0 fetch complete (0 .py files verified)."
else
  PY_COUNT="$(find "${MPFB_DIR}" -type f -name '*.py' | wc -l | tr -d ' ')"
  if [ "${PY_COUNT}" -ne 0 ]; then
    echo "ERROR: expected 0 .py files in ${MPFB_DIR}, found ${PY_COUNT}" >&2
    exit 1
  fi
  echo "[rebuild] MPFB2 CC0 assets already present (0 .py files verified)."
fi

# 2. Rebuild ribbon PNGs.
RIBBON_SCRIPT="${REPO_ROOT}/source_assets/ribbons/build.py"
if [ -f "${RIBBON_SCRIPT}" ]; then
  echo "[rebuild] Rebuilding ribbon PNGs ..."
  python3 "${RIBBON_SCRIPT}"
else
  echo "[rebuild] Skipping ribbons (${RIBBON_SCRIPT} not present)."
fi

# 3. Run build.py + render.py for taker, builder, and soldier assets.
ASSET_DIRS=(
  "source_assets/blender/creatures/taker"
  "source_assets/blender/creatures/builder"
  "source_assets/blender/soldier/head"
  "source_assets/blender/soldier/portraits"
  "source_assets/blender/soldier/dress"
  "source_assets/blender/soldier/body_kit"
)

for rel in "${ASSET_DIRS[@]}"; do
  dir="${REPO_ROOT}/${rel}"
  if [ -f "${dir}/build.py" ]; then
    echo "[rebuild] Building ${rel} ..."
    "${BLENDER}" -b --factory-startup --python-exit-code 1 --python "${dir}/build.py"
  else
    echo "[rebuild] Skipping ${rel}/build.py (not present)."
  fi
  if [ -f "${dir}/render.py" ]; then
    echo "[rebuild] Rendering ${rel} ..."
    "${BLENDER}" -b --factory-startup --python-exit-code 1 --python "${dir}/render.py"
  else
    echo "[rebuild] Skipping ${rel}/render.py (not present)."
  fi
done

# 4. Run rig_all.py to bake all 11 rigged .dem binaries + rig_manifest.json.
echo "[rebuild] Rigging and exporting all 11 units to ${DEM_OUT_DIR} ..."
mkdir -p "${DEM_OUT_DIR}"
RIG_ARGS=(--blender "${BLENDER}" --out-dir "${DEM_OUT_DIR}")
if [ "${RENDER_SHEET}" = "1" ]; then
  RIG_ARGS+=(--render-sheet)
fi
python3 "${REPO_ROOT}/source_assets/blender/creatures/rig_all.py" "${RIG_ARGS[@]}"

# 5. Verify scale metrics and run Rust tests (including dem_assets_smoke).
echo "[rebuild] Running check_sizes.py ..."
python3 "${REPO_ROOT}/source_assets/scale/check_sizes.py"

echo "[rebuild] Running cargo test ..."
(cd "${REPO_ROOT}" && DE_DEM_REQUIRE_ALL=1 DE_DEM_ASSET_DIR="${DEM_OUT_DIR}" cargo test)

echo "[rebuild] Done."
