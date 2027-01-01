#!/bin/bash
# Builds build/Localsmith.app from the release Swift program and Rust core, and signs it.
# Signing uses your Apple Development certificate, never ad-hoc, so macOS's Documents
# permission survives rebuilds (docs/backend/2-FILES.md). SIGN_ID picks another identity.
# SIGN=none skips signing and builds build/unsigned/Localsmith.app instead, so it never replaces
# the signed app; only CI uses it, and that app is never opened.
set -euo pipefail
cd "$(dirname "$0")/.."
APP=build/Localsmith.app
[ "${SIGN:-}" = "none" ] && APP=build/unsigned/Localsmith.app
ID=com.localsmith.app

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp app/.build/release/Localsmith "$APP/Contents/MacOS/Localsmith"
cp core/target/release/localsmith-core "$APP/Contents/MacOS/localsmith-core"
cp app/Resources/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"
# The model engine that comes with the app, downloaded once and checked; signed over, not re-signed.
python3 scripts/engine.py "$APP/Contents/Resources/engine"
cp CREDITS.md "$APP/Contents/Resources/CREDITS.md"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' core/Cargo.toml | head -1)
cat > "$APP/Contents/Info.plist" <<PL
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$ID</string>
<key>CFBundleName</key><string>Localsmith</string>
<key>CFBundleExecutable</key><string>Localsmith</string>
<key>CFBundleIconFile</key><string>AppIcon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$VERSION</string>
<key>CFBundleVersion</key><string>$VERSION</string>
<key>LSMinimumSystemVersion</key><string>26.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PL

if [ "${SIGN:-}" = "none" ]; then
    echo "bundle: $APP built, not signed (SIGN=none)"; exit 0
fi
SIGN_ID=${SIGN_ID:-$(security find-identity -v -p codesigning | sed -n 's/.*"\(Apple Development: [^"]*\)".*/\1/p' | head -1)}
if [ -z "$SIGN_ID" ] || [ "$SIGN_ID" = "-" ]; then
    echo "bundle: no Apple Development certificate found; ad-hoc signing is not allowed" >&2; exit 1
fi
# Hardened runtime (GUARDRAILS section 20). The core is signed first, as its own program.
codesign --force --options runtime --timestamp=none -s "$SIGN_ID" -i "$ID.core" "$APP/Contents/MacOS/localsmith-core"
codesign --force --options runtime --timestamp=none -s "$SIGN_ID" "$APP"
codesign --verify --strict "$APP"
echo "bundle: $APP signed by $SIGN_ID"
