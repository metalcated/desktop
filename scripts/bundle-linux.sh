#!/usr/bin/env bash
# Builds Mirador for Linux and packs it three ways, in dist/:
#
#   mirador-<version>-linux-<arch>.tar.gz   the binary, desktop file, metainfo and icons, with
#                                          install.sh (into ~/.local, no root) and uninstall.sh;
#                                          it updates itself (src/update_linux.rs)
#   mirador_<version>_<debarch>.deb         the same, installed into /usr (Debian, Ubuntu); it asks
#                                          for the glibc of the system it was built on
#   mirador-<version>-1.<arch>.rpm          the same, installed into /usr (Fedora, openSUSE)
#
# A release build carries the Google and Microsoft sign-in clients, as the Mac one does
# (scripts/bundle-macos.sh): from the environment (CI passes the
# repository secrets), or with MIRADOR_RELEASE=1 from ~/.config/mirador/oauth.env. The tarball's
# Mirador updates itself. The .deb and the .rpm add Mirador's own package source, so the system
# updates them, once linux/package-source has its address (scripts/linux-mirror.sh fills it);
# without that file they add no source and no key. Nimbra's (nimbra.me/apt, /rpm) must never be
# trusted to install or update Mirador.
#
# MIRADOR_BINARY=<path> packs that binary and skips the build. CARGO_TARGET_DIR is honoured.
# Needs dpkg-deb for the .deb and rpmbuild for the .rpm (each is skipped without its tool).
set -euo pipefail
cd "$(dirname "$0")/.."

APP_ID=dev.metalcated.mirador
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
ARCH="$(uname -m)"
DIST=dist

# The address of Mirador's package source, and the key its indexes and packages are signed with.
SOURCE=""
if [ -f linux/package-source ]; then
  SOURCE="$(cat linux/package-source)"
  case "$SOURCE" in
    https://*[!/]) ;;
    *) echo "linux/package-source needs an https address without a slash at its end" >&2; exit 1 ;;
  esac
fi
SOURCE_KEY=linux/mirador-archive-key.asc

# Build settings of this computer's own, kept outside the repo. The file isn't needed.
BUILD_ENV="${HOME}/.config/mirador/build.env"
if [ -f "$BUILD_ENV" ]; then
  set -a
  # shellcheck disable=SC1090
  . "$BUILD_ENV"
  set +a
fi

# The sign-in clients, read from oauth.env line by line and never run as a script, unless
# the environment already has them (as in CI).
OAUTH_ENV="${HOME}/.config/mirador/oauth.env"
if [ "${MIRADOR_RELEASE:-}" = "1" ] && [ -z "${MIRADOR_BUILTIN_GOOGLE_CLIENT_ID:-}" ] && [ -f "$OAUTH_ENV" ]; then
  oauth_value() {
    sed -n "s/^[[:space:]]*$1[[:space:]]*=[[:space:]]*//p" "$OAUTH_ENV" | head -1 | tr -d '"'
  }
  export MIRADOR_BUILTIN_GOOGLE_CLIENT_ID="$(oauth_value MIRADOR_GOOGLE_CLIENT_ID)"
  export MIRADOR_BUILTIN_GOOGLE_CLIENT_SECRET="$(oauth_value MIRADOR_GOOGLE_CLIENT_SECRET)"
  export MIRADOR_BUILTIN_MICROSOFT_CLIENT_ID="$(oauth_value MIRADOR_MICROSOFT_CLIENT_ID)"
fi
if [ "${MIRADOR_RELEASE:-}" = "1" ]; then
  for name in MIRADOR_BUILTIN_GOOGLE_CLIENT_ID MIRADOR_BUILTIN_GOOGLE_CLIENT_SECRET MIRADOR_BUILTIN_MICROSOFT_CLIENT_ID; do
    [ -n "${!name:-}" ] || { echo "error: $name is empty: set it or check $OAUTH_ENV" >&2; exit 1; }
  done
  echo "Including the Google and Microsoft sign-in clients"
  # Release builds look for new versions in the website's manifest; the system installs
  # them from the APT or DNF repository (src/update_linux.rs). Others never.
  export MIRADOR_UPDATE_FEED="${MIRADOR_UPDATE_FEED:-https://github.com/metalcated/mirador-desktop/releases/latest/download/latest.json}"
