#!/usr/bin/env bash
# Makes a blind leg's folder outside the repo, and its run folder beside it with the Claude Code sandbox
# settings. Prints the folder. Usage: setup.sh <task> <model>
# Env: WB_TRIAL_DIR (default $HOME/wb-trials/<date>-outside), WB_BIN (the wb to copy, default this checkout's).
set -eu
task="${1:?usage: setup.sh <task> <model>}"
model="${2:?usage: setup.sh <task> <model>}"
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
case "$model" in haiku | sonnet) ;; *) echo "a model is haiku or sonnet"; exit 2 ;; esac
[ -f "$here/tasks/$task.md" ] || { echo "no task $task"; exit 2; }
wbbin="${WB_BIN:-$repo/target/debug/wb}"
[ -x "$wbbin" ] || { echo "no $wbbin"; exit 2; }
main="$(git -C "$repo" worktree list --porcelain | sed -n '1s/^worktree //p')"
trial="${WB_TRIAL_DIR:-$HOME/wb-trials/$(date +%F)-outside}"
leg="$trial/$task-$model"
[ ! -e "$leg" ] || { echo "$leg exists already"; exit 2; }
mkdir -p "$leg/bin" "$leg/draft" "$leg.run"
"$repo/scripts/release-wb/assemble.sh" "$leg/wb" > /dev/null
cp "$wbbin" "$leg/bin/wb"
cp -R "$here/packages" "$leg/packages"
cp "$here/OUTSIDE.md" "$here/ALT-OUTSIDE-TEXT.md" "$here/ALT-SEQUENTIAL.md" "$leg/draft/"
cp -R "$here/tasks/$task.files" "$leg/world"
cp "$here/rules.md" "$here/check.js" "$leg/"
printf '{ "type": "module" }\n' > "$leg/package.json"
printf '#!/usr/bin/env bash\ncd "$(dirname "$0")" && WB="$PWD/bin/wb" exec node check.js . %s\n' "$task" > "$leg/check.sh"
chmod +x "$leg/check.sh"
leg_real="$(cd "$leg" && pwd -P)"
cat > "$leg.run/settings.json" <<JSON
{
  "sandbox": {
    "enabled": true,
    "autoAllowBashIfSandboxed": true,
    "allowUnsandboxedCommands": false,
    "filesystem": { "allowWrite": ["$leg_real"], "denyRead": ["$HOME", "$main"], "allowRead": ["$leg_real"] },
    "network": { "allowedDomains": [] }
  },
  "permissions": {
    "allow": ["Bash", "Read(/$leg_real/**)", "Write(/$leg_real/**)", "Edit(/$leg_real/**)", "Glob(/$leg_real/**)", "Grep(/$leg_real/**)"],
    "deny": ["WebFetch", "WebSearch", "Read(/$main/**)", "Bash(open:*)", "Bash(xdg-open:*)"]
  }
}
JSON
echo "$leg"
