#!/usr/bin/env bash
set -euo pipefail

# Usage: ./packaging/macos/build_dmg.sh <binary_path> <arch_label> <version> <output_dir>
BIN_PATH="${1:?missing binary path}"
ARCH_LABEL="${2:-arm64}"
VERSION="${3:-0.1.0}"
OUT_DIR="${4:-dist}"

APP_NAME="ShareMouse-RS"
APP_BUNDLE="${OUT_DIR}/${APP_NAME}.app"
DMG_STAGING="${OUT_DIR}/dmg_staging_${ARCH_LABEL}"
DMG_PATH="${OUT_DIR}/${APP_NAME}-${VERSION}-macos-${ARCH_LABEL}.dmg"

rm -rf "${APP_BUNDLE}" "${DMG_STAGING}" "${DMG_PATH}"
mkdir -p "${APP_BUNDLE}/Contents/MacOS" "${APP_BUNDLE}/Contents/Resources" "${DMG_STAGING}"

cp "${BIN_PATH}" "${APP_BUNDLE}/Contents/MacOS/${APP_NAME}"
chmod +x "${APP_BUNDLE}/Contents/MacOS/${APP_NAME}"

cat > "${APP_BUNDLE}/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>${APP_NAME}</string>
    <key>CFBundleDisplayName</key>
    <string>ShareMouse-RS Pro</string>
    <key>CFBundleIdentifier</key>
    <string>io.sharemouse-rs.app</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleExecutable</key>
    <string>${APP_NAME}</string>
    <key>LSMinimumSystemVersion</key>
    <string>12.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSAccessibilityUsageDescription</key>
    <string>ShareMouse-RS requires Accessibility permission to capture and forward keyboard and mouse events across computers.</string>
</dict>
</plist>
EOF

# Ad-hoc sign so macOS Gatekeeper / Accessibility treats the bundle cleanly
if command -v codesign >/dev/null 2>&1; then
    codesign --force --deep --sign - "${APP_BUNDLE}" || true
fi

cp -R "${APP_BUNDLE}" "${DMG_STAGING}/"
ln -s /Applications "${DMG_STAGING}/Applications"

hdiutil create \
    -volname "ShareMouse-RS ${VERSION}" \
    -srcfolder "${DMG_STAGING}" \
    -ov \
    -format UDZO \
    "${DMG_PATH}"

rm -rf "${DMG_STAGING}"
echo "Created macOS installer: ${DMG_PATH}"
