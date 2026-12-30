#!/usr/bin/env bash
# Signs a binary or .app so its identity stays the same across rebuilds.
# Uses MIRADOR_SIGN_IDENTITY if set, else the first Developer ID or Apple Development
# certificate in the keychain. Without one it leaves the build unsigned and says so; a
# release (MIRADOR_RELEASE=1) needs a Developer ID and stops instead.
set -euo pipefail
TARGET="$1"
IDENTITY="${MIRADOR_SIGN_IDENTITY:-}"
if [ -z "$IDENTITY" ]; then
  CERTS="$(security find-identity -v -p codesigning)"
  # Prefer Developer ID (the one used for distribution), else a development certificate.
  for KIND in "Developer ID Application" "Apple Development"; do
    IDENTITY="$(printf '%s\n' "$CERTS" | sed -n "s/.*\"\($KIND: [^\"]*\)\".*/\1/p" | head -1)"
    [ -n "$IDENTITY" ] && break
  done
fi
if [ "${MIRADOR_RELEASE:-}" = 1 ] && [[ "$IDENTITY" != "Developer ID Application:"* ]]; then
  echo "A release needs a Developer ID Application certificate (found: ${IDENTITY:-none})." >&2
  exit 1
fi
if [ -z "$IDENTITY" ]; then
  echo "No signing certificate found; leaving $TARGET unsigned (Keychain will ask on every rebuild)." >&2
  exit 0
fi
# The app gets the hardened runtime, needed for notarization (a bare dev binary does not, so a
# debugger can still attach). Its one entitlement is Contacts (Apple Contacts, opt-in in
# Settings), which the hardened runtime refuses without asking otherwise; WebKit runs its JIT
# in its own processes, and nothing here loads other code. A Developer ID signature also gets a
# secure timestamp, which notarization needs too; a disk image takes only the timestamp. A
# release (MIRADOR_RELEASE=1) has checked above that the identity is a Developer ID.
# With MIRADOR_PROVISIONING_PROFILE (a Developer ID profile for dev.metalcated.mirador with
# Communication Notifications), the profile is embedded and the app also gets that
# entitlement, so new-mail notifications show the sender in the icon's place. Without a
# profile the entitlement would stop the app from launching, so it is only added with one.
ENTITLEMENTS="$(dirname "$0")/entitlements.plist"
PROFILE="${MIRADOR_PROVISIONING_PROFILE:-}"
case "$TARGET" in
  *.app)
    if [ -n "$PROFILE" ]; then
      DECODED="$(mktemp)"
      security cms -D -i "$PROFILE" > "$DECODED"
      TEAM="$(/usr/libexec/PlistBuddy -c 'Print :TeamIdentifier:0' "$DECODED")"
      if ! /usr/libexec/PlistBuddy -c 'Print :Entitlements:com.apple.developer.usernotifications.communication' "$DECODED" >/dev/null 2>&1; then
        echo "$PROFILE has no Communication Notifications entitlement." >&2
        exit 1
      fi
      cp "$PROFILE" "$TARGET/Contents/embedded.provisionprofile"
      MERGED="$(mktemp).plist"
      cp "$ENTITLEMENTS" "$MERGED"
      /usr/libexec/PlistBuddy \
        -c "Add :com.apple.application-identifier string $TEAM.dev.metalcated.mirador" \
        -c "Add :com.apple.developer.team-identifier string $TEAM" \
        -c "Add :com.apple.developer.usernotifications.communication bool true" \
        "$MERGED"
      ENTITLEMENTS="$MERGED"
      echo "Embedding $PROFILE (team $TEAM) with Communication Notifications"
    fi
    ;;
esac
OPTIONS=()
case "$TARGET" in
  *.app) OPTIONS+=(--options runtime --entitlements "$ENTITLEMENTS") ;;
esac
case "$IDENTITY" in "Developer ID Application"*) OPTIONS+=(--timestamp) ;; esac
# Code inside the app is signed first, on its own (the app's signature seals it as it is):
# the Dock tile plug-in, with the hardened runtime and no entitlements.
if [[ "$TARGET" == *.app ]] && [ -d "$TARGET/Contents/PlugIns" ]; then
  NESTED=(--options runtime)
  case "$IDENTITY" in "Developer ID Application"*) NESTED+=(--timestamp) ;; esac
  for PLUGIN in "$TARGET"/Contents/PlugIns/*.docktileplugin; do
    [ -d "$PLUGIN" ] || continue
    codesign --force "${NESTED[@]}" --sign "$IDENTITY" --identifier dev.metalcated.mirador.docktile "$PLUGIN"
  done
fi
# The desktop widgets, with the hardened runtime and their own entitlements (their sandbox,
# without which macOS does not run them), under the identifier the app answers; and the
# library the app has them drawn again with.
WIDGETS="$TARGET/Contents/PlugIns/MiradorWidgets.appex"
if [[ "$TARGET" == *.app ]] && [ -d "$WIDGETS" ]; then
  codesign --force "${NESTED[@]}" --sign "$IDENTITY" --identifier dev.metalcated.mirador.widgets \
    --entitlements "$(dirname "$0")/../macos/Widgets/widgets.entitlements" "$WIDGETS"
  codesign --force "${NESTED[@]}" --sign "$IDENTITY" "$TARGET/Contents/Frameworks/libMiradorWidgets.dylib"
fi
# The assistants' helper, with the hardened runtime and no entitlements, under its own
# identifier: the app checks it by that and the team before it serves an assistant.
if [[ "$TARGET" == *.app ]] && [ -f "$TARGET/Contents/MacOS/mirador-mcp" ]; then
  HELPER=(--options runtime)
  case "$IDENTITY" in "Developer ID Application"*) HELPER+=(--timestamp) ;; esac
  codesign --force "${HELPER[@]}" --sign "$IDENTITY" --identifier dev.metalcated.mirador.mcp "$TARGET/Contents/MacOS/mirador-mcp"
fi
# MIRADOR_SIGN_IDENTIFIER: another identifier for a lone binary (the assistants' helper,
# dev.metalcated.mirador.mcp, joined for both Macs by scripts/mcpb.sh), with the hardened runtime.
if [ -n "${MIRADOR_SIGN_IDENTIFIER:-}" ] && [[ "$TARGET" != *.app ]]; then
  OPTIONS+=(--options runtime)
  codesign --force "${OPTIONS[@]}" --sign "$IDENTITY" --identifier "$MIRADOR_SIGN_IDENTIFIER" "$TARGET"
  echo "Signed $TARGET as: $IDENTITY ($MIRADOR_SIGN_IDENTIFIER)"
  exit 0
fi
codesign --force ${OPTIONS[@]+"${OPTIONS[@]}"} --sign "$IDENTITY" --identifier dev.metalcated.mirador "$TARGET"
echo "Signed $TARGET as: $IDENTITY"
