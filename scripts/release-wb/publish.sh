#!/usr/bin/env bash
# Publishes a release: pushes the staged tree to bensyverson/wb, tags both repos and uploads the assets with gh.
# By default it is a DRY RUN: it checks the inputs and prints every command it would run, and runs none.
# Usage: publish.sh --stage <tree> --assets <dir> [--publish]
#   --stage   the folder assemble.sh wrote (its VERSION names the release; it must be a clean version, no '+')
#   --assets  the folder build-all.sh wrote (all four wb binaries, workbench.html, SHA256SUMS)
#   --publish the one flag that makes it real. Nothing else does.
# Env:  WB_REPO     the docs/release repo (default bensyverson/wb)
#       WB_SRC_REPO the checkout to tag (default: this repo); its tag is wb-v<VERSION>, the docs repo's v<VERSION>
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
dest="${WB_REPO:-bensyverson/wb}"
src="${WB_SRC_REPO:-$repo}"
stage=""
assets=""
real=0
while [ $# -gt 0 ]; do
  case "$1" in
    --stage) stage="${2:?--stage needs a folder}"; shift 2 ;;
    --assets) assets="${2:?--assets needs a folder}"; shift 2 ;;
    --publish) real=1; shift ;;
    *) echo "usage: publish.sh --stage <tree> --assets <dir> [--publish]" >&2; exit 2 ;;
  esac
done
[ -n "$stage" ] && [ -n "$assets" ] || { echo "usage: publish.sh --stage <tree> --assets <dir> [--publish]" >&2; exit 2; }

die() { echo "publish.sh: $*" >&2; exit 1; }

[ -f "$stage/VERSION" ] || die "$stage has no VERSION: is it assemble.sh's output?"
version="$(cat "$stage/VERSION")"
case "$version" in *+* | "" | unknown) die "VERSION is '$version': release from a clean version (WB_VERSION=0.1.0 assemble.sh ...)" ;; esac
for f in SETUP.md install.sh guide/start.md reference/LANGUAGE.md; do
  [ -e "$stage/$f" ] || die "$stage is missing $f"
done
grep -q "VERSION=\"$version\"" "$stage/install.sh" || die "install.sh is not pinned to $version"
for f in wb-darwin-arm64 wb-darwin-x86_64 wb-linux-x86_64 wb-linux-arm64 workbench.html SHA256SUMS; do
  [ -f "$assets/$f" ] || die "$assets is missing $f: run build-all.sh (every target must build)"
done
# Every asset must match the sums file the installer verifies against.
while read -r want name; do
  name="${name#\*}"
  if command -v sha256sum >/dev/null 2>&1; then have="$(sha256sum "$assets/$name" | cut -d' ' -f1)"; else have="$(shasum -a 256 "$assets/$name" | cut -d' ' -f1)"; fi
  [ "$have" = "$want" ] || die "$name does not match SHA256SUMS"
done < "$assets/SHA256SUMS"
# ... and the sums file must list every asset: install.sh refuses an asset it finds no sum for.
for f in wb-darwin-arm64 wb-darwin-x86_64 wb-linux-x86_64 wb-linux-arm64 workbench.html; do
  awk -v a="$f" '$2 == a || $2 == "*" a { n++ } END { exit !n }' "$assets/SHA256SUMS" || die "SHA256SUMS does not list $f"
done
# The docs and the binary pin one version (bootstrap Fork 3): a binary this machine can run must say the VERSION.
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) host_asset=wb-darwin-arm64 ;;
  Darwin-x86_64) host_asset=wb-darwin-x86_64 ;;
  Linux-x86_64) host_asset=wb-linux-x86_64 ;;
  Linux-aarch64 | Linux-arm64) host_asset=wb-linux-arm64 ;;
  *) host_asset="" ;;
