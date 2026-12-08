#!/usr/bin/env bash
# Makes a leg's folder for the guide trial, outside the repo: wb/ (the assembled docs tree, as a release
# makes it) and bin/wb (a wrapper over the main checkout's release binary). Prints the folder.
# Usage: setup.sh <task> <model>      Refuses a folder that already exists.
# Env:   WB_TRIAL_DIR (the run's folder, default $HOME/wb-trials/<date>), LEG_DIR (this leg's folder),
#        GUIDE_DIR (passed to assemble.sh), WB_MAIN (the main checkout), ARM (a, the default, or b: dream code
#        first; recorded in the run folder's arm.txt and part of the default trial folder's name).
#        For haiku and sonnet also writes the run folder's settings.json (the Claude Code sandbox).
set -eu
usage="usage: setup.sh <task> <model>"
task="${1:?$usage}"
model="${2:?$usage}"
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=lib.sh
. "$here/lib.sh"
check_task "$task" || exit 2
check_model "$model" || exit 2
check_arm || exit 2

leg="$(leg_dir "$task" "$model")"
if [ -e "$leg" ]; then echo "$leg exists already: a leg starts from an empty folder"; exit 2; fi
wbbin="$(main_wb)"
wasm="$(main_wasm)"
[ -x "$wbbin" ] || { echo "no $wbbin: cargo build --release -p wb-cli in the main checkout"; exit 2; }
[ -f "$wasm" ] || { echo "no $wasm: cargo build --release --target wasm32-unknown-unknown -p wb-wasm in the main checkout"; exit 2; }

mkdir -p "$leg/bin"
"$trial_repo/scripts/release-wb/assemble.sh" "$leg/wb" >/dev/null

# The leg gets its own copy of the binary and the core, so nothing under bin/ names the main checkout.
# The wrapper gives `bundle` --wasm unless the leg did.
cp "$wbbin" "$leg/bin/wb.bin"
cp "$wasm" "$leg/bin/core.wasm"
cat > "$leg/bin/wb" <<'WRAP'
#!/usr/bin/env bash
d="$(cd "$(dirname "$0")" && pwd)"
have=0
for a in "$@"; do [ "$a" = "--wasm" ] && have=1; done
if [ "${1:-}" = "bundle" ] && [ "$have" = 0 ]; then
  exec "$d/wb.bin" "$@" --wasm "$d/core.wasm"
fi
exec "$d/wb.bin" "$@"
WRAP
chmod +x "$leg/bin/wb" "$leg/bin/wb.bin"
if [ "$model" = deepseek ]; then cp "$here/opencode.json" "$leg/opencode.json"; fi
run="$(run_dir "$leg")"
mkdir -p "$run"
trial_arm > "$run/arm.txt"

# A Claude leg's settings live in the run folder, never the leg's: Claude Code's OS sandbox confines every
# Bash line (any shell syntax) to writing the leg folder, with no network and no read of the home folder
# outside the leg; the file tools are allowed in the leg folder only; the web tools and the main checkout are denied.
case "$model" in
  haiku | sonnet)
    leg_real="$(cd "$leg" && pwd -P)"
    main_real="$(cd "$(main_checkout)" && pwd -P)"
    for p in "$leg_real" "$main_real" "$HOME"; do
      case "$p" in *\"* | *\\*) echo "a path with a quote or backslash cannot go in settings.json: $p"; exit 2 ;; esac
    done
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
    ;;
esac
echo "$leg"
