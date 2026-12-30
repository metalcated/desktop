#!/usr/bin/env bash
# Puts a release's Linux files into Mirador's own download mirror: a folder of plain files,
# ready to be copied to the web server at the address in linux/package-source.
#
#   scripts/linux-mirror.sh <folder with the release's files> <mirror folder>
#
# From the release folder it takes what is there, for either machine (x86_64, aarch64):
#
#   mirador_<version>_<debarch>.deb             apt/     an APT repository (suite stable, main)
#   mirador-<version>-1.<arch>.rpm              rpm/<arch>/  a DNF and zypper repository
#   latest-{tarball,appimage}-<arch>.json,      the feeds the tarball and the AppImage update
#   and the tarball or AppImage each names      from, and releases/<version>/ with the files
#
# A mirror folder that has earlier versions keeps them: the new files are added and the
# indexes made again. The feeds arrive signed with the update key (fork-release.yml); their
# signature doesn't cover the address, so it is set to the mirror's here without that key.
#
# The packages and the indexes are signed with Mirador's package key, from
# MIRADOR_APT_SIGNING_KEY (an armored secret key), imported into a GnuPG folder of its own
# that is deleted after. The key must be the one the packages trust
# (linux/mirador-archive-key.asc), or the script stops.
#
# Runs on Ubuntu 22.04 or newer: apt-utils, createrepo-c, gnupg, jq, rpm. Copy the result to
# the server in two passes, so nobody reads an index before its files are there: first
# without, then with, apt/dists, repodata and latest-*.json. docs/platforms.md.
set -euo pipefail

if [ $# -ne 2 ]; then
  echo "usage: $0 <release folder> <mirror folder>" >&2
  exit 2
fi
here="$(cd "$(dirname "$0")/.." && pwd)"
files="$(cd "$1" && pwd)"
mkdir -p "$2"
mirror="$(cd "$2" && pwd)"
: "${MIRADOR_APT_SIGNING_KEY:?MIRADOR_APT_SIGNING_KEY is not set}"
address="$(cat "$here/linux/package-source")"
case "$address" in
  https://*[!/]) ;;
  *) echo "linux/package-source needs an https address without a slash at its end" >&2; exit 1 ;;
esac

work="$(mktemp -d)"
trap 'gpgconf --kill gpg-agent 2>/dev/null || true; rm -rf "$work"' EXIT
export GNUPGHOME="$work/gnupg"
mkdir -m 700 "$GNUPGHOME"
fingerprint() { gpg --batch --with-colons "$@" 2>/dev/null | awk -F: '/^fpr/ {print $10; exit}'; }
printf '%s\n' "$MIRADOR_APT_SIGNING_KEY" | gpg --batch --quiet --import 2>/dev/null
key="$(fingerprint --list-secret-keys)"
trusted="$(fingerprint --show-keys "$here/linux/mirador-archive-key.asc")"
if [ -z "$key" ] || [ "$key" != "$trusted" ]; then
  echo "MIRADOR_APT_SIGNING_KEY is not the secret half of linux/mirador-archive-key.asc" >&2
  exit 1
fi
sign() { gpg --batch --yes --local-user "$key" --digest-algo SHA512 "$@"; }
gpg --batch --armor --export "$key" >"$mirror/mirador.asc"

# A version that is out must not change under its name: caches and people's checksums hold it.
add() {
  local to="$2/$(basename "$1")"
  mkdir -p "$2"
  if [ -e "$to" ] && ! cmp -s "$1" "$to"; then
    echo "$to is there already and differs: give the release a new version" >&2
    exit 1
  fi
  cp "$1" "$to"
}

