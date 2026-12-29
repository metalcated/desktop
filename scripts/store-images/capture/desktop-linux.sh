#!/bin/bash
# One screen of the desktop app on its sample mail, at 2x and at 9:41, on a virtual display.
#   desktop-linux.sh <binary> <out.png> <display number> [VAR=value...]
#   W=1920 H=1080 desktop-linux.sh target/debug/mirador wide.png 71 MIRADOR_THEME=light MIRADOR_OPEN=0 MIRADOR_READER=1
# Needs Xvfb, xdotool, faketime, ImageMagick and a Vulkan driver (VK_ICD_FILENAMES picks one).
# Give each run its own display number and several can go at once.
set -u
app=$(realpath "$1"); out=$2; display=$3; shift 3
W=${W:-1440}; H=${H:-900}
Xvfb ":$display" -screen 0 $((W * 2))x$((H * 2))x24 >/dev/null 2>&1 & server=$!
sleep 0.7
export DISPLAY=":$display"
home=$(mktemp -d)
env HOME="$home" XDG_RUNTIME_DIR="$home" GPUI_X11_SCALE_FACTOR=2 MIRADOR_DEMO=1 "$@" \
  faketime -f "@${AT:-$(date +%F) 09:41:00}" "$app" >"$home/log" 2>&1 & run=$!
window=
for _ in $(seq 10); do
  sleep 1
  window=$(xdotool search --onlyvisible --name . 2>/dev/null | head -1)
  [ -n "$window" ] && break
done
[ -n "$window" ] || { echo "no window: $(tail -1 "$home/log")" >&2; kill "$run" "$server"; exit 1; }
xdotool mousemove $((W * 2 - 3)) $((H * 2 - 3)) windowmove "$window" 0 0 windowsize "$window" $((W * 2)) $((H * 2))
sleep "${WAIT:-6}"
import -window root "$out"
pkill -P "$run" 2>/dev/null; kill "$run" "$server" 2>/dev/null
echo "$out"
