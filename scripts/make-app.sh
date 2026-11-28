#!/usr/bin/env bash
# Bundle the GUI binary into a macOS .app
# Usage: make-app.sh "<app name>" <binary> <version>
set -euo pipefail

APP_NAME="${1:?app name required}"
BIN="${2:?binary path required}"
VERSION="${3:?version required}"

APP_DIR="dist/${APP_NAME}.app"
CONTENTS="${APP_DIR}/Contents"
MACOS="${CONTENTS}/MacOS"
RESOURCES="${CONTENTS}/Resources"

mkdir -p "$MACOS" "$RESOURCES"
cp "$BIN" "$MACOS/clear_gui"
chmod +x "$MACOS/clear_gui"

cp packaging/Info.plist "$CONTENTS/Info.plist"

# Fill in app-specific values
sed -i.bak \
  -e "s|__APP_NAME__|${APP_NAME}|g" \
  -e "s|__VERSION__|${VERSION}|g" \
  "$CONTENTS/Info.plist"
rm -f "$CONTENTS/Info.plist.bak"

# Ad-hoc signature so Gatekeeper accepts local execution
codesign --force --deep --sign - "$APP_DIR"

echo "bundled ${APP_DIR}"
