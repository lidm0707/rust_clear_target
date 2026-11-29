#!/bin/sh
# Run clear_gui on a virtual X11 display and capture a screenshot.
set -e
OUT_DIR=/out
SHOT=$OUT_DIR/gui_main.png

Xvfb :99 -screen 0 1440x900x24 &
XVFB_PID=$!
sleep 2

./target/release/clear_gui &
GUI_PID=$!

# Wait for the window and background scan to settle
sleep 25

# The only window on this virtual display is ours
import -window root "$SHOT"

kill $GUI_PID $XVFB_PID 2>/dev/null || true
ls -la "$SHOT"
echo "screenshot written to $SHOT"
