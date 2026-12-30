#!/usr/bin/env bash
# Builds Mirador's programs for Windows on ARM (ARM64) without a Windows PC, on Linux:
#
#   scripts/windows-arm64.sh
#
# Leaves mirador.exe, mirador-mcp.exe and WebView2Loader.dll in
# target/windows-arm64/input, for scripts/windows-msix.sh to pack beside the ones for Intel and
# AMD that scripts/windows-installer.sh builds. Zig is the C compiler and linker: MinGW-w64's
# GCC has no ARM64.
#
# Needs Rust's aarch64-pc-windows-gnullvm target, Zig and cargo-zigbuild, LLVM's
# llvm-windres, Perl and make. On Ubuntu:
#
#   rustup target add aarch64-pc-windows-gnullvm
#   apt-get install llvm clang perl make
#   python3 -m venv zig && zig/bin/pip install ziglang cargo-zigbuild && PATH="$PWD/zig/bin:$PATH"
#
# LLVM_WINDRES says where llvm-windres is when it is not on the PATH. The build-time settings
# are taken from the environment, as in scripts/windows-installer.sh. Nothing is signed.
set -euo pipefail
cd "$(dirname "$0")/.."

TARGET=aarch64-pc-windows-gnullvm
OUT="${CARGO_TARGET_DIR:-target}"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"

stop() { echo "windows-arm64: $*" >&2; exit 1; }
for tool in cargo cargo-zigbuild clang perl make; do
  command -v "$tool" > /dev/null || stop "$tool is missing (see the top of this script)"
done
WINDRES="${LLVM_WINDRES:-$(command -v llvm-windres || true)}"
[ -x "$WINDRES" ] || stop "llvm-windres is missing: LLVM_WINDRES=<where it is>"
if command -v zig > /dev/null; then ZIG=(zig)
elif command -v python-zig > /dev/null; then ZIG=(python-zig)
else stop "zig is missing (see the top of this script)"; fi

scripts/gpui-patch.sh sync
(cd third_party/gpui/gpui_renderer_d3d11/src && sha256sum --check --quiet "$PWD/../../../../windows/shaders/SOURCE.sha256") \
  || stop "GPUI's shaders changed: compile them again on Windows (windows/shaders/README.md)"
export GPUI_SHADERS_DIR="$PWD/windows/shaders"

WORK="$OUT/windows-arm64"
mkdir -p "$WORK/input" "$WORK/bin"
WORK="$(cd "$WORK" && pwd)"

# The names the builds of the crates look for.
wrap() { printf '#!/bin/sh\nexec %s "$@"\n' "$2" > "$WORK/bin/$1"; chmod +x "$WORK/bin/$1"; }
wrap aarch64-w64-mingw32-windres "$WINDRES --target=aarch64-w64-mingw32"
wrap openssl-cc "${ZIG[*]} cc -target aarch64-windows-gnu -g0"
wrap openssl-ar "${ZIG[*]} ar"
wrap openssl-ranlib "${ZIG[*]} ranlib"
export PATH="$WORK/bin:$PATH"

# OpenSSL: the source openssl-src has for the other systems, which cannot build it for this
# target itself. Built once for each of its versions.
cargo fetch --locked --target "$TARGET"
SOURCE_VERSION="$(sed -n '/^name = "openssl-src"$/{n;s/^version = "\(.*\)"/\1/p}' Cargo.lock)"
SOURCE="$(find "${CARGO_HOME:-$HOME/.cargo}/registry/src" -maxdepth 2 -name "openssl-src-$SOURCE_VERSION" -print -quit)"
[ -d "$SOURCE/openssl" ] || stop "the source of openssl-src $SOURCE_VERSION was not found"
OPENSSL="$WORK/openssl-$SOURCE_VERSION"
if [ ! -f "$OPENSSL/lib/libcrypto.a" ]; then
  BUILD="$(mktemp -d)"
  trap 'rm -rf "$BUILD"' EXIT
  cp -r "$SOURCE/openssl" "$BUILD/openssl"
  (
    cd "$BUILD/openssl"
    CC="$WORK/bin/openssl-cc" AR="$WORK/bin/openssl-ar" RANLIB="$WORK/bin/openssl-ranlib" \
      ./Configure mingwarm64 no-shared no-tests no-apps no-docs no-module no-legacy no-comp \
      no-zlib no-ssl3 no-camellia no-idea no-seed no-engine no-async \
      --prefix="$OPENSSL" --openssldir=/usr/local/ssl --libdir=lib
    make -j"$(nproc)" build_libs
    make install_dev
  ) > "$WORK/openssl.log" 2>&1 || { tail -20 "$WORK/openssl.log" >&2; stop "OpenSSL did not build"; }
fi
export AARCH64_PC_WINDOWS_GNULLVM_OPENSSL_NO_VENDOR=1
export AARCH64_PC_WINDOWS_GNULLVM_OPENSSL_DIR="$OPENSSL"
export AARCH64_PC_WINDOWS_GNULLVM_OPENSSL_STATIC=1

# mirador.exe's icon and version details, which build.rs gives it only on Windows.
sed -e "s|@ICON@|$PWD/assets/windows/mirador.ico|" -e "s/@NUMBERS@/${VERSION//./,},0/" \
  -e "s/@VERSION@/$VERSION/" windows/mirador.rc.in > "$WORK/mirador.rc"
aarch64-w64-mingw32-windres -c 65001 "$WORK/mirador.rc" -O coff -o "$WORK/mirador-icon.o"

build() { cargo-zigbuild rustc --locked --release --target "$TARGET" "$@"; }
build --bin mirador-mcp
build --bin mirador -- -C link-arg="$WORK/mirador-icon.o"

BUILT="$OUT/$TARGET/release"
cp "$BUILT/mirador.exe" "$BUILT/mirador-mcp.exe" "$WORK/input/"
loader="$(find "$BUILT/build" -path '*arm64/WebView2Loader.dll' -print -quit)"
[ -n "$loader" ] || stop "WebView2Loader.dll was not found in $BUILT/build"
cp "$loader" "$WORK/input/"
ls -l "$WORK/input"