fi

# WPE WebKit, from MIRADOR_WPE_DIR (a folder scripts/wpe-build.sh made) or else the one
# linux/wpe.lock pins (scripts/wpe-fetch.sh): the build's libmirador_wpe.so links it, and the
# packages carry both in <prefix>/lib/mirador.
if [ -n "${MIRADOR_BINARY:-}" ]; then
  BINARY="$MIRADOR_BINARY"
  echo "Packing $BINARY (no build)"
else
  scripts/gpui-patch.sh sync
  if [ -n "${MIRADOR_WPE_DIR:-}" ]; then
    PKG_CONFIG_PATH="$MIRADOR_WPE_DIR/lib/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}" \
      LD_LIBRARY_PATH="$MIRADOR_WPE_DIR/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" \
      cargo build --release
  else
    cargo build --release
  fi
  BINARY="${CARGO_TARGET_DIR:-target}/release/mirador"
fi
[ -x "$BINARY" ] || { echo "error: no binary at $BINARY" >&2; exit 1; }

# Only a binary built with WPE WebKit takes it along (one built without it shows mail in
# Mirador's own reader). It opens it through the libmirador_wpe.so built beside it, and only its
# own build's: compared here, as a wrong one would show only once an email is opened
# (src/webview/wpe/loader.rs).
WPE_DIR=""
GLUE="$(dirname "$BINARY")/libmirador_wpe.so"
wpe_build() { grep -aos 'mirador-wpe-[0-9a-f]\{16\}' "$1" | sort -u || true; }
build="$(wpe_build "$BINARY")"
[ "$(wpe_build "$GLUE")" = "$build" ] || { echo "error: $BINARY and $GLUE are not from one build" >&2; exit 1; }
if [ -n "$build" ]; then
  WPE_DIR="${MIRADOR_WPE_DIR:-$(scripts/wpe-fetch.sh)}"
  [ -f "$WPE_DIR/lib/libWPEWebKit-2.0.so.1" ] || { echo "error: no WPE WebKit in $WPE_DIR" >&2; exit 1; }
  echo "Including WPE WebKit from $WPE_DIR"
fi

scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
mkdir -p "$DIST"

