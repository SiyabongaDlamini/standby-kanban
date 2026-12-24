#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-0.2.0}"
APP_NAME="StandBy Kanban"
APP_BUNDLE="dist/StandByKanban.app"
BIN_NAME="standby-kanban"
DMG_NAME="dist/StandByKanban-${VERSION}.dmg"

echo "Building ${APP_NAME} release binary..."
cargo build --release --offline

echo "Assembling ${APP_BUNDLE}..."
mkdir -p dist
rm -rf "${APP_BUNDLE}"
mkdir -p "${APP_BUNDLE}/Contents/MacOS" "${APP_BUNDLE}/Contents/Resources"
cp "target/release/${BIN_NAME}" "${APP_BUNDLE}/Contents/MacOS/${BIN_NAME}"
chmod +x "${APP_BUNDLE}/Contents/MacOS/${BIN_NAME}"

cat > "${APP_BUNDLE}/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleExecutable</key>
    <string>${BIN_NAME}</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>com.local.standby-kanban</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>${APP_NAME}</string>
    <key>CFBundleDisplayName</key>
    <string>${APP_NAME}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleVersion</key>
    <string>2</string>
    <key>LSMinimumSystemVersion</key>
    <string>13.0</string>
    <key>LSUIElement</key>
    <true/>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key>
    <true/>
</dict>
</plist>
EOF

echo "Generating AppIcon.icns..."
ICON_TMP="$(mktemp -d)"
trap 'rm -rf "${ICON_TMP}" "${DMG_STAGE:-}"' EXIT

"${APP_BUNDLE}/Contents/MacOS/${BIN_NAME}" --render-icon "${ICON_TMP}/icon_512x512@2x.png"
sips -z 16 16   "${ICON_TMP}/icon_512x512@2x.png" --out "${ICON_TMP}/icon_16x16.png" >/dev/null
sips -z 32 32   "${ICON_TMP}/icon_512x512@2x.png" --out "${ICON_TMP}/icon_16x16@2x.png" >/dev/null
sips -z 32 32   "${ICON_TMP}/icon_512x512@2x.png" --out "${ICON_TMP}/icon_32x32.png" >/dev/null
sips -z 64 64   "${ICON_TMP}/icon_512x512@2x.png" --out "${ICON_TMP}/icon_32x32@2x.png" >/dev/null
sips -z 128 128 "${ICON_TMP}/icon_512x512@2x.png" --out "${ICON_TMP}/icon_128x128.png" >/dev/null
sips -z 256 256 "${ICON_TMP}/icon_512x512@2x.png" --out "${ICON_TMP}/icon_128x128@2x.png" >/dev/null
sips -z 256 256 "${ICON_TMP}/icon_512x512@2x.png" --out "${ICON_TMP}/icon_256x256.png" >/dev/null
sips -z 512 512 "${ICON_TMP}/icon_512x512@2x.png" --out "${ICON_TMP}/icon_256x256@2x.png" >/dev/null
sips -z 512 512 "${ICON_TMP}/icon_512x512@2x.png" --out "${ICON_TMP}/icon_512x512.png" >/dev/null

python3 - "${ICON_TMP}" "${APP_BUNDLE}/Contents/Resources/AppIcon.icns" <<'PY'
import pathlib, struct, sys
d = pathlib.Path(sys.argv[1])
out_path = pathlib.Path(sys.argv[2])
mapping = [
    (b"icp4", "icon_16x16.png"),
    (b"ic11", "icon_16x16@2x.png"),
    (b"icp5", "icon_32x32.png"),
    (b"ic12", "icon_32x32@2x.png"),
    (b"ic07", "icon_128x128.png"),
    (b"ic13", "icon_128x128@2x.png"),
    (b"ic08", "icon_256x256.png"),
    (b"ic14", "icon_256x256@2x.png"),
    (b"ic09", "icon_512x512.png"),
    (b"ic10", "icon_512x512@2x.png"),
]
chunks = bytearray()
for tag, name in mapping:
    data = (d / name).read_bytes()
    chunks += tag + struct.pack(">I", len(data) + 8) + data
out_path.write_bytes(b"icns" + struct.pack(">I", len(chunks) + 8) + bytes(chunks))
PY

codesign --force --deep --sign - "${APP_BUNDLE}" 2>/dev/null || true

echo "Creating ${DMG_NAME}..."
DMG_STAGE="$(mktemp -d)"
cp -R "${APP_BUNDLE}" "${DMG_STAGE}/StandByKanban.app"
ln -s /Applications "${DMG_STAGE}/Applications"
rm -f "${DMG_NAME}"
hdiutil create -volname "${APP_NAME}" -srcfolder "${DMG_STAGE}" -ov -format UDZO "${DMG_NAME}"

echo "Done: ${DMG_NAME}"