esac
if [ -n "$host_asset" ] && [ -x "$assets/$host_asset" ]; then
  reported="$("$assets/$host_asset" --version 2>&1)" || die "$host_asset --version failed: $reported"
  reported="${reported%%$'\n'*}"
  [ "$reported" = "wb $version" ] || die "$host_asset reports '$reported', not 'wb $version': rebuild the assets for this version"
else
  echo "note: no runnable wb for this machine in $assets, so its --version was not checked" >&2
fi

# problem <message>: a real run refuses; a dry run prints it as a warning, so a dry run that looks fine is one a real run accepts.
problem() {
  if [ "$real" = 1 ]; then die "$*"; else echo "warning (a real run refuses this): $*" >&2; fi
}
case "$(cat "$stage/COMMIT" 2>/dev/null)$(cat "$assets/COMMIT" 2>/dev/null)" in
  *+dirty*) problem "the stage ($(cat "$stage/COMMIT" 2>/dev/null)) or the assets ($(cat "$assets/COMMIT" 2>/dev/null)) were built from a dirty tree: commit, then run assemble.sh and build-all.sh again" ;;
esac
if [ -n "$(git -C "$src" status --porcelain)" ]; then problem "$src has uncommitted changes: tag a clean commit"; fi
# The tag lands on HEAD, so HEAD must be what was built, and it must already be on the remote: a tag on an
# unpushed commit points at nothing anyone can fetch.
if head="$(git -C "$src" rev-parse HEAD)"; then
  [ "$(cat "$stage/COMMIT" 2>/dev/null)" = "$head" ] || problem "the stage was assembled from $(cat "$stage/COMMIT" 2>/dev/null || echo "an unknown commit"), not HEAD $head: run assemble.sh again at HEAD"
  [ "$(cat "$assets/COMMIT" 2>/dev/null)" = "$head" ] || problem "the assets were built from $(cat "$assets/COMMIT" 2>/dev/null || echo "an unknown commit"), not HEAD $head: run build-all.sh again at HEAD"
  # `branch -r --contains` reads this checkout's remote-tracking refs as of its last fetch; it does not ask the remote.
  [ -n "$(git -C "$src" branch -r --contains "$head")" ] || problem "HEAD $head is not pushed (checked against the local remote-tracking refs, no fetch: run \`git fetch\` if you just pushed): push it first"
else
  problem "cannot read HEAD of $src"
fi
if [ "$real" = 1 ]; then
  echo "PUBLISHING $version to $dest"
else
  echo "DRY RUN (pass --publish to run these): $version to $dest"
fi

# run <cmd...>: print it, and run it only for --publish.
run() {
  echo "+ $*"
  if [ "$real" = 1 ]; then "$@"; fi
}

work="${TMPDIR:-/tmp}/release-wb-$version"
tag="v$version"
src_tag="wb-v$version"
run rm -rf "$work"
run gh repo clone "$dest" "$work"
# Replace the tree: everything but .git, then the staged files.
echo "+ (replace the contents of $work, except .git, with $stage)"
if [ "$real" = 1 ]; then
  find "$work" -mindepth 1 -maxdepth 1 ! -name .git -exec rm -rf {} +
  cp -R "$stage/." "$work/"
fi
run git -C "$work" add -A
run git -C "$work" commit -m "Release $tag"
run git -C "$work" tag "$tag"
run git -C "$work" push origin HEAD:main
run git -C "$work" push origin "$tag"
run git -C "$src" tag "$src_tag"
run git -C "$src" push origin "$src_tag"
run gh release create "$tag" --repo "$dest" --title "wb $version" --notes "wb $version: the binaries, the empty page and install.sh the docs at this tag describe." \
  "$assets/wb-darwin-arm64" "$assets/wb-darwin-x86_64" "$assets/wb-linux-x86_64" "$assets/wb-linux-arm64" \
  "$assets/workbench.html" "$assets/SHA256SUMS" "$stage/install.sh"
if [ "$real" = 1 ]; then echo "published $tag: https://github.com/$dest/releases/tag/$tag"; fi
