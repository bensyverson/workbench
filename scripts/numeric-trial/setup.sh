#!/usr/bin/env bash
# Makes one leg of the numeric-package paper dogfood, outside the repo: wb/ (the assembled guide tree, plus the draft
# packages' signatures), bin/wb (a copy of a built wb) and packages/{space,march,chance}. Prints the leg folder.
# Usage: setup.sh <task> <model>        task: tumble | cloth | dice; model: haiku | sonnet
# Env:   WB_BIN (the wb to copy; default this checkout's target/debug/wb, which holds its own core),
#        WB_TRIAL_DIR (default $HOME/wb-trials/<date>-numeric).
set -eu
usage="usage: setup.sh <task> <model>"
task="${1:?$usage}"
model="${2:?$usage}"
here="$(cd "$(dirname "$0")" && pwd -P)"
repo="$(cd "$here/../.." && pwd -P)"
# shellcheck source=../guide-trial/lib.sh
. "$repo/scripts/guide-trial/lib.sh"
[ -f "$here/tasks/$task.md" ] || { echo "unknown task $task: one of $(ls "$here/tasks" | sed 's/\.md$//' | tr '\n' ' ')"; exit 2; }
case "$model" in haiku | sonnet) ;; *) echo "unknown model $model: haiku or sonnet"; exit 2 ;; esac
wbbin="${WB_BIN:-$repo/target/debug/wb}"
[ -x "$wbbin" ] || { echo "no $wbbin: cargo build -p wb-cli, or set WB_BIN"; exit 2; }

leg="${WB_TRIAL_DIR:-$HOME/wb-trials/$(date +%F)-numeric}/$task-$model"
[ ! -e "$leg" ] || { echo "$leg exists already: a leg starts from an empty folder"; exit 2; }
run="$leg.run"
mkdir -p "$leg/bin" "$run"
"$repo/scripts/release-wb/assemble.sh" "$leg/wb" > /dev/null
cp "$wbbin" "$leg/bin/wb"
mkdir -p "$leg/packages" "$leg/wb/reference/packages"
for p in space march chance; do
  cp -R "$here/packages/$p" "$leg/packages/$p"
  bash "$here/api.sh" "$here/packages/$p" > "$leg/wb/reference/packages/$p.md"
done
(cd "$leg" && shasum -a 256 packages/space/* packages/march/* packages/chance/*) > "$run/packages.sha256"
{
  echo "wb sha256: $(shasum -a 256 "$leg/bin/wb" | cut -d' ' -f1)"
  echo "wb version: $("$leg/bin/wb" --version | head -1)"
  echo "guide: $(cat "$leg/wb/VERSION")"
} > "$run/pinned.txt"
{ cat "$here/tasks/$task.md"; echo; cat "$here/LEG-NOTE.md"; } > "$run/prompt.txt"

# The same sandbox as a guide-trial Claude leg: any shell line, writes in the leg folder only, no network, no read of
# the home folder or the main checkout outside the leg.
leg_real="$(cd "$leg" && pwd -P)"
main_real="$(cd "$(main_checkout)" && pwd -P)"
cat > "$run/settings.json" <<JSON
{
  "sandbox": {
    "enabled": true,
    "autoAllowBashIfSandboxed": true,
    "allowUnsandboxedCommands": false,
    "filesystem": {
      "allowWrite": ["$leg_real"],
      "denyRead": ["$HOME", "$main_real"],
      "allowRead": ["$leg_real"]
    },
    "network": { "allowedDomains": [] }
  },
  "permissions": {
    "allow": [
      "Bash",
      "Read(/$leg_real/**)",
      "Write(/$leg_real/**)",
      "Edit(/$leg_real/**)",
      "Glob(/$leg_real/**)",
      "Grep(/$leg_real/**)"
    ],
    "deny": ["WebFetch", "WebSearch", "Read(/$main_real/**)", "Bash(open:*)", "Bash(xdg-open:*)"]
  }
}
JSON
echo "$leg"
