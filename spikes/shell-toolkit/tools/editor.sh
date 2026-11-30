#!/bin/sh
# The editor-window test: starts an X server of its own, the shell with XYN_SPIKE_EDITOR=1, and the probe in the
# shell's window. Usage: tools/editor.sh iced|egui [animate]. Needs Xvfb, and the release builds of both.
set -eu
kit=$1
here=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
# Xvfb picks a free display itself and writes its number when it is ready, so that the test never sends its
# presses and keys to a display that was already there.
Xvfb -displayfd 3 -screen 0 1280x800x24 -nolisten tcp 3>"$work/display" >"$work/x.log" 2>&1 &
server=$!
shell=
trap 'kill $shell $server 2>/dev/null || true; rm -rf "$work"' EXIT
tries=0
until [ -s "$work/display" ]; do
    tries=$((tries + 1))
    if ! kill -0 $server 2>/dev/null || [ $tries -gt 100 ]; then echo "Xvfb did not start"; cat "$work/x.log"; exit 2; fi
    sleep 0.1
done
display=:$(head -n 1 "$work/display")
unset WAYLAND_DISPLAY XYN_SPIKE_ANIMATE
if [ "${2:-}" = animate ]; then export XYN_SPIKE_ANIMATE=1; fi
DISPLAY=$display XYN_SPIKE_EDITOR=1 "$here/target/release/xyn-spike-mixer-$kit" >"$work/out" 2>"$work/log" &
shell=$!
tries=0
until grep -q "x11 window" "$work/out" 2>/dev/null; do
    tries=$((tries + 1))
    if [ $tries -gt 100 ]; then echo "the shell printed no window"; cat "$work/out" "$work/log"; exit 2; fi
    sleep 0.1
done
window=$(sed -n 's/^x11 window //p' "$work/out" | head -n 1)
echo "      $kit${2:+, meters moving}"
DISPLAY=$display "$here/target/release/xyn-spike-editor-probe" "$window" "$work/log"
