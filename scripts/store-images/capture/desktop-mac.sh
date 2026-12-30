#!/bin/bash
# The Mac app's own window on the built-in sample mail, in light and in dark, without its shadow.
#   desktop-mac.sh <mirador binary, built and signed> <output folder>
# The mouse pointer rests beside the window meanwhile (over it, a row would look pointed at) and goes
# back after; so it stops when the Mac is in use. The pictures have the screen's own pixels: for sharp
# ones the Mac needs a Retina screen (on a 1x screen the window is 1480 x 921 pixels).
# The first window is sometimes one point taller than the rest: compare the sizes, and take that screen again
# (ONLY=inbox) until light and dark are the same.
# It opens and closes windows on the screen for about a minute. The terminal needs macOS's leave to
# record the screen (System Settings, Privacy & Security). It never opens a real mailbox: MIRADOR_DEMO=1,
# and its home is an empty folder of its own, so the settings and the window's size are the first start's.
set -euo pipefail
app=$1; out=$2; mkdir -p "$out"
pointer() { # "rest" beside the window (prints where it was; fails when the Mac is in use), or back to <x> <y>
  /usr/bin/swift - "$@" <<'S'
import CoreGraphics
import Foundation
let a = CommandLine.arguments
if a[1] == "rest" {
    let idle = CGEventSource.secondsSinceLastEventType(.hidSystemState, eventType: CGEventType(rawValue: ~0)!)
    guard idle > 60 else { print("in use"); exit(1) }
    let at = CGEvent(source: nil)!.location, screen = CGDisplayBounds(CGMainDisplayID())
    print(at.x, at.y)
    CGWarpMouseCursorPosition(CGPoint(x: screen.maxX - 40, y: screen.midY))
} else { CGWarpMouseCursorPosition(CGPoint(x: Double(a[1])!, y: Double(a[2])!)) }
S
}
was=$(pointer rest) || { echo "the Mac is in use: try again later" >&2; exit 1; }
home=$(mktemp -d); trap 'rm -rf "$home"; pointer $was' EXIT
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
front() { # brings the process <pid> to the front (behind another app its window's buttons are gray); fails when macOS doesn't let it
  /usr/bin/swift - "$1" <<'S'
import AppKit
guard let app = NSRunningApplication(processIdentifier: pid_t(CommandLine.arguments[1])!) else { exit(1) }
for _ in 0..<20 {
    if NSWorkspace.shared.frontmostApplication?.processIdentifier == app.processIdentifier { exit(0) }
    app.activate(options: [.activateAllWindows])
    RunLoop.current.run(until: Date().addingTimeInterval(0.1))
}
exit(1)
S
}
picture() { # the window <number> into <file>; where a text cursor blinks (CURSOR=1), the smallest of eight
  local n
  screencapture -x -o -l "$1" "$2"
  [ -n "${CURSOR:-}" ] || return 0
  for n in 1 2 3 4 5 6 7; do
    sleep 0.1; screencapture -x -o -l "$1" "$home/new.png"
    [ "$(stat -f %z "$home/new.png")" -ge "$(stat -f %z "$2")" ] || cp "$home/new.png" "$2"
  done
}
# ONLY="palette" takes just that one.
for screen in ${ONLY:-inbox calendar palette}; do for theme in light dark; do
  extra=(); [ $screen = calendar ] && extra=(MIRADOR_SCREEN=calendar-week); [ $screen = palette ] && extra=(MIRADOR_SCREEN=palette)
  env HOME="$home" MIRADOR_DEMO=1 MIRADOR_THEME=$theme MIRADOR_OPEN=0 MIRADOR_READER=1 ${extra[@]+"${extra[@]}"} "$app" >"$home/log" 2>&1 & pid=$!
  sleep "${WAIT:-5}"
  number=
  if front $pid; then sleep 0.5; number=$(window $pid); else echo "$screen $theme stayed behind another app" >&2; fi
  name="$out/mac-$screen$([ $theme = dark ] && echo -dark || true).png"
  CURSOR=; [ $screen = palette ] && CURSOR=1
  [ -n "$number" ] && picture "$number" "$name" && echo "$name" || echo "no window for $screen $theme: $(tail -1 "$home/log")" >&2
  kill $pid; wait $pid 2>/dev/null || true
done; done
