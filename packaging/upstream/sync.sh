#!/usr/bin/env bash
# Bring a release of EffectCraft, the PC app, into Mobicraft.
#
#   packaging/upstream/sync.sh [v0.28.0]      (default: the newest release)
#
# The branch `upstream` holds nothing but EffectCraft's releases, one commit each. This adds the
# new release to it and merges it here, so only what both sides changed can conflict.
#
# Exit status: 0 merged (or nothing new), 2 the merge needs a person: the conflicts are listed and
# left in the working tree; solve them and `git commit`, or `git merge --abort`.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
URL="${EFFECTCRAFT_URL:-https://github.com/storytold/effectcraft.git}"
# Files that are Mobicraft's own even where EffectCraft has one of the same name.
OURS=(.github README.md .gitignore sonar-project.properties)

[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "Commit or stash your changes first." >&2; exit 1; }
git rev-parse -q --verify upstream >/dev/null || git fetch -q origin upstream:upstream
have="$(git log -1 --format=%s upstream | sed 's/^EffectCraft //')"
tag="${1:-$(git ls-remote --tags --refs "$URL" | sed -n 's#.*refs/tags/\(v[0-9.]*\)$#\1#p' | sort -V | tail -1)}"
new="${tag#v}"
if [ "$(printf '%s\n%s\n' "$new" "$have" | sort -V | tail -1)" = "$have" ]; then
  echo "EffectCraft $have is the newest release and is already here."
else
  git fetch -q --depth 1 "$URL" "refs/tags/$tag"
  date="$(git log -1 --format=%cI FETCH_HEAD)"
  # Without its workflows: they are not ours to run, and GitHub does not let an action push them.
  export GIT_INDEX_FILE="$(git rev-parse --git-dir)/upstream-index"
  git read-tree FETCH_HEAD
  git rm -rfq --cached --ignore-unmatch .github
  tree="$(git write-tree)"
  rm -f "$GIT_INDEX_FILE"
  unset GIT_INDEX_FILE
  commit="$(printf 'EffectCraft %s\n\nThe files of https://github.com/storytold/effectcraft at tag %s,\nMIT OR Apache-2.0. This branch only holds upstream releases, so each new\none reaches Mobicraft as an ordinary git merge.\n' "$new" "$tag" \
    | GIT_AUTHOR_DATE="$date" GIT_COMMITTER_DATE="$date" git commit-tree "$tree" -p upstream)"
  git update-ref refs/heads/upstream "$commit"
fi
if git merge-base --is-ancestor upstream HEAD; then
  echo "Nothing to merge."
  exit 0
fi

git merge --no-ff --no-commit upstream || true
for path in "${OURS[@]}"; do
  git rm -rfq --ignore-unmatch -- "$path"
  git checkout -q HEAD -- "$path"
done
if git diff --name-only --diff-filter=U | grep -qx Cargo.lock; then
  # The lock file is made, not written: take EffectCraft's and let cargo add the phone's crates.
  git checkout -q --theirs Cargo.lock
fi
if ! git diff --name-only --diff-filter=U | grep -vqx Cargo.lock; then
  cargo metadata --format-version 1 >/dev/null
  git add Cargo.lock
fi
left="$(git diff --name-only --diff-filter=U)"
if [ -n "$left" ]; then
  echo "EffectCraft $new changed the same lines as Mobicraft in:"
  echo "$left"
  exit 2
fi
git commit -qm "Bring in EffectCraft $new"
echo "Merged EffectCraft $new."
