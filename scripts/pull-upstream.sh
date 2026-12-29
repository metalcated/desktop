#!/usr/bin/env bash
# Brings a release of Nimbra into this fork, on a branch of its own.
#
#   scripts/pull-upstream.sh            # the newest release
#   scripts/pull-upstream.sh v0.1.89    # that one
#   scripts/pull-upstream.sh --check    # only say whether there is a newer one
#
# It starts branch upstream-<release> from the branch you are on and merges the release into
# it. A release is a v* tag of the `upstream` remote; alphas and betas are taken only by name.
# If the release and the fork changed the same lines, it stops with those files listed.
# It only ever fetches from upstream, and pushes nothing anywhere.
set -euo pipefail
cd "$(dirname "$0")/.."

URL=https://github.com/nimbra-mail/desktop.git
die() { echo "error: $*" >&2; exit 1; }

check=""
wanted=""
case "${1:-}" in
  --check) check=1 ;;
  -*) die "unknown option $1" ;;
  *) wanted="${1:-}" ;;
esac

git remote get-url upstream >/dev/null 2>&1 ||
  die "no upstream remote. Add it: git remote add upstream $URL"
git fetch --quiet upstream 'refs/tags/v*:refs/tags/v*'

if [ -n "$wanted" ]; then
  tag="$wanted"
  git rev-parse --quiet --verify "refs/tags/$tag" >/dev/null || die "upstream has no release $tag"
else
  # Asked of upstream itself: the fork's own releases (v0.1.8801) are v* tags here too, and
  # would pass for newer ones.
  tag="$(git ls-remote --tags --refs upstream 'v*' | sed 's|.*refs/tags/||' | grep -E '^v[0-9]+(\.[0-9]+)*$' | sort -t. -k1.2,1n -k2,2n -k3,3n | tail -n 1 || true)"
  [ -n "$tag" ] || die "upstream has no releases"
fi

if git merge-base --is-ancestor "refs/tags/$tag" HEAD; then
  echo "Up to date: this branch already has $tag."
  exit 0
fi
if [ -n "$check" ]; then
  echo "$tag is out, and this branch does not have it. Bring it in: scripts/pull-upstream.sh"
  exit 0
fi

[ -z "$(git status --porcelain --untracked-files=no)" ] || die "commit your changes first"
from="$(git branch --show-current)"
[ -n "$from" ] || die "switch to a branch first"
branch="upstream-$tag"
git rev-parse --quiet --verify "refs/heads/$branch" >/dev/null &&
  die "branch $branch is there already: go on in it, or delete it to start again"

git switch --quiet --create "$branch"
if ! git merge --no-ff -m "chore: bring in Nimbra ${tag#v}" "refs/tags/$tag"; then
  # Stopped before it began (an untracked file in the way, no name set for commits).
  if ! git rev-parse --quiet --verify MERGE_HEAD >/dev/null; then
    git switch --quiet "$from"
    git branch --quiet --delete "$branch"
    die "$tag could not be merged; nothing changed"
  fi
  echo
  echo "$tag and this fork changed the same lines in:"
  git diff --name-only --diff-filter=U | sed 's/^/  /'
  echo "Settle them, git add those files and git commit. Or go back to $from:"
  echo "  git merge --abort && git switch $from && git branch --delete $branch"
  exit 1
fi

scripts/gpui-patch.sh sync
echo
echo "$tag is merged on $branch. Before using it:"
echo "  cargo test"
echo "  git push -u origin $branch"
echo "Then open a pull request into the fork's own main, and merge it with a merge commit, not"
echo "a squash: git then knows the fork has $tag, and the next release brings only what is new."
