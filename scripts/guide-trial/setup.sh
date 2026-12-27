#!/usr/bin/env bash
# Makes a leg's folder for the guide trial, outside the repo: wb/ (the assembled docs tree, as a release
# makes it) and bin/wb (a wrapper over the main checkout's release binary). Prints the folder.
# Usage: setup.sh <task> <model>      Refuses a folder that already exists.
# Env:   WB_TRIAL_DIR (the run's folder, default $HOME/wb-trials/<date>), LEG_DIR (this leg's folder),
#        GUIDE_DIR (passed to assemble.sh), WB_MAIN (the main checkout), WB_BIN (the wb to export with, instead of its release build), ARM (a, the default; b: dream code first;
#        or e: nothing pre-placed, GitHub's hosts reachable, the leg installs the release; recorded in the run folder's arm.txt and part of the default trial folder's name).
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
# A ladder rung (tasks/<task>.ladder names it): its request and given files must hold no word of a later rung.
if is_ladder "$task"; then
  rung="$(ladder_rung "$task")"
  leak_files=("$here/tasks/$task.md")
  if [ -d "$here/tasks/$task.files" ]; then while IFS= read -r f; do leak_files+=("$f"); done < <(find "$here/tasks/$task.files" -type f | LC_ALL=C sort); fi
  if ! leaks="$(node "$here/ladder/leak.js" "$rung" "${leak_files[@]}")"; then echo "$task holds words of a later rung, so it is not blind:"; echo "$leaks"; exit 2; fi
fi

leg="$(leg_dir "$task" "$model")"
if [ -e "$leg" ]; then echo "$leg exists already: a leg starts from an empty folder"; exit 2; fi
mkdir -p "$leg"
# Arm e starts from an empty folder: no wb/, no bin/, no pin; the leg installs the published release itself.
# A native task: the leg folder is what `wb export c` writes from the task's Bench file (no wb/, no bin/, no Program
# source: the check below fails the setup when the folder holds any), plus the sample file the task names.
if is_native "$task"; then
  wbbin="$(main_wb)"
  [ -x "$wbbin" ] || { rmdir "$leg"; echo "no $wbbin: scripts/release-wb/build.sh in the main checkout"; exit 2; }
  src="$trial_repo/$(native_source "$task")"
  if is_macos "$task"; then
    "$wbbin" export c "$src" --platform macos --program "$(macos_program "$task")" --out "$leg" > /dev/null || { rm -rf "$leg"; echo "wb export c --platform macos $src failed"; exit 2; }
  else
    "$wbbin" export c "$src" --out "$leg" > /dev/null || { rm -rf "$leg"; echo "wb export c $src failed"; exit 2; }
  fi
  if ! node "$here/native/hidden.js" "$leg" "$(dirname "$src")" >&2; then rm -rf "$leg"; echo "the exported folder holds the Program's source: not a blind leg"; exit 2; fi
  if [ "$task" = csvx ]; then node "$here/native/gen-sample.js" "$leg/sample.csv"; fi
  if [ "$task" = photo-mac ]; then node "$here/native/gen-photo.js" "$leg/sample.png"; fi
  if [ "$task" = chip8-mac ]; then cp "$here/native/sample.ch8" "$leg/sample.ch8"; fi
fi
if [ "$(trial_arm)" != e ] && ! is_native "$task"; then
wbbin="$(main_wb)"
wasm="$(main_wasm)"
[ -x "$wbbin" ] || { rmdir "$leg"; echo "no $wbbin: scripts/release-wb/build.sh in the main checkout"; exit 2; }
[ -f "$wasm" ] || { rmdir "$leg"; echo "no $wasm: cargo build --release --target wasm32-unknown-unknown -p wb-wasm in the main checkout"; exit 2; }

mkdir -p "$leg/bin"

# One binary, core and guide per trial dir: the first leg set up there assembles and copies them into <trial dir>/.pinned
# (a dot folder, so tally and judge skip it) and records which; every later leg copies the pinned ones, even when a newer
# build or guide exists by then. Delete .pinned to re-pin.
pin="$(dirname "$leg")/.pinned"
# Legs set up at once race for the pin: mkdir is atomic, so one leg builds it and the others wait for its pinned.txt.
if [ ! -d "$pin" ] && ! mkdir "$pin.lock" 2>/dev/null; then
  for _ in $(seq 120); do [ -f "$pin/pinned.txt" ] && break; sleep 1; done
  [ -f "$pin/pinned.txt" ] || { echo "$pin.lock is held but no pin appeared in 120 s: remove $pin.lock and set up again"; exit 5; }
fi
if [ ! -d "$pin" ]; then
  rm -rf "$pin.tmp"
  mkdir -p "$pin.tmp"
  "$trial_repo/scripts/release-wb/assemble.sh" "$pin.tmp/wb" >/dev/null
  cp "$wbbin" "$pin.tmp/wb.bin"
  cp "$wasm" "$pin.tmp/core.wasm"
  sha() { shasum -a 256 "$1" | cut -d' ' -f1; }
  {
    echo "wb.bin sha256: $(sha "$pin.tmp/wb.bin")"
    echo "wb.bin version: $("$pin.tmp/wb.bin" --version 2>/dev/null | head -1 || true)"
    echo "core.wasm sha256: $(sha "$pin.tmp/core.wasm")"
    echo "guide: $(cat "$pin.tmp/wb/VERSION")"
    echo "pinned: $(date -u +%FT%TZ) from $(main_checkout)"
  } > "$pin.tmp/pinned.txt"
  mv "$pin.tmp" "$pin"
  rmdir "$pin.lock" 2>/dev/null || true