shopt -s nullglob
debs=("$files"/mirador_*_{amd64,arm64}.deb)
rpms=("$files"/mirador-*-1.{x86_64,aarch64}.rpm)
feeds=("$files"/latest-tarball-*.json "$files"/latest-appimage-*.json)
shopt -u nullglob
if [ $((${#debs[@]} + ${#rpms[@]} + ${#feeds[@]})) -eq 0 ]; then
  echo "no .deb, .rpm or update feed in $files" >&2
  exit 1
fi

if [ ${#debs[@]} -gt 0 ]; then
  for deb in "${debs[@]}"; do add "$deb" "$mirror/apt/pool/main/m/mirador"; done
  # Made beside the index in use and swapped in whole. By-Hash lets apt read an index that a
  # newer release has just replaced.
  dists="$work/dists/stable"
  for arch in amd64 arm64; do
    into="$dists/main/binary-$arch"
    mkdir -p "$into/by-hash/SHA256" "$into/by-hash/SHA512"
    (cd "$mirror/apt" && apt-ftparchive --arch "$arch" packages pool) >"$into/Packages"
    gzip -9nk "$into/Packages"
  done
  apt-ftparchive \
    -o APT::FTPArchive::Release::Origin=Mirador \
    -o APT::FTPArchive::Release::Label=Mirador \
    -o APT::FTPArchive::Release::Suite=stable \
    -o APT::FTPArchive::Release::Codename=stable \
    -o APT::FTPArchive::Release::Components=main \
    -o "APT::FTPArchive::Release::Architectures=amd64 arm64" \
    -o APT::FTPArchive::Release::Acquire-By-Hash=yes \
    -o "APT::FTPArchive::Release::Description=Mirador, a calm, fast email client" \
    release "$dists" >"$work/Release"
  mv "$work/Release" "$dists/Release"
  for index in "$dists"/main/binary-*/Packages*; do
    by="$(dirname "$index")/by-hash"
    cp "$index" "$by/SHA256/$(sha256sum "$index" | cut -d' ' -f1)"
    cp "$index" "$by/SHA512/$(sha512sum "$index" | cut -d' ' -f1)"
  done
  sign --clearsign -o "$dists/InRelease" "$dists/Release"
  sign --armor --detach-sign -o "$dists/Release.gpg" "$dists/Release"
  mkdir -p "$mirror/apt/dists/stable"
  cp -R "$dists/." "$mirror/apt/dists/stable/"
fi

if [ ${#rpms[@]} -gt 0 ]; then
  rpm --dbpath "$work/rpmdb" --initdb
  rpmkeys --dbpath "$work/rpmdb" --import "$mirror/mirador.asc"
  for rpm in "${rpms[@]}"; do
    arch="${rpm%.rpm}"
    arch="${arch##*.}"
    repo="$mirror/rpm/$arch"
    mkdir -p "$repo"
    # Signing changes the file, so a copy is signed, and one that is out already stays.
    if [ -e "$repo/$(basename "$rpm")" ]; then
      echo "$(basename "$rpm") is in the mirror already: kept as it is"
    else
      cp "$rpm" "$work/"
      signed="$work/$(basename "$rpm")"
      rpmsign --addsign --define "_gpg_name $key" --define "_gpg_path $GNUPGHOME" \
        --define "__gpg $(command -v gpg)" "$signed" >/dev/null
      rpmkeys --dbpath "$work/rpmdb" --checksig "$signed" | grep -q ': digests signatures OK$'
      mv "$signed" "$repo/"
    fi
    createrepo_c --quiet --no-database --general-compress-type=gz --retain-old-md 2 "$repo"
    sign --armor --detach-sign -o "$repo/repodata/repomd.xml.asc" "$repo/repodata/repomd.xml"
  done
fi

for feed in "${feeds[@]}"; do
  version="$(jq -er .version "$feed")"
  url="$(jq -er .url "$feed")"
  file="$files/$(basename "$url")"
  echo "$(jq -er .sha256 "$feed")  $file" | sha256sum --quiet --check -
  add "$file" "$mirror/releases/$version"
  jq --arg url "$address/releases/$version/$(basename "$file")" '.url = $url' "$feed" \
    >"$mirror/$(basename "$feed")"
done

find "$mirror" -type d -exec chmod 755 {} +
find "$mirror" -type f -exec chmod 644 {} +
(cd "$mirror" && find . -type f | sort)
