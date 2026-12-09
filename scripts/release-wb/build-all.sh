#!/usr/bin/env bash
# Builds every release asset except install.sh (assemble.sh writes that, pinned): `wb` for four targets, SHA256SUMS
# and workbench.html (the page with no workbench). Writes only <assets-dir> and cargo's target/.
# Usage: build-all.sh <assets-dir>     Refuses a folder that is not empty or missing.
# Env:   WB_SRC_REPO  the checkout whose commit COMMIT records (default <repo>).
#        WB_TARGETS  space-separated asset names to build (default: all four).
#        Every other target is tried and listed; the exit is 1 if any failed, with what built still in <assets-dir>.
#
# The Linux binaries are static musl builds linked with the toolchain's own rust-lld (`rustup target add` for the
# triple is all they need; no zig, Docker or cross). They are not run here unless the host is Linux.
set -eu
usage="usage: build-all.sh <assets-dir>"
out="${1:?$usage}"
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"

if [ -e "$out" ] && [ -n "$(ls -A "$out" 2>/dev/null)" ]; then
  echo "$out is not empty: build into a fresh folder"
  exit 2
fi
mkdir -p "$out"
out="$(cd "$out" && pwd)"
cd "$repo"
# publish.sh refuses assets built from a commit other than the HEAD it tags (CI's binaries must be this commit's).
# `<sha>+dirty` when the checkout has changes (commit.sh), which publish.sh refuses.
"$here/commit.sh" "${WB_SRC_REPO:-$repo}" > "$out/COMMIT"

# asset name:rust triple
all_targets="darwin-arm64:aarch64-apple-darwin darwin-x86_64:x86_64-apple-darwin linux-x86_64:x86_64-unknown-linux-musl linux-arm64:aarch64-unknown-linux-musl"
wanted="${WB_TARGETS:-darwin-arm64 darwin-x86_64 linux-x86_64 linux-arm64}"
host="$(rustc -vV | sed -n 's/^host: //p')"

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$@"; else shasum -a 256 "$@"; fi
}

# The core is built once; every wb build below embeds it (wb-cli finds it under the outermost target/).
cargo build --release --target wasm32-unknown-unknown -p wb-wasm

lld="$(find "$(rustc --print sysroot)" -name rust-lld -type f | head -1)"
built=""
failed=""
for entry in $all_targets; do
  asset="${entry%%:*}"
  triple="${entry#*:}"
  case " $wanted " in *" $asset "*) ;; *) continue ;; esac
  echo "== wb-$asset ($triple)"
  var="CARGO_TARGET_$(echo "$triple" | tr 'a-z-' 'A-Z_')_LINKER"
  case "$triple" in
    *-linux-musl) [ -n "$lld" ] && export "$var=$lld" ;;
  esac
  if cargo build --release -p wb-cli --target "$triple" \
    && cp "target/$triple/release/wb" "$out/wb-$asset"; then
    built="$built $asset"
  else
    failed="$failed $asset"
    echo "FAILED: wb-$asset ($triple): see the cargo output above" >&2
  fi
done

# The empty page: any bundled page with its documents emptied, as `wb bundle` has no form for no files.
# The asset this machine runs: by system and machine, since a Linux host is a gnu triple and its asset is musl.
case "$host" in
  aarch64-apple-darwin) host_asset=darwin-arm64 ;;
  x86_64-apple-darwin) host_asset=darwin-x86_64 ;;
  x86_64-unknown-linux-*) host_asset=linux-x86_64 ;;
  aarch64-unknown-linux-*) host_asset=linux-arm64 ;;
  *) host_asset="" ;;
esac
if [ -n "$host_asset" ] && [ -x "$out/wb-$host_asset" ]; then
  tmp="$(mktemp -d)"
  (cd "$repo/guide/skeleton" && "$out/wb-$host_asset" bundle program.bench --title workbench --out "$tmp/page.html")
  sed -E 's#(<script type="application/json" id="wb-docs">).*</script>#\1[]</script>#' "$tmp/page.html" > "$out/workbench.html"
  rm -rf "$tmp"
  if ! grep -q 'id="wb-docs">\[\]</script>' "$out/workbench.html"; then
    echo "FAILED: workbench.html still holds documents" >&2
    rm -f "$out/workbench.html"
    failed="$failed workbench.html"
  fi
else
  echo "FAILED: no wb built for this host ($host), so no workbench.html" >&2
  failed="$failed workbench.html"
fi

(cd "$out" && sha256_of wb-* workbench.html > SHA256SUMS) 2>/dev/null || true
echo "built:${built:- none}"
if [ -n "$failed" ]; then
  echo "failed:$failed" >&2
  exit 1
fi
echo "$out"
