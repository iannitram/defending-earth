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
WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/defending-earth-linux-XXXXXX")"
trap 'rm -rf "${WORK_DIR}"' EXIT

PORTABLE_DIR="${WORK_DIR}/DefendingEarth"
APPDIR="${OUT_DIR}/DefendingEarth.AppDir"
ZIP_PATH="${OUT_DIR}/DefendingEarth-${VERSION}-linux-x86_64.zip"
APPIMAGE_PATH="${OUT_DIR}/DefendingEarth-${VERSION}-linux-x86_64.AppImage"

rm -rf "${APPDIR}" "${ZIP_PATH}" "${APPIMAGE_PATH}"
mkdir -p "${PORTABLE_DIR}/assets"

cat > "${PORTABLE_DIR}/DefendingEarth.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=Defending Earth
Comment=Turn-based squad tactics and global defense campaign across Earth and the lunar far side.
Exec=defending_earth
Icon=defending-earth
Terminal=false
Categories=Game;StrategyGame;
EOF

cp "${BINARY}" "${PORTABLE_DIR}/defending_earth"
chmod 0755 "${PORTABLE_DIR}/defending_earth"
cp "${REPO_ROOT}/assets/save-relay.json" "${PORTABLE_DIR}/assets/save-relay.json"
cp "${REPO_ROOT}/README.md" "${PORTABLE_DIR}/README.md"
cp "${REPO_ROOT}/CREDITS.md" "${PORTABLE_DIR}/CREDITS.md"
if [[ -f "${REPO_ROOT}/SPEC.md" ]]; then
  cp "${REPO_ROOT}/SPEC.md" "${PORTABLE_DIR}/SPEC.md"
fi

if command -v zip >/dev/null 2>&1; then
  (cd "${WORK_DIR}" && zip -r -q "${ZIP_PATH}" "DefendingEarth")
else
  python3 -P - "${WORK_DIR}" "${ZIP_PATH}" <<'PY'
import pathlib
import sys
import zipfile

work_dir = pathlib.Path(sys.argv[1])
zip_path = pathlib.Path(sys.argv[2])
root = work_dir / "DefendingEarth"

with zipfile.ZipFile(zip_path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
    for item in sorted(root.rglob("*")):
        if item.is_file():
            arcname = item.relative_to(work_dir).as_posix()
            info = zipfile.ZipInfo.from_file(item, arcname)
            info.external_attr = (item.stat().st_mode & 0xFFFF) << 16
            zf.writestr(info, item.read_bytes())
PY
fi

mkdir -p \
  "${APPDIR}/usr/bin" \
  "${APPDIR}/usr/share/defending-earth" \
  "${APPDIR}/usr/share/applications" \
  "${APPDIR}/usr/share/icons/hicolor/scalable/apps" \
  "${APPDIR}/usr/share/doc/defending-earth"

cat > "${APPDIR}/AppRun" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
HERE="$(dirname "$(readlink -f "${0}")")"
exec "${HERE}/usr/bin/defending_earth" "$@"
EOF
chmod 0755 "${APPDIR}/AppRun"

cat > "${APPDIR}/defending-earth.svg" <<'EOF'
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256">
  <rect width="256" height="256" rx="40" fill="#0d1b2a"/>
  <circle cx="128" cy="128" r="78" fill="#1b4965" stroke="#62b6cb" stroke-width="8"/>
  <path d="M128 34 L152 96 L218 96 L165 135 L185 198 L128 160 L71 198 L91 135 L38 96 L104 96 Z" fill="#cae9ff" opacity="0.9"/>
</svg>
EOF

cp "${PORTABLE_DIR}/DefendingEarth.desktop" "${APPDIR}/DefendingEarth.desktop"
cp "${PORTABLE_DIR}/DefendingEarth.desktop" "${APPDIR}/usr/share/applications/DefendingEarth.desktop"
cp "${APPDIR}/defending-earth.svg" "${APPDIR}/usr/share/icons/hicolor/scalable/apps/defending-earth.svg"
cp "${BINARY}" "${APPDIR}/usr/bin/defending_earth"
chmod 0755 "${APPDIR}/usr/bin/defending_earth"
cp "${REPO_ROOT}/assets/save-relay.json" "${APPDIR}/usr/share/defending-earth/save-relay.json"
cp "${REPO_ROOT}/README.md" "${APPDIR}/usr/share/doc/defending-earth/README.md"
cp "${REPO_ROOT}/CREDITS.md" "${APPDIR}/usr/share/doc/defending-earth/CREDITS.md"
if [[ -f "${REPO_ROOT}/SPEC.md" ]]; then
  cp "${REPO_ROOT}/SPEC.md" "${APPDIR}/usr/share/doc/defending-earth/SPEC.md"
fi

for appdir_req in \
  "${APPDIR}/AppRun" \
  "${APPDIR}/DefendingEarth.desktop" \
  "${APPDIR}/defending-earth.svg" \
  "${APPDIR}/usr/bin/defending_earth" \
  "${APPDIR}/usr/share/defending-earth/save-relay.json"; do
  if [[ ! -e "${appdir_req}" ]]; then
    echo "ERROR: AppDir verification failed, missing: ${appdir_req}" >&2
    exit 1
  fi
done

if command -v appimagetool >/dev/null 2>&1; then
  ARCH=x86_64 appimagetool --no-appstream "${APPDIR}" "${APPIMAGE_PATH}"
  echo "Built AppImage: ${APPIMAGE_PATH}"
else
  echo "appimagetool not found; verified AppDir structure at ${APPDIR}"
fi

echo "Built Linux portable archive: ${ZIP_PATH}"