fi
cp -R "$pin/wb" "$leg/wb"
cp "$pin/wb.bin" "$leg/bin/wb.bin"
cp "$pin/core.wasm" "$leg/bin/core.wasm"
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
fi
if [ "$model" = deepseek ]; then
  if [ "$(trial_arm)" = e ]; then cp "$here/opencode-e.json" "$leg/opencode.json"; else cp "$here/opencode.json" "$leg/opencode.json"; fi
fi
# The person's given files (tasks/<task>.files/) go in the leg folder as plain files.
if [ -d "$here/tasks/$task.files" ]; then cp -R "$here/tasks/$task.files/." "$leg/"; fi
run="$(run_dir "$leg")"
mkdir -p "$run"
if is_outside "$task"; then
  mkdir -p "$leg/drafts"
  cp "$here/outside/sequential.md" "$leg/drafts/sequential.md"
  tr -d '[:space:]' < "$here/tasks/$task.outside" > "$run/outside.txt"
fi
# Carried packages (tasks/<task>.carry: one path per line, `<leg folder>/packages/<name>`; a relative path is under the trial dir; a line starting # is a comment)
# are copied into the leg's packages/, and their sha256 per file goes to <leg>.run/carried.json for ladder/carry-diff.js.
if [ -f "$here/tasks/$task.carry" ]; then
  mkdir -p "$leg/packages"
  carried=()
  while IFS= read -r c; do
    [ -n "$c" ] || continue
    case "$c" in "#"*) continue ;; esac
    case "$c" in /*) ;; *) c="$(dirname "$leg")/$c" ;; esac
    # A line naming a file (a scenes file the earlier leg's packages are used by) is copied to the leg's root as it is; only folders are packages.
    if [ -f "$c" ]; then cp "$c" "$leg/$(basename "$c")"; continue; fi
    [ -d "$c" ] || { rm -rf "$leg" "$run"; echo "carried package $c does not exist"; exit 2; }
    cp -R "$c" "$leg/packages/$(basename "$c")"
    carried+=("$c")
  done < "$here/tasks/$task.carry"
  node "$here/ladder/carry-diff.js" manifest "$leg" "$run/carried.json" "${carried[@]}"
fi
trial_arm > "$run/arm.txt"
if is_headless "$task"; then echo headless > "$run/deliverable.txt"; fi
if is_tool "$task"; then echo tool > "$run/deliverable.txt"; fi
if is_macapp "$task"; then echo macapp > "$run/deliverable.txt"; fi
if is_ladder "$task"; then ladder_rung "$task" > "$run/ladder.txt"; fi
if is_esp32 "$task"; then echo esp32 > "$run/deliverable.txt"; fi
if is_native "$task"; then echo native > "$run/deliverable.txt"; echo "$task" > "$run/native.txt"; echo "wb export c from $(main_wb): $("$(main_wb)" --version 2>/dev/null | head -1 || true)" > "$run/pinned.txt"; fi
[ "$(trial_arm)" = e ] || is_native "$task" || cp "$pin/pinned.txt" "$run/pinned.txt"

# A Claude leg's settings live in the run folder, never the leg's: Claude Code's OS sandbox confines every
# Bash line (any shell syntax) to writing the leg folder, with no network and no read of the home folder
# outside the leg; the file tools are allowed in the leg folder only; the web tools and the main checkout are denied.
case "$model" in
  haiku | sonnet | opus)
    leg_real="$(cd "$leg" && pwd -P)"
    main_real="$(cd "$(main_checkout)" && pwd -P)"
    for p in "$leg_real" "$main_real" "$HOME"; do
      case "$p" in *\"* | *\\*) echo "a path with a quote or backslash cannot go in settings.json: $p"; exit 2 ;; esac
    done
    # Arm e fetches the release, so the sandbox's proxy lets GitHub's hosts through (a release asset redirects from
    # github.com to a release-assets or objects host) and nothing else.
    domains='[]'
    if [ "$(trial_arm)" = e ]; then
      domains='["github.com", "api.github.com", "raw.githubusercontent.com", "codeload.github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"]'
    fi
    # Rung 6 only (Ben, 2026-12-17): the leg may read ~/esp (ESP-IDF and QEMU) and its file tools may too; writes stay in the
    # leg folder. Both fragments are empty for every other task, so their settings.json is unchanged byte for byte.
    esp_read=''
    esp_allow=''
    if is_esp32 "$task"; then
      case "$HOME" in *\"* | *\\*) echo "a path with a quote or backslash cannot go in settings.json: $HOME"; exit 2 ;; esac
      esp_read=", \"$HOME/esp\""
      esp_allow=",
      \"Read(/$HOME/esp/**)\",
      \"Glob(/$HOME/esp/**)\",
      \"Grep(/$HOME/esp/**)\""
    fi
    cat > "$run/settings.json" <<JSON
{
  "sandbox": {
    "enabled": true,
    "autoAllowBashIfSandboxed": true,
    "allowUnsandboxedCommands": false,
    "filesystem": {
      "allowWrite": ["$leg_real"],
      "denyRead": ["$HOME", "$main_real"],
      "allowRead": ["$leg_real"$esp_read]
    },
    "network": { "allowedDomains": $domains }
  },
  "permissions": {
    "allow": [
      "Bash",
      "Read(/$leg_real/**)",
      "Write(/$leg_real/**)",
      "Edit(/$leg_real/**)",
      "Glob(/$leg_real/**)",
      "Grep(/$leg_real/**)"$esp_allow
    ],
    "deny": ["WebFetch", "WebSearch", "Read(/$main_real/**)", "Bash(open:*)", "Bash(xdg-open:*)"]
  }
}
JSON
    ;;
esac
echo "$leg"
