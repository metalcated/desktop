#!/usr/bin/env bash
# Builds a Mac release into dist/: ./scripts/build-macos-release.sh [--skip-intel] [--prebuilt]
#
# The version is Cargo.toml's. In order, stopping at the first problem:
#   1. builds Mirador.app, signs it for distribution, notarizes and staples it
#   2. packs Mirador-<version>.dmg, signs, notarizes and staples that too, and a copy
#      named Mirador.dmg, and latest.json: the update feed github.com/metalcated/mirador-desktop/releases/latest/download/latest.json serves
#   3. the same for Intel Macs: Mirador-Intel-<version>.dmg, a copy named Mirador-Intel.dmg,
#      and latest-intel.json
#      (--skip-intel leaves it out)
#   4. SHA256SUMS.txt for the disk images
#
# --prebuilt signs the apps already in target/bundle/ and target/bundle-x86_64-apple-darwin/
# instead of building them: the workflow builds them unsigned in a job without the signing
# key (MIRADOR_SKIP_SIGN=1 scripts/bundle-macos.sh) and signs them here, in one with it.
#
# The release workflow (.github/workflows/macos.yml) runs it on GitHub's Macs, from the
# release tag; `scripts/release --local` runs it on this Mac. Either way it needs a
# Developer ID Application certificate in a keychain, a way to notarize
# (scripts/notarize-macos.sh), MIRADOR_POSTHOG_KEY and the sign-in clients
# (scripts/bundle-macos.sh).
set -euo pipefail
cd "$(dirname "$0")/.."

fail() { printf '\033[31m%s\033[0m\n' "$*" >&2; exit 1; }
say() { printf '\n\033[1m%s\033[0m\n' "$*"; }

SKIP_INTEL=0
PREBUILT=0
for arg in "$@"; do
  case "$arg" in
    --skip-intel) SKIP_INTEL=1 ;;
    --prebuilt) PREBUILT=1 ;;
    *) fail "Unknown option: $arg" ;;
  esac
done

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
TAG="v$VERSION"
[ -n "${MIRADOR_POSTHOG_KEY:-}" ] || fail "MIRADOR_POSTHOG_KEY is not set (see docs/releasing.md)."
export MIRADOR_RELEASE=1
mkdir -p dist

# An update manifest for the disk image $1: the app still checks the download's signature.
manifest() {
  python3 - "$VERSION" "$TAG" "$(basename "$1")" "$(shasum -a 256 "$1" | cut -d' ' -f1)" <<'PY'
import json, sys
version, tag, name, sha = sys.argv[1:5]
# The repo's own address. 0.1.5 and newer download from it; 0.1.4 and older only from the
# old one (luangjokaj/nimbra), so 0.1.5's manifest kept that address for them to reach
# 0.1.5, the last release they can update to by themselves.
base = "https://github.com/metalcated/mirador-desktop/releases"
print(json.dumps({
    "version": version,
    "url": f"{base}/download/{tag}/{name}",
    "sha256": sha,
    "notes": f"{base}/tag/{tag}",
}, indent=2))
PY
}

# Builds, signs, notarizes and packs the app for the Mac target $1 (empty: this Mac's)
# into the disk image $2.
release_dmg() {
  local target="$1" dmg="$2" app arch
  if [ -n "$target" ]; then app="target/bundle-$target/Mirador.app"; else app=target/bundle/Mirador.app; fi
  if [ "$PREBUILT" = 1 ]; then
    [ -d "$app" ] || fail "No $app to sign (--prebuilt)."
    ./scripts/sign-macos.sh "$app"
  else
    MIRADOR_MAC_TARGET="$target" ./scripts/bundle-macos.sh
  fi
  # Each disk image holds one kind of Mac's binaries only: the app and its MCP helper.
  local want=arm64 bin
  if [ "$target" = x86_64-apple-darwin ]; then want=x86_64; fi
  for bin in mirador mirador-mcp; do
    arch="$(lipo -archs "$app/Contents/MacOS/$bin")"
    [ "$arch" = "$want" ] || fail "$bin in $app is for $arch, not $want."
  done
  grep -qa "$MIRADOR_POSTHOG_KEY" "$app/Contents/MacOS/mirador" || fail "The usage-count key isn't in the build."
  ./scripts/notarize-macos.sh "$app"
  ./scripts/dmg-macos.sh "$app" "$dmg"
  ./scripts/sign-macos.sh "$dmg"
  ./scripts/notarize-macos.sh "$dmg"
  spctl --assess --type execute "$app"
  spctl --assess --type open --context context:primary-signature "$dmg"
  xcrun stapler validate "$dmg" >/dev/null
  echo "Ready: $dmg (notarized, stapled, Gatekeeper accepts it)"
}

say "Building, signing and notarizing Mirador $VERSION"
DMG="dist/Mirador-$VERSION.dmg"
release_dmg "" "$DMG"
cp "$DMG" dist/Mirador.dmg
manifest "$DMG" > dist/latest.json
SUMS=("Mirador-$VERSION.dmg" Mirador.dmg)

# Intel Macs: a build of their own, not on Homebrew. Their Mirador reads latest-intel.json
# straight from the newest release (src/update.rs).
if [ "$SKIP_INTEL" = 0 ]; then
  say "Building, signing and notarizing the Intel Mac version"
  INTEL_DMG="dist/Mirador-Intel-$VERSION.dmg"
  release_dmg x86_64-apple-darwin "$INTEL_DMG"
  cp "$INTEL_DMG" dist/Mirador-Intel.dmg
  manifest "$INTEL_DMG" > dist/latest-intel.json
  SUMS+=("Mirador-Intel-$VERSION.dmg" Mirador-Intel.dmg)
fi

(cd dist && shasum -a 256 "${SUMS[@]}" > SHA256SUMS.txt)
say "Built Mirador $VERSION in dist/"
ls -1 dist
