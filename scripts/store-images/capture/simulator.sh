#!/bin/bash
# The iPhone's or iPad's screens on the built-in sample mail, in light and in dark, at 9:41. On a Mac.
#   simulator.sh <name or id of a simulator> <Mirador.app built for the simulator, Debug> <output folder> iphone|ipad
# Uses the simulator it is given, takes the app off it and shuts it down after (KEEP=1: leaves both);
# ONLY="inbox month" takes just those; an iPad has to lie on its side first
# (Simulator: Device, Rotate Left), or its pictures come out upright, and to show apps full screen
# (its Settings, Multitasking & Gestures), or each has a mark for resizing in the corner.
# The calendar's week opens at the present time: SIMCTL_CHILD_TZ=<zone where it is about noon> shows the working day.
set -euo pipefail
device=$1; app=$2; out=$3; kind=$4
id=$(/usr/libexec/PlistBuddy -c 'Print CFBundleIdentifier' "$app/Info.plist")
mkdir -p "$out"
xcrun simctl boot "$device" 2>/dev/null || true
xcrun simctl bootstatus "$device" >/dev/null
trap 'xcrun simctl status_bar "$device" clear; xcrun simctl ui "$device" appearance light
  [ -n "${KEEP:-}" ] || { xcrun simctl uninstall "$device" "$id"; xcrun simctl shutdown "$device"; }' EXIT
xcrun simctl status_bar "$device" override --time 9:41 --batteryState discharging --batteryLevel 100 \
  --wifiBars 3 --cellularMode active --cellularBars 4 --operatorName ''
xcrun simctl install "$device" "$app"

picture() { # where a text cursor blinks (CURSOR=1), the smallest of eight: the one without it
  local file=$1 n
  xcrun simctl io "$device" screenshot --type=png "$file" 2>/dev/null
  [ -n "${CURSOR:-}" ] || return 0
  for n in 1 2 3 4 5 6 7; do
    sleep 0.1; xcrun simctl io "$device" screenshot --type=png "$file.new" 2>/dev/null
    if [ "$(stat -f %z "$file.new")" -lt "$(stat -f %z "$file")" ]; then mv "$file.new" "$file"; else rm "$file.new"; fi
  done
}

shot() { # <name> <launch arguments...>
  local name=$1 mode; shift
  [ -z "${ONLY:-}" ] || case " $ONLY " in *" $name "*) ;; *) return 0 ;; esac
  for mode in light dark; do
    xcrun simctl ui "$device" appearance "$mode"
    xcrun simctl launch --terminate-running-process "$device" "$id" -SignedIn YES -FocusedInbox YES -Gatekeeper YES "$@" >/dev/null
    sleep "${WAIT:-6}"
    picture "$out/$kind-$name$([ $mode = dark ] && echo -dark || true).png"
  done
  echo "$kind-$name"
}
if [ "$kind" = ipad ]; then
  shot inbox -EveryAccount YES
  shot thread -EveryAccount YES -OpenThread first
  shot week -Tab calendar -Calendar.Span week
  shot month -Tab calendar -Calendar.Span month
else
  shot inbox -EveryAccount YES # else the first start alone shows every account
  shot month -Tab calendar -Calendar.Span month
  shot sidebar -ShowSidebar YES
  shot thread -OpenThread first
  CURSOR=1 shot filter -Present settings -SettingsScreen new-filter
  shot appearance -Present settings -SettingsScreen appearance
fi
