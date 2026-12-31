#!/bin/bash
# run.sh <ios clone> <out folder>: builds once, then runs the unit tests and the tour on
# simulators of its own, side by side. Pictures and logs go in <out folder>. The tour's files
# are kept out of git in that clone.
set -u
HERE=$(cd "$(dirname "$0")" && pwd); mkdir -p "$2/shots"; OUT=$(cd "$2" && pwd); cd "$1" || exit 1
mkdir -p PhoneTour; cp "$HERE/PhoneTour.swift" PhoneTour/; cp "$HERE/tour.yml" .
for f in PhoneTour/ tour.yml; do grep -qxF "$f" .git/info/exclude || echo "$f" >> .git/info/exclude; done
xcodegen --quiet --spec tour.yml || exit 1

DD=$PWD/build/tour
sim() { # name, device type: this script's own simulator
  xcrun simctl list devices | grep -F "$1 (" | grep -oE '[0-9A-F-]{36}' | head -1 | grep . || xcrun simctl create "$1" "$2"
}
A=$(sim "Phone Tour A" "iPhone 17 Pro"); B=$(sim "Phone Tour B" "iPhone 17 Pro"); C=$(sim "Phone Tour C" "iPhone 17 Pro"); I=$(sim "Phone Tour iPad" "${IPAD:-iPad mini (A17 Pro)}")
echo "simulators: $A $B $C $I"
for s in $A $B $C $I; do xcrun simctl boot "$s" 2>/dev/null; done

build() { xcodebuild build-for-testing -project Nimbra.xcodeproj -scheme "$1" -destination "id=$A" -derivedDataPath "$DD" > "$OUT/build-$1.log" 2>&1 || { grep -h "error:" "$OUT/build-$1.log" | sort -u | head -40; exit 1; }; }
build Tour; build Nimbra
grep -h "warning:" "$OUT"/build-*.log | grep -E "/(Nimbra|NimbraTests)/" | sort -u > "$OUT/warnings.txt"
echo "built; warnings in the app's own files: $(wc -l < "$OUT/warnings.txt" | tr -d ' ')"

test() { # name, scheme, simulator, tag, tests...
  local name=$1 scheme=$2 id=$3 tag=$4; shift 4
  TEST_RUNNER_SHOTS="$OUT/shots" TEST_RUNNER_TAG="$tag" xcodebuild test-without-building -project Nimbra.xcodeproj -scheme "$scheme" \
    -destination "id=$id" -derivedDataPath "$DD" -parallel-testing-enabled NO "$@" > "$OUT/test-$name.log" 2>&1
  echo "$name: exit $?"
}
T=-only-testing:PhoneTour/PhoneTour
test unit Nimbra "$C" unit &
test slim Tour "$A" phone $T/test1SlimSidebar $T/test2SlimSelecting $T/test3SlimHeldName $T/test4SlimSpacesAndGatekeeper &
test rest Tour "$B" phone $T/test5Sidebar $T/test6BottomBar $T/test7Settings $T/test8Looks &
test ipad Tour "$I" ipad $T/test9IPad &
wait
grep -hE "error: |Executed [0-9]+ tests|Test run with|✘|TEST (EXECUTE )?(SUCCEEDED|FAILED)" "$OUT"/test-*.log | sort -u | head -60
