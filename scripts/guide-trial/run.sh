#!/usr/bin/env bash
# Runs one blind leg's harness in its folder: PATH=<leg>/bin:$PATH, the prompt the task file plus LEG-NOTE.md.
# Writes into the leg's run folder <leg>.run/ (beside the leg, never in it): prompt.txt, transcript.jsonl
# (the harness's json stream), stderr.txt, wall.txt (seconds), exit.txt (124 is the timeout), model.txt.
# Usage: run.sh <task> <model>        model: haiku | sonnet | deepseek | qwen (never Opus)
# Env:   LEG_TIMEOUT seconds (default 2700 = 45 min), WB_TRIAL_DIR, LEG_DIR (as setup.sh).
# Permissions: haiku and sonnet run under an allowlist (dontAsk: a tool outside it is refused, not
# prompted), deepseek under a per-run opencode permission config; qwen (pi) has no permission system and
# runs with full shell access (see the README).
set -eu
usage="usage: run.sh <task> <model>"
task="${1:?$usage}"
model="${2:?$usage}"
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=lib.sh
. "$here/lib.sh"
check_task "$task" || exit 2
check_model "$model" || exit 2

leg="$(leg_dir "$task" "$model")"
run="$(run_dir "$leg")"
[ -d "$leg/wb" ] || { echo "no $leg/wb: run setup.sh $task $model first"; exit 2; }
[ ! -e "$run/transcript.jsonl" ] || { echo "$leg has run already"; exit 2; }
mkdir -p "$run"
timeout_s="${LEG_TIMEOUT:-2700}"

{
  cat "$here/tasks/$task.md"
  echo
  cat "$here/LEG-NOTE.md"
} > "$run/prompt.txt"
prompt="$(cat "$run/prompt.txt")"

# The harness command, as an array: never a string.
case "$model" in
  haiku | sonnet)
    allowed=(Read Write Edit Glob Grep
      'Bash(wb *)' 'Bash(ls *)' 'Bash(ls)' 'Bash(cat *)' 'Bash(head *)' 'Bash(tail *)' 'Bash(grep *)'
      'Bash(find *)' 'Bash(mkdir *)' 'Bash(cp *)' 'Bash(mv *)' 'Bash(wc *)' 'Bash(sed *)'
      'Bash(node *)' 'Bash(python3 *)'
      'Bash(echo *)' 'Bash(cd *)' 'Bash(pwd)' 'Bash(which *)' 'Bash(sort *)' 'Bash(tr *)' 'Bash(cut *)' 'Bash(diff *)')
    # Skills, MCP and web tools are off and user settings are not loaded (a user CLAUDE.md may still be:
    # see the README). Tools outside the allowlist are refused; file tools are confined to the leg folder.
    cmd=(claude -p --model "$model" --output-format stream-json --verbose
      --permission-mode dontAsk --allowedTools "${allowed[@]}" --add-dir "$leg"
      --setting-sources project --strict-mcp-config --disable-slash-commands
      --disallowedTools WebFetch WebSearch -- "$prompt")
    ;;
  deepseek)
    [ -f "$leg/opencode.json" ] || { echo "no $leg/opencode.json: setup.sh deepseek makes it"; exit 2; }
    # setup.sh put opencode.json (a project-level permission block: deny by default, the same tools as the
    # Claude legs, nothing outside the folder, no web) in the leg folder; an env config did not override Ben's global one.
    cmd=(opencode run -m opencode-go/deepseek-v4.1-flash --auto --format json "$prompt")
    ;;
  qwen)
    if ! curl -sf -m 5 http://127.0.0.1:8080/v1/models >/dev/null; then
      echo "the local qwen server at http://127.0.0.1:8080 does not answer"
      exit 3
    fi
    # pi has no permission system: it gets its four tools and no context files, and full shell access.
    cmd=(pi -p --provider splash --model qwen4-35b-a3b --mode json --no-context-files "$prompt")
    ;;
esac
echo "$model" > "$run/model.txt"

start="$(date +%s)"
set +e
(
  cd "$leg"
  PATH="$leg/bin:$PATH" exec perl "$here/with-timeout.pl" "$timeout_s" "${cmd[@]}"
) > "$run/transcript.jsonl" 2> "$run/stderr.txt" < /dev/null
code=$?
set -e
end="$(date +%s)"
echo "$((end - start))" > "$run/wall.txt"
echo "$code" > "$run/exit.txt"
echo "$leg: exit $code after $((end - start)) s"
if [ "$code" = 124 ]; then echo "timed out"; fi
exit 0
