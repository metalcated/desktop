#!/usr/bin/env bash
# Builds Mirador for Windows (x64) and its installer without a Windows PC, on Linux:
#
#   scripts/windows-installer.sh [--test]
#
# Leaves target/installer/Mirador-Setup-<version>.exe. The Windows workflow does the same on
# a Windows runner with MSVC; this is for when GitHub Actions is off. The programs are built
# with MinGW instead, so WebView2Loader.dll is installed beside them.
#
#   --test  leaves Microsoft's WebView2 setup out, for Windows 11, which has WebView2.
#           Without it, WEBVIEW2_SETUP=<MicrosoftEdgeWebview2Setup.exe> says where it is
#           (https://go.microsoft.com/fwlink/p/?LinkId=2124703).
#
# Needs Rust's x86_64-pc-windows-gnu target, MinGW-w64 with posix threads, NASM, Perl, Wine
# with 32-bit programs, and INNO_SETUP=<the folder with Inno Setup 6's ISCC.exe>. On Ubuntu:
#
#   rustup target add x86_64-pc-windows-gnu
#   dpkg --add-architecture i386 && apt-get update
#   apt-get install gcc-mingw-w64-x86-64-posix g++-mingw-w64-x86-64-posix nasm wine wine32:i386
#
# GPUI's shaders can only be compiled by Windows, so windows/shaders/ keeps them compiled;
# this stops when they are not of this GPUI's shaders (windows/shaders/README.md).
# MIRADOR_BUILTIN_MICROSOFT_CLIENT_ID and the other build-time settings in
# .github/workflows/windows.yml are taken from the environment. Nothing is signed.
#
# An ARM PC runs these programs too, through Windows' own translation. With
# ARM64_INPUT=<the folder scripts/windows-arm64.sh leaves its programs in> the installer has
# the native ones as well, and installs those there.
set -euo pipefail
cd "$(dirname "$0")/.."

TARGET=x86_64-pc-windows-gnu
MINGW=x86_64-w64-mingw32
OUT="${CARGO_TARGET_DIR:-target}"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
TEST=
case "${1:-}" in
  "") ;;
  --test) TEST=1 ;;
  *) echo "usage: scripts/windows-installer.sh [--test]" >&2; exit 2 ;;
esac

stop() { echo "windows-installer: $*" >&2; exit 1; }
for tool in cargo "$MINGW-gcc" "$MINGW-g++" "$MINGW-windres" nasm perl wine; do
  command -v "$tool" > /dev/null || stop "$tool is missing (see the top of this script)"
done
[ -f "${INNO_SETUP:-}/ISCC.exe" ] || stop "INNO_SETUP must be the folder with Inno Setup's ISCC.exe"
[ -n "$TEST" ] || [ -f "${WEBVIEW2_SETUP:-}" ] || stop "WEBVIEW2_SETUP must be Microsoft's WebView2 setup, or pass --test"

scripts/gpui-patch.sh sync
(cd third_party/gpui/gpui_renderer_d3d11/src && sha256sum --check --quiet "$PWD/../../../../windows/shaders/SOURCE.sha256") \
  || stop "GPUI's shaders changed: compile them again on Windows (windows/shaders/README.md)"
export GPUI_SHADERS_DIR="$PWD/windows/shaders"

# mirador.exe's icon and version details, which build.rs gives it only on Windows.
WORK="$OUT/windows-installer"
mkdir -p "$WORK/input"
WORK="$(cd "$WORK" && pwd)"
sed -e "s|@ICON@|$PWD/assets/windows/mirador.ico|" -e "s/@NUMBERS@/${VERSION//./,},0/" \
  -e "s/@VERSION@/$VERSION/" windows/mirador.rc.in > "$WORK/mirador.rc"
"$MINGW-windres" -c 65001 "$WORK/mirador.rc" -O coff -o "$WORK/mirador-icon.o"

# The C and C++ runtimes inside, as in the workflow's build.
export RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+crt-static"
build() { cargo rustc --locked --release --features vendored-openssl --target "$TARGET" "$@"; }
build --bin mirador-mcp
build --bin mirador -- -C link-arg="$WORK/mirador-icon.o"

BUILT="$OUT/$TARGET/release"
cp "$BUILT/mirador.exe" "$BUILT/mirador-mcp.exe" "$WORK/input/"
loader="$(find "$BUILT/build" -path '*x64/WebView2Loader.dll' -print -quit)"
[ -n "$loader" ] || stop "WebView2Loader.dll was not found in $BUILT/build"
cp "$loader" "$WORK/input/"
# Only Windows' own libraries and the loader: anything else would be missing on a PC.
extra="$("$MINGW-objdump" -p "$BUILT/mirador.exe" "$BUILT/mirador-mcp.exe" \
  | sed -n 's/.*DLL Name: //p' | grep -i -E '^(libgcc|libstdc|libwinpthread)' || true)"
[ -z "$extra" ] || stop "mirador.exe needs $extra"

# Wine with next to no environment: with this one's (a proxy's settings, say) it can crash.
in_wine() {
  env -i HOME="$HOME" PATH=/usr/bin:/bin WINEPREFIX="${WINEPREFIX:-$WORK/wine}" WINEDEBUG=-all "$@"
}
defines=("/DAppVersion=$VERSION" "/DSourceDir=$(in_wine winepath -w "$WORK/input" 2> /dev/null)")
if [ -n "$TEST" ]; then
  defines+=(/DWithoutWebView2Setup)
else
  cp "$WEBVIEW2_SETUP" "$WORK/input/MicrosoftEdgeWebview2Setup.exe"
fi
if [ -n "${ARM64_INPUT:-}" ]; then
  [ -f "$ARM64_INPUT/mirador.exe" ] || stop "there is no mirador.exe in ARM64_INPUT ($ARM64_INPUT)"
  defines+=("/DArm64Dir=$(in_wine winepath -w "$ARM64_INPUT" 2> /dev/null)")
fi
mkdir -p target/installer
in_wine wine "$INNO_SETUP/ISCC.exe" /Q "${defines[@]}" 'windows\installer.iss'
ls -l "target/installer/Mirador-Setup-$VERSION.exe"
