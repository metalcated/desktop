#!/usr/bin/env bash
# Gets Mirador for Windows ready to be packed as an MSIX, the form the Microsoft Store takes:
#
#   scripts/windows-msix.sh [<folder with mirador.exe, mirador-mcp.exe and WebView2Loader.dll>]
#
# Leaves target/installer/msix/, a folder to copy to a PC with Windows (a virtual machine will
# do). There, windows/msix/pack.ps1, which is in it, packs it. That last step is not done here
# because Microsoft's makepri and makeappx use parts of Windows that Wine lacks.
#
# The programs are the ones scripts/windows-installer.sh built, unless another folder is given:
# run that first. The package is windows/msix/ (its manifest and pictures) with those programs
# in it; src/package_windows.rs is what Mirador does differently there.
#
# Needs SDK_TOOLS=<the folder with Microsoft's makeappx.exe, makepri.exe and signtool.exe for
# that PC>: the NuGet package Microsoft.Windows.SDK.BuildTools has it as bin/<version>/x64, or
# arm64.
#
# The Store refuses a version that starts with 0 and keeps the last of the four numbers for
# itself, so 0.1.88 is packed as 1.1.88.0. PACKAGE_VERSION says another.
set -euo pipefail
cd "$(dirname "$0")/.."

INPUT="${1:-${CARGO_TARGET_DIR:-target}/windows-installer/input}"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
IFS=. read -r major minor patch <<< "$VERSION"
PACKAGE_VERSION="${PACKAGE_VERSION:-$((major + 1)).$minor.$patch.0}"

stop() { echo "windows-msix: $*" >&2; exit 1; }
for tool in makeappx.exe makepri.exe signtool.exe; do
  [ -f "${SDK_TOOLS:-}/$tool" ] || stop "SDK_TOOLS must be the folder with Microsoft's $tool"
done
PROGRAMS=(mirador.exe mirador-mcp.exe WebView2Loader.dll)
for file in "${PROGRAMS[@]}"; do
  [ -f "$INPUT/$file" ] || stop "$INPUT/$file is missing: run scripts/windows-installer.sh first"
done

OUT=target/installer/msix
mkdir -p "$OUT/package/Assets" "$OUT/tools"
for file in "${PROGRAMS[@]}"; do cp "$INPUT/$file" "$OUT/package/"; done
cp windows/msix/Assets/*.png "$OUT/package/Assets/"
sed "s/@VERSION@/$PACKAGE_VERSION/" windows/msix/AppxManifest.xml > "$OUT/package/AppxManifest.xml"
for file in makeappx.exe makepri.exe signtool.exe signtool.exe.manifest appxpackaging.dll appxsip.dll \
  opcservices.dll mrmsupport.dll mssign32.dll wintrust.dll wintrust.dll.ini \
  Microsoft.Windows.Build.{Appx.AppxPackaging,Appx.AppxSip,Appx.OpcServices,Signing.mssign32,Signing.wintrust}.dll.manifest; do
  if [ -f "$SDK_TOOLS/$file" ]; then cp "$SDK_TOOLS/$file" "$OUT/tools/"; fi
done
cp windows/msix/pack.ps1 windows/msix/install-test.ps1 windows/msix/install-test.cmd "$OUT/"
echo "$OUT is ready for $PACKAGE_VERSION: run pack.ps1 in it on Windows"
