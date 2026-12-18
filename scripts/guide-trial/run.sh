#!/usr/bin/env bash
# Runs one blind leg's harness in its folder: PATH=<leg>/bin:$PATH, the prompt the task file plus LEG-NOTE.md.
# Writes into the leg's run folder <leg>.run/ (beside the leg, never in it): prompt.txt, transcript.jsonl
# (the harness's json stream), stderr.txt, wall.txt (seconds), exit.txt (124 is the timeout), model.txt.
# Usage: run.sh <task> <model>        model: haiku | sonnet | deepseek | qwen (Opus only as a ceiling probe, WB_CEILING_PROBE=1)
# Env:   LEG_TIMEOUT seconds (default 2700 = 45 min), WB_TRIAL_DIR, LEG_DIR (as setup.sh).
# Env:   ARM a (default), b (dream code first: LEG-NOTE-b.md) or e (end to end: LEG-NOTE-e.md, WB_INSTALL_DIR=<leg>/.wb-bin first on PATH, installed.txt records the wb the leg installed), LEG_PROMPT_FILE (smoke runs).
# Permissions: haiku and sonnet run any shell line inside Claude Code's OS sandbox, configured by the run
# folder's settings.json (setup.sh writes it); deepseek runs under a per-run opencode permission config; qwen
# (pi) has no permission system, so run.sh wraps it in a sandbox-exec profile (sandbox/, SANDBOX=1 by default, see the README).
# Env:   SANDBOX=0 runs qwen unwrapped; SANDBOX_PROFILE blind-strict (default) | blind | light, else the task's tasks/<task>.sandbox
#        (one word); LEG_KIND (implement|review|design|hunt|other, default other), LEG_LEAVES (ids, comma separated), LEG_TASK
#        (a title, default the task name) go in the qwen leg's ledger row; PI_LEDGER names pi-ledger.py.
set -eu
usage="usage: run.sh <task> <model>"
task="${1:?$usage}"
model="${2:?$usage}"
here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=lib.sh
. "$here/lib.sh"
check_task "$task" || exit 2
check_model "$model" || exit 2
check_arm || exit 2

leg="$(leg_dir "$task" "$model")"
run="$(run_dir "$leg")"
if [ "$(trial_arm)" = e ]; then
  [ -d "$leg" ] || { echo "no $leg: run setup.sh $task $model first"; exit 2; }
elif is_native "$task"; then
  [ -f "$leg/README" ] || { echo "no $leg/README: run setup.sh $task $model first"; exit 2; }
else
  [ -d "$leg/wb" ] || { echo "no $leg/wb: run setup.sh $task $model first"; exit 2; }
fi
[ ! -e "$run/transcript.jsonl" ] || { echo "$leg has run already"; exit 2; }
if [ -f "$run/arm.txt" ] && [ "$(cat "$run/arm.txt")" != "$(trial_arm)" ]; then
  echo "$leg was set up for arm $(cat "$run/arm.txt"), not $(trial_arm): set ARM to match"
  exit 2
fi
mkdir -p "$run"
timeout_s="${LEG_TIMEOUT:-2700}"

# LEG_PROMPT_FILE replaces the prompt (a smoke run of the harness settings, not a trial leg).
{
  if [ -n "${LEG_PROMPT_FILE:-}" ]; then
    cat "$LEG_PROMPT_FILE"
  else
    cat "$here/tasks/$task.md"
    echo
    cat "$(leg_note "$task")"
  fi
} > "$run/prompt.txt"
prompt="$(cat "$run/prompt.txt")"

# The harness command, as an array: never a string.
case "$model" in
  haiku | sonnet | opus)
    [ -f "$run/settings.json" ] || { echo "no $run/settings.json: setup.sh $task $model makes it"; exit 2; }
    # Skills, MCP and web tools are off and user settings are not loaded (a user CLAUDE.md may still be:
    # see the README). Any shell line may run, inside Claude Code's OS sandbox as the run folder's
    # settings.json configures it; the file tools are allowed in the leg folder only.
    cmd=(claude -p --model "$model" --output-format stream-json --verbose
      --permission-mode dontAsk --settings "$run/settings.json" --add-dir "$leg"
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
    # pi has no permission system: it gets its four tools and no context files, inside a sandbox-exec profile (SANDBOX=0: none).
    cmd=(pi -p --provider splash --model qwen4-35b-a3b --mode json --no-context-files "$prompt")
    if [ "${SANDBOX:-1}" = 1 ]; then
      profile="${SANDBOX_PROFILE:-}"
      if [ -z "$profile" ] && [ -f "$here/tasks/$task.sandbox" ]; then profile="$(tr -d '[:space:]' < "$here/tasks/$task.sandbox")"; fi
      profile="${profile:-blind-strict}"
      [ "$(trial_arm)" != e ] || export SANDBOX_NET=open # arm e's leg installs the release from the internet
      cmd=("$here/sandbox/with-sandbox.sh" --profile "$profile" "$leg" -- "${cmd[@]}")
      echo "$profile" > "$run/sandbox.txt"
    else
      echo none > "$run/sandbox.txt"
    fi
    ;;
esac
echo "$model" > "$run/model.txt"

# Arm e: install.sh honors WB_INSTALL_DIR, so the leg's install lands in <leg>/.wb-bin (never ~/.local/bin), first on PATH.
if [ "$(trial_arm)" = e ]; then
  export WB_INSTALL_DIR="$leg/.wb-bin"
  leg_path="$leg/.wb-bin:$PATH"
else
  leg_path="$leg/bin:$PATH"
fi

start="$(date +%s)"
set +e
(
  cd "$leg"
  PATH="$leg_path" exec perl "$here/with-timeout.pl" "$timeout_s" "${cmd[@]}"
) > "$run/transcript.jsonl" 2> "$run/stderr.txt" < /dev/null
code=$?
set -e
end="$(date +%s)"
end_leg_processes "$leg"
echo "$((end - start))" > "$run/wall.txt"
echo "$code" > "$run/exit.txt"
# Arm e pins nothing: record which wb the leg installed instead ("none" when it never did).
if [ "$(trial_arm)" = e ]; then
  if [ -x "$leg/.wb-bin/wb" ]; then "$leg/.wb-bin/wb" --version 2>&1 | head -1 > "$run/installed.txt" || true; else echo none > "$run/installed.txt"; fi
  [ -s "$run/installed.txt" ] || echo "installed, but --version printed nothing" > "$run/installed.txt"
fi
# A qwen leg gets its ledger row (outcome pending) as pi-run.sh writes one; `pi-ledger.py judge` it from the leg's result.
if [ "$model" = qwen ]; then
  ledger="${PI_LEDGER:-$HOME/git/localmodels/scripts/pi-ledger.py}"
  if [ ! -f "$ledger" ]; then
    echo "warning: no $ledger (set PI_LEDGER): this qwen leg has no ledger row"
  elif ! python3 "$ledger" add "$run/transcript.jsonl" --project workbench --kind "${LEG_KIND:-other}" --leaves "${LEG_LEAVES:-}" \
    --task "${LEG_TASK:-$task}" --outcome pending --notes "pending: judge after the leg is read (guide-trial $task qwen, pi exit $code)"; then
    echo "warning: pi-ledger.py add failed for $run/transcript.jsonl: no ledger row"
  fi
fi
echo "$leg: exit $code after $((end - start)) s"
if [ "$code" = 124 ]; then echo "timed out"; fi
exit 0
