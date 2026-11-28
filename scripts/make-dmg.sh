#!/usr/bin/env bash
# Package the bundled .app into a DMG
# Usage: make-dmg.sh "<app name>" <version>
set -euo pipefail

APP_NAME="${1:?app name required}"
VERSION="${2:?version required}"

mkdir -p dist
DMG="dist/${APP_NAME}-${VERSION}-macos.dmg"
rm -f "$DMG"

hdiutil create -volname "$APP_NAME" \
  -srcfolder "dist/${APP_NAME}.app" \
  -ov -format UDZO "$DMG"

echo "created ${DMG}"
