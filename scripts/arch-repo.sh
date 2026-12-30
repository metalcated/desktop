#!/usr/bin/env bash
# Builds a release's Arch packages (mirador-bin, the PKGBUILD's) and Mirador's pacman
# repositories from them, all signed: one for x86_64 and one for aarch64 (Arch Linux ARM).
#
#   scripts/arch-repo.sh <folder with mirador-<version>-linux-{x86_64,aarch64}.tar.gz> <output folder>
#
# Run as root on Arch Linux (the publish job runs it in the official archlinux container,
# x86_64): makepkg runs as a user of its own. The package only copies the release's files,
# so the aarch64 one is made here too (makepkg with CARCH=aarch64), and no Arch Linux ARM
# image (none is official) ever sees the key. The repositories are nimbra.me/arch/<arch>:
# the website sends mirador.db and its signature to the newest GitHub Release that has them,
# and the package to its own release. Written to the output folder, as the release assets,
# for each <arch>:
#
#   arch-<arch>-mirador.db, arch-<arch>-mirador.db.sig,
#   mirador-bin-<version>-1-<arch>.pkg.tar.zst, mirador-bin-<version>-1-<arch>.pkg.tar.zst.sig
#
# The signing key is the APT repository's, from MIRADOR_APT_SIGNING_KEY (an armored secret
# key), imported into a GnuPG folder of its own that is deleted after.
set -euo pipefail

if [ $# -ne 2 ]; then
  echo "usage: $0 <packages folder> <output folder>" >&2
  exit 2
fi
here="$(cd "$(dirname "$0")" && pwd)"
packages="$(cd "$1" && pwd)"
mkdir -p "$2"
out="$(cd "$2" && pwd)"
: "${MIRADOR_APT_SIGNING_KEY:?MIRADOR_APT_SIGNING_KEY is not set}"

found=("$packages"/mirador-*-linux-x86_64.tar.gz)
if [ ! -f "${found[0]}" ] || [ "${#found[@]}" -ne 1 ]; then
  echo "need exactly one mirador-<version>-linux-x86_64.tar.gz in $packages" >&2
  exit 1
fi
tarball="${found[0]}"
version="$(basename "$tarball")"
version="${version#mirador-}"
version="${version%-linux-x86_64.tar.gz}"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
chmod 755 "$work"

pacman -Sy --needed --noconfirm --quiet fakeroot >/dev/null

# The packages, as `makepkg -si` with the release's PKGBUILD makes them, from the tarballs
# here (makepkg checks their SHA-256s). Their dependencies are needed only to install them.
id -u mirador-build >/dev/null 2>&1 || useradd --system --no-create-home mirador-build
arches=(x86_64 aarch64)
for arch in "${arches[@]}"; do
  build="$work/build-$arch"
  mkdir "$build"
  "$here/pkgbuild.sh" "$version" "$packages" >"$build/PKGBUILD"
  cp "$packages/mirador-$version-linux-$arch.tar.gz" "$build/"
  sed "s/^CARCH=.*/CARCH=\"$arch\"/" /etc/makepkg.conf >"$build/makepkg.conf"
  chown -R mirador-build "$build"
  (cd "$build" && runuser -u mirador-build -- makepkg --config "$build/makepkg.conf" \
    --nodeps --noconfirm >/dev/null)
  test -f "$build/mirador-bin-$version-1-$arch.pkg.tar.zst"
done

# Signed with the release key only, from a GnuPG folder of its own.
export GNUPGHOME="$work/gnupg"
mkdir -m 700 "$GNUPGHOME"
printf '%s\n' "$MIRADOR_APT_SIGNING_KEY" | gpg --batch --quiet --import 2>/dev/null
key="$(gpg --batch --with-colons --list-secret-keys | awk -F: '/^fpr/ {print $10; exit}')"
if [ -z "$key" ]; then
  echo "MIRADOR_APT_SIGNING_KEY holds no secret key" >&2
  exit 1
fi
sign() { gpg --batch --yes --local-user "$key" --digest-algo SHA512 --detach-sign -o "$1.sig" "$1"; }

for arch in "${arches[@]}"; do
  pkg="mirador-bin-$version-1-$arch.pkg.tar.zst"
  repo="$work/repo-$arch"
  mkdir "$repo"
  cp "$work/build-$arch/$pkg" "$repo/"
  sign "$repo/$pkg"
  # The database names the package and carries its signature.
  repo-add --quiet "$repo/mirador.db.tar.gz" "$repo/$pkg"
  sign "$repo/mirador.db.tar.gz"
  cp "$repo/mirador.db.tar.gz" "$out/arch-$arch-mirador.db"
  cp "$repo/mirador.db.tar.gz.sig" "$out/arch-$arch-mirador.db.sig"
  cp "$repo/$pkg" "$repo/$pkg.sig" "$out/"
  chmod 644 "$out/arch-$arch-mirador.db" "$out/arch-$arch-mirador.db.sig" "$out/$pkg" "$out/$pkg.sig"
  ls "$out/arch-$arch-mirador.db" "$out/arch-$arch-mirador.db.sig" "$out/$pkg" "$out/$pkg.sig"
done
