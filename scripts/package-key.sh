#!/usr/bin/env bash
# Makes the key Mirador's Linux package source is signed with (scripts/linux-mirror.sh), once.
#
#   scripts/package-key.sh [<file for the public half>]
#
# The secret half goes to ~/.config/mirador/apt-signing-key.asc, readable by you alone. Whoever
# has it can sign an update that every Linux copy installed from a .deb or .rpm accepts, so it
# never goes into the repository or onto the server. Without it no such copy can be updated from
# the source again, so keep a copy in a password manager.
#
# The public half goes into the packages: linux/mirador-archive-key.asc in this checkout, unless
# another file is named. Only then does the script need no checkout, so it can be piped to bash.
#
# Uses gpg, or where there is none (a Mac) Docker: an Ubuntu container that is gone afterwards,
# and its image too, unless that was there before. Never replaces a secret key that is there.
set -euo pipefail

if [ $# -gt 1 ]; then
  echo "usage: $0 [<file for the public half>]" >&2
  exit 2
fi
public="${1:-$(cd "$(dirname "$0")/.." && pwd)/linux/mirador-archive-key.asc}"
secret="$HOME/.config/mirador/apt-signing-key.asc"
image=ubuntu:24.04
if [ -e "$secret" ]; then
  echo "$secret is there already, and stays as it is." >&2
  exit 1
fi
if [ ! -d "$(dirname "$public")" ]; then
  echo "There is no folder $(dirname "$public") for the public half." >&2
  exit 1
fi

# RSA 4096, which every apt, dnf and zypper in use can check. No end date: a source whose key
# has run out stops working for everyone. Prints the secret half, the public one, the fingerprint.
# shellcheck disable=SC2016 # Expanded by the shell that runs it, not here.
make='
  set -eu
  GNUPGHOME="$(mktemp -d)"
  export GNUPGHOME
  trap "gpgconf --kill all; rm -rf \"$GNUPGHOME\"" EXIT
  gpg --batch --quiet --passphrase "" --quick-generate-key "Mirador packages" rsa4096 sign never
  gpg --batch --armor --export-secret-keys
  gpg --batch --armor --export
  gpg --batch --with-colons --list-keys | sed -n "s/^fpr:*\([0-9A-F]*\):\$/fingerprint \1/p"'

umask 077
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failed() {
  cat "$work/log" >&2
  echo "The key was not made." >&2
  exit 1
}
if command -v gpg >/dev/null; then
  sh -c "$make" >"$work/made" 2>"$work/log" </dev/null || failed
elif command -v docker >/dev/null; then
  docker info >/dev/null 2>&1 || { echo "Docker isn't running: start it and run this again." >&2; exit 1; }
  echo "Making the key in Docker. This takes about a minute."
  had="$(docker images --quiet "$image")"
  docker run --rm "$image" sh -c "
    { apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends gnupg; } >&2
    $make" >"$work/made" 2>"$work/log" </dev/null || failed
  [ -n "$had" ] || docker rmi "$image" >/dev/null
else
  echo "Neither gpg nor Docker is here to make the key with." >&2
  exit 1
fi

# half <PRIVATE|PUBLIC>: that block of what was made.
half() { sed -n "/^-----BEGIN PGP $1 KEY BLOCK-----\$/,/^-----END PGP $1 KEY BLOCK-----\$/p" "$work/made"; }
half PRIVATE >"$work/secret"
half PUBLIC >"$work/public"
if [ ! -s "$work/secret" ] || [ ! -s "$work/public" ]; then
  failed
fi
mkdir -p "$(dirname "$secret")"
# Not over a key that came in the meantime.
(set -o noclobber && cat "$work/secret" >"$secret")
cat "$work/public" >"$public"
chmod 644 "$public"
echo "Made, with the $(grep '^fingerprint ' "$work/made")."
echo "The secret half is in $secret. Put a copy in your password manager."
echo "The public half is in $public."
