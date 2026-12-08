#!/usr/bin/env bash
# Makes a leg's folder for the guide trial, outside the repo: wb/ (the assembled docs tree, as a release
# makes it) and bin/wb (a wrapper over the main checkout's release binary). Prints the folder.
# Usage: setup.sh <task> <model>      Refuses a folder that already exists.
# Env:   WB_TRIAL_DIR (the run's folder, default $HOME/wb-trials/<date>), LEG_DIR (this leg's folder),
#        GUIDE_DIR (passed to assemble.sh), WB_MAIN (the main checkout).
set -eu
usage="usage: setup.sh <task> <model>"
task="${1:?$usage}"
model="${2:?$usage}"
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=lib.sh
. "$here/lib.sh"
check_task "$task" || exit 2
check_model "$model" || exit 2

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
mkdir -p "$(run_dir "$leg")"
echo "$leg"
