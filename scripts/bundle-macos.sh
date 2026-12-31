#!/usr/bin/env bash
# Builds target/bundle/Mirador.app: the release binary plus the Icon Composer icon, the
# alternate icons, the Dock tile plug-in and the desktop widgets.
# Needs Xcode 26 or newer for `actool` support of .icon files.
set -euo pipefail
cd "$(dirname "$0")/.."

# MIRADOR_MAC_TARGET (x86_64-apple-darwin) builds for that kind of Mac instead of this one,
# into target/bundle-<target>: the Intel Macs' build.
TARGET="${MIRADOR_MAC_TARGET:-}"
if [ -n "$TARGET" ]; then
  APP="target/bundle-$TARGET/Mirador.app"
  BIN="target/$TARGET/release/mirador"
else
  APP="target/bundle/Mirador.app"
  BIN="target/release/mirador"
fi
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"

# Build settings of this computer's own, kept outside the repo. The file isn't needed.
BUILD_ENV="${HOME}/.config/mirador/build.env"
if [ -f "$BUILD_ENV" ]; then
  set -a
  # shellcheck disable=SC1090
  . "$BUILD_ENV"
  set +a
fi

# A release build carries the Google and Microsoft sign-in clients, so that anyone can add
# those accounts (see `built_in` in mirador-core's gmail.rs). They are read from oauth.env, line by
# line and never run as a script; other builds read that file at run time instead.
OAUTH_ENV="${HOME}/.config/mirador/oauth.env"
if [ "${MIRADOR_RELEASE:-}" = "1" ] && [ -f "$OAUTH_ENV" ]; then
  oauth_value() {
    sed -n "s/^[[:space:]]*$1[[:space:]]*=[[:space:]]*//p" "$OAUTH_ENV" | head -1 | tr -d '"'
  }
  export MIRADOR_BUILTIN_GOOGLE_CLIENT_ID="$(oauth_value MIRADOR_GOOGLE_CLIENT_ID)"
  export MIRADOR_BUILTIN_GOOGLE_CLIENT_SECRET="$(oauth_value MIRADOR_GOOGLE_CLIENT_SECRET)"
  export MIRADOR_BUILTIN_MICROSOFT_CLIENT_ID="$(oauth_value MIRADOR_MICROSOFT_CLIENT_ID)"
fi
# The release workflow passes them in the environment instead (from GitHub secrets). A
# release without them would ship without Gmail and Microsoft sign-in: stop.
if [ "${MIRADOR_RELEASE:-}" = "1" ]; then
  for name in MIRADOR_BUILTIN_GOOGLE_CLIENT_ID MIRADOR_BUILTIN_GOOGLE_CLIENT_SECRET MIRADOR_BUILTIN_MICROSOFT_CLIENT_ID; do
    [ -n "${!name:-}" ] || { echo "error: $name is empty: set it, or put it in $OAUTH_ENV" >&2; exit 1; }
  done
  echo "Including the Google and Microsoft sign-in clients"
fi

# Release builds update themselves from the website's manifest (src/update.rs); others never.
if [ "${MIRADOR_RELEASE:-}" = "1" ]; then
  export MIRADOR_UPDATE_FEED="https://github.com/metalcated/mirador-desktop/releases/latest/download/latest.json"
fi

scripts/gpui-patch.sh sync
if [ -n "$TARGET" ]; then
  # Rustup's toolchain: Homebrew's Rust, often first on PATH, builds only for this Mac.
  export PATH="$HOME/.cargo/bin:$PATH"
  rustup target add "$TARGET" >/dev/null
  cargo build --release --target "$TARGET"
else
  cargo build --release
fi

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/mirador"
# The assistants' helper (`src/bin/mirador-mcp.rs`), built beside the app: assistants start it
# from inside the app, so it always matches the app it reaches.
cp "$(dirname "$BIN")/mirador-mcp" "$APP/Contents/MacOS/mirador-mcp"
# The sound mail notifications play (src/notify.rs).
cp assets/sounds/mail.caf "$APP/Contents/Resources/mail.caf"
cp assets/sounds/welcome.caf "$APP/Contents/Resources/welcome.caf"

