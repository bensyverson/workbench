# guide-trial

The cross-model blind trial of the agent-facing guide ([the bootstrap design](../../project/2026-12-08-wb-bootstrap-design.md), "What this asks of `workbench`" item 6): a model is told only "Make a <thing> using bensyverson/wb" and given the assembled `wb` tree (`SKILL.md`, `guide/`, `reference/`; [release-wb](../release-wb/README.md) makes it) in place of a fetch. It builds a page and writes a report on what it read and guessed. The trial tests the guide, not the model: a leg's difficulty is feedback on the guide ([dogfooding](../../project/dogfooding.md)).

Three tasks, each a plain request with no syntax and no hint, chosen so no founding example is the floor: `drums` (music; a pad held and a step sequencer), `epidemic` (data; sliders and plots), `pendulum` (physics; a drag, the frame clock, a trail).

## Files

| Path | What |
|---|---|
| `tasks/<task>.md` | the request (line one) and at most three sentences of what the person wants to do |
| `LEG-NOTE.md` | the one fixed paragraph after the request: the repo is at `./wb`, work in this folder, deliver `page.html`, write `REPORT.md` with the five sections |
| `setup.sh <task> <model>` | makes the leg folder outside the repo (`$HOME/wb-trials/<date>/<task>-<model>/`) and its run folder beside it: `wb/` (assembled) and `bin/` (`wb`, a wrapper; `wb.bin`, a copy of the main checkout's release binary; `core.wasm`, a copy of its core, which the wrapper passes to `bundle` as `--wasm`), so nothing the leg can read names the main checkout; for `deepseek` also `opencode.json` |
| `run.sh <task> <model>` | runs the harness in the leg folder with `PATH=<leg>/bin:$PATH`; saves `prompt.txt`, `transcript.jsonl`, `stderr.txt`, `wall.txt`, `exit.txt`, `model.txt` in the run folder `<leg>.run/`, beside the leg, never in it |
| `check.sh <leg>` | the mechanical checks; writes `check.txt` in the run folder |
| `tally.sh <trial dir>` | one row per leg: model, task, checks, wall seconds, difficulty, guess lines, report size |
| `with-timeout.pl` | the per-leg timeout (macOS has no `timeout`): kills the harness's process group |
| `opencode.json` | the permission block `setup.sh deepseek` copies into the leg folder |
| `lib.sh` | shared paths and the task and model checks |

Environment: `WB_TRIAL_DIR` (the run's folder), `WB_TRIAL_DATE`, `LEG_DIR` (one leg's folder), `GUIDE_DIR` (another guide than `guide/`, read by `assemble.sh`), `WB_MAIN` (the main checkout, found from `git` otherwise), `LEG_TIMEOUT` (seconds, default 2700).

## Dispatch

1. In the main checkout: `cargo build --release -p wb-cli` and `cargo build --release --target wasm32-unknown-unknown -p wb-wasm`.
2. For each `<task>` and `<model>`: `scripts/guide-trial/setup.sh <task> <model>`, then `scripts/guide-trial/run.sh <task> <model>` (sandbox off; each leg is minutes to 45 minutes, so run legs in the background, a few at a time). Models:

| Model | Command `run.sh` builds |
|---|---|
| `haiku`, `sonnet` | `claude -p --model <m> --output-format stream-json --verbose --permission-mode dontAsk --allowedTools <list> --add-dir <leg> --setting-sources project --strict-mcp-config --disable-slash-commands --disallowedTools WebFetch WebSearch`; the list is Read, Write, Edit, Glob, Grep and `Bash(<cmd> *)` for wb, ls, cat, head, tail, grep, find, mkdir, cp, mv, wc, sed, node, python3, echo, cd, pwd, which, sort, tr, cut, diff. A call outside it is refused, not prompted, and shows in the transcript (proved 2026-12-08: `curl` and `touch` refused, the run went on; read-only commands such as `date` are allowed by Claude Code itself). A compound line (`a && b`) needs every part on the list |
| `deepseek` | `opencode run -m opencode-go/deepseek-v4.1-flash --auto --format json`, with `opencode.json` in the leg folder (`opencode.json` here: bash denied but the same list, edits allowed, no web, no path outside the folder; proved 2026-12-08: `curl` and a read of `/etc/hosts` refused). An env `OPENCODE_CONFIG_CONTENT` block did not override the global config, so it is a project file |
| `qwen` | `pi -p --provider splash --model qwen4-35b-a3b --mode json --no-context-files` (needs the local server at `http://127.0.0.1:8080`; `run.sh` stops with exit 3 when it does not answer). **pi has no permission system or working-directory restriction: this leg runs with full shell access, in the leg folder as its cwd only by convention. The main thread asks Ben before running it.** |

Opus never (`run.sh` refuses it).
3. `scripts/guide-trial/check.sh <leg folder>` for each, then `scripts/guide-trial/tally.sh <trial dir>`.
4. Read every REPORT.md and every `shot.png` by hand. The tally is an index to them.

## What check.sh checks

Every `.bench` outside a `packages/` folder passes `wb bench check` (and `wb check` when it holds a `workbench` block); `page.html` exists (else `wb bundle` makes one from `main.bench` or the first file, and the step fails); the page loads in headless WebKit (`sleepy`) after four seconds with no console message and no `.wb-diag` element (the Diagnostics pane's findings); `shot.png` is written. `RESULT: n/m steps passed`.

**What it cannot say.** Whether the page does what the task asked, whether it is any good to look at or hear, whether a drag or a held pad works (it plays nothing), and whether the leg followed the guide or got there another way. A pass is a floor. Judge by `shot.png`, the page opened by hand, and the report.

## What could tilt it

- **The stub or the real guide.** A leg is only as good as the guide it was given; record `wb/VERSION` (the commit it was assembled at) with each run.
- **Haiku and Sonnet run in the user's Claude Code**, with user settings off but, possibly, a user `CLAUDE.md` still read; DeepSeek and Qwen run in other harnesses with their own system prompts. A model difference is partly a harness difference.
- **The leg can see the machine.** Claude's file tools are confined to the leg folder, but an allowed `cat` or `find` takes any path (the allowlist limits commands, not arguments), and the `cd` allowance leaves the folder: a leg that finds `~/git/workbench` has read more than the guide. DeepSeek's `external_directory` denial is stricter; the Qwen leg has no limit. Check each transcript for paths outside the folder.
- **`GUESS:` counts are lines, not decisions.** A model that writes long guesses on one line scores low; compare the REPORTs, not the column.
- **A leg's difficulty score is its own.** Models rate themselves differently; compare within a model across tasks first.
- **The wrapper's `--wasm`** makes `bundle` work where a release's `wb` would embed the core; the real binary will not need it.
- **Tasks one sentence apart are not the same size.** `drums` needs sound and a hold; the `pendulum` a drag and a frame clock. Do not rank tasks by score.

## Traps

- **`sleepy` reports a `page.bench` E005 on a good page** → seen on a bundle of `examples/lens-bench/lens-bench.bench` queried with `sleepy query --selector .wb-diag --wait-for .wb-app` right after load: `page.bench 1:1 E005`, a `bench 1` first-line finding on a file the page does not hold; gone when queried with `--wait-for js:performance.now()>5000` (cause not found; a page bug candidate); `check.sh` waits four seconds before it looks. A slow machine may need longer (edit `performance.now()>4000`). (confirmed 2026-12-08)
