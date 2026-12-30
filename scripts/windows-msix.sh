#!/usr/bin/env bash
# Gets Mirador for Windows ready to be packed as an MSIX, the form the Microsoft Store takes:
#
#   scripts/windows-msix.sh [<folder with mirador.exe, mirador-mcp.exe and WebView2Loader.dll>...]
#
# Leaves target/installer/msix/, a folder to copy to a PC with Windows (a virtual machine will
# do). There, windows/msix/pack.ps1, which is in it, packs it. That last step is not done here
# because Microsoft's makepri and makeappx use parts of Windows that Wine lacks.
#
# The programs are the ones scripts/windows-installer.sh built, unless other folders are given:
# run that first. One folder for each kind of processor (Intel and AMD, ARM); with both, the
# packages also go in one bundle. The package is windows/msix/ (its manifest and pictures)
# with those programs in it; src/package_windows.rs is what Mirador does differently there.
#
# Needs SDK_TOOLS=<the folder with Microsoft's makeappx.exe, makepri.exe and signtool.exe for
# that PC>: the NuGet package Microsoft.Windows.SDK.BuildTools has it as bin/<version>/x64, or
# arm64.
#
# The Store refuses a version that starts with 0 and keeps the last of the four numbers for
# itself, so 0.1.88 is packed as 1.1.88.0. PACKAGE_VERSION says another.
set -euo pipefail
cd "$(dirname "$0")/.."

INPUTS=("$@")
[ $# -gt 0 ] || INPUTS=("${CARGO_TARGET_DIR:-target}/windows-installer/input")
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
IFS=. read -r major minor patch <<< "$VERSION"
PACKAGE_VERSION="${PACKAGE_VERSION:-$((major + 1)).$minor.$patch.0}"

stop() { echo "windows-msix: $*" >&2; exit 1; }
for tool in makeappx.exe makepri.exe signtool.exe; do
  [ -f "${SDK_TOOLS:-}/$tool" ] || stop "SDK_TOOLS must be the folder with Microsoft's $tool"
done
PROGRAMS=(mirador.exe mirador-mcp.exe WebView2Loader.dll)

# The kind of processor a program is for, as a package's manifest names it.
architecture() {
  python3 - "$1" <<'PY'
import struct, sys
with open(sys.argv[1], "rb") as program:
    program.seek(0x3C)
    program.seek(struct.unpack("<I", program.read(4))[0])
    signature, machine = struct.unpack("<4sH", program.read(6))
names = {0x8664: "x64", 0xAA64: "arm64"}
if signature != b"PE\0\0" or machine not in names:
    sys.exit(f"windows-msix: {sys.argv[1]} is not a program for x64 or ARM64")
print(names[machine])
PY
}

OUT=target/installer/msix
mkdir -p "$OUT/tools"
for input in "${INPUTS[@]}"; do
  for file in "${PROGRAMS[@]}"; do
    [ -f "$input/$file" ] || stop "$input/$file is missing: run scripts/windows-installer.sh first"
  done
  kind="$(architecture "$input/mirador.exe")"
  for file in "${PROGRAMS[@]}"; do
    [ "$(architecture "$input/$file")" = "$kind" ] || stop "$input/$file is not for $kind, as mirador.exe is"
  done
  package="$OUT/package-$kind"
  mkdir -p "$package/Assets"
  for file in "${PROGRAMS[@]}"; do cp "$input/$file" "$package/"; done
  cp windows/msix/Assets/*.png "$package/Assets/"
  sed -e "s/@VERSION@/$PACKAGE_VERSION/" -e "s/@ARCHITECTURE@/$kind/" windows/msix/AppxManifest.xml \
    > "$package/AppxManifest.xml"
  echo "$package: $PACKAGE_VERSION for $kind"
done
for file in makeappx.exe makepri.exe signtool.exe signtool.exe.manifest appxpackaging.dll appxsip.dll \
  opcservices.dll mrmsupport.dll mssign32.dll wintrust.dll wintrust.dll.ini \
  Microsoft.Windows.Build.{Appx.AppxPackaging,Appx.AppxSip,Appx.OpcServices,Signing.mssign32,Signing.wintrust}.dll.manifest; do
  if [ -f "$SDK_TOOLS/$file" ]; then cp "$SDK_TOOLS/$file" "$OUT/tools/"; fi
done
cp windows/msix/pack.ps1 windows/msix/install-test.ps1 windows/msix/install-test.cmd "$OUT/"
echo "$OUT is ready: run pack.ps1 in it on Windows"
