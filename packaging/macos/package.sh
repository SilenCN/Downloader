#!/usr/bin/env bash
# 生成 macOS 安装包：Downloader.app / .dmg（拖拽安装）/ .pkg（双击安装）
# 用法: packaging/macos/package.sh <target> <version> <binary-path> [icon.png]
set -euo pipefail

TARGET="${1:?missing target triple}"
VERSION="${2:?missing version}"
BIN="${3:?missing binary path}"
ICON_PNG="${4:-crates/downloader-app/icons/icon.png}"

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

case "$TARGET" in
  x86_64-apple-darwin) ARCH="intel" ;;
  aarch64-apple-darwin) ARCH="arm64" ;;
  *) echo "Unsupported macOS target: $TARGET" >&2; exit 1 ;;
esac

for cmd in sips iconutil hdiutil pkgbuild codesign plutil; do
  command -v "$cmd" >/dev/null || { echo "Missing required command: $cmd" >&2; exit 1; }
done

APP_NAME="Downloader"
BUNDLE_ID="com.silencn.downloader"
STAGE="$(mktemp -d "${TMPDIR:-/tmp}/downloader-pkg.XXXXXX")"
trap 'rm -rf "$STAGE"' EXIT

APP="$STAGE/${APP_NAME}.app"
CONTENTS="$APP/Contents"
mkdir -p "$CONTENTS/MacOS" "$CONTENTS/Resources"

cp "$BIN" "$CONTENTS/MacOS/downloader-app"
chmod 755 "$CONTENTS/MacOS/downloader-app"
cp README.md "$CONTENTS/Resources/README.md"
cp -r chrome-extension "$CONTENTS/Resources/chrome-extension"
cp -r firefox-extension "$CONTENTS/Resources/firefox-extension"

# 从 512x512 PNG 生成 macOS icns
ICONSET="$STAGE/${APP_NAME}.iconset"
mkdir -p "$ICONSET"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$ICON_PNG" --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  sips -z "$double" "$double" "$ICON_PNG" --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$CONTENTS/Resources/${APP_NAME}.icns"
rm -rf "$ICONSET"

cat > "$CONTENTS/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>${APP_NAME}</string>
  <key>CFBundleDisplayName</key>
  <string>${APP_NAME}</string>
  <key>CFBundleIdentifier</key>
  <string>${BUNDLE_ID}</string>
  <key>CFBundleExecutable</key>
  <string>downloader-app</string>
  <key>CFBundleIconFile</key>
  <string>${APP_NAME}.icns</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key>
  <string>12.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSPrincipalClass</key>
  <string>NSApplication</string>
</dict>
</plist>
EOF
plutil -lint "$CONTENTS/Info.plist"

# 无 Apple Developer 证书时做 ad-hoc 签名，保证 bundle 结构完整
codesign --force --deep --sign - "$APP"

# 生成 .pkg（双击安装到 /Applications）
PKG="Downloader-${VERSION}-${ARCH}.pkg"
pkgbuild \
  --root "$STAGE" \
  --install-location /Applications \
  --identifier "${BUNDLE_ID}.pkg" \
  --version "$VERSION" \
  "$PKG"

# 生成 .dmg（拖入 Applications 安装）
DMG_DIR="$STAGE/dmg"
mkdir -p "$DMG_DIR"
cp -R "$APP" "$DMG_DIR/"
ln -s /Applications "$DMG_DIR/Applications"
DMG="Downloader-${VERSION}-${ARCH}.dmg"
hdiutil create -volname "${APP_NAME} ${VERSION}" -srcfolder "$DMG_DIR" -ov -format UDZO "$DMG"

ls -lh "$PKG" "$DMG"