# Lays out <root>/<prefix>: bin/mirador and the share/ files, as they install, and WPE WebKit
# in lib/mirador (its library, the libraries it carries, and its helpers in
# lib/mirador/wpe-webkit-2.0, which it finds beside itself), with the libmirador_wpe.so the
# binary opens there.
lay_out() {
  local root=$1
  install -Dm755 "$BINARY" "$root/bin/mirador"
  # The assistants' helper (`src/bin/mirador-mcp.rs`), built beside the app.
  install -Dm755 "$(dirname "$BINARY")/mirador-mcp" "$root/bin/mirador-mcp"
  if command -v strip >/dev/null; then
    strip --strip-unneeded "$root/bin/mirador" "$root/bin/mirador-mcp"
  fi
  if [ -n "$WPE_DIR" ]; then
    mkdir -p "$root/lib/mirador"
    (cd "$WPE_DIR/lib" && tar --exclude=./pkgconfig -cf - .) | tar -C "$root/lib/mirador" -xf -
    install -m755 "$GLUE" "$root/lib/mirador/libmirador_wpe.so"
  fi
  install -Dm644 "linux/$APP_ID.desktop" "$root/share/applications/$APP_ID.desktop"
  install -Dm644 "linux/$APP_ID.metainfo.xml" "$root/share/metainfo/$APP_ID.metainfo.xml"
  local icon size
  for icon in linux/icons/*/"$APP_ID.png"; do
    size="$(basename "$(dirname "$icon")")"
    install -Dm644 "$icon" "$root/share/icons/hicolor/$size/apps/$APP_ID.png"
  done
}

# The tarball.
name="mirador-$VERSION-linux-$ARCH"
tree="$scratch/$name"
lay_out "$tree"
install -m644 LICENSE "$tree/LICENSE"
install -m644 APP_STORE_EXCEPTION.md "$tree/APP_STORE_EXCEPTION.md"

cat >"$tree/install.sh" <<'EOF'
#!/usr/bin/env bash
# Installs Mirador for this user only, into ~/.local (or PREFIX), with no root. It updates
# itself there.
# WPE WebKit comes inside (lib/mirador). Its sandbox needs bubblewrap and xdg-dbus-proxy,
# which most desktops have; on Ubuntu or Debian:
#   sudo apt install bubblewrap xdg-dbus-proxy libsoup-3.0-0 glib-networking hunspell-en-us \
#     libxkbcommon-x11-0 libvulkan1 libegl1 libgles2 libgl1-mesa-dri
# Spell checking uses the system's Hunspell dictionaries (/usr/share/hunspell): one per
# language, such as hunspell-en-us.
set -euo pipefail
cd "$(dirname "$0")"
PREFIX="${PREFIX:-$HOME/.local}"
APP_ID=dev.metalcated.mirador

install -Dm755 bin/mirador "$PREFIX/bin/mirador"
install -Dm755 bin/mirador-mcp "$PREFIX/bin/mirador-mcp"
# WPE WebKit, replaced as a whole, where the binary looks for it (../lib/mirador).
if [ -d lib/mirador ]; then
  rm -rf "$PREFIX/lib/mirador"
  mkdir -p "$PREFIX/lib"
  cp -a lib/mirador "$PREFIX/lib/mirador"
fi
# The launcher runs the binary by its full path: ~/.local/bin is not always on the PATH
# the desktop starts apps with.
mkdir -p "$PREFIX/share/applications"
sed "s|^Exec=mirador |Exec=$PREFIX/bin/mirador |" "share/applications/$APP_ID.desktop" \
  >"$PREFIX/share/applications/$APP_ID.desktop"
chmod 644 "$PREFIX/share/applications/$APP_ID.desktop"
install -Dm644 "share/metainfo/$APP_ID.metainfo.xml" "$PREFIX/share/metainfo/$APP_ID.metainfo.xml"
for icon in share/icons/hicolor/*/apps/"$APP_ID.png"; do
  install -Dm644 "$icon" "$PREFIX/$icon"
done

if command -v update-desktop-database >/dev/null; then
  update-desktop-database -q "$PREFIX/share/applications" || true
fi
if command -v gtk-update-icon-cache >/dev/null; then
  gtk-update-icon-cache -q -t "$PREFIX/share/icons/hicolor" || true
fi
echo "Mirador is installed in $PREFIX. Uninstall with ./uninstall.sh"
EOF

cat >"$tree/uninstall.sh" <<'EOF'
#!/usr/bin/env bash
# Takes away what install.sh put in ~/.local (or PREFIX). Mail and settings stay, in
# ~/.local/share/mirador.
set -euo pipefail
PREFIX="${PREFIX:-$HOME/.local}"
APP_ID=dev.metalcated.mirador

rm -rf "$PREFIX/lib/mirador"
rm -f "$PREFIX/bin/mirador" "$PREFIX/bin/mirador-mcp" \
  "$PREFIX/share/applications/$APP_ID.desktop" \
  "$PREFIX/share/metainfo/$APP_ID.metainfo.xml" \
  "$PREFIX"/share/icons/hicolor/*/apps/"$APP_ID.png"

if command -v update-desktop-database >/dev/null; then
  update-desktop-database -q "$PREFIX/share/applications" || true
fi
if command -v gtk-update-icon-cache >/dev/null && [ -d "$PREFIX/share/icons/hicolor" ]; then
  gtk-update-icon-cache -q -t "$PREFIX/share/icons/hicolor" || true
fi
echo "Mirador is uninstalled from $PREFIX"
EOF
chmod 755 "$tree/install.sh" "$tree/uninstall.sh"

tarball="$DIST/$name.tar.gz"
tar -C "$scratch" --owner=0 --group=0 --numeric-owner -czf "$tarball" "$name"
echo "$tarball"

# The .deb.
pack_deb() {
debarch="$(dpkg --print-architecture)"
root="$scratch/deb"
lay_out "$root/usr"
install -Dm644 LICENSE "$root/usr/share/doc/mirador/copyright"
install -Dm644 APP_STORE_EXCEPTION.md "$root/usr/share/doc/mirador/APP_STORE_EXCEPTION.md"
mkdir -p "$root/DEBIAN"
# Mirador's package source, so the system's updates bring new versions. A conffile: one the
# person edits or removes stays as they left it.
if [ -n "$SOURCE" ]; then
  install -Dm644 "$SOURCE_KEY" "$root/usr/share/keyrings/mirador-archive-keyring.asc"
  install -Dm644 /dev/stdin "$root/etc/apt/sources.list.d/mirador.sources" <<EOF
Types: deb
URIs: $SOURCE/apt
Suites: stable
Components: main
Architectures: $debarch
Signed-By: /usr/share/keyrings/mirador-archive-keyring.asc
EOF
  echo /etc/apt/sources.list.d/mirador.sources >"$root/DEBIAN/conffiles"
fi
# dpkg's triggers refresh the desktop database and the icon cache. The t64 names are Ubuntu
# 24.04's; each also provides the older name. glibc: the newest version the programs ask for,
# so a build made on Ubuntu 22.04 (2.35) installs there and on Debian 12 as well.
local glibc
glibc="$(objdump -T "$root/usr/bin/mirador" "$root/usr/bin/mirador-mcp" | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -1)"
local depends="libc6 (>= ${glibc#GLIBC_}), libxkbcommon0, libxkbcommon-x11-0, libxcb1, libvulkan1, libssl3t64 | libssl3, libfontconfig1, libfreetype6"
local recommends="mesa-vulkan-drivers, packagekit"
if [ -n "$WPE_DIR" ]; then
  # What WPE WebKit takes from the system, read from its files by dpkg-shlibdeps (the
  # libraries in lib/mirador are its own), and what its sandbox runs and its network process
  # loads: bubblewrap, xdg-dbus-proxy and GIO's TLS module. dpkg-shlibdeps needs those system
  # libraries installed here (the build job's packages).
  local shlibs="$scratch/shlibdeps" wpe_files wpe_depends
  mkdir -p "$shlibs/debian"
  printf 'Source: mirador\n\nPackage: mirador\nArchitecture: any\n' >"$shlibs/debian/control"
  mapfile -t wpe_files < <(cd "$root/usr/lib/mirador" && ls -1d "$PWD"/libmirador_wpe.so "$PWD"/*.so.* "$PWD"/wpe-webkit-2.0/WPE*Process "$PWD"/wpe-webkit-2.0/injected-bundle/*.so "$PWD"/enchant-2/*.so)
  wpe_depends="$(cd "$shlibs" && dpkg-shlibdeps -O --ignore-missing-info -l"$root/usr/lib/mirador" \
    "${wpe_files[@]}" 2>"$shlibs/log" | sed -n 's/^shlibs:Depends=//p')" ||
    { sed '/warning:/d' "$shlibs/log" >&2; echo "error: dpkg-shlibdeps failed on WPE WebKit" >&2; exit 1; }
  depends+=", $wpe_depends"
  depends+=", bubblewrap, xdg-dbus-proxy, glib-networking"
  # Its web process draws with EGL and OpenGL ES, which libepoxy opens at run time (so
  # dpkg-shlibdeps can't see them), through Mesa's drivers: without them it aborts
  # ("Could not create surfaceless EGL display").
  depends+=", libegl1, libgles2, libgl1-mesa-dri"
  # Spell checking (the Enchant inside) reads the system's Hunspell dictionaries, and
  # silently does nothing without one. Every Hunspell dictionary provides
  # hunspell-dictionary; English when none is there yet.
  recommends+=", hunspell-en-us | hunspell-dictionary"
  # Ubuntu (24.04 and newer) lets only programs with an AppArmor profile that allows it make
  # the user namespaces bubblewrap needs: an unconfined one that only names Mirador, as
  # Ubuntu's own for Epiphany (also WebKit in bubblewrap). Loaded by postinst, unloaded by
  # postrm; a conffile, so a local change stays.
  install -Dm644 /dev/stdin "$root/etc/apparmor.d/mirador" <<'EOF'
# Mirador's web pages run in WebKit's bubblewrap sandbox, which needs user namespaces. This
# profile allows everything and only names Mirador, as Ubuntu's own profile for Epiphany.
abi <abi/4.0>,
include <tunables/global>

profile mirador /usr/bin/mirador flags=(unconfined) {
  userns,

  # Site-specific additions and overrides. See local/README for details.
  include if exists <local/mirador>
}
EOF
  echo /etc/apparmor.d/mirador >>"$root/DEBIAN/conffiles"
  cat >"$root/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
# Mirador's AppArmor profile (/etc/apparmor.d/mirador), where AppArmor is on.
if [ "$1" = configure ] && command -v apparmor_parser >/dev/null 2>&1 &&
  [ -d /sys/kernel/security/apparmor ]; then
  apparmor_parser -r -T -W /etc/apparmor.d/mirador || true
fi
EOF
  cat >"$root/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e
if [ "$1" = remove ] || [ "$1" = purge ]; then
  if command -v apparmor_parser >/dev/null 2>&1 && [ -d /sys/kernel/security/apparmor ]; then
    apparmor_parser -R /etc/apparmor.d/mirador 2>/dev/null || true
  fi
fi
EOF
  chmod 755 "$root/DEBIAN/postinst" "$root/DEBIAN/postrm"
fi
cat >"$root/DEBIAN/control" <<EOF
Package: mirador
Version: $VERSION
Architecture: $debarch
Maintainer: Mirador <1382410+metalcated@users.noreply.github.com>
Installed-Size: $(du -sk --exclude=DEBIAN "$root" | cut -f1)
Depends: $depends
Recommends: $recommends
Section: mail
Priority: optional
Homepage: https://github.com/metalcated/mirador-desktop
Description: A calm, fast email client
 A native email client written in Rust and drawn on the GPU. Every action is
 one key, your mail stays on your computer, and there is nothing in it you did
 not ask for. Gmail, Microsoft and any IMAP account, split inbox, snooze and
 reminders.
EOF
deb="$DIST/mirador_${VERSION}_${debarch}.deb"
dpkg-deb --build --root-owner-group -Zxz "$root" "$deb" >/dev/null
echo "$deb"
}

# The .rpm: the same files in /usr, and Mirador's package source as in the .deb. dnf takes the
# key from the source's gpgkey= the first time it updates from it: rpm cannot import a key
# while installing a package (its database is locked). openSUSE reads its sources from
# /etc/zypp/repos.d, so the package writes that one when zypper is there and leaves Fedora's
# alone. metadata_expire=1h: dnf reads the source's lists again after an hour, not its default
# 48 hours, so a new version is seen soon after its release (the lists are a few kilobytes).
# rpmbuild reads the libraries the binary links from the binary itself
# (libxkbcommon.so.0()(64bit) and so on), so the one package installs on Fedora and openSUSE
# alike, whatever each names its packages. Vulkan and fontconfig are opened at run time, so they are named here.
pack_rpm() {
local top="$scratch/rpmbuild" tree="$scratch/rpm"
lay_out "$tree/usr"
install -Dm644 LICENSE "$tree/usr/share/licenses/mirador/LICENSE"
install -Dm644 APP_STORE_EXCEPTION.md "$tree/usr/share/licenses/mirador/APP_STORE_EXCEPTION.md"
mkdir -p "$top"
local source_scripts="" source_files=""
if [ -n "$SOURCE" ]; then
  install -Dm644 "$SOURCE_KEY" "$tree/usr/share/mirador/mirador.asc"
  install -Dm644 /dev/stdin "$tree/etc/yum.repos.d/mirador.repo" <<EOF
[mirador]
name=Mirador
baseurl=$SOURCE/rpm/\$basearch
enabled=1
gpgcheck=1
repo_gpgcheck=1
gpgkey=file:///usr/share/mirador/mirador.asc
metadata_expire=1h
EOF
  source_files="%config(noreplace) /etc/yum.repos.d/mirador.repo
/usr/share/mirador/mirador.asc"
  # openSUSE: the same source for zypper, unless one is there already (left as the person
  # left it). Taken away with the package.
  source_scripts="$(cat <<'EOF'
%post
if [ -d /etc/zypp/repos.d ] && [ ! -e /etc/zypp/repos.d/mirador.repo ]; then
  sed 's/^enabled=1$/enabled=1\ntype=rpm-md\nautorefresh=1/' /etc/yum.repos.d/mirador.repo \
    >/etc/zypp/repos.d/mirador.repo || :
fi

%postun
if [ "$1" = 0 ]; then
  rm -f /etc/zypp/repos.d/mirador.repo
fi
EOF
)"
fi
# WPE WebKit in /usr/lib/mirador: its files' system libraries become requirements as the
# binary's do, but the libraries it carries are neither offered to other packages nor asked
# of the system. Its sandbox runs bubblewrap and xdg-dbus-proxy, and its network process
# loads GIO's TLS module (glib-networking), and its web process opens EGL, OpenGL ES and
# Mesa's drivers at run time: named, as nothing links them. Spell checking
# reads the system's Hunspell dictionaries: English recommended (Fedora's name, then
# openSUSE's) when no other is installed.
local wpe_spec="" rpm_wpe_files=""
if [ -n "$WPE_DIR" ]; then
  local carried
  carried="$(cd "$tree/usr/lib/mirador" && ls -1 ./*.so.* | sed 's|^\./||; s|\.so\..*||; s|[.+]|\\\\&|g' | sort -u | paste -sd'|')"
  wpe_spec="%global __provides_exclude_from ^/usr/lib/mirador/.*\$
%global __requires_exclude ^($carried)\\\\.so.*\$
Requires: bubblewrap
Requires: xdg-dbus-proxy
Requires: glib-networking
Requires: libEGL.so.1()(64bit)
Requires: libGLESv2.so.2()(64bit)
Requires: (mesa-dri-drivers or Mesa-dri)
Recommends: (hunspell-en-US or myspell-en_US)"
  rpm_wpe_files="/usr/lib/mirador"
fi
cat >"$top/mirador.spec" <<EOF
Name: mirador
Version: $VERSION
Release: 1
Summary: A calm, fast email client
License: GPL-3.0-or-later
URL: https://github.com/metalcated/mirador-desktop
Requires: libvulkan.so.1()(64bit)
Requires: libfontconfig.so.1()(64bit)
$wpe_spec
# Packed from a binary already built and stripped: no debug package, no build-id links,
# and none of the distribution's post-install steps.
%global debug_package %{nil}
%global _build_id_links none
%global __spec_install_post %{nil}

%description
A native email client written in Rust and drawn on the GPU. Every action is one key, your
mail stays on your computer, and there is nothing in it you did not ask for. Gmail,
Microsoft and any IMAP account, split inbox, snooze and reminders.

%install
cp -a "$tree/." "%{buildroot}/"

$source_scripts

%files
%license /usr/share/licenses/mirador/LICENSE
%license /usr/share/licenses/mirador/APP_STORE_EXCEPTION.md
/usr/bin/mirador
/usr/bin/mirador-mcp
$rpm_wpe_files
$source_files
/usr/share/applications/$APP_ID.desktop
/usr/share/metainfo/$APP_ID.metainfo.xml
/usr/share/icons/hicolor/*/apps/$APP_ID.png
EOF
rpmbuild -bb --quiet --target "$ARCH" --define "_topdir $top" "$top/mirador.spec" >/dev/null
local rpm="$DIST/mirador-$VERSION-1.$ARCH.rpm"
mv "$top/RPMS/$ARCH/mirador-$VERSION-1.$ARCH.rpm" "$rpm"
echo "$rpm"
}

# MIRADOR_TARBALL_ONLY=1 stops here. The .deb and the .rpm add the original project's package
# sources (github.com/metalcated/mirador-desktop), so this fork doesn't release them (docs/fork-releases.md).
if [ "${MIRADOR_TARBALL_ONLY:-}" = 1 ]; then
  exit 0
fi
if command -v dpkg-deb >/dev/null; then
  pack_deb
else
  echo "dpkg-deb not found: no .deb" >&2
fi
if command -v rpmbuild >/dev/null; then
  pack_rpm
else
  echo "rpmbuild not found: no .rpm" >&2
fi
