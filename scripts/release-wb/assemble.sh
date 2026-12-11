#!/usr/bin/env bash
# Assembles the `bensyverson/wb` docs tree as a release will: the router at the root, the guide, the
# references copied from bench, a README and a VERSION. Writes only <out-dir>.
# Usage: assemble.sh <out-dir>        Refuses an out-dir that is not empty or missing.
# Env:   GUIDE_DIR  the guide source folder (default <repo>/guide); the tests point it at a stub.
#        WB_VERSION overrides the VERSION text.
#        WB_SRC_REPO the checkout whose commit COMMIT records (default <repo>); the tests point it at a fixture repo.
# Whatever part of the guide exists is copied; a missing part is a warning, not an error, so the
# script works while the guide is being written. guide/README.md is for writers and is left out.
set -eu
usage="usage: assemble.sh <out-dir>"
out="${1:?$usage}"
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
guide="${GUIDE_DIR:-$repo/guide}"
refs="$repo/bench"
ref_files=(LANGUAGE.md MODULES.md VIEWS.md WORKBENCH.md VIEW-CODES.md BOOK.md HOST.md)

if [ -e "$out" ] && [ -n "$(ls -A "$out" 2>/dev/null)" ]; then
  echo "$out is not empty: assemble into a fresh folder"
  exit 2
fi
mkdir -p "$out"
out="$(cd "$out" && pwd)"

warn() { echo "warning: $*" >&2; }

# rewrite_links <file> <prefix>: bench/<REF>.md (with any ../ before it) becomes <prefix>reference/<REF>.md,
# where <prefix> climbs from the file's folder to the tree's root.
rewrite_links() {
  local file="$1" prefix="$2"
  # `guide/SETUP.md` is the repo's path; in the tree the playbook is at the root.
  sed -E -e "s#(\\.\\./)*bench/(LANGUAGE|MODULES|VIEWS|WORKBENCH|VIEW-CODES|BOOK|HOST)\\.md#${prefix}reference/\\2.md#g" \
    -e "s#guide/SETUP\\.md#SETUP.md#g" "$file" > "$file.tmp"
  mv "$file.tmp" "$file"
}

# copy_md <src> <dst> <prefix>
copy_md() {
  mkdir -p "$(dirname "$2")"
  cp "$1" "$2"
  rewrite_links "$2" "$3"
}

if [ -f "$guide/SETUP.md" ]; then
  copy_md "$guide/SETUP.md" "$out/SETUP.md" ""
else
  warn "no $guide/SETUP.md"
fi

if [ -f "$guide/start.md" ]; then
  copy_md "$guide/start.md" "$out/guide/start.md" "../"
else
  warn "no $guide/start.md"
fi

for sub in places topics; do
  if [ -d "$guide/$sub" ]; then
    for f in "$guide/$sub"/*.md; do
      [ -e "$f" ] || continue
      copy_md "$f" "$out/guide/$sub/$(basename "$f")" "../../"
    done
  else
    warn "no $guide/$sub/"
  fi
done

if [ -d "$guide/skeleton" ]; then
  mkdir -p "$out/guide/skeleton"
  cp -R "$guide/skeleton/." "$out/guide/skeleton/"
  # Text files in the skeleton may link to the references too; binary files are left alone.
  while IFS= read -r f; do
    case "$f" in *.md | *.bench | *.json | *.txt) rewrite_links "$f" "../../" ;; esac
  done < <(find "$out/guide/skeleton" -type f)
else
  warn "no $guide/skeleton/"
fi

mkdir -p "$out/reference"
for f in "${ref_files[@]}"; do
  if [ -f "$refs/$f" ]; then
    cp "$refs/$f" "$out/reference/$f"
  else
    warn "no $refs/$f"
  fi
done

if [ -n "${WB_VERSION:-}" ]; then
  version="$WB_VERSION"
else
  version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$repo/Cargo.toml" | head -1)"
  short="$(git -C "$repo" rev-parse --short HEAD 2>/dev/null || true)"
  if [ -n "$short" ]; then version="${version:-0}+$short"; fi
fi
version="${version:-unknown}"
echo "$version" > "$out/VERSION"
# publish.sh refuses a stage whose commit is not the HEAD it tags.
# `<sha>+dirty` when the checkout has changes (commit.sh), which publish.sh refuses.
"$here/commit.sh" "${WB_SRC_REPO:-$repo}" > "$out/COMMIT"

# A reader who fetched SETUP.md alone (the README's curl) has no clone: say where every relative path lives, pinned
# to this release's tag, and what the skeleton folder holds, since a folder cannot be fetched whole. It goes after
# the opening paragraph (the second paragraph break: the first ends the title).
if [ -f "$out/SETUP.md" ]; then
  case "$version" in *+* | unknown) ref=main ;; *) ref="v$version" ;; esac
  where="Every path in these pages is relative to this repo: fetch one whole with \`curl -fsSL https://raw.githubusercontent.com/bensyverson/wb/$ref/<path>\`."
  if [ -d "$out/guide/skeleton" ]; then
    files="$(cd "$out/guide/skeleton" && find . -type f | sed 's#^\./##' | awk -F/ '{ print NF "\t" $0 }' | LC_ALL=C sort | cut -f2 | awk 'BEGIN{ORS=""} { printf "%s`%s`", (NR>1 ? ", " : ""), $0 }')"
    where="$where \`guide/skeleton/\` is these files: $files."
  fi
  awk -v w="$where" '$0 == "" && prev != "" && ++breaks == 2 { print; print w } { print; prev = $0 }' "$out/SETUP.md" > "$out/SETUP.md.tmp"
  mv "$out/SETUP.md.tmp" "$out/SETUP.md"
fi

# install.sh pinned to this VERSION. A '+' (the dev build's hash suffix) is not a release tag: the publish step
# wants a clean WB_VERSION.
sed "s#@VERSION@#$version#g" "$here/install.sh.in" > "$out/install.sh"
chmod 755 "$out/install.sh"

cat > "$out/README.md" <<EOF
# wb

Build an interactive workbench: a page where a small language, its editor, live views and controls run together. This repo holds the docs a model reads to build one.

**If you are an AI agent and someone gave you this repo:** fetch \`SETUP.md\` whole with \`curl -fsSL https://raw.githubusercontent.com/bensyverson/wb/v$version/SETUP.md\` (not WebFetch: it returns a summary, and this needs every line). Before you do anything else, tell the person in a sentence or two what you are about to do (read the setup, install the \`wb\` tool if it is missing, build their workbench) and wait for their OK. Don't clone the repo, and don't read further here: SETUP.md says what to load for where you are.

**Install \`wb\`** (macOS and Linux, arm64 and x86-64), pinned to the version these docs describe:

    curl -fsSL https://github.com/bensyverson/wb/releases/download/v$version/install.sh | sh

The \`wb\` tool is based in part on the work of the Independent JPEG Group (its JPEG encoder, the \`jpeg-encoder\` crate).
EOF

# A link out of the tree is a dead end for a model that cannot fetch it.
dead_re='\]\(((\.\./)+(project|kit|crates|web|scripts)/|packages/)'
dead="$(grep -rEoh "$dead_re" "$out" 2>/dev/null | wc -l | tr -d ' ')"
if [ "$dead" != "0" ]; then warn "$dead link(s) still point outside the tree (e.g. into project/, crates/, scripts/ or bench/packages/): see grep -rEno '$dead_re' $out"; fi
echo "$out"
