#!/bin/bash
# The iPhone's or iPad's screens on the built-in sample mail, in light and in dark, at 9:41. On a Mac.
#   simulator.sh <name or id of a simulator> <Mirador.app built for the simulator, Debug> <output folder> iphone|ipad
# Uses the simulator it is given and shuts it down after; an iPad has to lie on its side first
# (Simulator: Device, Rotate Left), or its pictures come out upright.
set -euo pipefail
device=$1; app=$2; out=$3; kind=$4
id=$(/usr/libexec/PlistBuddy -c 'Print CFBundleIdentifier' "$app/Info.plist")
mkdir -p "$out"
xcrun simctl boot "$device" 2>/dev/null || true
xcrun simctl bootstatus "$device" >/dev/null
trap 'xcrun simctl status_bar "$device" clear; xcrun simctl ui "$device" appearance light; xcrun simctl shutdown "$device"' EXIT
xcrun simctl status_bar "$device" override --time 9:41 --batteryState charged --batteryLevel 100 \
  --wifiBars 3 --cellularMode active --cellularBars 4 --operatorName ''
xcrun simctl install "$device" "$app"

shot() { # <name> <launch arguments...>
  local name=$1 mode; shift
  for mode in light dark; do
    xcrun simctl ui "$device" appearance "$mode"
    xcrun simctl launch --terminate-running-process "$device" "$id" -SignedIn YES -FocusedInbox YES -Gatekeeper YES "$@" >/dev/null
    sleep "${WAIT:-6}"
    xcrun simctl io "$device" screenshot --type=png "$out/$kind-$name$([ $mode = dark ] && echo -dark || true).png" 2>/dev/null
  done
  echo "$kind-$name"
}
if [ "$kind" = ipad ]; then
  shot inbox -OpenThread first
  shot week -Tab calendar -Calendar.Span week
  shot month -Tab calendar -Calendar.Span month
else
  shot inbox
  shot month -Tab calendar -Calendar.Span month
  shot sidebar -ShowSidebar YES
  shot thread -OpenThread first
  shot filter -Present settings -SettingsScreen new-filter
  shot appearance -Present settings -SettingsScreen appearance
fi
