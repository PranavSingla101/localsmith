#!/bin/bash
# build.sh STAMP SIGN   — SIGN is a codesign identity, or "-" for ad-hoc. Builds ./LocalsmithTccProbe.app
set -e
cd "$(dirname "$0")"; STAMP=$1; SIGN=$2; APP=LocalsmithTccProbe.app
rm -rf $APP; mkdir -p $APP/Contents/MacOS
clang -O1 -DSTAMP="\"$STAMP\"" -o $APP/Contents/MacOS/probe probe.c
cp $APP/Contents/MacOS/probe $APP/Contents/MacOS/helper
cat > $APP/Contents/Info.plist <<PL
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>com.localsmith.tccprobe</string>
<key>CFBundleName</key><string>Localsmith TCC Probe</string>
<key>CFBundleExecutable</key><string>probe</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>1.0</string>
<key>LSUIElement</key><true/>
<key>NSDocumentsFolderUsageDescription</key><string>Stage 0.8 test: reads one test file in Documents.</string>
</dict></plist>
PL
codesign --force -s "$SIGN" -i com.localsmith.tccprobe.helper $APP/Contents/MacOS/helper
codesign --force -s "$SIGN" $APP
codesign -dr - $APP 2>&1 | grep designated
