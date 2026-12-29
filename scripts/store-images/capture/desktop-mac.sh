#!/bin/bash
# The Mac app's own window on the built-in sample mail, in light and in dark, without its shadow.
#   desktop-mac.sh <mirador binary, built and signed> <output folder>
# It opens and closes windows on the screen for about a minute. The terminal needs macOS's leave to
# record the screen (System Settings, Privacy & Security). It never opens a real mailbox: MIRADOR_DEMO=1,
# and its home is an empty folder of its own, so the settings and the window's size are the first start's.
set -euo pipefail
app=$1; out=$2; mkdir -p "$out"
home=$(mktemp -d); trap 'rm -rf "$home"' EXIT
window() { # the number of the first ordinary window of the process <pid>
  /usr/bin/swift - "$1" <<'S'
import CoreGraphics
let pid = Int(CommandLine.arguments[1])!
let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as! [[String: Any]]
for w in all where w[kCGWindowOwnerPID as String] as? Int == pid && w[kCGWindowLayer as String] as? Int == 0 {
    print(w[kCGWindowNumber as String]!); break
}
S
}
for screen in inbox calendar palette; do for theme in light dark; do
  extra=(); [ $screen = calendar ] && extra=(MIRADOR_SCREEN=calendar-week); [ $screen = palette ] && extra=(MIRADOR_SCREEN=palette)
  env HOME="$home" MIRADOR_DEMO=1 MIRADOR_THEME=$theme MIRADOR_OPEN=0 MIRADOR_READER=1 ${extra[@]+"${extra[@]}"} "$app" >"$home/log" 2>&1 & pid=$!
  sleep "${WAIT:-5}"
  number=$(window $pid)
  name="$out/mac-$screen$([ $theme = dark ] && echo -dark || true).png"
  [ -n "$number" ] && screencapture -x -o -l "$number" "$name" && echo "$name" || echo "no window for $screen $theme: $(tail -1 "$home/log")" >&2
  kill $pid; wait $pid 2>/dev/null || true
done; done
