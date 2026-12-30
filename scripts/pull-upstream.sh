#!/usr/bin/env bash
# Brings a release of Nimbra into Mirador, on a branch of its own.
#
#   scripts/pull-upstream.sh                        # the newest release
#   scripts/pull-upstream.sh v0.1.89                # that one (or a branch, such as main)
#   scripts/pull-upstream.sh --check                # only say whether there is a newer one
#   scripts/pull-upstream.sh --in ../mirador-core   # the same for the engine, iOS or Android
#
# Everything here was renamed from Nimbra to Mirador, so a release can't be merged as it is.
# This gives the release, and the one before that is here already, the new name with
# scripts/rename-from-nimbra.py, and brings in what changed between the two. The commit it
# makes is a merge of the release itself, so git knows it is here. docs/upstream.md has more.
#
# It starts branch upstream-<release> from the branch you are on. If the release and Mirador
# changed the same lines, it stops with those files listed. It only ever fetches from
# upstream, and pushes nothing anywhere.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
die() { echo "error: $*" >&2; exit 1; }

check=""
wanted=""
dir="$HERE/.."
while [ $# -gt 0 ]; do
  case "$1" in
    --check) check=1 ;;
    --in) [ $# -gt 1 ] || die "--in needs a checkout"; dir="$2"; shift ;;
    -*) die "unknown option $1" ;;
    *) wanted="$1" ;;
  esac
  shift
done
cd "$dir"
cd "$(git rev-parse --show-toplevel)"

origin="$(git remote get-url origin 2>/dev/null || true)"
name="$(basename "${origin:-$PWD}" .git)"
git remote get-url upstream >/dev/null 2>&1 ||
  die "no upstream remote. Add it: git remote add upstream https://github.com/nimbra-mail/${name#mirador-}.git"

# Asked of upstream itself: Mirador's own tags, which may look newer, are not Nimbra's releases.
if [ -z "$wanted" ]; then
  wanted="$(git ls-remote --tags --refs upstream 'v*' | sed 's|.*refs/tags/||' |
    grep -E '^v[0-9]+(\.[0-9]+)*$' | sort -V | tail -n 1 || true)"
  [ -n "$wanted" ] || die "upstream has no releases. Name a branch: scripts/pull-upstream.sh main"
fi
git fetch --quiet --no-tags upstream "refs/tags/$wanted" 2>/dev/null ||
  git fetch --quiet --no-tags upstream "refs/heads/$wanted" 2>/dev/null ||
  die "upstream has no release or branch $wanted"
theirs="$(git rev-parse --verify 'FETCH_HEAD^{commit}')"

if git merge-base --is-ancestor "$theirs" HEAD; then
  echo "Up to date: this branch already has $wanted."
  exit 0
fi
if [ -n "$check" ]; then
  echo "$wanted is out, and this branch does not have it. Bring it in: scripts/pull-upstream.sh"
  exit 0
fi
before="$(git merge-base HEAD "$theirs")" ||
  die "this checkout and $wanted have no commit in common. If it is a shallow clone: git fetch --unshallow"

[ -z "$(git status --porcelain --untracked-files=no)" ] || die "commit your changes first"
from="$(git branch --show-current)"
[ -n "$from" ] || die "switch to a branch first"
branch="upstream-$wanted"
git rev-parse --quiet --verify "refs/heads/$branch" >/dev/null &&
  die "branch $branch is there already: go on in it, or delete it to start again"

work="$(mktemp -d)"
tidy() {
  git worktree remove --force "$work/tree" >/dev/null 2>&1 || true
  rm -rf "$work"
}
trap tidy EXIT

# The tree of commit $1 with Mirador's name in it, as a commit after $2 (if any).
renamed() {
  git worktree add --quiet --detach "$work/tree" "$1"
  (
    cd "$work/tree"
    python3 "$HERE/rename-from-nimbra.py" . >/dev/null
    # Other names are of other lengths: Rust's lines break elsewhere.
    git ls-files -z -- '*.rs' | while IFS= read -r -d '' file; do
      if rustfmt --edition 2024 <"$file" >"$work/formatted" 2>/dev/null; then
        cmp -s "$work/formatted" "$file" || cat "$work/formatted" >"$file"
      fi
    done
    git add --update
    git commit-tree -m "$1, as Mirador" ${2:+-p "$2"} "$(git write-tree)"
  )
  git worktree remove --force "$work/tree"
}
echo "Giving $wanted Mirador's name..."
ours_then="$(renamed "$before" "")"
theirs_now="$(renamed "$theirs" "$ours_then")"

git switch --quiet --create "$branch"
settled=1
git cherry-pick --no-commit "$theirs_now" >/dev/null 2>&1 || settled=""
if [ -z "$settled" ] && [ -z "$(git diff --name-only --diff-filter=U)" ]; then
  git switch --quiet "$from"
  git branch --quiet --delete "$branch"
  die "$wanted could not be brought in (an untracked file in the way?); nothing changed"
fi
# What is committed next is a merge of the release itself.
echo "$theirs" >"$(git rev-parse --git-path MERGE_HEAD)"
echo "chore: bring in Nimbra ${wanted#v}" >"$(git rev-parse --git-path MERGE_MSG)"
: >"$(git rev-parse --git-path MERGE_MODE)"
if [ -z "$settled" ]; then
  echo
  echo "$wanted and Mirador changed the same lines in:"
  git diff --name-only --diff-filter=U | sed 's/^/  /'
  echo "Settle them, git add those files and git commit. Or go back to $from:"
  echo "  git merge --abort && git switch $from && git branch --delete $branch"
  exit 1
fi
git commit --quiet --no-edit
[ ! -x scripts/gpui-patch.sh ] || scripts/gpui-patch.sh sync
echo
echo "$wanted is in on $branch. Before using it, run the tests, then:"
echo "  git push -u origin $branch"
echo "Open a pull request into Mirador's own main, and merge it with a merge commit, not a"
echo "squash: git then knows Mirador has $wanted, and the next release brings only what is new."
