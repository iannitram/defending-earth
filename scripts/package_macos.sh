#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-1.0.0-rc.1}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="${REPO_ROOT:-$(cd "${SCRIPT_DIR}/.." && pwd)}"
BINARY="${BINARY:-${REPO_ROOT}/target/release/defending_earth}"
OUT_DIR="${OUT_DIR:-${REPO_ROOT}/dist}"

if [[ ! -x "${BINARY}" ]]; then
  echo "ERROR: release binary not found or not executable: ${BINARY}" >&2
  exit 1
fi

for required in \
  "${REPO_ROOT}/assets/save-relay.json" \
  "${REPO_ROOT}/README.md" \
  "${REPO_ROOT}/CREDITS.md"; do
  if [[ ! -f "${required}" ]]; then
    echo "ERROR: required package file missing: ${required}" >&2
    exit 1
  fi
done

mkdir -p "${OUT_DIR}"
WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/defending-earth-macos-XXXXXX")"
trap 'rm -rf "${WORK_DIR}"' EXIT

APP_BUNDLE="${WORK_DIR}/DefendingEarth.app"
CONTENTS="${APP_BUNDLE}/Contents"
MACOS_DIR="${CONTENTS}/MacOS"
RESOURCES_DIR="${CONTENTS}/Resources"
ZIP_PATH="${OUT_DIR}/DefendingEarth-${VERSION}-macos.zip"

rm -rf "${ZIP_PATH}"
mkdir -p "${MACOS_DIR}" "${RESOURCES_DIR}"

cat > "${CONTENTS}/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>Defending Earth</string>
    <key>CFBundleDisplayName</key>
    <string>Defending Earth</string>
    <key>CFBundleIdentifier</key>
    <string>io.github.iannitram.defending-earth</string>
    <key>CFBundleExecutable</key>
    <string>defending_earth</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
EOF

cp "${BINARY}" "${MACOS_DIR}/defending_earth"
chmod 0755 "${MACOS_DIR}/defending_earth"
cp "${REPO_ROOT}/assets/save-relay.json" "${RESOURCES_DIR}/save-relay.json"
cp "${REPO_ROOT}/README.md" "${RESOURCES_DIR}/README.md"
cp "${REPO_ROOT}/CREDITS.md" "${RESOURCES_DIR}/CREDITS.md"
if [[ -f "${REPO_ROOT}/SPEC.md" ]]; then
  cp "${REPO_ROOT}/SPEC.md" "${RESOURCES_DIR}/SPEC.md"
fi

if command -v ditto >/dev/null 2>&1; then
  ditto -c -k --sequesterRsrc --keepParent "${APP_BUNDLE}" "${ZIP_PATH}"
elif command -v zip >/dev/null 2>&1; then
  (cd "${WORK_DIR}" && zip -r -y -q "${ZIP_PATH}" "DefendingEarth.app")
else
  python3 -P - "${WORK_DIR}" "${ZIP_PATH}" <<'PY'
import pathlib
import sys
import zipfile

work_dir = pathlib.Path(sys.argv[1])
zip_path = pathlib.Path(sys.argv[2])
bundle = work_dir / "DefendingEarth.app"

with zipfile.ZipFile(zip_path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
    for item in sorted(bundle.rglob("*")):
        if item.is_file():
            arcname = item.relative_to(work_dir).as_posix()
            info = zipfile.ZipInfo.from_file(item, arcname)
            info.external_attr = (item.stat().st_mode & 0xFFFF) << 16
            zf.writestr(info, item.read_bytes())
PY
fi

echo "Built macOS app bundle archive: ${ZIP_PATH}"
