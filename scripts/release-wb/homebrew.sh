#!/usr/bin/env bash
# Writes the Homebrew formula for a published wb release into the bensyverson/tap checkout.
# The formula installs the release's prebuilt binaries (wb needs the wasm32 Rust target Homebrew's rust lacks, so
# there is no source build). By default it is a DRY RUN: it prints the formula diff and the git commands, changes nothing.
# Usage: homebrew.sh <version> [--tap <dir>] [--assets <dir>] [--write | --publish]
#   <version>  the release, without the v (0.1.0): its tag is v<version> in bensyverson/wb
#   --tap      the tap checkout (default: homebrew-tap beside the main checkout of this repo)
#   --assets   a folder holding the release's SHA256SUMS (default: downloaded with gh)
#   --write    writes Formula/wb.rb (and, for a new formula, the README row) and runs no git
#   --publish  --write, then commit and push the tap; refuses a dirty tap or one not on main
# Env:  WB_REPO  the release repo (default bensyverson/wb)
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
dest="${WB_REPO:-bensyverson/wb}"
usage="usage: homebrew.sh <version> [--tap <dir>] [--assets <dir>] [--write | --publish]"
version=""
tap=""
assets=""
mode=dry
while [ $# -gt 0 ]; do
  case "$1" in
    --tap) tap="${2:?--tap needs a folder}"; shift 2 ;;
    --assets) assets="${2:?--assets needs a folder}"; shift 2 ;;
    --write) mode=write; shift ;;
    --publish) mode=publish; shift ;;
    -*) echo "$usage" >&2; exit 2 ;;
    *) [ -z "$version" ] || { echo "$usage" >&2; exit 2; }; version="$1"; shift ;;
  esac
done
[ -n "$version" ] || { echo "$usage" >&2; exit 2; }

die() { echo "homebrew.sh: $*" >&2; exit 1; }

case "$version" in v*) die "give the version without the v: ${version#v}" ;; esac
case "$version" in *[!0-9.]* | "" | .* | *.) die "version '$version' is not a clean x.y.z" ;; esac

if [ -z "$tap" ]; then
  # A worktree is deeper than the repo's own sibling folders: the tap sits beside the main checkout.
  common="$(git -C "$here" rev-parse --path-format=absolute --git-common-dir)" || die "no --tap given and this is not a git checkout"
  tap="$(dirname "$(dirname "$common")")/homebrew-tap"
fi
[ -d "$tap/Formula" ] || die "$tap has no Formula folder: is it the tap checkout? (--tap <dir>)"

work="$(mktemp -d "${TMPDIR:-/tmp}/homebrew-wb.XXXXXX")"
trap 'rm -rf "$work"' EXIT
if [ -n "$assets" ]; then
  [ -f "$assets/SHA256SUMS" ] || die "$assets has no SHA256SUMS"
  sums="$assets/SHA256SUMS"
else
  gh release download "v$version" --repo "$dest" -p SHA256SUMS -D "$work" || die "could not download SHA256SUMS of v$version from $dest"
  sums="$work/SHA256SUMS"
fi

# sum_of <asset>: the 64-hex sum SHA256SUMS lists for it, or a refusal.
sum_of() {
  s="$(awk -v a="$1" '$2 == a || $2 == "*" a { print $1; exit }' "$sums")"
  [ -n "$s" ] || die "SHA256SUMS does not list $1"
  case "$s" in *[!0-9a-f]*) die "SHA256SUMS lists a malformed sum for $1" ;; esac
  [ "${#s}" = 64 ] || die "SHA256SUMS lists a malformed sum for $1"
  echo "$s"
}
mac_arm="$(sum_of wb-darwin-arm64)"
mac_intel="$(sum_of wb-darwin-x86_64)"
linux_arm="$(sum_of wb-linux-arm64)"
linux_intel="$(sum_of wb-linux-x86_64)"

base="https://github.com/$dest/releases/download/v$version"
new="$work/wb.rb"
cat > "$new" <<EOF
class Wb < Formula
  desc "Build a small language with its editor and live views as one web page"
  homepage "https://github.com/$dest"
  license "MIT"

  on_macos do
    on_arm do
      url "$base/wb-darwin-arm64"
      sha256 "$mac_arm"
    end
    on_intel do
      url "$base/wb-darwin-x86_64"
      sha256 "$mac_intel"
    end
  end

  on_linux do
    on_arm do
      url "$base/wb-linux-arm64"
      sha256 "$linux_arm"
    end
    on_intel do
      url "$base/wb-linux-x86_64"
      sha256 "$linux_intel"
    end
  end

  def install
    bin.install Dir["wb-*"].fetch(0) => "wb"
  end

  test do
    assert_match "wb #{version}", shell_output("#{bin}/wb --version")
    (testpath/"program.bench").write "bench 1\n"
    system bin/"wb", "bench", "check", "program.bench"
  end
end
EOF

formula="$tap/Formula/wb.rb"
if [ -f "$formula" ]; then is_new=0; else is_new=1; fi
if [ "$is_new" = 1 ]; then subject="Adds wb $version"; else subject="Bumps wb to $version"; fi

if [ "$mode" = publish ]; then
  [ -z "$(git -C "$tap" status --porcelain)" ] || die "$tap has uncommitted changes: publish from a clean tap"
  [ "$(git -C "$tap" branch --show-current)" = main ] || die "$tap is not on main"
fi

# The README: for a new formula only, one install line after the last `brew install` line and one table row at the end of the table.
readme="$tap/README.md"
readme_new="$work/README.md"
cp "$readme" "$readme_new"
if [ "$is_new" = 1 ] && ! grep -q '^| `wb` |' "$readme"; then
  row='| `wb` | Builds a workbench, a small language plus its editor and live views in one web page. Prebuilt binaries for macOS and Linux, arm64 and x86-64. [Source](https://github.com/bensyverson/workbench) |'
  awk -v row="$row" '
    { lines[NR] = $0 }
    /^brew install / { lastinstall = NR }
    /^\| `/ { lastrow = NR }
    END {
      for (i = 1; i <= NR; i++) {
        print lines[i]
        if (i == lastinstall) print "brew install bensyverson/tap/wb"
        if (i == lastrow) print row
      }
    }' "$readme" > "$readme_new"
fi

echo "--- Formula/wb.rb ($subject)"
if [ -f "$formula" ]; then diff -u "$formula" "$new" || true; else diff -u /dev/null "$new" | tail -n +3 || true; fi
echo "--- README.md"
diff -u "$readme" "$readme_new" | tail -n +3 || true

if [ "$mode" = dry ]; then
  echo "DRY RUN (pass --write to write the files, --publish to commit and push too): $version, tap $tap"
  echo "+ git -C $tap add Formula/wb.rb README.md"
  echo "+ git -C $tap commit -m \"$subject\""
  echo "+ git -C $tap push origin main"
  exit 0
fi

cp "$new" "$formula"
cp "$readme_new" "$readme"
echo "wrote $formula"
if [ "$mode" = write ]; then exit 0; fi

run() { echo "+ $*"; "$@"; }
run git -C "$tap" add Formula/wb.rb README.md
run git -C "$tap" commit -m "$subject"
run git -C "$tap" push origin main
echo "published wb $version to the tap: brew install bensyverson/tap/wb"
