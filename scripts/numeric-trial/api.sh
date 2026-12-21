#!/usr/bin/env bash
# Prints a draft package's exported signatures under their `///` docs, as `wb help package` does for a shipped one.
# Usage: api.sh <package folder>
set -eu
dir="${1:?usage: api.sh <package folder>}"
echo "# The \`$(basename "$dir")\` package (draft)"
for f in "$dir"/*.bench; do
  printf '\n## %s\n\n' "$(basename "$f")"
  # The file's opening comment, then each exported declaration with its docs.
  sed -n 's|^//$||p; s|^// ||p' "$f"
  awk '/^\/\/\// { doc = doc $0 "\n"; next }
       /^export / { line = $0; sub(/ \{$/, "", line); if ($0 ~ /^export record/) line = $0; printf "\n```\n%s%s\n```\n", doc, line }
       { doc = "" }' "$f"
done