# The alternate app icons (Settings › Appearance › App Icon), and the Dock tile plug-in
# that keeps the picked one on the Dock while Mirador is closed (macos/DockTile).
mkdir -p "$APP/Contents/Resources/AppIcons"
cp assets/app-icons/*.png "$APP/Contents/Resources/AppIcons/"
PLUGIN="$APP/Contents/PlugIns/MiradorDockTile.docktileplugin"
mkdir -p "$PLUGIN/Contents/MacOS"
xcrun clang -fobjc-arc -fmodules -bundle -arch arm64 -arch x86_64 -mmacosx-version-min=12.0 \
  -framework AppKit -O2 -Wall -Werror \
  -o "$PLUGIN/Contents/MacOS/MiradorDockTile" macos/DockTile/MiradorDockTile.m
cat > "$PLUGIN/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>dev.metalcated.mirador.docktile</string>
  <key>CFBundleName</key><string>MiradorDockTile</string>
  <key>CFBundleExecutable</key><string>MiradorDockTile</string>
  <key>CFBundlePackageType</key><string>BNDL</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>NSPrincipalClass</key><string>MiradorDockTile</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
</dict>
</plist>
PLIST

# The desktop widgets.
scripts/widgets-macos.sh "$APP" "$VERSION"

# Compile the layered icon into Assets.car (for macOS 26+) and AppIcon.icns (fallback).
xcrun actool assets/AppIcon.icon \
  --compile "$APP/Contents/Resources" \
  --app-icon AppIcon \
  --platform macosx \
  --target-device mac \
  --minimum-deployment-target 12.0 \
  --output-partial-info-plist "$(dirname "$APP")/icon-info.plist" \
  --output-format human-readable-text --errors --warnings >/dev/null

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Mirador</string>
  <key>CFBundleDisplayName</key><string>Mirador</string>
  <!-- The languages Mirador speaks (locales/), so macOS's own panels (open, save, the
       permission prompts) are in the user's language when it is one of them. -->
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleLocalizations</key>
  <array><string>en</string><string>de</string><string>fr</string><string>es</string><string>it</string><string>pt-BR</string><string>pt-PT</string><string>sq</string><string>nl</string><string>da</string><string>sv</string><string>nb</string><string>pl</string><string>cs</string><string>tr</string><string>ru</string><string>uk</string><string>ja</string><string>ko</string><string>zh-Hans</string><string>zh-Hant</string><string>fi</string><string>hu</string><string>ro</string><string>el</string></array>
  <key>CFBundleIdentifier</key><string>dev.metalcated.mirador</string>
  <key>CFBundleExecutable</key><string>mirador</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>CFBundleIconName</key><string>AppIcon</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSDockTilePlugIn</key><string>MiradorDockTile.docktileplugin</string>
  <key>NSHumanReadableCopyright</key><string>© 2026 metalcated.dev. Based on Nimbra, © 2026 Luan Gjokaj.</string>
  <key>LSFileQuarantineEnabled</key><true/>
  <key>NSUserActivityTypes</key><array><string>INSendMessageIntent</string></array>
  <key>NSContactsUsageDescription</key><string>Mirador reads your contacts on this Mac to suggest addresses, find people in search and show their photos. Your contacts stay on this Mac and are never sent anywhere.</string>
  <key>NSLocalNetworkUsageDescription</key><string>Mirador connects to your other computer on this network, to get the accounts and settings you send from it.</string>
  <key>CFBundleURLTypes</key>
  <array>
    <dict>
      <key>CFBundleURLName</key><string>Email Address URL</string>
      <key>CFBundleURLSchemes</key><array><string>mailto</string></array>
      <key>CFBundleTypeRole</key><string>Editor</string>
    </dict>
    <dict>
      <key>CFBundleURLName</key><string>Mirador Email Link</string>
      <key>CFBundleURLSchemes</key><array><string>mirador</string></array>
      <key>CFBundleTypeRole</key><string>Viewer</string>
    </dict>
  </array>
  <key>CFBundleDocumentTypes</key>
  <array>
    <dict>
      <key>CFBundleTypeName</key><string>Email Message</string>
      <key>CFBundleTypeRole</key><string>Viewer</string>
      <key>LSHandlerRank</key><string>Alternate</string>
      <key>LSItemContentTypes</key><array><string>com.apple.mail.email</string><string>public.email-message</string></array>
    </dict>
  </array>
</dict>
</plist>
PLIST

# Sign with a stable identity. macOS ties Keychain permission to the app's signature, so an
# unsigned build is a "new app" after every rebuild and asks for the Keychain again.
# MIRADOR_SKIP_SIGN=1 leaves it unsigned: the release workflow builds in one job and signs in
# another, so the crates' build scripts never run where the signing key is.
if [ "${MIRADOR_SKIP_SIGN:-}" = 1 ]; then
  echo "Left $APP unsigned (MIRADOR_SKIP_SIGN)"
else
  "$(dirname "$0")/sign-macos.sh" "$APP"
fi

echo "Built $APP"
